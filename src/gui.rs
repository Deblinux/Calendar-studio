use crate::theme;
use crate::toggle;
use crate::textblocks;
use crate::history::History;
use crate::clipart;
use crate::config::{AnnualMonths, AppConfig, Background, CalendarKind, Orientation, PhotoFit, PhotoSlotPreset, StylePreset, Template, Weekday};
use crate::project::{self, PhotoMode};
use anyhow::Context as _;
use crate::print;
use crate::render::tinte::canvas_index;
use crate::render::varianti::{self, Cat};
use crate::tplthumbs::TplThumbs;
use crate::render;
use crate::usertpl::{self, UserTemplate};
use crate::render::monthly::{page_slots_at, SlotKind};
use crate::render::util::clamp_safe;

use eframe::egui;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Nome visibile. Cartella di configurazione e formati restano `calendar_maker`.
const APP_NAME: &str = "Calendar Studio";

pub fn run() -> eframe::Result<()> {
    crate::i18n::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 900.0]).with_title(APP_NAME),
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| {
        let mut style = (*cc.egui_ctx.style()).clone();
        for (ts, size) in [
            (egui::TextStyle::Body, 16.0), (egui::TextStyle::Button, 16.0),
            (egui::TextStyle::Heading, 20.0), (egui::TextStyle::Small, 14.0),
            (egui::TextStyle::Monospace, 15.0),
        ] {
            style.text_styles.insert(ts, egui::FontId::new(size, egui::FontFamily::Proportional));
        }
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        cc.egui_ctx.set_style(style);
        let mut app = CalendarApp::new();
        crate::ui_fonts::install(&cc.egui_ctx);
        theme::apply(&cc.egui_ctx, app.dark);
        let mut restored = false;
        if let Some(draft) = project::load_draft() {
            app.auto_restore = draft.auto_restore;
            if draft.auto_restore {
                if let Some(cfg) = draft.config {
                    app.apply_config(cfg); app.history = History::default();
                    app.status = crate::i18n::tr("app.draft_restored").into();
                    app.mark_saved();
                    restored = true;
                }
            }
        }
        if !restored { app.show_wizard = true; } // opzionale/all'avvio
        Box::new(app)
    }))
}

struct CalendarApp {
    cfg: AppConfig,
    status: String,
    preview_tex: Option<egui::TextureHandle>,
    preview_size: [usize; 2],
    last_err: Option<String>,
    dirty: bool,
    bg_color: [u8; 3],
    grad_from: [u8; 3],
    grad_to: [u8; 3],
    bg_mode: BgMode,
    bg_path: String,
    bg_fit: PhotoFit,
    bg_opacity: f32,
    veil_color: [u8; 3],
    veil_alpha: f32,
    clr_title: [u8; 3],
    clr_text: [u8; 3],
    clr_header: [u8; 3],
    clr_sat: [u8; 3],
    clr_sun: [u8; 3],
    clr_holiday: [u8; 3],
    clr_grid: [u8; 3],
    clr_banner: [u8; 3],
    clr_banner_text: [u8; 3],
    clr_header_bg: [u8; 3],
    clr_banner_to: [u8; 3],
    clr_title_preset: [u8; 3],
    banner_gradient: bool,
    panel_color: [u8; 3],
    photo_path: String,
    logo_path: String,
    cell_date: String,
    cell_text: String,
    cell_photo: String,
    custom_holidays_text: String,
    zoom: f32,
    pan: egui::Vec2,
    fit_requested: bool,
    page_index: u32,
    hovered_slot: Option<usize>,
    tab: SettingsTab,
    ui_scale: f32,
    dark: bool,
    clip_previews: Vec<(&'static str, &'static str, egui::TextureHandle)>,
    period_snapshot: Option<toggle::Snapshot>,
    dirty_since: Option<Instant>,
    /// Cache miniature ~96 DPI, generate lazy on scroll.
    thumbs: HashMap<u32, egui::TextureHandle>,
    thumb_gen: u64,
    /// Firma serializzata della config: rileva ogni modifica UI e invalida preview/miniature.
    cfg_sig: String,
    /// Ultima cartella scelta per l'export (punto di partenza dei dialoghi).
    last_out_dir: Option<PathBuf>,
    /// Progetto corrente: Some = Salva sovrascrive, None = chiede file.
    project_path: Option<PathBuf>,
    photo_mode: PhotoMode,
    auto_restore: bool,
    draft_pending: bool,
    draft_pending_since: Option<Instant>,
    /// (generazione, pagina) dell'ultima anteprima renderizzata: evita render ridondanti.
    preview_key: Option<(u64, u32)>,
    // CustomCanvas editor
    sel_block: Option<usize>,
    drag_block: Option<(usize, DragKind)>,
    drag_start: Option<egui::Pos2>,
    rect_start: Option<crate::config::RectNorm>,
    snap_grid: bool,
    snap_n: f32,
    preset_path: String,
    clipboard_block: Option<crate::config::Block>,
    history: History,
    /// Stato dell'ultimo Nuovo/Apri/Salva/Ultima bozza: se differisce ci sono modifiche non salvate.
    saved_sig: String,
    show_quit: bool,
    allow_close: bool,
    quit_error: Option<String>,
    paste_seq: u32,
    keep_month_on_paste: bool,
    user_tpls: Vec<(PathBuf, UserTemplate)>,
    tpl_name: String,
    tpl_rename: Option<(usize, String)>,
    tpl_del: Option<usize>,
    tpl_search: String,
    inline_edit: Option<usize>,
    inline_fresh: bool,
    show_about: bool,
    show_shortcuts: bool,
    show_save_tpl: bool,
    show_my_tpls: bool,
    folder_rx: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    show_wizard: bool,
    wizard_step: WizardStep,
    wizard_kind: WizardKind,
    wizard_orient: WizardOrient,
    wizard_design: WizardDesign,
    print_rx: Option<mpsc::Receiver<Result<String, String>>>,
    show_print: bool,
    print_printer: String,
    print_printers: Vec<String>,
    print_copies: u32,
    print_pages: PrintPages,
    print_range: String,
    print_duplex: bool,
    egui_ctx: egui::Context,
    tpl_thumbs: TplThumbs,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragKind { Move, Nw, Ne, Sw, Se }

#[derive(Clone, Copy, PartialEq, Eq)]
enum BgMode { Solid, Gradient, Image }

#[derive(Clone, Copy)]
enum QuitChoice { Save, Discard, Cancel }

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab { Main, Text, Photo, Background, Layout }

impl SettingsTab {
    fn label(self) -> &'static str {
        match self { Self::Main => crate::i18n::tr("tab.main"), Self::Text => crate::i18n::tr("tab.text"), Self::Photo => crate::i18n::tr("tab.photo"), Self::Background => crate::i18n::tr("tab.background"), Self::Layout => crate::i18n::tr("tab.layout") }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintPages { All, Current, Range }
impl PrintPages {
    fn label(self) -> &'static str {
        match self { Self::All => crate::i18n::tr("print.all"), Self::Current => crate::i18n::tr("print.current"), Self::Range => crate::i18n::tr("print.range") }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardStep { Kind, Design, Gallery }
#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardKind { Poster, WallSpiral, Desk, Organizer, Pocket, CustomCanvas, Mine }
impl WizardKind {
    fn label(self) -> &'static str {
        match self { Self::Poster=>"Poster", Self::WallSpiral=>crate::i18n::tr("wizard.kind.spiral"), Self::Desk=>crate::i18n::tr("wizard.kind.desk"), Self::Organizer=>"Organizer", Self::Pocket=>crate::i18n::tr("wizard.kind.pocket"), Self::CustomCanvas=>"CustomCanvas", Self::Mine=>crate::i18n::tr("wizard.kind.mine") }
    }
    fn desc(self) -> &'static str {
        match self {
            Self::Mine => crate::i18n::tr("wizard.desc.mine"),
            Self::Poster => crate::i18n::tr("wizard.desc.poster"),
            Self::WallSpiral => crate::i18n::tr("wizard.desc.spiral"),
            Self::Desk => crate::i18n::tr("wizard.desc.desk"),
            Self::Organizer => crate::i18n::tr("wizard.desc.organizer"),
            Self::Pocket => crate::i18n::tr("wizard.desc.pocket"),
            Self::CustomCanvas => crate::i18n::tr("wizard.desc.canvas"),
        }
    }
    fn all() -> [Self;6] { [Self::Poster,Self::WallSpiral,Self::Desk,Self::Organizer,Self::Pocket,Self::CustomCanvas] }
    /// Nessuna whitelist: il catalogo deriva interamente dal registro dei template e dalle categorie.
    fn templates(self) -> Vec<Template> {
        let cats: &[TplFilter] = match self {
            Self::Poster => &[TplFilter::Poster],
            Self::WallSpiral => &[TplFilter::AnnualWall, TplFilter::MonthlyWall],
            Self::Desk => &[TplFilter::Desk],
            Self::Organizer => &[TplFilter::Organizer],
            Self::Pocket => &[TplFilter::Pocket],
            Self::CustomCanvas => &[TplFilter::Canvas],
            Self::Mine => &[],
        };
        Template::all().into_iter().filter(|t| {
            (self == Self::CustomCanvas && *t == Template::CustomCanvas)
                || template_category(*t).is_some_and(|c| cats.contains(&c))
        }).collect()
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardOrient { All, Portrait, Landscape }
impl WizardOrient { fn label(self)->&'static str { match self {Self::All=>crate::i18n::tr("orient.all"),Self::Portrait=>crate::i18n::tr("orient.portrait"),Self::Landscape=>crate::i18n::tr("orient.landscape")} } }

fn template_orientation(t: Template) -> Orientation {
    let mut c = AppConfig::default();
    c.apply_template(t);
    c.page.orientation
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WizardDesign { SamePage, Separate, Annual }
impl WizardKind {
    fn has_design_step(self) -> bool { matches!(self, Self::WallSpiral | Self::Desk) }
    fn gallery(self, design: WizardDesign) -> Vec<Template> {
        let mut v = self.templates();
        if self.has_design_step() {
            let duplex = |t: Template| varianti::spec(t).is_some_and(|s| s.sides() == 2);
            v.retain(|&t| match design {
                WizardDesign::SamePage => !t.is_annual() && !duplex(t),
                WizardDesign::Separate => duplex(t) || matches!(t, Template::MonthlyWall | Template::DeskMonthly),
                WizardDesign::Annual => t.is_annual(),
            });
        }
        v
    }
}

impl CalendarApp {
    fn new() -> Self {
        let mut app = Self::blank();
        app.mark_saved();
        app
    }

    fn blank() -> Self {
        let cfg = AppConfig::default();
        let (bg_mode, bg_color, grad_from, grad_to, bg_path, bg_fit, bg_opacity, veil_color, veil_alpha) = match &cfg.style.background {
            Background::Color(c) => (BgMode::Solid, parse_hex(c), [247,247,242], [220,235,255], String::new(), PhotoFit::Cover, 1.0, [255,255,255], 0.0),
            Background::Gradient { from, to } => (BgMode::Gradient, [247,247,242], parse_hex(from), parse_hex(to), String::new(), PhotoFit::Cover, 1.0, [255,255,255], 0.0),
            Background::Image { path, fit, opacity, veil, veil_alpha } => (BgMode::Image, [247,247,242], [247,247,242], [220,235,255], path.display().to_string(), *fit, *opacity, parse_hex(veil), *veil_alpha),
        };
        let photo_path = cfg.photo.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        let logo_path = cfg.logo_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        let cell_date = format!("{:04}-01-01", cfg.calendar.year);
        let custom_holidays_text = cfg.custom_holidays.iter().filter_map(|h| match h {
            crate::config::CustomHoliday::Fixed { month, day, name } => Some(format!("{:02}-{:02} {}", month, day, name)),
            crate::config::CustomHoliday::EasterOffset { days, name } => Some(format!("E{:+} {}", days, name)),
        }).collect::<Vec<_>>().join("\n");
        let clr_title = parse_hex(&cfg.style.title_color);
        let clr_text = parse_hex(&cfg.style.text_color);
        let clr_header = parse_hex(&cfg.style.header_color);
        let clr_sat = parse_hex(&cfg.style.saturday_color);
        let clr_sun = parse_hex(&cfg.style.sunday_color);
        let clr_holiday = parse_hex(&cfg.style.holiday_color);
        let clr_grid = parse_hex(&cfg.style.grid_color);
        let clr_banner = parse_hex(&cfg.style.banner_color);
        let clr_banner_text = parse_hex(&cfg.style.banner_text_color);
        let clr_header_bg = parse_hex(&cfg.style.header_bg_color);
        let clr_banner_to = parse_hex(cfg.style.banner_gradient_to.as_deref().unwrap_or(&cfg.style.banner_color));
        let clr_title_preset = parse_hex(&cfg.style.title_preset_color);
        let banner_gradient = cfg.style.banner_gradient_to.is_some();
        let panel_color = parse_hex(&cfg.style.panel.color);
        let mut app = Self {
            cfg, status: crate::i18n::tr("status.ready").into(), preview_tex: None, preview_size: [0,0], last_err: None, dirty: true,
            bg_color, grad_from, grad_to, bg_mode, bg_path, bg_fit, bg_opacity, veil_color, veil_alpha,
            clr_title, clr_text, clr_header, clr_sat, clr_sun, clr_holiday, clr_grid, clr_banner, clr_banner_text, clr_header_bg, clr_banner_to, clr_title_preset, banner_gradient, panel_color,
            photo_path, logo_path, cell_date, cell_text: String::new(), cell_photo: String::new(), custom_holidays_text,
            zoom: 1.0, pan: egui::Vec2::ZERO, fit_requested: true, page_index: 0, hovered_slot: None,
            tab: SettingsTab::Main, ui_scale: 1.2, dark: theme::load(), clip_previews: Vec::new(), period_snapshot: None, dirty_since: None,
            thumbs: HashMap::new(), thumb_gen: 0, cfg_sig: String::new(), preview_key: None, last_out_dir: None,
            project_path: None, photo_mode: PhotoMode::Paths, auto_restore: false, draft_pending: false, draft_pending_since: None,
            sel_block: None, drag_block: None, drag_start: None, rect_start: None, snap_grid: true, snap_n: 24.0, preset_path: String::new(),
            clipboard_block: None, history: History::default(), saved_sig: String::new(), show_quit: false, allow_close: false, quit_error: None, paste_seq: 0, keep_month_on_paste: false,
            user_tpls: usertpl::list(), tpl_name: String::new(), tpl_rename: None, tpl_del: None, tpl_search: String::new(), inline_edit: None, inline_fresh: false,
            show_about: false, show_shortcuts: false, show_save_tpl: false, show_my_tpls: false, folder_rx: None,
            show_wizard: false, wizard_step: WizardStep::Kind, wizard_kind: WizardKind::WallSpiral, wizard_orient: WizardOrient::All, wizard_design: WizardDesign::SamePage,
            print_rx: None, show_print: false, print_printer: String::new(), print_printers: Vec::new(), print_copies: 1, print_pages: PrintPages::All, print_range: String::new(), print_duplex: false,
            egui_ctx: egui::Context::default(), tpl_thumbs: TplThumbs::default(),
        };
        app.apply_ui_to_cfg();
        app
    }

    fn apply_ui_to_cfg(&mut self) {
        self.cfg.style.background = match self.bg_mode {
            BgMode::Solid => Background::Color(hex_from_rgb(self.bg_color)),
            BgMode::Gradient => Background::Gradient { from: hex_from_rgb(self.grad_from), to: hex_from_rgb(self.grad_to) },
            BgMode::Image => Background::Image {
                path: PathBuf::from(self.bg_path.trim()), fit: self.bg_fit, opacity: self.bg_opacity,
                veil: hex_from_rgb(self.veil_color), veil_alpha: self.veil_alpha,
            },
        };
        self.cfg.style.title_color = hex_from_rgb(self.clr_title);
        self.cfg.style.text_color = hex_from_rgb(self.clr_text);
        self.cfg.style.header_color = hex_from_rgb(self.clr_header);
        self.cfg.style.saturday_color = hex_from_rgb(self.clr_sat);
        self.cfg.style.sunday_color = hex_from_rgb(self.clr_sun);
        self.cfg.style.holiday_color = hex_from_rgb(self.clr_holiday);
        self.cfg.style.grid_color = hex_from_rgb(self.clr_grid);
        self.cfg.style.banner_text_color = hex_from_rgb(self.clr_banner_text);
        self.cfg.style.header_bg_color = hex_from_rgb(self.clr_header_bg);
        self.cfg.style.banner_color = hex_from_rgb(self.clr_banner);
        self.cfg.style.banner_gradient_to = if self.banner_gradient { Some(hex_from_rgb(self.clr_banner_to)) } else { None };
        self.cfg.style.title_preset_color = hex_from_rgb(self.clr_title_preset);
        self.cfg.style.panel.color = hex_from_rgb(self.panel_color);
        let p = self.photo_path.trim();
        self.cfg.photo.path = if p.is_empty() { None } else { Some(PathBuf::from(p)) };
        let lp = self.logo_path.trim();
        self.cfg.logo_path = if lp.is_empty() { None } else { Some(PathBuf::from(lp)) };
        self.cfg.custom_holidays = parse_holidays(&self.custom_holidays_text);
        self.cfg.calendar.months = self.cfg.calendar.months.max(1);
    }

    fn page_count(&self) -> u32 {
        self.cfg.page_count()
    }

    fn clamp_page(&mut self) {
        let max = self.page_count().saturating_sub(1);
        if self.page_index > max { self.page_index = max; }
    }

    fn current_page_ym(&self) -> (i32, u32) {
        self.cfg.page_ym(self.page_index)
    }

    /// Anteprima centrale a 96 DPI (export resta 300 DPI).
    fn render_preview(&mut self, ctx: &egui::Context) {
        self.apply_ui_to_cfg();
        self.clamp_page();
        let key = (self.thumb_gen, self.page_index);
        if self.preview_key == Some(key) && self.preview_tex.is_some() {
            self.dirty = false;
            self.dirty_since = None;
            return;
        }
        let mut cfg = self.cfg.clone();
        // la texture non deve superare il limite GPU (egui va in panic)
        let side = ctx.input(|i| i.max_texture_side).min(2048) as f32;
        let long_mm = cfg.page.width_mm.max(cfg.page.height_mm).max(1.0);
        cfg.page.dpi = cfg.page.dpi.clamp(48, 96).min(((side * 25.4 / long_mm) as u32).max(1));
        match crate::render::monthly::render_page_at(&cfg, self.page_index) {
            Ok(img) => {
                let size = [img.width() as usize, img.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                self.preview_tex = None; // libera subito la texture precedente
                self.preview_key = Some(key);
                self.preview_tex = Some(ctx.load_texture("preview", color, egui::TextureOptions::LINEAR));
                self.preview_size = size;
                self.last_err = None;
                self.status = crate::i18n::trf("status.preview", &[&(self.page_index + 1), &(self.page_count()), &(size[0]), &(size[1]), &(cfg.page.dpi)]);
            }
            Err(e) => { self.last_err = Some(format!("{:#}", e)); self.status = crate::i18n::tr("status.preview_error").into(); }
        }
        self.dirty = false;
        self.dirty_since = None;
    }

    /// Miniatura lazily generata a ~96 DPI e ridotta a lato 120 px.
    fn thumb(&mut self, ctx: &egui::Context, i: u32) {
        if self.thumbs.contains_key(&i) { return; }
        let mut cfg = self.cfg.clone();
        cfg.page.dpi = 48;
        if let Ok(img) = crate::render::monthly::render_page_at(&cfg, i) {
            let thumb = crate::render::util::thumbnail_rgba(&img, 200);
            let size = [thumb.width() as usize, thumb.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, thumb.as_raw());
            let gen = self.thumb_gen;
            self.thumbs.insert(i, ctx.load_texture(format!("thumb_{gen}_{i}"), color, egui::TextureOptions::LINEAR));
        }
    }

    fn invalidate(&mut self) {
        self.dirty = true;
        self.dirty_since = Some(Instant::now()); // debounce: riparte a ogni modifica
        self.thumb_gen += 1;
        self.thumbs.clear(); // drop dei TextureHandle = free texture vecchie
    }

    /// Mensile <-> Annuale, con ripristino in un clic.
    fn toggle_period(&mut self) {
        if self.cfg.calendar.template == Template::CustomCanvas {
            let on = !self.cfg.canvas_is_annual();
            self.page_index = self.cfg.set_canvas_annual(on, self.page_index);
            self.after_canvas_period();
            return;
        }
        match self.period_snapshot.take().filter(|s| s.is_valid(&self.cfg)) {
            Some(s) => {
                self.page_index = toggle::restore(&mut self.cfg, s);
                self.status = crate::i18n::trf("status.restored", &[&(self.cfg.calendar.template.label())]);
            }
            None => {
                let (snap, index, msg) = toggle::switch(&mut self.cfg, self.page_index);
                (self.period_snapshot, self.page_index, self.status) = (Some(snap), index, msg);
            }
        }
        self.sync_colors();
        self.sel_block = None;
        self.fit_requested = true;
        self.invalidate();
    }

    fn after_canvas_period(&mut self) {
        self.status = if self.cfg.canvas_is_annual() { crate::i18n::tr("canvas.annual_on").into() } else { crate::i18n::tr("canvas.monthly_back").into() };
        self.sel_block = None;
        self.fit_requested = true;
        self.invalidate();
    }

    /// Riallinea i color picker alla config (dopo l'applicazione di un preset).
    fn sync_colors(&mut self) {
        let st = self.cfg.style.clone();
        self.clr_title = parse_hex(&st.title_color);
        self.clr_text = parse_hex(&st.text_color);
        self.clr_header = parse_hex(&st.header_color);
        self.clr_sat = parse_hex(&st.saturday_color);
        self.clr_sun = parse_hex(&st.sunday_color);
        self.clr_holiday = parse_hex(&st.holiday_color);
        self.clr_grid = parse_hex(&st.grid_color);
        self.clr_banner = parse_hex(&st.banner_color);
        self.clr_banner_text = parse_hex(&st.banner_text_color);
        self.clr_header_bg = parse_hex(&st.header_bg_color);
        self.banner_gradient = st.banner_gradient_to.is_some();
        if let Some(t) = &st.banner_gradient_to { self.clr_banner_to = parse_hex(t); }
        self.clr_title_preset = parse_hex(&st.title_preset_color);
        self.panel_color = parse_hex(&st.panel.color);
        match &st.background {
            Background::Color(c) => { self.bg_mode = BgMode::Solid; self.bg_color = parse_hex(c); }
            Background::Gradient { from, to } => { self.bg_mode = BgMode::Gradient; self.grad_from = parse_hex(from); self.grad_to = parse_hex(to); }
            Background::Image { .. } => {}
        }
    }

    /// Cambio pagina: render senza attendere il debounce.
    fn render_soon(&mut self) {
        self.dirty = true;
        self.dirty_since = Instant::now().checked_sub(Duration::from_millis(500)).or_else(|| Some(Instant::now()));
    }

    /// Cartella di partenza dei dialoghi: ultima scelta, altrimenti quella in config.
    fn start_dir(&self) -> PathBuf {
        self.last_out_dir.clone().unwrap_or_else(|| self.cfg.output.dir.clone())
    }

    fn export_jpg(&mut self) {
        self.apply_ui_to_cfg();
        let Some(dir) = rfd::FileDialog::new().set_title(crate::i18n::tr("export.jpg_folder")).set_directory(self.start_dir()).pick_folder() else {
            self.status = crate::i18n::tr("export.jpg_cancel").into();
            return;
        };
        self.last_out_dir = Some(dir.clone());
        let mut cfg = self.cfg.clone();
        cfg.output.dir = dir;
        cfg.output.export_jpg = true; cfg.output.export_pdf = false;
        match render::render_all(&cfg).and_then(|pages| render::export_jpg(&pages, &cfg).map(|p| (pages.len(), p))) {
            Ok((n, paths)) => {
                self.status = crate::i18n::trf("export.jpg_done", &[&(n), &(paths.last().map(|p| p.display().to_string()).unwrap_or_default())]);
                self.last_err = None;
            }
            Err(e) => { self.last_err = Some(format!("{:#}", e)); self.status = crate::i18n::tr("export.jpg_error").into(); }
        }
    }

    fn export_pdf(&mut self) {
        self.apply_ui_to_cfg();
        let Some(file) = rfd::FileDialog::new()
            .set_title(crate::i18n::tr("export.save_pdf"))
            .set_directory(self.start_dir())
            .set_file_name(format!("{}.pdf", self.cfg.output.basename))
            .add_filter("PDF", &["pdf"])
            .save_file()
        else {
            self.status = crate::i18n::tr("export.pdf_cancel").into();
            return;
        };
        let dir = file.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| self.start_dir());
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or(&self.cfg.output.basename).to_string();
        self.last_out_dir = Some(dir.clone());
        let mut cfg = self.cfg.clone();
        cfg.output.dir = dir;
        cfg.output.basename = stem;
        cfg.output.export_jpg = false; cfg.output.export_pdf = true;
        match render::render_all(&cfg).and_then(|pages| render::export_pdf(&pages, &cfg).map(|p| (pages.len(), p))) {
            Ok((n, path)) => { self.status = crate::i18n::trf("export.pdf_done", &[&(n), &(path.display())]); self.last_err = None; }
            Err(e) => { self.last_err = Some(format!("{:#}", e)); self.status = crate::i18n::tr("export.pdf_error").into(); }
        }
    }

    fn open_print_dialog(&mut self) {
        let (list, def) = print::discover_printers();
        self.print_printers = list;
        self.print_printer = def;
        self.show_print = true;
        self.last_err = None;
    }

    /// PDF temporaneo con le pagine selezionate (Tutte / Corrente / Range), validato non vuoto.
    fn make_print_pdf(&mut self) -> Option<std::path::PathBuf> {
        self.apply_ui_to_cfg();
        let mut cfg = self.cfg.clone();
        let dir = std::env::temp_dir().join("calendar_maker_print");
        cfg.output.dir = dir.clone();
        cfg.output.basename = "print_job".into();
        cfg.output.export_jpg = false; cfg.output.export_pdf = true;
        let sel = (self.print_pages, self.page_index, self.print_range.clone());
        let res = (|| -> anyhow::Result<std::path::PathBuf> {
            std::fs::create_dir_all(&dir).with_context(|| crate::i18n::trf("print.creating", &[&(dir.display())]))?;
            let all = render::render_all(&cfg).context(crate::i18n::tr("print.rendering"))?;
            let total = all.len() as u32;
            let idx: Vec<u32> = match sel.0 {
                PrintPages::All => (0..total).collect(),
                PrintPages::Current => vec![sel.1.min(total.saturating_sub(1))],
                PrintPages::Range => print::parse_range(&sel.2, total),
            };
            anyhow::ensure!(!idx.is_empty(), "{}", crate::i18n::trf("print.bad_range", &[&(sel.2), &(total)]));
            let pages: Vec<_> = all.into_iter().enumerate().filter(|(i, _)| idx.contains(&(*i as u32))).map(|(_, p)| p).collect();
            let _ = std::fs::remove_file(dir.join(format!("{}.pdf", cfg.output.basename)));
            let path = render::export_pdf(&pages, &cfg).context(crate::i18n::tr("print.temp_export"))?;
            anyhow::ensure!(path.exists() && std::fs::metadata(&path)?.len() > 0, "{}", crate::i18n::trf("print.temp_invalid", &[&(path.display())]));
            print::check_pdf(&path)?;
            Ok(path)
        })();
        match res {
            Ok(p) => Some(p),
            Err(e) => { self.print_failed(crate::i18n::trf("err.print", &[&format!("{:#}", e)])); None }
        }
    }

    fn print_failed(&mut self, msg: String) {
        eprintln!("{}", crate::i18n::trf("err.print_log", &[&(msg)]));
        self.status = msg.clone();
        self.last_err = Some(msg);
    }

    fn spawn_print_job<F>(&mut self, path: std::path::PathBuf, job: F)
    where F: FnOnce(&std::path::Path) -> Result<String, String> + Send + 'static {
        if self.print_rx.is_some() { self.status = crate::i18n::tr("print.busy").into(); return; }
        let (tx, rx) = mpsc::channel();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            ctx.request_repaint();
            let _ = tx.send(job(&path));
            ctx.request_repaint();
        });
        self.print_rx = Some(rx);
        self.status = crate::i18n::tr("print.running").into();
        self.last_err = None;
    }

    fn start_print(&mut self) {
        let Some(path) = self.make_print_pdf() else { return };
        let printer = self.print_printer.clone();
        let copies = self.print_copies;
        let duplex = self.print_duplex;
        self.show_print = false;
        self.spawn_print_job(path, move |p| print::lp_print(p, &printer, copies, duplex));
    }

    fn preview_print_pdf(&mut self) {
        let Some(path) = self.make_print_pdf() else { return };
        self.spawn_print_job(path, |p| print::open_with(print::OPENERS, p));
    }

    fn poll_print(&mut self) {
        let Some(rx) = &self.print_rx else { return; };
        let res = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(crate::i18n::tr("print.interrupted").into()),
        };
        self.print_rx = None;
        match res {
            Ok(msg) => {
                self.status = msg.clone();
                // messaggi informativi (ultima spiaggia) visibili in status bar
                self.last_err = msg.starts_with("ℹ ").then_some(msg);
            }
            Err(e) => self.print_failed(e),
        }
    }

