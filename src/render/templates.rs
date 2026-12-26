//! Template aggiuntivi: annuali con note, poster, celle foto per data, logo, tavolo a colonne, fratino.
use crate::calendar::{add_months, build_holidays, build_month_grid, days_in_month, month_name, month_name_short, weekday_headers};
use crate::config::{AppConfig, Background};
use crate::render::monthly::{self, SlotRect};
use crate::render::util::{
    draw_centered_text, draw_centered_text_w, draw_line_h, draw_line_v, draw_photo_placeholder, draw_shadow,
    draw_text, draw_text_w, fill_gradient_rrect, fill_rrect, fit_text_scaled, load_font, make_background,
    place_photo_path, rgba, stroke_rrect, text_size, clamp_safe,
};
use anyhow::Result;
use chrono::{Datelike, NaiveDate};
use image::{Rgba, RgbaImage};

fn mm(cfg: &AppConfig, v: f32) -> f32 { v / 25.4 * cfg.page.dpi.max(1) as f32 }
fn px(cfg: &AppConfig, r: SlotRect) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = monthly::rect_pixels(cfg, r);
    (x, y, w as i32, h as i32)
}
fn inset(r: (i32, i32, i32, i32), p: i32) -> (i32, i32, i32, i32) {
    (r.0 + p, r.1 + p, (r.2 - 2 * p).max(1), (r.3 - 2 * p).max(1))
}
fn white(a: u8) -> Rgba<u8> { Rgba([255, 255, 255, a]) }

fn banner(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, w: i32, h: i32, text: &str, big: bool) {
    if w < 10 || h < 10 { return; }
    let rad = mm(cfg, 3.0);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 160), mm(cfg, 0.2).max(1.0));
    fill_gradient_rrect(canvas, x, y, w as u32, h as u32, rad, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let max = (w - mm(cfg, 6.0) as i32).max(10);
    let size0 = if big { (h as f32 * 0.66).min(w as f32 / 7.0) } else { (h as f32 * 0.55).min(mm(cfg, 12.0)) };
    let (txt, size) = fit_text_scaled(font, size0, mm(cfg, 4.0), text, max);
    let (_, th) = text_size(font, size, &txt);
    draw_centered_text_w(canvas, font, x + w / 2, y + (h - th) / 2, size, rgba(&cfg.style.banner_text_color), &txt, true);
}
fn with_alpha(mut c: Rgba<u8>, a: u8) -> Rgba<u8> { c[3] = a; c }

const PALETTE: [&str; 6] = ["#E76F51", "#2A9D8F", "#E9C46A", "#457B9D", "#8E7DBE", "#F4A261"];

fn is_dark_bg(cfg: &AppConfig) -> bool {
    let c = match &cfg.style.background {
        Background::Color(c) => rgba(c),
        Background::Gradient { from, .. } => rgba(from),
        Background::Image { veil, .. } => rgba(veil),
    };
    (c[0] as u32 * 299 + c[1] as u32 * 587 + c[2] as u32 * 114) / 1000 < 120
}

fn photo_area(cfg: &AppConfig, canvas: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, month: u32) {
    if w < 4 || h < 4 { return; }
    if let Some(p) = cfg.photo.path_for_month(month) {
        place_photo_path(canvas, &cfg.photo, Some(p.as_path()), x as i64, y as i64, w as u32, h as u32);
    } else {
        draw_photo_placeholder(canvas, x, y, w as u32, h as u32, rgba(&cfg.style.saturday_color));
    }
}

fn logo_area(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, size: i32) {
    if size < 8 { return; }
    let path = cfg.logo_path.as_deref().or_else(|| cfg.photo.path.as_deref());
    if let Some(p) = path {
        let mut lc = cfg.photo.clone();
        lc.fit = crate::config::PhotoFit::Contain;
        lc.rotation_deg = 0.0;
        place_photo_path(canvas, &lc, Some(p), x as i64, y as i64, size as u32, size as u32);
    } else {
        fill_rrect(canvas, x, y, size as u32, size as u32, mm(cfg, 1.5), rgba(&cfg.style.banner_color), 1.0);
        let fs = (size as f32 * 0.22).max(7.0);
        let (txt, fs) = fit_text_scaled(font, fs, 5.0, "LOGO", size - mm(cfg, 2.0) as i32);
        let (_, th) = text_size(font, fs, &txt);
        draw_centered_text_w(canvas, font, x + size / 2, y + (size - th) / 2, fs, rgba(&cfg.style.banner_text_color), &txt, true);
    }
}

fn day_color(cfg: &AppConfig, idx_mon0: u32, hol: bool) -> Rgba<u8> {
    if cfg.calendar.highlight_holidays && hol { rgba(&cfg.style.holiday_color) }
    else if cfg.calendar.highlight_weekends && idx_mon0 == 6 { rgba(&cfg.style.sunday_color) }
    else if cfg.calendar.highlight_weekends && idx_mon0 == 5 { rgba(&cfg.style.saturday_color) }
    else { rgba(&cfg.style.text_color) }
}

fn month_card(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, w: i32, h: i32, year: i32, month: u32, header: Option<&str>, big_number: bool, dark: bool) {
    if w < 18 || h < 18 { return; }
    let rad = mm(cfg, 1.4);
    if cfg.style.shadows || dark { draw_shadow(canvas, x, y, w as u32, h as u32, rad, mm(cfg, 0.5)); }
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, if dark { Rgba([25, 31, 43, 255]) } else { white(252) }, 1.0);
    let hc = header.unwrap_or(cfg.style.banner_color.as_str());
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(hc), 190), mm(cfg, 0.35).max(1.0));
    let p = mm(cfg, 0.9) as i32;
    let (ix, iy) = (x + p, y + p);
    let (iw, ih) = ((w - 2 * p).max(1), (h - 2 * p).max(1));
    let hh = (clamp_safe(ih as f32 * 0.14, mm(cfg, 3.8), mm(cfg, 8.5))) as i32;
    fill_gradient_rrect(canvas, ix, iy, iw as u32, hh as u32, rad * 0.55, hc, None);
    let fg = if header.is_some() { white(255) } else { rgba(&cfg.style.banner_text_color) };
    if big_number {
        let num = format!("{month:02}");
        let ns = hh as f32 * 0.82;
        let (nw, nh) = text_size(font, ns, &num);
        draw_text(canvas, font, ix + mm(cfg, 1.0) as i32, iy + (hh - nh) / 2, ns, fg, &num);
        let name = month_name(month, &cfg.locale.primary);
        let maxw = (iw - nw - mm(cfg, 3.0) as i32).max(8);
        let (name, fs) = fit_text_scaled(font, hh as f32 * 0.48, mm(cfg, 2.0), name, maxw);
        let (_, nh2) = text_size(font, fs, &name);
        draw_centered_text_w(canvas, font, ix + nw + mm(cfg, 2.0) as i32 + maxw / 2, iy + (hh - nh2) / 2, fs, fg, &name, true);
    } else {
        let name = month_name(month, &cfg.locale.primary);
        let (name, fs) = fit_text_scaled(font, hh as f32 * 0.62, mm(cfg, 2.0), name, iw - mm(cfg, 2.0) as i32);
        let (_, nh) = text_size(font, fs, &name);
        draw_centered_text_w(canvas, font, ix + iw / 2, iy + (hh - nh) / 2, fs, fg, &name, true);
    }
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let top = iy + hh + mm(cfg, 0.6) as i32;
    let hd_h = (clamp_safe(ih as f32 * 0.08, mm(cfg, 1.8), mm(cfg, 3.2))) as i32;
    let cw = (iw / 7).max(1);
    let hfs = (hd_h as f32 * 0.82).min(cw as f32 * 0.8).max(5.0);
    for c in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
        let hd = headers[c].chars().take(1).collect::<String>();
        let (_, lh) = text_size(font, hfs, &hd);
        draw_centered_text(canvas, font, ix + c as i32 * cw + cw / 2, top + (hd_h - lh) / 2, hfs, weekday_color(cfg, idx, true), &hd);
    }
    let ch = ((iy + ih - top - hd_h) / 6).max(4);
    let fs = (ch as f32 * 0.58).min(cw as f32 * 0.7).max(4.0);
    for (r, week) in grid.weeks.iter().enumerate() {
        let cy = top + hd_h + r as i32 * ch;
        if cy + ch > iy + ih + 1 { break; }
        for c in 0..7usize {
            let Some(day) = week[c] else { continue };
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let hol = holidays.is_holiday(day);
            let color = day_color(cfg, idx, hol);
            if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && hol) {
                fill_rrect(canvas, ix + c as i32 * cw + 1, cy + 1, (cw - 2).max(1) as u32, (ch - 2).max(1) as u32, mm(cfg, 0.4), color, 0.16);
            }
            let s = day.to_string();
            let (_, lh) = text_size(font, fs, &s);
            draw_centered_text(canvas, font, ix + c as i32 * cw + cw / 2, cy + (ch - lh) / 2, fs, color, &s);
        }
    }
}

fn months_cards_grid(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, area: (i32, i32, i32, i32), cols: usize, rows: usize, palette_headers: bool, big_number: bool, dark: bool) {
    let (x, y, w, h) = inset(area, mm(cfg, 1.0) as i32);
    let gap = mm(cfg, 1.3) as i32;
    let cw = (w / cols as i32).max(1);
    let ch = (h / rows as i32).max(1);
    for i in 0..12usize {
        let hc = if palette_headers { Some(PALETTE[i % PALETTE.len()]) } else { None };
        month_card(cfg, canvas, font, x + (i % cols) as i32 * cw + gap / 2, y + (i / cols) as i32 * ch + gap / 2,
            (cw - gap).max(1), (ch - gap).max(1), cfg.calendar.year, (i + 1) as u32, hc, big_number, dark);
    }
}

