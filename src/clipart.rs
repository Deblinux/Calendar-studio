//! Clipart del Custom Canvas: libreria vettoriale offline e file SVG/PNG locali.
use crate::config::{Block, BlockKind, BlockStyle, RectNorm};
use image::{imageops, RgbaImage};
use resvg::{tiny_skia, usvg};
use std::path::Path;

const PREFIX: &str = "builtin:";
/// Oltre questa dimensione un file importato viene ignorato.
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// (id, nome, contenuto SVG su viewBox 100×100)
pub const LIBRARY: &[(&str, &str, &str)] = &[
    ("cuore", "clip.cuore", r##"<path fill="#E5484D" d="M50 90C20 68 6 52 6 33 6 19 17 10 29 10c9 0 17 5 21 13 4-8 12-13 21-13 12 0 23 9 23 23 0 19-14 35-44 57z"/>"##),
    ("stella", "clip.stella", r##"<path fill="#F5B700" d="M50 4l12 31 34 2-26 21 9 33-29-18-29 18 9-33L4 37l34-2z"/>"##),
    ("sole", "clip.sole", r##"<g stroke="#F59E0B" stroke-width="7" stroke-linecap="round"><path d="M50 4v14M50 82v14M4 50h14M82 50h14M18 18l10 10M72 72l10 10M82 18L72 28M28 72L18 82"/></g><circle cx="50" cy="50" r="23" fill="#FBBF24"/>"##),
    ("fiore", "clip.fiore", r##"<g fill="#EC4899"><circle cx="50" cy="24" r="18"/><circle cx="75" cy="42" r="18"/><circle cx="65" cy="72" r="18"/><circle cx="35" cy="72" r="18"/><circle cx="25" cy="42" r="18"/></g><circle cx="50" cy="50" r="15" fill="#FDE047"/>"##),
    ("palloncino", "clip.palloncino", r##"<ellipse cx="50" cy="36" rx="28" ry="33" fill="#3B82F6"/><path fill="#3B82F6" d="M50 66l-7 10h14z"/><path fill="none" stroke="#475569" stroke-width="2.5" d="M50 76c-12 8 12 12 0 22"/>"##),
    ("albero", "clip.albero", r##"<rect x="43" y="74" width="14" height="22" fill="#92400E"/><path fill="#15803D" d="M50 4l24 30H62l20 26H66l20 22H14l20-22H18l20-26H26z"/>"##),
    ("neve", "clip.neve", r##"<g stroke="#38BDF8" stroke-width="6" stroke-linecap="round" fill="none"><path d="M50 8v84M14 29l72 42M14 71l72-42M38 12l12 12 12-12M38 88l12-12 12 12"/></g>"##),
    ("regalo", "clip.regalo", r##"<rect x="14" y="40" width="72" height="54" fill="#DC2626"/><rect x="9" y="28" width="82" height="17" fill="#EF4444"/><rect x="43" y="28" width="14" height="66" fill="#FDE047"/><path fill="none" stroke="#FDE047" stroke-width="7" d="M50 28C25 2 14 26 50 28 86 26 75 2 50 28z"/>"##),
    ("luna", "clip.luna", r##"<path fill="#6366F1" d="M62 6a45 45 0 1 0 32 66A38 38 0 0 1 62 6z"/>"##),
    ("foglia", "clip.foglia", r##"<path fill="#65A30D" d="M12 88C10 40 40 10 92 10 92 62 60 92 12 88z"/><path stroke="#365314" stroke-width="4" fill="none" d="M10 92L70 32"/>"##),
    ("nuvola", "clip.nuvola", r##"<path fill="#93C5FD" d="M26 78a20 20 0 0 1 0-40 26 26 0 0 1 49-5 23 23 0 0 1 2 45z"/>"##),
    ("corona", "clip.corona", r##"<path fill="#D97706" d="M10 80L6 26l24 22 20-34 20 34 24-22-4 54z"/><rect x="10" y="83" width="80" height="10" fill="#B45309"/>"##),
];

pub fn builtin_id(name: &str) -> String { format!("{PREFIX}{name}") }

/// Disegna l'SVG adattato (contain) e centrato in un riquadro `w`×`h`.
fn render_svg(data: &[u8], w: u32, h: u32) -> Option<RgbaImage> {
    let mut opt = usvg::Options::default();
    // un SVG importato non deve leggere altri file
    opt.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_data(data, &opt).ok()?;
    let mut pix = tiny_skia::Pixmap::new(w, h)?;
    let size = tree.size();
    let s = (w as f32 / size.width()).min(h as f32 / size.height());
    let t = tiny_skia::Transform::from_row(s, 0.0, 0.0, s, (w as f32 - size.width() * s) / 2.0, (h as f32 - size.height() * s) / 2.0);
    resvg::render(&tree, t, &mut pix.as_mut());
    let raw = pix.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    RgbaImage::from_raw(w, h, raw)
}

/// Immagine della clipart; `None` se sconosciuta, mancante o non leggibile.
pub fn rasterize(source: &str, w: u32, h: u32) -> Option<RgbaImage> {
    let (w, h) = (w.clamp(1, 8192), h.clamp(1, 8192));
    if let Some(name) = source.strip_prefix(PREFIX) {
        let body = LIBRARY.iter().find(|c| c.0 == name)?.2;
        return render_svg(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">{body}</svg>"#).as_bytes(), w, h);
    }
    let path = Path::new(source);
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES { return None; }
    let data = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")) { return render_svg(&data, w, h); }
    let img = image::load_from_memory(&data).ok()?.resize(w, h, imageops::FilterType::Triangle).to_rgba8();
    let mut out = RgbaImage::new(w, h);
    imageops::overlay(&mut out, &img, i64::from((w - img.width().min(w)) / 2), i64::from((h - img.height().min(h)) / 2));
    Some(out)
}

/// Aggiunge una clipart sopra gli altri blocchi; `page_ratio` = larghezza/altezza pagina.
pub fn add(blocks: &mut Vec<Block>, source: String, page_ratio: f32) -> usize {
    let n = blocks.iter().filter(|b| b.kind == BlockKind::Clipart).count() as f32;
    let off = (n * 0.04) % 0.4;
    let w = 0.2;
    blocks.push(Block {
        id: crate::textblocks::unique_id(blocks, "clip"), kind: BlockKind::Clipart,
        rect_norm: RectNorm { x: 0.2 + off, y: 0.2 + off, w, h: (w * page_ratio).clamp(0.02, 0.4) },
        z: blocks.iter().map(|b| b.z).max().unwrap_or(0).saturating_add(1), month: None, month_offset: 0, year_offset: 0,
        style: BlockStyle { clipart: source, rounded: 0.0, ..BlockStyle::default() },
    });
    blocks.len() - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AnnualMonths, AppConfig, Template};
    use crate::render::monthly::render_custom_canvas;

    fn visible(i: &RgbaImage) -> usize { i.pixels().filter(|p| p[3] > 0).count() }

    #[test]
    fn library_and_local_files_render() -> anyhow::Result<()> {
        for (id, ..) in LIBRARY {
            assert!(rasterize(&builtin_id(id), 64, 64).is_some_and(|i| visible(&i) > 100), "{id}");
        }
        let d = tempfile::tempdir()?;
        let svg = d.path().join("a.svg");
        std::fs::write(&svg, r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="red"/></svg>"#)?;
        let png = d.path().join("a.png");
        RgbaImage::from_pixel(4, 2, image::Rgba([0, 255, 0, 255])).save(&png)?;
        for p in [&svg, &png] { assert!(rasterize(&p.display().to_string(), 40, 40).is_some_and(|i| visible(&i) > 0)); }
        std::fs::write(&svg, "non è un svg")?;
        assert!(rasterize(&svg.display().to_string(), 40, 40).is_none());
        assert!(rasterize("/non/esiste.png", 40, 40).is_none());
        Ok(())
    }

    #[test]
    fn roundtrip_toggle_preset_opacity_and_rotation() -> anyhow::Result<()> {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::CustomCanvas);
        cfg.custom_blocks = crate::config::default_custom_blocks();
        cfg.calendar.months = 12;
        cfg.page.dpi = 60;
        let draw = |c: &AppConfig| render_custom_canvas(c, 2026, 1).map(|p| p.into_raw());
        let empty = draw(&cfg)?;
        let i = add(&mut cfg.custom_blocks, builtin_id("stella"), 0.7);
        let full = draw(&cfg)?;
        assert!(full != empty);
        cfg.custom_blocks[i].style.opacity = 0.0;
        assert!(draw(&cfg)? == empty);
        cfg.custom_blocks[i].style.opacity = 0.5;
        cfg.custom_blocks[i].style.rot = 30.0;
        let tilted = draw(&cfg)?;
        assert!(tilted != full && tilted != empty);
        let clip = cfg.custom_blocks[i].clone();
        let back: AppConfig = serde_json::from_str(&serde_json::to_string(&cfg)?)?;
        assert!(back.custom_blocks.contains(&clip));
        let old: BlockStyle = serde_json::from_str("{}")?;
        assert!(old.clipart.is_empty() && old.opacity == 1.0);
        cfg.set_canvas_annual(true, 0);
        cfg.calendar.annual_months = AnnualMonths::Bottom;
        cfg.relayout_canvas();
        assert!(cfg.custom_blocks.contains(&clip));
        cfg.set_canvas_annual(false, 0);
        for t in [Template::CanvasGen(3), Template::MonthlyWall, Template::CustomCanvas] {
            cfg.apply_template(t);
            assert_eq!(cfg.custom_blocks.iter().filter(|b| **b == clip).count(), 1, "{t:?}");
        }
        Ok(())
    }
}