    fn open_wizard(&mut self) {
        self.close_wizard();
        self.show_wizard = true;
    }

    /// Pulsante dedicato: apre il Wizard direttamente alla galleria del tipo corrente.
    fn open_template_picker(&mut self) {
        self.close_wizard();
        self.wizard_kind = match template_category(self.cfg.calendar.template) {
            Some(TplFilter::Poster) => WizardKind::Poster,
            Some(TplFilter::AnnualWall) | Some(TplFilter::MonthlyWall) => WizardKind::WallSpiral,
            Some(TplFilter::Desk) => WizardKind::Desk,
            Some(TplFilter::Organizer) => WizardKind::Organizer,
            Some(TplFilter::Pocket) => WizardKind::Pocket,
            _ => WizardKind::CustomCanvas,
        };
        self.wizard_design = WizardDesign::SamePage;
        self.wizard_orient = WizardOrient::All;
        self.wizard_step = WizardStep::Gallery;
        self.show_wizard = true;
    }

    fn close_wizard(&mut self) {
        self.show_wizard = false;
        self.wizard_step = WizardStep::Kind;
        self.wizard_kind = WizardKind::WallSpiral;
        self.wizard_design = WizardDesign::SamePage;
        self.wizard_orient = WizardOrient::All;
    }

    fn apply_wizard_template(&mut self, t: Template) {
        let split = self.wizard_kind.has_design_step() && self.wizard_design == WizardDesign::Separate;
        if t == Template::CustomCanvas {
            self.new_custom_canvas();
        } else {
            self.cfg.apply_template(t);
            self.cfg.calendar.split_photo = split;
            self.status = crate::i18n::trf("status.template_applied", &[&(t.label())]);
        }
        self.sync_colors();
        self.page_index = 0;
        self.sel_block = None;
        self.fit_requested = true;
        self.invalidate();
        self.close_wizard();
    }

    fn wizard_ui(&mut self, ctx: &egui::Context) {
        if !self.show_wizard { return; }
        let screen = ctx.screen_rect();
        let overlay_clicked = egui::Area::new(egui::Id::new("wizard_overlay"))
            .order(egui::Order::PanelResizeLine) // sopra i pannelli, sotto le finestre
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let resp = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(screen, 0.0, egui::Color32::from_black_alpha(140));
                resp.clicked()
            })
            .inner;
        let mut open = true;
        let mut cancel = overlay_clicked;
        let mut chosen = None;
        egui::Window::new(crate::i18n::tr("wizard.title")).open(&mut open).collapsible(false).resizable(true).default_width(880.0).show(ctx, |ui| {
            let designed = self.wizard_kind.has_design_step();
            let back_from_gallery = if designed { WizardStep::Design } else { WizardStep::Kind };
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.wizard_step, WizardStep::Kind, crate::i18n::tr("wizard.step.type"));
                ui.add_enabled_ui(designed, |ui| { ui.selectable_value(&mut self.wizard_step, WizardStep::Design, crate::i18n::tr("wizard.step.design")); });
                ui.selectable_value(&mut self.wizard_step, WizardStep::Gallery, crate::i18n::tr("wizard.step.template"));
            });
            ui.separator();
            match self.wizard_step {
                WizardStep::Kind => {
                    ui.label(crate::i18n::tr("wizard.ask_kind"));
                    let max_h = clamp_safe(ui.ctx().screen_rect().height() - 260.0, 180.0, 380.0);
                    egui::ScrollArea::vertical().id_source("wizard_kind_scroll").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for k in WizardKind::all().into_iter().chain([WizardKind::Mine]) {
                                if kind_card(ui, k, self.wizard_kind == k).clicked() {
                                    if k == WizardKind::Mine { self.refresh_user_tpls(); }
                                    self.wizard_kind = k;
                                    self.wizard_design = WizardDesign::SamePage;
                                }
                            }
                        });
                    });
                }
                WizardStep::Design => {
                    ui.label(crate::i18n::tr("wizard.ask_design"));
                    ui.horizontal(|ui| {
                        for d in [WizardDesign::SamePage, WizardDesign::Separate, WizardDesign::Annual] {
                            if design_card(ui, d, self.wizard_design == d).clicked() { self.wizard_design = d; }
                        }
                    });
                }
                WizardStep::Gallery if self.wizard_kind == WizardKind::Mine => {
                    if self.user_templates_ui(ui) { cancel = true; }
                }
                WizardStep::Gallery => {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(crate::i18n::tr("wizard.orientation"));
                        for o in [WizardOrient::All, WizardOrient::Portrait, WizardOrient::Landscape] {
                            ui.selectable_value(&mut self.wizard_orient, o, o.label());
                        }
                    });
                    let orient = self.wizard_orient;
                    let templates: Vec<(Template, Orientation)> = self.wizard_kind.gallery(self.wizard_design).into_iter()
                        .map(|t| (t, template_orientation(t)))
                        .filter(|(_, o)| match orient { WizardOrient::All => true, WizardOrient::Portrait => *o == Orientation::Portrait, WizardOrient::Landscape => *o == Orientation::Landscape })
                        .collect();
                    ui.weak(crate::i18n::trf("wizard.count", &[&(templates.len()), &(self.wizard_kind.label())]));
                    if templates.is_empty() { ui.weak(crate::i18n::tr("wizard.none")); }
                    egui::ScrollArea::vertical().id_source("wizard_tpl_scroll").max_height(420.0)
                        .auto_shrink([false, false]).animated(true)
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for (t, o) in templates {
                                    let txt = format!("{}\n{}", t.label(), if o == Orientation::Portrait { crate::i18n::tr("orient.portrait") } else { crate::i18n::tr("orient.landscape") });
                                    let split = designed && self.wizard_design == WizardDesign::Separate;
                                    if tpl_card(ui, &mut self.tpl_thumbs, (t, split), egui::vec2(190.0, 190.0), &txt, self.cfg.calendar.template == t).clicked() { chosen = Some(t); }
                                }
                            });
                        });
                }
            }
            ui.separator();
            ui.horizontal(|ui| {
                if self.wizard_step != WizardStep::Kind && ui.button(crate::i18n::tr("common.back")).clicked() {
                    self.wizard_step = if self.wizard_step == WizardStep::Gallery { back_from_gallery } else { WizardStep::Kind };
                }
                if self.wizard_step != WizardStep::Gallery && ui.button(crate::i18n::tr("common.next")).clicked() {
                    self.wizard_step = if self.wizard_step == WizardStep::Kind && self.wizard_kind.has_design_step() { WizardStep::Design } else { WizardStep::Gallery };
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::tr("common.close")).clicked() { cancel = true; }
                    if ui.button(crate::i18n::tr("common.cancel")).clicked() { cancel = true; }
                });
            });
        });
        if let Some(t) = chosen { self.apply_wizard_template(t); }
        else if cancel || !open { self.close_wizard(); }
    }
    fn pick_photo_for_slot(&mut self, month: Option<u32>) {
        if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::tr("common.images"), &["jpg","jpeg","png","webp"]).pick_file() {
            match month {
                Some(m) => { self.cfg.photo.per_month.insert(m, path.clone()); if self.cfg.photo.path.is_none() { self.cfg.photo.path = Some(path.clone()); } }
                None => { self.cfg.photo.path = Some(path.clone()); }
            }
            self.photo_path = self.cfg.photo.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| path.display().to_string());
            self.invalidate();
        }
    }

    fn new_document(&mut self) {
        let keep_ui_scale = self.ui_scale;
        let keep_dir = self.last_out_dir.take();
        *self = Self::new();
        self.ui_scale = keep_ui_scale;
        self.last_out_dir = keep_dir;
        self.status = crate::i18n::tr("status.new_doc").into();
    }

    /// Sostituisce documento e stato UI (progetto aperto / bozza ripristinata).
    fn apply_config(&mut self, cfg: AppConfig) {
        self.cfg = cfg;
        match &self.cfg.style.background {
            Background::Color(c) => { self.bg_mode = BgMode::Solid; self.bg_color = parse_hex(c); }
            Background::Gradient { from, to } => { self.bg_mode = BgMode::Gradient; self.grad_from = parse_hex(from); self.grad_to = parse_hex(to); }
            Background::Image { path, fit, opacity, veil, veil_alpha } => {
                self.bg_mode = BgMode::Image; self.bg_path = path.display().to_string();
                self.bg_fit = *fit; self.bg_opacity = *opacity; self.veil_color = parse_hex(veil); self.veil_alpha = *veil_alpha;
            }
        }
        self.sync_colors();
        self.photo_path = self.cfg.photo.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        self.logo_path = self.cfg.logo_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        self.cell_date = format!("{:04}-01-01", self.cfg.calendar.year);
        self.custom_holidays_text = holidays_text(&self.cfg);
        self.page_index = 0;
        self.sel_block = None; self.drag_block = None; self.drag_start = None; self.rect_start = None;
        self.hovered_slot = None; self.clipboard_block = None;
        self.period_snapshot = None;
        self.zoom = 1.0; self.pan = egui::Vec2::ZERO; self.fit_requested = true;
        self.invalidate();
        self.cfg_sig = serde_json::to_string(&self.cfg).unwrap_or_default();
        self.draft_pending = false; self.draft_pending_since = None;
    }

    /// `true` se il progetto è stato scritto su disco.
    fn save_project(&mut self, save_as: bool) -> bool {
        self.apply_ui_to_cfg();
        let dir = self.project_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()).unwrap_or_else(|| self.start_dir());
        let name = self.project_path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "calendario.calproj".into());
        let path = if save_as || self.project_path.is_none() {
            match rfd::FileDialog::new().set_title(crate::i18n::tr("project.save_title"))
                .add_filter(crate::i18n::tr("project.filter"), &["calproj", "json"])
                .set_directory(dir).set_file_name(name).save_file() {
                Some(p) => p,
                None => { self.status = crate::i18n::tr("project.save_cancel").into(); return false; }
            }
        } else { self.project_path.clone().unwrap_or_default() };
        let path = if path.extension().is_none() { path.with_extension("calproj") } else { path };
        match project::save(&self.cfg, &path, self.photo_mode) {
            Ok(w) => {
                self.project_path = Some(path.clone());
                self.last_out_dir = path.parent().map(|p| p.to_path_buf());
                self.status = crate::i18n::trf("project.saved", &[&(path.display()), &(if w.is_empty() { String::new() } else { crate::i18n::trf("project.not_embedded", &[&(w.len())]) })]);
                self.mark_saved();
                true
            }
            Err(e) => { self.status = crate::i18n::trf("err.save", &[&format!("{:#}", e)]); false }
        }
    }

    fn open_project(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_title(crate::i18n::tr("project.open_title"))
            .add_filter(crate::i18n::tr("project.filter"), &["calproj", "json"])
            .set_directory(self.start_dir()).pick_file() else { return; };
        self.save_draft(); // conserva lo stato corrente prima di sostituirlo
        match project::open(&path) {
            Ok(cfg) => {
                self.apply_config(cfg); self.history = History::default();
                self.project_path = Some(path.clone());
                self.last_out_dir = path.parent().map(|p| p.to_path_buf());
                self.status = crate::i18n::trf("project.opened", &[&(path.display())]);
                self.mark_saved();
            }
            Err(e) => self.status = crate::i18n::trf("err.open", &[&format!("{:#}", e)]),
        }
    }

    fn open_draft(&mut self) {
        match project::load_draft() {
            Some(d) => {
                self.auto_restore = d.auto_restore;
                if let Some(cfg) = d.config { self.apply_config(cfg); self.history = History::default(); self.status = crate::i18n::tr("draft.opened").into(); self.mark_saved(); }
                else { self.status = crate::i18n::tr("draft.empty").into(); }
            }
            None => self.status = crate::i18n::tr("draft.none").into(),
        }
    }

    fn save_draft(&mut self) {
        self.apply_ui_to_cfg();
        match project::save_draft(&self.cfg, self.auto_restore) {
            Ok(()) => { self.draft_pending = false; self.draft_pending_since = None; }
            Err(e) => self.status = crate::i18n::trf("err.draft", &[&format!("{:#}", e)]),
        }
    }

    fn import_template(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_title(crate::i18n::tr("tpl.import_title")).add_filter("Template", &["json"]).pick_file() else { return; };
        match usertpl::import(&p) {
            Ok(_) => { self.user_tpls = usertpl::list(); self.status = crate::i18n::tr("tpl.imported").into(); }
            Err(e) => self.last_err = Some(e.to_string()),
        }
    }

    fn new_custom_canvas(&mut self) {
        self.cfg.apply_template(Template::CustomCanvas);
        if self.cfg.custom_blocks.is_empty() { self.cfg.custom_blocks = crate::config::default_custom_blocks(); }
        self.tab = SettingsTab::Layout;
        self.invalidate();
        self.status = crate::i18n::tr("canvas.active").into();
    }
}