fn draw_day_table(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, area: (i32, i32, i32, i32), year: i32) {
    let (x, y, w, h) = area;
    if w < 100 || h < 100 { return; }
    let labelw = ((w as f32 * 0.045).max(mm(cfg, 7.0))) as i32;
    let cw = ((w - labelw) / 12).max(1);
    let hdr_h = (clamp_safe(h as f32 * 0.055, mm(cfg, 4.5), mm(cfg, 8.0))) as i32;
    let rh = ((h - hdr_h) / 31).max(1);
    let holidays: Vec<_> = (1..=12).map(|m| build_holidays(year, m, &cfg.custom_holidays, &cfg.locale.primary)).collect();
    fill_rrect(canvas, x, y, labelw as u32, hdr_h as u32, 0.0, rgba(&cfg.style.header_bg_color), 1.0);
    for m in 0..12usize {
        let hx = x + labelw + m as i32 * cw;
        fill_rrect(canvas, hx, y, cw as u32, hdr_h as u32, 0.0, rgba(PALETTE[m % PALETTE.len()]), 1.0);
        let txt = month_name_short((m + 1) as u32, &cfg.locale.primary);
        let fs = ((hdr_h as f32 * 0.55).min(cw as f32 * 0.8)).max(5.0);
        let (txt, fs) = fit_text_scaled(font, fs, fs * 0.6, txt, cw - mm(cfg, 1.0) as i32);
        let (_, th) = text_size(font, fs, &txt);
        draw_centered_text_w(canvas, font, hx + cw / 2, y + (hdr_h - th) / 2, fs, white(255), &txt, true);
    }
    for r in 0..31i32 {
        let day = (r + 1) as u32;
        let ry = y + hdr_h + r * rh;
        if r % 2 == 1 { fill_rrect(canvas, x, ry, w as u32, rh as u32, 0.0, with_alpha(rgba(&cfg.style.header_bg_color), 70), 1.0); }
        let ds = ((rh as f32 * 0.6).min(labelw as f32 * 0.5)).max(5.0);
        let (_, dh) = text_size(font, ds, &day.to_string());
        draw_centered_text(canvas, font, x + labelw / 2, ry + (rh - dh) / 2, ds, rgba(&cfg.style.title_color), &day.to_string());
        for m in 0..12usize {
            if day > days_in_month(year, (m + 1) as u32) { continue; }
            let cx = x + labelw + m as i32 * cw;
            let idx = NaiveDate::from_ymd_opt(year, (m + 1) as u32, day).map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
            let hol = holidays[m].is_holiday(day);
            let color = day_color(cfg, idx, hol);
            if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && hol) {
                fill_rrect(canvas, cx, ry, cw as u32, rh as u32, 0.0, color, 0.17);
            }
            let fs = ((rh as f32 * 0.58).min(cw as f32 * 0.62)).max(4.0);
            let s = day.to_string();
            let (_, lh) = text_size(font, fs, &s);
            draw_centered_text(canvas, font, cx + cw / 2, ry + (rh - lh) / 2, fs, color, &s);
        }
    }
    let grid = with_alpha(rgba(&cfg.style.grid_color), 150);
    draw_line_v(canvas, x, y, h, 1, grid);
    draw_line_v(canvas, x + labelw, y, h, 1, grid);
    for m in 0..=12 { draw_line_v(canvas, x + labelw + m as i32 * cw, y, h, 1, grid); }
    for r in 0..=31 { draw_line_h(canvas, x, y + hdr_h + r * rh, w, 1, grid); }
    draw_line_h(canvas, x, y, w, 1, grid);
}

fn draw_vertical_year(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, xc: i32, y: i32, h: i32, year: i32, color: Rgba<u8>) {
    let s = year.to_string();
    let n = s.chars().count().max(1);
    let fs = ((h as f32 / n as f32) * 0.55).min(mm(cfg, 14.0)).max(8.0);
    let lh = (fs * 1.12) as i32;
    let mut cy = y + (h - lh * n as i32) / 2;
    for ch in s.chars() {
        let t = ch.to_string();
        let (_, th) = text_size(font, fs, &t);
        draw_centered_text(canvas, font, xc, cy + (lh - th) / 2, fs, color, &t);
        cy += lh;
    }
}

fn months_grid(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, area: (i32, i32, i32, i32), cols: usize, rows: usize, cycle: Option<&[&str]>) {
    let (x, y, w, h) = inset(area, mm(cfg, 1.0) as i32);
    let gap = mm(cfg, 1.2) as i32;
    let cw = (w / cols as i32).max(1);
    let ch = (h / rows as i32).max(1);
    for i in 0..12 {
        let mut c = cfg.clone();
        if let Some(pal) = cycle {
            c.style.banner_color = pal[i % pal.len()].into();
            c.style.header_bg_color = pal[i % pal.len()].into();
            c.style.banner_gradient_to = None;
            c.style.banner_text_color = "#FFFFFF".into();
        }
        monthly::draw_month_compact(canvas, font, x + (i % cols) as i32 * cw + gap / 2, y + (i / cols) as i32 * ch + gap / 2, (cw - gap).max(1), (ch - gap).max(1), cfg.calendar.year, (i + 1) as u32, &c);
    }
}

fn note_lines(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, area: (i32, i32, i32, i32), label: &str, lines: usize) {
    let (x, y, w, h) = area;
    if w < 40 || h < 30 { return; }
    fill_rrect(canvas, x, y, w as u32, h as u32, mm(cfg, 1.5), white(245), 0.96);
    stroke_rrect(canvas, x, y, w as u32, h as u32, mm(cfg, 1.5), with_alpha(rgba(&cfg.style.grid_color), 180), mm(cfg, 0.25).max(1.0));
    let p = mm(cfg, 2.0) as i32;
    let ts = mm(cfg, 2.6).max(9.0);
    draw_text_w(canvas, font, x + p, y + p, ts, rgba(&cfg.style.title_color), label, true);
    let top = y + p + ts as i32 + mm(cfg, 1.0) as i32;
    let step = ((y + h - p - top) / lines.max(1) as i32).max(mm(cfg, 5.0) as i32);
    for i in 0..lines {
        let ly = top + i as i32 * step;
        if ly + step > y + h { break; }
        draw_line_h(canvas, x + p, ly + step - mm(cfg, 0.6) as i32, w - 2 * p, 1, with_alpha(rgba(&cfg.style.grid_color), 130));
    }
}

fn wrap(font: &ab_glyph::FontArc, size: f32, text: &str, max_w: i32, max_lines: usize) -> Vec<String> {
    let mut out = Vec::new();
    for word in text.split_whitespace() {
        let candidate = match out.last() { Some(s) => format!("{s} {word}"), None => word.to_string() };
        if text_size(font, size, &candidate).0 <= max_w || out.is_empty() {
            if out.is_empty() { out.push(candidate); } else { *out.last_mut().unwrap() = candidate; }
        } else { out.push(word.to_string()); }
    }
    out.truncate(max_lines);
    out
}

pub fn annuale_tabella(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let band = (clamp_safe(n.3 as f32 * 0.11, mm(cfg, 16.0), mm(cfg, 26.0))) as i32;
    logo_area(cfg, &mut canvas, &font, n.0, n.1, band);
    let ts = (band as f32 * 0.55).min(mm(cfg, 16.0));
    let (txt, ts) = fit_text_scaled(&font, ts, mm(cfg, 7.0), &format!("Calendario {year}"), n.2 - band - mm(cfg, 8.0) as i32);
    let (_, th) = text_size(&font, ts, &txt);
    draw_text_w(&mut canvas, &font, n.0 + band + mm(cfg, 5.0) as i32, n.1 + (band - th) / 2, ts, rgba(&cfg.style.title_color), &txt, true);
    let gap = mm(cfg, 2.0) as i32;
    draw_day_table(cfg, &mut canvas, &font, (n.0, n.1 + band + gap, n.2, n.3 - band - gap), year);
    Ok(canvas)
}

pub fn annuale_foto_mesi(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 2.0) as i32;
    let photo_h = (n.3 as f32 * 0.42) as i32;
    photo_area(cfg, &mut canvas, n.0, n.1, n.2, photo_h, cfg.calendar.start_month.clamp(1, 12));
    let bw = (n.2 as f32 * 0.22).max(mm(cfg, 30.0)) as i32;
    let bh = (clamp_safe(photo_h as f32 * 0.18, mm(cfg, 10.0), mm(cfg, 20.0))) as i32;
    let bx = n.0 + n.2 - bw - mm(cfg, 3.0) as i32;
    let by = n.1 + photo_h - bh - mm(cfg, 3.0) as i32;
    fill_rrect(&mut canvas, bx, by, bw as u32, bh as u32, mm(cfg, 2.0), with_alpha(rgba(&cfg.style.banner_color), 235), 1.0);
    let ts = (bh as f32 * 0.55).min(mm(cfg, 12.0));
    let (txt, ts) = fit_text_scaled(&font, ts, mm(cfg, 5.0), &year.to_string(), bw - mm(cfg, 4.0) as i32);
    let (_, th) = text_size(&font, ts, &txt);
    draw_centered_text_w(&mut canvas, &font, bx + bw / 2, by + (bh - th) / 2, ts, rgba(&cfg.style.banner_text_color), &txt, true);
    months_cards_grid(cfg, &mut canvas, &font, (n.0, n.1 + photo_h + gap, n.2, n.3 - photo_h - gap), 4, 3, true, false, false);
    Ok(canvas)
}

pub fn annuale_collage_lati(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let yw = mm(cfg, 9.0) as i32;
    let gap = mm(cfg, 1.5) as i32;
    let x = n.0 + yw;
    let cw = n.2 - 2 * yw;
    let side = ((cw as f32 * 0.235) as i32).max(mm(cfg, 28.0) as i32);
    let rh = (n.3 - 5 * gap) / 6;
    for i in 0..6usize {
        let y = n.1 + i as i32 * (rh + gap);
        month_card(cfg, &mut canvas, &font, x, y, side - gap, rh, year, (i + 1) as u32, Some(PALETTE[i % PALETTE.len()]), false, false);
        month_card(cfg, &mut canvas, &font, x + cw - side + gap, y, side - gap, rh, year, (i + 7) as u32, Some(PALETTE[(i + 3) % PALETTE.len()]), false, false);
    }
    let midx = x + side + gap;
    let midw = cw - 2 * side - 2 * gap;
    let ph = (n.3 - 2 * gap) / 3;
    for i in 0..3usize {
        let (_, m) = add_months(year, cfg.calendar.start_month.clamp(1, 12), i as i32 * 4);
        photo_area(cfg, &mut canvas, midx, n.1 + i as i32 * (ph + gap), midw, ph, m);
    }
    draw_vertical_year(cfg, &mut canvas, &font, n.0 + yw / 2, n.1, n.3, year, rgba(&cfg.style.title_color));
    draw_vertical_year(cfg, &mut canvas, &font, n.0 + n.2 - yw / 2, n.1, n.3, year, rgba(&cfg.style.title_color));
    Ok(canvas)
}

pub fn annuale_colonne_giorni(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let bh = mm(cfg, 12.0) as i32;
    banner(cfg, &mut canvas, &font, n.0, n.1, n.2, bh, &format!("Calendario {year}"), false);
    let gap = mm(cfg, 2.0) as i32;
    draw_day_table(cfg, &mut canvas, &font, (n.0, n.1 + bh + gap, n.2, n.3 - bh - gap), year);
    Ok(canvas)
}

pub fn one_page_color(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let dark = is_dark_bg(cfg);
    let mut c = cfg.clone();
    if dark {
        c.style.text_color = "#E5E7EB".into();
        c.style.title_color = "#FFFFFF".into();
        c.style.header_color = "#CBD5E1".into();
        c.style.grid_color = "#64748B".into();
    }
    let (w, h) = c.page.pixel_size();
    let mut canvas = make_background(w, h, &c.style.background);
    let font = load_font(&c.style.font_path)?;
    let n = px(&c, monthly::content_norm(&c));
    let bh = mm(&c, 12.0) as i32;
    banner(&c, &mut canvas, &font, n.0, n.1, n.2, bh, &format!("Calendario {year}"), false);
    let gap = mm(&c, 1.5) as i32;
    months_cards_grid(&c, &mut canvas, &font, (n.0, n.1 + bh + gap, n.2, n.3 - bh - gap), 4, 3, true, false, dark);
    Ok(canvas)
}

pub fn one_page_card(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let mut c = cfg.clone();
    c.style.background = Background::Color("#0E1117".into());
    c.style.text_color = "#E5E7EB".into();
    c.style.title_color = "#FFFFFF".into();
    c.style.header_color = "#94A3B8".into();
    c.style.grid_color = "#475569".into();
    c.style.banner_color = "#1E293B".into();
    c.style.banner_gradient_to = Some("#334155".into());
    c.style.banner_text_color = "#FFFFFF".into();
    let (w, h) = c.page.pixel_size();
    let mut canvas = make_background(w, h, &c.style.background);
    let font = load_font(&c.style.font_path)?;
    let n = px(&c, monthly::content_norm(&c));
    let bh = mm(&c, 12.0) as i32;
    banner(&c, &mut canvas, &font, n.0, n.1, n.2, bh, &format!("Calendario {year}"), false);
    let gap = mm(&c, 1.5) as i32;
    months_cards_grid(&c, &mut canvas, &font, (n.0, n.1 + bh + gap, n.2, n.3 - bh - gap), 3, 4, true, true, true);
    Ok(canvas)
}

