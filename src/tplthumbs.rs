//! Miniature reali dei template: lazy, un job alla volta in background, cache per firma del progetto.
use crate::usertpl::UserTemplate;
use crate::config::{AppConfig, Template};
use crate::render::{monthly::render_page_at, util::thumbnail_rgba};
use eframe::egui;
use image::RgbaImage;
use std::collections::{hash_map::DefaultHasher, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::mpsc;

const DPI: u32 = 36;
const SIDE: u32 = 200;
/// (template, anno, flag di stile, dimensioni miniatura)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key { t: Template, user: u64, split: bool, year: i32, style: u64, side: u32 }
const CACHE_MAX: usize = 600;

struct Job { key: Key, rx: mpsc::Receiver<Option<RgbaImage>> }

#[derive(Default)]
pub struct TplThumbs {
    source: Option<(AppConfig, u64)>,
    cache: HashMap<Key, Option<egui::TextureHandle>>,
    job: Option<Job>,
}

/// Firma indipendente dal template attivo (anno, stile, lingua, foto, ...).
fn signature(cfg: &AppConfig) -> u64 {
    let mut c = cfg.clone();
    c.apply_template(Template::MonthlyWall);
    c.page.dpi = DPI;
    c.output = AppConfig::default().output;
    let mut h = DefaultHasher::new();
    catalog_hash().hash(&mut h);
    cfg.canvas_is_annual().hash(&mut h);
    serde_json::to_string(&c).unwrap_or_default().hash(&mut h);
    h.finish()
}

/// Cambia se cambiano template o layout; calcolato una sola volta.
fn catalog_hash() -> u64 {
    static H: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *H.get_or_init(compute_catalog_hash)
}
fn compute_catalog_hash() -> u64 {
    let mut h = DefaultHasher::new();
    for t in Template::all() {
        t.hash(&mut h);
        if let Some(s) = crate::render::varianti::spec(t) {
            format!("{:?}{:?}{:?}{:?}", s.size, s.theme, s.front, s.back).hash(&mut h);
        }
    }
    format!("{:?}{:?}{:?}", crate::render::tinte::PALETTES, crate::render::tinte::CANVAS, crate::render::multi::SCHEMES).hash(&mut h);
    h.finish()
}

fn render(mut cfg: AppConfig, t: Template, split: bool) -> Option<RgbaImage> {
    let annual = cfg.canvas_is_annual();
    cfg.apply_template(t);
    if annual && t == Template::CustomCanvas { cfg.set_canvas_annual(true, 0); }
    cfg.calendar.split_photo = split;
    if t == Template::CustomCanvas && cfg.custom_blocks.is_empty() { cfg.custom_blocks = crate::config::default_custom_blocks(); }
    let duplex = crate::render::varianti::spec(t).is_some_and(|s| s.sides() == 2);
    thumb(cfg, duplex)
}

/// Miniatura di un template utente (senza i testi/clipart del progetto aperto).
fn render_user(mut cfg: AppConfig, t: &UserTemplate) -> Option<RgbaImage> {
    cfg.canvas_backup = None;
    cfg.custom_blocks.clear();
    t.apply(&mut cfg);
    thumb(cfg, false)
}

fn thumb(mut cfg: AppConfig, duplex: bool) -> Option<RgbaImage> {
    let long = cfg.page.width_mm.max(cfg.page.height_mm).max(1.0);
    cfg.page.dpi = DPI.max((SIDE as f32 * 25.4 / long) as u32);
    let first = render_page_at(&cfg, 0).ok()?;
    if !cfg.splits_photo() && !duplex { return Some(thumbnail_rgba(&first, SIDE)); }
    // foto + griglia affiancate
    let second = render_page_at(&cfg, 1).ok()?;
    let gap = 8;
    let mut both = RgbaImage::new(first.width() + gap + second.width(), first.height().max(second.height()));
    image::imageops::replace(&mut both, &first, 0, 0);
    image::imageops::replace(&mut both, &second, i64::from(first.width() + gap), 0);
    Some(thumbnail_rgba(&both, SIDE))
}

impl TplThumbs {
    pub fn is_ready(&self) -> bool { self.source.is_some() }

    pub fn set_source(&mut self, cfg: &AppConfig) {
        let sig = signature(cfg);
        // catalogo, anno o stile cambiati: invalida le miniature precedentemente cacheate
        if self.source.as_ref().is_some_and(|(_, old)| *old != sig) {
            self.cache.clear();
            self.job = None;
        }
        self.source = Some((cfg.clone(), sig));
    }

    /// Texture del template (solo schede visibili: un job alla volta).
    pub fn get(&mut self, ctx: &egui::Context, t: Template, split: bool) -> Option<egui::TextureHandle> {
        self.request(ctx, t, 0, split, move |cfg| render(cfg, t, split))
    }

    /// Come `get`, per un template utente: la chiave segue il contenuto del file.
    pub fn get_user(&mut self, ctx: &egui::Context, t: &UserTemplate) -> Option<egui::TextureHandle> {
        let mut h = DefaultHasher::new();
        serde_json::to_string(t).unwrap_or_default().hash(&mut h);
        let t = t.clone();
        self.request(ctx, Template::CustomCanvas, h.finish().max(1), false, move |cfg| render_user(cfg, &t))
    }

    fn request(&mut self, ctx: &egui::Context, t: Template, user: u64, split: bool,
        work: impl FnOnce(AppConfig) -> Option<RgbaImage> + Send + 'static) -> Option<egui::TextureHandle> {
        self.collect(ctx);
        let (cfg, style) = self.source.as_ref()?;
        let key = Key { t, user, split, year: cfg.calendar.year, style: *style, side: SIDE };
        if let Some(tex) = self.cache.get(&key) { return tex.clone(); }
        if self.job.is_none() {
            let (tx, rx) = mpsc::channel();
            let (cfg, ctx) = (cfg.clone(), ctx.clone());
            std::thread::spawn(move || { let _ = tx.send(work(cfg)); ctx.request_repaint(); });
            self.job = Some(Job { key, rx });
        }
        None
    }

    fn collect(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let img = match job.rx.try_recv() {
            Ok(img) => img,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        let tex = img.map(|i| {
            let color = egui::ColorImage::from_rgba_unmultiplied([i.width() as usize, i.height() as usize], i.as_raw());
            ctx.load_texture(format!("tpl_{:?}", job.key), color, egui::TextureOptions::LINEAR)
        });
        if self.cache.len() >= CACHE_MAX { self.cache.clear(); }
        self.cache.insert(job.key, tex);
        self.job = None;
        ctx.request_repaint(); // avvia il prossimo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_ignores_template_but_not_year_or_style() {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::MonthlyWall);
        let base = signature(&cfg);
        // i preset canvas cambiano lo stile per scelta
        for t in Template::all().into_iter().filter(|t| crate::render::tinte::canvas_index(*t).is_none()) {
            let mut c = cfg.clone();
            c.apply_template(t);
            assert_eq!(signature(&c), base, "{t:?}");
        }
        let mut year = cfg.clone();
        year.calendar.year += 1;
        assert_ne!(signature(&year), base);
        cfg.style.text_color = "#123456".into();
        assert_ne!(signature(&cfg), base);
    }

    #[test]
    fn every_template_renders_a_thumbnail() {
        let cfg = AppConfig::default();
        for t in Template::all() {
            assert!(render(cfg.clone(), t, false).is_some(), "{t:?}");
        }
        assert!(render(cfg, Template::MonthlyWall, true).is_some());
    }

    #[test]
    fn user_template_thumbnail_renders() {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::CustomCanvas);
        let t = UserTemplate::from_cfg("x", &cfg);
        assert!(render_user(AppConfig::default(), &t).is_some());
    }
}
