use crate::calendar::{add_months, build_holidays, build_month_grid, month_name, weekday_headers};
use chrono::Datelike;
use crate::config::{AnnualMonths, AppConfig, PhotoSlotPreset, Template};
use crate::render::util::{
    blend_rect, draw_centered_text, draw_line_h, draw_line_v, draw_photo_placeholder, draw_shadow, draw_text, draw_text_shadow, draw_text_w, fill_gradient_rrect, fill_rrect,
    fit_text, fit_text_scaled, load_font, make_background, place_photo_path, rgba, round_corners, snapshot, stroke_rrect, text_size, clamp_safe,
};
use anyhow::Result;
use image::{Rgba, RgbaImage};

#[derive(Debug, Clone, Copy)]
pub struct SlotRect {
    pub x: f32, pub y: f32, pub w: f32, pub h: f32, // normalized 0..1 in page coords
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind { PhotoMain }

#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub kind: SlotKind,
    pub rect: SlotRect,
    pub month: Option<u32>, // for per-month photo assignment
}

// ---- unità: tutte le misure di layout sono in mm -> px, così preview (96 DPI) ed export (300 DPI) coincidono ----
fn mm(cfg: &AppConfig, v: f32) -> f32 { v / 25.4 * cfg.page.dpi.max(1) as f32 }
fn page_mm_h(cfg: &AppConfig) -> f32 { let (_, h) = cfg.page.pixel_size(); h as f32 * 25.4 / cfg.page.dpi.max(1) as f32 }
fn is_annual(cfg: &AppConfig) -> bool { cfg.calendar.template.is_annual() }
fn with_alpha(mut c: Rgba<u8>, a: u8) -> Rgba<u8> { c[3] = a; c }

fn rad(cfg: &AppConfig, k: f32) -> f32 { mm(cfg, cfg.style.corner_mm * k) }
fn shadow(cfg: &AppConfig, canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, r: f32) {
    if cfg.style.shadows { draw_shadow(canvas, x, y, w, h, r, mm(cfg, 1.8)); }
}

fn header_title_px(cfg: &AppConfig) -> f32 { mm(cfg, clamp_safe(page_mm_h(cfg) * 0.03, 3.5, 9.0)) }
/// Altezza (px) della fascia dedicata al titolo `Calendario <anno>` (solo template annuali).
fn header_h_px(cfg: &AppConfig) -> f32 { header_title_px(cfg) * 1.7 }

fn inner_norm(cfg: &AppConfig) -> SlotRect {
    let (w, h) = cfg.page.pixel_size();
    let (w, h) = (w as f32, h as f32);
    let mx = clamp_safe(mm(cfg, cfg.page.margin_mm) / w, 0.0, 0.2);
    let my = clamp_safe(mm(cfg, cfg.page.margin_mm) / h, 0.0, 0.2);
    SlotRect { x: mx, y: my, w: (1.0 - 2.0 * mx).max(0.1), h: (1.0 - 2.0 * my).max(0.1) }
}

/// Area contenuto: area interna ai margini, meno la fascia titolo nei template annuali.
pub fn content_norm(cfg: &AppConfig) -> SlotRect {
    let n = inner_norm(cfg);
    if !is_annual(cfg) { return n; }
    let (_, h) = cfg.page.pixel_size();
    let hh = (header_h_px(cfg) + mm(cfg, 2.0)) / h.max(1) as f32;
    SlotRect { x: n.x, y: n.y + hh, w: n.w, h: (n.h - hh).max(0.1) }
}

/// Interseca `r` con `b` (rect nulli restano nulli).
fn clamp_rect(r: SlotRect, b: SlotRect) -> SlotRect {
    if r.w <= 0.0 || r.h <= 0.0 { return r; }
    let x0 = clamp_safe(r.x, b.x, b.x + b.w);
    let y0 = clamp_safe(r.y, b.y, b.y + b.h);
    let x1 = clamp_safe(r.x + r.w, b.x, b.x + b.w);
    let y1 = clamp_safe(r.y + r.h, b.y, b.y + b.h);
    SlotRect { x: x0, y: y0, w: (x1 - x0).max(0.0), h: (y1 - y0).max(0.0) }
}

/// Normalized photo rect shared by renderer and GUI hit-testing (sempre dentro i margini pagina).
pub fn photo_slot(cfg: &AppConfig, year: i32, month: u32) -> SlotRect {
    let _ = (year, month);
    let s = &cfg.photo_slot;
    let inner = inner_norm(cfg);
    if s.preset == PhotoSlotPreset::Custom {
        return clamp_rect(SlotRect { x: s.x, y: s.y, w: s.w.max(0.01), h: s.h.max(0.01) }, inner);
    }
    let n = content_norm(cfg);
    if let Some((r, _)) = crate::render::varianti::photo_slots(cfg, month, 0).first() { return *r; }
    if crate::render::varianti::spec(cfg.calendar.template).is_some() { return SlotRect { x: n.x, y: n.y, w: 0.0, h: 0.0 }; }
    if cfg.style.full_bleed && s.preset == PhotoSlotPreset::Center && matches!(cfg.calendar.template, Template::MonthlyWall | Template::DeskMonthly) {
        return SlotRect { x: 0.0, y: 0.0, w: 1.0, h: n.y + n.h * 0.45 };
    }
    if s.preset == PhotoSlotPreset::NoPhoto { return SlotRect { x: n.x, y: n.y, w: 0.0, h: 0.0 }; }
    let (ix, iy, iw, ih) = (n.x, n.y, n.w, n.h);
    use PhotoSlotPreset::*;
    let r = match s.preset {
        Top => SlotRect { x: ix + iw * 0.03, y: iy + ih * 0.03, w: iw * 0.94, h: ih * 0.34 },
        Bottom => SlotRect { x: ix + iw * 0.03, y: iy + ih * 0.63, w: iw * 0.94, h: ih * 0.34 },
        Left => SlotRect { x: ix + iw * 0.03, y: iy + ih * 0.03, w: iw * 0.34, h: ih * 0.94 },
        Right => SlotRect { x: ix + iw * 0.63, y: iy + ih * 0.03, w: iw * 0.34, h: ih * 0.94 },
        Center | Custom | NoPhoto => match cfg.calendar.template {
            Template::AnnualWall | Template::DeskAnnual => match cfg.calendar.annual_months {
                AnnualMonths::Sides => SlotRect { x: ix + iw * 0.24, y: iy + ih * 0.04, w: iw * 0.52, h: ih * 0.92 },
                AnnualMonths::Top => SlotRect { x: ix + iw * 0.03, y: iy + ih * 0.50, w: iw * 0.94, h: ih * 0.46 },
                AnnualMonths::Bottom => SlotRect {
                    x: ix + iw * 0.03, y: iy + ih * 0.02,
                    w: iw * 0.94, h: if cfg.calendar.template == Template::DeskAnnual { ih * 0.28 } else { ih * 0.42 },
                },
            },
            Template::AnnualCard | Template::AnnualeNote | Template::PosterAnnuale | Template::OminoLogo
            | Template::MensileCelleFoto | Template::MensileOlandese | Template::MensileOlandeseFoto2 | Template::MensileColonna31
            | Template::Mensile2ColPromo | Template::MensileGrigliaMiniLaterali | Template::MensileSxNoteMini | Template::MensileAlmanacco3Col
            | Template::TavoloColonne | Template::Fratino | Template::PlannerMensile | Template::Trimestrale
            | Template::AnnualeTabella | Template::AnnualeFotoMesi | Template::AnnualeCollagelati
            | Template::AnnualeColonneGiorni | Template::OnePageColor | Template::OnePageCard | Template::CustomCanvas => SlotRect { x: ix, y: iy, w: 0.0, h: 0.0 },
            Template::MonthlyWall | Template::DeskMonthly => SlotRect { x: ix, y: iy, w: iw, h: ih * 0.45 },
            _ => SlotRect { x: ix, y: iy, w: 0.0, h: 0.0 },
        },
    };
    clamp_rect(r, inner)
}