pub fn annuale_note(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let margin = mm(cfg, cfg.page.margin_mm) as i32;
    let n = px(cfg, monthly::content_norm(cfg));
    banner(cfg, &mut canvas, &font, n.0, margin, n.2, (n.1 - margin).max(mm(cfg, 10.0) as i32), &format!("Calendario {year}"), false);
    let gap = mm(cfg, 2.0) as i32;
    let notes_h = (n.3 as f32 * 0.20).round().max(mm(cfg, 20.0)) as i32;
    let grid = (n.0, n.1, n.2, (n.3 - notes_h - gap).max(mm(cfg, 30.0) as i32));
    months_grid(cfg, &mut canvas, &font, grid, 4, 3, None);
    note_lines(cfg, &mut canvas, &font, (n.0, n.1 + grid.3 + gap, n.2, notes_h), "NOTE", 6);
    Ok(canvas)
}

pub fn poster_annuale(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let margin = mm(cfg, cfg.page.margin_mm) as i32;
    let n = px(cfg, monthly::content_norm(cfg));
    let bh = (h as f32 * 0.14).max(mm(cfg, 22.0)) as i32;
    banner(cfg, &mut canvas, &font, n.0, margin, n.2, bh, &year.to_string(), true);
    let mut area = n;
    area.1 += bh + mm(cfg, 2.0) as i32;
    area.3 = (area.3 - bh - mm(cfg, 2.0) as i32).max(mm(cfg, 30.0) as i32);
    let cols = if area.2 >= area.3 { 6 } else { 4 };
    months_grid(cfg, &mut canvas, &font, area, cols, 12 / cols, None);
    Ok(canvas)
}

pub fn omino_logo(cfg: &AppConfig, year: i32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let margin = mm(cfg, cfg.page.margin_mm) as i32;
    let n = px(cfg, monthly::content_norm(cfg));
    let bh = (n.1 - margin).max(mm(cfg, 14.0) as i32);
    let logo = cfg.logo_path.as_deref();
    let mut logo_cfg = cfg.photo.clone();
    logo_cfg.fit = crate::config::PhotoFit::Contain;
    logo_cfg.rotation_deg = 0.0;
    let lx = n.0;
    let ls = bh.min(n.2 / 5);
    if let Some(path) = logo {
        place_photo_path(&mut canvas, &logo_cfg, Some(path), lx as i64, margin as i64, ls as u32, ls as u32);
    } else {
        fill_rrect(&mut canvas, lx, margin, ls as u32, ls as u32, mm(cfg, 2.0), rgba(&cfg.style.banner_color), 1.0);
        let txt = "OMO";
        let (tw, th) = text_size(&font, mm(cfg, 6.0), txt);
        draw_centered_text(&mut canvas, &font, lx + ls / 2, margin + (ls - th) / 2, mm(cfg, 6.0), rgba(&cfg.style.title_color), txt);
        let _ = tw;
    }
    let ts = (bh as f32 * 0.62).min(mm(cfg, 18.0));
    let (txt, ts) = fit_text_scaled(&font, ts, mm(cfg, 6.0), &format!("{year}"), n.2 - ls - mm(cfg, 8.0) as i32);
    let (_, th) = text_size(&font, ts, &txt);
    draw_text_w(&mut canvas, &font, lx + ls + mm(cfg, 4.0) as i32, margin + (bh - th) / 2, ts, rgba(&cfg.style.title_color), &txt, true);
    let pal = ["#E76F51", "#2A9D8F", "#E9C46A", "#457B9D", "#8E7DBE", "#F4A261"];
    let cols = if n.2 >= n.3 { 6 } else { 4 };
    months_grid(cfg, &mut canvas, &font, n, cols, 12 / cols, Some(&pal));
    Ok(canvas)
}

pub fn mensile_celle_foto(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.0) as i32;
    let mini_h = clamp_safe(n.3 as f32 * 0.16, mm(cfg, 30.0), mm(cfg, 65.0)) as i32;
    let grid_h = n.3 - mini_h - gap * 2;
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let cw = (n.2 - gap * 6) / 7;
    let hh = mm(cfg, 5.0) as i32;
    let rows = grid.weeks.len().max(1) as i32;
    let ch = (grid_h - hh - gap * (rows - 1)) / rows;
    for c in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
        let hdr_color = if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) } else { rgba(&cfg.style.header_color) };
        let (tw, th) = text_size(&font, mm(cfg, 2.6), "M");
        draw_centered_text(&mut canvas, &font, n.0 + c as i32 * cw + cw / 2, n.1 + (hh - th) / 2, mm(cfg, 2.6), hdr_color, &headers[c].chars().take(2).collect::<String>());
        let _ = tw;
    }
    for (r, week) in grid.weeks.iter().enumerate() {
        for c in 0..7usize {
            let Some(day) = week[c] else { continue };
            let x = n.0 + c as i32 * cw;
            let y = n.1 + hh + gap + r as i32 * (ch + gap);
            let cw = (cw - 2).max(4);
            let ch = (ch - 2).max(4);
            let date = NaiveDate::from_ymd_opt(year, month, day);
            let cell = date.and_then(|d| cfg.photo.cell_for(d));
            if let Some(photo) = cell.and_then(|c| c.photo.as_deref()) {
                place_photo_path(&mut canvas, &cfg.photo, Some(photo), x as i64, y as i64, cw as u32, ch as u32);
            } else {
                fill_rrect(&mut canvas, x, y, cw as u32, ch as u32, mm(cfg, 1.0), Rgba([238, 242, 247, 255]), 1.0);
            }
            stroke_rrect(&mut canvas, x, y, cw as u32, ch as u32, mm(cfg, 1.0), with_alpha(rgba(&cfg.style.grid_color), 180), mm(cfg, 0.2).max(1.0));
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let is_hol = holidays.is_holiday(day);
            let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
                else if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) }
                else { rgba(&cfg.style.title_color) };
            let ds = mm(cfg, 3.2).max(9.0);
            let label = day.to_string();
            let (lw, lh) = text_size(&font, ds, &label);
            fill_rrect(&mut canvas, x + mm(cfg, 0.6) as i32, y + mm(cfg, 0.6) as i32, ((lw + mm(cfg, 2.0) as i32).max(1) as u32).min(cw as u32), ((lh + mm(cfg, 1.0) as i32).max(1) as u32).min(ch as u32), mm(cfg, 0.8), white(235), 0.85);
            draw_text(&mut canvas, &font, x + mm(cfg, 1.6) as i32, y + mm(cfg, 1.1) as i32, ds, color, &label);
            if let Some(txt) = cell.and_then(|c| c.text.as_deref()) {
                let fs = mm(cfg, 2.3).max(7.0);
                let (t, fs) = fit_text_scaled(&font, fs, fs * 0.6, txt, cw - mm(cfg, 1.2) as i32);
                let lines = wrap(&font, fs, &t, cw - mm(cfg, 1.2) as i32, 3);
                let (_, lh) = text_size(&font, fs, "M");
                for (i, line) in lines.iter().enumerate() {
                    let ly = y + ch - mm(cfg, 1.0) as i32 - (lines.len() as i32 - i as i32) * (lh + 1);
                    if ly > y + lh { draw_text(&mut canvas, &font, x + mm(cfg, 0.6) as i32, ly, fs, Rgba([30, 41, 59, 255]), line); }
                }
            }
        }
    }
    let mw = (n.2 - gap) / 2;
    let my = n.1 + grid_h + gap * 2;
    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    monthly::draw_mini_month(&mut canvas, &font, n.0, my, mw - gap / 2, mini_h - gap, py, pm, cfg);
    monthly::draw_mini_month(&mut canvas, &font, n.0 + mw + gap / 2, my, mw - gap, mini_h - gap, ny, nm, cfg);
    Ok(canvas)
}

pub fn tavolo_colonne(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let title_h = mm(cfg, 12.0) as i32;
    banner(cfg, &mut canvas, &font, n.0, n.1, n.2, title_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), false);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let dim = days_in_month(year, month);
    let cols = if n.2 >= n.3 { 3 } else { 2 };
    let rows = ((dim as usize + cols - 1) / cols) as i32;
    let top = n.1 + title_h + mm(cfg, 2.0) as i32;
    let ch = (n.1 + n.3 - top) / rows.max(1);
    let cw = n.2 / cols as i32;
    let numw = mm(cfg, 10.0) as i32;
    for r in 0..rows {
        for c in 0..cols {
            let day = (c as u32 * rows as u32 + r as u32) + 1;
            if day > dim { continue; }
            let x = n.0 + c as i32 * cw;
            let y = top + r * ch;
            if r % 2 == 0 { fill_rrect(&mut canvas, x, y, (cw - 1).max(1) as u32, (ch - 1).max(1) as u32, 0.0, with_alpha(rgba(&cfg.style.header_bg_color), 60), 1.0); }
            let idx = NaiveDate::from_ymd_opt(year, month, day).map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
            let is_hol = holidays.is_holiday(day);
            let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
                else if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) }
                else { rgba(&cfg.style.text_color) };
            let fs = (ch as f32 * 0.6).min(mm(cfg, 5.0)).max(7.0);
            let (_dw, dh) = text_size(&font, fs, &day.to_string());
            draw_centered_text(&mut canvas, &font, x + numw / 2, y + (ch - dh) / 2, fs, color, &day.to_string());
            draw_line_v_local(&mut canvas, x + numw, y + mm(cfg, 0.5) as i32, ch - mm(cfg, 1.0) as i32, with_alpha(rgba(&cfg.style.grid_color), 140));
            let mut parts: Vec<String> = Vec::new();
            if cfg.calendar.show_holiday_names { parts.extend(holidays.names_for(day).iter().cloned()); }
            if let Some(txt) = NaiveDate::from_ymd_opt(year, month, day).and_then(|d| cfg.photo.cell_for(d)).and_then(|c| c.text.as_deref()) { parts.push(txt.to_string()); }
            let note = parts.join(" · ");
            let (note, nfs) = fit_text_scaled(&font, fs * 0.82, fs * 0.5, &note, cw - numw - mm(cfg, 2.0) as i32);
            let (_, nh) = text_size(&font, nfs, &note);
            draw_text(&mut canvas, &font, x + numw + mm(cfg, 1.0) as i32, y + (ch - nh) / 2, nfs, rgba(&cfg.style.text_color), &note);
        }
    }
    Ok(canvas)
}
fn draw_line_v_local(canvas: &mut RgbaImage, x: i32, y: i32, len: i32, color: Rgba<u8>) {
    for dy in 0..len.max(0) {
        let (px, py) = (x as u32, (y + dy) as u32);
        if px < canvas.width() && py < canvas.height() { canvas.put_pixel(px, py, color); }
    }
}

