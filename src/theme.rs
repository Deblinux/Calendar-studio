//! Tema chiaro/scuro dell'interfaccia (il foglio calendario non ne è toccato).
use eframe::egui::{self, Color32 as C, Rounding, Stroke};
use std::path::Path;

pub struct Pal {
    pub canvas: C, pub side: C, pub card: C, pub border: C, pub text: C, pub muted: C,
    pub accent: C, pub hover: C, pub pressed: C, pub desk: C, pub sel_bg: C, pub placeholder: C,
    pub sheet_edge: C, pub ok: C, pub err: C,
}

const fn rgb(v: u32) -> C { C::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

pub const LIGHT: Pal = Pal {
    canvas: rgb(0xF2F4F7), side: rgb(0xFFFFFF), card: rgb(0xFFFFFF), border: rgb(0xDFE3EA), text: rgb(0x1F2937), muted: rgb(0x6B7280),
    accent: rgb(0x4F46E5), hover: rgb(0xEEF0FF), pressed: rgb(0x4338CA), desk: rgb(0xE8ECF1), sel_bg: rgb(0xEEF0FF),
    placeholder: rgb(0xDCDCDC), sheet_edge: rgb(0x788291), ok: rgb(0x1E783C), err: rgb(0xC81E1E),
};
pub const DARK: Pal = Pal {
    canvas: rgb(0x0F131A), side: rgb(0x161B24), card: rgb(0x1E2532), border: rgb(0x2C3648), text: rgb(0xE8EEF8), muted: rgb(0x9AA6BC),
    accent: rgb(0x4F7CFF), hover: rgb(0x2A3550), pressed: rgb(0x3A62D9), desk: rgb(0x0F131A), sel_bg: rgb(0x223052),
    placeholder: rgb(0x2C3648), sheet_edge: rgb(0x8793AB), ok: rgb(0x5FD38A), err: rgb(0xFF7B7B),
};

pub fn pal(dark: bool) -> &'static Pal { if dark { &DARK } else { &LIGHT } }
pub fn of(ui: &egui::Ui) -> &'static Pal { pal(ui.visuals().dark_mode) }

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = pal(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let r = Rounding::same(8.0);
    v.panel_fill = p.canvas;
    v.window_fill = p.side;
    v.extreme_bg_color = p.card;
    v.faint_bg_color = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_rounding = Rounding::same(10.0);
    v.menu_rounding = r;
    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0_f32, C::WHITE);
    v.hyperlink_color = p.accent;
    let set = |w: &mut egui::style::WidgetVisuals, fill: C, edge: C, fg: C| {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, edge);
        w.fg_stroke = Stroke::new(1.0_f32, fg);
        w.rounding = r;
    };
    set(&mut v.widgets.noninteractive, p.side, p.border, p.text);
    set(&mut v.widgets.inactive, p.card, p.border, p.text);
    set(&mut v.widgets.hovered, p.hover, p.accent, p.text);
    // il colore di `active` è anche quello di `strong`: deve restare leggibile sullo sfondo
    set(&mut v.widgets.active, p.hover, p.pressed, p.text);
    v.widgets.open = v.widgets.hovered;
    ctx.set_visuals(v);
}

fn pref_path() -> std::path::PathBuf { crate::project::config_dir().join("ui_theme") }
fn load_from(p: &Path) -> bool { std::fs::read_to_string(p).is_ok_and(|s| s.trim() == "dark") }
fn save_to(p: &Path, dark: bool) -> anyhow::Result<()> {
    if let Some(d) = p.parent() { std::fs::create_dir_all(d)?; }
    crate::project::write_atomic(p, if dark { b"dark" } else { b"light" })
}
pub fn load() -> bool { load_from(&pref_path()) }
pub fn save(dark: bool) -> anyhow::Result<()> { save_to(&pref_path(), dark) }

#[cfg(test)]
mod tests {
    #[test]
    fn strong_text_is_readable_in_both_themes() {
        for dark in [false, true] {
            let ctx = eframe::egui::Context::default();
            super::apply(&ctx, dark);
            let v = ctx.style().visuals.clone();
            let sum = |c: eframe::egui::Color32| i32::from(c.r()) + i32::from(c.g()) + i32::from(c.b());
            assert!((sum(v.strong_text_color()) - sum(v.window_fill)).abs() > 300, "dark={dark}");
        }
    }

    #[test]
    fn preference_roundtrip() -> anyhow::Result<()> {
        let d = tempfile::tempdir()?;
        let p = d.path().join("sub/ui_theme");
        assert!(!super::load_from(&p));
        super::save_to(&p, true)?;
        assert!(super::load_from(&p));
        super::save_to(&p, false)?;
        assert!(!super::load_from(&p));
        Ok(())
    }
}