fn photo_page_rect(cfg: &AppConfig) -> SlotRect {
    if cfg.style.full_bleed { SlotRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 } } else { content_norm(cfg) }
}

/// Pagina fisica `i`: con foto/griglia separate i pari sono foto, i dispari griglia.
pub fn render_page_at(cfg: &AppConfig, i: u32) -> Result<RgbaImage> {
    let (y, m) = cfg.page_ym(i);
    if let Some(s) = crate::render::varianti::spec(cfg.calendar.template) {
        return crate::render::varianti::render(cfg, s, y, m, i % s.sides(), s.weekly().then_some(i));
    }
    if !cfg.splits_photo() { return render_page(cfg, y, m); }
    if i % 2 == 0 {
        let (w, h) = cfg.page.pixel_size();
        let mut canvas = make_background(w, h, &cfg.style.background);
        let font = load_font(&cfg.style.font_path)?;
        draw_photo_box(cfg, &mut canvas, &font, photo_page_rect(cfg), Some(m));
        Ok(canvas)
    } else {
        let mut grid = cfg.clone();
        grid.photo_slot.preset = PhotoSlotPreset::NoPhoto;
        render_page(&grid, y, m)
    }
}

pub fn page_slots_at(cfg: &AppConfig, i: u32) -> Vec<Slot> {
    let (y, m) = cfg.page_ym(i);
    if let Some(s) = crate::render::varianti::spec(cfg.calendar.template) {
        return crate::render::varianti::photo_slots(cfg, m, i % s.sides()).into_iter()
            .map(|(rect, month)| Slot { kind: SlotKind::PhotoMain, rect, month: Some(month) }).collect();
    }
    if !cfg.splits_photo() { return page_slots(cfg, y, m); }
    if i % 2 != 0 { return Vec::new(); }
    vec![Slot { kind: SlotKind::PhotoMain, rect: photo_page_rect(cfg), month: Some(m) }]
}

pub(crate) fn rect_pixels(cfg: &AppConfig, r: SlotRect) -> (i32, i32, u32, u32) {
    let (w, h) = cfg.page.pixel_size();
    let (w, h) = (w as f32, h as f32);
    let x = clamp_safe((r.x * w).round(), 0.0, w - 1.0) as i32;
    let y = clamp_safe((r.y * h).round(), 0.0, h - 1.0) as i32;
    let wpx = (r.w * w).round().max(1.0) as u32;
    let hpx = (r.h * h).round().max(1.0) as u32;
    (x, y, wpx.min(w as u32 - x as u32), hpx.min(h as u32 - y as u32))
}

pub fn page_slots(cfg: &AppConfig, year: i32, month: u32) -> Vec<Slot> {
    if cfg.calendar.template == Template::AnnualCard { return Vec::new(); }
    let r = photo_slot(cfg, year, month);
    if r.w <= 0.01 || r.h <= 0.01 { return Vec::new(); }
    let m = if matches!(cfg.calendar.template, Template::MonthlyWall | Template::DeskMonthly) { Some(month) } else { None };
    vec![Slot { kind: SlotKind::PhotoMain, rect: r, month: m }]
}

/// Area left after placing the photo: largest of the four free bands.
fn complement_area(r: SlotRect, n: SlotRect) -> SlotRect {
    let nx = n.x + n.w;
    let ny = n.y + n.h;
    let rx = r.x + r.w;
    let ry = r.y + r.h;
    [
        SlotRect { x: n.x, y: n.y, w: (r.x - n.x).max(0.0), h: n.h },
        SlotRect { x: n.x, y: ry, w: n.w, h: (ny - ry).max(0.0) },
        SlotRect { x: rx, y: n.y, w: (nx - rx).max(0.0), h: n.h },
        SlotRect { x: n.x, y: n.y, w: n.w, h: (r.y - n.y).max(0.0) },
    ].into_iter().max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h))).unwrap_or(n)
}

fn band_area(r: SlotRect, n: SlotRect, top: bool) -> SlotRect {
    if top {
        SlotRect { x: n.x, y: n.y, w: n.w, h: (r.y - n.y).max(0.0) }
    } else {
        let ry = r.y + r.h;
        SlotRect { x: n.x, y: ry, w: n.w, h: (n.y + n.h - ry).max(0.0) }
    }
}

fn draw_panel(cfg: &AppConfig, canvas: &mut RgbaImage, r: SlotRect) {
    if !cfg.style.panel.enabled || r.w <= 0.01 || r.h <= 0.01 { return; }
    let (x, y, w, h) = rect_pixels(cfg, r);
    let rad = rad(cfg, 1.0);
    shadow(cfg, canvas, x, y, w, h, rad);
    fill_rrect(canvas, x, y, w, h, rad, rgba(&cfg.style.panel.color), cfg.style.panel.alpha);
    stroke_rrect(canvas, x, y, w, h, rad, with_alpha(rgba(&cfg.style.grid_color), 110), mm(cfg, 0.2).max(1.0));
}

fn draw_photo_box(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, r: SlotRect, month: Option<u32>) {
    if r.w <= 0.01 || r.h <= 0.01 { return; }
    let (x, y, w, h) = rect_pixels(cfg, r);
    let bleed = r.x <= 1e-4 && r.y <= 1e-4 && r.w >= 0.9999;
    let rd = if bleed { 0.0 } else { rad(cfg, 1.0) };
    let (mut px, mut py, mut pw, mut ph, mut prd) = (x, y, w, h, rd);
    if !bleed {
        shadow(cfg, canvas, x, y, w, h, rd);
        let f = mm(cfg, cfg.style.frame_mm).round() as i32;
        if f > 0 && f <= (w as i32) / 4 && f <= (h as i32) / 4 {
            // cornice pulita: passe-partout bianco attorno alla foto
            fill_rrect(canvas, x, y, w, h, rd, Rgba([255, 255, 255, 255]), 1.0);
            stroke_rrect(canvas, x, y, w, h, rd, with_alpha(rgba(&cfg.style.grid_color), 120), mm(cfg, 0.2).max(1.0));
            (px, py, pw, ph, prd) = (x + f, y + f, w - 2 * f as u32, h - 2 * f as u32, rd * 0.6);
        }
    }
    let orig = snapshot(canvas, px, py, pw, ph);
    let path = cfg.photo.path_for_month(month.unwrap_or(0));
    if path.is_some() {
        blend_rect(canvas, px, py, pw, ph, Rgba([230, 230, 230, 255]), 1.0);
        place_photo_path(canvas, &cfg.photo, path.map(|p| p.as_path()), px as i64, py as i64, pw, ph);
    } else {
        draw_photo_placeholder(canvas, px, py, pw, ph, rgba(&cfg.style.saturday_color));
        let hs = clamp_safe(ph as f32 * 0.05, mm(cfg, 3.0), mm(cfg, 8.0));
        let hint = fit_text(font, hs, "Clicca per inserire una foto", pw as i32 - mm(cfg, 6.0) as i32);
        let (tw, _) = text_size(font, hs, &hint);
        draw_text(canvas, font, px + (pw as i32 - tw) / 2, py + ph as i32 / 2 + (ph as f32 * 0.18) as i32, hs, Rgba([70, 90, 120, 230]), &hint);
    }
    round_corners(canvas, &orig, px, py, pw, ph, prd.round() as u32);
    if !bleed && cfg.style.frame_mm <= 0.0 {
        stroke_rrect(canvas, px, py, pw, ph, prd, with_alpha(rgba(&cfg.style.grid_color), 200), mm(cfg, 0.25).max(1.0));
    }
}