/// Mini-mese laterale del Fratino: rect della colonna rispettato, righe compatte senza buchi.
fn draw_side_month(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc, x: i32, y: i32, w: i32, h: i32, year: i32, month: u32) {
    if w < 36 || h < 40 { return; }
    let rad = mm(cfg, 1.2);
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, white(252), 0.97);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 180), mm(cfg, 0.2).max(1.0));
    let p = mm(cfg, 1.2) as i32;
    let ix = x + p;
    let iy = y + p;
    let iw = (w - 2 * p).max(1);
    let ih = (h - 2 * p).max(1);
    let ts = (clamp_safe(h as f32 * 0.042, mm(cfg, 2.4), mm(cfg, 4.2))) as i32 as f32;
    let (title, ts) = fit_text_scaled(font, ts, mm(cfg, 1.8), &format!("{} {}", month_name_short(month, &cfg.locale.primary), year), iw);
    let (_, th) = text_size(font, ts, &title);
    draw_centered_text_w(canvas, font, ix + iw / 2, iy, ts, rgba(&cfg.style.title_color), &title, true);
    let top = iy + th + mm(cfg, 0.8) as i32;
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let cw = (iw / 7).max(1);
    let hh = ((ts * 1.6) as i32).min(ih / 8).max(8);
    fill_rrect(canvas, ix, top, (cw * 7) as u32, hh as u32, mm(cfg, 0.5), rgba(&cfg.style.header_bg_color), 1.0);
    let hfs = (hh as f32 * 0.75).min(cw as f32 * 0.8).max(5.0);
    for c in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
        let hd = headers[c].chars().take(1).collect::<String>();
        let (_, lh) = text_size(font, hfs, &hd);
        draw_centered_text(canvas, font, ix + c as i32 * cw + cw / 2, top + (hh - lh) / 2, hfs, weekday_color(cfg, idx, true), &hd);
    }
    let rows = grid.weeks.len().max(5);
    let cell_h = ((iy + ih - top - hh) / rows as i32).max(5);
    let fs = (cell_h as f32 * 0.62).min(cw as f32 * 0.72).min(mm(cfg, 2.8)).max(5.0);
    for (r, week) in grid.weeks.iter().enumerate() {
        let cy = top + hh + r as i32 * cell_h;
        if cy + cell_h > iy + ih { break; }
        for c in 0..7usize {
            let Some(day) = week[c] else { continue };
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let color = weekday_color(cfg, idx, false);
            if cfg.calendar.highlight_weekends && idx >= 5 {
                fill_rrect(canvas, ix + c as i32 * cw + 1, cy + 1, (cw - 2).max(1) as u32, (cell_h - 2).max(1) as u32, mm(cfg, 0.4), color, 0.12);
            }
            let s = day.to_string();
            let (_, lh) = text_size(font, fs, &s);
            let ty = cy + (cell_h - lh) / 2;
            if ty + lh <= iy + ih {
                draw_centered_text(canvas, font, ix + c as i32 * cw + cw / 2, ty, fs, color, &s);
            }
        }
    }
}
fn weekday_color(cfg: &AppConfig, idx_mon0: u32, header: bool) -> Rgba<u8> {
    if cfg.calendar.highlight_weekends && idx_mon0 == 6 { rgba(&cfg.style.sunday_color) }
    else if cfg.calendar.highlight_weekends && idx_mon0 == 5 { rgba(&cfg.style.saturday_color) }
    else if header { rgba(&cfg.style.header_color) }
    else { rgba(&cfg.style.text_color) }
}

pub fn fratino(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.5) as i32;
    let side = (n.2 as f32 * 0.17).max(mm(cfg, 30.0)) as i32;
    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    draw_side_month(cfg, &mut canvas, &font, n.0, n.1, side - gap / 2, n.3, py, pm);
    draw_side_month(cfg, &mut canvas, &font, n.0 + n.2 - side + gap / 2, n.1, side - gap / 2, n.3, ny, nm);
    let cx = n.0 + side + gap;
    let cw = n.2 - 2 * side - 2 * gap;
    let title_h = mm(cfg, 13.0) as i32;
    banner(cfg, &mut canvas, &font, cx, n.1, cw, title_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), false);
    let dim = days_in_month(year, month);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let note_h = (n.3 as f32 * 0.34).max(mm(cfg, 35.0)) as i32;
    let days_top = n.1 + title_h + gap;
    let days_h = n.1 + n.3 - gap - note_h - days_top;
    let rows = ((dim as usize + 1) / 2) as i32;
    let rh = days_h / rows.max(1);
    let colw = cw / 2;
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    for i in 0..dim {
        let col = i / rows as u32;
        let row = i % rows as u32;
        let x = cx + col as i32 * colw;
        let y = days_top + row as i32 * rh;
        let date = NaiveDate::from_ymd_opt(year, month, i + 1);
        let idx = date.map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
        let is_hol = holidays.is_holiday(i + 1);
        let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
            else if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) }
            else { rgba(&cfg.style.text_color) };
        let fs = (rh as f32 * 0.62).min(mm(cfg, 4.5)).max(7.0);
        let (_dw, dh) = text_size(&font, fs, &(i + 1).to_string());
        draw_centered_text(&mut canvas, &font, x + mm(cfg, 6.0) as i32, y + (rh - dh) / 2, fs, color, &(i + 1).to_string());
        let wd = headers[idx as usize].chars().take(2).collect::<String>();
        draw_text(&mut canvas, &font, x + mm(cfg, 13.0) as i32, y + (rh - dh) / 2, fs * 0.75, rgba(&cfg.style.header_color), &wd);
        let _ = _dw;
    }
    let nybox = n.1 + n.3 - note_h;
    let (bx, by, bw, bh) = inset((cx, nybox, cw, note_h), mm(cfg, 0.8) as i32);
    fill_rrect(&mut canvas, bx, by, bw as u32, bh as u32, mm(cfg, 1.5), white(250), 0.97);
    stroke_rrect(&mut canvas, bx, by, bw as u32, bh as u32, mm(cfg, 1.5), with_alpha(rgba(&cfg.style.grid_color), 180), mm(cfg, 0.25).max(1.0));
    let fs = mm(cfg, 2.8).max(8.0);
    let p = mm(cfg, 2.0) as i32;
    let hdr_h = (fs * 1.7) as i32;
    fill_gradient_rrect(&mut canvas, bx, by, bw as u32, hdr_h as u32, mm(cfg, 1.2), &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let (_, hh) = text_size(&font, fs, "M");
    draw_text_w(&mut canvas, &font, bx + p, by + (hdr_h - hh) / 2, fs, rgba(&cfg.style.banner_text_color), "NOTE / TESTO", true);
    let mut lines: Vec<String> = Vec::new();
    for d in cfg.photo.per_date.iter().filter(|(d, _)| d.year() == year && d.month() == month) {
        if let Some(t) = d.1.text.as_deref() { lines.push(format!("{:02} {}", d.0.day(), t)); }
    }
    for (day, names) in &holidays.by_day {
        if cfg.calendar.show_holiday_names { lines.push(format!("{:02} {}", day, names.join(" · "))); }
    }
    if lines.is_empty() { lines.push("Nessuna nota".into()); }
    let lh = fs as i32 + mm(cfg, 0.9) as i32;
    let max_lines = ((bh - hdr_h - 2 * p) / lh).max(1) as usize;
    for (i, line) in lines.into_iter().take(max_lines).enumerate() {
        let ly = by + hdr_h + p + i as i32 * lh;
        draw_line_h(&mut canvas, bx + p, ly + lh - mm(cfg, 0.5) as i32, bw - 2 * p, 1, with_alpha(rgba(&cfg.style.grid_color), 110));
        let (t, s) = fit_text_scaled(&font, fs * 0.9, fs * 0.6, &line, bw - 2 * p);
        draw_text(&mut canvas, &font, bx + p, ly, s, rgba(&cfg.style.text_color), &t);
    }
    Ok(canvas)
}

/// Layout olandese: foto in alto, titolo mese/anno, 2 colonne giorni 1-15 / 16-31
/// con giorno settimana e santi/feste, mini-mesi precedente/successivo ai lati, logo in basso.
pub fn mensile_olandese(cfg: &AppConfig, year: i32, month: u32, second_photo: bool) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.6) as i32;
    let top_h = (n.3 as f32 * if second_photo { 0.30 } else { 0.36 }) as i32;
    photo_area(cfg, &mut canvas, n.0, n.1, n.2, top_h, month);

    let title_h = mm(cfg, 13.0) as i32;
    let title_y = n.1 + top_h + gap;
    banner(cfg, &mut canvas, &font, n.0, title_y, n.2, title_h,
        &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);

    let logo_h = mm(cfg, 12.0) as i32;
    let logo_y = n.1 + n.3 - logo_h;
    let content_top = title_y + title_h + gap;
    let mut content_bottom = logo_y - gap;

    if second_photo {
        let bottom_h = (n.3 as f32 * 0.17) as i32;
        let bottom_y = logo_y - gap - bottom_h;
        photo_area(cfg, &mut canvas, n.0, bottom_y, n.2, bottom_h, month);
        // banner sovrapposto alla foto inferiore
        let bw = (n.2 as f32 * 0.46) as i32;
        let bh = mm(cfg, 8.0) as i32;
        let bx = n.0 + n.2 - bw - mm(cfg, 2.0) as i32;
        let by = bottom_y + bottom_h - bh - mm(cfg, 2.0) as i32;
        banner(cfg, &mut canvas, &font, bx, by, bw, bh, &year.to_string(), false);
        content_bottom = bottom_y - gap;
    }

    // fascia logo in basso
    fill_gradient_rrect(&mut canvas, n.0, logo_y, n.2 as u32, logo_h as u32, mm(cfg, 2.5),
        &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let ls = (logo_h - mm(cfg, 2.4) as i32).max(8);
    logo_area(cfg, &mut canvas, &font, n.0 + mm(cfg, 1.2) as i32, logo_y + (logo_h - ls) / 2, ls);
    let ytxt = year.to_string();
    let (yt, ys) = fit_text_scaled(&font, mm(cfg, 6.0), mm(cfg, 3.0), &ytxt, n.2 - ls - mm(cfg, 8.0) as i32);
    let (_, yh) = text_size(&font, ys, &yt);
    draw_text_w(&mut canvas, &font, n.0 + n.2 - mm(cfg, 3.0) as i32 - text_size(&font, ys, &yt).0 as i32,
        logo_y + (logo_h - yh) / 2, ys, rgba(&cfg.style.banner_text_color), &yt, true);

    // mini-mesi laterali
    let side_w = (n.2 as f32 * 0.17).max(mm(cfg, 22.0)) as i32;
    let content_h = (content_bottom - content_top).max(10);
    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    draw_side_month(cfg, &mut canvas, &font, n.0, content_top, side_w - gap / 2, content_h, py, pm);
    draw_side_month(cfg, &mut canvas, &font, n.0 + n.2 - side_w + gap / 2, content_top, side_w - gap / 2, content_h, ny, nm);

    // elenco giorni su 2 colonne
    let cx = n.0 + side_w + gap;
    let cw = (n.2 - 2 * side_w - 2 * gap).max(20);
    let colw = (cw - gap) / 2;
    let dim = days_in_month(year, month);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let rows = 16i32;
    let rh = (content_h / rows).max(4);
    let wdw = mm(cfg, 7.5) as i32;
    let dnum_w = mm(cfg, 6.0) as i32;
    let name_x = wdw + dnum_w;
    for c in 0..2i32 {
        let col_x = cx + c * (colw + gap);
        let start = if c == 0 { 1 } else { 16 };
        let end = if c == 0 { 15.min(dim) } else { dim };
        for day in start..=end {
            let r = (day - start) as i32;
            let y = content_top + r * rh;
            let date = NaiveDate::from_ymd_opt(year, month, day);
            let idx = date.map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
            let is_hol = holidays.is_holiday(day);
            let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
                else if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) }
                else { rgba(&cfg.style.text_color) };
            if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && is_hol) {
                fill_rrect(&mut canvas, col_x, y, colw as u32, rh as u32, mm(cfg, 0.4), color, 0.10);
            }
            if r > 0 {
                draw_line_h(&mut canvas, col_x, y, colw, 1, with_alpha(rgba(&cfg.style.grid_color), 70));
            }
            let fs = (rh as f32 * 0.62).min(mm(cfg, 3.4)).max(5.0);
            let wd = headers[idx as usize].chars().take(2).collect::<String>();
            let (_, wh) = text_size(&font, fs * 0.78, &wd);
            draw_text(&mut canvas, &font, col_x + mm(cfg, 0.6) as i32, y + (rh - wh) / 2, fs * 0.78, weekday_color(cfg, idx, false), &wd);
            let ds = day.to_string();
            let (_, dh) = text_size(&font, fs, &ds);
            draw_text(&mut canvas, &font, col_x + wdw, y + (rh - dh) / 2, fs, color, &ds);
            let names = holidays.names_for(day);
            if !names.is_empty() || cfg.calendar.show_holiday_names {
                let raw = names.join(" · ");
                if !raw.is_empty() {
                    let maxw = (colw - name_x - mm(cfg, 0.8) as i32).max(8);
                    let (txt, nfs) = fit_text_scaled(&font, fs * 0.80, fs * 0.48, &raw, maxw);
                    let (_, nh) = text_size(&font, nfs, &txt);
                    draw_text(&mut canvas, &font, col_x + name_x, y + (rh - nh) / 2, nfs, color, &txt);
                }
            }
        }
    }
    Ok(canvas)
}