impl eframe::App for CalendarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // SVG/PNG trascinati sulla finestra diventano clipart del canvas
        if self.cfg.calendar.template == Template::CustomCanvas {
            let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
            for p in dropped {
                let source = p.display().to_string();
                let image = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg") || e.eq_ignore_ascii_case("png"));
                if image && clipart::rasterize(&source, 32, 32).is_some() { self.add_clipart(source); }
            }
        }
        self.ui_scale = clamp_safe(self.ui_scale, 0.75, 2.0);
        ctx.set_pixels_per_point(self.ui_scale);
        self.egui_ctx = ctx.clone();
        self.poll_print();
        self.apply_ui_to_cfg();
        let sig = serde_json::to_string(&self.cfg).unwrap_or_default();
        if sig != self.cfg_sig || !self.tpl_thumbs.is_ready() {
            self.tpl_thumbs.set_source(&self.cfg);
        }
        if sig != self.cfg_sig {
            self.cfg_sig = sig;
            self.invalidate();
            self.draft_pending = true;
            self.draft_pending_since = Some(Instant::now());
        }
        let busy = ctx.input(|i| i.pointer.any_down());
        self.history.observe(&self.cfg_sig, busy, Instant::now());
        if self.history.can_undo(&self.cfg_sig) { ctx.request_repaint_after(Duration::from_millis(450)); }
        self.edit_shortcuts(ctx);
        if self.draft_pending && self.draft_pending_since.map(|t| t.elapsed() >= Duration::from_millis(900)).unwrap_or(false) { self.save_draft(); }
        self.handle_close(ctx);
        let (save, save_as, open, print) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (cmd && !i.modifiers.shift && i.key_pressed(egui::Key::S),
             cmd && i.modifiers.shift && i.key_pressed(egui::Key::S),
             cmd && i.key_pressed(egui::Key::O),
             cmd && i.key_pressed(egui::Key::P))
        });
        let (save, save_as, open, print) = if self.show_quit { (false, false, false, false) } else { (save, save_as, open, print) };
        if save { self.save_project(false); }
        if save_as { self.save_project(true); }
        if open { self.open_project(); }
        if print { self.open_print_dialog(); }
        if self.show_wizard && ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.close_wizard(); }
        if self.show_print && ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.show_print = false; }
        if self.dirty && self.dirty_since.is_none() { self.dirty_since = Some(Instant::now()); }
        if self.dirty { ctx.request_repaint_after(Duration::from_millis(60)); }
        if self.dirty && self.dirty_since.map(|t| t.elapsed() >= Duration::from_millis(140)).unwrap_or(false) { self.render_preview(ctx); }

        // ---- TOP: menu bar + info compatta ----
        egui::TopBottomPanel::top("actions").frame(bar_frame(self.dark)).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.label(format!("📅 {APP_NAME}"));
                ui.menu_button(crate::i18n::tr("menu.file"), |ui| {
                    if ui.button(crate::i18n::tr("menu.file.wizard")).clicked() { self.open_wizard(); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.new")).clicked() { self.new_document(); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.open")).clicked() { self.open_project(); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.save")).clicked() { self.save_project(false); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.save_as")).clicked() { self.save_project(true); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.draft")).clicked() { self.open_draft(); ui.close_menu(); }
                    ui.separator();
                    if ui.button(crate::i18n::tr("menu.file.save_tpl")).clicked() { self.show_save_tpl = true; ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.my_tpl")).clicked() { self.open_my_templates(); ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.file.import_tpl")).clicked() { self.import_template(); ui.close_menu(); }
                    ui.separator();
                    ui.menu_button(crate::i18n::tr("menu.file.paths"), |ui| {
                        for m in PhotoMode::all() {
                            if ui.selectable_value(&mut self.photo_mode, m, m.label()).clicked() { ui.close_menu(); }
                        }
                    });
                    ui.separator();
                    if ui.button(crate::i18n::tr("menu.file.quit")).clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); ui.close_menu(); }
                });
                ui.menu_button(crate::i18n::tr("menu.edit"), |ui| {
                    self.edit_menu(ui);
                    ui.separator();
                    if ui.button(crate::i18n::tr("menu.edit.template")).clicked() { self.tab = SettingsTab::Main; ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.edit.photo")).clicked() { self.tab = SettingsTab::Photo; ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.edit.text")).clicked() { self.tab = SettingsTab::Text; ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.edit.holidays")).clicked() { self.tab = SettingsTab::Main; ui.close_menu(); }
                    ui.separator();
                    if ui.button(crate::i18n::tr("menu.edit.new_canvas")).clicked() { self.new_custom_canvas(); ui.close_menu(); }
                });
                ui.menu_button(crate::i18n::tr("menu.export"), |ui| {
                    if ui.button("🖼 JPG 300 DPI").clicked() { self.export_jpg(); ui.close_menu(); }
                    if ui.button("📄 PDF").clicked() { self.export_pdf(); ui.close_menu(); }
                    ui.separator();
                    if ui.button(crate::i18n::tr("menu.print")).clicked() { self.open_print_dialog(); ui.close_menu(); }
                });
                ui.menu_button(format!("🌐 {}", crate::i18n::current().name()), |ui| self.language_ui(ui)).response.on_hover_text(crate::i18n::tr("lang.ui"));
                ui.menu_button(crate::i18n::tr("menu.view"), |ui| {
                    ui.horizontal(|ui| {
                        ui.label("UI");
                        ui.add(egui::DragValue::new(&mut self.ui_scale).clamp_range(0.75..=2.0).speed(0.05));
                    });
                    if ui.checkbox(&mut self.dark, crate::i18n::tr("menu.view.dark")).changed() {
                        theme::apply(ui.ctx(), self.dark);
                        if let Err(e) = theme::save(self.dark) { self.status = crate::i18n::trf("err.theme", &[&format!("{:#}", e)]); }
                    }
                    if ui.checkbox(&mut self.auto_restore, crate::i18n::tr("menu.view.restore")).changed() { self.save_draft(); }
                });
                ui.menu_button("?", |ui| {
                    if ui.button(crate::i18n::tr("menu.about")).clicked() { self.show_about = true; ui.close_menu(); }
                    if ui.button(crate::i18n::tr("menu.shortcuts")).clicked() { self.show_shortcuts = true; ui.close_menu(); }
                });
                ui.separator();
                let total = self.page_count();
                let info = format!("{}/{} · {}×{}", (self.page_index + 1).min(total), total, self.preview_size[0], self.preview_size[1]);
                ui.allocate_ui_with_layout(
                    egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if let Some(err) = &self.last_err {
                            let is_info = err.starts_with("ℹ ");
                            let (icon, color) = if is_info { ("ℹ info", theme::of(ui).ok) } else { (crate::i18n::tr("status.error_badge"), theme::of(ui).err) };
                            ui.add(egui::Label::new(egui::RichText::new(format!("{icon}: {err}")).color(color)).truncate(true)).on_hover_text(err);
                        } else {
                            ui.label(info).on_hover_text(&self.status);
                        }
                    },
                );
            });
        });

        // ---- TOP: barra strumenti rapida ----
        egui::TopBottomPanel::top("quicktools").frame(bar_frame(self.dark)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                let total = self.page_count();
                if ui.add_enabled(self.page_index > 0, egui::Button::new("◀")).clicked() { self.page_index -= 1; self.fit_requested = true; self.render_soon(); }
                ui.label(crate::i18n::trf("nav.page_of", &[&((self.page_index + 1).min(total)), &(total)]));
                if ui.add_enabled(self.page_index + 1 < total, egui::Button::new("▶")).clicked() { self.page_index += 1; self.fit_requested = true; self.render_soon(); }
                ui.separator();
                if ui.button("−").on_hover_text(crate::i18n::tr("nav.zoom_out")).clicked() { self.zoom = clamp_safe(self.zoom / 1.15, 0.25, 3.0); }
                if ui.button(format!("{}%", (self.zoom * 100.0).round() as i32)).clicked() { self.zoom = 1.0; self.pan = egui::Vec2::ZERO; }
                if ui.button("+").on_hover_text(crate::i18n::tr("nav.zoom_in")).clicked() { self.zoom = clamp_safe(self.zoom * 1.15, 0.25, 3.0); }
                if ui.button(crate::i18n::tr("nav.fit")).clicked() { self.fit_requested = true; self.pan = egui::Vec2::ZERO; }
                if ui.button("100%").clicked() { self.fit_requested = false; self.zoom = 1.0; self.pan = egui::Vec2::ZERO; }
                ui.separator();
                ui.label(crate::i18n::tr("nav.hint"));
            });
        });

        // ---- SINISTRA: filtri template + filmstrip pagine ----
        egui::SidePanel::left("pages")
            .frame(side_frame(self.dark))
            .resizable(true)
            .default_width(200.0)
            .width_range(160.0..=320.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let w = ui.available_width();
                if ui.add_sized([w, 32.0], egui::Button::new(crate::i18n::tr("side.change_tpl"))).on_hover_text(crate::i18n::tr("side.change_tpl.tip")).clicked() { self.open_template_picker(); }
                if ui.add_sized([w, 32.0], egui::Button::new(crate::i18n::tr("side.my_tpl"))).on_hover_text(crate::i18n::tr("side.my_tpl.tip")).clicked() { self.open_my_templates(); }
                ui.separator();
                ui.heading(crate::i18n::tr("side.pages"));
                let total = self.page_count();
                let mut clicked = None;
                egui::ScrollArea::vertical().id_source("page_scroll").auto_shrink([false, false]).show_rows(ui, 136.0, total as usize, |ui, range| {
                    for i in range {
                        let i = i as u32;
                        self.thumb(ctx, i); // lazy: solo le righe visibili
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(108.0, 136.0), egui::Sense::click());
                        let sel = i == self.page_index;
                        let p = theme::of(ui);
                        let bg = if sel { p.sel_bg } else { p.card };
                        ui.painter().rect_filled(rect, 6.0, bg);
                        let boxr = egui::Rect::from_min_max(rect.min + egui::vec2(6.0, 6.0), egui::pos2(rect.max.x - 6.0, rect.max.y - 24.0));
                        let inner = match self.thumbs.get(&i) {
                            Some(tex) => {
                                let sz = tex.size_vec2();
                                let sc = (boxr.width() / sz.x.max(1.0)).min(boxr.height() / sz.y.max(1.0));
                                let r = egui::Rect::from_center_size(boxr.center(), sz * sc);
                                ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                                r
                            }
                            None => { ui.painter().rect_filled(boxr, 2.0, p.placeholder); boxr }
                        };
                        let stroke = if sel { egui::Stroke::new(2.0_f32, p.accent) } else { egui::Stroke::new(1.0_f32, p.border) };
                        ui.painter().rect_stroke(inner, 2.0, stroke);
                        ui.painter().text(
                            egui::pos2(rect.center().x, rect.max.y - 11.0),
                            egui::Align2::CENTER_CENTER,
                            crate::i18n::trf("side.page", &[&(i + 1)]),
                            egui::FontId::proportional(12.0),
                            if sel { p.text } else { p.muted },
                        );
                        if resp.clicked() { clicked = Some(i); }
                    }
                });
                if let Some(p) = clicked { self.page_index = p; self.fit_requested = true; self.render_soon(); }
            });

        // ---- DESTRA: pannello impostazioni a tab ----
        let tab = self.tab;
        let max_w = (ctx.screen_rect().width() * 0.38).max(300.0);
        egui::SidePanel::right("settings")
            .frame(side_frame(self.dark))
            .resizable(true)
            .default_width(320.0_f32.min(max_w))
            .width_range(280.0_f32.min(max_w)..=max_w)
            .show(ctx, |ui| {
                ui.style_mut().wrap = Some(true);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                ui.spacing_mut().slider_width = clamp_safe(ui.available_width() * 0.45, 70.0, 180.0);
                ui.horizontal_wrapped(|ui| {
                    for t in [SettingsTab::Main, SettingsTab::Text, SettingsTab::Photo, SettingsTab::Background, SettingsTab::Layout] {
                        let _ = ui.selectable_value(&mut self.tab, t, t.label());
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                if tab == SettingsTab::Main {
                    if toggle::available(&self.cfg) {
                        let text = match self.period_snapshot.as_ref().filter(|s| s.is_valid(&self.cfg)) {
                            Some(s) => crate::i18n::trf("main.back_to", &[&(s.prev_label())]),
                            None if self.cfg.calendar.template.is_annual() || self.cfg.canvas_is_annual() => crate::i18n::tr("main.to_monthly").into(),
                            None => crate::i18n::tr("main.to_annual").into(),
                        };
                        if ui.button(text).clicked() { self.toggle_period(); }
                        ui.separator();
                    }
                    section(ui, crate::i18n::tr("main.style"), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for p in StylePreset::all() {
                                if ui.button(p.label()).clicked() {
                                    p.apply(&mut self.cfg.style);
                                    self.sync_colors();
                                    self.invalidate();
                                }
                            }
                        });
                        ui.label(egui::RichText::new(crate::i18n::tr("main.style_hint")).small().weak());
                        ui.checkbox(&mut self.cfg.style.bold_titles, crate::i18n::tr("main.bold_titles"));
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("main.title_preset"));
                            egui::ComboBox::from_id_source("title_preset").selected_text(self.cfg.style.title_preset.label()).show_ui(ui, |ui| {
                                for p in crate::config::TextStylePreset::all() {
                                    if ui.selectable_label(self.cfg.style.title_preset == p, p.label()).clicked() { self.cfg.style.title_preset = p; self.invalidate(); }
                                }
                            });
                        });
                        ui.horizontal(|ui| { ui.label(crate::i18n::tr("main.title_color")); ui.color_edit_button_srgb(&mut self.clr_title_preset); });
                        ui.checkbox(&mut self.cfg.style.shadows, crate::i18n::tr("main.shadows"));
                        ui.checkbox(&mut self.cfg.style.full_bleed, crate::i18n::tr("main.full_photo"));
                        field(ui, crate::i18n::tr("main.corners"), |ui| { ui.add(egui::Slider::new(&mut self.cfg.style.corner_mm, 0.0..=8.0)); });
                        field(ui, crate::i18n::tr("main.photo_frame"), |ui| { ui.add(egui::Slider::new(&mut self.cfg.style.frame_mm, 0.0..=5.0)); });
                    });
                    section(ui, crate::i18n::tr("main.year_months"), |ui| {
                        field(ui, crate::i18n::tr("main.year"), |ui| { ui.add(egui::DragValue::new(&mut self.cfg.calendar.year).clamp_range(1900..=2200)); });
                        field(ui, crate::i18n::tr("main.start_month"), |ui| { ui.add(egui::DragValue::new(&mut self.cfg.calendar.start_month).clamp_range(1..=12)); });
                        let before = self.cfg.calendar.months;
                        let mut changed = false;
                        field(ui, crate::i18n::tr("main.n_months"), |ui| { changed = ui.add(egui::DragValue::new(&mut self.cfg.calendar.months).clamp_range(1..=24)).changed(); });
                        if changed && self.cfg.calendar.template == Template::CustomCanvas {
                            let now = self.cfg.calendar.months;
                            let was = self.cfg.canvas_is_annual();
                            if now == 1 && !was {
                                self.cfg.calendar.months = before;
                                self.page_index = self.cfg.set_canvas_annual(true, self.page_index);
                                self.after_canvas_period();
                            } else if now > 1 && was {
                                self.page_index = self.cfg.set_canvas_annual(false, self.page_index);
                                self.cfg.calendar.months = now;
                                self.after_canvas_period();
                            }
                        }
                        ui.label(crate::i18n::tr("main.annual_pos"));
                        ui.horizontal_wrapped(|ui| {
                            for a in AnnualMonths::all() {
                                if ui.selectable_value(&mut self.cfg.calendar.annual_months, a, a.label()).changed() {
                                    self.cfg.relayout_canvas();
                                    self.sel_block = None;
                                    if self.cfg.calendar.template == Template::CustomCanvas && !self.cfg.canvas_is_annual() {
                                        self.status = crate::i18n::tr("main.pos_saved").into();
                                    }
                                    self.invalidate();
                                }
                            }
                        });
                    });
                    section(ui, crate::i18n::tr("main.lang_week"), |ui| {
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("main.cal_lang"));
                            egui::ComboBox::from_id_source("lang").selected_text(lang_label(&self.cfg.locale.primary)).show_ui(ui, |ui| {
                                for (code, label) in [("it", "Italiano"), ("en", "English")] {
                                    if ui.selectable_label(self.cfg.locale.primary == code, label).clicked() { self.cfg.locale.primary = code.into(); self.invalidate(); }
                                }
                            });
                        });
                        let mut sec = self.cfg.locale.secondary.clone().unwrap_or_default();
                        field(ui, crate::i18n::tr("main.second_lang"), |ui| {
                            let w = (ui.available_width() - 8.0).max(80.0);
                            if ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut sec).clip_text(true)).changed() {
                                self.cfg.locale.secondary = if sec.trim().is_empty() { None } else { Some(sec.trim().to_string()) };
                                self.invalidate();
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("main.first_day"));
                            egui::ComboBox::from_id_source("weekstart").selected_text(weekday_label(self.cfg.calendar.week_start)).show_ui(ui, |ui| {
                                for wd in [Weekday::Monday, Weekday::Sunday] {
                                    if ui.selectable_label(self.cfg.calendar.week_start == wd, weekday_label(wd)).clicked() { self.cfg.calendar.week_start = wd; self.invalidate(); }
                                }
                            });
                        });
                    });
                    section(ui, crate::i18n::tr("main.holidays"), |ui| {
                        if ui.checkbox(&mut self.cfg.calendar.highlight_weekends, crate::i18n::tr("main.hl_weekend")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.calendar.highlight_holidays, crate::i18n::tr("main.hl_holidays")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.calendar.show_holiday_names, crate::i18n::tr("main.holiday_names")).changed() { self.invalidate(); }
                        ui.label(crate::i18n::tr("main.holiday_format"));
                        if ui.add(egui::TextEdit::multiline(&mut self.custom_holidays_text).desired_rows(4)).changed() { self.invalidate(); }
                    });
                }

                if tab == SettingsTab::Text {
                    if ui.add_sized([ui.available_width(), 32.0], egui::Button::new(crate::i18n::tr("text.add_box"))).on_hover_text(crate::i18n::tr("text.add_box.tip")).clicked() { self.add_text_box(); }
                    section(ui, crate::i18n::tr("text.blocks"), |ui| self.text_blocks_ui(ui));
                    section(ui, crate::i18n::tr("text.colors"), |ui| {
                        let rows = [
                            (crate::i18n::tr("color.title"), &mut self.clr_title), (crate::i18n::tr("color.weekdays"), &mut self.clr_header),
                            (crate::i18n::tr("color.numbers"), &mut self.clr_text), (crate::i18n::tr("color.saturday"), &mut self.clr_sat),
                            (crate::i18n::tr("color.sunday"), &mut self.clr_sun), (crate::i18n::tr("color.holiday"), &mut self.clr_holiday),
                            (crate::i18n::tr("color.grid"), &mut self.clr_grid),
                            (crate::i18n::tr("color.badge"), &mut self.clr_banner), (crate::i18n::tr("color.badge2"), &mut self.clr_banner_to),
                            (crate::i18n::tr("color.badge_text"), &mut self.clr_banner_text), (crate::i18n::tr("color.day_bg"), &mut self.clr_header_bg),
                        ];
                        let changed = color_grid(ui, rows);
                        if changed { self.invalidate(); }
                        if ui.checkbox(&mut self.banner_gradient, crate::i18n::tr("text.badge_gradient")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.calendar.show_adjacent_months, crate::i18n::tr("text.mini_months")).changed() { self.invalidate(); }
                    });
                }

                if tab == SettingsTab::Photo {
                    section(ui, crate::i18n::tr("photo.style"), |ui| self.photo_style_ui(ui));
                    section(ui, crate::i18n::tr("photo.page"), |ui| {
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 86.0).max(80.0);
                            ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut self.photo_path).clip_text(true));
                            if ui.button(crate::i18n::tr("photo.browse")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::tr("common.images"), &["jpg","jpeg","png","webp"]).pick_file() {
                                    self.photo_path = path.display().to_string(); self.invalidate();
                                }
                            }
                        });
                        if ui.button(crate::i18n::tr("photo.remove")).clicked() { self.photo_path.clear(); self.cfg.photo.per_month.clear(); self.invalidate(); }
                        ui.horizontal(|ui| {
                            ui.label("Fit");
                            egui::ComboBox::from_id_source("fit").selected_text(match self.cfg.photo.fit { PhotoFit::Cover => "Cover", PhotoFit::Contain => "Contain" }).show_ui(ui, |ui| {
                                if ui.selectable_label(self.cfg.photo.fit == PhotoFit::Cover, "Cover").clicked() { self.cfg.photo.fit = PhotoFit::Cover; self.invalidate(); }
                                if ui.selectable_label(self.cfg.photo.fit == PhotoFit::Contain, "Contain").clicked() { self.cfg.photo.fit = PhotoFit::Contain; self.invalidate(); }
                            });
                        });
                        ui.label(crate::i18n::tr("photo.click_slot"));
                    });
                    if !matches!(self.cfg.calendar.template, Template::OminoLogo | Template::Mensile2ColPromo | Template::MensileGrigliaMiniLaterali | Template::MensileSxNoteMini | Template::MensileAlmanacco3Col) {
                        ui.small(crate::i18n::tr("photo.logo_hint"));
                    } else { section(ui, "Logo", |ui| {
                        ui.horizontal(|ui| {
                            let w = (ui.available_width() - 160.0).max(80.0);
                            ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut self.logo_path).clip_text(true));
                            if ui.button(crate::i18n::tr("photo.browse")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::tr("common.images"), &["jpg","jpeg","png","webp"]).pick_file() {
                                    self.logo_path = path.display().to_string(); self.invalidate();
                                }
                            }
                            if ui.add_enabled(!self.logo_path.is_empty(), egui::Button::new(crate::i18n::tr("common.remove"))).clicked() { self.logo_path.clear(); self.invalidate(); }
                        });
                    }); }
                    section(ui, crate::i18n::tr("photo.date_cells"), |ui| {
                        ui.label(crate::i18n::tr("photo.date_hint"));
                        ui.horizontal(|ui| {
                            ui.add_sized([100.0, 28.0], egui::TextEdit::singleline(&mut self.cell_date));
                            ui.add_sized([140.0, 28.0], egui::TextEdit::singleline(&mut self.cell_text).hint_text("testo"));
                            ui.add_sized([110.0, 28.0], egui::TextEdit::singleline(&mut self.cell_photo).hint_text("foto"));
                            if ui.button(crate::i18n::tr("photo.browse")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter(crate::i18n::tr("common.images"), &["jpg","jpeg","png","webp"]).pick_file() {
                                    self.cell_photo = path.display().to_string();
                                }
                            }
                        });
                        if ui.button(crate::i18n::tr("photo.cell_add")).clicked() {
                            match chrono::NaiveDate::parse_from_str(self.cell_date.trim(), "%Y-%m-%d") {
                                Ok(d) => {
                                    let photo = { let p = self.cell_photo.trim(); if p.is_empty() { None } else { Some(std::path::PathBuf::from(p)) } };
                                    let text = { let t = self.cell_text.trim(); if t.is_empty() { None } else { Some(t.to_string()) } };
                                    self.cfg.photo.per_date.insert(d, crate::config::DateCell { photo, text });
                                    self.last_err = None; self.invalidate();
                                }
                                Err(e) => { self.last_err = Some(crate::i18n::trf("photo.bad_date", &[&(e)])); }
                            }
                        }
                        let keys: Vec<_> = self.cfg.photo.per_date.keys().copied().collect();
                        for d in keys.iter().take(30) {
                            let desc = self.cfg.photo.per_date.get(d).map(|c| format!("{} · {} {}", d, c.text.as_deref().unwrap_or(""), c.photo.as_ref().map(|p| p.display().to_string()).unwrap_or_default())).unwrap_or_default();
                            ui.horizontal(|ui| {
                                ui.label(desc);
                                if ui.button("×").on_hover_text(crate::i18n::tr("photo.cell_remove")).clicked() { self.cfg.photo.per_date.remove(d); self.invalidate(); }
                            });
                        }
                    });
                    section(ui, crate::i18n::tr("photo.slot_pos"), |ui| {
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_source("slot_preset").selected_text(self.cfg.photo_slot.preset.label()).show_ui(ui, |ui| {
                                for p in PhotoSlotPreset::all() {
                                    if ui.selectable_label(self.cfg.photo_slot.preset == p, p.label()).clicked() { self.cfg.photo_slot.preset = p; self.invalidate(); }
                                }
                            });
                        });
                        if self.cfg.photo_slot.preset == PhotoSlotPreset::Custom {
                            let mut changed = false;
                            field4(ui, &mut self.cfg.photo_slot.x, &mut self.cfg.photo_slot.y, &mut self.cfg.photo_slot.w, &mut self.cfg.photo_slot.h, &mut changed);
                            if changed { self.invalidate(); }
                        }
                    });
                }

                if tab == SettingsTab::Layout {
                    // override moduli indicizzati per mese, non per pagina fisica
                    let mod_page = self.page_index.min(self.page_count().saturating_sub(1)) / self.cfg.pages_per_month();
                    let has_override = self.cfg.page_modules.contains_key(&mod_page);
                    section(ui, &crate::i18n::trf("mod.title", &[&(mod_page + 1)]), |ui| {
                        ui.small(crate::i18n::tr("mod.hint"));
                        let mut override_on = has_override;
                        if ui.checkbox(&mut override_on, crate::i18n::tr("mod.override")).changed() {
                            if override_on {
                                let m = self.cfg.modules_for_page(mod_page);
                                self.cfg.page_modules.insert(mod_page, m);
                            } else {
                                self.cfg.page_modules.remove(&mod_page);
                            }
                            self.invalidate();
                        }
                        let mut flags = self.cfg.modules_for_page(mod_page);
                        let mut changed = false;
                        changed |= ui.checkbox(&mut flags.namedays, crate::i18n::tr("mod.saints")).changed();
                        changed |= ui.checkbox(&mut flags.moon_sun, crate::i18n::tr("mod.moon")).changed();
                        changed |= ui.checkbox(&mut flags.mini_months, crate::i18n::tr("mod.mini")).changed();
                        changed |= ui.checkbox(&mut flags.week_numbers, crate::i18n::tr("mod.weeks")).changed();
                        changed |= ui.checkbox(&mut flags.promo_band, crate::i18n::tr("mod.promo")).changed();
                        changed |= ui.checkbox(&mut flags.notes_box, crate::i18n::tr("mod.notes")).changed();
                        changed |= ui.checkbox(&mut flags.almanac_blocks, crate::i18n::tr("mod.almanac")).changed();
                        if changed {
                            if let Some(slot) = self.cfg.page_modules.get_mut(&mod_page) {
                                *slot = flags;
                            } else {
                                self.cfg.modules = flags;
                            }
                            self.invalidate();
                        }
                        if self.cfg.page_modules.contains_key(&mod_page)
                            && ui.button(crate::i18n::tr("mod.reset")).clicked()
                        {
                            self.cfg.page_modules.remove(&mod_page);
                            self.invalidate();
                        }
                    });
                    section(ui, crate::i18n::tr("opts.title"), |ui| {
                        if ui.add(egui::TextEdit::singleline(&mut self.cfg.template_opts.promo_text).hint_text(crate::i18n::tr("opts.promo"))).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.template_opts.almanacco_segno, crate::i18n::tr("opts.sign")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.template_opts.almanacco_testo, crate::i18n::tr("opts.text")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.template_opts.almanacco_note, crate::i18n::tr("opts.notes")).changed() { self.invalidate(); }
                        if ui.checkbox(&mut self.cfg.template_opts.almanacco_orto, crate::i18n::tr("opts.garden")).changed() { self.invalidate(); }
                    });
                    section(ui, "CustomCanvas", |ui| {
                        ui.label(crate::i18n::tr("layout.canvas_hint"));
                        ui.checkbox(&mut self.snap_grid, crate::i18n::tr("layout.snap"));
                        ui.add(egui::Slider::new(&mut self.snap_n, 4.0..=64.0).text("divisioni"));
                    });
                    if self.cfg.calendar.template == Template::CustomCanvas {
                        section(ui, "Clipart", |ui| self.clipart_ui(ui));
                        section(ui, crate::i18n::tr("layout.shapes"), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(crate::i18n::tr("layout.rect")).clicked() { self.add_shape(0.3, 0.2, 0.0); }
                                if ui.button(crate::i18n::tr("layout.pill")).clicked() {
                                    let r = self.cfg.page.height_mm * 0.04;
                                    self.add_shape(0.4, 0.08, r);
                                }
                                if ui.button(crate::i18n::tr("layout.line")).clicked() { self.add_shape(0.6, 0.006, 0.0); }
                            });
                        });
                    }
                    section(ui, crate::i18n::tr("layout.blocks"), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(crate::i18n::tr("text.add_box")).on_hover_text(crate::i18n::tr("layout.add_text.tip")).clicked() { self.add_text_box(); }
                            if ui.button(crate::i18n::tr("layout.add_block")).clicked() {
                                let id = textblocks::unique_id(&self.cfg.custom_blocks, "b");
                                self.cfg.custom_blocks.push(crate::config::Block { id, kind: crate::config::BlockKind::Text, rect_norm: crate::config::RectNorm{x:0.1,y:0.1,w:0.3,h:0.1}, z: (self.cfg.custom_blocks.len() as i32)+1, month: None, month_offset: 0, year_offset: 0, style: crate::config::BlockStyle{ text:crate::i18n::tr("tab.text").into(), ..Default::default() } });
                                self.sel_block = Some(self.cfg.custom_blocks.len()-1); self.invalidate();
                            }
                            let has_sel = self.sel_block.is_some();
                            if ui.add_enabled(has_sel, egui::Button::new(crate::i18n::tr("menu.edit.copy"))).clicked() { self.copy_sel_block(); }
                            if ui.add_enabled(self.clipboard_block.is_some(), egui::Button::new(crate::i18n::tr("menu.edit.paste"))).clicked() { self.paste_block(); }
                            if ui.add_enabled(has_sel, egui::Button::new(crate::i18n::tr("menu.edit.duplicate"))).clicked() { self.duplicate_sel_block(); }
                        });
                        ui.checkbox(&mut self.keep_month_on_paste, crate::i18n::tr("layout.keep_month"));
                        ui.small(crate::i18n::tr("layout.keys"));
                        let mut del=None; let mut dup=None;
                        for i in 0..self.cfg.custom_blocks.len() {
                            let sel = self.sel_block==Some(i);
                            let b = &self.cfg.custom_blocks[i];
                            let mlabel = b.month.map(|m| format!("m{}", m)).unwrap_or_else(|| "Auto".into());
                            let label = format!("{} [{:?}] z{} {}{:+}", b.id, b.kind, b.z, mlabel, b.month_offset);
                            ui.horizontal(|ui| {
                                if ui.selectable_label(sel, label).clicked(){ self.sel_block=Some(i); }
                                if ui.small_button("📋").on_hover_text(crate::i18n::tr("block.dup.tip")).clicked(){ dup=Some(i); }
                                if ui.small_button("🗑").on_hover_text(crate::i18n::tr("block.del.tip")).clicked(){ del=Some(i); }
                            });
                        }
                        if let Some(i)=dup { self.duplicate_block_at(i); }
                        if let Some(i)=del { if i < self.cfg.custom_blocks.len(){ self.cfg.custom_blocks.remove(i); self.sel_block=None; self.invalidate(); } }
                    });
                    if let Some(si) = self.sel_block {
                        if si < self.cfg.custom_blocks.len() {
                            let mut changed=false; let mut split=false;
                            let dim = { let (y,m)=self.current_page_ym(); let (by,bm)=render::monthly::block_month_year(y,m,&self.cfg.custom_blocks[si]); crate::calendar::days_in_month(by,bm) };
                            section(ui, crate::i18n::tr("block.props"), |ui| {
                                let b=&mut self.cfg.custom_blocks[si];
                                ui.horizontal(|ui|{ ui.label("id"); changed|=ui.text_edit_singleline(&mut b.id).changed(); });
                                egui::ComboBox::from_id_source("bkind").selected_text(format!("{:?}",b.kind)).show_ui(ui, |ui|{
                                    for k in [crate::config::BlockKind::Photo,crate::config::BlockKind::MonthGrid,crate::config::BlockKind::MiniMonth,crate::config::BlockKind::Text,crate::config::BlockKind::Notes,crate::config::BlockKind::Shape,crate::config::BlockKind::Clipart] {
                                        if ui.selectable_label(b.kind==k, format!("{:?}",k)).clicked(){ b.kind=k; changed=true; }
                                    }
                                });
                                ui.horizontal(|ui|{ ui.label("z"); changed|=ui.add(egui::DragValue::new(&mut b.z).speed(1)).changed(); if ui.button("⬆").on_hover_text(crate::i18n::tr("block.forward_z")).clicked(){ b.z+=1; changed=true;} if ui.button("⬇").on_hover_text(crate::i18n::tr("block.back_z")).clicked(){ b.z-=1; changed=true;} });
                                ui.horizontal(|ui|{
                                    ui.label(crate::i18n::tr("block.month"));
                                    let mut sel: i32 = b.month.map(|m| m as i32).unwrap_or(0); // 0=Auto
                                    let prev = sel;
                                    egui::ComboBox::from_id_source("bmonth").selected_text(if sel==0 { crate::i18n::tr("block.inherit").to_string() } else { format!("{:02}", sel) }).show_ui(ui, |ui|{
                                        ui.selectable_value(&mut sel, 0, crate::i18n::tr("block.inherit"));
                                        for m in 1..=12 { ui.selectable_value(&mut sel, m, format!("{:02}", m)); }
                                    });
                                    if sel != prev { b.month = if sel==0 { None } else { Some(sel as u8) }; changed=true; }
                                    ui.label("offset");
                                    changed|=ui.add(egui::DragValue::new(&mut b.month_offset).speed(1).clamp_range(-24..=24)).changed();
                                    ui.label("anno"); changed|=ui.add(egui::DragValue::new(&mut b.year_offset).speed(1).clamp_range(-20..=20)).changed();
                                });
                                ui.small(crate::i18n::tr("block.offset_hint"));
                                ui.horizontal(|ui|{ ui.label("x"); changed|=ui.add(egui::DragValue::new(&mut b.rect_norm.x).clamp_range(0.0..=1.0).speed(0.01)).changed(); ui.label("y"); changed|=ui.add(egui::DragValue::new(&mut b.rect_norm.y).clamp_range(0.0..=1.0).speed(0.01)).changed(); });
                                ui.horizontal(|ui|{ ui.label("w"); changed|=ui.add(egui::DragValue::new(&mut b.rect_norm.w).clamp_range(0.01..=1.0).speed(0.01)).changed(); ui.label("h"); changed|=ui.add(egui::DragValue::new(&mut b.rect_norm.h).clamp_range(0.01..=1.0).speed(0.01)).changed(); });
                                ui.horizontal(|ui|{ ui.label("round"); changed|=ui.add(egui::DragValue::new(&mut b.style.rounded).clamp_range(0.0..=20.0).speed(0.1)).changed(); ui.label("bordo"); changed|=ui.add(egui::DragValue::new(&mut b.style.border).clamp_range(0.0..=10.0).speed(0.1)).changed(); });

                                if matches!(b.kind, crate::config::BlockKind::Text) {
                                    ui.horizontal(|ui|{
                                        ui.label("testo");
                                        let resp = ui.text_edit_singleline(&mut b.style.text);
                                        if self.inline_fresh && self.inline_edit == Some(si) {
                                            resp.request_focus();
                                            self.inline_fresh = false;
                                        }
                                        changed |= resp.changed();
                                    });
                                    ui.horizontal(|ui|{
                                        ui.label("stile");
                                        egui::ComboBox::from_id_source("tstyle").selected_text(format!("{:?}", b.style.text_style)).show_ui(ui, |ui|{
                                            for s in [crate::config::TextStyleKind::Normal,crate::config::TextStyleKind::Bold,crate::config::TextStyleKind::Italic,crate::config::TextStyleKind::Pill,crate::config::TextStyleKind::Banner,crate::config::TextStyleKind::Ribbon] {
                                                if ui.selectable_label(b.style.text_style==s, format!("{:?}",s)).clicked(){ b.style.text_style=s; changed=true; }
                                            }
                                        });
                                        ui.label("align");
                                        egui::ComboBox::from_id_source("talign").selected_text(format!("{:?}", b.style.align)).show_ui(ui, |ui|{
                                            for a in [crate::config::TextAlign::Left,crate::config::TextAlign::Center,crate::config::TextAlign::Right] {
                                                if ui.selectable_label(b.style.align==a, format!("{:?}",a)).clicked(){ b.style.align=a; changed=true; }
                                            }
                                        });
                                    });
                                    ui.horizontal(|ui|{
                                        ui.label("preset");
                                        egui::ComboBox::from_id_source("tpreset").selected_text(b.style.text_preset.label()).show_ui(ui, |ui|{
                                            for p in crate::config::TextStylePreset::all() {
                                                if ui.selectable_label(b.style.text_preset==p, p.label()).clicked(){ b.style.text_preset=p; changed=true; }
                                            }
                                        });
                                    });
                                    let mut pc = parse_hex(&b.style.text_preset_color);
                                    if ui.color_edit_button_srgb(&mut pc).changed() { b.style.text_preset_color = hex_from_rgb(pc); changed=true; }
                                    ui.horizontal(|ui|{ ui.label(crate::i18n::tr("block.font_mm")); changed|=ui.add(egui::DragValue::new(&mut b.style.font_size).clamp_range(1.0..=80.0).speed(0.2)).changed(); });
                                } else {
                                    ui.horizontal(|ui|{ ui.label(crate::i18n::tr("block.label")); changed|=ui.text_edit_singleline(&mut b.style.text).changed(); });
                                    ui.horizontal(|ui|{ ui.label(crate::i18n::tr("block.font_mm")); changed|=ui.add(egui::DragValue::new(&mut b.style.font_size).clamp_range(1.0..=40.0).speed(0.2)).changed(); });
                                }

                                if matches!(b.kind, crate::config::BlockKind::MonthGrid | crate::config::BlockKind::MiniMonth) {
                                    ui.horizontal(|ui|{
                                        ui.label("modo");
                                        egui::ComboBox::from_id_source("gmode").selected_text(mode_label(b.style.grid_mode)).show_ui(ui, |ui|{
                                            for m in [crate::config::GridMode::Grid,crate::config::GridMode::VerticalList,crate::config::GridMode::SplitRange] {
                                                if ui.selectable_label(b.style.grid_mode==m, mode_label(m)).clicked(){ b.style.grid_mode=m; changed=true; }
                                            }
                                        });
                                    });
                                    if b.style.grid_mode != crate::config::GridMode::Grid {
                                        ui.horizontal(|ui|{
                                            ui.label(crate::i18n::tr("block.day_start")); changed|=ui.add(egui::DragValue::new(&mut b.style.day_start).clamp_range(1..=dim).speed(1)).changed();
                                            ui.label("fine"); changed|=ui.add(egui::DragValue::new(&mut b.style.day_end).clamp_range(1..=dim).speed(1)).changed();
                                        });
                                        let (s0,e0)=(b.style.day_start.clamp(1,dim), b.style.day_end.clamp(1,dim));
                                        let e1=e0.max(s0);
                                        if (s0,e1)!=(b.style.day_start,b.style.day_end) { b.style.day_start=s0; b.style.day_end=e1; changed=true; }
                                        ui.small(crate::i18n::trf("block.month_days", &[&(dim)]));
                                    }
                                    if matches!(b.kind, crate::config::BlockKind::MonthGrid) && ui.button(crate::i18n::tr("block.split_month")).clicked() { split=true; }
                                }

                                ui.horizontal(|ui|{ ui.label("rot°"); changed|=ui.add(egui::DragValue::new(&mut b.style.rot).clamp_range(-180.0..=180.0).speed(1.0)).changed(); });
                                let mut fill = b.style.fill.clone().unwrap_or_default();
                                ui.horizontal(|ui|{ ui.label(crate::i18n::tr("block.fill")); if ui.text_edit_singleline(&mut fill).changed(){ b.style.fill = if fill.trim().is_empty(){None}else{Some(fill.trim().into())}; changed=true; } });
                            });
                            if split { self.split_month(si); changed = true; }
                            if changed { self.invalidate(); }
                        }
                    }
                    section(ui, crate::i18n::tr("preset.json"), |ui| {
                        ui.horizontal(|ui|{ ui.label("path"); ui.text_edit_singleline(&mut self.preset_path); });
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(crate::i18n::tr("preset.save")).clicked() {
                                let path = if self.preset_path.trim().is_empty() { "custom_layout.json".into() } else { self.preset_path.clone() };
                                match serde_json::to_string_pretty(&self.cfg.custom_blocks) {
                                    Ok(s)=> { match std::fs::write(&path, s){ Ok(_)=>{ self.status=crate::i18n::trf("preset.saved", &[&(path)]); self.preset_path=path; }, Err(e)=> self.last_err=Some(e.to_string()) } }
                                    Err(e)=> self.last_err=Some(e.to_string()),
                                }
                            }
                            if ui.button(crate::i18n::tr("preset.load")).clicked() {
                                let p = if self.preset_path.trim().is_empty() { rfd::FileDialog::new().add_filter("JSON",&["json"]).pick_file().map(|x|x.display().to_string()).unwrap_or_default() } else { self.preset_path.clone() };
                                if !p.is_empty() {
                                    match std::fs::read_to_string(&p).and_then(|s| serde_json::from_str::<Vec<crate::config::Block>>(&s).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData,e))) {
                                        Ok(v)=>{ let texts = self.cfg.custom_blocks.iter().filter(|b| textblocks::is_user_block(b)).cloned().collect(); self.cfg.custom_blocks=v; self.cfg.keep_texts(texts); self.sel_block=None; self.preset_path=p.clone(); self.status=crate::i18n::trf("preset.loaded", &[&(p)]); self.invalidate(); }
                                        Err(e)=> self.last_err=Some(e.to_string()),
                                    }
                                }
                            }
                        });
                    });
                }

                if tab == SettingsTab::Background {
                    section(ui, crate::i18n::tr("bg.title"), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.selectable_value(&mut self.bg_mode, BgMode::Solid, crate::i18n::tr("bg.color")).changed() { self.invalidate(); }
                            if ui.selectable_value(&mut self.bg_mode, BgMode::Gradient, crate::i18n::tr("bg.gradient")).changed() { self.invalidate(); }
                            if ui.selectable_value(&mut self.bg_mode, BgMode::Image, crate::i18n::tr("tab.photo")).changed() { self.cfg.style.panel.enabled = true; self.invalidate(); }
                        });
                        match self.bg_mode {
                            BgMode::Solid => { if ui.color_edit_button_srgb(&mut self.bg_color).changed() { self.invalidate(); } }
                            BgMode::Gradient => {
                                field(ui, crate::i18n::tr("bg.from"), |ui| { ui.color_edit_button_srgb(&mut self.grad_from); });
                                field(ui, "A", |ui| { ui.color_edit_button_srgb(&mut self.grad_to); });
                            }
                            BgMode::Image => {
                                ui.horizontal(|ui| {
                                    let w = (ui.available_width() - 72.0).max(80.0);
                                    ui.add_sized([w, 28.0], egui::TextEdit::singleline(&mut self.bg_path).clip_text(true));
                                    if ui.button(crate::i18n::tr("bg.photo")).clicked() {
                                        if let Some(p) = rfd::FileDialog::new().add_filter(crate::i18n::tr("common.images"), &["jpg","jpeg","png","webp"]).pick_file() { self.bg_path = p.display().to_string(); self.invalidate(); }
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label("Fit");
                                    egui::ComboBox::from_id_source("bg_fit").selected_text(match self.bg_fit { PhotoFit::Cover => "Cover", PhotoFit::Contain => "Contain" }).show_ui(ui, |ui| {
                                        if ui.selectable_label(self.bg_fit == PhotoFit::Cover, "Cover").clicked() { self.bg_fit = PhotoFit::Cover; self.invalidate(); }
                                        if ui.selectable_label(self.bg_fit == PhotoFit::Contain, "Contain").clicked() { self.bg_fit = PhotoFit::Contain; self.invalidate(); }
                                    });
                                });
                                field(ui, crate::i18n::tr("bg.opacity"), |ui| { ui.add(egui::Slider::new(&mut self.bg_opacity, 0.0..=1.0)); });
                                ui.label(crate::i18n::tr("bg.veil"));
                                ui.horizontal(|ui| { ui.color_edit_button_srgb(&mut self.veil_color); ui.add(egui::Slider::new(&mut self.veil_alpha, 0.0..=1.0)); });
                            }
                        }
                    });
                    section(ui, crate::i18n::tr("bg.panel"), |ui| {
                        if ui.checkbox(&mut self.cfg.style.panel.enabled, crate::i18n::tr("bg.panel_alpha")).changed() { self.invalidate(); }
                        ui.horizontal(|ui| { ui.color_edit_button_srgb(&mut self.panel_color); ui.add(egui::Slider::new(&mut self.cfg.style.panel.alpha, 0.0..=1.0)); });
                    });
                    section(ui, crate::i18n::tr("page.format"), |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.selectable_value(&mut self.cfg.page.orientation, Orientation::Portrait, crate::i18n::tr("orient.portrait")).changed() { self.invalidate(); }
                            if ui.selectable_value(&mut self.cfg.page.orientation, Orientation::Landscape, crate::i18n::tr("orient.landscape")).changed() { self.invalidate(); }
                        });
                        field(ui, crate::i18n::tr("page.dpi"), |ui| { ui.add(egui::DragValue::new(&mut self.cfg.page.dpi).clamp_range(72..=600)); });
                        field(ui, crate::i18n::tr("page.width"), |ui| { ui.add(egui::DragValue::new(&mut self.cfg.page.width_mm).clamp_range(50.0..=1200.0)); });
                        field(ui, crate::i18n::tr("page.height"), |ui| { ui.add(egui::DragValue::new(&mut self.cfg.page.height_mm).clamp_range(50.0..=1200.0)); });
                        ui.horizontal(|ui| {
                            ui.label(crate::i18n::tr("page.type"));
                            egui::ComboBox::from_id_source("kind").selected_text(kind_label(self.cfg.calendar.kind)).show_ui(ui, |ui| {
                                for k in [CalendarKind::Wall, CalendarKind::Desk, CalendarKind::Pocket, CalendarKind::MonthlyOrganizer, CalendarKind::Spiral, CalendarKind::Custom] {
                                    if ui.selectable_label(self.cfg.calendar.kind == k, kind_label(k)).clicked() { self.cfg.calendar.kind = k; apply_kind_defaults(&mut self.cfg); self.invalidate(); }
                                }
                            });
                        });
                    });
                }
            });
        });

        // ---- CENTRO: canvas con zoom/pan + barra bottom ----
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = theme::of(ui);
            let frame = egui::Frame::none().fill(p.desk).inner_margin(egui::Margin::same(8.0_f32)).rounding(egui::Rounding::same(8.0_f32));
            frame.show(ui, |ui| {
                let avail = ui.available_size();
                let (resp, painter) = ui.allocate_painter(avail, egui::Sense::click_and_drag());
                let view = resp.rect;
                let painter = painter.with_clip_rect(view);
                painter.rect_filled(view, 4.0, p.desk);

                if let Some(tex) = &self.preview_tex {
                    let [w, h] = self.preview_size;
                    let page_size = egui::vec2(w as f32, h as f32);
                    let fit_scale = (view.width() / page_size.x).min(view.height() / page_size.y).max(0.01);
                    if self.fit_requested { self.zoom = 1.0; self.pan = egui::Vec2::ZERO; self.fit_requested = false; }
                    let scale = fit_scale * self.zoom;
                    if resp.hovered() {
                        let scroll = ctx.input(|i| i.smooth_scroll_delta.y + i.raw_scroll_delta.y);
                        if scroll.abs() > 0.0 {
                            let factor = clamp_safe(1.0 + scroll * 0.002, 0.85, 1.18);
                            let new_zoom = clamp_safe(self.zoom * factor, 0.25, 3.0);
                            if let Some(pos) = resp.hover_pos() {
                                let center = view.center() + self.pan;
                                let rel = pos - center;
                                let ratio = new_zoom / self.zoom;
                                self.pan += rel - rel * ratio;
                            }
                            self.zoom = new_zoom;
                        }
                    }
                    let hover_pos = resp.hover_pos();
                    let draw_size = page_size * scale;
                    let page_rect = egui::Rect::from_center_size(view.center() + self.pan, draw_size);
                    let custom_mode = self.cfg.calendar.template == crate::config::Template::CustomCanvas;
                    let block_hit = custom_mode && hover_pos.map(|p| {
                        self.sel_block.and_then(|si| self.cfg.custom_blocks.get(si)).map(|b| Self::block_screen_rect(egui::Rect::from_center_size(view.center()+self.pan, page_size*scale), &b.rect_norm).contains(p)).unwrap_or(false)
                        || self.cfg.custom_blocks.iter().any(|b| Self::block_screen_rect(egui::Rect::from_center_size(view.center()+self.pan, page_size*scale), &b.rect_norm).contains(p))
                    }).unwrap_or(false);
                    if resp.dragged() && !(custom_mode && (self.drag_block.is_some() || block_hit)) { self.pan += resp.drag_delta(); }

                    // ombra a strati: il foglio resta chiaro e staccato anche sul canvas scuro
                    let shadow = if self.dark { 70 } else { 14 };
                    for k in 1..=3 {
                        let k = k as f32;
                        painter.rect_filled(page_rect.translate(egui::vec2(2.0 * k, 3.0 * k)).expand(k), 4.0, egui::Color32::from_black_alpha(shadow));
                    }
                    painter.image(tex.id(), page_rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                    painter.rect_stroke(page_rect, 2.0, egui::Stroke::new(1.0_f32, p.sheet_edge));

                    if self.cfg.calendar.template == crate::config::Template::CustomCanvas {
                        self.handle_custom_canvas(&resp, &painter, page_rect, hover_pos);
                    } else {
                        let slots = page_slots_at(&self.cfg, self.page_index);
                        self.hovered_slot = None;
                        for (i, slot) in slots.iter().enumerate() {
                            let sr = egui::Rect::from_min_max(
                                egui::pos2(page_rect.min.x + slot.rect.x * page_rect.width(), page_rect.min.y + slot.rect.y * page_rect.height()),
                                egui::pos2(page_rect.min.x + (slot.rect.x + slot.rect.w) * page_rect.width(), page_rect.min.y + (slot.rect.y + slot.rect.h) * page_rect.height()),
                            );
                            let hovered = hover_pos.map(|p| sr.contains(p)).unwrap_or(false);
                            if hovered { self.hovered_slot = Some(i); }
                            if hovered || (slot.kind == SlotKind::PhotoMain && self.cfg.photo.path_for_month(slot.month.unwrap_or(0)).is_none()) {
                                let color = if hovered { egui::Color32::from_rgb(45, 140, 255) } else { egui::Color32::from_rgba_unmultiplied(70, 130, 200, 90) };
                                painter.rect_stroke(sr.shrink(1.0), 4.0, egui::Stroke::new(if hovered { 3.0_f32 } else { 1.5_f32 }, color));
                                if hovered {
                                    painter.rect_filled(egui::Rect::from_min_size(sr.left_top() + egui::vec2(8.0, 8.0), egui::vec2(220.0, 28.0)), 6.0, egui::Color32::from_rgba_unmultiplied(25, 35, 45, 190));
                                    painter.text(sr.left_top() + egui::vec2(16.0, 12.0), egui::Align2::LEFT_CENTER, crate::i18n::tr("canvas.click_photo"), egui::FontId::proportional(14.0), egui::Color32::WHITE);
                                }
                            }
                            if hovered && resp.clicked() && slot.kind == SlotKind::PhotoMain { self.pick_photo_for_slot(slot.month); }
                        }
                        if self.hovered_slot.is_some() { ctx.set_cursor_icon(egui::CursorIcon::PointingHand); }
                    }
                } else {
                    painter.text(view.center(), egui::Align2::CENTER_CENTER, crate::i18n::tr("canvas.no_preview"), egui::FontId::proportional(20.0), p.muted);
                }
            });

            // barra informazioni in basso al canvas
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button(crate::i18n::tr("nav.fit")).clicked() { self.fit_requested = true; self.pan = egui::Vec2::ZERO; }
                if ui.button("100%").clicked() { self.fit_requested = false; self.zoom = 1.0; self.pan = egui::Vec2::ZERO; }
                ui.add(egui::Slider::new(&mut self.zoom, 0.25..=3.0).text("Zoom"));
                ui.separator();
                let (y, m) = self.current_page_ym();
                let fmt = if self.cfg.page.orientation == Orientation::Portrait { crate::i18n::tr("orient.portrait") } else { crate::i18n::tr("orient.landscape") };
                ui.label(format!("{} · {}×{} mm · {} DPI", fmt, self.cfg.page.width_mm as i32, self.cfg.page.height_mm as i32, self.cfg.page.dpi));
                ui.label(format!("{y:04}-{m:02} · {}×{} px", self.preview_size[0], self.preview_size[1]));
            });
        });

