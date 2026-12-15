//! Bundled Agent Skills compiled into the binary (`CRAFT_SKILLS_AND_CHAT_STANDARD`).
//!
//! One source (`skills/<name>/SKILL.md`), three readers:
//! 1. MCP `resources/list` + `resources/read` (`skill://<name>/SKILL.md`) and `sdr.skill_read`
//! 2. In-app Chat preprompt (skills + live receiver status)
//! 3. Help Center -> Bundled Skills tab

use serde_json::{json, Value};

pub struct BundledSkill {
    pub name: &'static str,
    pub uri: &'static str,
    pub description: &'static str,
    pub content: &'static str,
}

pub const SKILLS: &[BundledSkill] = &[
    BundledSkill {
        name: "sdrcraft-workflow",
        uri: "skill://sdrcraft-workflow/SKILL.md",
        description: "Operate SDRCraft receive-only SDR workstation: tune, scan bands, configure DSP/squelch/AGC, record WAV/SigMF, manage bookmarks, and decode Morse/RTTY/APRS.",
        content: include_str!("../../../skills/sdrcraft-workflow/SKILL.md"),
    },
    BundledSkill {
        name: "sdrcraft-hardware",
        uri: "skill://sdrcraft-hardware/SKILL.md",
        description: "Configure RTL-SDR (rtl_tcp) and SDRplay RSP1B (sdrcraft-rsp) hardware, notches, Bias-T safety, tuning ranges, and antennas in SDRCraft.",
        content: include_str!("../../../skills/sdrcraft-hardware/SKILL.md"),
    },
];

pub fn find_by_name(name: &str) -> Option<&'static BundledSkill> {
    let clean = name.trim();
    SKILLS.iter().find(|s| s.name == clean)
}

pub fn find_by_uri(uri: &str) -> Option<&'static BundledSkill> {
    let clean = uri.trim();
    SKILLS.iter().find(|s| s.uri == clean)
}

pub fn list_json() -> Value {
    let items: Vec<Value> = SKILLS
        .iter()
        .map(|s| {
            json!({
                "name": s.name,
                "uri": s.uri,
                "description": s.description,
                "bytes": s.content.len(),
            })
        })
        .collect();
    json!({
        "success": true,
        "count": items.len(),
        "skills": items,
    })
}

pub fn resources_list_json() -> Value {
    let items: Vec<Value> = SKILLS
        .iter()
        .map(|s| {
            json!({
                "uri": s.uri,
                "name": s.name,
                "description": s.description,
                "mimeType": "text/markdown",
            })
        })
        .collect();
    json!({ "resources": items })
}

/// Assemble the Craft-standard grounded system preprompt for in-app Chat:
/// Header + Bundled Skills + compact Live Status.
pub fn build_chat_preprompt(live_status: &Value) -> String {
    let mut out = format!(
        "You are the built-in SDRCraft v{} assistant (receive-only desktop radio workstation).\n\
         Answer from the bundled skills and live receiver state below. Say when you do not know. \
         Never advise breaking encryption or transmitting.\n\n",
        env!("CARGO_PKG_VERSION")
    );
    for skill in SKILLS {
        out.push_str(skill.content);
        out.push_str("\n\n");
    }
    let status_str = serde_json::to_string(live_status).unwrap_or_else(|_| "{}".to_string());
    let truncated = if status_str.len() > 3500 {
        format!("{}...(truncated)", &status_str[..3500])
    } else {
        status_str
    };
    out.push_str("## Live Receiver Status\n");
    out.push_str(&truncated);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_skill_folder_is_bundled_and_valid() {
        let skills_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        assert!(skills_dir.is_dir(), "skills/ dir must exist");
        let mut disk_names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(&skills_dir) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        disk_names.push(name.to_string());
                    }
                }
            }
        }
        disk_names.sort();
        let mut bundled: Vec<String> = SKILLS.iter().map(|s| s.name.to_string()).collect();
        bundled.sort();
        assert_eq!(disk_names, bundled, "all skills/ folders must be bundled");

        let mut total_bytes = 0usize;
        for skill in SKILLS {
            assert!(
                skill.content.len() <= 12_288,
                "{} exceeds 12 KB",
                skill.name
            );
            assert!(
                skill.description.len() <= 200,
                "{} description exceeds 200 chars",
                skill.name
            );
            assert!(
                skill.content.contains(&format!("name: {}", skill.name)),
                "{} frontmatter name mismatch",
                skill.name
            );
            assert!(
                !skill.content.contains('\u{2014}'),
                "{} must not contain em dashes",
                skill.name
            );
            total_bytes += skill.content.len();
        }
        assert!(total_bytes <= 40_960, "total skills size exceeds 40 KB");
    }
}