/// Striscia verticale stretta: header mese/anno colorato, elenco 1..N con weekend/feste.
pub fn mensile_colonna31(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.4) as i32;
    let title_h = mm(cfg, 17.0) as i32;
    banner(cfg, &mut canvas, &font, n.0, n.1, n.2, title_h,
        &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);

    let dim = days_in_month(year, month);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let top = n.1 + title_h + gap;
    let avail_h = (n.1 + n.3 - top).max(10);
    let rh = (avail_h / 31).max(4);
    let num_w = mm(cfg, 9.0) as i32;
    let wd_w = mm(cfg, 7.0) as i32;
    let fs = (rh as f32 * 0.60).min(mm(cfg, 4.0)).max(5.0);
    for day in 1..=dim {
        let r = (day - 1) as i32;
        let y = top + r * rh;
        let date = NaiveDate::from_ymd_opt(year, month, day);
        let idx = date.map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
        let is_hol = holidays.is_holiday(day);
        let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
            else if cfg.calendar.highlight_weekends && idx >= 5 { rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color }) }
            else { rgba(&cfg.style.text_color) };
        if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && is_hol) {
            fill_rrect(&mut canvas, n.0, y, n.2 as u32, (rh - 1).max(1) as u32, mm(cfg, 0.8), color, 0.14);
        }
        if r % 2 == 1 {
            fill_rrect(&mut canvas, n.0, y + rh - 1, n.2 as u32, 1, 0.0, with_alpha(rgba(&cfg.style.grid_color), 80), 1.0);
        }
        let ds = day.to_string();
        let (_, dh) = text_size(&font, fs, &ds);
        draw_text(&mut canvas, &font, n.0 + mm(cfg, 2.0) as i32, y + (rh - dh) / 2, fs, color, &ds);
        let wd = headers[idx as usize].chars().take(3).collect::<String>();
        let (_, wh) = text_size(&font, fs * 0.72, &wd);
        draw_text(&mut canvas, &font, n.0 + num_w, y + (rh - wh) / 2, fs * 0.72, weekday_color(cfg, idx, false), &wd);
        let names = holidays.names_for(day);
        if !names.is_empty() && cfg.calendar.show_holiday_names {
            let raw = names.join(" · ");
            let maxw = (n.2 - num_w - wd_w - mm(cfg, 2.0) as i32).max(8);
            if maxw > 12 {
                let (txt, nfs) = fit_text_scaled(&font, fs * 0.78, fs * 0.48, &raw, maxw);
                let (_, nh) = text_size(&font, nfs, &txt);
                if nh <= rh + 1 {
                    draw_text(&mut canvas, &font, n.0 + num_w + wd_w, y + (rh - nh) / 2, nfs, color, &txt);
                }
            }
        }
    }
    Ok(canvas)
}

// ---- Nuovi mensili parete ----

fn module_toggles(cfg: &AppConfig, year: i32, month: u32) -> crate::config::ModuleToggles {
    cfg.modules_for_month(year, month)
}

/// Box note con intestazione e quadretti.
fn draw_notes_box(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, title: &str) {
    if w < 20 || h < 18 { return; }
    let rad = mm(cfg, 1.5);
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, white(250), 0.97);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 180), mm(cfg, 0.25).max(1.0));
    let p = mm(cfg, 1.4) as i32;
    let nh = clamp_safe(h as f32 * 0.14, mm(cfg, 4.5), mm(cfg, 9.0)) as i32;
    fill_gradient_rrect(canvas, x + p, y + p, (w - 2 * p).max(1) as u32, nh as u32, rad * 0.6, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let nfs = (nh as f32 * 0.55).max(6.0);
    let (_, nfh) = text_size(font, nfs, title);
    draw_centered_text_w(canvas, font, x + w / 2, y + p + (nh - nfh) / 2, nfs, rgba(&cfg.style.banner_text_color), title, true);
    let gx = x + p;
    let gy = y + p + nh + p;
    let gw = (w - 2 * p).max(4);
    let gh = (y + h - p - gy).max(4);
    draw_quadretti(cfg, canvas, gx, gy, gw, gh, mm(cfg, 4.2).max(5.0) as i32);
}

/// Striscia compatta con fase lunare e orari sole approssimati.
pub(crate) fn draw_moon_sun_strip(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, year: i32, month: u32) {
    if w < 40 || h < 12 { return; }
    let rad = mm(cfg, 1.5);
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.header_bg_color), 180), 1.0);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 120), mm(cfg, 0.2).max(1.0));
    let date = NaiveDate::from_ymd_opt(year, month, 15).unwrap_or_else(|| NaiveDate::from_ymd_opt(2000, 1, 1).unwrap());
    let base = NaiveDate::from_ymd_opt(2000, 1, 6).unwrap();
    let age = (date - base).num_days().rem_euclid(29_530_588_853) as f32 / 1_000_000_000.0;
    let phase = match age {
        a if a < 1.8 || a >= 27.7 => "novilunio",
        a if a < 5.5 => "luna crescente",
        a if a < 9.2 => "primo quarto",
        a if a < 12.9 => "gibbosa crescente",
        a if a < 16.6 => "plenilunio",
        a if a < 20.3 => "gibbosa calante",
        a if a < 24.0 => "ultimo quarto",
        _ => "luna calante",
    };
    let doy = date.ordinal() as f32;
    let decl = (-23.44_f32).to_radians() * ((2.0 * std::f32::consts::PI * (doy + 10.0) / 365.25).cos());
    let lat = 42.0_f32.to_radians();
    let cos_h = clamp_safe(-lat.tan() * decl.tan(), -1.0, 1.0);
    let day_len = 2.0 * cos_h.acos().to_degrees() / 15.0;
    let rise = 12.0 - day_len / 2.0;
    let set = 12.0 + day_len / 2.0;
    let fmt = |h: f32| { let m = (h * 60.0).round() as i32; format!("{:02}:{:02}", (m / 60).rem_euclid(24), m.rem_euclid(60)) };
    let txt = format!("Luna: {}  ·  Sole: {}–{}", phase, fmt(rise), fmt(set));
    let fs = clamp_safe(h as f32 * 0.48, 6.0, mm(cfg, 3.2));
    let (txt, fs) = fit_text_scaled(font, fs, 5.0, &txt, w - mm(cfg, 3.0) as i32);
    let (_, th) = text_size(font, fs, &txt);
    draw_centered_text_w(canvas, font, x + w / 2, y + (h - th) / 2, fs, rgba(&cfg.style.header_color), &txt, false);
}

/// Almanacco compatto per template senza colonna dedicata.
fn draw_compact_almanacco(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, month: u32) {
    let (s1, s2) = signs_for_month(month);
    let mut lines = vec![format!("{s1} · {s2}")];
    if let Some(l) = orto_lines(month).first() { lines.push((*l).to_string()); }
    almanacco_box(cfg, canvas, font, x, y, w, h, "ALMANACCO", &lines, false);
}

/// Elenco giorni [start..=end] in righe compatte con numero, giorno settimana e festività.
#[allow(clippy::too_many_arguments)]
fn day_range_column(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, year: i32, month: u32, start: u32, end: u32) {
    if w < 20 || h < 20 { return; }
    let dim = days_in_month(year, month);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let mods = module_toggles(cfg, year, month);
    let count = (end.saturating_sub(start) + 1).max(1) as i32;
    let rh = (h / count.max(1)).max(4);
    let num_w = clamp_safe(w as f32 * 0.22, mm(cfg, 6.0), mm(cfg, 12.0)) as i32;
    let wd_w = clamp_safe(w as f32 * 0.18, mm(cfg, 5.0), mm(cfg, 9.0)) as i32;
    let wn_w = if mods.week_numbers { mm(cfg, 4.2) as i32 } else { 0 };
    let fs = (rh as f32 * 0.58).min(mm(cfg, 5.0)).max(5.0);
    let inner_pad = mm(cfg, 0.8) as i32;
    let end = end.min(dim);
    for day in start..=end {
        let r = (day - start) as i32;
        let ry = y + r * rh;
        if r % 2 == 0 {
            fill_rrect(canvas, x, ry, w as u32, (rh - 1).max(1) as u32, mm(cfg, 0.5), with_alpha(rgba(&cfg.style.header_bg_color), 55), 1.0);
        }
        let date = NaiveDate::from_ymd_opt(year, month, day);
        let idx = date.map(|d| d.weekday().num_days_from_monday()).unwrap_or(0);
        let is_hol = holidays.is_holiday(day);
        let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
            else if cfg.calendar.highlight_weekends && idx >= 5 {
                rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color })
            } else { rgba(&cfg.style.text_color) };
        if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && is_hol) {
            fill_rrect(canvas, x + 1, ry + 1, (w - 2).max(1) as u32, (rh - 3).max(1) as u32, mm(cfg, 0.6), color, 0.12);
        }
        let ds = day.to_string();
        let (_, dh) = text_size(font, fs, &ds);
        draw_text_w(canvas, font, x + inner_pad, ry + (rh - dh) / 2, fs, color, &ds, true);
        let wd = headers.get(idx as usize).map(|s| s.chars().take(2).collect::<String>()).unwrap_or_default();
        let (_, wh) = text_size(font, fs * 0.70, &wd);
        draw_text(canvas, font, x + inner_pad + num_w, ry + (rh - wh) / 2, fs * 0.70, weekday_color(cfg, idx, false), &wd);
        if mods.namedays && cfg.calendar.show_holiday_names {
            let names = holidays.names_for(day);
            let raw = names.join(" · ");
            if !raw.is_empty() {
                let nx = x + inner_pad + num_w + wd_w;
                let maxw = (x + w - inner_pad - wn_w - nx).max(8);
                let (txt, nfs) = fit_text_scaled(font, fs * 0.72, fs * 0.42, &raw, maxw);
                let (_, nh) = text_size(font, nfs, &txt);
                draw_text(canvas, font, nx, ry + (rh - nh) / 2, nfs, color, &txt);
            }
        }
        if mods.week_numbers {
            if let Some(d) = date {
                let wk = format!("{}", d.iso_week().week());
                let (tw, _) = text_size(font, fs * 0.55, &wk);
                let wx = (x + w - inner_pad - tw).max(x);
                let (_, wh2) = text_size(font, fs * 0.55, &wk);
                draw_text(canvas, font, wx, ry + (rh - wh2) / 2, fs * 0.55, with_alpha(weekday_color(cfg, idx, false), 170), &wk);
            }
        }
        if r + 1 < count {
            draw_line_h(canvas, x + inner_pad, ry + rh - 1, (w - inner_pad * 2).max(0), 1, with_alpha(rgba(&cfg.style.grid_color), 65));
        }
    }
}