if self.show_about {
    egui::Window::new(crate::i18n::tr("menu.about"))
        .collapsible(false)
        .resizable(false)
        .open(&mut self.show_about)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new(APP_NAME).strong());
            ui.label(crate::i18n::trf("about.version", &[&(env!("CARGO_PKG_VERSION"))]));
            ui.separator();
            ui.label(crate::i18n::tr("about.export"));
            ui.label(crate::i18n::tr("about.target"));
            ui.add_space(6.0);
            ui.hyperlink_to("www.andrealinux.it", "https://www.andrealinux.it");
        });
}
        if self.show_shortcuts {
            egui::Window::new(crate::i18n::tr("menu.shortcuts")).collapsible(false).resizable(false).open(&mut self.show_shortcuts).show(ctx, |ui| {
                ui.label(crate::i18n::tr("keys.save"));
                ui.label(crate::i18n::tr("keys.save_as"));
                ui.label(crate::i18n::tr("keys.open"));
                ui.label(crate::i18n::tr("keys.print"));
                ui.separator();
                ui.label(crate::i18n::tr("keys.blocks"));
                ui.label(crate::i18n::tr("keys.mouse"));
            });
        }
        if self.show_save_tpl {
            let mut open = self.show_save_tpl;
            egui::Window::new(crate::i18n::tr("tpl.save_title")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
                ui.label(crate::i18n::tr("tpl.name_label"));
                ui.add(egui::TextEdit::singleline(&mut self.tpl_name).desired_width(220.0));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.tpl_name.trim().is_empty(), egui::Button::new(crate::i18n::tr("menu.file.save"))).clicked() {
                        let t = UserTemplate::from_cfg(self.tpl_name.trim(), &self.cfg);
                        match usertpl::save(&t) {
                            Ok(_) => { self.status = crate::i18n::trf("tpl.saved", &[&(t.name)]); self.tpl_name.clear(); self.user_tpls = usertpl::list(); self.show_save_tpl = false; }
                            Err(e) => self.last_err = Some(e.to_string()),
                        }
                    }
                    if ui.button(crate::i18n::tr("common.cancel")).clicked() { self.show_save_tpl = false; }
                });
            });
            self.show_save_tpl &= open; // non annulla la chiusura da Salva/Annulla
        }
        if self.show_my_tpls {
            let mut open = self.show_my_tpls;
            let mut applied = false;
            egui::Window::new(crate::i18n::tr("side.my_tpl")).open(&mut open).collapsible(false).default_width(560.0).show(ctx, |ui| {
                if self.user_templates_ui(ui) { applied = true; }
            });
            self.show_my_tpls = open && !applied;
        }
        self.print_ui(ctx);
        self.wizard_ui(ctx);
        self.quit_ui(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_draft(); // flush finale su uscita
    }
}

