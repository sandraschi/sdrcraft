//! Embeds the interface translations as `CRAFT_I18N` (craft-i18n).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const APP: &str = "sdrcraft";

fn main() {
    println!("cargo::rerun-if-env-changed=CRAFT_I18N_DIR");
    println!("cargo::rerun-if-env-changed=CRAFT_I18N_REQUIRED");
    let required = std::env::var("CRAFT_I18N_REQUIRED").is_ok_and(|v| v == "1");
    let mut entries: Vec<(String, Option<PathBuf>, PathBuf)> = Vec::new();

    match std::env::var("CRAFT_I18N_DIR") {
        Ok(dir) if !dir.trim().is_empty() => {
            let locales = Path::new(dir.trim()).join("locales");
            if locales.is_dir() {
                println!("cargo::rerun-if-changed={}", locales.display());
                collect_checkout(&locales, &mut entries);
            } else if required {
                println!("cargo::error=CRAFT_I18N_DIR={dir} is not a craft-i18n checkout");
            } else {
                println!("cargo::warning=CRAFT_I18N_DIR={dir} is not a craft-i18n checkout; English only");
            }
        }
        _ => {
            if required {
                println!("cargo::error=CRAFT_I18N_REQUIRED=1 but CRAFT_I18N_DIR is not set");
            }
            let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
            let local = Path::new(&manifest).join("../../i18n");
            println!("cargo::rerun-if-changed={}", local.display());
            collect_local(&local, &mut entries);
        }
    }

    let mut src = String::from(
        "/// (locale, shared catalog, this app's catalog), one entry per locale.\n\
         pub static CRAFT_I18N: &craft_i18n::Embedded = &[\n",
    );
    for (code, common, app) in &entries {
        println!("cargo::rerun-if-changed={}", app.display());
        let common = match common {
            Some(p) => {
                println!("cargo::rerun-if-changed={}", p.display());
                format!("include_str!({:?})", p.display().to_string())
            }
            None => "\"\"".to_string(),
        };
        let _ = writeln!(
            src,
            "    ({code:?}, {common}, include_str!({:?})),",
            app.display().to_string()
        );
    }
    src.push_str("];\n");
    let out = std::env::var("OUT_DIR").unwrap_or_default();
    if let Err(e) = std::fs::write(Path::new(&out).join("craft_i18n.rs"), src) {
        println!("cargo::error=could not write craft_i18n.rs: {e}");
    }
}

fn collect_checkout(locales: &Path, entries: &mut Vec<(String, Option<PathBuf>, PathBuf)>) {
    let Ok(dirs) = std::fs::read_dir(locales) else {
        return;
    };
    let mut found: Vec<_> = dirs.flatten().map(|d| d.path()).collect();
    found.sort();
    for dir in found {
        let app = dir.join(format!("{APP}.tsv"));
        if !app.is_file() {
            continue;
        }
        let Some(code) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        let common = dir.join("common.tsv");
        entries.push((code, common.is_file().then_some(common), app));
    }
}

fn collect_local(dir: &Path, entries: &mut Vec<(String, Option<PathBuf>, PathBuf)>) {
    let Ok(files) = std::fs::read_dir(dir) else {
        return;
    };
    let mut found: Vec<_> = files.flatten().map(|d| d.path()).collect();
    found.sort();
    for path in found {
        if path.extension().and_then(|e| e.to_str()) != Some("tsv") {
            continue;
        }
        let Some(code) = path
            .file_stem()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        entries.push((code, None, path));
    }
}