fn promo_lines(font: &ab_glyph::FontArc, size: f32, text: &str, max_w: i32, max_lines: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    for word in words {
        let cand = match out.last() { Some(s) => format!("{s} {word}"), None => word.to_string() };
        if text_size(font, size, &cand).0 <= max_w || out.is_empty() { 
            if out.is_empty() { out.push(cand); } else { *out.last_mut().unwrap() = cand; }
        } else { out.push(word.to_string()); }
    }
    out.truncate(max_lines);
    out
}

fn draw_quadretti(cfg: &AppConfig, canvas: &mut RgbaImage, x: i32, y: i32, w: i32, h: i32, step: i32) {
    let line = with_alpha(rgba(&cfg.style.grid_color), 95);
    let mut xx = x + step;
    while xx < x + w {
        draw_line_v(canvas, xx, y, h.max(0), 1, line);
        xx += step.max(3) as i32;
    }
    let mut yy = y + step;
    while yy < y + h {
        draw_line_h(canvas, x, yy, w.max(0), 1, line);
        yy += step.max(3) as i32;
    }
}

/// Fascia verticale destra con logo, anno e testo promo.
fn draw_vertical_promo_band(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, year: i32, month: u32) {
    if w < 16 || h < 40 { return; }
    let rad = mm(cfg, 3.0);
    fill_gradient_rrect(canvas, x, y, w as u32, h as u32, rad, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let pad = mm(cfg, 2.0) as i32;
    let logo_s = (w - 2 * pad).max(8);
    logo_area(cfg, canvas, font, x + pad, y + pad, logo_s);
    let fg = rgba(&cfg.style.banner_text_color);
    let mut top = y + pad + logo_s + mm(cfg, 2.0) as i32;

    let promo_h = (h as f32 * 0.34) as i32;
    let promo_y = y + h - promo_h;
    let year_bottom = promo_y - mm(cfg, 2.0) as i32;
    // mese in alto subito sotto il logo
    let month_txt = month_name(month, &cfg.locale.primary);
    let ms = mm(cfg, 4.0);
    let (mt, ms) = fit_text_scaled(font, ms, mm(cfg, 2.2), month_txt, w - 2 * pad);
    let (_, mh) = text_size(font, ms, &mt);
    draw_centered_text_w(canvas, font, x + w / 2, top, ms, fg, &mt, true);
    top += mh + mm(cfg, 1.2) as i32;
    draw_line_h(canvas, x + pad + mm(cfg, 1.0) as i32, top, (w - 2 * pad - mm(cfg, 2.0) as i32).max(1), 1, with_alpha(fg, 140));
    top += mm(cfg, 1.5) as i32;
    if year_bottom > top + mm(cfg, 8.0) as i32 {
        draw_vertical_year(cfg, canvas, font, x + w / 2, top, year_bottom - top, year, fg);
    }
    // separatore + testo promo
    draw_line_h(canvas, x + pad, promo_y, (w - 2 * pad).max(1), 1, with_alpha(fg, 140));
    let pfs = mm(cfg, 3.0).max(7.0);
    let lines = promo_lines(font, pfs, &cfg.template_opts.promo_text, w - 2 * pad, 6);
    let lh = (pfs * 1.25) as i32;
    let total = lh * lines.len() as i32;
    let mut ly = promo_y + ((promo_h - total) / 2).max(mm(cfg, 1.0) as i32);
    for line in lines {
        let (_, th) = text_size(font, pfs, &line);
        draw_centered_text_w(canvas, font, x + w / 2, ly, pfs, fg, &line, false);
        ly += lh.max(th + 1);
    }
}

/// Box modulare dell'almanacco con intestazione colorata.
fn almanacco_box(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, title: &str, lines: &[String], quadretti: bool) {
    if w < 20 || h < 18 { return; }
    let rad = mm(cfg, 1.5);
    fill_rrect(canvas, x, y, w as u32, h as u32, rad, white(250), 0.97);
    stroke_rrect(canvas, x, y, w as u32, h as u32, rad, with_alpha(rgba(&cfg.style.grid_color), 170), mm(cfg, 0.2).max(1.0));
    let p = mm(cfg, 1.2) as i32;
    let hh = mm(cfg, 5.0).max(8.0) as i32;
    fill_gradient_rrect(canvas, x + p, y + p, (w - 2 * p) as u32, hh as u32, rad * 0.6, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let ts = (hh as f32 * 0.62).max(6.0);
    let (tt, ts) = fit_text_scaled(font, ts, ts * 0.5, title, w - 4 * p);
    let (_, th) = text_size(font, ts, &tt);
    draw_centered_text_w(canvas, font, x + w / 2, y + p + (hh - th) / 2, ts, rgba(&cfg.style.banner_text_color), &tt, true);
    let body_x = x + p;
    let body_y = y + p + hh + mm(cfg, 1.0) as i32;
    let body_w = (w - 2 * p).max(4);
    let body_h = (y + h - p - body_y).max(4);
    if quadretti {
        draw_quadretti(cfg, canvas, body_x, body_y, body_w, body_h, mm(cfg, 4.0).max(5.0) as i32);
        return;
    }
    let fs = mm(cfg, 2.7).max(6.0);
    let lh = (fs * 1.35) as i32;
    let max_lines = (body_h / lh).max(1) as usize;
    let mut yy = body_y;
    for line in lines.iter().take(max_lines) {
        let (txt, s) = fit_text_scaled(font, fs, fs * 0.55, line, body_w);
        let (_, lth) = text_size(font, s, &txt);
        draw_text(canvas, font, body_x, yy + (lh - lth) / 2, s, rgba(&cfg.style.text_color), &txt);
        yy += lh;
    }
}

fn signs_for_month(month: u32) -> (&'static str, &'static str) {
    match month {
        1 => ("Capricorno", "Acquario"),
        2 => ("Acquario", "Pesci"),
        3 => ("Pesci", "Ariete"),
        4 => ("Ariete", "Toro"),
        5 => ("Toro", "Gemelli"),
        6 => ("Gemelli", "Cancro"),
        7 => ("Cancro", "Leone"),
        8 => ("Leone", "Vergine"),
        9 => ("Vergine", "Bilancia"),
        10 => ("Bilancia", "Scorpione"),
        11 => ("Scorpione", "Sagittario"),
        _ => ("Sagittario", "Capricorno"),
    }
}

fn orto_lines(month: u32) -> &'static [&'static str] {
    match month {
        1 => &["Riposo dell'orto: prepara il terreno e", "progetta semine e rotazioni.", "Difendi le piante dal gelo."],
        2 => &["Semina in semenzaio pomodori e peperoni.", "Potatura di olivi e alberi da frutto.", "Prepara i letti per la primavera."],
        3 => &["Semina piselli, fave, spinaci e carote.", "Trapianta le insalate in pieno campo.", "Inizia la potatura delle rose."],
        4 => &["Semina pomodori, zucchine e basilico.", "Sarchiature e controllo delle erbe.", "Attenzione alle gelate tardive."],
        5 => &["Trapianto degli ortaggi estivi.", "Irriga regolarmente al mattino presto.", "Pacciama per mantenere l'umidità."],
        6 => &["Raccolta di ciliegie, piselli e insalate.", "Tutore pomodori e fagiolini.", "Difendi le piante da afidi e lumache."],
        7 => &["Irrigazione abbondante e pacciamatura.", "Raccolta di zucchine, cetrioli e pomodori.", "Semina ortaggi autunnali in vivaio."],
        8 => &["Raccolta di pomodori, melanzane e peperoni.", "Semina spinaci e rucola per l'autunno.", "Proteggi le insalate dal caldo."],
        9 => &["Semina bietole, spinaci e valeriana.", "Raccolta di uva, mele e pere.", "Prepara il terreno per l'autunno."],
        10 => &["Pianta bulbi e aglio.", "Raccolta di zucche e castagne.", "Copri il terreno con foglie e compost."],
        11 => &["Proteggi gli ortaggi invernali dal freddo.", "Raccolta di cavoli, porri e radicchio.", "Pulisci e riposa l'orto."],
        _ => &["Riposo invernale: cura attrezzi e semi.", "Raccolta di cavoli, verze e radici.", "Proteggi le piante sensibili al gelo."],
    }
}

pub fn mensile_2col_promo(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let mods = module_toggles(cfg, year, month);
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.8) as i32;
    let show_band = mods.promo_band && cfg.template_opts.show_promo_band;
    let band_w = if show_band { (n.2 as f32 * 0.19).max(mm(cfg, 28.0)) as i32 } else { 0 };
    let main_w = if show_band { (n.2 - band_w - gap).max(40) } else { n.2 };
    let main = (n.0, n.1, main_w, n.3);
    let band_x = n.0 + n.2 - band_w;

    if show_band {
        draw_vertical_promo_band(cfg, &mut canvas, &font, band_x, n.1, band_w, n.3, year, month);
    }

    let top_h = if mods.mini_months {
        clamp_safe(main.3 as f32 * 0.24, mm(cfg, 38.0), mm(cfg, 70.0)) as i32
    } else {
        clamp_safe(main.3 as f32 * 0.12, mm(cfg, 22.0), mm(cfg, 36.0)) as i32
    };
    let mini_w = if mods.mini_months { (main.2 as f32 * 0.44).max(mm(cfg, 35.0)) as i32 } else { 0 };
    if mods.mini_months {
        monthly::draw_mini_month(&mut canvas, &font, main.0, main.1, mini_w, top_h, year, month, cfg);
    }

    let title_x = if mods.mini_months { main.0 + mini_w + gap } else { main.0 };
    let title_w = (main.0 + main.2 - title_x).max(20);
    let (mname, ms) = fit_text_scaled(&font, mm(cfg, 13.0), mm(cfg, 6.0), month_name(month, &cfg.locale.primary), title_w);
    let (_, mh) = text_size(&font, ms, &mname);
    draw_text_w(&mut canvas, &font, title_x, main.1 + mm(cfg, 2.0) as i32, ms, rgba(&cfg.style.title_color), &mname, true);
    let ys = mm(cfg, 7.0);
    draw_text_w(&mut canvas, &font, title_x, main.1 + mm(cfg, 2.0) as i32 + mh + mm(cfg, 1.0) as i32, ys, rgba(&cfg.style.header_color), &year.to_string(), true);
    draw_line_h(&mut canvas, title_x, main.1 + top_h - mm(cfg, 2.0) as i32, title_w.max(1), 2, with_alpha(rgba(&cfg.style.grid_color), 150));

    let mut days_y = main.1 + top_h + gap;
    if mods.moon_sun {
        let strip_h = mm(cfg, 8.0) as i32;
        draw_moon_sun_strip(cfg, &mut canvas, &font, main.0, days_y, main.2, strip_h, year, month);
        days_y += strip_h + gap;
    }
    let mut days_bottom = main.1 + main.3;
    if mods.almanac_blocks {
        let ah = mm(cfg, 18.0) as i32;
        let ay = days_bottom - ah;
        if ay > days_y + mm(cfg, 20.0) as i32 {
            draw_compact_almanacco(cfg, &mut canvas, &font, main.0, ay, main.2, ah, month);
            days_bottom = ay - gap;
        }
    }
    if mods.notes_box {
        let nh = mm(cfg, 26.0) as i32;
        let ny = days_bottom - nh;
        if ny > days_y + mm(cfg, 20.0) as i32 {
            draw_notes_box(cfg, &mut canvas, &font, main.0, ny, main.2, nh, "NOTE");
            days_bottom = ny - gap;
        }
    }
    let days_h = (days_bottom - days_y).max(40);
    let col_w = (main.2 - gap) / 2;
    day_range_column(cfg, &mut canvas, &font, main.0, days_y, col_w, days_h, year, month, 1, 16);
    day_range_column(cfg, &mut canvas, &font, main.0 + col_w + gap, days_y, col_w, days_h, year, month, 17, 31);
    Ok(canvas)
}