impl CalendarApp {
    /// Modal interna di stampa: stampanti CUPS, copie, pagine, fronte/retro, anteprima PDF.
    fn print_ui(&mut self, ctx: &egui::Context) {
        if !self.show_print { return; }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("print_overlay"))
            .order(egui::Order::PanelResizeLine)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let _ = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
                ui.painter().rect_filled(screen, 0.0, egui::Color32::from_black_alpha(110));
            });
        let mut open = self.show_print;
        egui::Window::new(crate::i18n::tr("print.title")).open(&mut open).collapsible(false).resizable(false)
            .show(ctx, |ui| {
                ui.label(crate::i18n::tr("print.printer"));
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_source("print_printer")
                        .width(240.0)
                        .selected_text(if self.print_printer.is_empty() { crate::i18n::tr("print.no_printer") } else { &self.print_printer })
                        .show_ui(ui, |ui| {
                            for p in &self.print_printers {
                                ui.selectable_value(&mut self.print_printer, p.clone(), p);
                            }
                        });
                    if ui.button("↻").on_hover_text(crate::i18n::tr("print.refresh")).clicked() {
                        let (l, d) = print::discover_printers();
                        self.print_printers = l;
                        if !d.is_empty() { self.print_printer = d; }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("print.copies"));
                    ui.add(egui::DragValue::new(&mut self.print_copies).clamp_range(1..=99));
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("side.pages"));
                    for p in [PrintPages::All, PrintPages::Current, PrintPages::Range] {
                        ui.selectable_value(&mut self.print_pages, p, p.label());
                    }
                });
                if self.print_pages == PrintPages::Range {
                    ui.add(egui::TextEdit::singleline(&mut self.print_range).hint_text(crate::i18n::tr("print.range_hint")).desired_width(240.0));
                }
                ui.checkbox(&mut self.print_duplex, crate::i18n::tr("print.duplex"));
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add_enabled(!self.print_printer.is_empty(), egui::Button::new(crate::i18n::tr("print.title"))).clicked() { self.start_print(); }
                    if ui.button(crate::i18n::tr("print.preview")).clicked() { self.preview_print_pdf(); }
                    if ui.button(crate::i18n::tr("common.cancel")).clicked() { self.show_print = false; }
                });
            });
        self.show_print &= open;
    }

    fn snap(&self, v: f32) -> f32 {
        if !self.snap_grid || self.snap_n <= 1.0 { return clamp_safe(v, 0.0, 1.0); }
        clamp_safe((v * self.snap_n).round() / self.snap_n, 0.0, 1.0)
    }
    fn block_screen_rect(page: egui::Rect, r: &crate::config::RectNorm) -> egui::Rect {
        egui::Rect::from_min_max(
            egui::pos2(page.min.x + r.x * page.width(), page.min.y + r.y * page.height()),
            egui::pos2(page.min.x + (r.x + r.w) * page.width(), page.min.y + (r.y + r.h) * page.height()),
        )
    }
    fn handle_custom_canvas(&mut self, resp: &egui::Response, painter: &egui::Painter, page_rect: egui::Rect, hover_pos: Option<egui::Pos2>) {
        // draw blocks overlay
        for (i, b) in self.cfg.custom_blocks.iter().enumerate() {
            let sr = Self::block_screen_rect(page_rect, &b.rect_norm);
            let sel = self.sel_block == Some(i);
            let col = if sel { egui::Color32::from_rgb(79,70,229) } else { egui::Color32::from_rgba_unmultiplied(80,160,255,140) };
            painter.rect_stroke(sr, 0.0, egui::Stroke::new(if sel {2.0_f32} else {1.0_f32}, col));
            if sel {
                let hs = 5.0;
                for c in [sr.left_top(), sr.right_top(), sr.left_bottom(), sr.right_bottom()] {
                    painter.rect_filled(egui::Rect::from_center_size(c, egui::vec2(hs*2.0,hs*2.0)), 1.0, egui::Color32::WHITE);
                    painter.rect_stroke(egui::Rect::from_center_size(c, egui::vec2(hs*2.0,hs*2.0)), 1.0, egui::Stroke::new(1.0_f32,col));
                }
                // label
                painter.rect_filled(egui::Rect::from_min_size(sr.left_top()+egui::vec2(2.0,2.0), egui::vec2(90.0,18.0)), 2.0, egui::Color32::from_rgba_unmultiplied(25,35,45,170));
                painter.text(sr.left_top()+egui::vec2(6.0,10.0), egui::Align2::LEFT_CENTER, format!("{} z{}", b.id, b.z), egui::FontId::proportional(11.0), egui::Color32::WHITE);
            }
        }
        let Some(pos) = hover_pos else { return; };
        // hit test handles on selected
        let mut over_handle = None;
        if let Some(si) = self.sel_block {
            if let Some(b) = self.cfg.custom_blocks.get(si) {
                let sr = Self::block_screen_rect(page_rect, &b.rect_norm);
                let corners = [(sr.left_top(),DragKind::Nw),(sr.right_top(),DragKind::Ne),(sr.left_bottom(),DragKind::Sw),(sr.right_bottom(),DragKind::Se)];
                for (c,k) in corners { if egui::Rect::from_center_size(c, egui::vec2(14.0,14.0)).contains(pos) { over_handle = Some((si,k)); break; } }
            }
        }
        // start drag
        if resp.drag_started() {
            if let Some((si,k)) = over_handle {
                let r = self.cfg.custom_blocks[si].rect_norm;
                self.drag_block = Some((si,k)); self.drag_start = Some(pos); self.rect_start = Some(r);
            } else {
                let hit = self.pick_block(page_rect, pos).map(|i| (0, i));
                if let Some((_,i)) = hit {
                    self.sel_block = Some(i);
                    let r = self.cfg.custom_blocks[i].rect_norm;
                    self.drag_block = Some((i, DragKind::Move)); self.drag_start = Some(pos); self.rect_start = Some(r);
                }
            }
        }
        if resp.clicked() && over_handle.is_none() { self.sel_block = self.pick_block(page_rect, pos); }
        if resp.double_clicked() {
            if let Some(i) = self.pick_block(page_rect, pos) { self.sel_block = Some(i); self.edit_block(i); }
        }
        if let Some(i) = self.inline_edit {
            if let Some(b) = self.cfg.custom_blocks.get_mut(i) {
                let sr = Self::block_screen_rect(page_rect, &b.rect_norm);
                let mut changed = false; let mut done = false; let fresh = self.inline_fresh;
                egui::Area::new(egui::Id::new("inline_edit")).fixed_pos(sr.min).order(egui::Order::Foreground).show(&resp.ctx, |ui| {
                    let r = ui.add(egui::TextEdit::singleline(&mut b.style.text).desired_width(sr.width().max(80.0)));
                    if fresh { r.request_focus(); }
                    changed = r.changed();
                    if r.lost_focus() { done = true; }
                });
                self.inline_fresh = false;
                if changed { self.invalidate(); }
                if done { self.inline_edit = None; }
            } else { self.inline_edit = None; }
        }
        // drag
        if resp.dragged() {
            if let (Some((si,kind)), Some(start), Some(r0)) = (self.drag_block, self.drag_start, self.rect_start) {
                let d = pos - start;
                let dx = d.x / page_rect.width().max(1.0);
                let dy = d.y / page_rect.height().max(1.0);
                let mut r = r0;
                match kind {
                    DragKind::Move => { r.x = self.snap(r0.x+dx); r.y = self.snap(r0.y+dy); }
                    DragKind::Nw => { let nx=self.snap(r0.x+dx); let ny=self.snap(r0.y+dy); r.w=(r0.x+r0.w-nx).max(0.02); r.h=(r0.y+r0.h-ny).max(0.02); r.x=r0.x+r0.w-r.w; r.y=r0.y+r0.h-r.h; }
                    DragKind::Ne => { let ny=self.snap(r0.y+dy); r.w=self.snap(r0.x+r0.w+dx)-r0.x; r.w=r.w.max(0.02); r.h=(r0.y+r0.h-ny).max(0.02); r.y=r0.y+r0.h-r.h; }
                    DragKind::Sw => { let nx=self.snap(r0.x+dx); r.h=self.snap(r0.y+r0.h+dy)-r0.y; r.h=r.h.max(0.02); r.w=(r0.x+r0.w-nx).max(0.02); r.x=r0.x+r0.w-r.w; }
                    DragKind::Se => { r.w=(self.snap(r0.x+r0.w+dx)-r0.x).max(0.02); r.h=(self.snap(r0.y+r0.h+dy)-r0.y).max(0.02); }
                }
                // clamp inside page
                r.x = clamp_safe(r.x, 0.0, 1.0-r.w.max(0.02)); r.y = clamp_safe(r.y, 0.0, 1.0-r.h.max(0.02));
                if let Some(b) = self.cfg.custom_blocks.get_mut(si) { b.rect_norm = r; self.invalidate(); }
            }
        }
        if resp.drag_stopped() { self.drag_block = None; }
        if over_handle.is_some() { /* cursor hint */ }
    }
}

