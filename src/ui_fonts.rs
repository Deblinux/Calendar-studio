//! Font dell'interfaccia egui: un'unica definizione per GUI e test.
use eframe::egui;

/// Solo i font incorporati in egui (feature `default_fonts`): nessun font di sistema.
pub fn definitions() -> egui::FontDefinitions { egui::FontDefinitions::default() }

pub fn install(ctx: &egui::Context) { ctx.set_fonts(definitions()); }

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// Sorgenti che forniscono testi all'interfaccia.
    const SOURCES: &[&str] = &[
        include_str!("gui.rs"), include_str!("config.rs"), include_str!("toggle.rs"), include_str!("canvas_annual.rs"),
        include_str!("textblocks.rs"), include_str!("clipart.rs"), include_str!("print.rs"), include_str!("usertpl.rs"),
        include_str!("project.rs"), include_str!("render/varianti.rs"), include_str!("render/tinte.rs"), include_str!("render/catalogo.rs"),
    ];
    /// Simboli che possono mancare: selettori invisibili di variante.
    const ALLOWED_MISSING: &[char] = &['\u{FE0E}', '\u{FE0F}'];

    /// Caratteri non ASCII dei letterali stringa/char; salta commenti e markup SVG.
    fn literal_symbols(src: &str, out: &mut BTreeSet<char>) {
        let c: Vec<char> = src.chars().collect();
        let at = |i: usize| c.get(i).copied().unwrap_or('\0');
        let mut i = 0;
        while i < c.len() {
            if at(i) == '/' && at(i + 1) == '/' {
                while i < c.len() && at(i) != '\n' { i += 1; }
            } else if at(i) == '/' && at(i + 1) == '*' {
                i += 2;
                while i < c.len() && !(at(i) == '*' && at(i + 1) == '/') { i += 1; }
                i += 2;
            } else if at(i) == '\'' && (at(i + 1) == '\\' || at(i + 2) == '\'') {
                i += 1;
                let ch = read_char(&c, &mut i);
                out.extend(ch.filter(|c| !c.is_ascii()));
                while i < c.len() && at(i) != '\'' { i += 1; }
                i += 1;
            } else if at(i) == '"' {
                // stringa grezza: r"..", r#".."#
                let mut hashes = 0;
                while i > hashes && at(i - 1 - hashes) == '#' { hashes += 1; }
                let raw = i > hashes && at(i - 1 - hashes) == 'r';
                i += 1;
                let mut text = String::new();
                while i < c.len() {
                    if at(i) == '"' && (!raw || (1..=hashes).all(|k| at(i + k) == '#')) { break; }
                    if raw { text.push(at(i)); i += 1; } else { text.extend(read_char(&c, &mut i)); }
                }
                i += 1;
                if !text.trim_start().starts_with('<') { out.extend(text.chars().filter(|c| !c.is_ascii())); }
            } else {
                i += 1;
            }
        }
    }

    /// Legge un carattere (anche `\u{..}`) e avanza; gli altri escape sono ASCII.
    fn read_char(c: &[char], i: &mut usize) -> Option<char> {
        let first = *c.get(*i)?;
        *i += 1;
        if first != '\\' { return Some(first); }
        let esc = *c.get(*i)?;
        *i += 1;
        if esc != 'u' { return None; }
        let hex: String = c.get(*i + 1..)?.iter().take_while(|c| **c != '}').collect();
        *i += hex.len() + 2;
        u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
    }

    /// Rimuove i moduli di test: le loro stringhe non compaiono nella GUI.
    fn without_tests(src: &str) -> String {
        let mut parts = src.split("#[cfg(test)]\nmod ");
        let mut out = parts.next().unwrap_or_default().to_string();
        for p in parts { out.push_str(p.split_once("\n}\n").map_or("", |x| x.1)); }
        out
    }

    fn missing(symbols: &BTreeSet<char>) -> Vec<String> {
        let ctx = egui::Context::default();
        install(&ctx);
        let _ = ctx.run(Default::default(), |_| {});
        ctx.fonts(|f| symbols.iter()
            .filter(|c| !ALLOWED_MISSING.contains(c) && !f.has_glyph(&egui::FontId::proportional(14.0), **c))
            .map(|c| format!("U+{:04X} {c}", u32::from(*c))).collect())
    }

    #[test]
    fn ui_symbols_exist_in_fonts() {
        let mut symbols = BTreeSet::new();
        for s in SOURCES { literal_symbols(&without_tests(s), &mut symbols); }
        // i testi tradotti vivono nella tabella i18n
        symbols.extend(crate::i18n::STRINGS.chars().filter(|c| !c.is_ascii()));
        assert!(symbols.contains(&'📐'), "estrazione dei letterali non funzionante");
        let m = missing(&symbols);
        assert!(m.is_empty(), "glifi mancanti: {m:?}");
    }

    #[test]
    fn extractor_and_check_detect_only_real_symbols() {
        let mut s = BTreeSet::new();
        literal_symbols("// ▲\n/* ▼ */ let a = \"è\\u{2B06}\"; let b = '⏴'; fn f<'a>() {} let v = r#\"<svg>é</svg>\"#;", &mut s);
        assert_eq!(s, ['è', '⬆', '⏴'].into());
        assert_eq!(missing(&['\u{10FFFD}', '\u{FE0F}'].into()).len(), 1);
    }
}
