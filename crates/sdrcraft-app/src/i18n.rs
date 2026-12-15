//! Interface translations through upstream `craft-i18n` (storytold/craft-libs).

use std::collections::HashMap;
use std::sync::LazyLock;

include!(concat!(env!("OUT_DIR"), "/craft_i18n.rs"));

const EN_TSV: &str = include_str!("../../../i18n/en.tsv");

/// Languages offered in the UI picker besides English.
pub const OFFERED: &[&str] = &["de"];

pub static I18N: LazyLock<craft_i18n::I18n> = LazyLock::new(|| {
    let (i18n, problems) = craft_i18n::I18n::new(CRAFT_I18N, OFFERED);
    for p in problems {
        eprintln!("translation catalog: {p}");
    }
    i18n
});

static EN_IDS: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    let mut map = HashMap::new();
    for line in EN_TSV.lines() {
        let mut parts = line.split('\t');
        if parts.next() == Some("@id") {
            if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
                map.insert(k, v);
            }
        }
    }
    map
});

/// Resolve a stable `@id` for `code`, falling back to `en.tsv` then the id itself.
pub fn id(code: &str, key: &'static str) -> &'static str {
    let en = EN_IDS.get(key).copied().unwrap_or(key);
    if code == "en" {
        return en;
    }
    match I18N.from_code(code) {
        Some(lang) => I18N.tid(lang, key, en),
        None => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalogs_parse_cleanly() {
        assert!(I18N.check_all().is_empty(), "{:?}", I18N.check_all());
    }

    #[test]
    fn german_and_english_ids_resolve() {
        assert_eq!(id("en", "menu.file"), "File");
        assert_eq!(id("de", "menu.file"), "Datei");
        assert_eq!(id("en", "menu.help"), "Help");
        assert_eq!(id("de", "menu.help"), "Hilfe");
    }
}
