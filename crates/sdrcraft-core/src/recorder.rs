//! Pure-Rust 16-bit PCM WAV and SigMF (`cf32_le`) IQ recording utilities.
//!
//! Writes only inside the app's recordings directory (`%LOCALAPPDATA%\sdrcraft-mcp\recordings`
//! on Windows) unless a caller explicitly passes a test temp directory. Zero unsafe code.

use crate::error::DeviceError;
use chrono::Utc;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Canonical recordings directory inside the app's data folder.
pub fn default_recordings_dir() -> PathBuf {
    if let Ok(base) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(base).join("sdrcraft-mcp").join("recordings");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("sdrcraft-mcp")
            .join("recordings");
    }
    std::env::temp_dir().join("sdrcraft-recordings")
}

/// Write mono `f32` samples (`[-1.0, 1.0]`) as a standard 16-bit PCM WAV file.
pub fn write_wav_16bit(
    path: &Path,
    sample_rate: u32,
    samples: &[f32],
) -> Result<usize, DeviceError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| DeviceError::Protocol(format!("create wav dir: {e}")))?;
    }
    let num_channels: u16 = 1;
    let bits_per_sample: u16 = 16;
    let byte_rate: u32 = sample_rate * u32::from(num_channels) * u32::from(bits_per_sample / 8);
    let block_align: u16 = num_channels * (bits_per_sample / 8);
    let data_bytes: u32 = (samples.len() * 2) as u32;
    let riff_size: u32 = 36u32.saturating_add(data_bytes);

    let mut buf = Vec::with_capacity(44 + samples.len() * 2);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes()); // PCM chunk size
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    buf.extend_from_slice(&num_channels.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&bits_per_sample.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    for &s in samples {
        let clamped = s.clamp(-1.0, 1.0);
        let pcm = (clamped * 32767.0).round() as i16;
        buf.extend_from_slice(&pcm.to_le_bytes());
    }
    fs::write(path, &buf).map_err(|e| DeviceError::Protocol(format!("write wav: {e}")))?;
    Ok(buf.len())
}

/// Write a standard SigMF recording pair (`<stem>.sigmf-data` in `cf32_le` + `<stem>.sigmf-meta`).
pub fn write_sigmf_capture(
    dir: &Path,
    stem: &str,
    center_freq_hz: f64,
    sample_rate_hz: f64,
    hardware: &str,
    iq: &[(f64, f64)],
) -> Result<(PathBuf, PathBuf, usize), DeviceError> {
    fs::create_dir_all(dir).map_err(|e| DeviceError::Protocol(format!("create sigmf dir: {e}")))?;
    let safe_stem: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_stem = if safe_stem.is_empty() {
        "capture".to_string()
    } else {
        safe_stem
    };

    let data_path = dir.join(format!("{safe_stem}.sigmf-data"));
    let meta_path = dir.join(format!("{safe_stem}.sigmf-meta"));

    let mut raw = Vec::with_capacity(iq.len() * 8);
    for &(re, im) in iq {
        raw.extend_from_slice(&(re as f32).to_le_bytes());
        raw.extend_from_slice(&(im as f32).to_le_bytes());
    }
    fs::write(&data_path, &raw)
        .map_err(|e| DeviceError::Protocol(format!("write sigmf-data: {e}")))?;

    let meta = json!({
        "global": {
            "core:datatype": "cf32_le",
            "core:sample_rate": sample_rate_hz,
            "core:version": "1.0.0",
            "core:hw": hardware,
            "core:recorder": format!("SDRCraft {}", env!("CARGO_PKG_VERSION")),
            "core:description": "Receive-only baseband IQ capture from SDRCraft",
        },
        "captures": [
            {
                "core:sample_start": 0,
                "core:frequency": center_freq_hz,
                "core:datetime": Utc::now().to_rfc3339(),
            }
        ],
        "annotations": []
    });
    let meta_str = serde_json::to_string_pretty(&meta)
        .map_err(|e| DeviceError::Protocol(format!("serialize sigmf-meta: {e}")))?;
    fs::write(&meta_path, format!("{meta_str}\n"))
        .map_err(|e| DeviceError::Protocol(format!("write sigmf-meta: {e}")))?;

    Ok((meta_path, data_path, raw.len()))
}

/// Read back a SigMF `cf32_le` recording pair for offline playback / verification.
pub fn read_sigmf_capture(meta_path: &Path) -> Result<(Value, Vec<(f64, f64)>), DeviceError> {
    let meta_text = fs::read_to_string(meta_path)
        .map_err(|e| DeviceError::Protocol(format!("read sigmf-meta: {e}")))?;
    let meta: Value = serde_json::from_str(&meta_text)
        .map_err(|e| DeviceError::Protocol(format!("parse sigmf-meta: {e}")))?;
    let data_path = meta_path.with_extension("sigmf-data");
    let raw =
        fs::read(&data_path).map_err(|e| DeviceError::Protocol(format!("read sigmf-data: {e}")))?;
    let mut iq = Vec::with_capacity(raw.len() / 8);
    for chunk in raw.as_chunks::<8>().0 {
        let re = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let im = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        iq.push((f64::from(re), f64::from(im)));
    }
    Ok((meta, iq))
}

/// List recorded `.sigmf-meta` and `.wav` files in `dir`, newest first.
pub fn list_recordings(dir: &Path) -> Vec<Value> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<(std::time::SystemTime, Value)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let kind = if name.ends_with(".sigmf-meta") {
            "sigmf"
        } else if name.ends_with(".wav") {
            "wav"
        } else {
            continue;
        };
        let meta = entry.metadata().ok();
        let bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified = meta
            .and_then(|m| m.modified().ok())
            .unwrap_or(std::time::UNIX_EPOCH);
        items.push((
            modified,
            json!({
                "name": name,
                "kind": kind,
                "path": path.display().to_string(),
                "bytes": bytes,
            }),
        ));
    }
    items.sort_by_key(|a| std::cmp::Reverse(a.0));
    items.into_iter().map(|(_, v)| v).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_writer_produces_valid_riff_header_and_size() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join("sdrcraft_test_wav");
        let path = dir.join("tone.wav");
        let samples = vec![0.0f32, 0.5, -0.5, 1.0, -1.0];
        let bytes = write_wav_16bit(&path, 48_000, &samples)?;
        assert_eq!(bytes, 44 + samples.len() * 2);
        let raw = fs::read(&path)?;
        assert_eq!(&raw[0..4], b"RIFF");
        assert_eq!(&raw[8..12], b"WAVE");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn sigmf_capture_roundtrips_iq_and_metadata() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join("sdrcraft_test_sigmf");
        let iq = vec![(0.25, -0.5), (-0.75, 0.125), (0.0, 1.0)];
        let (meta_p, data_p, bytes) = write_sigmf_capture(
            &dir,
            "fm_98mhz",
            98_000_000.0,
            2_048_000.0,
            "SDRCraft Test",
            &iq,
        )?;
        assert_eq!(bytes, iq.len() * 8);
        assert!(meta_p.is_file());
        assert!(data_p.is_file());

        let (meta, loaded) = read_sigmf_capture(&meta_p)?;
        assert_eq!(meta["global"]["core:datatype"], "cf32_le");
        assert_eq!(loaded.len(), iq.len());
        assert!((loaded[0].0 - 0.25).abs() < 1e-6);
        assert!((loaded[0].1 - (-0.5)).abs() < 1e-6);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
