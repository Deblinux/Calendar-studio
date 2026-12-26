use crate::config::{parse_hex_color, Background, PhotoConfig, PhotoFit};
use ab_glyph::{FontArc, PxScale};
use anyhow::{Context, Result};
use image::{imageops, Rgba, RgbaImage};
use imageproc::drawing::{draw_filled_rect_mut, draw_text_mut};
use imageproc::rect::Rect;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::{FillRule, FilterQuality, Paint, PathBuilder, PixmapMut, PixmapPaint, PixmapRef, Stroke, Transform};

/// Clamp sicuro: non va in panic con `NaN` o limiti invertiti (`a > b`).
pub fn clamp_safe(v: f32, a: f32, b: f32) -> f32 {
    let (lo, hi) = match (a.is_nan(), b.is_nan()) {
        (true, true) => (0.0, 0.0),
        (true, false) => (b, b),
        (false, true) => (a, a),
        _ if a > b => (b, a),
        _ => (a, b),
    };
    let v = if v.is_nan() { lo } else { v };
    v.max(lo).min(hi)
}

pub fn load_font(path: &str) -> Result<FontArc> {
    let data = std::fs::read(path).with_context(|| format!("font non trovato: {path}"))?;
    FontArc::try_from_vec(data).map_err(|_| anyhow::anyhow!("font non valido: {path}"))
}

pub fn rgba(hex: &str) -> Rgba<u8> {
    let (r, g, b, a) = parse_hex_color(hex);
    Rgba([r, g, b, a])
}

pub fn make_background(w: u32, h: u32, bg: &Background) -> RgbaImage {
    match bg {
        Background::Color(c) => {
            let mut c = rgba(c);
            c[3] = 255;
            RgbaImage::from_pixel(w, h, c)
        }
        Background::Gradient { from, to } => {
            let (fr, fg, fb, fa) = parse_hex_color(from);
            let (tr, tg, tb, ta) = parse_hex_color(to);
            let mut img = RgbaImage::new(w, h);
            for y in 0..h {
                let t = if h <= 1 { 0.0 } else { y as f32 / (h - 1) as f32 };
                let p = Rgba([
                    lerp(fr, tr, t), lerp(fg, tg, t), lerp(fb, tb, t), 255,
                ]);
                let _ = (fa, ta);
                for x in 0..w { img.put_pixel(x, y, p); }
            }
            img
        }
        Background::Image { path, fit, opacity, veil, veil_alpha } => {
            let mut base = RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255]));
            if let Some(im) = load_photo(path, w.max(h)) {
                let mut fitted = fit_image(&im, w, h, *fit);
                apply_alpha(&mut fitted, *opacity);
                imageops::overlay(&mut base, &fitted, 0, 0);
            }
            blend_rect(&mut base, 0, 0, w, h, rgba(veil), *veil_alpha);
            base
        }
    }
}

fn lerp(a: u8, b: u8, t: f32) -> u8 { clamp_safe((a as f32 + (b as f32 - a as f32) * t).round(), 0.0, 255.0) as u8 }


pub fn place_photo_path(canvas: &mut RgbaImage, photo: &PhotoConfig, path: Option<&std::path::Path>, x: i64, y: i64, w: u32, h: u32) {
    let Some(path) = path else { return };
    let Some(src) = load_photo(path, w.max(h)) else { return };
    let mut im = fit_image(&src, w, h, photo.fit);
    im = apply_basic_adjustments(im, photo);
    if photo.rotation_deg.abs() > 0.1 {
        im = rotate_approx(&im, photo.rotation_deg);
        // re-fit after rotation to target box
        im = fit_image(&im, w, h, photo.fit);
    }
    apply_alpha(&mut im, photo.opacity);
    // center
    let ox = x + ((w as i64 - im.width() as i64) / 2);
    let oy = y + ((h as i64 - im.height() as i64) / 2);
    imageops::overlay(canvas, &im, ox, oy);
}

