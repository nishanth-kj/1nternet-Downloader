//! Language files: `%APPDATA%\InternetDownloader\lang\<code>.json` maps English text to
//! the translation. Options › Appearance picks one (after a restart); Export language
//! template writes every text the app has shown so far, ready to translate.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, OnceLock};

static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
static SEEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub fn lang_dir() -> std::path::PathBuf {
    crate::config::Config::app_data_dir().join("lang")
}

/// Loads the chosen language once at start ("" or "en" = English).
pub fn init(code: &str) {
    let map = if code.is_empty() || code == "en" {
        HashMap::new()
    } else {
        std::fs::read_to_string(lang_dir().join(format!("{}.json", code)))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    };
    let _ = TABLE.set(map);
}

/// The text in the chosen language (English when there is no translation).
pub fn tr(text: &str) -> String {
    if let Ok(mut seen) = SEEN.lock() {
        if seen.len() < 5000 {
            seen.insert(text.to_string());
        }
    }
    TABLE.get().and_then(|t| t.get(text)).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| text.to_string())
}

/// Installed language files (codes), English first.
pub fn languages() -> Vec<String> {
    let mut v = vec!["en".to_string()];
    for e in std::fs::read_dir(lang_dir()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(code) = n.strip_suffix(".json") {
            if code != "en" && code != "template" {
                v.push(code.to_string());
            }
        }
    }
    v
}

/// Writes lang\template.json: every text seen so far, each mapped to "" (to fill in).
pub fn export_template() -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(lang_dir())?;
    let seen = SEEN.lock().map(|s| s.clone()).unwrap_or_default();
    let map: std::collections::BTreeMap<String, String> = seen.into_iter().map(|k| (k, String::new())).collect();
    let path = lang_dir().join("template.json");
    std::fs::write(&path, serde_json::to_string_pretty(&map).unwrap_or_default())?;
    Ok(path)
}