/// Scheda template con miniatura: bassa = anteprima a sinistra (sidebar), alta = sopra (wizard).
fn tpl_card(ui: &mut egui::Ui, thumbs: &mut TplThumbs, (t, split): (Template, bool), size: egui::Vec2, label: &str, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if !ui.is_rect_visible(rect) { return resp; } // lazy: solo schede visibili
    let vis = ui.style().interact_selectable(&resp, selected);
    ui.painter().rect(rect, 6.0, vis.weak_bg_fill, vis.bg_stroke);
    let inner = rect.shrink(4.0);
    let vertical = size.y > 100.0;
    let pic = if vertical {
        egui::Rect::from_min_size(inner.min, egui::vec2(inner.width(), inner.height() - 36.0))
    } else {
        egui::Rect::from_min_size(inner.min, egui::vec2(inner.height() * 1.3, inner.height()))
    };
    match thumbs.get(ui.ctx(), t, split) {
        Some(tex) => {
            let sz = tex.size_vec2();
            let sc = (pic.width() / sz.x.max(1.0)).min(pic.height() / sz.y.max(1.0));
            let r = egui::Rect::from_center_size(pic.center(), sz * sc);
            ui.painter().image(tex.id(), r, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
        }
        None => { ui.painter().rect_filled(pic, 3.0, theme::of(ui).placeholder); }
    }
    let text_rect = if vertical {
        egui::Rect::from_min_max(egui::pos2(inner.min.x, pic.max.y + 2.0), inner.max)
    } else {
        egui::Rect::from_min_max(egui::pos2(pic.max.x + 6.0, inner.min.y), inner.max)
    };
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui.painter().layout(label.to_owned(), font, vis.text_color(), text_rect.width());
    let y = text_rect.center().y - galley.size().y / 2.0;
    ui.painter().with_clip_rect(text_rect).galley(egui::pos2(text_rect.min.x, y.max(text_rect.min.y)), galley, vis.text_color());
    resp
}

/// Card dello Step 1: miniatura del formato sopra, titolo e descrizione sotto, bordo attivo.
/// Riga informativa: tipo, pagine, blocchi e data di modifica del file.
fn template_info(path: &std::path::Path, t: &UserTemplate) -> String {
    let mut c = AppConfig::default();
    t.apply(&mut c);
    let pages = c.page_count();
    let mut info = format!("{} · {pages} {}", t.calendar.template.label(), if pages == 1 { crate::i18n::tr("mine.page") } else { crate::i18n::tr("mine.pages") });
    if t.calendar.template == Template::CustomCanvas { info += &crate::i18n::trf("mine.blocks_count", &[&(t.blocks.len())]); }
    if let Ok(m) = std::fs::metadata(path).and_then(|m| m.modified()) {
        info += &crate::i18n::trf("mine.modified", &[&(chrono::DateTime::<chrono::Local>::from(m).format("%d/%m/%Y %H:%M"))]);
    }
    info
}

fn kind_card(ui: &mut egui::Ui, kind: WizardKind, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(210.0, 174.0), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let vis = ui.style().interact_selectable(&resp, selected);
    let border = if selected { egui::Stroke::new(3.0_f32, ui.visuals().selection.stroke.color) } else { vis.bg_stroke };
    let p = ui.painter();
    p.rect(rect, 8.0, vis.weak_bg_fill, border);
    let pic = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 6.0), egui::vec2(rect.width() - 12.0, 104.0));
    p.rect_filled(pic, 5.0, theme::of(ui).canvas);
    let cx = pic.center().x;
    let white = egui::Color32::WHITE;
    let ink = egui::Color32::from_gray(130);
    let photo = egui::Color32::from_rgb(120, 175, 225);
    let head = ACCENT;
    let gold = egui::Color32::from_rgb(240, 180, 80);
    let fill = |x: f32, y: f32, w: f32, h: f32, c: egui::Color32| {
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)), 1.5, c);
    };
    let sheet = |x: f32, y: f32, w: f32, h: f32| {
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        p.rect_filled(r, 3.0, white);
        p.rect_stroke(r, 3.0, egui::Stroke::new(1.0_f32, egui::Color32::from_gray(195)));
    };
    let mini_grid = |x: f32, y: f32, w: f32, h: f32, cols: u8, rows: u8| {
        for r in 0..rows { for c in 0..cols {
            fill(x + f32::from(c) * (w / f32::from(cols)), y + f32::from(r) * (h / f32::from(rows)),
                w / f32::from(cols) - 1.0, h / f32::from(rows) - 1.0, ink);
        } }
    };
    match kind {
        WizardKind::Poster => {
            sheet(cx - 28.0, pic.min.y + 6.0, 56.0, 92.0);
            fill(cx - 25.0, pic.min.y + 9.0, 50.0, 11.0, head);
            fill(cx - 25.0, pic.min.y + 23.0, 50.0, 28.0, photo);
            mini_grid(cx - 25.0, pic.min.y + 55.0, 50.0, 39.0, 4, 3);
        }
        WizardKind::WallSpiral => {
            sheet(cx - 28.0, pic.min.y + 6.0, 56.0, 92.0);
            for i in 0..5 {
                p.circle_filled(egui::pos2(cx - 24.0, pic.min.y + 18.0 + i as f32 * 18.0), 2.5, gold);
            }
            fill(cx - 18.0, pic.min.y + 9.0, 42.0, 10.0, head);
            fill(cx - 18.0, pic.min.y + 22.0, 42.0, 22.0, photo);
            mini_grid(cx - 18.0, pic.min.y + 48.0, 42.0, 45.0, 7, 5);
        }
        WizardKind::Desk => {
            sheet(cx - 78.0, pic.min.y + 20.0, 72.0, 54.0);
            fill(cx - 74.0, pic.min.y + 24.0, 64.0, 38.0, photo);
            fill(cx - 74.0, pic.min.y + 65.0, 64.0, 5.0, head);
            sheet(cx + 4.0, pic.min.y + 20.0, 72.0, 54.0);
            fill(cx + 8.0, pic.min.y + 24.0, 64.0, 7.0, head);
            mini_grid(cx + 8.0, pic.min.y + 34.0, 64.0, 36.0, 7, 4);
        }
        WizardKind::Organizer => {
            sheet(cx - 72.0, pic.min.y + 16.0, 144.0, 72.0);
            fill(cx - 68.0, pic.min.y + 20.0, 136.0, 10.0, head);
            mini_grid(cx - 68.0, pic.min.y + 34.0, 84.0, 48.0, 7, 5);
            for i in 0..5 { fill(cx + 22.0, pic.min.y + 35.0 + i as f32 * 9.5, 42.0, 6.0, if i % 2 == 0 { gold } else { ink }); }
        }
        WizardKind::Pocket => {
            sheet(cx - 48.0, pic.min.y + 20.0, 96.0, 64.0);
            fill(cx - 44.0, pic.min.y + 24.0, 88.0, 10.0, head);
            let cols = [head, gold, photo, egui::Color32::from_rgb(110, 190, 150)];
            for i in 0..4 { fill(cx - 44.0 + (i % 2) as f32 * 45.0, pic.min.y + 38.0 + (i / 2) as f32 * 21.0, 42.0, 18.0, cols[i]); }
        }
        WizardKind::Mine => {
            for (k, dx) in [-44.0_f32, 0.0, 44.0].into_iter().enumerate() {
                let r = egui::Rect::from_center_size(egui::pos2(cx + dx, pic.center().y + 4.0 * k as f32 - 4.0), egui::vec2(46.0, 62.0));
                p.rect(r, 4.0, theme::of(ui).card, egui::Stroke::new(1.5_f32, theme::of(ui).accent));
            }
            p.text(egui::pos2(cx, pic.center().y), egui::Align2::CENTER_CENTER, "★", egui::FontId::proportional(24.0), theme::of(ui).accent);
        }
        WizardKind::CustomCanvas => {
            sheet(cx - 60.0, pic.min.y + 10.0, 120.0, 84.0);
            fill(cx - 55.0, pic.min.y + 15.0, 110.0, 12.0, head);
            fill(cx - 55.0, pic.min.y + 31.0, 62.0, 28.0, photo);
            fill(cx + 11.0, pic.min.y + 31.0, 44.0, 28.0, gold);
            fill(cx - 55.0, pic.min.y + 63.0, 110.0, 26.0, egui::Color32::from_rgb(170, 225, 180));
            for hx in [cx - 55.0, cx + 7.0, cx + 55.0] {
                for hy in [pic.min.y + 31.0, pic.min.y + 63.0, pic.min.y + 89.0] {
                    p.rect_filled(egui::Rect::from_center_size(egui::pos2(hx, hy), egui::vec2(4.0, 4.0)), 0.0, white);
                    p.rect_stroke(egui::Rect::from_center_size(egui::pos2(hx, hy), egui::vec2(4.0, 4.0)), 0.0, egui::Stroke::new(1.0_f32, head));
                }
            }
        }
    }
    let cx = rect.center().x;
    p.text(egui::pos2(cx, pic.max.y + 17.0), egui::Align2::CENTER_CENTER, kind.label(), egui::TextStyle::Button.resolve(ui.style()), vis.text_color());
    let galley = p.layout(kind.desc().to_owned(), egui::TextStyle::Small.resolve(ui.style()), vis.text_color(), rect.width() - 14.0);
    p.galley(egui::pos2(cx - galley.size().x / 2.0, pic.max.y + 31.0), galley, vis.text_color());
    resp
}

/// Card dello Step 2: schema della pagina, titolo e descrizione.
fn design_card(ui: &mut egui::Ui, design: WizardDesign, selected: bool) -> egui::Response {
    let (title, desc) = match design {
        WizardDesign::SamePage => (crate::i18n::tr("design.same"), crate::i18n::tr("design.same.desc")),
        WizardDesign::Separate => (crate::i18n::tr("design.separate"), crate::i18n::tr("design.separate.desc")),
        WizardDesign::Annual => (crate::i18n::tr("design.annual"), crate::i18n::tr("design.annual.desc")),
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(170.0, 180.0), egui::Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let vis = ui.style().interact_selectable(&resp, selected);
    let border = if selected { egui::Stroke::new(3.0_f32, ui.visuals().selection.stroke.color) } else { vis.bg_stroke };
    let p = ui.painter();
    p.rect(rect, 8.0, vis.weak_bg_fill, border);
    let ink = egui::Color32::from_gray(110);
    let block = |min: egui::Pos2, w: f32, h: f32, c: egui::Color32| {
        p.rect_filled(egui::Rect::from_min_size(min, egui::vec2(w, h)), 2.0, c);
    };
    let sheet = |x: f32, w: f32| {
        let min = egui::pos2(x, rect.min.y + 10.0);
        block(min, w, 105.0, egui::Color32::WHITE);
        min + egui::vec2(5.0, 5.0)
    };
    let photo = egui::Color32::from_rgb(120, 170, 220);
    let cells = |min: egui::Pos2, cols: u8, rows: u8, w: f32, h: f32| {
        let (cw, ch) = (w / f32::from(cols), h / f32::from(rows));
        for r in 0..rows { for c in 0..cols {
            block(min + egui::vec2(f32::from(c) * cw, f32::from(r) * ch), cw - 1.5, ch - 1.5, ink);
        } }
    };
    let cx = rect.center().x;
    match design {
        WizardDesign::SamePage => {
            let o = sheet(cx - 40.0, 80.0);
            block(o, 70.0, 50.0, photo);
            cells(o + egui::vec2(0.0, 56.0), 7, 5, 70.0, 39.0);
        }
        WizardDesign::Separate => {
            block(sheet(cx - 74.0, 70.0), 60.0, 95.0, photo);
            cells(sheet(cx + 4.0, 70.0) + egui::vec2(0.0, 10.0), 7, 5, 60.0, 75.0);
        }
        WizardDesign::Annual => {
            let o = sheet(cx - 40.0, 80.0);
            for m in 0..12u8 {
                cells(o + egui::vec2(f32::from(m % 3) * 24.0, f32::from(m / 3) * 24.0), 4, 4, 22.0, 22.0);
            }
        }
    }
    p.text(egui::pos2(cx, rect.min.y + 130.0), egui::Align2::CENTER_CENTER, title, egui::TextStyle::Button.resolve(ui.style()), vis.text_color());
    let galley = p.layout(desc.to_owned(), egui::TextStyle::Small.resolve(ui.style()), vis.text_color(), rect.width() - 12.0);
    p.galley(egui::pos2(cx - galley.size().x / 2.0, rect.min.y + 144.0), galley, vis.text_color());
    resp
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.heading(title);
    add(ui);
    ui.separator();
}
/// Righe "etichetta + colore". Le etichette non vanno a capo: la colonna prende la loro larghezza.
fn color_grid<'a>(ui: &mut egui::Ui, rows: impl IntoIterator<Item = (&'static str, &'a mut [u8; 3])>) -> bool {
    let mut changed = false;
    egui::Grid::new("colors").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        for (label, color) in rows {
            ui.add(egui::Label::new(label).wrap(false));
            changed |= ui.color_edit_button_srgb(color).changed();
            ui.end_row();
        }
    });
    changed
}

fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| { ui.label(label); add(ui); });
}
fn field4(ui: &mut egui::Ui, x: &mut f32, y: &mut f32, w: &mut f32, h: &mut f32, changed: &mut bool) {
    ui.horizontal(|ui| {
        ui.label("x"); *changed |= ui.add(egui::DragValue::new(x).clamp_range(0.0..=1.0).speed(0.01)).changed();
        ui.label("y"); *changed |= ui.add(egui::DragValue::new(y).clamp_range(0.0..=1.0).speed(0.01)).changed();
        ui.label("w"); *changed |= ui.add(egui::DragValue::new(w).clamp_range(0.01..=1.0).speed(0.01)).changed();
        ui.label("h"); *changed |= ui.add(egui::DragValue::new(h).clamp_range(0.01..=1.0).speed(0.01)).changed();
    });
}

impl CalendarApp {
    fn refresh_user_tpls(&mut self) {
        self.user_tpls = usertpl::list();
        (self.tpl_del, self.tpl_rename) = (None, None);
    }

    fn open_my_templates(&mut self) {
        self.refresh_user_tpls();
        self.show_my_tpls = true;
    }