pub fn draw_photo_placeholder(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, accent: Rgba<u8>) {
    if w == 0 || h == 0 { return; }
    // soft vertical gradient
    let top = Rgba([245, 248, 252, 255]);
    let bot = Rgba([225, 236, 247, 255]);
    for yy in 0..h {
        let t = yy as f32 / (h.saturating_sub(1).max(1)) as f32;
        let c = Rgba([
            (top[0] as f32 + (bot[0] as f32 - top[0] as f32) * t) as u8,
            (top[1] as f32 + (bot[1] as f32 - top[1] as f32) * t) as u8,
            (top[2] as f32 + (bot[2] as f32 - top[2] as f32) * t) as u8,
            255,
        ]);
        for xx in 0..w {
            let px = x + xx as i32;
            let py = y + yy as i32;
            if px >= 0 && py >= 0 && (px as u32) < canvas.width() && (py as u32) < canvas.height() {
                canvas.put_pixel(px as u32, py as u32, c);
            }
        }
    }
    // subtle sun/mountain icon
    let cx = x + w as i32 / 2;
    let cy = y + h as i32 / 2;
    let s = (w.min(h) as i32 / 6).clamp(18, 90);
    let icon = Rgba([accent[0], accent[1], accent[2], 160]);
    // sun
    let (sx, sy, r) = (cx + s / 2, cy - s / 3, (s / 4).max(4));
    for dy in -r..=r { for dx in -r..=r {
        if dx*dx + dy*dy <= r*r {
            let px = sx+dx; let py = sy+dy;
            if px>=0&&py>=0&&(px as u32)<canvas.width()&&(py as u32)<canvas.height() { canvas.put_pixel(px as u32, py as u32, Rgba([255, 210, 120, 190])); }
        }
    }}
    // mountains
    let base_y = cy + s / 2;
    for i in 0..(s*2) {
        let xx = cx - s + i;
        let h1 = (s - (i - s/2).abs()).max(0);
        let h2 = ((s as f32 * 0.7) as i32 - (i - s).abs()).max(0);
        let hh = h1.max(h2);
        for j in 0..hh {
            let py = base_y - j;
            if xx>=0&&py>=0&&(xx as u32)<canvas.width()&&(py as u32)<canvas.height() {
                let c = if h2 > h1 && j <= h2 { Rgba([120, 165, 205, 170]) } else { icon };
                canvas.put_pixel(xx as u32, py as u32, c);
            }
        }
    }
}

pub fn fit_image(src: &RgbaImage, tw: u32, th: u32, fit: PhotoFit) -> RgbaImage {
    if tw == 0 || th == 0 { return src.clone(); }
    let (sw, sh) = (src.width() as f32, src.height() as f32);
    let (twf, thf) = (tw as f32, th as f32);
    let scale = match fit {
        PhotoFit::Cover => (twf / sw).max(thf / sh),
        PhotoFit::Contain => (twf / sw).min(thf / sh),
    };
    let nw = (sw * scale).round().max(1.0) as u32;
    let nh = (sh * scale).round().max(1.0) as u32;
    let resized = imageops::resize(src, nw, nh, imageops::FilterType::Lanczos3);
    // crop/pad to exact
    let mut out = RgbaImage::from_pixel(tw, th, Rgba([0, 0, 0, 0]));
    let sx = ((nw as i64 - tw as i64) / 2).max(0) as u32;
    let sy = ((nh as i64 - th as i64) / 2).max(0) as u32;
    let cw = nw.min(tw);
    let ch = nh.min(th);
    let cropped = imageops::crop_imm(&resized, sx, sy, cw, ch).to_image();
    let dx = ((tw as i64 - cw as i64) / 2).max(0) as i64;
    let dy = ((th as i64 - ch as i64) / 2).max(0) as i64;
    imageops::overlay(&mut out, &cropped, dx, dy);
    out
}