/// Fascia titolo dedicata (template annuali): badge arrotondato con padding reale, sopra l'area contenuto.
fn draw_header(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, year: i32) {
    let (w, h) = cfg.page.pixel_size();
    let n = inner_norm(cfg);
    let (ix, iy, iw) = ((n.x * w as f32).round() as i32, (n.y * h as f32).round() as i32, (n.w * w as f32).round() as i32);
    let ts = header_title_px(cfg);
    let hh = header_h_px(cfg).round() as i32;
    let text = if cfg.calendar.template == Template::AnnualWall { format!("Calendario {year}") } else { year.to_string() };
    let pad_x = (ts * 0.9) as i32;
    let text = fit_text(font, ts, &text, (iw - 2 * pad_x).max(10));
    let (tw, th) = text_size(font, ts, &text);
    let bw = (tw + 2 * pad_x).min(iw).max(1);
    let bx = ix + (iw - bw) / 2;
    let rad = hh as f32 * 0.3;
    shadow(cfg, canvas, bx, iy, bw as u32, hh as u32, rad);
    fill_gradient_rrect(canvas, bx, iy, bw as u32, hh as u32, rad, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    stroke_rrect(canvas, bx, iy, bw as u32, hh as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 150), mm(cfg, 0.2).max(1.0));
    super::util::draw_text_preset(canvas, font, bx + (bw - tw) / 2, iy + (hh - th) / 2, ts, rgba(&cfg.style.banner_text_color), &text, cfg.style.bold_titles, false, cfg.style.title_preset, rgba(&cfg.style.title_preset_color));
}

fn weekday_color(cfg: &AppConfig, idx_mon0: u32, header: bool) -> Rgba<u8> {
    if cfg.calendar.highlight_weekends && idx_mon0 == 6 { rgba(&cfg.style.sunday_color) }
    else if cfg.calendar.highlight_weekends && idx_mon0 == 5 { rgba(&cfg.style.saturday_color) }
    else if header { rgba(&cfg.style.header_color) }
    else { rgba(&cfg.style.text_color) }
}

fn day_color(cfg: &AppConfig, idx_mon0: u32, is_hol: bool) -> Rgba<u8> {
    if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) } else { weekday_color(cfg, idx_mon0, false) }
}

fn first_chars(s: &str, n: usize) -> String { s.chars().take(n).collect() }

pub fn render_page(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    match cfg.calendar.template {
        Template::AnnualWall => render_annual_wall(cfg, year),
        Template::AnnualCard => render_annual_card(cfg, year),
        Template::DeskAnnual => render_desk_annual(cfg, year),
        Template::MonthlyWall | Template::DeskMonthly => render_month_page(cfg, year, month),
        Template::AnnualeNote => crate::render::templates::annuale_note(cfg, year),
        Template::PosterAnnuale => crate::render::templates::poster_annuale(cfg, year),
        Template::MensileCelleFoto => crate::render::templates::mensile_celle_foto(cfg, year, month),
        Template::MensileOlandese => crate::render::templates::mensile_olandese(cfg, year, month, false),
        Template::MensileOlandeseFoto2 => crate::render::templates::mensile_olandese(cfg, year, month, true),
        Template::MensileColonna31 => crate::render::templates::mensile_colonna31(cfg, year, month),
        Template::Mensile2ColPromo => crate::render::templates::mensile_2col_promo(cfg, year, month),
        Template::MensileGrigliaMiniLaterali => crate::render::templates::mensile_griglia_mini_laterali(cfg, year, month),
        Template::MensileSxNoteMini => crate::render::templates::mensile_sx_note_mini(cfg, year, month),
        Template::MensileAlmanacco3Col => crate::render::templates::mensile_almanacco3col(cfg, year, month),
        Template::OminoLogo => crate::render::templates::omino_logo(cfg, year),
        Template::TavoloColonne => crate::render::templates::tavolo_colonne(cfg, year, month),
        Template::Fratino => crate::render::templates::fratino(cfg, year, month),
        Template::PlannerMensile => crate::render::extra::planner(cfg, year, month),
        Template::Trimestrale => crate::render::extra::trimestrale(cfg, year, month),
        Template::AnnualeTabella => crate::render::templates::annuale_tabella(cfg, year),
        Template::AnnualeFotoMesi => crate::render::templates::annuale_foto_mesi(cfg, year),
        Template::AnnualeCollagelati => crate::render::templates::annuale_collage_lati(cfg, year),
        Template::AnnualeColonneGiorni => crate::render::templates::annuale_colonne_giorni(cfg, year),
        Template::OnePageColor => crate::render::templates::one_page_color(cfg, year),
        Template::OnePageCard => crate::render::templates::one_page_card(cfg, year),
        Template::CustomCanvas => render_custom_canvas(cfg, year, month),
        v => {
            let s = crate::render::varianti::spec(v).ok_or_else(|| anyhow::anyhow!("template senza renderer"))?;
            crate::render::varianti::render(cfg, s, year, month, 0, None)
        }
    }
}