    /// Percorso della cartella template con le azioni per i file .json.
    fn templates_folder_ui(&mut self, ui: &mut egui::Ui) {
        let dir = usertpl::dir();
        ui.label(crate::i18n::tr("mine.folder"));
        ui.add(egui::Label::new(egui::RichText::new(dir.display().to_string()).monospace()).wrap(true));
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("mine.copy_path")).on_hover_text(crate::i18n::tr("mine.copy_path.tip")).clicked() {
                ui.output_mut(|o| o.copied_text = dir.display().to_string());
                self.status = crate::i18n::tr("mine.path_copied").into();
            }
            if ui.button(crate::i18n::tr("mine.open_folder")).on_hover_text(crate::i18n::tr("mine.open_folder.tip")).clicked() {
                let (tx, rx) = std::sync::mpsc::channel();
                let (ctx, d) = (ui.ctx().clone(), dir.clone());
                std::thread::spawn(move || { let _ = tx.send(crate::print::open_folder(&d)); ctx.request_repaint(); });
                self.folder_rx = Some(rx);
            }
            if ui.button(crate::i18n::tr("mine.import")).on_hover_text(crate::i18n::tr("mine.import.tip")).clicked() { self.import_template(); }
            if ui.button(crate::i18n::tr("mine.refresh")).on_hover_text(crate::i18n::tr("mine.refresh.tip")).clicked() { self.refresh_user_tpls(); }
        });
        if let Some(Ok(result)) = self.folder_rx.as_ref().map(|r| r.try_recv()) {
            if let Err(e) = result { self.last_err = Some(e); }
            self.folder_rx = None;
        }
    }

    /// Pannello "I miei template" (finestra e wizard). `true` se un template è stato applicato.
    fn user_templates_ui(&mut self, ui: &mut egui::Ui) -> bool {
        self.templates_folder_ui(ui);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let w = clamp_safe(ui.available_width() - 8.0, 90.0, 160.0);
            ui.add(egui::TextEdit::singleline(&mut self.tpl_name).hint_text(crate::i18n::tr("common.name")).desired_width(w));
            if ui.add_enabled(!self.tpl_name.trim().is_empty(), egui::Button::new(crate::i18n::tr("menu.file.save"))).on_hover_text(crate::i18n::tr("mine.save.tip")).clicked() {
                let t = UserTemplate::from_cfg(self.tpl_name.trim(), &self.cfg);
                match usertpl::save(&t) {
                    Ok(_) => { self.status = crate::i18n::trf("tpl.saved", &[&(t.name)]); self.tpl_name.clear(); self.refresh_user_tpls(); }
                    Err(e) => self.last_err = Some(e.to_string()),
                }
            }
        });
        let skipped = usertpl::json_files(&usertpl::dir()).count().saturating_sub(self.user_tpls.len());
        if skipped > 0 { ui.weak(crate::i18n::trf("mine.skipped", &[&(skipped)])); }
        if self.user_tpls.is_empty() {
            ui.add_space(12.0);
            ui.heading(crate::i18n::tr("mine.empty"));
            ui.label(crate::i18n::tr("mine.empty.hint"));
            return false;
        }
        let (mut apply, mut export, mut del_ok, mut ren_ok) = (None, None, None, None);
        let q = self.tpl_search.trim().to_lowercase();
        egui::ScrollArea::vertical().id_source("user_tpl_scroll").max_height(360.0).show(ui, |ui| {
            for (i, (path, t)) in self.user_tpls.iter().enumerate() {
                let tpl = t.calendar.template;
                if !q.is_empty() && !t.name.to_lowercase().contains(&q) && !template_hint(tpl).to_lowercase().contains(&q) { continue; }
                ui.horizontal(|ui| {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(110.0, 110.0), egui::Sense::click());
                    if ui.is_rect_visible(rect) {
                        match self.tpl_thumbs.get_user(ui.ctx(), t) {
                            Some(tex) => {
                                let size = tex.size_vec2();
                                let fit = size * (rect.width() / size.x.max(1.0)).min(rect.height() / size.y.max(1.0));
                                ui.painter().image(tex.id(), egui::Rect::from_center_size(rect.center(), fit), egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                            }
                            None => { ui.painter().rect_filled(rect, 4.0, theme::of(ui).placeholder); }
                        }
                    }
                    if resp.on_hover_text(crate::i18n::tr("mine.click_apply")).clicked() { apply = Some(i); }
                    ui.vertical(|ui| {
                        if let Some((_, buf)) = self.tpl_rename.as_mut().filter(|(ri, _)| *ri == i) {
                            ui.add(egui::TextEdit::singleline(buf).desired_width(180.0));
                            ui.horizontal(|ui| {
                                if ui.button("OK").clicked() { ren_ok = Some(i); }
                                if ui.button("✖").on_hover_text(crate::i18n::tr("mine.cancel_rename")).clicked() { self.tpl_rename = None; }
                            });
                            return;
                        }
                        ui.strong(&t.name);
                        ui.weak(template_info(path, t));
                        ui.horizontal(|ui| {
                            if ui.button(crate::i18n::tr("mine.apply")).on_hover_text(template_hint(tpl)).clicked() { apply = Some(i); }
                            if ui.button("✏").on_hover_text(crate::i18n::tr("mine.rename")).clicked() { self.tpl_rename = Some((i, t.name.clone())); }
                            if ui.button("⬆").on_hover_text(crate::i18n::tr("menu.export")).clicked() { export = Some(i); }
                            if self.tpl_del == Some(i) {
                                if ui.button(crate::i18n::tr("mine.confirm_delete")).clicked() { del_ok = Some(i); }
                                if ui.button("✖").on_hover_text(crate::i18n::tr("mine.keep")).clicked() { self.tpl_del = None; }
                            } else if ui.button("🗑").on_hover_text(crate::i18n::tr("mine.delete")).clicked() { self.tpl_del = Some(i); }
                        });
                    });
                });
                ui.separator();
            }
        });
        let mut applied = false;
        if let Some((_, t)) = apply.and_then(|i| self.user_tpls.get(i)).cloned() {
            let mut cfg = self.cfg.clone();
            t.apply(&mut cfg);
            self.apply_config(cfg);
            self.sync_colors();
            (self.page_index, self.sel_block, self.period_snapshot) = (0, None, None);
            self.fit_requested = true;
            self.invalidate();
            self.status = crate::i18n::trf("status.template_applied", &[&(t.name)]);
            applied = true;
        }
        if let Some((path, t)) = export.and_then(|i| self.user_tpls.get(i)).cloned() {
            if let Some(dest) = rfd::FileDialog::new().set_file_name(format!("{}.json", t.name)).add_filter("Template", &["json"]).save_file() {
                if let Err(e) = usertpl::export(&path, &dest) { self.last_err = Some(e.to_string()); } else { self.status = crate::i18n::tr("tpl.exported").into(); }
            }
        }
        if let Some((path, _)) = del_ok.and_then(|i| self.user_tpls.get(i)).cloned() {
            if let Err(e) = usertpl::delete(&path) { self.last_err = Some(e.to_string()); }
            self.refresh_user_tpls();
        }
        if let Some((path, _)) = ren_ok.and_then(|i| self.user_tpls.get(i)).cloned() {
            if let Some((_, buf)) = self.tpl_rename.take() {
                if !buf.trim().is_empty() { if let Err(e) = usertpl::rename(&path, &buf) { self.last_err = Some(e.to_string()); } }
            }
            self.refresh_user_tpls();
        }
        applied
    }
    /// Blocco più in alto sotto il puntatore: z decrescente, a parità l'ultimo inserito.
    fn pick_block(&self, page_rect: egui::Rect, pos: egui::Pos2) -> Option<usize> {
        self.cfg.custom_blocks.iter().enumerate()
            .filter(|(_, b)| Self::block_screen_rect(page_rect, &b.rect_norm).contains(pos))
            .max_by_key(|(i, b)| (b.z, *i)).map(|(i, _)| i)
    }
    /// Doppio clic: testo inline, foto -> picker, altri -> proprietà.
    fn edit_block(&mut self, i: usize) {
        use crate::config::BlockKind as K;
        let Some(b) = self.cfg.custom_blocks.get(i).cloned() else { return };
        match b.kind {
            K::Text => {
                self.tab = SettingsTab::Text;
                self.sel_block = Some(i);
                self.inline_fresh = true;
            }
            K::Photo => {
                let (y, m) = self.current_page_ym();
                let (_, bm) = render::monthly::block_month_year(y, m, &b);
                self.pick_photo_for_slot(Some(bm));
                self.invalidate();
            }
            _ => { self.tab = SettingsTab::Layout; self.sel_block = Some(i); }
        }
    }
    /// Crea/aggiorna la coppia 1..15 / 16..fine (secondo blocco id `<id>_s2`).
    fn split_month(&mut self, si: usize) {
        use crate::config::GridMode;
        let Some(mut base_i) = Some(si) else { return };
        if let Some(stem) = self.cfg.custom_blocks[si].id.strip_suffix("_s2").map(String::from) {
            if let Some(i) = self.cfg.custom_blocks.iter().position(|b| b.id == stem) { base_i = i; }
        }
        let s2_id = format!("{}_s2", self.cfg.custom_blocks[base_i].id);
        let s2_i = self.cfg.custom_blocks.iter().position(|b| b.id == s2_id);
        let mut a = self.cfg.custom_blocks[base_i].clone();
        a.style.grid_mode = GridMode::SplitRange; a.style.day_start = 1; a.style.day_end = 15;
        let mut b = match s2_i { Some(i) => self.cfg.custom_blocks[i].clone(), None => {
            let gap = 0.02f32.min(a.rect_norm.w * 0.1);
            let hw = (a.rect_norm.w - gap) / 2.0;
            let mut c = a.clone();
            c.id = s2_id.clone(); c.rect_norm.x = a.rect_norm.x + hw + gap; c.rect_norm.w = hw;
            a.rect_norm.w = hw;
            c
        } };
        b.month = a.month; b.month_offset = a.month_offset; b.year_offset = a.year_offset;
        b.style.grid_mode = GridMode::SplitRange; b.style.day_start = 16; b.style.day_end = 31;
        if s2_i.is_some() { a.rect_norm = self.cfg.custom_blocks[base_i].rect_norm; }
        self.cfg.custom_blocks[base_i] = a;
        match s2_i { Some(i) => self.cfg.custom_blocks[i] = b, None => self.cfg.custom_blocks.push(b) }
        self.sel_block = Some(base_i);
        self.status = crate::i18n::tr("status.month_split").into();
    }
    fn copy_sel_block(&mut self) {
        if let Some(i) = self.sel_block { if let Some(b) = self.cfg.custom_blocks.get(i).cloned() { self.clipboard_block = Some(b); self.status = crate::i18n::tr("status.copied").into();
            // senza testo negli appunti di sistema, egui non segnala Ctrl+V
            self.egui_ctx.output_mut(|o| o.copied_text = format!("{APP_NAME}: blocco")); } }
    }
    /// Scelta della lingua dell'interfaccia; non tocca il progetto né la lingua del calendario.
    fn language_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong(crate::i18n::tr("lang.ui"));
        for lang in crate::i18n::Lang::ALL {
            if ui.selectable_label(crate::i18n::current() == lang, lang.name()).clicked() {
                crate::i18n::set(lang);
                if let Err(e) = crate::i18n::save(lang) { self.status = crate::i18n::trf("lang.save_error", &[&format!("{e:#}")]); }
                ui.ctx().request_repaint();
                ui.close_menu();
            }
        }
    }

    fn mark_saved(&mut self) {
        self.apply_ui_to_cfg();
        self.saved_sig = self.state_json();
    }

    fn has_unsaved_changes(&mut self) -> bool {
        self.apply_ui_to_cfg();
        self.state_json() != self.saved_sig
    }

    /// Esci e la X della finestra passano da qui.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.allow_close || !self.has_unsaved_changes() { return; }
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.show_quit = true;
        self.quit_error = None;
    }

    fn quit_choice(&mut self, choice: QuitChoice, ctx: &egui::Context) {
        match choice {
            QuitChoice::Cancel => { self.show_quit = false; return; }
            // senza percorso, save_project apre "Salva con nome"
            QuitChoice::Save if !self.save_project(false) => { self.quit_error = Some(self.status.clone()); return; }
            QuitChoice::Save | QuitChoice::Discard => {}
        }
        (self.show_quit, self.allow_close) = (false, true);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn quit_ui(&mut self, ctx: &egui::Context) {
        if !self.show_quit { return; }
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("quit_overlay")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let _ = ui.allocate_response(screen.size(), egui::Sense::click_and_drag());
            ui.painter().rect_filled(screen, 0.0, egui::Color32::from_black_alpha(140));
        });
        let mut choice = ctx.input(|i| i.key_pressed(egui::Key::Escape)).then_some(QuitChoice::Cancel);
        // Area (non Window): deve stare sopra il velo e sopra qualunque altra finestra
        let dialog = egui::Area::new(egui::Id::new("quit_dialog")).order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).show(ctx, |ui| {
                egui::Frame::window(ui.style()).inner_margin(egui::Margin::same(16.0_f32)).show(ui, |ui| {
                    ui.heading(crate::i18n::tr("dialog.exit.title"));
                    ui.label(crate::i18n::tr("dialog.exit.confirm"));
                    ui.small(crate::i18n::tr("dialog.exit.draft"));
                    if let Some(e) = &self.quit_error { ui.colored_label(theme::of(ui).err, e); }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr("dialog.exit.save")).clicked() { choice = Some(QuitChoice::Save); }
                        if ui.button(crate::i18n::tr("dialog.exit.discard")).clicked() { choice = Some(QuitChoice::Discard); }
                        if ui.button(crate::i18n::tr("common.cancel")).clicked() { choice = Some(QuitChoice::Cancel); }
                    });
                });
            });
        ctx.move_to_top(dialog.response.layer_id);
        if let Some(c) = choice { self.quit_choice(c, ctx); }
    }

    fn canvas_selection(&self) -> Option<usize> {
        self.sel_block.filter(|&i| self.cfg.calendar.template == Template::CustomCanvas && i < self.cfg.custom_blocks.len())
    }
    fn can_paste(&self) -> bool { self.cfg.calendar.template == Template::CustomCanvas && self.clipboard_block.is_some() }

    fn cut_sel_block(&mut self) {
        let Some(i) = self.canvas_selection() else { return };
        self.copy_sel_block();
        self.cfg.custom_blocks.remove(i);
        (self.sel_block, self.drag_block) = (None, None);
        self.status = crate::i18n::tr("status.cut").into();
        self.invalidate();
    }

    fn add_text_box(&mut self) {
        let tab = self.tab;
        if self.cfg.calendar.template != Template::CustomCanvas { self.new_custom_canvas(); }
        self.tab = tab;
        self.sel_block = Some(textblocks::add_text(&mut self.cfg.custom_blocks));
        self.inline_fresh = tab == SettingsTab::Text;
        self.status = crate::i18n::tr("status.text_added").into();
        self.invalidate();
    }

    fn state_json(&self) -> String { serde_json::to_string(&self.cfg).unwrap_or_default() }

    fn undo(&mut self) {
        let now = self.state_json();
        if let Some(state) = self.history.undo(&now) { self.restore_state(&state); self.status = crate::i18n::tr("status.undone").into(); }
    }
    fn redo(&mut self) {
        let now = self.state_json();
        if let Some(state) = self.history.redo(&now) { self.restore_state(&state); self.status = crate::i18n::tr("status.redone").into(); }
    }

    /// Ripristina un'istantanea conservando vista, pagina, appunti e selezione.
    fn restore_state(&mut self, state: &str) {
        let cfg: AppConfig = match serde_json::from_str(state) {
            Ok(c) => c,
            Err(e) => { self.last_err = Some(crate::i18n::trf("status.history_error", &[&(e)])); return; }
        };
        let selected = self.sel_block.and_then(|i| self.cfg.custom_blocks.get(i)).map(|b| b.id.clone());
        let view = (self.page_index, self.zoom, self.pan, self.fit_requested);
        let clipboard = self.clipboard_block.take();
        self.apply_config(cfg);
        self.apply_ui_to_cfg();
        (self.page_index, self.zoom, self.pan, self.fit_requested) = view;
        self.page_index = self.page_index.min(self.cfg.page_count().saturating_sub(1));
        self.clipboard_block = clipboard;
        self.sel_block = selected.and_then(|id| self.cfg.custom_blocks.iter().position(|b| b.id == id));
        self.cfg_sig = self.state_json();
        self.history.rebase(&self.cfg_sig);
        self.draft_pending = true;
        self.draft_pending_since = Some(Instant::now());
    }

    fn edit_menu(&mut self, ui: &mut egui::Ui) {
        let now = self.state_json();
        let sel = self.canvas_selection().is_some();
        let item = |ui: &mut egui::Ui, on: bool, label: &str, keys: &str| {
            let clicked = ui.add_enabled(on, egui::Button::new(label).shortcut_text(keys)).clicked();
            if clicked { ui.close_menu(); }
            clicked
        };
        if item(ui, self.history.can_undo(&now), crate::i18n::tr("common.cancel"), "Ctrl+Z") { self.undo(); }
        if item(ui, self.history.can_redo(&now), crate::i18n::tr("menu.edit.redo"), "Ctrl+Y") { self.redo(); }
        ui.separator();
        if item(ui, sel, crate::i18n::tr("menu.edit.cut"), "Ctrl+X") { self.cut_sel_block(); }
        if item(ui, sel, crate::i18n::tr("menu.edit.copy"), "Ctrl+C") { self.copy_sel_block(); }
        if item(ui, self.can_paste(), crate::i18n::tr("menu.edit.paste"), "Ctrl+V") { self.paste_block(); }
        if item(ui, sel, crate::i18n::tr("menu.edit.duplicate"), "Ctrl+D") { self.duplicate_sel_block(); }
    }

    /// Scorciatoie di Modifica. Nei campi di testo restano quelle native di egui.
    fn edit_shortcuts(&mut self, ctx: &egui::Context) {
        if self.show_wizard || self.show_print || self.show_quit || ctx.wants_keyboard_input() { return; }
        let (undo, redo, cut, copy, paste, dup) = ctx.input(|i| {
            // modificatori dell'evento: a fine frame Ctrl può essere già rilasciato
            let key = |wanted: egui::Key, shift: bool| i.events.iter().any(|e| matches!(e,
                egui::Event::Key { key, pressed: true, modifiers, .. } if *key == wanted && modifiers.command && modifiers.shift == shift));
            let event = |f: fn(&egui::Event) -> bool| i.events.iter().any(f);
            (key(egui::Key::Z, false),
             key(egui::Key::Y, false) || key(egui::Key::Z, true),
             event(|e| matches!(e, egui::Event::Cut)),
             event(|e| matches!(e, egui::Event::Copy)),
             event(|e| matches!(e, egui::Event::Paste(_))),
             key(egui::Key::D, false))
        });
        if undo { self.undo(); }
        if redo { self.redo(); }
        if self.canvas_selection().is_some() {
            if cut { self.cut_sel_block(); }
            if copy { self.copy_sel_block(); }
            if dup { self.duplicate_sel_block(); }
        }
        if paste && self.can_paste() { self.paste_block(); }
    }

    fn bump_month_for_paste(&self, b: &mut crate::config::Block) {
        if self.keep_month_on_paste { return; }
        use crate::config::BlockKind as K;
        let has_ph = b.style.text.contains("{{month}}") || b.style.text.contains("{{year}}");
        if !(matches!(b.kind, K::MonthGrid | K::MiniMonth) || (b.kind == K::Text && has_ph)) { return; }
        if let Some(m) = b.month {
            if m >= 12 { b.year_offset += 1; } // dic -> gen anno dopo
            b.month = Some(((m as i32 % 12) + 1) as u8); // wrap 1..12
        } else {
            b.month_offset += 1; // risoluzione/wrap in render
        }
    }
    fn paste_block(&mut self) {
        if let Some(mut b) = self.clipboard_block.clone() {
            self.paste_seq += 1;
            let off = (self.paste_seq as f32 * 0.02).min(0.2);
            b.id = textblocks::unique_id(&self.cfg.custom_blocks, &if b.kind == crate::config::BlockKind::Text { "txt".to_string() } else { format!("{}_p", b.id) });
            b.rect_norm.x = (b.rect_norm.x + off).min(0.95);
            b.rect_norm.y = (b.rect_norm.y + off).min(0.95);
            b.z += 1;
            self.bump_month_for_paste(&mut b);
            self.cfg.custom_blocks.push(b);
            self.sel_block = Some(self.cfg.custom_blocks.len()-1);
            self.status = crate::i18n::tr("status.pasted").into();
            self.invalidate();
        }
    }
    fn duplicate_block_at(&mut self, i: usize) {
        if let Some(mut b) = self.cfg.custom_blocks.get(i).cloned() {
            b.id = textblocks::unique_id(&self.cfg.custom_blocks, &match b.kind {
                crate::config::BlockKind::Text => "txt".to_string(),
                crate::config::BlockKind::Clipart => "clip".to_string(),
                _ => format!("{}c", b.id),
            });
            b.rect_norm.x = (b.rect_norm.x + 0.02).min(0.95);
            b.rect_norm.y = (b.rect_norm.y + 0.02).min(0.95);
            b.z += 1;
            self.bump_month_for_paste(&mut b);
            self.cfg.custom_blocks.push(b);
            self.sel_block = Some(self.cfg.custom_blocks.len()-1);
            self.invalidate();
        }
    }
    /// Elenco, azioni e stile del blocco di testo selezionato (tab Testo).
    fn text_blocks_ui(&mut self, ui: &mut egui::Ui) {
        use crate::config::{BlockKind, TextAlign, TextStyleKind};
        if self.cfg.calendar.template != Template::CustomCanvas {
            ui.label(crate::i18n::tr("text.canvas_only"));
            if ui.button(crate::i18n::tr("text.enable_canvas")).clicked() { self.new_custom_canvas(); self.tab = SettingsTab::Text; }
            return;
        }
        let sel = self.sel_block.filter(|&i| self.cfg.custom_blocks.get(i).is_some_and(|b| b.kind == BlockKind::Text));
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::i18n::tr("text.add")).clicked() { self.sel_block = Some(textblocks::add_text(&mut self.cfg.custom_blocks)); changed = true; }
            if ui.add_enabled(sel.is_some(), egui::Button::new(crate::i18n::tr("menu.edit.duplicate"))).clicked() {
                if let Some(n) = sel.and_then(|i| textblocks::duplicate_text(&mut self.cfg.custom_blocks, i)) { self.sel_block = Some(n); changed = true; }
            }
            if ui.add_enabled(sel.is_some(), egui::Button::new(crate::i18n::tr("text.remove"))).clicked() {
                if let Some(i) = sel { self.cfg.custom_blocks.remove(i); self.sel_block = None; changed = true; }
            }
        });
        for (i, b) in self.cfg.custom_blocks.iter().enumerate().filter(|(_, b)| b.kind == BlockKind::Text) {
            let preview: String = b.style.text.chars().take(24).collect();
            if ui.selectable_label(self.sel_block == Some(i), format!("{} · z{} · {preview}", b.id, b.z)).clicked() { self.sel_block = Some(i); }
        }
        // l'indice può essere cambiato con le azioni qui sopra
        let Some(si) = self.sel_block.filter(|&i| self.cfg.custom_blocks.get(i).is_some_and(|b| b.kind == BlockKind::Text)) else {
            ui.small(crate::i18n::tr("text.select_hint"));
            if changed { self.invalidate(); }
            return;
        };
        let focus = self.inline_fresh;
        let b = &mut self.cfg.custom_blocks[si];
        ui.separator();
        let resp = ui.add(egui::TextEdit::singleline(&mut b.style.text).hint_text(crate::i18n::tr("tab.text")));
        if focus { resp.request_focus(); self.inline_fresh = false; }
        changed |= resp.changed();
        let current = textblocks::system_fonts().iter().find(|f| f.1 == b.style.font_path).map_or(if b.style.font_path.is_empty() { crate::i18n::tr("text.project_font") } else { crate::i18n::tr("text.missing_font") }, |f| f.0.as_str());
        egui::ComboBox::from_id_source("tb_font").width(200.0).selected_text(current).show_ui(ui, |ui| {
            changed |= ui.selectable_value(&mut b.style.font_path, String::new(), crate::i18n::tr("text.project_font")).changed();
            for (name, path) in textblocks::system_fonts() { changed |= ui.selectable_value(&mut b.style.font_path, path.clone(), name).changed(); }
        });
        // i vecchi stili Bold/Italic diventano spunte combinabili
        match b.style.text_style {
            TextStyleKind::Bold => { b.style.bold = true; b.style.text_style = TextStyleKind::Normal; }
            TextStyleKind::Italic => { b.style.italic = true; b.style.text_style = TextStyleKind::Normal; }
            _ => {}
        }
        ui.horizontal_wrapped(|ui| {
            changed |= ui.toggle_value(&mut b.style.bold, crate::i18n::tr("text.bold")).changed();
            changed |= ui.toggle_value(&mut b.style.italic, crate::i18n::tr("text.italic")).changed();
            changed |= ui.toggle_value(&mut b.style.strike, crate::i18n::tr("text.strike")).changed();
        });
        let mut color = parse_hex(&b.style.text_color);
        ui.horizontal(|ui| {
            ui.label(crate::i18n::tr("bg.color"));
            if ui.color_edit_button_srgb(&mut color).changed() { b.style.text_color = hex_from_rgb(color); changed = true; }
            ui.label("mm");
            changed |= ui.add(egui::DragValue::new(&mut b.style.font_size).clamp_range(1.0..=80.0).speed(0.2)).changed();
        });
        ui.horizontal(|ui| {
            for (a, l) in [(TextAlign::Left, crate::i18n::tr("align.left")), (TextAlign::Center, crate::i18n::tr("align.center")), (TextAlign::Right, crate::i18n::tr("align.right"))] {
                changed |= ui.selectable_value(&mut b.style.align, a, l).changed();
            }
        });
        let r = &mut b.rect_norm;
        ui.horizontal(|ui| {
            for (l, v, min) in [("x", &mut r.x, 0.0), ("y", &mut r.y, 0.0), ("w", &mut r.w, 0.01), ("h", &mut r.h, 0.01)] {
                ui.label(l);
                changed |= ui.add(egui::DragValue::new(v).clamp_range(min..=1.0).speed(0.005)).changed();
            }
        });
        ui.horizontal(|ui| {
            ui.label("z");
            changed |= ui.add(egui::DragValue::new(&mut b.z)).changed();
            if ui.button("⬆").on_hover_text(crate::i18n::tr("block.forward_z")).clicked() { b.z = b.z.saturating_add(1); changed = true; }
            if ui.button("⬇").on_hover_text(crate::i18n::tr("block.back_z")).clicked() { b.z = b.z.saturating_sub(1); changed = true; }
            ui.label("rot°");
            changed |= ui.add(egui::DragValue::new(&mut b.style.rot).clamp_range(-180.0..=180.0)).changed();
        });
        ui.horizontal(|ui| {
            ui.label("Preset");
            egui::ComboBox::from_id_source("t_preset_texttab").selected_text(b.style.text_preset.label()).show_ui(ui, |ui| {
                for p in crate::config::TextStylePreset::all() { changed |= ui.selectable_value(&mut b.style.text_preset, p, p.label()).changed(); }
            });
            let mut pc = parse_hex(&b.style.text_preset_color);
            if ui.color_edit_button_srgb(&mut pc).on_hover_text(crate::i18n::tr("text.preset_color")).changed() { b.style.text_preset_color = hex_from_rgb(pc); changed = true; }
        });
        if changed { self.invalidate(); }
    }

    /// Opacità/rotazione globali delle foto e cornice del blocco foto selezionato.
    fn photo_style_ui(&mut self, ui: &mut egui::Ui) {
        let mut changed = false;
        field(ui, crate::i18n::tr("photo.opacity"), |ui| { changed |= ui.add(egui::Slider::new(&mut self.cfg.photo.opacity, 0.0..=1.0)).changed(); });
        field(ui, crate::i18n::tr("photo.rotation"), |ui| { changed |= ui.add(egui::Slider::new(&mut self.cfg.photo.rotation_deg, -180.0..=180.0)).changed(); });
        let canvas = self.cfg.calendar.template == Template::CustomCanvas;
        let block = self.sel_block.filter(|_| canvas).and_then(|i| self.cfg.custom_blocks.get_mut(i)).filter(|b| b.kind == crate::config::BlockKind::Photo);
        if let Some(b) = block {
            field(ui, crate::i18n::tr("photo.block_frame"), |ui| { changed |= ui.add(egui::Slider::new(&mut b.style.border, 0.0..=10.0)).changed(); });
            field(ui, crate::i18n::tr("main.corners"), |ui| { changed |= ui.add(egui::Slider::new(&mut b.style.rounded, 0.0..=20.0)).changed(); });
            let mut color = parse_hex(&b.style.border_color);
            field(ui, crate::i18n::tr("photo.frame_color"), |ui| { if ui.color_edit_button_srgb(&mut color).changed() { b.style.border_color = hex_from_rgb(color); changed = true; } });
        } else if canvas {
            ui.small(crate::i18n::tr("photo.select_hint"));
        }
        if changed { self.invalidate(); }
    }

    /// Aggiunge una forma (blocco Shape) al canvas.
    fn add_shape(&mut self, w: f32, h: f32, rounded: f32) {
        let z = self.cfg.custom_blocks.iter().map(|b| b.z).max().unwrap_or(0).saturating_add(1);
        self.cfg.custom_blocks.push(crate::config::Block {
            id: textblocks::unique_id(&self.cfg.custom_blocks, "shape"), kind: crate::config::BlockKind::Shape,
            rect_norm: crate::config::RectNorm { x: 0.3, y: 0.3, w, h }, z, month: None, month_offset: 0, year_offset: 0,
            style: crate::config::BlockStyle { rounded, fill: Some("#4F7CFFCC".into()), ..Default::default() },
        });
        self.sel_block = Some(self.cfg.custom_blocks.len() - 1);
        self.invalidate();
    }

    fn add_clipart(&mut self, source: String) {
        let ratio = self.cfg.page.width_mm / self.cfg.page.height_mm.max(1.0);
        self.sel_block = Some(clipart::add(&mut self.cfg.custom_blocks, source, ratio));
        self.invalidate();
    }

    /// Libreria con anteprime, importazione e proprietà della clipart selezionata.
    fn clipart_ui(&mut self, ui: &mut egui::Ui) {
        if self.clip_previews.is_empty() {
            self.clip_previews = clipart::LIBRARY.iter().filter_map(|(id, name, _)| {
                let img = clipart::rasterize(&clipart::builtin_id(id), 96, 96)?;
                let color = egui::ColorImage::from_rgba_unmultiplied([96, 96], img.as_raw());
                Some((*id, *name, ui.ctx().load_texture(format!("clip_{id}"), color, egui::TextureOptions::LINEAR)))
            }).collect();
        }
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            for (id, name, tex) in &self.clip_previews {
                let image = egui::Image::new((tex.id(), egui::vec2(40.0, 40.0)));
                if ui.add(egui::ImageButton::new(image)).on_hover_text(crate::i18n::trf("clip.add.tip", &[&crate::i18n::tr(name)])).clicked() { pick = Some(clipart::builtin_id(id)); }
            }
        });
        if ui.button(crate::i18n::tr("clip.import")).on_hover_text(crate::i18n::tr("clip.import.tip")).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("Clipart", &["svg", "png"]).pick_file() {
                let source = p.display().to_string();
                if clipart::rasterize(&source, 32, 32).is_some() { pick = Some(source); } else { self.last_err = Some(crate::i18n::tr("clip.unreadable").into()); }
            }
        }
        if let Some(source) = pick { self.add_clipart(source); }
        let selected = self.sel_block.and_then(|i| self.cfg.custom_blocks.get(i).filter(|b| b.kind == crate::config::BlockKind::Clipart).map(|_| i));
        let Some(i) = selected else { ui.small(crate::i18n::tr("clip.hint")); return };
        let (mut changed, mut dup, mut del) = (false, false, false);
        let b = &mut self.cfg.custom_blocks[i];
        ui.separator();
        ui.label(crate::i18n::trf("clip.selected", &[&(b.id)]));
        field(ui, crate::i18n::tr("bg.opacity"), |ui| { changed |= ui.add(egui::Slider::new(&mut b.style.opacity, 0.0..=1.0)).changed(); });
        field(ui, crate::i18n::tr("clip.rotation"), |ui| { changed |= ui.add(egui::Slider::new(&mut b.style.rot, -180.0..=180.0)).changed(); });
        let r = &mut b.rect_norm;
        field4(ui, &mut r.x, &mut r.y, &mut r.w, &mut r.h, &mut changed);
        ui.horizontal(|ui| {
            ui.label("z");
            changed |= ui.add(egui::DragValue::new(&mut b.z)).changed();
            if ui.button("⬆").on_hover_text(crate::i18n::tr("block.forward")).clicked() { b.z = b.z.saturating_add(1); changed = true; }
            if ui.button("⬇").on_hover_text(crate::i18n::tr("block.back")).clicked() { b.z = b.z.saturating_sub(1); changed = true; }
            dup = ui.button("📋").on_hover_text(crate::i18n::tr("clip.dup")).clicked();
            del = ui.button("🗑").on_hover_text(crate::i18n::tr("clip.del")).clicked();
        });
        if dup { self.duplicate_block_at(i); }
        if del { self.cfg.custom_blocks.remove(i); self.sel_block = None; changed = true; }
        if changed { self.invalidate(); }
    }

    fn duplicate_sel_block(&mut self) { if let Some(i) = self.sel_block { self.duplicate_block_at(i); } }
}