fn apply_basic_adjustments(mut im: RgbaImage, photo: &PhotoConfig) -> RgbaImage {
    // brightness/contrast/saturation simple per-pixel
    let b = (clamp_safe(photo.brightness, -1.0, 1.0) * 255.0) as i32;
    let c = clamp_safe(photo.contrast, 0.0, 2.0);
    let s = clamp_safe(photo.saturation, 0.0, 2.0);
    for p in im.pixels_mut() {
        let mut r = p[0] as f32;
        let mut g = p[1] as f32;
        let mut bl = p[2] as f32;
        // brightness
        r += b as f32; g += b as f32; bl += b as f32;
        // contrast around 128
        r = (r - 128.0) * c + 128.0;
        g = (g - 128.0) * c + 128.0;
        bl = (bl - 128.0) * c + 128.0;
        // saturation
        let gray = 0.299 * r + 0.587 * g + 0.114 * bl;
        r = gray + (r - gray) * s;
        g = gray + (g - gray) * s;
        bl = gray + (bl - gray) * s;
        p[0] = clamp_safe(r.round(), 0.0, 255.0) as u8;
        p[1] = clamp_safe(g.round(), 0.0, 255.0) as u8;
        p[2] = clamp_safe(bl.round(), 0.0, 255.0) as u8;
    }
    im
}

fn apply_alpha(im: &mut RgbaImage, opacity: f32) {
    let o = clamp_safe(opacity, 0.0, 1.0);
    if (o - 1.0).abs() < f32::EPSILON { return; }
    for p in im.pixels_mut() { p[3] = ((p[3] as f32) * o).round() as u8; }
}

fn rotate_approx(src: &RgbaImage, deg: f32) -> RgbaImage {
    // simple 90-degree steps; for arbitrary angles keep as-is to avoid heavy deps
    let d = ((deg % 360.0) + 360.0) % 360.0;
    if (45.0..135.0).contains(&d) { imageops::rotate90(src) }
    else if (135.0..225.0).contains(&d) { imageops::rotate180(src) }
    else if (225.0..315.0).contains(&d) { imageops::rotate270(src) }
    else { src.clone() }
}

pub fn draw_text(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str) {
    draw_text_mut(canvas, color, x, y, PxScale::from(size), font, text);
}

pub fn text_size(font: &FontArc, size: f32, text: &str) -> (i32, i32) {
    use ab_glyph::{Font, ScaleFont};
    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut w = 0.0f32;
    let mut last = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        w += scaled.h_advance(id);
        if let Some(prev) = last { w += scaled.kern(prev, id); }
        last = Some(id);
    }
    let h = (scaled.ascent() - scaled.descent()).ceil();
    (w.ceil() as i32, h as i32)
}

pub fn draw_centered_text(canvas: &mut RgbaImage, font: &FontArc, cx: i32, y: i32, size: f32, color: Rgba<u8>, text: &str) {
    let (w, _) = text_size(font, size, text);
    draw_text(canvas, font, cx - w / 2, y, size, color, text);
}

pub fn fill_rect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, color: Rgba<u8>) {
    if w == 0 || h == 0 { return; }
    draw_filled_rect_mut(canvas, Rect::at(x, y).of_size(w, h), color);
}

/// Banner mensile: gradiente verticale (o colore pieno se `to` è None).
pub fn fill_gradient_rect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, from: &str, to: Option<&str>) {
    let a = rgba(from);
    let b = to.map(rgba).unwrap_or(a);
    for row in 0..h {
        let t = row as f32 / (h.saturating_sub(1)).max(1) as f32;
        fill_rect(canvas, x, y + row as i32, w, 1, Rgba([
            lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t), 255,
        ]));
    }
}

/// Miniature via rasterizzatore software tiny-skia (no GPU).
/// Le pagine renderizzate sono opache: alpha sempre 255, nessun premoltiplicare.
pub fn thumbnail_rgba(src: &RgbaImage, max_side: u32) -> RgbaImage {
    let (sw, sh) = (src.width(), src.height());
    let scale = (max_side as f32 / sw as f32).min(max_side as f32 / sh as f32).min(1.0);
    let (w, h) = ((sw as f32 * scale).max(1.0) as u32, (sh as f32 * scale).max(1.0) as u32);
    let Some(src_ref) = PixmapRef::from_bytes(src.as_raw(), sw, sh) else { return src.clone() };
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    if let Some(mut pm) = PixmapMut::from_bytes(&mut out, w, h) {
        let paint = PixmapPaint { quality: FilterQuality::Bicubic, ..Default::default() };
        pm.draw_pixmap(0, 0, src_ref, &paint, Transform::from_scale(scale, scale), None);
    }
    RgbaImage::from_raw(w, h, out).unwrap_or_else(|| src.clone())
}

