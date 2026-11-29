//! Language files: `%APPDATA%\InternetDownloader\lang\<code>.json` maps English text to
//! the translation. Options › Appearance picks one (after a restart); Export language
//! template writes every text the app has shown so far, ready to translate.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
static RTL: AtomicBool = AtomicBool::new(false);

/// Languages that ship with the app (a file in lang\ with the same code wins).
const BUILTIN: [(&str, &str); 23] = [
    ("hi", include_str!("lang/hi.json")),
    ("kn", include_str!("lang/kn.json")),
    ("ta", include_str!("lang/ta.json")),
    ("te", include_str!("lang/te.json")),
    ("ml", include_str!("lang/ml.json")),
    ("mr", include_str!("lang/mr.json")),
    ("bn", include_str!("lang/bn.json")),
    ("gu", include_str!("lang/gu.json")),
    ("pa", include_str!("lang/pa.json")),
    ("or", include_str!("lang/or.json")),
    ("es", include_str!("lang/es.json")),
    ("fr", include_str!("lang/fr.json")),
    ("de", include_str!("lang/de.json")),
    ("pt", include_str!("lang/pt.json")),
    ("it", include_str!("lang/it.json")),
    ("ru", include_str!("lang/ru.json")),
    ("zh", include_str!("lang/zh.json")),
    ("ja", include_str!("lang/ja.json")),
    ("ko", include_str!("lang/ko.json")),
    ("tr", include_str!("lang/tr.json")),
    ("id", include_str!("lang/id.json")),
    ("ar", include_str!("lang/ar.json")),
    ("ur", include_str!("lang/ur.json")),
];

/// A language as the picker shows it: its own name, the English name and the file code.
pub fn display_name(code: &str) -> String {
    let (own, english) = match code {
        "en" => ("English", "English"),
        "hi" => ("हिन्दी", "Hindi"),
        "kn" => ("ಕನ್ನಡ", "Kannada"),
        "ta" => ("தமிழ்", "Tamil"),
        "te" => ("తెలుగు", "Telugu"),
        "ml" => ("മലയാളം", "Malayalam"),
        "mr" => ("मराठी", "Marathi"),
        "bn" => ("বাংলা", "Bengali"),
        "gu" => ("ગુજરાતી", "Gujarati"),
        "pa" => ("ਪੰਜਾਬੀ", "Punjabi"),
        "or" => ("ଓଡ଼ିଆ", "Odia"),
        "as" => ("অসমীয়া", "Assamese"),
        "ur" => ("اردو", "Urdu"),
        "ru" => ("Русский", "Russian"),
        "es" => ("Español", "Spanish"),
        "fr" => ("Français", "French"),
        "de" => ("Deutsch", "German"),
        "pt" => ("Português", "Portuguese"),
        "it" => ("Italiano", "Italian"),
        "ar" => ("العربية", "Arabic"),
        "zh" => ("中文", "Chinese"),
        "ja" => ("日本語", "Japanese"),
        "ko" => ("한국어", "Korean"),
        "tr" => ("Türkçe", "Turkish"),
        "id" => ("Bahasa Indonesia", "Indonesian"),
        _ => ("", ""),
    };
    if own.is_empty() {
        code.to_string()
    } else if own == english {
        format!("{} ({})", own, code)
    } else {
        format!("{} — {} ({})", own, english, code)
    }
}

/// The file code back from a picker entry ("ಕನ್ನಡ — Kannada (kn)" -> "kn").
pub fn code_from_display(entry: &str) -> String {
    entry.rsplit_once('(').map(|(_, c)| c.trim_end_matches(')').trim().to_string()).unwrap_or_else(|| entry.trim().to_string())
}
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
            .or_else(|| BUILTIN.iter().find(|(c, _)| *c == code).map(|(_, j)| j.to_string()))
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    };
    RTL.store(!map.is_empty() && is_rtl_code(code), Ordering::Relaxed);
    let _ = TABLE.set(map);
}

/// True for languages written right-to-left (Arabic, Urdu, etc.).
pub fn is_rtl_code(code: &str) -> bool {
    matches!(code, "ar" | "ur" | "fa" | "he" | "ps" | "sd")
}