fn parse_holidays(text: &str) -> Vec<crate::config::CustomHoliday> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        if let Some(rest) = line.strip_prefix('E') {
            let mut parts = rest.splitn(2, ' ');
            let off = parts.next().unwrap_or("0").trim().replace('+', "");
            if let Ok(days) = off.parse::<i32>() {
                out.push(crate::config::CustomHoliday::EasterOffset { days, name: parts.next().unwrap_or("Custom").trim().to_string() });
            }
            continue;
        }
        let mut parts = line.splitn(2, ' ');
        let date = parts.next().unwrap_or("");
        let name = parts.next().unwrap_or("Custom").trim().to_string();
        let mut d = date.split('-');
        if let (Ok(month), Ok(day)) = (d.next().unwrap_or("").parse::<u32>(), d.next().unwrap_or("").parse::<u32>()) {
            if (1..=12).contains(&month) && (1..=31).contains(&day) {
                out.push(crate::config::CustomHoliday::Fixed { month, day, name });
            }
        }
    }
    out
}

fn holidays_text(cfg: &crate::config::AppConfig) -> String {
    cfg.custom_holidays.iter().filter_map(|h| match h {
        crate::config::CustomHoliday::Fixed { month, day, name } => Some(format!("{month:02}-{day:02} {name}")),
        crate::config::CustomHoliday::EasterOffset { days, name } => Some(format!("E{days:+} {name}")),
    }).collect::<Vec<_>>().join("\n")
}

fn parse_hex(hex: &str) -> [u8; 3] {
    let (r,g,b,_) = crate::config::parse_hex_color(hex);
    [r,g,b]
}
fn hex_from_rgb(rgb: [u8; 3]) -> String { format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]) }

fn mode_label(m: crate::config::GridMode) -> &'static str {
    use crate::config::GridMode as G;
    match m { G::Grid => crate::i18n::tr("color.grid"), G::VerticalList => crate::i18n::tr("date.vertical"), G::SplitRange => crate::i18n::tr("date.range") }
}
fn kind_label(k: CalendarKind) -> &'static str {
    match k {
        CalendarKind::Wall => crate::i18n::tr("kind.wall"), CalendarKind::Desk => crate::i18n::tr("wizard.kind.desk"), CalendarKind::Pocket => crate::i18n::tr("wizard.kind.pocket"),
        CalendarKind::MonthlyOrganizer => crate::i18n::tr("kind.organizer"), CalendarKind::Spiral => crate::i18n::tr("kind.spiral"), CalendarKind::Custom => crate::i18n::tr("kind.custom"),
    }
}
fn weekday_label(w: Weekday) -> &'static str { match w { Weekday::Sunday => crate::i18n::tr("color.sunday"), _ => crate::i18n::tr("day.monday") } }
fn lang_label(code: &str) -> &'static str { if code.starts_with("en") { "English" } else { "Italiano" } }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum TplFilter { AnnualWall, MonthlyWall, Desk, Organizer, Pocket, Poster, Canvas, Special }
fn template_category(t: Template) -> Option<TplFilter> {
    use Template::*;
    match t {
        AnnualWall | AnnualeNote | AnnualeTabella | AnnualeColonneGiorni => Some(TplFilter::AnnualWall),
        PosterAnnuale | AnnualeFotoMesi | AnnualeCollagelati | OnePageColor | OnePageCard => Some(TplFilter::Poster),
        Trimestrale | MonthlyWall | MensileCelleFoto | MensileOlandese | MensileOlandeseFoto2 | MensileColonna31
        | Mensile2ColPromo | MensileGrigliaMiniLaterali | MensileSxNoteMini | MensileAlmanacco3Col => Some(TplFilter::MonthlyWall),
        DeskMonthly | DeskAnnual | TavoloColonne | PlannerMensile => Some(TplFilter::Desk),
        AnnualCard | OminoLogo | Fratino => Some(TplFilter::Special),
        CustomCanvas => None,
        v if canvas_index(v).is_some() => Some(TplFilter::Canvas),
        v => varianti::spec(v).map(|s| match s.cat { Cat::Parete if s.annual => TplFilter::AnnualWall, Cat::Parete => TplFilter::MonthlyWall, Cat::Tavolo => TplFilter::Desk, Cat::Organizer => TplFilter::Organizer, Cat::Tascabile => TplFilter::Pocket, Cat::Poster => TplFilter::Poster }),
    }
}

fn template_hint(t: Template) -> &'static str {
    if canvas_index(t).is_some() { return crate::i18n::tr("tplhint.canvas_preset"); }
    if let Some(s) = varianti::spec(t) { return s.hint; }
    match t {
        Template::AnnualWall => crate::i18n::tr("tplhint.01"),
        Template::AnnualCard => crate::i18n::tr("tplhint.02"),
        Template::MonthlyWall => crate::i18n::tr("tplhint.03"),
        Template::DeskMonthly => crate::i18n::tr("tplhint.04"),
        Template::DeskAnnual => crate::i18n::tr("tplhint.05"),
        Template::AnnualeNote => crate::i18n::tr("tplhint.06"),
        Template::PosterAnnuale => crate::i18n::tr("tplhint.07"),
        Template::MensileCelleFoto => crate::i18n::tr("tplhint.08"),
        Template::MensileOlandese => crate::i18n::tr("tplhint.09"),
        Template::MensileOlandeseFoto2 => crate::i18n::tr("tplhint.10"),
        Template::MensileColonna31 => crate::i18n::tr("tplhint.11"),
        Template::Mensile2ColPromo => crate::i18n::tr("tplhint.12"),
        Template::MensileGrigliaMiniLaterali => crate::i18n::tr("tplhint.13"),
        Template::MensileSxNoteMini => crate::i18n::tr("tplhint.14"),
        Template::MensileAlmanacco3Col => crate::i18n::tr("tplhint.15"),
        Template::OminoLogo => crate::i18n::tr("tplhint.16"),
        Template::TavoloColonne => crate::i18n::tr("tplhint.17"),
        Template::Fratino => crate::i18n::tr("tplhint.18"),
        Template::PlannerMensile => crate::i18n::tr("tplhint.19"),
        Template::Trimestrale => crate::i18n::tr("tplhint.20"),
        Template::AnnualeTabella => crate::i18n::tr("tplhint.21"),
        Template::AnnualeFotoMesi => crate::i18n::tr("tplhint.22"),
        Template::AnnualeCollagelati => crate::i18n::tr("tplhint.23"),
        Template::AnnualeColonneGiorni => crate::i18n::tr("tplhint.24"),
        Template::OnePageColor => crate::i18n::tr("tplhint.25"),
        Template::OnePageCard => crate::i18n::tr("tplhint.26"),
        Template::CustomCanvas => crate::i18n::tr("tplhint.27"),
        _ => "",
    }
}
fn apply_kind_defaults(cfg: &mut AppConfig) {
    match cfg.calendar.kind {
        CalendarKind::Wall => { cfg.page.orientation = Orientation::Portrait; cfg.page.width_mm = 210.0; cfg.page.height_mm = 297.0; }
        CalendarKind::Desk => { cfg.page.orientation = Orientation::Landscape; cfg.page.width_mm = 210.0; cfg.page.height_mm = 148.0; }
        CalendarKind::Pocket => { cfg.page.orientation = Orientation::Portrait; cfg.page.width_mm = 100.0; cfg.page.height_mm = 150.0; }
        CalendarKind::MonthlyOrganizer | CalendarKind::Spiral => { cfg.page.orientation = Orientation::Portrait; cfg.page.width_mm = 210.0; cfg.page.height_mm = 297.0; }
        CalendarKind::Custom => {}
    }
}

const ACCENT: egui::Color32 = theme::LIGHT.accent;

fn bar_frame(dark: bool) -> egui::Frame {
    let p = theme::pal(dark);
    egui::Frame::none().fill(p.side).stroke(egui::Stroke::new(1.0_f32, p.border)).inner_margin(egui::Margin::symmetric(10.0_f32, 6.0_f32))
}
fn side_frame(dark: bool) -> egui::Frame {
    bar_frame(dark).inner_margin(egui::Margin::same(10.0_f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::tinte::canvas_scheme;

    #[test]
    fn catalog_color_balance_per_category_and_orientation() {
        for k in WizardKind::all() {
            let t = k.templates();
            assert!(t.len() >= 24, "{}: {}", k.label(), t.len());
            let p = t.iter().filter(|x| template_orientation(**x) == Orientation::Portrait).count();
            assert!(p >= 10 && t.len() - p >= 10, "{}: P={} L={}", k.label(), p, t.len() - p);
            let colored = t.iter().filter(|x| {
                varianti::spec(**x).is_some_and(|s| matches!(s.theme, varianti::Theme::Multi(_)))
                    || canvas_scheme(canvas_index(**x).unwrap_or(usize::MAX)).is_some()
            }).count();
            assert!(colored >= 15, "{}: multicolore={}", k.label(), colored);
        }
        assert!(crate::render::tinte::CANVAS.iter().filter(|t| template_orientation(**t) == Orientation::Landscape).count() >= 10);
    }

    #[test]
    fn wall_designs_partition_catalog() {
        let k = WizardKind::WallSpiral;
        let all = k.templates();
        assert_eq!(all.len(), 299); // MonthlyWall è in due design
        let by: Vec<Vec<Template>> = [WizardDesign::SamePage, WizardDesign::Separate, WizardDesign::Annual].map(|d| k.gallery(d)).into();
        // ogni template compare in almeno un design
        assert!(all.iter().all(|t| by.iter().any(|g| g.contains(t))));
        assert!(by[1].len() >= 6 && by[1].contains(&Template::PareteRetroTabella));
        assert!(!by[0].contains(&Template::PareteRetroTabella));
    }

    #[test]
    fn every_section_has_100_templates() {
        for k in WizardKind::all() {
            if k.has_design_step() {
                for d in [WizardDesign::SamePage, WizardDesign::Separate, WizardDesign::Annual] {
                    assert!(k.gallery(d).len() >= 100, "{} {}", k.label(), d as u8);
                }
            } else {
                assert!(k.templates().len() >= 100, "{}", k.label());
            }
        }
        assert_eq!(Template::all().len(), 1001);
    }

    #[test]
    fn wizard_galleries_never_empty() {
        for k in WizardKind::all() {
            for d in [WizardDesign::SamePage, WizardDesign::Separate, WizardDesign::Annual] {
                assert!(!k.gallery(d).is_empty());
            }
        }
    }

    #[test]
    fn split_photo_doubles_pages() -> anyhow::Result<()> {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::MonthlyWall);
        cfg.calendar.months = 2;
        cfg.calendar.split_photo = true;
        cfg.page.dpi = 48;
        let pages = render::render_all(&cfg)?;
        assert_eq!(pages.len(), 4);
        assert!(pages[0].label.ends_with("foto") && pages[1].label.ends_with("griglia"));
        assert_eq!(page_slots_at(&cfg, 0).len(), 1);
        assert!(page_slots_at(&cfg, 1).is_empty());
        assert_eq!(cfg.page_ym(1), cfg.page_ym(0));
        cfg.apply_template(Template::AnnualWall);
        assert!(!cfg.calendar.split_photo);
        Ok(())
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn app() -> CalendarApp {
        let mut app = CalendarApp::new();
        app.show_wizard = false;
        app.add_text_box();
        app
    }

    fn press(app: &mut CalendarApp, mut event: egui::Event, held: egui::Modifiers) {
        if let egui::Event::Key { modifiers, .. } = &mut event { *modifiers = held; }
        let ctx = egui::Context::default();
        let input = egui::RawInput { events: vec![event], ..Default::default() };
        let _ = ctx.run(input, |ctx| app.edit_shortcuts(ctx));
    }

    fn key(key: egui::Key) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND }
    }

    #[test]
    fn text_box_is_selected_and_cut_paste_duplicate_keep_ids_unique() {
        let mut app = app();
        assert_eq!(app.cfg.calendar.template, Template::CustomCanvas);
        let i = app.canvas_selection().expect("selezionata");
        assert_eq!(app.cfg.custom_blocks[i].kind, crate::config::BlockKind::Text);
        app.cfg.custom_blocks[i].style.text = "ciao".into();
        let n = app.cfg.custom_blocks.len();
        press(&mut app, egui::Event::Cut, egui::Modifiers::COMMAND);
        assert_eq!((app.cfg.custom_blocks.len(), app.sel_block), (n - 1, None));
        press(&mut app, egui::Event::Paste("x".into()), egui::Modifiers::COMMAND);
        press(&mut app, key(egui::Key::D), egui::Modifiers::COMMAND);
        app.copy_sel_block();
        press(&mut app, egui::Event::Paste("x".into()), egui::Modifiers::COMMAND);
        assert_eq!(app.cfg.custom_blocks.len(), n + 2);
        assert_eq!(app.cfg.custom_blocks.iter().filter(|b| b.style.text == "ciao").count(), 3);
        let ids: std::collections::HashSet<_> = app.cfg.custom_blocks.iter().map(|b| &b.id).collect();
        assert_eq!(ids.len(), n + 2);
    }

    #[test]
    fn keyboard_undo_redo_restores_blocks_and_selection() {
        let mut app = app();
        app.apply_ui_to_cfg();
        let before = app.state_json();
        app.history.commit(&before);
        app.duplicate_sel_block();
        app.apply_ui_to_cfg();
        let after = app.state_json();
        press(&mut app, key(egui::Key::Z), egui::Modifiers::COMMAND);
        assert_eq!(app.state_json(), before);
        press(&mut app, key(egui::Key::Y), egui::Modifiers::COMMAND);
        assert_eq!(app.state_json(), after);
        press(&mut app, key(egui::Key::Z), egui::Modifiers::COMMAND);
        press(&mut app, key(egui::Key::Z), egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        assert_eq!(app.state_json(), after);
    }
}

#[cfg(test)]
mod color_grid_tests {
    use super::*;

    #[test]
    fn color_labels_stay_on_one_line_in_a_narrow_panel() {
        let ctx = egui::Context::default();
        let labels = ["Titolo", "Intestazione giorni", "Numeri giorni", "Festività"];
        let mut colors = [[0u8; 3]; 4];
        let mut height = f32::MAX;
        for _ in 0..3 {
            let _ = ctx.run(Default::default(), |ctx| {
                egui::Window::new("w").fixed_size([90.0, 600.0]).show(ctx, |ui| {
                    ui.style_mut().wrap = Some(true); // come nell’inspector
                    let top = ui.cursor().top();
                    color_grid(ui, labels.into_iter().zip(colors.iter_mut()));
                    height = ui.cursor().top() - top;
                });
            });
        }
        // una riga per etichetta: circa 24 px ciascuna
        assert!(height < 30.0 * labels.len() as f32, "etichette a capo: {height}");
    }
}

#[cfg(test)]
mod quit_tests {
    use super::*;

    /// Un frame con richiesta di chiusura; `true` se la chiusura è stata bloccata.
    fn request_close(app: &mut CalendarApp) -> bool {
        let ctx = egui::Context::default();
        let mut input = egui::RawInput::default();
        input.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        commands(&ctx.run(input, |ctx| app.handle_close(ctx))).contains(&egui::ViewportCommand::CancelClose)
    }

    fn commands(out: &egui::FullOutput) -> Vec<egui::ViewportCommand> {
        out.viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
    }

    fn choose(app: &mut CalendarApp, choice: QuitChoice) -> bool {
        let ctx = egui::Context::default();
        commands(&ctx.run(Default::default(), |ctx| app.quit_choice(choice, ctx))).contains(&egui::ViewportCommand::Close)
    }

    #[test]
    fn clean_project_closes_and_every_kind_of_change_blocks() {
        let mut app = CalendarApp::new();
        assert!(!app.has_unsaved_changes() && !request_close(&mut app));
        let edits: [fn(&mut CalendarApp); 5] = [
            |a| a.add_text_box(),
            |a| a.cfg.calendar.year += 1,
            |a| a.clr_title = [1, 2, 3],
            |a| a.cfg.apply_template(Template::DeskMonthly),
            |a| { a.add_text_box(); a.add_clipart(crate::clipart::builtin_id("cuore")); },
        ];
        for edit in edits {
            let mut app = CalendarApp::new();
            edit(&mut app);
            assert!(app.has_unsaved_changes() && request_close(&mut app) && app.show_quit);
        }
    }

    #[test]
    fn save_failure_keeps_app_open_and_success_closes() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("occupato");
        std::fs::write(&file, "x")?;
        let mut app = CalendarApp::new();
        app.add_text_box();
        assert!(request_close(&mut app));
        assert!(!choose(&mut app, QuitChoice::Cancel) && !app.show_quit && app.has_unsaved_changes());
        // il percorso passa per un file: il salvataggio fallisce
        app.project_path = Some(file.join("p.calproj"));
        assert!(request_close(&mut app));
        assert!(!choose(&mut app, QuitChoice::Save) && app.show_quit && app.quit_error.is_some());
        app.project_path = Some(dir.path().join("p.calproj"));
        assert!(choose(&mut app, QuitChoice::Save));
        assert!(!app.has_unsaved_changes() && !request_close(&mut app));
        assert!(dir.path().join("p.calproj").is_file());
        Ok(())
    }

    #[test]
    fn discard_closes_and_new_document_is_clean() {
        let mut app = CalendarApp::new();
        app.add_text_box();
        assert!(request_close(&mut app));
        assert!(choose(&mut app, QuitChoice::Discard) && !request_close(&mut app));
        app.add_text_box();
        app.new_document();
        assert!(!app.has_unsaved_changes());
    }

    #[test]
    fn rebrand_keeps_the_old_data_folder() {
        assert_eq!(APP_NAME, "Calendar Studio");
        assert!(crate::project::config_dir().ends_with("calendar_maker"));
    }
}