pub fn blend_rect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, color: Rgba<u8>, alpha: f32) {
    let a = (clamp_safe(alpha, 0.0, 1.0) * (color[3] as f32 / 255.0)).max(0.0);
    if a <= 0.0 || w == 0 || h == 0 { return; }
    for yy in 0..h {
        let py = y + yy as i32;
        if py < 0 || py as u32 >= canvas.height() { continue; }
        for xx in 0..w {
            let px = x + xx as i32;
            if px < 0 || px as u32 >= canvas.width() { continue; }
            let p = canvas.get_pixel_mut(px as u32, py as u32);
            for c in 0..3 {
                p[c] = clamp_safe((p[c] as f32 * (1.0 - a) + color[c] as f32 * a).round(), 0.0, 255.0) as u8;
            }
        }
    }
}



// ---------------------------------------------------------------------------
// Cache foto: per preview/miniature (<= CACHE_SIDE) tiene in RAM una copia
// ridotta; per l'export a piena risoluzione decodifica ogni volta (nessuna RAM extra).
// ---------------------------------------------------------------------------
const CACHE_SIDE: u32 = 2000;
const CACHE_MAX: usize = 4;
type PhotoKey = (PathBuf, u64);
type PhotoCache = Mutex<Vec<(PhotoKey, Arc<RgbaImage>)>>;

fn photo_cache() -> &'static PhotoCache {
    static C: OnceLock<PhotoCache> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Vec::new()))
}

fn mtime_key(p: &Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn load_photo(path: &Path, want_max: u32) -> Option<Arc<RgbaImage>> {
    if want_max > CACHE_SIDE {
        return image::open(path).ok().map(|i| Arc::new(i.to_rgba8()));
    }
    let key = (path.to_path_buf(), mtime_key(path));
    if let Ok(mut c) = photo_cache().lock() {
        if let Some(pos) = c.iter().position(|(k, _)| *k == key) {
            let e = c.remove(pos);
            let im = e.1.clone();
            c.push(e);
            return Some(im);
        }
    }
    let im = image::open(path).ok()?;
    let im = if im.width().max(im.height()) > CACHE_SIDE { im.thumbnail(CACHE_SIDE, CACHE_SIDE) } else { im };
    let arc = Arc::new(im.to_rgba8());
    if let Ok(mut c) = photo_cache().lock() {
        c.push((key, arc.clone()));
        while c.len() > CACHE_MAX { c.remove(0); }
    }
    Some(arc)
}

// ---------------------------------------------------------------------------
// Primitive vettoriali (tiny-skia): rettangoli arrotondati anti-aliased.
// Il canvas è sempre opaco, quindi RGBA "straight" == premoltiplicato.
// ---------------------------------------------------------------------------
fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    if !(w > 0.0 && h > 0.0) { return None; }
    let r = clamp_safe(r, 0.0, (w.min(h) / 2.0).max(0.0));
    let k = 0.552_284_75 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn paint_for(color: Rgba<u8>, alpha: f32) -> Option<Paint<'static>> {
    let a = clamp_safe((clamp_safe(alpha, 0.0, 1.0) * color[3] as f32).round(), 0.0, 255.0) as u8;
    if a == 0 { return None; }
    let mut p = Paint::default();
    p.set_color_rgba8(color[0], color[1], color[2], a);
    p.anti_alias = true;
    Some(p)
}