pub fn render_month_page(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = inner_norm(cfg);
    let pr = photo_slot(cfg, year, month);
    draw_photo_box(cfg, &mut canvas, &font, pr, Some(month));

    // Anno: overlay discreto (testo con ombra morbida) in alto a destra sulla foto
    if pr.w > 0.01 && pr.h > 0.01 {
        let (px, py, pw, _) = rect_pixels(cfg, pr);
        let pw_mm = pw as f32 * 25.4 / cfg.page.dpi.max(1) as f32;
        let ys = mm(cfg, clamp_safe(pw_mm * 0.045, 5.0, 10.0));
        let txt = year.to_string();
        let (tw, _) = text_size(&font, ys, &txt);
        let inset = mm(cfg, 4.0) as i32;
        draw_text_shadow(&mut canvas, &font, (px + pw as i32 - tw - inset).max(px), py + inset, ys, Rgba([255, 255, 255, 240]), &txt);
    }

    // Card sotto la foto
    let has_photo = pr.w > 0.01 && pr.h > 0.01;
    let area = if has_photo { band_area(pr, n, false) } else { n };
    draw_panel(cfg, &mut canvas, area);
    let pad = mm(cfg, 2.5) as i32;
    let (ax0, ay0, aw0, ah0) = rect_pixels(cfg, area);
    let (ax, ay) = (ax0 + pad, ay0 + pad);
    let aw = (aw0 as i32 - 2 * pad).max(50);
    let ah = (ah0 as i32 - 2 * pad).max(50);

    // Badge mese (gradiente arrotondato)
    let title = if has_photo { month_name(month, &cfg.locale.primary).to_string() } else { format!("{} {}", month_name(month, &cfg.locale.primary), year) };
    let title_size = mm(cfg, clamp_safe(page_mm_h(cfg) * 0.024, 4.5, 10.0));
    let sub = cfg.locale.secondary.as_deref().map(|sec| month_name(month, sec).to_string());
    let banner_h = (title_size * if sub.is_some() { 2.1 } else { 1.7 }) as i32;
    shadow(cfg, &mut canvas, ax, ay, aw as u32, banner_h as u32, rad(cfg, 0.85));
    fill_gradient_rrect(&mut canvas, ax, ay, aw as u32, banner_h as u32, rad(cfg, 0.85), &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    stroke_rrect(&mut canvas, ax, ay, aw as u32, banner_h as u32, rad(cfg, 0.85), with_alpha(rgba(&cfg.style.grid_color), 140), mm(cfg, 0.2).max(1.0));
    let (_, tth) = text_size(&font, title_size, &title);
    let title_y = if sub.is_some() { ay + (banner_h as f32 * 0.10) as i32 } else { ay + (banner_h - tth) / 2 };
    super::util::draw_text_preset_centered(&mut canvas, &font, ax + aw / 2, title_y, title_size, rgba(&cfg.style.banner_text_color), &title, cfg.style.bold_titles, false, cfg.style.title_preset, rgba(&cfg.style.title_preset_color));
    if let Some(sub) = sub {
        draw_centered_text(&mut canvas, &font, ax + aw / 2, title_y + (title_size * 1.12) as i32, title_size * 0.5, with_alpha(rgba(&cfg.style.banner_text_color), 220), &sub);
    }

    // Griglia centrale + 2 mini-mesi laterali
    let gap = mm(cfg, 2.0) as i32;
    let mini_w = if cfg.calendar.show_adjacent_months { (aw as f32 * 0.22) as i32 } else { 0 };
    let side = if mini_w > 0 { mini_w + gap } else { 0 };
    let grid_top = ay + banner_h + gap;
    let grid_h = (ay + ah - grid_top).max(100);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);

    let header_h = (clamp_safe(grid_h as f32 * 0.09, mm(cfg, 5.0), mm(cfg, 11.0))) as i32;
    let rows = grid.weeks.len().max(5) as i32;
    let cell_w = ((aw - 2 * side) / 7).max(8);
    let cell_h = ((grid_h - header_h) / rows).max(mm(cfg, 8.0) as i32);
    let grid_w = cell_w * 7;
    let grid_x = ax + (aw - grid_w) / 2;
    let lw = mm(cfg, 0.18).round().max(1.0) as i32;
    let gcol = rgba(&cfg.style.grid_color);
    let pad_c = mm(cfg, 1.2) as i32;

    // intestazione giorni
    fill_rrect(&mut canvas, grid_x, grid_top, grid_w as u32, header_h as u32, rad(cfg, 0.65), rgba(&cfg.style.header_bg_color), 1.0);
    let hs = header_h as f32 * 0.5;
    for (i, hd) in headers.iter().enumerate() {
        let idx = (cfg.calendar.week_start.index_monday0() + i as u32) % 7;
        let label = fit_text(&font, hs, hd, cell_w - 2 * lw - 4);
        let (_, lh) = text_size(&font, hs, &label);
        draw_centered_text(&mut canvas, &font, grid_x + i as i32 * cell_w + cell_w / 2, grid_top + (header_h - lh) / 2, hs, weekday_color(cfg, idx, true), &label);
    }

    // celle: tinta (sab/dom/festività), numero in alto a destra, nome festività in basso senza sovrapposizioni
    let body_top = grid_top + header_h;
    let day_size = clamp_safe(cell_h as f32 * 0.30, mm(cfg, 2.5), mm(cfg, 8.0));
    let name_size = clamp_safe(cell_h as f32 * 0.15, mm(cfg, 1.6), mm(cfg, 3.2));
    for (r, week) in grid.weeks.iter().enumerate() {
        for c in 0..7usize {
            let Some(day) = week[c] else { continue };
            let x = grid_x + c as i32 * cell_w;
            let y = body_top + r as i32 * cell_h;
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let is_hol = holidays.is_holiday(day);
            let color = day_color(cfg, idx, is_hol);
            if cfg.calendar.highlight_holidays && is_hol || cfg.calendar.highlight_weekends && idx >= 5 {
                blend_rect(&mut canvas, x + lw, y + lw, (cell_w - lw).max(1) as u32, (cell_h - lw).max(1) as u32, color, 0.09);
            }
            let label = day.to_string();
            let (tw, th) = text_size(&font, day_size, &label);
            draw_text(&mut canvas, &font, x + cell_w - tw - pad_c, y + pad_c, day_size, color, &label);
            if cfg.calendar.show_holiday_names {
                if let Some(nm) = holidays.names_for(day).first() {
                    let (txt, sz) = fit_text_scaled(&font, name_size, name_size * 0.7, nm, cell_w - 2 * pad_c - lw);
                    let (_, nh) = text_size(&font, sz, &txt);
                    let ny = y + cell_h - nh - pad_c;
                    // salta il nome se non c'è spazio verticale sotto al numero
                    if ny >= y + pad_c + th && !txt.is_empty() {
                        let ncol = if cfg.calendar.highlight_holidays { rgba(&cfg.style.holiday_color) } else { rgba(&cfg.style.text_color) };
                        draw_text(&mut canvas, &font, x + pad_c, ny, sz, ncol, &txt);
                    }
                }
            }
        }
    }
    // linee griglia + bordo arrotondato
    let body_h = rows * cell_h;
    let soft = with_alpha(gcol, 110);
    for r in 1..rows { draw_line_h(&mut canvas, grid_x + lw, body_top + r * cell_h, grid_w - 2 * lw, lw, soft); }
    for c in 1..7 { draw_line_v(&mut canvas, grid_x + c * cell_w, body_top, body_h - lw, lw, soft); }
    stroke_rrect(&mut canvas, grid_x, grid_top, grid_w as u32, (header_h + body_h) as u32, rad(cfg, 0.65), gcol, lw as f32 * 1.2);

    if cfg.calendar.show_adjacent_months && mini_w > 0 {
        let (py, pm) = add_months(year, month, -1);
        let (ny, nm) = add_months(year, month, 1);
        let mh = header_h + body_h; // stessa altezza della griglia: bordi allineati
        let lw_ = grid_x - gap - ax;
        let rx = grid_x + grid_w + gap;
        let rw = ax + aw - rx;
        draw_mini_month(&mut canvas, &font, ax, grid_top, lw_, mh, py, pm, cfg);
        draw_mini_month(&mut canvas, &font, rx, grid_top, rw, mh, ny, nm, cfg);
    }

    Ok(canvas)
}

pub(crate) fn draw_mini_month(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, w: i32, h: i32, year: i32, month: u32, cfg: &AppConfig) {
    if w < 40 || h < 30 { return; }
    let rad = rad(cfg, 0.65);
    let fill_a = if cfg.style.panel.enabled { 0.55 } else { 0.96 };
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, Rgba([252, 252, 250, 255]), fill_a);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 170), mm(cfg, 0.2).max(1.0));
    let p = mm(cfg, 1.6) as i32;
    let (ix, iw) = (x + p, w - 2 * p);
    let ts = clamp_safe(h as f32 * 0.085, mm(cfg, 2.2), mm(cfg, 3.6));
    let title = fit_text(font, ts, &format!("{} {}", month_name(month, &cfg.locale.primary), year), iw);
    draw_text(canvas, font, ix, y + p, ts, rgba(&cfg.style.title_color), &title);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let top = y + p + (ts * 1.35) as i32;
    let rows = grid.weeks.len().max(5) as i32 + 1;
    let cw = (iw / 7).max(1);
    let ch0 = ((y + h - p - top) / rows).max(6);
    let fs = (ch0 as f32 * 0.62).min(cw as f32 * 0.75).min(mm(cfg, 3.0)).max(2.0);
    // riga giorni compatta; le settimane si dividono lo spazio restante
    let hdr = ((fs * 2.0) as i32).min(ch0).max(6);
    let ch = ((y + h - p - top - hdr) / (rows - 1)).max(6);
    fill_rrect(canvas, ix, top, (cw * 7) as u32, hdr as u32, mm(cfg, 1.0), rgba(&cfg.style.header_bg_color), 1.0);
    for i in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + i as u32) % 7;
        let (_, lh) = text_size(font, fs, "M");
        draw_centered_text(canvas, font, ix + i as i32 * cw + cw / 2, top + (hdr - lh) / 2, fs, weekday_color(cfg, idx, true), &first_chars(&headers[i], 2));
    }
    for (r, week) in grid.weeks.iter().enumerate() {
        for c in 0..7usize {
            if let Some(day) = week[c] {
                let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
                let s = day.to_string();
                let (_, lh) = text_size(font, fs, &s);
                draw_centered_text(canvas, font, ix + c as i32 * cw + cw / 2, top + hdr + r as i32 * ch + (ch - lh) / 2, fs, weekday_color(cfg, idx, false), &s);
            }
        }
    }
}