pub fn mensile_griglia_mini_laterali(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let mods = module_toggles(cfg, year, month);
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.6) as i32;
    let band_h = if mods.promo_band && cfg.template_opts.show_promo_band { mm(cfg, 17.0) as i32 } else { 0 };
    let band_gap = if band_h > 0 { gap } else { 0 };
    let main_h = (n.3 - band_h - band_gap).max(40);
    let side_w = if mods.mini_months { (n.2 as f32 * 0.165).max(mm(cfg, 25.0)) as i32 } else { 0 };
    let cx = if mods.mini_months { n.0 + side_w + gap } else { n.0 };
    let cw = if mods.mini_months { (n.2 - 2 * side_w - 2 * gap).max(40) } else { n.2 };

    let notes_h = if mods.notes_box { mm(cfg, 24.0) as i32 } else { 0 };
    let alm_h = if mods.almanac_blocks { mm(cfg, 17.0) as i32 } else { 0 };
    let mut extra = 0;
    if alm_h > 0 { extra += alm_h + gap; }
    if notes_h > 0 { extra += notes_h + gap; }
    let content_h = (main_h - extra).max(40);

    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    if mods.mini_months {
        let mini_h = clamp_safe(content_h as f32 * 0.30, mm(cfg, 34.0), mm(cfg, 62.0)) as i32;
        let mini_y = n.1 + ((content_h - mini_h) / 2).max(0);
        monthly::draw_mini_month(&mut canvas, &font, n.0, mini_y, side_w, mini_h, py, pm, cfg);
        monthly::draw_mini_month(&mut canvas, &font, n.0 + n.2 - side_w, mini_y, side_w, mini_h, ny, nm, cfg);
    }

    let header_h = mm(cfg, 15.0) as i32;
    banner(cfg, &mut canvas, &font, cx, n.1, cw, header_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);

    let headers = weekday_headers(cfg.calendar.week_start, &cfg.locale.primary);
    let grid = build_month_grid(year, month, cfg.calendar.week_start);
    let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
    let mut grid_y = n.1 + header_h + gap;
    if mods.moon_sun {
        let strip_h = mm(cfg, 8.0) as i32;
        draw_moon_sun_strip(cfg, &mut canvas, &font, cx, grid_y, cw, strip_h, year, month);
        grid_y += strip_h + gap;
    }
    let grid_h = (n.1 + content_h - grid_y).max(40);
    let hdr_h = clamp_safe(grid_h as f32 * 0.065, mm(cfg, 5.0), mm(cfg, 9.0)) as i32;
    let rows = grid.weeks.len().max(5) as i32;
    let ch = ((grid_h - hdr_h) / rows).max(8);
    let cell_gap = mm(cfg, 0.7).max(2.0) as i32;
    let cell_w = (cw - cell_gap * 6) / 7;
    let hfs = (hdr_h as f32 * 0.55).min(cell_w as f32 * 0.42).max(5.0);
    for c in 0..7usize {
        let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
        let hd = headers.get(c).map(|s| s.chars().take(2).collect::<String>()).unwrap_or_default();
        let (_, lh) = text_size(&font, hfs, &hd);
        draw_centered_text_w(&mut canvas, &font, cx + c as i32 * (cell_w + cell_gap) + cell_w / 2,
            grid_y + (hdr_h - lh) / 2, hfs, weekday_color(cfg, idx, true), &hd, true);
    }
    let grid_top = grid_y + hdr_h + mm(cfg, 0.4) as i32;
    for (r, week) in grid.weeks.iter().enumerate() {
        for c in 0..7usize {
            let x = cx + c as i32 * (cell_w + cell_gap);
            let y = grid_top + r as i32 * ch;
            let cw_cell = cell_w.max(4);
            let ch_cell = (ch - cell_gap).max(4);
            let Some(day) = week[c] else {
                fill_rrect(&mut canvas, x, y, cw_cell as u32, ch_cell as u32, mm(cfg, 1.0), white(110), 0.45);
                continue;
            };
            if mods.week_numbers && c == 0 {
                if let Some(d) = NaiveDate::from_ymd_opt(year, month, day) {
                    let wk = format!("{}", d.iso_week().week());
                    let wfs = clamp_safe(ch_cell as f32 * 0.15, 4.5, mm(cfg, 2.2));
                    draw_text(&mut canvas, &font, x + mm(cfg, 0.8) as i32, y + mm(cfg, 0.6) as i32, wfs,
                        with_alpha(rgba(&cfg.style.grid_color), 220), &wk);
                }
            }
            let idx = (cfg.calendar.week_start.index_monday0() + c as u32) % 7;
            let is_hol = holidays.is_holiday(day);
            let color = if cfg.calendar.highlight_holidays && is_hol { rgba(&cfg.style.holiday_color) }
                else if cfg.calendar.highlight_weekends && idx >= 5 {
                    rgba(if idx == 6 { &cfg.style.sunday_color } else { &cfg.style.saturday_color })
                } else { rgba(&cfg.style.title_color) };
            fill_rrect(&mut canvas, x, y, cw_cell as u32, ch_cell as u32, mm(cfg, 1.2), white(250), 0.97);
            if (cfg.calendar.highlight_weekends && idx >= 5) || (cfg.calendar.highlight_holidays && is_hol) {
                fill_rrect(&mut canvas, x + 1, y + 1, (cw_cell - 2).max(1) as u32, (ch_cell - 2).max(1) as u32, mm(cfg, 1.0), color, 0.12);
            }
            stroke_rrect(&mut canvas, x, y, cw_cell as u32, ch_cell as u32, mm(cfg, 1.2), with_alpha(rgba(&cfg.style.grid_color), 160), mm(cfg, 0.2).max(1.0));
            let ds = (ch_cell as f32 * 0.42).min(cw_cell as f32 * 0.50).max(6.0);
            let s = day.to_string();
            let (_, dh) = text_size(&font, ds, &s);
            let names = holidays.names_for(day);
            let has_name = mods.namedays && cfg.calendar.show_holiday_names && !names.is_empty();
            let ty = if has_name { y + mm(cfg, 1.2) as i32 + ((ch_cell as f32 * 0.42) as i32 - dh).max(0) / 2 } else { y + (ch_cell - dh) / 2 };
            draw_centered_text_w(&mut canvas, &font, x + cw_cell / 2, ty, ds, color, &s, true);
            if has_name {
                let raw = names.join(" · ");
                let nfs = clamp_safe(ch_cell as f32 * 0.16, 5.0, mm(cfg, 2.6));
                let (txt, nfs) = fit_text_scaled(&font, nfs, 4.0, &raw, cw_cell - mm(cfg, 1.2) as i32);
                let (_, nh) = text_size(&font, nfs, &txt);
                draw_centered_text(&mut canvas, &font, x + cw_cell / 2, y + ch_cell - nh - mm(cfg, 1.0) as i32, nfs, color, &txt);
            }
        }
    }

    let mut by = n.1 + content_h + gap;
    if alm_h > 0 {
        draw_compact_almanacco(cfg, &mut canvas, &font, cx, by, cw, alm_h, month);
        by += alm_h + gap;
    }
    if notes_h > 0 {
        draw_notes_box(cfg, &mut canvas, &font, cx, by, cw, notes_h, "NOTE");
    }

    if band_h > 0 {
        let by = n.1 + main_h + band_gap;
        let rad = mm(cfg, 2.5);
        fill_gradient_rrect(&mut canvas, n.0, by, n.2 as u32, band_h as u32, rad, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
        let ls = (band_h - mm(cfg, 2.0) as i32).max(8);
        logo_area(cfg, &mut canvas, &font, n.0 + mm(cfg, 1.4) as i32, by + (band_h - ls) / 2, ls);
        let fg = rgba(&cfg.style.banner_text_color);
        let promo = cfg.template_opts.promo_text.trim();
        let tx = n.0 + mm(cfg, 1.4) as i32 + ls + mm(cfg, 3.0) as i32;
        let maxw = (n.0 + n.2 - tx - mm(cfg, 28.0) as i32).max(20);
        let (txt, pfs) = fit_text_scaled(&font, mm(cfg, 5.0), mm(cfg, 2.6), if promo.is_empty() { "Promozione" } else { promo }, maxw);
        let (_, th) = text_size(&font, pfs, &txt);
        draw_text_w(&mut canvas, &font, tx, by + (band_h - th) / 2, pfs, fg, &txt, true);
        let ytxt = format!("{} {}", month_name(month, &cfg.locale.primary), year);
        let (yt, yfs) = fit_text_scaled(&font, mm(cfg, 3.2), mm(cfg, 2.0), &ytxt, mm(cfg, 24.0) as i32);
        let (_, yh) = text_size(&font, yfs, &yt);
        draw_text_w(&mut canvas, &font, n.0 + n.2 - mm(cfg, 3.0) as i32 - text_size(&font, yfs, &yt).0, by + (band_h - yh) / 2, yfs, fg, &yt, true);
    }
    Ok(canvas)
}