pub fn fill_rrect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, r: f32, color: Rgba<u8>, alpha: f32) {
    if w == 0 || h == 0 { return; }
    let Some(paint) = paint_for(color, alpha) else { return };
    let Some(path) = rrect_path(x as f32, y as f32, w as f32, h as f32, r) else { return };
    let (cw, ch) = (canvas.width(), canvas.height());
    let Some(mut pm) = PixmapMut::from_bytes(canvas.as_mut(), cw, ch) else { return };
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

pub fn stroke_rrect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, r: f32, color: Rgba<u8>, width: f32) {
    if w == 0 || h == 0 { return; }
    let Some(paint) = paint_for(color, 1.0) else { return };
    let half = width.max(0.5) / 2.0;
    let Some(path) = rrect_path(x as f32 + half, y as f32 + half, w as f32 - half * 2.0, h as f32 - half * 2.0, (r - half).max(0.0)) else { return };
    let (cw, ch) = (canvas.width(), canvas.height());
    let Some(mut pm) = PixmapMut::from_bytes(canvas.as_mut(), cw, ch) else { return };
    let stroke = Stroke { width: width.max(0.5), ..Stroke::default() };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

/// Copia (clippata) di una regione del canvas, per `round_corners`.
pub fn snapshot(canvas: &RgbaImage, x: i32, y: i32, w: u32, h: u32) -> RgbaImage {
    let x = x.max(0) as u32;
    let y = y.max(0) as u32;
    imageops::crop_imm(canvas, x, y, w, h).to_image()
}

/// Arrotonda gli angoli di una regione appena disegnata: i pixel fuori dall'arco
/// tornano al contenuto di `orig` (snapshot preso prima del disegno), con anti-aliasing.
pub fn round_corners(canvas: &mut RgbaImage, orig: &RgbaImage, x: i32, y: i32, w: u32, h: u32, r: u32) {
    let r = r.min(w / 2).min(h / 2);
    if r == 0 { return; }
    let rf = r as f32;
    let (wi, hi) = (w as i32, h as i32);
    let ri = r as i32;
    let corners = [(0, 0, ri, ri), (wi - ri, 0, wi - ri, ri), (0, hi - ri, ri, hi - ri), (wi - ri, hi - ri, wi - ri, hi - ri)];
    for (ox, oy, cx, cy) in corners {
        for dy in 0..ri {
            for dx in 0..ri {
                let (lx, ly) = (ox + dx, oy + dy);
                let d = (((lx - cx) as f32 + 0.5).powi(2) + ((ly - cy) as f32 + 0.5).powi(2)).sqrt();
                let cov = clamp_safe(rf - d + 0.5, 0.0, 1.0);
                if cov >= 1.0 { continue; }
                let (px, py) = (x + lx, y + ly);
                if px < 0 || py < 0 || px as u32 >= canvas.width() || py as u32 >= canvas.height() { continue; }
                if lx as u32 >= orig.width() || ly as u32 >= orig.height() { continue; }
                let o = *orig.get_pixel(lx as u32, ly as u32);
                let p = canvas.get_pixel_mut(px as u32, py as u32);
                for c in 0..3 {
                    p[c] = clamp_safe((o[c] as f32 * (1.0 - cov) + p[c] as f32 * cov).round(), 0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Gradiente verticale in un rettangolo arrotondato.
pub fn fill_gradient_rrect(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, r: f32, from: &str, to: Option<&str>) {
    if w == 0 || h == 0 { return; }
    let orig = snapshot(canvas, x, y, w, h);
    fill_gradient_rect(canvas, x, y, w, h, from, to);
    round_corners(canvas, &orig, x, y, w, h, r.round().max(0.0) as u32);
}

/// Accorcia `text` con "…" finché entra in `max_w` (larghezza reale dei glifi).
pub fn fit_text(font: &FontArc, size: f32, text: &str, max_w: i32) -> String {
    if text_size(font, size, text).0 <= max_w { return text.to_string(); }
    let chars: Vec<char> = text.chars().collect();
    for n in (1..chars.len()).rev() {
        let mut s: String = chars[..n].iter().collect();
        s = s.trim_end().to_string();
        s.push('…');
        if text_size(font, size, &s).0 <= max_w { return s; }
    }
    String::new()
}

/// Prova prima a rimpicciolire il testo (fino a `min_size`), poi tronca.
pub fn fit_text_scaled(font: &FontArc, size: f32, min_size: f32, text: &str, max_w: i32) -> (String, f32) {
    let w = text_size(font, size, text).0;
    if w <= max_w || w == 0 { return (text.to_string(), size); }
    let s = (size * max_w as f32 / w as f32).max(min_size.min(size));
    (fit_text(font, s, text, max_w), s)
}

/// Linea orizzontale/verticale sottile piena (spessore >= 1 px).
pub fn draw_line_h(canvas: &mut RgbaImage, x: i32, y: i32, len: i32, t: i32, color: Rgba<u8>) {
    if len > 0 { blend_rect(canvas, x, y, len as u32, t.max(1) as u32, color, color[3] as f32 / 255.0); }
}
pub fn draw_line_v(canvas: &mut RgbaImage, x: i32, y: i32, len: i32, t: i32, color: Rgba<u8>) {
    if len > 0 { blend_rect(canvas, x, y, t.max(1) as u32, len as u32, color, color[3] as f32 / 255.0); }
}

/// Falso "bold": stesso testo ridisegnato con piccolo offset orizzontale.
pub fn draw_text_w(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool) {
    draw_text(canvas, font, x, y, size, color, text);
    if bold { draw_text(canvas, font, x + (size / 28.0).round().max(1.0) as i32, y, size, color, text); }
}
pub fn draw_centered_text_w(canvas: &mut RgbaImage, font: &FontArc, cx: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool) {
    draw_centered_text(canvas, font, cx, y, size, color, text);
    if bold { draw_centered_text(canvas, font, cx + (size / 28.0).round().max(1.0) as i32, y, size, color, text); }
}
/// Testo con ombra morbida (overlay su foto).
pub fn draw_text_shadow(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str) {
    let d = (size / 22.0).round().max(1.0) as i32;
    draw_text(canvas, font, x + d, y + d, size, Rgba([0, 0, 0, 120]), text);
    draw_text(canvas, font, x, y, size, color, text);
}
/// Ombra sfumata sotto un rettangolo arrotondato (4 strati semitrasparenti, offset verso il basso).
pub fn draw_shadow(canvas: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32, r: f32, spread: f32) {
    let off = (spread * 0.45) as i32;
    for i in (1..=4).rev() {
        let g = spread * i as f32 / 4.0;
        let gi = g as i32;
        fill_rrect(canvas, x - gi, y - gi + off, w + 2 * gi as u32, h + 2 * gi as u32, r + g, Rgba([15, 23, 42, 255]), 0.035);
    }
}

/// Falso corsivo: testo su layer trasparente con shear orizzontale.
pub fn draw_text_italic(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool) {
    let (tw, th) = text_size(font, size, text);
    let pad = (size * 0.3) as i32 + 2;
    let (w, h) = ((tw + pad * 2).max(1) as u32, (th + pad * 2).max(1) as u32);
    let mut tmp = RgbaImage::new(w, h);
    draw_text_w(&mut tmp, font, pad, pad, size, color, text, bold);
    let mut out = RgbaImage::new(w, h);
    for yy in 0..h {
        let off = ((h as f32 / 2.0 - yy as f32) * 0.2).round() as i32;
        for xx in 0..w {
            let sx = xx as i32 - off;
            if sx < 0 || sx >= w as i32 { continue; }
            out.put_pixel(xx, yy, *tmp.get_pixel(sx as u32, yy));
        }
    }
    imageops::overlay(canvas, &out, (x - pad) as i64, (y - pad) as i64);
}

fn draw_text_base(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool, italic: bool) {
    if italic { draw_text_italic(canvas, font, x, y, size, color, text, bold); }
    else { draw_text_w(canvas, font, x, y, size, color, text, bold); }
}

fn tint_vertical(tmp: &mut RgbaImage, top: Rgba<u8>, bot: Rgba<u8>) {
    let h = tmp.height().max(1);
    for y in 0..h {
        let t = y as f32 / (h - 1).max(1) as f32;
        let c = Rgba([lerp(top[0],bot[0],t), lerp(top[1],bot[1],t), lerp(top[2],bot[2],t), top[3]]);
        for x in 0..tmp.width() {
            let p = tmp.get_pixel_mut(x, y);
            if p[3] == 0 { continue; }
            let a = p[3] as f32 / 255.0;
            *p = Rgba([c[0], c[1], c[2], (a * c[3] as f32).round() as u8]);
        }
    }
}

pub fn draw_text_preset(canvas: &mut RgbaImage, font: &FontArc, x: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool, italic: bool, preset: crate::config::TextStylePreset, accent: Rgba<u8>) {
    use crate::config::TextStylePreset::*;
    if text.is_empty() { return; }
    match preset {
        None => draw_text_base(canvas, font, x, y, size, color, text, bold, italic),
        Outline => {
            let o = (size / 18.0).round().max(1.0) as i32;
            for (dx,dy) in [(-o,0),(o,0),(0,-o),(0,o),(-o,-o),(o,-o),(-o,o),(o,o)] {
                draw_text_base(canvas, font, x+dx, y+dy, size, accent, text, bold, italic);
            }
            draw_text_base(canvas, font, x, y, size, color, text, bold, italic);
        }
        Shadow3D => {
            let d = (size / 14.0).round().max(1.0) as i32;
            for i in (1..=d).rev() {
                let a = (140.0 * (1.0 - (i as f32 / (d as f32 + 1.0)))).round() as u8;
                draw_text_base(canvas, font, x+i, y+i, size, Rgba([accent[0],accent[1],accent[2],a.max(30)]), text, bold, italic);
            }
            draw_text_base(canvas, font, x, y, size, color, text, bold, italic);
        }
        Gradient => {
            let (tw, th) = text_size(font, size, text);
            let pad = (size * 0.35) as i32 + 2;
            let (w,h) = ((tw + pad*2).max(1) as u32, (th + pad*2).max(1) as u32);
            let mut tmp = RgbaImage::new(w,h);
            draw_text_base(&mut tmp, font, pad, pad, size, color, text, bold, italic);
            tint_vertical(&mut tmp, color, accent);
            imageops::overlay(canvas, &tmp, (x-pad) as i64, (y-pad) as i64);
        }
        Arc => {
            let chars: Vec<char> = text.chars().collect();
            if chars.len() <= 1 { draw_text_base(canvas, font, x, y, size, color, text, bold, italic); return; }
            let (tw, th) = text_size(font, size, text);
            let r = (tw as f32 * 0.75).max(size*1.5);
            let total = (tw as f32 / r).min(std::f32::consts::PI * 0.8);
            let start = -std::f32::consts::FRAC_PI_2 - total/2.0;
            let base_y = y as f32;
            let mut acc = 0.0f32;
            for ch in chars.iter() {
                let s = ch.to_string();
                let (cw, _) = text_size(font, size, &s);
                let frac = (acc + cw as f32/2.0) / tw.max(1) as f32;
                let ang = start + frac * total;
                let dy = ((1.0 - ang.cos()) * (r*0.15)).min(th as f32*0.6);
                let lift = -(ang + std::f32::consts::FRAC_PI_2).abs() * (th as f32 * 0.18);
                draw_text_base(canvas, font, (x as f32 + acc).round() as i32, (base_y + dy + lift).round() as i32, size, color, &s, bold, italic);
                acc += cw as f32;
            }
        }
    }
}

pub fn draw_text_preset_centered(canvas: &mut RgbaImage, font: &FontArc, cx: i32, y: i32, size: f32, color: Rgba<u8>, text: &str, bold: bool, italic: bool, preset: crate::config::TextStylePreset, accent: Rgba<u8>) {
    let (tw, _) = text_size(font, size, text);
    draw_text_preset(canvas, font, cx - tw/2, y, size, color, text, bold, italic, preset, accent);
}
