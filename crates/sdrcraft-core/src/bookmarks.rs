//! Persistent user frequency bookmark / memory bank (`bookmarks.json`).
//!
//! Stored inside the app's data folder (`%LOCALAPPDATA%\sdrcraft-mcp\bookmarks.json`
//! on Windows). Zero unsafe code, zero panics.

use crate::dsp::DemodMode;
use crate::error::DeviceError;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Bookmark {
    pub id: String,
    pub name: String,
    pub freq_mhz: f64,
    pub mode: String,
    pub passband_khz: f64,
    #[serde(default)]
    pub notes: String,
}

pub fn default_bookmarks_path() -> PathBuf {
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(base)
            .join("sdrcraft-mcp")
            .join("bookmarks.json");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("sdrcraft-mcp")
            .join("bookmarks.json");
    }
    std::env::temp_dir().join("sdrcraft-bookmarks.json")
}

pub fn load_bookmarks(path: &Path) -> Vec<Bookmark> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<Bookmark>>(&text).unwrap_or_default()
}

pub fn save_bookmarks(path: &Path, items: &[Bookmark]) -> Result<(), DeviceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DeviceError::Protocol(format!("create bookmarks dir: {e}")))?;
    }
    let body = serde_json::to_string_pretty(items)
        .map_err(|e| DeviceError::Protocol(format!("serialize bookmarks: {e}")))?;
    fs::write(path, format!("{body}\n"))
        .map_err(|e| DeviceError::Protocol(format!("write bookmarks: {e}")))
}

pub fn add_bookmark(
    path: &Path,
    name: &str,
    freq_mhz: f64,
    mode: &str,
    notes: Option<&str>,
) -> Result<Bookmark, DeviceError> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(DeviceError::InvalidInput(
            "bookmark name cannot be empty".to_string(),
        ));
    }
    if !freq_mhz.is_finite() || !(0.001..=2_000.0).contains(&freq_mhz) {
        return Err(DeviceError::InvalidInput(format!(
            "bookmark frequency {freq_mhz} MHz out of range (0.001..=2000.0 MHz)"
        )));
    }
    let parsed_mode = DemodMode::parse(mode)?;
    let mut list = load_bookmarks(path);
    let slug: String = clean_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let id = format!("{}-{:.0}", slug.trim_matches('-'), freq_mhz * 1000.0);
    let item = Bookmark {
        id: id.clone(),
        name: clean_name.to_string(),
        freq_mhz,
        mode: parsed_mode.as_str().to_string(),
        passband_khz: parsed_mode.default_passband_khz(),
        notes: notes.unwrap_or("").trim().to_string(),
    };
    list.retain(|b| b.id != id);
    list.push(item.clone());
    list.sort_by(|a, b| a.freq_mhz.total_cmp(&b.freq_mhz));
    save_bookmarks(path, &list)?;
    Ok(item)
}

pub fn delete_bookmark(path: &Path, id: &str) -> Result<bool, DeviceError> {
    let clean_id = id.trim();
    if clean_id.is_empty() {
        return Err(DeviceError::InvalidInput(
            "bookmark id cannot be empty".to_string(),
        ));
    }
    let mut list = load_bookmarks(path);
    let before = list.len();
    list.retain(|b| b.id != clean_id);
    let removed = list.len() != before;
    if removed {
        save_bookmarks(path, &list)?;
    }
    Ok(removed)
}

pub fn list_json(path: &Path) -> Value {
    let items = load_bookmarks(path);
    json!({
        "success": true,
        "count": items.len(),
        "path": path.display().to_string(),
        "bookmarks": items,
    })
}

/// Export all bookmarks as RFC-4180 CSV inside the app exports folder.
pub fn export_csv(bookmarks_path: &Path) -> Result<(PathBuf, usize), DeviceError> {
    let items = load_bookmarks(bookmarks_path);
    let dir = bookmarks_path
        .parent()
        .map(|p| p.join("exports"))
        .unwrap_or_else(|| std::env::temp_dir().join("sdrcraft-exports"));
    fs::create_dir_all(&dir)
        .map_err(|e| DeviceError::Protocol(format!("create exports dir: {e}")))?;
    let ts = chrono::Utc::now().format("%Y%m%d_%H%M%S");
    let out_path = dir.join(format!("bookmarks_{ts}.csv"));
    let mut csv = String::from("id,name,freq_mhz,mode,passband_khz,notes\n");
    for bm in &items {
        let esc = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
        csv.push_str(&format!(
            "{},{},{:.6},{},{:.1},{}\n",
            esc(&bm.id),
            esc(&bm.name),
            bm.freq_mhz,
            esc(&bm.mode),
            bm.passband_khz,
            esc(&bm.notes)
        ));
    }
    fs::write(&out_path, &csv)
        .map_err(|e| DeviceError::Protocol(format!("write bookmarks csv: {e}")))?;
    Ok((out_path, items.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmark_add_sort_and_delete_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join("sdrcraft_test_bookmarks");
        let path = dir.join("bookmarks.json");
        let _ = fs::remove_dir_all(&dir);

        let b1 = add_bookmark(&path, "OE3 Vienna", 99.9, "wfm", Some("Kahlenberg"))?;
        let b2 = add_bookmark(&path, "VIE ATIS", 122.95, "am", None)?;
        let list = load_bookmarks(&path);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].id, b1.id);
        assert_eq!(list[1].id, b2.id);

        assert!(delete_bookmark(&path, &b1.id)?);
        assert_eq!(load_bookmarks(&path).len(), 1);
        assert!(!delete_bookmark(&path, "nonexistent")?);

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn bookmark_rejects_bad_freq_and_mode() {
        let path = std::env::temp_dir().join("sdrcraft_test_bm_bad.json");
        assert!(add_bookmark(&path, "", 99.9, "wfm", None).is_err());
        assert!(add_bookmark(&path, "Too High", 9999.0, "wfm", None).is_err());
        assert!(add_bookmark(&path, "Bad Mode", 99.9, "tetra", None).is_err());
    }
}