pub fn mensile_sx_note_mini(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let mods = module_toggles(cfg, year, month);
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.6) as i32;
    let show_mini = mods.mini_months;
    let show_notes = mods.notes_box;
    let has_left = show_mini || show_notes;
    let left_w = if has_left { (n.2 as f32 * 0.25).max(mm(cfg, 42.0)) as i32 } else { 0 };
    let right_x = if has_left { n.0 + left_w + gap } else { n.0 };
    let right_w = if has_left { (n.2 - left_w - gap).max(40) } else { n.2 };

    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    match (show_mini, show_notes) {
        (true, true) => {
            let mini_h = clamp_safe(n.3 as f32 * 0.26, mm(cfg, 40.0), mm(cfg, 68.0)) as i32;
            monthly::draw_mini_month(&mut canvas, &font, n.0, n.1, left_w, mini_h, py, pm, cfg);
            monthly::draw_mini_month(&mut canvas, &font, n.0, n.1 + n.3 - mini_h, left_w, mini_h, ny, nm, cfg);
            let note_y = n.1 + mini_h + gap;
            let note_h = (n.3 - 2 * mini_h - 2 * gap).max(20);
            draw_notes_box(cfg, &mut canvas, &font, n.0, note_y, left_w, note_h, "NOTE");
        }
        (true, false) => {
            let mini_h = ((n.3 - gap) / 2).max(20);
            monthly::draw_mini_month(&mut canvas, &font, n.0, n.1, left_w, mini_h, py, pm, cfg);
            monthly::draw_mini_month(&mut canvas, &font, n.0, n.1 + n.3 - mini_h, left_w, mini_h, ny, nm, cfg);
        }
        (false, true) => {
            draw_notes_box(cfg, &mut canvas, &font, n.0, n.1, left_w, n.3, "NOTE");
        }
        (false, false) => {}
    }

    let title_h = mm(cfg, 14.0) as i32;
    banner(cfg, &mut canvas, &font, right_x, n.1, right_w, title_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);
    let show_footer = mods.promo_band && cfg.template_opts.show_promo_band;
    let footer_h = if show_footer { mm(cfg, 12.0) as i32 } else { 0 };
    let footer_y = n.1 + n.3 - footer_h;
    let mut days_y = n.1 + title_h + gap;
    if mods.moon_sun {
        let strip_h = mm(cfg, 8.0) as i32;
        draw_moon_sun_strip(cfg, &mut canvas, &font, right_x, days_y, right_w, strip_h, year, month);
        days_y += strip_h + gap;
    }
    let mut days_bottom = if show_footer { footer_y - gap } else { n.1 + n.3 };
    if mods.almanac_blocks {
        let ah = mm(cfg, 18.0) as i32;
        let ay = days_bottom - ah;
        if ay > days_y + mm(cfg, 20.0) as i32 {
            draw_compact_almanacco(cfg, &mut canvas, &font, right_x, ay, right_w, ah, month);
            days_bottom = ay - gap;
        }
    }
    let days_h = (days_bottom - days_y).max(40);
    let col_w = (right_w - gap) / 2;
    day_range_column(cfg, &mut canvas, &font, right_x, days_y, col_w, days_h, year, month, 1, 16);
    day_range_column(cfg, &mut canvas, &font, right_x + col_w + gap, days_y, col_w, days_h, year, month, 17, 31);

    if show_footer {
        fill_rrect(&mut canvas, right_x, footer_y, right_w as u32, footer_h as u32, mm(cfg, 2.0), rgba(&cfg.style.header_bg_color), 1.0);
        stroke_rrect(&mut canvas, right_x, footer_y, right_w as u32, footer_h as u32, mm(cfg, 2.0), with_alpha(rgba(&cfg.style.grid_color), 130), mm(cfg, 0.2).max(1.0));
        let dim = days_in_month(year, month);
        let ws = match cfg.calendar.week_start { crate::config::Weekday::Monday => "Lun", _ => "Dom" };
        let info = format!("{} {} · {} giorni · inizio settimana: {} · {}", month_name(month, &cfg.locale.primary), year, dim, ws, year);
        let ifs = mm(cfg, 2.8).max(6.0);
        let (itxt, ifs) = fit_text_scaled(&font, ifs, ifs * 0.55, &info, right_w - mm(cfg, 4.0) as i32);
        let (_, ih) = text_size(&font, ifs, &itxt);
        draw_centered_text_w(&mut canvas, &font, right_x + right_w / 2, footer_y + (footer_h - ih) / 2, ifs, rgba(&cfg.style.header_color), &itxt, true);
    }
    Ok(canvas)
}

fn draw_side_month_band(cfg: &AppConfig, canvas: &mut RgbaImage, font: &ab_glyph::FontArc,
    x: i32, y: i32, w: i32, h: i32, year: i32, month: u32) {
    if w < 12 || h < 40 { return; }
    let rad = mm(cfg, 2.2);
    fill_gradient_rrect(canvas, x, y, w as u32, h as u32, rad, &cfg.style.banner_color, cfg.style.banner_gradient_to.as_deref());
    let fg = rgba(&cfg.style.banner_text_color);
    let p = mm(cfg, 1.1) as i32;
    let name = month_name(month, &cfg.locale.primary);
    let nchars = name.chars().count().max(1) as i32;
    let label_h = (h as f32 * 0.34) as i32;
    let fs = ((w - 2 * p) as f32 * 0.62).min((label_h as f32 / nchars as f32) * 0.72).max(6.0);
    let lh = (fs * 1.12) as i32;
    let mut ly = y + p + (label_h - lh * nchars).max(0) / 2;
    for ch in name.chars() {
        let t = ch.to_string();
        let (_, th) = text_size(font, fs, &t);
        draw_centered_text_w(canvas, font, x + w / 2, ly + (lh - th) / 2, fs, fg, &t, true);
        ly += lh;
    }
    let mini_w = (w - 2 * p).max(8);
    let mini_h = (mini_w as f32 * 1.55).max(mm(cfg, 26.0)) as i32;
    let mini_y = y + p + label_h + mm(cfg, 1.0) as i32;
    if mini_y + mini_h < y + h - p {
        monthly::draw_mini_month(canvas, font, x + p, mini_y, mini_w, mini_h, year, month, cfg);
        let ys = mm(cfg, 2.8).min((w - 2 * p) as f32 / 4.0).max(5.0);
        let yt = year.to_string();
        let (_, yh) = text_size(font, ys, &yt);
        draw_centered_text_w(canvas, font, x + w / 2, mini_y + mini_h + (y + h - p - (mini_y + mini_h) - yh) / 2, ys, fg, &yt, true);
    }
}

pub fn mensile_almanacco3col(cfg: &AppConfig, year: i32, month: u32) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let mut canvas = make_background(w, h, &cfg.style.background);
    let font = load_font(&cfg.style.font_path)?;
    let mods = module_toggles(cfg, year, month);
    let n = px(cfg, monthly::content_norm(cfg));
    let gap = mm(cfg, 1.3) as i32;
    let promo = mods.promo_band && cfg.template_opts.show_promo_band;
    let promo_h = if promo { mm(cfg, 12.0) as i32 } else { 0 };
    let content_h = (n.3 - promo_h - if promo { gap } else { 0 }).max(80);
    let mini = mods.mini_months;
    let almanac = mods.almanac_blocks;
    let band_w = if mini { clamp_safe(n.2 as f32 * 0.10, mm(cfg, 17.0), mm(cfg, 24.0)) as i32 } else { 0 };
    let rem = (n.2 - 2 * band_w - if mini { 4 * gap } else { 2 * gap }).max(60);
    let title_h = mm(cfg, 14.0) as i32;

    let bl_x = n.0;
    let br_x = n.0 + n.2 - band_w;
    let (py, pm) = add_months(year, month, -1);
    let (ny, nm) = add_months(year, month, 1);
    if mini {
        draw_side_month_band(cfg, &mut canvas, &font, bl_x, n.1, band_w, content_h, py, pm);
        draw_side_month_band(cfg, &mut canvas, &font, br_x, n.1, band_w, content_h, ny, nm);
    }

    if almanac {
        let day_w = (rem as f32 * 0.27).max(mm(cfg, 34.0)) as i32;
        let center_w = (rem - 2 * day_w).max(40);
        let dl_x = n.0 + if mini { band_w + gap } else { 0 };
        let cx = dl_x + day_w + gap;
        let dr_x = cx + center_w + gap;
        day_range_column(cfg, &mut canvas, &font, dl_x, n.1, day_w, content_h, year, month, 1, 16);
        day_range_column(cfg, &mut canvas, &font, dr_x, n.1, day_w, content_h, year, month, 17, 31);
        banner(cfg, &mut canvas, &font, cx, n.1, center_w, title_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);
        let opts = &cfg.template_opts;
        let mut boxes: Vec<(&str, Vec<String>, bool)> = Vec::new();
        if opts.almanacco_segno {
            let (s1, s2) = signs_for_month(month);
            boxes.push(("SEGNO", vec![format!("{s1} · {s2}"), "Segni zodiacali del mese".into()], false));
        }
        if opts.almanacco_testo {
            let holidays = build_holidays(year, month, &cfg.custom_holidays, &cfg.locale.primary);
            let mut lines: Vec<String> = Vec::new();
            for (day, names) in &holidays.by_day {
                lines.push(format!("{:02} · {}", day, names.join(" · ")));
            }
            for d in cfg.photo.per_date.iter().filter(|(d, _)| d.year() == year && d.month() == month) {
                if let Some(t) = d.1.text.as_deref() {
                    lines.push(format!("{:02} · {}", d.0.day(), t));
                }
            }
            if lines.is_empty() { lines.push("Nessun testo o festività nel mese".into()); }
            boxes.push(("TESTO", lines, false));
        }
        if opts.almanacco_note && mods.notes_box {
            boxes.push(("NOTE", Vec::new(), true));
        }
        if opts.almanacco_orto {
            let lines: Vec<String> = orto_lines(month).iter().map(|s| s.to_string()).collect();
            boxes.push(("ORTO", lines, false));
        }
        let mut boxes_top = n.1 + title_h + gap;
        if mods.moon_sun {
            let strip_h = mm(cfg, 8.0) as i32;
            draw_moon_sun_strip(cfg, &mut canvas, &font, cx, boxes_top, center_w, strip_h, year, month);
            boxes_top += strip_h + gap;
        }
        let boxes_h = (n.1 + content_h - boxes_top).max(20);
        let count = boxes.len().max(1) as i32;
        let bh = ((boxes_h - gap * (count - 1)) / count).max(18);
        for (i, (title, lines, quad)) in boxes.iter().enumerate() {
            let by = boxes_top + i as i32 * (bh + gap);
            let avail = (n.1 + content_h - by).max(0);
            almanacco_box(cfg, &mut canvas, &font, cx, by, center_w, bh.min(avail), title, lines, *quad);
        }
    } else {
        let dl_x = n.0 + if mini { band_w + gap } else { 0 };
        let avail_w = (n.2 - 2 * if mini { band_w + gap } else { 0 }).max(60);
        banner(cfg, &mut canvas, &font, dl_x, n.1, avail_w, title_h, &format!("{} {}", month_name(month, &cfg.locale.primary), year), true);
        let mut days_y = n.1 + title_h + gap;
        if mods.moon_sun {
            let strip_h = mm(cfg, 8.0) as i32;
            draw_moon_sun_strip(cfg, &mut canvas, &font, dl_x, days_y, avail_w, strip_h, year, month);
            days_y += strip_h + gap;
        }
        let days_h = (n.1 + content_h - days_y).max(40);
        let col_w = (avail_w - gap) / 2;
        day_range_column(cfg, &mut canvas, &font, dl_x, days_y, col_w, days_h, year, month, 1, 16);
        day_range_column(cfg, &mut canvas, &font, dl_x + col_w + gap, days_y, col_w, days_h, year, month, 17, 31);
    }
    if promo {
        let txt = cfg.template_opts.promo_text.trim();
        let txt = if txt.is_empty() { "Promozione" } else { txt };
        banner(cfg, &mut canvas, &font, n.0, n.1 + content_h + gap, n.2, promo_h, txt, false);
    }
    Ok(canvas)
}
