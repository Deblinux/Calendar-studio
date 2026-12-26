//! Planner mensile e trimestrale.
use crate::calendar::{add_months, build_holidays, build_month_grid, month_name, weekday_headers};
use crate::config::AppConfig;
use crate::render::monthly;
use crate::render::util::*;
use ab_glyph::FontArc;
use anyhow::Result;
use image::{Rgba, RgbaImage};

type Area = (i32, i32, i32, i32);

fn mm(cfg: &AppConfig, v: f32) -> i32 { (v / 25.4 * cfg.page.dpi as f32).round() as i32 }

/// Card con ombra, titolo, intestazione giorni e celle del mese.
fn month_block(cfg: &AppConfig, c: &mut RgbaImage, font: &FontArc, (x, y, w, h): Area, (year, month): (i32, u32), main: bool) {
    if w < 14 || h < 14 { return; }
    let r = mm(cfg, 2.5) as f32;
    if cfg.style.shadows { draw_shadow(c, x, y, w as u32, h as u32, r, mm(cfg, 1.2) as f32); }
    fill_rrect(c, x, y, w as u32, h as u32, r, Rgba([255, 255, 255, 255]), 0.94);
    let border = rgba(if main { &cfg.style.title_color } else { &cfg.style.grid_color });
    stroke_rrect(c, x, y, w as u32, h as u32, r, border, mm(cfg, if main { 0.6 } else { 0.25 }).max(1) as f32);

    let pad = mm(cfg, 2.0);
    let (iw, title_h) = (w - 2 * pad, h * if main { 13 } else { 15 } / 100);
    let title = format!("{} {}", month_name(month, &cfg.locale.primary), year);
    let size = title_h as f32 * if main { 0.75 } else { 0.62 };
    let (title, size) = fit_text_scaled(font, size, size * 0.5, &title, iw);
    draw_centered_text_w(c, font, x + w / 2, y + pad, size, rgba(&cfg.style.title_color), &title, true);

    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let start = cfg.calendar.week_start.index_monday0() as usize;
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let top = y + pad + title_h;
    let head_h = (h / 14).max(1);
    let cw = iw / 7;
    let ch = (y + h - pad - top - head_h) / grid.weeks.len().max(1) as i32;
    if cw < 2 || ch < 2 { return; }
    let color = |idx: usize| rgba(if cfg.calendar.highlight_weekends && idx == 6 { &cfg.style.sunday_color }
        else if cfg.calendar.highlight_weekends && idx == 5 { &cfg.style.saturday_color }
        else { &cfg.style.text_color });
    for (col, name) in weekday_headers(cfg.calendar.week_start, &cfg.locale.primary).iter().enumerate() {
        let s = head_h as f32 * 0.7;
        let (t, s) = fit_text_scaled(font, s, s * 0.5, name, cw - 2);
        draw_centered_text_w(c, font, x + pad + col as i32 * cw + cw / 2, top, s, color((start + col) % 7), &t, true);
    }
    for (row, week) in grid.weeks.iter().enumerate() {
        for (col, day) in week.iter().enumerate() {
            let (cx, cy) = (x + pad + col as i32 * cw, top + head_h + row as i32 * ch);
            stroke_rrect(c, cx, cy, cw as u32, ch as u32, 0.0, rgba(&cfg.style.grid_color), 1.0);
            let Some(day) = *day else { continue };
            let hol = cfg.calendar.highlight_holidays && holidays.is_holiday(day);
            let col_day = if hol { rgba(&cfg.style.holiday_color) } else { color((start + col) % 7) };
            let fs = (ch as f32 * 0.34).min(cw as f32 * 0.45);
            let inset = (cw / 14).max(1);
            draw_text_w(c, font, cx + inset, cy + inset, fs, col_day, &day.to_string(), true);
            if cfg.calendar.show_holiday_names && main {
                if let Some(n) = holidays.names_for(day).first() {
                    let (t, s) = fit_text_scaled(font, fs * 0.55, fs * 0.4, n, cw - 2 * inset);
                    let th = text_size(font, s, &t).1;
                    draw_text(c, font, cx + inset, cy + ch - th - inset, s, col_day, &t);
                }
            }
        }
    }
}

fn page(cfg: &AppConfig) -> Result<(RgbaImage, FontArc, Area)> {
    let (w, h) = cfg.page.pixel_size();
    let canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let (x, y, w, h) = monthly::rect_pixels(cfg, monthly::content_norm(cfg));
    Ok((canvas, font, (x, y, w as i32, h as i32)))
}

pub fn planner(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (mut c, font, (x, y, w, h)) = page(cfg)?;
    let notes = cfg.modules_for_month(year, month).notes_box;
    let (gap, nw) = (mm(cfg, 4.0), if notes { w * 22 / 100 } else { 0 });
    let gw = w - nw - if notes { gap } else { 0 };
    month_block(cfg, &mut c, &font, (x, y, gw, h), (year, month), true);
    if notes && nw > 8 {
        let nx = x + gw + gap;
        let r = mm(cfg, 2.5) as f32;
        fill_rrect(&mut c, nx, y, nw as u32, h as u32, r, Rgba([255, 255, 255, 255]), 0.94);
        stroke_rrect(&mut c, nx, y, nw as u32, h as u32, r, rgba(&cfg.style.grid_color), mm(cfg, 0.25).max(1) as f32);
        let pad = mm(cfg, 3.0);
        draw_text_w(&mut c, &font, nx + pad, y + pad, mm(cfg, 5.0) as f32, rgba(&cfg.style.text_color), "Note", true);
        let step = mm(cfg, 8.0).max(4);
        let mut ly = y + pad + 2 * step;
        while ly < y + h - pad {
            draw_line_h(&mut c, nx + pad, ly, nw - 2 * pad, 1, rgba(&cfg.style.grid_color));
            ly += step;
        }
    }
    Ok(c)
}

pub fn trimestrale(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (mut c, font, (x, y, w, h)) = page(cfg)?;
    let gap = mm(cfg, 4.0);
    let side = (h - 2 * gap) * 28 / 100;
    let mid = h - 2 * gap - 2 * side;
    month_block(cfg, &mut c, &font, (x, y, w, side), add_months(year, month, -1), false);
    month_block(cfg, &mut c, &font, (x, y + side + gap, w, mid), (year, month), true);
    month_block(cfg, &mut c, &font, (x, y + side + mid + 2 * gap, w, side), add_months(year, month, 1), false);
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Template;

    #[test]
    fn export_jpg_pdf_300dpi() -> Result<()> {
        if !std::path::Path::new("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf").exists() { return Ok(()); }
        let dir = tempfile::tempdir()?;
        for t in [Template::PlannerMensile, Template::Trimestrale] {
            let mut cfg = AppConfig::default();
            cfg.apply_template(t);
            cfg.calendar.months = 1;
            cfg.output.dir = dir.path().into();
            assert_eq!(cfg.page.dpi, 300);
            let pages = crate::render::render_all(&cfg)?;
            assert_eq!(crate::render::export_jpg(&pages, &cfg)?.len(), 1);
            assert!(crate::render::export_pdf(&pages, &cfg)?.metadata()?.len() > 1000);
            if let Ok(out) = std::env::var("CM_PREVIEW") {
                pages[0].image.save(format!("{out}/{t:?}.png"))?;
            }
        }
        Ok(())
    }
}
