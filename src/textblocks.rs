//! Blocchi di testo liberi del Custom Canvas.
use crate::config::{Block, BlockKind, BlockStyle, RectNorm};

/// Testo aggiunto dall'utente (`txtN`, o `bN…` dei progetti precedenti): sopravvive a preset e layout.
pub fn is_user_text(b: &Block) -> bool {
    b.kind == BlockKind::Text
        && (b.id.starts_with("txt") || b.id.strip_prefix('b').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())))
}

/// Primo ID libero `{prefix}{n}`.
pub fn unique_id(blocks: &[Block], prefix: &str) -> String {
    (1..).map(|n| format!("{prefix}{n}")).find(|id| blocks.iter().all(|b| b.id != *id)).unwrap_or_default()
}

fn top_z(blocks: &[Block]) -> i32 { blocks.iter().map(|b| b.z).max().unwrap_or(0).saturating_add(1) }

/// Aggiunge un testo sopra tutti i blocchi; restituisce l'indice.
pub fn add_text(blocks: &mut Vec<Block>) -> usize {
    let n = blocks.iter().filter(|b| is_user_text(b)).count() as f32;
    let off = (n * 0.06) % 0.6;
    blocks.push(Block {
        id: unique_id(blocks, "txt"), kind: BlockKind::Text, rect_norm: RectNorm { x: 0.15, y: 0.1 + off, w: 0.5, h: 0.08 },
        z: top_z(blocks), month: None, month_offset: 0, year_offset: 0,
        style: BlockStyle { text: "Testo".into(), ..BlockStyle::default() },
    });
    blocks.len() - 1
}

/// Duplica un testo con nuovo ID e leggero scostamento.
pub fn duplicate_text(blocks: &mut Vec<Block>, i: usize) -> Option<usize> {
    let mut b = blocks.get(i).filter(|b| b.kind == BlockKind::Text)?.clone();
    b.id = unique_id(blocks, "txt");
    b.z = top_z(blocks);
    b.rect_norm.x = (b.rect_norm.x + 0.03).min(1.0 - b.rect_norm.w).max(0.0);
    b.rect_norm.y = (b.rect_norm.y + 0.03).min(1.0 - b.rect_norm.h).max(0.0);
    blocks.push(b);
    Some(blocks.len() - 1)
}

/// Font di sistema (.ttf/.otf), elencati una sola volta.
pub fn system_fonts() -> &'static [(String, String)] {
    static FONTS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    fn scan(dir: &std::path::Path, depth: u8, out: &mut Vec<(String, String)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for p in rd.flatten().map(|e| e.path()) {
            if p.is_dir() {
                if depth < 4 { scan(&p, depth + 1, out); }
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")) {
                if let Some(n) = p.file_stem().and_then(|s| s.to_str()) { out.push((n.to_string(), p.display().to_string())); }
            }
        }
    }
    FONTS.get_or_init(|| {
        let mut v = Vec::new();
        scan(std::path::Path::new("/usr/share/fonts"), 0, &mut v);
        scan(std::path::Path::new("/usr/local/share/fonts"), 0, &mut v);
        v.sort();
        v.dedup_by(|a, b| a.0 == b.0);
        v
    })
}

/// Elementi aggiunti dall'utente (testi e clipart): vanno conservati tra layout e preset.
pub fn is_user_block(b: &Block) -> bool { b.kind == BlockKind::Clipart || is_user_text(b) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AppConfig, Template};
    use crate::render::monthly::render_custom_canvas;

    fn canvas() -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::CustomCanvas);
        cfg.custom_blocks = crate::config::default_custom_blocks();
        cfg.calendar.months = 12;
        cfg.page.dpi = 60;
        cfg
    }

    #[test]
    fn unique_ids_after_delete_and_duplicate() {
        let mut b = Vec::new();
        add_text(&mut b);
        add_text(&mut b);
        b.remove(0);
        add_text(&mut b);
        duplicate_text(&mut b, 0);
        let ids: std::collections::HashSet<_> = b.iter().map(|x| x.id.clone()).collect();
        assert_eq!(ids.len(), b.len());
        assert!(b.iter().all(is_user_text));
    }

    #[test]
    fn old_projects_load_and_style_roundtrips() -> anyhow::Result<()> {
        let old: BlockStyle = serde_json::from_str(r#"{"text":"a"}"#)?;
        assert!(!old.bold && !old.italic && !old.strike && old.font_path.is_empty());
        let s = BlockStyle { bold: true, italic: true, strike: true, font_path: "/x.ttf".into(), ..old };
        assert_eq!(serde_json::from_str::<BlockStyle>(&serde_json::to_string(&s)?)?, s);
        Ok(())
    }

    #[test]
    fn each_style_changes_pixels_and_missing_font_falls_back() -> anyhow::Result<()> {
        let mut cfg = canvas();
        cfg.multi_scheme = Some(0);
        let i = add_text(&mut cfg.custom_blocks);
        let draw = |c: &AppConfig| render_custom_canvas(c, 2026, 1).map(|p| p.into_raw());
        let base = draw(&cfg)?;
        cfg.custom_blocks[i].style.font_path = "/non/esiste.ttf".into();
        assert!(draw(&cfg)? == base);
        let edits: [fn(&mut BlockStyle); 4] = [|s| s.bold = true, |s| s.italic = true, |s| s.strike = true, |s| s.text_color = "#FF0000".into()];
        for edit in edits {
            let mut c = cfg.clone();
            edit(&mut c.custom_blocks[i].style);
            assert!(draw(&c)? != base);
        }
        Ok(())
    }

    #[test]
    fn texts_survive_period_toggle_and_preset_change() {
        let mut cfg = canvas();
        let i = add_text(&mut cfg.custom_blocks);
        cfg.set_canvas_annual(true, 0);
        let a = cfg.custom_blocks.iter().position(|b| b.id == "txt1").expect("testo in annuale");
        cfg.custom_blocks[a].style.text = "modificato".into();
        cfg.calendar.annual_months = crate::config::AnnualMonths::Top;
        cfg.relayout_canvas();
        cfg.set_canvas_annual(false, 0);
        let t: Vec<_> = cfg.custom_blocks.iter().filter(|b| is_user_text(b)).collect();
        assert_eq!((t.len(), t[0].style.text.as_str(), t[0].rect_norm), (1, "modificato", RectNorm { x: 0.15, y: 0.1, w: 0.5, h: 0.08 }));
        assert!(i < cfg.custom_blocks.len());
        for preset in [Template::TintaCanvasNotteGioiello, Template::CanvasGen(7), Template::MonthlyWall, Template::CustomCanvas] {
            cfg.apply_template(preset);
            assert_eq!(cfg.custom_blocks.iter().filter(|b| is_user_text(b)).count(), 1, "{preset:?}");
        }
        // collisione di ID: nessun testo perso
        let mut other = cfg.custom_blocks.iter().find(|b| is_user_text(b)).cloned().expect("testo");
        other.style.text = "altro".into();
        cfg.keep_texts(vec![other]);
        assert_eq!(cfg.custom_blocks.iter().filter(|b| is_user_text(b)).count(), 2);
        // testo eliminato in annuale: non ricompare
        cfg.set_canvas_annual(true, 0);
        cfg.custom_blocks.retain(|b| !is_user_text(b));
        cfg.set_canvas_annual(false, 0);
        assert!(!cfg.custom_blocks.iter().any(is_user_text));
    }
}