/// True when the active UI language runs right-to-left.
pub fn is_rtl() -> bool {
    RTL.load(Ordering::Relaxed)
}

/// Horizontal text/container alignment matching the active reading direction.
pub fn align_x() -> iced::alignment::Horizontal {
    if is_rtl() {
        iced::alignment::Horizontal::Right
    } else {
        iced::alignment::Horizontal::Left
    }
}

/// Horizontal row that mirrors child order when an RTL language is active.
pub fn row<'a, M: 'a>(mut items: Vec<iced::Element<'a, M>>) -> iced::widget::Row<'a, M> {
    if is_rtl() {
        items.reverse();
    }
    iced::widget::Row::with_children(items)
}

/// Logical padding `(top, start, bottom, end)` mapped to left/right for the active direction.
pub fn pad(top: f32, start: f32, bottom: f32, end: f32) -> iced::Padding {
    if is_rtl() {
        iced::Padding { top, right: start, bottom, left: end }
    } else {
        iced::Padding { top, left: start, bottom, right: end }
    }
}

/// Checkbox with its box on the leading side (left in LTR, right in RTL).
pub fn check<'a, M: 'a + Clone>(
    label: impl Into<String>,
    checked: bool,
    on_toggle: impl Fn(bool) -> M + 'a,
    size: f32,
    text_size: f32,
) -> iced::Element<'a, M> {
    let label = label.into();
    if is_rtl() {
        let next = !checked;
        let lbl = iced::widget::mouse_area(
            iced::widget::text(label)
                .size(text_size)
                .shaping(shaping())
                .align_x(iced::alignment::Horizontal::Right),
        )
        .on_press(on_toggle(next));
        let box_el = iced::widget::checkbox("", checked)
            .spacing(0)
            .size(size)
            .on_toggle(on_toggle);
        iced::widget::row![lbl, box_el]
            .spacing(8)
            .align_y(iced::Alignment::Center)
            .into()
    } else {
        iced::widget::checkbox(label, checked)
            .text_shaping(shaping())
            .on_toggle(on_toggle)
            .size(size)
            .text_size(text_size)
            .into()
    }
}

/// The text in the chosen language (English when there is no translation).
pub fn tr(text: &str) -> String {
    if let Ok(mut seen) = SEEN.lock() {
        if seen.len() < 5000 && !seen.contains(text) {
            seen.insert(text.to_string());
        }
    }
    TABLE.get().and_then(|t| t.get(text)).filter(|s| !s.is_empty()).cloned().unwrap_or_else(|| text.to_string())
}

/// Installed language files (codes), English first.
pub fn languages() -> Vec<String> {
    let mut v = vec!["en".to_string()];
    v.extend(BUILTIN.iter().map(|(c, _)| c.to_string()));
    for e in std::fs::read_dir(lang_dir()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if let Some(code) = n.strip_suffix(".json") {
            if code != "en" && code != "template" && !v.iter().any(|x| x == code) {
                v.push(code.to_string());
            }
        }
    }
    v
}

