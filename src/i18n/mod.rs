//! Lingua dell'interfaccia (distinta dalla lingua del calendario, salvata nei progetti).
//! Testi in `strings.txt`: `chiave|it|en|fr|es|de`.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::LazyLock;

pub const STRINGS: &str = include_str!("strings.txt");

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang { #[default] It, En, Fr, Es, De }

impl Lang {
    pub const ALL: [Lang; 5] = [Lang::It, Lang::En, Lang::Fr, Lang::Es, Lang::De];
    /// Nome nella propria lingua.
    pub fn name(self) -> &'static str { ["Italiano", "English", "Français", "Español", "Deutsch"][self as usize] }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);
pub fn current() -> Lang { Lang::ALL.get(usize::from(CURRENT.load(Ordering::Relaxed))).copied().unwrap_or_default() }
pub fn set(lang: Lang) { CURRENT.store(lang as u8, Ordering::Relaxed); }

/// Uniforma i segnaposto a `{}` e gli a capo.
fn normalize(s: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in s.replace("\\n", "\n").chars() {
        match c {
            '{' => { inside = true; out.push('{'); }
            '}' => { inside = false; out.push('}'); }
            _ if inside => {}
            _ => out.push(c),
        }
    }
    out
}

static TABLE: LazyLock<HashMap<&'static str, [String; 5]>> = LazyLock::new(|| {
    STRINGS.lines().filter_map(|line| {
        let mut f = line.split('|');
        let key = f.next()?;
        Some((key, std::array::from_fn(|_| normalize(f.next().unwrap_or_default()))))
    }).collect()
});

/// Testo nella lingua data; se manca: inglese, poi italiano.
fn pick(row: &[String; 5], lang: Lang) -> Option<&str> {
    [lang, Lang::En, Lang::It].into_iter().map(|l| row[l as usize].as_str()).find(|s| !s.is_empty())
}

pub fn lookup(lang: Lang, key: &'static str) -> &'static str {
    TABLE.get(key).and_then(|row| pick(row, lang)).unwrap_or(key)
}

pub fn tr(key: &'static str) -> &'static str { lookup(current(), key) }

fn fill(template: &str, args: &[&dyn std::fmt::Display]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut args = args.iter();
    for p in parts {
        if let Some(a) = args.next() { out.push_str(&a.to_string()); }
        out.push_str(p);
    }
    out
}

/// `tr` con argomenti, nell'ordine dei segnaposto `{}`.
pub fn trf(key: &'static str, args: &[&dyn std::fmt::Display]) -> String { fill(tr(key), args) }

#[derive(Default, Serialize, Deserialize)]
struct UiSettings {
    #[serde(default)]
    language: Lang,
}

fn path() -> std::path::PathBuf { crate::project::config_dir().join("ui_settings.json") }
fn load_from(p: &Path) -> Lang {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<UiSettings>(&s).ok()).unwrap_or_default().language
}
fn save_to(p: &Path, language: Lang) -> anyhow::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    crate::project::write_atomic(p, serde_json::to_string(&UiSettings { language })?.as_bytes())
}
pub fn load() { set(load_from(&path())); }
pub fn save(lang: Lang) -> anyhow::Result<()> { save_to(&path(), lang) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_complete_in_five_languages() {
        let mut keys = std::collections::HashSet::new();
        for line in STRINGS.lines() {
            let f: Vec<&str> = line.split('|').collect();
            assert_eq!(f.len(), 6, "{line}");
            assert!(keys.insert(f[0]), "chiave doppia: {}", f[0]);
            let holes = normalize(f[1]).matches("{}").count();
            for text in &f[1..] {
                assert!(!text.is_empty(), "traduzione mancante: {}", f[0]);
                assert_eq!(normalize(text).matches("{}").count(), holes, "segnaposto: {}", f[0]);
            }
        }
    }

    #[test]
    fn every_key_used_in_the_sources_exists() {
        let sources = [include_str!("../gui.rs"), include_str!("../config.rs"), include_str!("../toggle.rs"), include_str!("../clipart.rs"), include_str!("../print.rs"), include_str!("../usertpl.rs")];
        for src in sources {
            for marker in ["i18n::tr(\"", "i18n::trf(\"", "\"clip."] {
                for (i, _) in src.match_indices(marker) {
                    let start = i + if marker == "\"clip." { 1 } else { marker.len() };
                    let key = src[start..].split('"').next().unwrap_or_default();
                    assert!(TABLE.contains_key(key), "chiave sconosciuta: {key}");
                }
            }
        }
    }

    #[test]
    fn fallback_order_and_unknown_key() {
        let row = ["ciao".to_string(), "hello".into(), String::new(), String::new(), "hallo".into()];
        assert_eq!(pick(&row, Lang::De), Some("hallo"));
        assert_eq!(pick(&row, Lang::Fr), Some("hello"));
        let only_it = ["ciao".to_string(), String::new(), String::new(), String::new(), String::new()];
        assert_eq!(pick(&only_it, Lang::Es), Some("ciao"));
        assert_eq!(lookup(Lang::De, "non.esiste"), "non.esiste");
        assert_eq!(lookup(Lang::En, "menu.edit.redo"), "Redo");
        assert_eq!(fill("{} di {}", &[&1, &2]), "1 di 2");
    }

    #[test]
    fn all_translations_have_glyphs() {
        let ctx = eframe::egui::Context::default();
        crate::ui_fonts::install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        let chars: std::collections::BTreeSet<char> = STRINGS.chars().chain(Lang::ALL.iter().flat_map(|l| l.name().chars()))
            .chain("çñüéßœ¿".chars()).filter(|c| !c.is_control()).collect();
        let missing: Vec<char> = ctx.fonts(|f| chars.into_iter()
            .filter(|c| !f.has_glyph(&eframe::egui::FontId::proportional(14.0), *c)).collect());
        assert!(missing.is_empty(), "glifi mancanti: {missing:?}");
    }

    #[test]
    fn preference_roundtrip_defaults_to_italian() -> anyhow::Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("s/ui_settings.json");
        assert_eq!(load_from(&p), Lang::It);
        for lang in Lang::ALL {
            save_to(&p, lang)?;
            assert_eq!(load_from(&p), lang);
        }
        std::fs::write(&p, "{}")?;
        assert_eq!(load_from(&p), Lang::It);
        Ok(())
    }

    #[test]
    fn project_format_has_no_ui_language() -> anyhow::Result<()> {
        // la lingua UI sta solo in ui_settings.json: i progetti non cambiano
        let json = serde_json::to_value(crate::config::AppConfig::default())?;
        assert!(json.get("language").is_none() && json.get("ui_language").is_none());
        assert!(json.pointer("/calendar/language").is_some() || json.get("calendar").is_some());
        Ok(())
    }
}