pub(crate) fn draw_month_compact(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, w: i32, h: i32, year: i32, month: u32, cfg: &AppConfig) {
    if w < 12 || h < 12 { return; }
    let rad = rad(cfg, 0.6);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 170), mm(cfg, 0.2).max(1.0));
    let p = mm(cfg, 0.8) as i32;
    // badge mese
    let ts = clamp_safe(h as f32 * 0.085, mm(cfg, 2.2), mm(cfg, 4.5));
    let badge_h = (ts * 1.55) as i32;
    fill_gradient_rrect(canvas, x + p, y + p, (w - 2 * p) as u32, badge_h as u32, rad * 0.8, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let (title, ts) = fit_text_scaled(font, ts, ts * 0.6, month_name(month, &cfg.locale.primary), w - 4 * p);
    let (_, th) = text_size(font, ts, &title);
    super::util::draw_text_preset_centered(canvas, font, x + w / 2, y + p + (badge_h - th) / 2, ts, rgba(&cfg.style.banner_text_color), &title, cfg.style.bold_titles, false, cfg.style.title_preset, rgba(&cfg.style.title_preset_color));

    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let (ix, iw) = (x + p, w - 2 * p);
    let top = y + p + badge_h + p;
    let cw = (iw / 7).max(1);
    let header_h = clamp_safe(h as f32 * 0.075, mm(cfg, 1.8), mm(cfg, 3.6)) as i32;
    let ch = ((y + h - p - top - header_h) / 6).max(5);
    let hs = (header_h as f32 * 0.8).min(cw as f32 * 0.8);
    for i in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + i as u32) % 7;
        let (_, lh) = text_size(font, hs, "M");
        draw_centered_text(canvas, font, ix + i as i32 * cw + cw / 2, top + (header_h - lh) / 2, hs, weekday_color(cfg, idx, true), &first_chars(&headers[i], 1));
    }
    let fs = (ch as f32 * 0.6).min(cw as f32 * 0.7).min(mm(cfg, 3.6)).max(2.0);
    for (r, week) in grid.weeks.iter().enumerate() {
        for c in 0..7usize {
            let Some(day) = week[c] else { continue };
            let cx = ix + c as i32 * cw;
            let cy = top + header_h + r as i32 * ch;
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let is_hol = holidays.is_holiday(day);
            let color = day_color(cfg, idx, is_hol);
            if cfg.calendar.highlight_holidays && is_hol || cfg.calendar.highlight_weekends && idx >= 5 {
                fill_rrect(canvas, cx + 1, cy + 1, (cw - 2).max(1) as u32, (ch - 2).max(1) as u32, mm(cfg, 0.6), color, 0.12);
            }
            let s = day.to_string();
            let (_, lh) = text_size(font, fs, &s);
            draw_centered_text(canvas, font, cx + cw / 2, cy + (ch - lh) / 2, fs, color, &s);
        }
    }
}

fn draw_compact_months(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, area: SlotRect, cfg: &AppConfig, year: i32, start: u32, count: usize, cols: usize, rows: usize) {
    if area.w <= 0.01 || area.h <= 0.01 { return; }
    draw_panel(cfg, canvas, area);
    let (x, y, w, h) = rect_pixels(cfg, area);
    let gap = mm(cfg, 1.5) as i32;
    let cw = (w as i32 / cols.max(1) as i32).max(1);
    let ch = (h as i32 / rows.max(1) as i32).max(1);
    for i in 0..count.min(cols * rows) {
        let r = (i / cols) as i32;
        let c = (i % cols) as i32;
        draw_month_compact(canvas, font, x + c * cw + gap / 2, y + r * ch + gap / 2, (cw - gap).max(1), (ch - gap).max(1), year, start + i as u32, cfg);
    }
}

fn annual_area_grid(area: SlotRect) -> (usize, usize) {
    if area.w / area.h.max(0.001) > 1.7 { (6, 2) } else { (4, 3) }
}

fn draw_annual_months(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, cfg: &AppConfig, year: i32, photo: SlotRect, n: SlotRect) {
    if photo.w <= 0.01 || photo.h <= 0.01 {
        let (cols, rows) = annual_area_grid(n);
        draw_compact_months(canvas, font, n, cfg, year, 1, 12, cols, rows);
        return;
    }
    match cfg.calendar.annual_months {
        AnnualMonths::Top => {
            let area = band_area(photo, n, true);
            let (cols, rows) = annual_area_grid(area);
            draw_compact_months(canvas, font, area, cfg, year, 1, 12, cols, rows);
        }
        AnnualMonths::Bottom => {
            let area = band_area(photo, n, false);
            let (cols, rows) = annual_area_grid(area);
            draw_compact_months(canvas, font, area, cfg, year, 1, 12, cols, rows);
        }
        AnnualMonths::Sides => {
            let left = SlotRect { x: n.x, y: n.y, w: (photo.x - n.x).max(0.0), h: n.h };
            let right = SlotRect { x: photo.x + photo.w, y: n.y, w: (n.x + n.w - photo.x - photo.w).max(0.0), h: n.h };
            if left.w > n.w * 0.10 && right.w > n.w * 0.10 {
                draw_compact_months(canvas, font, left, cfg, year, 1, 6, 1, 6);
                draw_compact_months(canvas, font, right, cfg, year, 7, 6, 1, 6);
            } else {
                let area = complement_area(photo, n);
                let (cols, rows) = annual_area_grid(area);
                draw_compact_months(canvas, font, area, cfg, year, 1, 12, cols, rows);
            }
        }
    }
}

fn render_annual_wall(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    draw_header(cfg, &mut canvas, &font, year);
    let r = photo_slot(cfg, year, 1);
    draw_photo_box(cfg, &mut canvas, &font, r, None);
    draw_annual_months(&mut canvas, &font, cfg, year, r, content_norm(cfg));
    Ok(canvas)
}

fn render_annual_card(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    draw_header(cfg, &mut canvas, &font, year);
    let n = content_norm(cfg);
    draw_panel(cfg, &mut canvas, n);
    let (x, y, wpx, hpx) = rect_pixels(cfg, n);
    // sempre 12 mesi: 3 colonne x 4 righe in verticale, 4 x 3 in orizzontale
    let cols: usize = if wpx >= hpx { 4 } else { 3 };
    let rows = 12 / cols;
    let gap = mm(cfg, 1.0) as i32;
    let cw = (wpx as i32 / cols as i32).max(5);
    let ch = (hpx as i32 / rows as i32).max(5);
    for i in 0..12 {
        draw_month_compact(&mut canvas, &font, x + (i % cols) as i32 * cw + gap / 2, y + (i / cols) as i32 * ch + gap / 2, (cw - gap).max(1), (ch - gap).max(1), year, (i + 1) as u32, cfg);
    }
    Ok(canvas)
}