/// Writes lang\template.json: every text seen so far, each mapped to "" (to fill in).
pub fn export_template() -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(lang_dir())?;
    let mut seen = SEEN.lock().map(|s| s.clone()).unwrap_or_default();
    // Every text in the UI code (ui/lang_strings.txt, regenerated with scripts/lang_strings.js).
    seen.extend(include_str!("lang_strings.txt").lines().filter(|l| !l.trim().is_empty()).map(str::to_string));
    let map: std::collections::BTreeMap<String, String> = seen.into_iter().map(|k| (k, String::new())).collect();
    let path = lang_dir().join("template.json");
    std::fs::write(&path, serde_json::to_string_pretty(&map).unwrap_or_default())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn builtin_languages_parse() {
        let mut ref_keys: Option<std::collections::HashSet<String>> = None;
        for (code, json) in super::BUILTIN {
            let m: std::collections::HashMap<String, String> =
                serde_json::from_str(json).unwrap_or_else(|e| panic!("{}: {}", code, e));
            assert!(m.len() > 250, "{} has only {} entries", code, m.len());
            assert_eq!(super::code_from_display(&super::display_name(code)), code);
            let keys: std::collections::HashSet<String> = m.keys().cloned().collect();
            if let Some(expected) = &ref_keys {
                let missing: Vec<_> = expected.difference(&keys).collect();
                let extra: Vec<_> = keys.difference(expected).collect();
                assert!(missing.is_empty(), "{} missing keys: {:?}", code, missing);
                assert!(extra.is_empty(), "{} extra keys: {:?}", code, extra);
            } else {
                ref_keys = Some(keys);
            }
            // Non-empty translations and intact placeholders.
            for (k, v) in &m {
                assert!(!v.trim().is_empty(), "{} has empty value for {:?}", code, k);
                for ph in [
                    "%f",
                    "%n",
                    "%u",
                    "%server%",
                    "%date%",
                    "%year%",
                    "%month%",
                    "%day%",
                    "%content_type%",
                    "idr://",
                    "127.0.0.1:9666",
                ] {
                    assert_eq!(k.contains(ph), v.contains(ph), "{}: {} in {:?}", code, ph, k);
                }
            }
        }
    }

    #[test]
    fn rtl_and_script_detection() {
        assert!(super::is_rtl_code("ar"));
        assert!(super::is_rtl_code("ur"));
        assert!(super::is_rtl_code("fa"));
        assert!(!super::is_rtl_code("en"));
        assert!(!super::is_rtl_code("hi"));
        assert!(!super::is_rtl_code("zh"));

        assert_eq!(super::script_of("hi"), Some("Devanagari"));
        assert_eq!(super::script_of("mr"), Some("Devanagari"));
        assert_eq!(super::script_of("bn"), Some("Bengali"));
        assert_eq!(super::script_of("gu"), Some("Gujarati"));
        assert_eq!(super::script_of("pa"), Some("Gurmukhi"));
        assert_eq!(super::script_of("or"), Some("Oriya"));
        assert_eq!(super::script_of("ar"), Some("Arabic"));
        assert_eq!(super::script_of("ur"), Some("Arabic"));
        assert_eq!(super::script_of("zh"), Some("Chinese"));
        assert_eq!(super::script_of("ja"), Some("Japanese"));
        assert_eq!(super::script_of("ko"), Some("Korean"));
        assert_eq!(super::script_of("fr"), None);
    }
}

/// Text shaping for the UI: Advanced (font fallback, complex scripts) when a language file is
/// active, Basic (faster) for English.
pub fn shaping() -> iced::widget::text::Shaping {
    if active() {
        iced::widget::text::Shaping::Advanced
    } else {
        iced::widget::text::Shaping::Basic
    }
}

/// A translation is in use.
pub fn active() -> bool {
    TABLE.get().is_some_and(|t| !t.is_empty())
}

/// The script a non-Latin language is written in (they need a font with it); None for Latin/Cyrillic.
pub fn script_of(code: &str) -> Option<&'static str> {
    Some(match code {
        "hi" | "mr" | "ne" | "sa" | "mai" | "kok" | "doi" => "Devanagari",
        "kn" => "Kannada",
        "ta" => "Tamil",
        "te" => "Telugu",
        "ml" => "Malayalam",
        "bn" | "as" => "Bengali",
        "gu" => "Gujarati",
        "pa" => "Gurmukhi",
        "or" => "Oriya",
        "ar" | "ur" | "fa" => "Arabic",
        "zh" => "Chinese",
        "ja" => "Japanese",
        "ko" => "Korean",
        _ => return None,
    })
}

/// Noto font family for a script (macOS / Linux).
pub fn noto_family(script: &str) -> &'static str {
    match script {
        "Kannada" => "Noto Sans Kannada",
        "Tamil" => "Noto Sans Tamil",
        "Telugu" => "Noto Sans Telugu",
        "Malayalam" => "Noto Sans Malayalam",
        "Bengali" => "Noto Sans Bengali",
        "Gujarati" => "Noto Sans Gujarati",
        "Gurmukhi" => "Noto Sans Gurmukhi",
        "Oriya" => "Noto Sans Oriya",
        "Arabic" => "Noto Sans Arabic",
        "Chinese" => "Noto Sans CJK SC",
        "Japanese" => "Noto Sans CJK JP",
        "Korean" => "Noto Sans CJK KR",
        _ => "Noto Sans Devanagari",
    }
}