fn render_desk_annual(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    draw_header(cfg, &mut canvas, &font, year);
    let r = photo_slot(cfg, year, 1);
    draw_photo_box(cfg, &mut canvas, &font, r, None);
    draw_annual_months(&mut canvas, &font, cfg, year, r, content_norm(cfg));
    Ok(canvas)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{PhotoSlotPreset, Template};

    fn inside(r: SlotRect, b: SlotRect) -> bool {
        let e = 1e-4;
        r.x >= b.x - e && r.y >= b.y - e && r.x + r.w <= b.x + b.w + e && r.y + r.h <= b.y + b.h + e
    }

    #[test]
    fn photo_slot_always_inside_margins_and_below_header() {
        for t in Template::all() {
            for p in PhotoSlotPreset::all() {
                for am in AnnualMonths::all() {
                    let mut cfg = AppConfig::default();
                    cfg.apply_template(t);
                    cfg.photo_slot.preset = p;
                    cfg.photo_slot.x = -0.3; cfg.photo_slot.y = 0.7; cfg.photo_slot.w = 1.5; cfg.photo_slot.h = 0.9;
                    cfg.calendar.annual_months = am;
                    let r = photo_slot(&cfg, 2027, 1);
                    assert!(inside(r, inner_norm(&cfg)), "{t:?} {p:?} {am:?}");
                    if is_annual(&cfg) && p != PhotoSlotPreset::Custom && r.w > 0.0 {
                        assert!(r.y >= content_norm(&cfg).y - 1e-4, "overlap header {t:?} {p:?} {am:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn render_all_templates_smoke() {
        if !std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() { return; }
        for t in Template::all() {
            let mut cfg = AppConfig::default();
            cfg.apply_template(t);
            cfg.page.dpi = 60;
            cfg.style.panel.enabled = true;
            cfg.locale.secondary = Some("en".into());
            let (w, h) = cfg.page.pixel_size();
            let img = render_page(&cfg, 2027, 2).expect("render");
            assert_eq!((img.width(), img.height()), (w, h));
        }
    }

    #[test]
    fn render_style_presets_smoke() {
        if !std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() { return; }
        for p in crate::config::StylePreset::all() {
            for t in [Template::MonthlyWall, Template::AnnualWall, Template::AnnualCard] {
                let mut cfg = AppConfig::default();
                cfg.apply_template(t);
                p.apply(&mut cfg.style);
                cfg.page.dpi = 80;
                let img = render_page(&cfg, 2027, 4).expect("render");
                if let Ok(dir) = std::env::var("CM_DUMP") {
                    let _ = img.save(format!("{dir}/{}_{:?}.png", p.label(), t));
                }
            }
        }
    }
}


fn days_in_month(y: i32, m: u32) -> u32 {
    let (ny,nm) = crate::calendar::add_months(y,m,1);
    (chrono::NaiveDate::from_ymd_opt(ny,nm,1).unwrap() - chrono::Duration::days(1)).day()
}

pub fn block_month_year(base_year: i32, base_month: u32, b: &crate::config::Block) -> (i32, u32) {
    let base = b.month.map(|m| m as u32).unwrap_or(base_month);
    let total = ((base_year + b.year_offset) * 12 + (base as i32 - 1)) + b.month_offset;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u32;
    (y, m)
}

fn draw_block_text(canvas:&mut RgbaImage, font:&ab_glyph::FontArc, cfg:&AppConfig, b:&crate::config::Block, x:i32,y:i32,bw:u32,bh:u32, txt:&str) {
    let fs = mm(cfg, b.style.font_size.max(2.0));
    let (tw, th) = text_size(font, fs, txt);
    let pad = mm(cfg,1.5) as i32;
    let tx = match b.style.align { crate::config::TextAlign::Left => x+pad, crate::config::TextAlign::Center => x + ((bw as i32 - tw)/2).max(0), crate::config::TextAlign::Right => x + (bw as i32 - tw - pad).max(0) };
    let ty = y + ((bh as i32 - th)/2).max(0);
    let tc = rgba(&b.style.text_color);
    let preset = b.style.text_preset;
    let ac = rgba(&b.style.text_preset_color);
    let draw = |canvas:&mut RgbaImage, dx:i32, dy:i32, bold:bool, italic:bool| {
        super::util::draw_text_preset(canvas,font,dx,dy,fs,tc,txt,bold || b.style.bold,italic || b.style.italic,preset,ac);
        if b.style.strike && !txt.is_empty() {
            draw_line_h(canvas, dx, dy + (th as f32 * 0.56) as i32, tw, (fs / 14.0).round().max(1.0) as _, tc);
        }
    };
    match b.style.text_style {
        crate::config::TextStyleKind::Pill => { let px=mm(cfg,2.0) as i32; let py=mm(cfg,1.0) as i32; let rw=(tw+px*2) as u32; let rh=(th+py*2) as u32; let rx=(tx-px).max(x); let ry=(ty-py).max(y); let bg = b.style.fill.as_deref().map(rgba).unwrap_or(with_alpha(rgba(&cfg.style.banner_color),220)); fill_rrect(canvas, rx,ry,rw,rh, rh as f32*0.5, bg, bg[3] as f32/255.0); draw(canvas,tx,ty,false,false); }
        crate::config::TextStyleKind::Banner => { let bg = b.style.fill.as_deref().map(rgba).unwrap_or(rgba(&cfg.style.banner_color)); fill_rrect(canvas,x,y,bw,bh,mm(cfg,b.style.rounded.max(1.0)),bg,bg[3] as f32/255.0); let bx = match b.style.align { crate::config::TextAlign::Left=>x+pad, crate::config::TextAlign::Center=>x+((bw as i32-tw)/2).max(0), crate::config::TextAlign::Right=>x+(bw as i32-tw-pad).max(0)}; draw(canvas,bx,ty,cfg.style.bold_titles,false); }
        crate::config::TextStyleKind::Ribbon => { let bg = b.style.fill.as_deref().map(rgba).unwrap_or(rgba(&cfg.style.banner_color)); let rh=(th as f32*1.8) as u32; let ry=y+((bh as i32-rh as i32)/2).max(0); fill_rrect(canvas,x,ry,bw,rh,0.0,bg,bg[3] as f32/255.0); let notch=(rh as i32/3).max(2); let dark=with_alpha(bg,200); draw_line_h(canvas,x,ry,notch,1,dark); draw_line_h(canvas,x,ry+rh as i32-1,notch,1,dark); draw_line_h(canvas,x+bw as i32-notch,ry,notch,1,dark); draw_line_h(canvas,x+bw as i32-notch,ry+rh as i32-1,notch,1,dark); let bx = match b.style.align { crate::config::TextAlign::Left=>x+pad+notch, crate::config::TextAlign::Center=>x+((bw as i32-tw)/2).max(0), crate::config::TextAlign::Right=>x+(bw as i32-tw-pad-notch).max(0)}; draw(canvas,bx,ry+((rh as i32-th)/2).max(0),cfg.style.bold_titles,false); }
        crate::config::TextStyleKind::Bold => { draw(canvas,tx,ty,true,false); }
        crate::config::TextStyleKind::Italic => { draw(canvas,tx,ty,false,true); }
        crate::config::TextStyleKind::Normal => { draw(canvas,tx,ty,false,false); }
    }
}

fn draw_days_vertical(canvas:&mut RgbaImage, font:&ab_glyph::FontArc, cfg:&AppConfig, x:i32,y:i32,w:u32,h:u32, year:i32,month:u32, hol:&crate::calendar::HolidayMap, day_start:u32, day_end:u32) {
    let dim = days_in_month(year,month);
    let s = day_start.max(1).min(dim); let e = day_end.max(s).min(dim);
    let count = (e-s+1) as i32;
    let pad = mm(cfg,1.5) as i32;
    let row_h = ((h as i32 - pad*2) as f32 / count.max(1) as f32).max(mm(cfg,4.0));
    let fs = clamp_safe(row_h*0.55, mm(cfg,2.0), mm(cfg,6.0));
    for (i,d) in (s..=e).enumerate() {
        let yy = y + pad + (i as f32 * row_h) as i32;
        if yy + (row_h as i32) > y + h as i32 { break; }
        let date = chrono::NaiveDate::from_ymd_opt(year,month,d).unwrap();
        let wd = date.weekday().num_days_from_monday();
        let idx = wd;
        let is_h = hol.is_holiday(d);
        let col = day_color(cfg, idx, is_h);
        if i % 2 == 0 { blend_rect(canvas, x+1, yy, w.saturating_sub(2), row_h.max(1.0) as u32, col, 0.05); }
        let label = format!("{:2} {}", d, crate::calendar::weekday_headers(crate::config::Weekday::Monday, &cfg.locale.primary).get(idx as usize).cloned().unwrap_or_default());
        draw_text_w(canvas,font,x+pad, yy + ((row_h as i32 - text_size(font,fs,&label).1)/2).max(0), fs, col, &label, is_h);
        let names = hol.names_for(d);
        if let Some(nm)=names.first() { let nx = x + w as i32 - pad - text_size(font, fs*0.8, nm).0; draw_text(canvas,font,nx.max(x+pad+mm(cfg,18.0) as i32), yy + ((row_h as i32 - text_size(font,fs*0.8,nm).1)/2).max(0), fs*0.8, col, nm); }
        draw_line_h(canvas, x+pad, yy + row_h as i32, (w as i32 - pad*2).max(0), 1, with_alpha(rgba(&cfg.style.grid_color),70));
    }
}

pub fn render_custom_canvas(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let mut blocks = cfg.custom_blocks.clone();
    if let Some(si) = cfg.multi_scheme {
        let s = &crate::render::multi::SCHEMES[usize::from(si) % crate::render::multi::SCHEMES.len()];
        for (i, b) in blocks.iter_mut().enumerate() {
            // i testi liberi tengono i colori scelti dall'utente
            if crate::textblocks::is_user_block(b) { continue; }
            // testate, blocchi e bordi diversi per sezione e per mese
            let m = b.month.map_or(month, u32::from) as usize;
            let c = s.months[(m - 1 + i * 2) % 12];
            b.style.border_color = c.into();
            if b.kind == crate::config::BlockKind::Text || b.kind == crate::config::BlockKind::MiniMonth {
                b.style.fill = Some(c.into());
                b.style.text_color = s.head_fg.into();
            }
            // mini-mesi annuali: fondo chiaro (giorni leggibili), bordo colorato
            if b.id.starts_with(crate::canvas_annual::MINI_ID) {
                b.style.fill = Some("#FFFFFFE6".into());
                b.style.text_color = "#111827".into();
                b.style.border = 1.0;
            }
            if b.kind == crate::config::BlockKind::Notes { b.style.fill = Some(s.weekend.into()); }
        }
    }
    blocks.sort_by_key(|b| b.z);
    for b in &blocks {
        let (by,bm) = block_month_year(year, month, b);
        let x = (b.rect_norm.x * w as f32).round() as i32;
        let y = (b.rect_norm.y * h as f32).round() as i32;
        let bw = (b.rect_norm.w * w as f32).round().max(1.0) as u32;
        let bh = (b.rect_norm.h * h as f32).round().max(1.0) as u32;
        if b.style.rot.abs() < 0.01 {
            draw_block(&mut canvas, &font, cfg, b, x, y, bw, bh, by, bm);
        } else {
            let d = (bw as f32).hypot(bh as f32).ceil() as u32 + 2;
            let mut layer = RgbaImage::new(d, d);
            draw_block(&mut layer, &font, cfg, b, ((d - bw) / 2) as i32, ((d - bh) / 2) as i32, bw, bh, by, bm);
            let rot = imageproc::geometric_transformations::rotate_about_center(&layer, b.style.rot.to_radians(), imageproc::geometric_transformations::Interpolation::Bilinear, Rgba([0, 0, 0, 0]));
            image::imageops::overlay(&mut canvas, &rot, (x + bw as i32 / 2 - d as i32 / 2) as i64, (y + bh as i32 / 2 - d as i32 / 2) as i64);
        }
    }
    Ok(canvas)
}

#[allow(clippy::too_many_arguments)]
fn draw_block(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, cfg: &AppConfig, b: &crate::config::Block, x: i32, y: i32, bw: u32, bh: u32, by: i32, bm: u32) {
    use crate::calendar::{build_holidays, build_month_grid, month_name, weekday_headers};
    let locale = &cfg.locale.primary;
    let font = font;
    let month_names: Vec<String> = (1..=12).map(|mm| month_name(mm, locale).to_string()).collect();
    let hol = build_holidays(by, bm, &cfg.custom_holidays, locale);
    let rr = mm(cfg, b.style.rounded.max(0.0));
        if let Some(fill) = &b.style.fill { fill_rrect(canvas, x, y, bw, bh, rr, rgba(fill), rgba(fill)[3] as f32 / 255.0); }
        if b.style.border > 0.0 { stroke_rrect(canvas, x, y, bw, bh, rr, rgba(&b.style.border_color), mm(cfg, b.style.border).max(1.0)); }
        match b.kind {
            crate::config::BlockKind::Photo => {
                place_photo_path(canvas, &cfg.photo, cfg.photo.path_for_month(bm).map(|p| p.as_path()), x as i64, y as i64, bw, bh);
                // la cornice va sopra la foto
                if b.style.border > 0.0 { stroke_rrect(canvas, x, y, bw, bh, rr, rgba(&b.style.border_color), mm(cfg, b.style.border).max(1.0)); }
                if cfg.photo.path_for_month(bm).is_none() { draw_photo_placeholder(canvas, x, y, bw, bh, rgba(&cfg.style.grid_color)); }
            }
            crate::config::BlockKind::MonthGrid => {
                let pad = mm(cfg, 2.0) as i32;
                let gx = x + pad; let gy = y + pad; let gw = (bw as i32 - pad*2).max(10) as u32; let gh = (bh as i32 - pad*2).max(10) as u32;
                match b.style.grid_mode {
                    crate::config::GridMode::VerticalList => draw_days_vertical(canvas, font, cfg, gx, gy, gw, gh, by, bm, &hol, b.style.day_start, b.style.day_end),
                    crate::config::GridMode::Grid => draw_month_grid_in(canvas, font, cfg, gx, gy, gw, gh, by, bm, &hol, 1, 31),
                    crate::config::GridMode::SplitRange => draw_month_grid_in(canvas, font, cfg, gx, gy, gw, gh, by, bm, &hol, b.style.day_start, b.style.day_end),
                }
            }
            crate::config::BlockKind::MiniMonth => {
                let pad = mm(cfg, 1.5) as i32;
                let mut yy = y + pad; let xx = x + pad; let ww = (bw as i32 - pad*2).max(10) as u32;
                let title = month_names.get((bm-1) as usize).cloned().unwrap_or_default();
                let fs = clamp_safe(mm(cfg, b.style.font_size.max(3.0)) * 0.55, mm(cfg,2.0), mm(cfg,5.0));
                draw_text_w(canvas, font, xx, yy, fs, rgba(&b.style.text_color), &title, true);
                yy += (fs*1.4) as i32;
                let hdrs = weekday_headers(cfg.calendar.week_start, locale);
                let cw = (ww as f32 / 7.0).floor() as i32;
                let hs = (fs*0.65).max(mm(cfg,1.8));
                for i in 0..7 { draw_text(canvas, font, xx + i as i32*cw, yy, hs, weekday_color(cfg,i as u32,true), &first_chars(&hdrs[i],1)); }
                yy += (hs*1.6) as i32;
                let grid = build_month_grid(by, bm, cfg.calendar.week_start);
                let ds = (fs*0.7).max(mm(cfg,1.8));
                let rh = (((y + bh as i32 - pad) - yy).max(10) as f32 / 6.0).max(ds*1.1);
                let (d1,de)= (b.style.day_start.max(1), b.style.day_end.max(1));
                for (row, wk) in grid.weeks.iter().enumerate().take(6) { for (col, d) in wk.iter().enumerate() { if let Some(d)=d { if *d < d1 || *d > de { continue; } let idx=(cfg.calendar.week_start.index_monday0()+col as u32)%7; draw_text(canvas,font, xx+col as i32*cw, yy + (row as f32*rh) as i32, ds, day_color(cfg,idx, hol.is_holiday(*d)), &d.to_string()); } } }
            }
            crate::config::BlockKind::Text => {
                let txt = b.style.text.replace("{{year}}", &by.to_string()).replace("{{month}}", month_names.get((bm-1) as usize).map(|s|s.as_str()).unwrap_or(""));
                // font del blocco, con ripiego su quello del progetto
                let own = (!b.style.font_path.is_empty()).then(|| load_font(&b.style.font_path).ok()).flatten();
                draw_block_text(canvas, own.as_ref().unwrap_or(font), cfg, b, x, y, bw, bh, &txt);
            }
            crate::config::BlockKind::Notes => {
                let pad = mm(cfg, 2.0) as i32; let mut yy = y + pad;
                let fs = mm(cfg, (b.style.font_size*0.6).max(3.0));
                let label = if b.style.text.is_empty() { "Note".to_string() } else { b.style.text.clone() };
                draw_text_w(canvas, font, x+pad, yy, fs, rgba(&b.style.text_color), &label, false);
                yy += (fs*1.8) as i32;
                let line_c = with_alpha(rgba(&cfg.style.grid_color), 140);
                let step = mm(cfg, 6.0).max(fs*1.4) as i32;
                while yy < y + bh as i32 - pad { draw_line_h(canvas, x+pad, yy, bw.saturating_sub(pad as u32*2) as i32, 1, line_c); yy += step; }
            }
            crate::config::BlockKind::Shape => { /* fill/border already drawn */ }
            crate::config::BlockKind::Clipart => {
                match crate::clipart::rasterize(&b.style.clipart, bw, bh) {
                    Some(mut img) => {
                        for p in img.pixels_mut() { p[3] = (f32::from(p[3]) * b.style.opacity.clamp(0.0, 1.0)).round() as u8; }
                        image::imageops::overlay(canvas, &img, i64::from(x), i64::from(y));
                    }
                    // file spostato o non leggibile: segnaposto visibile
                    None => stroke_rrect(canvas, x, y, bw, bh, 0.0, rgba("#DC2626"), mm(cfg, 0.6).max(1.0)),
                }
            }
        }
}

fn draw_month_grid_in(canvas: &mut RgbaImage, font: &ab_glyph::FontArc, cfg: &AppConfig, x: i32, y: i32, w: u32, h: u32, year: i32, month: u32, hol: &crate::calendar::HolidayMap, day_start: u32, day_end: u32) {
    use crate::calendar::{build_month_grid, month_name, weekday_headers};
    let locale = &cfg.locale.primary;
    let headers = weekday_headers(cfg.calendar.week_start, locale);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let (top_h, hdr_h) = (h as f32 * 0.16, h as f32 * 0.10);
    let rows = 6.0f32; let rh = ((h as f32 - top_h - hdr_h) / rows).max(4.0);
    let cw = w as f32 / 7.0;
    let title = format!("{} {}", month_name(month, locale), year);
    let ts = fit_text_scaled(font, mm(cfg, 10.0).min(top_h*0.7), mm(cfg, 2.0), &title, w as i32 - 4).1;
    let (tw, th) = text_size(font, ts, &title);
    let multi = cfg.multi_scheme.map(|i| &crate::render::multi::SCHEMES[usize::from(i) % crate::render::multi::SCHEMES.len()]);
    let month_color = multi.map(|s| s.months[(month as usize - 1) % 12]).unwrap_or(&cfg.style.title_color);
    draw_text_w(canvas, font, x + ((w as i32 - tw)/2).max(0), y + ((top_h as i32 - th)/2).max(0), ts, rgba(month_color), &title, cfg.style.bold_titles);
    let hy = y + top_h as i32;
    let hdr_bg = multi.map(|s| s.months[(month as usize - 1) % 12]).unwrap_or(&cfg.style.header_bg_color);
    fill_rrect(canvas, x, hy, w, hdr_h.max(1.0) as u32, mm(cfg,1.0), rgba(hdr_bg), cfg.style.panel.alpha.max(0.3));
    let (_, hs): (String, f32) = fit_text_scaled(font, (hdr_h*0.6).max(mm(cfg,1.6)), mm(cfg,1.2), &headers[0], (cw*0.9) as i32);
    for i in 0..7 { let (tw,th)=text_size(font, hs, &headers[i]); draw_text_w(canvas,font, x + (i as f32*cw) as i32 + ((cw as i32 - tw)/2).max(0), hy + ((hdr_h as i32 - th)/2).max(0), hs, weekday_color(cfg,i as u32,true), &headers[i], true); }
    let gy = hy + hdr_h as i32;
    let ds = clamp_safe(rh*0.42, mm(cfg,1.8), mm(cfg,6.5));
    let (d1, d2) = (day_start.max(1), day_end.max(1));
    for (row, wk) in grid.weeks.iter().enumerate().take(6) {
        for col in 0..7usize {
            let cell_x = x + (col as f32*cw) as i32; let cell_y = gy + (row as f32*rh) as i32;
            if col>0 { draw_line_v(canvas, cell_x, cell_y, rh as i32, 1, with_alpha(rgba(&cfg.style.grid_color),120)); }
            if row>0 { draw_line_h(canvas, cell_x, cell_y, cw as i32, 1, with_alpha(rgba(&cfg.style.grid_color),120)); }
            if let Some(d) = wk[col] {
                if d < d1 || d > d2 { continue; }
                let idx = (cfg.calendar.week_start.index_monday0()+col as u32)%7;
                let c = day_color(cfg, idx, hol.is_holiday(d));
                let s = d.to_string(); let (tw,th)=text_size(font, ds, &s);
                draw_text_w(canvas,font, cell_x + ((cw as i32 - tw)/2).max(0), cell_y + ((rh as i32 - th)/2).max(0), ds, c, &s, false);
            }
        }
    }
    stroke_rrect(canvas, x, gy, w, (rh*6.0) as u32, 0.0, with_alpha(rgba(&cfg.style.grid_color),120), 1.0);
    let _ = month;
}
