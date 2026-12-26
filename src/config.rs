use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub calendar: CalendarConfig,
    pub locale: LocaleConfig,
    pub page: PageConfig,
    pub style: StyleConfig,
    pub photo: PhotoConfig,
    pub photo_slot: PhotoSlotConfig,
    /// Logo usato nel template OminoLogo (fallback: photo.path).
    pub logo_path: Option<PathBuf>,
    pub output: OutputConfig,
    pub custom_holidays: Vec<CustomHoliday>,
    /// Blocchi per Template::CustomCanvas (ordine render = z).
    #[serde(default)]
    pub custom_blocks: Vec<Block>,
    /// Presente solo con Custom Canvas in modalità annuale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub canvas_backup: Option<crate::canvas_annual::CanvasBackup>,
    /// Opzioni delle sezioni modulari dei template mensili.
    #[serde(default)]
    pub template_opts: TemplateOptions,
    /// Moduli visibili (default per template).
    #[serde(default)]
    pub modules: ModuleToggles,
    /// Override dei moduli per pagina (indice pagina 0-based).
    #[serde(default, alias = "page_overrides")]
    pub page_modules: BTreeMap<u32, ModuleToggles>,
    /// Schema multicolore attivo (varianti Multi e canvas multicolore): colori per mese/sezione.
    #[serde(default)]
    pub multi_scheme: Option<u8>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let now = chrono::Local::now().date_naive();
        Self {
            calendar: CalendarConfig {
                template: Template::MonthlyWall,
                kind: CalendarKind::Wall,
                year: now.year(),
                start_month: now.month(),
                months: 12,
                annual_months: AnnualMonths::Sides,
                split_photo: false,
                week_start: Weekday::Monday,
                show_adjacent_months: true,
                show_holiday_names: true,
                highlight_weekends: true,
                highlight_holidays: true,
            },
            locale: LocaleConfig {
                primary: "it".into(),
                secondary: None,
            },
            page: PageConfig {
                orientation: Orientation::Portrait,
                dpi: 300,
                width_mm: 210.0,
                height_mm: 297.0,
                margin_mm: 10.0,
            },
            style: StyleConfig {
                background: Background::Color("#F7F7F2".into()),
                title_color: "#1F2937".into(),
                text_color: "#111827".into(),
                sunday_color: "#C0392B".into(),
                saturday_color: "#1F6AA5".into(),
                holiday_color: "#C0392B".into(),
                header_color: "#374151".into(),
                grid_color: "#9CA3AF".into(),
                banner_color: "#EAF1F8".into(),
                banner_gradient_to: Some("#D5E5F5".into()),
                banner_text_color: "#1F2937".into(),
                header_bg_color: "#EAF1F8".into(),
                corner_mm: 3.0,
                shadows: false,
                bold_titles: false,
                full_bleed: false,
                frame_mm: 0.0,
                panel: PanelConfig { enabled: false, color: "#FFFFFF".into(), alpha: 0.75 },
                font_path: "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf".into(),
                title_preset: TextStylePreset::None,
                title_preset_color: "#1F6AA5".into(),
            },
            photo: PhotoConfig {
                path: None,
                per_month: std::collections::BTreeMap::new(),
                per_date: std::collections::BTreeMap::new(),
                fit: PhotoFit::Cover,
                rotation_deg: 0.0,
                opacity: 1.0,
                brightness: 0.0,
                contrast: 1.0,
                saturation: 1.0,
            },
            photo_slot: PhotoSlotConfig::default(),
            logo_path: None,
            output: OutputConfig {
                dir: PathBuf::from("output"),
                basename: "calendar".into(),
                export_jpg: true,
                export_pdf: true,
            },
            custom_holidays: vec![
                CustomHoliday::Fixed {
                    month: 1,
                    day: 1,
                    name: "Capodanno".into(),
                },
                CustomHoliday::Fixed {
                    month: 12,
                    day: 25,
                    name: "Natale".into(),
                },
            ],
            custom_blocks: default_custom_blocks(),
            canvas_backup: None,
            template_opts: TemplateOptions::default(),
            modules: ModuleToggles::for_template(Template::MonthlyWall),
            page_modules: BTreeMap::new(),
            multi_scheme: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ModuleToggles {
    pub namedays: bool,
    pub moon_sun: bool,
    pub mini_months: bool,
    pub week_numbers: bool,
    pub promo_band: bool,
    pub notes_box: bool,
    pub almanac_blocks: bool,
}

impl Default for ModuleToggles {
    fn default() -> Self {
        Self { namedays: true, moon_sun: false, mini_months: true, week_numbers: false, promo_band: true, notes_box: true, almanac_blocks: true }
    }
}

impl ModuleToggles {
    pub fn for_template(t: Template) -> Self {
        let mut m = Self::default();
        match t {
            Template::Mensile2ColPromo | Template::MensileGrigliaMiniLaterali => {
                m.notes_box = false;
                m.almanac_blocks = false;
            }
            Template::MensileSxNoteMini => {
                m.almanac_blocks = false;
            }
            Template::MensileAlmanacco3Col => {
                m.promo_band = false;
            }
            _ => {}
        }
        m
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TemplateOptions {
    /// Fascia verticale/bottom promo+logo nei template mensili.
    pub show_promo_band: bool,
    pub promo_text: String,
    /// Box modulari Almanacco3Col.
    pub almanacco_segno: bool,
    pub almanacco_testo: bool,
    pub almanacco_note: bool,
    pub almanacco_orto: bool,
}

impl Default for TemplateOptions {
    fn default() -> Self {
        Self {
            show_promo_band: true,
            promo_text: "Promozione".into(),
            almanacco_segno: true,
            almanacco_testo: true,
            almanacco_note: true,
            almanacco_orto: true,
        }
    }
}

fn default_true() -> bool { true }

impl AppConfig {
    pub fn splits_photo(&self) -> bool {
        self.calendar.split_photo && matches!(self.calendar.template, Template::MonthlyWall | Template::DeskMonthly)
    }

    /// Pagine fisiche per mese (2 = foto + griglia).
    pub fn pages_per_month(&self) -> u32 { if self.splits_photo() { 2 } else { 1 } }

    pub fn page_count(&self) -> u32 {
        if let Some(s) = crate::render::varianti::spec(self.calendar.template) {
            if s.weekly() { return crate::render::varianti::week_count(self); }
            let sheets = if s.annual { 1 } else { self.calendar.months.max(1).div_ceil(s.step) };
            return sheets * s.sides();
        }
        self.calendar.template.page_count(self.calendar.months).saturating_mul(self.pages_per_month())
    }

    /// (anno, mese) della pagina fisica `i`; gli annuali usano gennaio.
    pub fn page_ym(&self, i: u32) -> (i32, u32) {
        if self.calendar.template.is_annual() { return (self.calendar.year, 1); }
        let months = match crate::render::varianti::spec(self.calendar.template) {
            Some(s) if s.weekly() => {
                use chrono::Datelike;
                let mid = crate::render::varianti::week_start(self, i) + chrono::Duration::days(3);
                return (mid.year(), mid.month());
            }
            Some(s) => i / s.sides() * s.step,
            None => i / self.pages_per_month(),
        };
        crate::calendar::add_months(self.calendar.year, self.calendar.start_month, months as i32)
    }

    pub fn modules_for_page(&self, page: u32) -> ModuleToggles {
        self.page_modules.get(&page).copied().unwrap_or(self.modules)
    }
    /// Moduli per il mese richiesto (calcola l'indice pagina dal mese iniziale).
    pub fn modules_for_month(&self, year: i32, month: u32) -> ModuleToggles {
        if self.calendar.template.is_annual() { return self.modules_for_page(0); }
        let idx = (year - self.calendar.year) * 12 + month as i32 - self.calendar.start_month as i32;
        if idx >= 0 { self.modules_for_page(idx as u32) } else { self.modules }
    }
    /// Riporta in intervalli sicuri i valori letti da file (NaN, zeri, dimensioni enormi).
    pub fn sanitize(&mut self) {
        let fin = |v: f32, lo: f32, hi: f32, def: f32| if v.is_finite() { v.clamp(lo, hi) } else { def };
        let p = &mut self.page;
        p.width_mm = fin(p.width_mm, 20.0, 1200.0, 210.0);
        p.height_mm = fin(p.height_mm, 20.0, 1200.0, 297.0);
        p.margin_mm = fin(p.margin_mm, 0.0, 100.0, 10.0);
        // tetto ~100 Mpx per non esaurire la RAM
        let max_dpi = (100.0e6 * 645.16 / (p.width_mm * p.height_mm)).sqrt() as u32;
        p.dpi = p.dpi.clamp(48, 600).min(max_dpi.max(48));
        self.calendar.year = self.calendar.year.clamp(1900, 2200);
        self.calendar.start_month = self.calendar.start_month.clamp(1, 12);
        self.calendar.months = self.calendar.months.clamp(1, 24);
        self.style.corner_mm = fin(self.style.corner_mm, 0.0, 8.0, 0.0);
        self.style.frame_mm = fin(self.style.frame_mm, 0.0, 5.0, 0.0);
        self.page_modules.retain(|k, _| *k < 24);
        let saved = self.canvas_backup.iter_mut().flat_map(|c| c.blocks.iter_mut());
        for b in self.custom_blocks.iter_mut().chain(saved) {
            let r = &mut b.rect_norm;
            r.x = fin(r.x, 0.0, 1.0, 0.0);
            r.y = fin(r.y, 0.0, 1.0, 0.0);
            r.w = fin(r.w, 0.01, 1.0, 0.2);
            r.h = fin(r.h, 0.01, 1.0, 0.2);
            b.style.opacity = fin(b.style.opacity, 0.0, 1.0, 1.0);
            b.style.rot = fin(b.style.rot, -180.0, 180.0, 0.0);
            b.month_offset = b.month_offset.clamp(-240, 240);
            b.year_offset = b.year_offset.clamp(-200, 200);
        }
        self.output.basename = self.output.basename.replace(['/', '\\', '\0'], "_");
        if self.output.basename.trim().is_empty() { self.output.basename = "calendario".into(); }
        self.sync_canvas_annual();
    }
    /// Applica un template/preset conservando i testi liberi dell'utente.
    pub fn apply_template(&mut self, t: Template) {
        // cambiando template il canvas torna mensile
        self.set_canvas_annual(false, 0);
        let texts: Vec<Block> = self.custom_blocks.iter().filter(|b| crate::textblocks::is_user_block(b)).cloned().collect();
        self.apply_layout(t);
        self.keep_texts(texts);
    }

    /// Reinserisce i testi non presenti (dopo un preset che sostituisce i blocchi).
    pub fn keep_texts(&mut self, texts: Vec<Block>) {
        for mut b in texts {
            match self.custom_blocks.iter().find(|x| x.id == b.id) {
                Some(x) if *x == b => continue,
                // stesso ID, contenuto diverso: si tengono entrambi
                Some(_) => b.id = crate::textblocks::unique_id(&self.custom_blocks, "txt"),
                None => {}
            }
            self.custom_blocks.push(b);
        }
    }

    fn apply_layout(&mut self, t: Template) {
        self.calendar.template = t;
        self.calendar.split_photo = false;
        self.multi_scheme = None;
        self.modules = ModuleToggles::for_template(t);
        self.page_modules.clear();
        self.page.margin_mm = if t == Template::AnnualCard { 3.0 } else { 10.0 };
        match t {
            Template::AnnualWall => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 420.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::AnnualCard => {
                self.calendar.kind = CalendarKind::Pocket;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 85.0; self.page.height_mm = 55.0;
                self.calendar.months = 1;
            }
            Template::MonthlyWall => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
            }
            Template::DeskMonthly => {
                self.calendar.kind = CalendarKind::Desk;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 210.0; self.page.height_mm = 148.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = false;
            }
            Template::DeskAnnual => {
                self.calendar.kind = CalendarKind::Desk;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 297.0; self.page.height_mm = 210.0;
                self.calendar.months = 1;
            }
            Template::AnnualeNote => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 297.0; self.page.height_mm = 210.0;
                self.calendar.months = 1;
            }
            Template::PosterAnnuale => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::MensileCelleFoto => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
            }
            Template::MensileOlandese | Template::MensileOlandeseFoto2 => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
            }
            Template::MensileColonna31 => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 90.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = false;
            }
            Template::Mensile2ColPromo
            | Template::MensileGrigliaMiniLaterali
            | Template::MensileSxNoteMini
            | Template::MensileAlmanacco3Col => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
            }
            Template::OminoLogo => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 297.0; self.page.height_mm = 210.0;
                self.calendar.months = 1;
            }
            Template::TavoloColonne => {
                self.calendar.kind = CalendarKind::Desk;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 210.0; self.page.height_mm = 148.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = false;
            }
            Template::PlannerMensile | Template::Trimestrale => {
                let planner = t == Template::PlannerMensile;
                self.calendar.kind = if planner { CalendarKind::Desk } else { CalendarKind::Wall };
                self.page.orientation = if planner { Orientation::Landscape } else { Orientation::Portrait };
                (self.page.width_mm, self.page.height_mm) = if planner { (297.0, 210.0) } else { (210.0, 420.0) };
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = false;
            }
            Template::Fratino => {
                self.calendar.kind = CalendarKind::Pocket;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
            }
            Template::AnnualeTabella => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 420.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::AnnualeFotoMesi => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::AnnualeCollagelati => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 420.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::AnnualeColonneGiorni => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Landscape;
                self.page.width_mm = 420.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::OnePageColor => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::OnePageCard => {
                self.calendar.kind = CalendarKind::Wall;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 1;
            }
            Template::CustomCanvas => {
                self.calendar.kind = CalendarKind::Custom;
                self.page.orientation = Orientation::Portrait;
                self.page.width_mm = 210.0; self.page.height_mm = 297.0;
                self.calendar.months = 12;
                self.calendar.show_adjacent_months = true;
                if self.custom_blocks.is_empty() { self.custom_blocks = default_custom_blocks(); }
            }
            v => if let Some(s) = crate::render::varianti::spec(v) {
                s.apply(self);
                if let crate::render::varianti::Theme::Multi(i) = s.theme { self.multi_scheme = Some(i); }
            } else if let Some(i) = crate::render::tinte::canvas_index(v) {
                crate::render::tinte::apply_canvas(self, i);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarConfig {
    pub template: Template,
    pub kind: CalendarKind,
    pub year: i32,
    pub start_month: u32,
    pub months: u32,
    pub annual_months: AnnualMonths,
    /// Foto e griglia su pagine separate (solo mensile parete/tavolo).
    #[serde(default)]
    pub split_photo: bool,
    pub week_start: Weekday,
    pub show_adjacent_months: bool,
    pub show_holiday_names: bool,
    #[serde(default = "default_true")]
    pub highlight_weekends: bool,
    #[serde(default = "default_true")]
    pub highlight_holidays: bool,
}

impl Default for CalendarConfig {
    fn default() -> Self {
        AppConfig::default().calendar
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    AnnualWall,
    AnnualCard,
    MonthlyWall,
    DeskMonthly,
    DeskAnnual,
    AnnualeNote,
    PosterAnnuale,
    MensileCelleFoto,
    MensileOlandese,
    MensileOlandeseFoto2,
    MensileColonna31,
    Mensile2ColPromo,
    MensileGrigliaMiniLaterali,
    MensileSxNoteMini,
    MensileAlmanacco3Col,
    OminoLogo,
    TavoloColonne,
    Fratino,
    AnnualeTabella,
    AnnualeFotoMesi,
    AnnualeCollagelati,
    AnnualeColonneGiorni,
    OnePageColor,
    OnePageCard,
    CustomCanvas,
    PlannerMensile,
    Trimestrale,
    PareteFotoTopClean,
    PareteSplitFotoMese,
    PareteOlandeseCompatto,
    PareteBordoPromo,
    PareteLunaMarea,
    PareteEditorialeScuro,
    TavoloTriangoloClassico,
    TavoloFotoQuadrata,
    TavoloMemoRighe,
    TavoloDoppioCollage,
    TavoloMinimalPastello,
    TavoloAgendaUfficio,
    OrganizerSettimanaOrizz,
    OrganizerBlocchiOre,
    OrganizerMensileNote,
    OrganizerBimestre,
    OrganizerProgetti,
    OrganizerPulitoA5,
    PocketWalletCard,
    PocketPiega3Ante,
    PocketAnnoFeste,
    PocketMicroFoto,
    PocketBicolore,
    PocketMonoUfficio,
    Poster2x2,
    Poster3x3,
    PosterMosaico,
    PosterStrip,
    PosterBadge,
    PosterPolaroid,
    PosterCornice,
    PosterFotoTop,
    PosterMesiLati,
    PosterFotoBasso,
    PosterNeon,
    PosterFloreale,
    PosterCitazione,
    PosterMappa,
    PosterNote,
    PosterTrittico,
    PosterPanorama,
    PosterMinimalBN,
    PareteFotoMini,
    PareteSplitDestra,
    PareteCollage4,
    PareteCornicePastello,
    PareteTestataScura,
    PareteFotoPromo,
    PareteTreStrisce,
    PareteRetroCopertina,
    PareteRetroPolaroid,
    PareteRetroTabella,
    PareteRetroOlandese,
    PareteRetroCollage,
    PareteAnnoOlandese,
    PareteAnnoLunario,
    PareteAnnoUfficio,
    PareteAnnoColori,
    PareteAnnoContrasto,
    PareteAnnoFoto,
    TintaPosterPrimavera,
    TintaPosterEstate,
    TintaPosterAutunno,
    TintaPosterInverno,
    TintaPosterLilla,
    TintaPosterFesta,
    TintaPosterNeon,
    TintaPosterBicolore,
    TintaParetePrimavera,
    TintaPareteEstate,
    TintaPareteAutunno,
    TintaPareteInverno,
    TintaPareteLilla,
    TintaPareteFesta,
    TintaPareteNeon,
    TintaPareteBicolore,
    TintaTavoloPrimavera,
    TintaTavoloEstate,
    TintaTavoloAutunno,
    TintaTavoloInverno,
    TintaTavoloLilla,
    TintaTavoloFesta,
    TintaTavoloNeon,
    TintaTavoloBicolore,
    TintaOrganizerPrimavera,
    TintaOrganizerEstate,
    TintaOrganizerAutunno,
    TintaOrganizerInverno,
    TintaOrganizerLilla,
    TintaOrganizerFesta,
    TintaOrganizerNeon,
    TintaOrganizerBicolore,
    TintaTascabilePrimavera,
    TintaTascabileEstate,
    TintaTascabileAutunno,
    TintaTascabileInverno,
    TintaTascabileLilla,
    TintaTascabileFesta,
    TintaTascabileNeon,
    TintaTascabileBicolore,
    TintaCanvasPrimavera,
    TintaCanvasEstate,
    TintaCanvasAutunno,
    TintaCanvasInverno,
    TintaCanvasLilla,
    TintaCanvasFesta,
    TintaCanvasNeon,
    TintaCanvasBicolore,
    PosterMultiCard,
    PosterMultiGeo,
    PosterMultiFesta,
    PareteMultiRossoOro,
    PareteMultiStagioni,
    PareteMultiPromo,
    TavoloMultiPastello,
    TavoloMultiNotte,
    TavoloMultiViola,
    OrganizerMultiMese,
    OrganizerMultiTrimestre,
    PocketMultiAnno,
    PocketMultiTrimestri,
    PosterMultiStagioni,
    PosterMultiEstate,
    PosterMultiAutunno,
    PosterMultiInverno,
    PosterMultiNatale,
    PosterMultiNeon,
    PosterMultiGioiello,
    PareteMultiPrimavera,
    PareteMultiEstate,
    PareteMultiAutunno,
    PareteMultiInverno,
    PareteMultiFesta,
    PareteMultiNeon,
    PareteMultiScuro,
    TavoloMultiPrimavera,
    TavoloMultiEstate,
    TavoloMultiAutunno,
    TavoloMultiFesta,
    TavoloMultiNeon,
    TavoloMultiGioiello,
    OrganizerMultiPrimavera,
    OrganizerMultiEstate,
    OrganizerMultiAutunno,
    OrganizerMultiFesta,
    OrganizerMultiNeon,
    OrganizerMultiScuro,
    PocketMultiPrimavera,
    PocketMultiEstate,
    PocketMultiAutunno,
    PocketMultiFesta,
    PocketMultiNeon,
    PocketMultiGioiello,
    PosterMultiOrizzPrimavera,
    PosterMultiOrizzEstate,
    PosterMultiOrizzFesta,
    PosterMultiOrizzNeon,
    PosterMultiCandy,
    PareteMultiSameFiori,
    PareteMultiSameCandy,
    PareteMultiSameOrizzEstate,
    PareteMultiSameOrizzAutunno,
    PareteMultiSameOrizzNeon,
    PareteMultiSepPrimavera,
    PareteMultiSepEstate,
    PareteMultiSepAutunno,
    PareteMultiSepOrizzFesta,
    PareteMultiSepOrizzGioiello,
    PareteMultiAnnCandy,
    PareteMultiAnnOrizzStagioni,
    TavoloMultiVertStagioni,
    TavoloMultiVertCandy,
    TavoloMultiVertFesta,
    TavoloMultiVertNeon,
    TavoloMultiVertGioiello,
    TavoloMultiVertEstate,
    TavoloMultiSepVertFiori,
    TavoloMultiSepVertCandy,
    TavoloMultiSepPrimavera,
    TavoloMultiSepAutunno,
    TavoloMultiSepFesta,
    TavoloMultiAnnPrimavera,
    TavoloMultiAnnEstate,
    TavoloMultiAnnAutunno,
    TavoloMultiAnnInverno,
    TavoloMultiAnnFesta,
    TavoloMultiAnnCandy,
    TavoloMultiAnnNeon,
    TavoloMultiAnnGioiello,
    TavoloMultiAnnStagioni,
    OrganizerMultiVertPrimavera,
    OrganizerMultiVertEstate,
    OrganizerMultiVertAutunno,
    OrganizerMultiVertInverno,
    OrganizerMultiVertFesta,
    OrganizerMultiVertCandy,
    OrganizerMultiVertNeon,
    OrganizerMultiVertGioiello,
    OrganizerMultiStagioni,
    OrganizerMultiArcobaleno,
    OrganizerMultiCandy,
    OrganizerMultiInverno,
    PocketMultiArcobaleno,
    PocketMultiCandy,
    PocketMultiStagioni,
    PocketMultiOrizzPrimavera,
    PocketMultiOrizzEstate,
    PocketMultiOrizzFesta,
    PocketMultiOrizzNeon,
    TintaCanvasOrizzArcobaleno,
    TintaCanvasOrizzPrimavera,
    TintaCanvasOrizzEstate,
    TintaCanvasOrizzAutunno,
    TintaCanvasOrizzInverno,
    TintaCanvasOrizzFesta,
    TintaCanvasOrizzCandy,
    TintaCanvasOrizzNeon,
    TintaCanvasOrizzGioiello,
    TintaCanvasOrizzStagioni,
    TintaCanvasArcobaleno,
    TintaCanvasStagioni,
    TintaCanvasFestaMulti,
    TintaCanvasNeonMulti,
    TintaCanvasNotteGioiello,
    /// Voce di `render::catalogo`.
    Extra(u16),
    /// Preset Custom Canvas generato (`render::tinte`).
    CanvasGen(u16),
}

impl Template {
    pub fn label(self) -> &'static str {
        match self {
            Template::AnnualWall => "Annuale parete",
            Template::AnnualCard => "Annuale tessera",
            Template::MonthlyWall => "Mensile parete",
            Template::DeskMonthly => "Da tavolo mensile",
            Template::DeskAnnual => "Annuale da tavolo",
            Template::AnnualeNote => "Annuale · note",
            Template::PosterAnnuale => "Poster annuale",
            Template::MensileCelleFoto => "Mensile · celle foto/testo",
            Template::MensileOlandese => "Mensile olandese",
            Template::MensileOlandeseFoto2 => "Mensile olandese · foto 2",
            Template::MensileColonna31 => "Mensile colonna 31",
            Template::Mensile2ColPromo => "Mensile 2 colonne + promo",
            Template::MensileGrigliaMiniLaterali => "Mensile griglia + mini lati",
            Template::MensileSxNoteMini => "Mensile sx note + mini",
            Template::MensileAlmanacco3Col => "Mensile almanacco 3 colonne",
            Template::OminoLogo => "Omino · logo",
            Template::TavoloColonne => "Tavolo · colonne",
            Template::Fratino => "Fratino",
            Template::AnnualeTabella => "Annuale tabella",
            Template::AnnualeFotoMesi => "Annuale foto + mesi",
            Template::AnnualeCollagelati => "Annuale collage lati",
            Template::AnnualeColonneGiorni => "Annuale colonne giorni",
            Template::OnePageColor => "One page color",
            Template::OnePageCard => "One page card",
            Template::CustomCanvas => "Custom canvas (drag&drop)",
            Template::PlannerMensile => "Planner mensile",
            Template::Trimestrale => "Trimestrale",
            v => match crate::render::tinte::canvas_index(v) {
                Some(i) => crate::render::tinte::canvas_label(i),
                None => crate::render::varianti::spec(v).map_or("Variante", |s| s.label),
            },
        }
    }
    pub fn all() -> Vec<Template> {
        let mut v = vec![Template::AnnualWall, Template::AnnualCard, Template::MonthlyWall, Template::DeskMonthly, Template::DeskAnnual,
         Template::AnnualeNote, Template::PosterAnnuale, Template::MensileCelleFoto, Template::MensileOlandese, Template::MensileOlandeseFoto2,
         Template::MensileColonna31, Template::Mensile2ColPromo, Template::MensileGrigliaMiniLaterali, Template::MensileSxNoteMini,
         Template::MensileAlmanacco3Col, Template::OminoLogo, Template::TavoloColonne, Template::Fratino,
         Template::AnnualeTabella, Template::AnnualeFotoMesi, Template::AnnualeCollagelati, Template::AnnualeColonneGiorni,
         Template::OnePageColor, Template::OnePageCard, Template::CustomCanvas,
         Template::PlannerMensile, Template::Trimestrale,
         Template::PareteFotoTopClean,
         Template::PareteSplitFotoMese,
         Template::PareteOlandeseCompatto,
         Template::PareteBordoPromo,
         Template::PareteLunaMarea,
         Template::PareteEditorialeScuro,
         Template::TavoloTriangoloClassico,
         Template::TavoloFotoQuadrata,
         Template::TavoloMemoRighe,
         Template::TavoloDoppioCollage,
         Template::TavoloMinimalPastello,
         Template::TavoloAgendaUfficio,
         Template::OrganizerSettimanaOrizz,
         Template::OrganizerBlocchiOre,
         Template::OrganizerMensileNote,
         Template::OrganizerBimestre,
         Template::OrganizerProgetti,
         Template::OrganizerPulitoA5,
         Template::PocketWalletCard,
         Template::PocketPiega3Ante,
         Template::PocketAnnoFeste,
         Template::PocketMicroFoto,
         Template::PocketBicolore,
         Template::PocketMonoUfficio,
         Template::Poster2x2,
         Template::Poster3x3,
         Template::PosterMosaico,
         Template::PosterStrip,
         Template::PosterBadge,
         Template::PosterPolaroid,
         Template::PosterCornice,
         Template::PosterFotoTop,
         Template::PosterMesiLati,
         Template::PosterFotoBasso,
         Template::PosterNeon,
         Template::PosterFloreale,
         Template::PosterCitazione,
         Template::PosterMappa,
         Template::PosterNote,
         Template::PosterTrittico,
         Template::PosterPanorama,
         Template::PosterMinimalBN,
         Template::PareteFotoMini,
         Template::PareteSplitDestra,
         Template::PareteCollage4,
         Template::PareteCornicePastello,
         Template::PareteTestataScura,
         Template::PareteFotoPromo,
         Template::PareteTreStrisce,
         Template::PareteRetroCopertina,
         Template::PareteRetroPolaroid,
         Template::PareteRetroTabella,
         Template::PareteRetroOlandese,
         Template::PareteRetroCollage,
         Template::PareteAnnoOlandese,
         Template::PareteAnnoLunario,
         Template::PareteAnnoUfficio,
         Template::PareteAnnoColori,
         Template::PareteAnnoContrasto,
         Template::PareteAnnoFoto,
         Template::TintaPosterPrimavera,
         Template::TintaPosterEstate,
         Template::TintaPosterAutunno,
         Template::TintaPosterInverno,
         Template::TintaPosterLilla,
         Template::TintaPosterFesta,
         Template::TintaPosterNeon,
         Template::TintaPosterBicolore,
         Template::TintaParetePrimavera,
         Template::TintaPareteEstate,
         Template::TintaPareteAutunno,
         Template::TintaPareteInverno,
         Template::TintaPareteLilla,
         Template::TintaPareteFesta,
         Template::TintaPareteNeon,
         Template::TintaPareteBicolore,
         Template::TintaTavoloPrimavera,
         Template::TintaTavoloEstate,
         Template::TintaTavoloAutunno,
         Template::TintaTavoloInverno,
         Template::TintaTavoloLilla,
         Template::TintaTavoloFesta,
         Template::TintaTavoloNeon,
         Template::TintaTavoloBicolore,
         Template::TintaOrganizerPrimavera,
         Template::TintaOrganizerEstate,
         Template::TintaOrganizerAutunno,
         Template::TintaOrganizerInverno,
         Template::TintaOrganizerLilla,
         Template::TintaOrganizerFesta,
         Template::TintaOrganizerNeon,
         Template::TintaOrganizerBicolore,
         Template::TintaTascabilePrimavera,
         Template::TintaTascabileEstate,
         Template::TintaTascabileAutunno,
         Template::TintaTascabileInverno,
         Template::TintaTascabileLilla,
         Template::TintaTascabileFesta,
         Template::TintaTascabileNeon,
         Template::TintaTascabileBicolore,
         Template::TintaCanvasPrimavera,
         Template::TintaCanvasEstate,
         Template::TintaCanvasAutunno,
         Template::TintaCanvasInverno,
         Template::TintaCanvasLilla,
         Template::TintaCanvasFesta,
         Template::TintaCanvasNeon,
         Template::TintaCanvasBicolore,
         Template::PosterMultiCard,
         Template::PosterMultiGeo,
         Template::PosterMultiFesta,
         Template::PareteMultiRossoOro,
         Template::PareteMultiStagioni,
         Template::PareteMultiPromo,
         Template::TavoloMultiPastello,
         Template::TavoloMultiNotte,
         Template::TavoloMultiViola,
         Template::OrganizerMultiMese,
         Template::OrganizerMultiTrimestre,
         Template::PocketMultiAnno,
         Template::PocketMultiTrimestri,
         Template::PosterMultiStagioni,
         Template::PosterMultiEstate,
         Template::PosterMultiAutunno,
         Template::PosterMultiInverno,
         Template::PosterMultiNatale,
         Template::PosterMultiNeon,
         Template::PosterMultiGioiello,
         Template::PareteMultiPrimavera,
         Template::PareteMultiEstate,
         Template::PareteMultiAutunno,
         Template::PareteMultiInverno,
         Template::PareteMultiFesta,
         Template::PareteMultiNeon,
         Template::PareteMultiScuro,
         Template::TavoloMultiPrimavera,
         Template::TavoloMultiEstate,
         Template::TavoloMultiAutunno,
         Template::TavoloMultiFesta,
         Template::TavoloMultiNeon,
         Template::TavoloMultiGioiello,
         Template::OrganizerMultiPrimavera,
         Template::OrganizerMultiEstate,
         Template::OrganizerMultiAutunno,
         Template::OrganizerMultiFesta,
         Template::OrganizerMultiNeon,
         Template::OrganizerMultiScuro,
         Template::PocketMultiPrimavera,
         Template::PocketMultiEstate,
         Template::PocketMultiAutunno,
         Template::PocketMultiFesta,
         Template::PocketMultiNeon,
         Template::PocketMultiGioiello,
         Template::PosterMultiOrizzPrimavera,
         Template::PosterMultiOrizzEstate,
         Template::PosterMultiOrizzFesta,
         Template::PosterMultiOrizzNeon,
         Template::PosterMultiCandy,
         Template::PareteMultiSameFiori,
         Template::PareteMultiSameCandy,
         Template::PareteMultiSameOrizzEstate,
         Template::PareteMultiSameOrizzAutunno,
         Template::PareteMultiSameOrizzNeon,
         Template::PareteMultiSepPrimavera,
         Template::PareteMultiSepEstate,
         Template::PareteMultiSepAutunno,
         Template::PareteMultiSepOrizzFesta,
         Template::PareteMultiSepOrizzGioiello,
         Template::PareteMultiAnnCandy,
         Template::PareteMultiAnnOrizzStagioni,
         Template::TavoloMultiVertStagioni,
         Template::TavoloMultiVertCandy,
         Template::TavoloMultiVertFesta,
         Template::TavoloMultiVertNeon,
         Template::TavoloMultiVertGioiello,
         Template::TavoloMultiVertEstate,
         Template::TavoloMultiSepVertFiori,
         Template::TavoloMultiSepVertCandy,
         Template::TavoloMultiSepPrimavera,
         Template::TavoloMultiSepAutunno,
         Template::TavoloMultiSepFesta,
         Template::TavoloMultiAnnPrimavera,
         Template::TavoloMultiAnnEstate,
         Template::TavoloMultiAnnAutunno,
         Template::TavoloMultiAnnInverno,
         Template::TavoloMultiAnnFesta,
         Template::TavoloMultiAnnCandy,
         Template::TavoloMultiAnnNeon,
         Template::TavoloMultiAnnGioiello,
         Template::TavoloMultiAnnStagioni,
         Template::OrganizerMultiVertPrimavera,
         Template::OrganizerMultiVertEstate,
         Template::OrganizerMultiVertAutunno,
         Template::OrganizerMultiVertInverno,
         Template::OrganizerMultiVertFesta,
         Template::OrganizerMultiVertCandy,
         Template::OrganizerMultiVertNeon,
         Template::OrganizerMultiVertGioiello,
         Template::OrganizerMultiStagioni,
         Template::OrganizerMultiArcobaleno,
         Template::OrganizerMultiCandy,
         Template::OrganizerMultiInverno,
         Template::PocketMultiArcobaleno,
         Template::PocketMultiCandy,
         Template::PocketMultiStagioni,
         Template::PocketMultiOrizzPrimavera,
         Template::PocketMultiOrizzEstate,
         Template::PocketMultiOrizzFesta,
         Template::PocketMultiOrizzNeon,
         Template::TintaCanvasOrizzArcobaleno,
         Template::TintaCanvasOrizzPrimavera,
         Template::TintaCanvasOrizzEstate,
         Template::TintaCanvasOrizzAutunno,
         Template::TintaCanvasOrizzInverno,
         Template::TintaCanvasOrizzFesta,
         Template::TintaCanvasOrizzCandy,
         Template::TintaCanvasOrizzNeon,
         Template::TintaCanvasOrizzGioiello,
         Template::TintaCanvasOrizzStagioni,
         Template::TintaCanvasArcobaleno,
         Template::TintaCanvasStagioni,
         Template::TintaCanvasFestaMulti,
         Template::TintaCanvasNeonMulti,
         Template::TintaCanvasNotteGioiello];
        v.extend(crate::render::catalogo::EXTRA.iter().map(|s| s.t));
        v.extend((0..crate::render::tinte::CANVAS_GEN).map(Template::CanvasGen));
        v
    }
    pub fn is_annual(self) -> bool {
        if let Some(s) = crate::render::varianti::spec(self) { return s.annual; }
        matches!(self, Self::AnnualWall | Self::AnnualCard | Self::DeskAnnual | Self::AnnualeNote | Self::PosterAnnuale | Self::OminoLogo
            | Self::AnnualeTabella | Self::AnnualeFotoMesi | Self::AnnualeCollagelati | Self::AnnualeColonneGiorni | Self::OnePageColor | Self::OnePageCard)
    }
    pub fn page_count(self, months: u32) -> u32 {
        if self.is_annual() { 1 } else { months.max(1) }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnnualMonths {
    Sides,
    Top,
    Bottom,
}

impl AnnualMonths {
    pub fn label(self) -> &'static str {
        match self {
            AnnualMonths::Sides => crate::i18n::tr("year.sides"),
            AnnualMonths::Top => crate::i18n::tr("year.top"),
            AnnualMonths::Bottom => crate::i18n::tr("year.bottom"),
        }
    }
    pub fn all() -> [AnnualMonths; 3] {
        [AnnualMonths::Sides, AnnualMonths::Top, AnnualMonths::Bottom]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PhotoSlotPreset {
    Center,
    Top,
    Bottom,
    Left,
    Right,
    Custom,
    /// Nessuna foto: tutto lo spazio va al calendario.
    NoPhoto,
}

impl PhotoSlotPreset {
    pub fn label(self) -> &'static str {
        match self {
            PhotoSlotPreset::Center => crate::i18n::tr("align.center"),
            PhotoSlotPreset::Top => crate::i18n::tr("pos.top"),
            PhotoSlotPreset::Bottom => crate::i18n::tr("pos.bottom"),
            PhotoSlotPreset::Left => crate::i18n::tr("pos.left"),
            PhotoSlotPreset::Right => crate::i18n::tr("pos.right"),
            PhotoSlotPreset::Custom => crate::i18n::tr("kind.custom"),
            PhotoSlotPreset::NoPhoto => crate::i18n::tr("pos.none"),
        }
    }
    pub fn all() -> [PhotoSlotPreset; 7] {
        [PhotoSlotPreset::Center, PhotoSlotPreset::Top, PhotoSlotPreset::Bottom, PhotoSlotPreset::Left, PhotoSlotPreset::Right, PhotoSlotPreset::Custom, PhotoSlotPreset::NoPhoto]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalendarKind {
    Wall,
    Desk,
    Pocket,
    MonthlyOrganizer,
    Spiral,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LocaleConfig {
    pub primary: String,
    pub secondary: Option<String>,
}

impl Default for LocaleConfig {
    fn default() -> Self {
        Self { primary: "it".into(), secondary: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PageConfig {
    pub orientation: Orientation,
    pub dpi: u32,
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_mm: f32,
}

impl Default for PageConfig {
    fn default() -> Self {
        Self { orientation: Orientation::Portrait, dpi: 300, width_mm: 210.0, height_mm: 297.0, margin_mm: 10.0 }
    }
}

impl PageConfig {
    pub fn pixel_size(&self) -> (u32, u32) {
        let (mut w, mut h) = (mm_to_px(self.width_mm, self.dpi), mm_to_px(self.height_mm, self.dpi));
        if matches!(self.orientation, Orientation::Landscape) && w < h {
            std::mem::swap(&mut w, &mut h);
        }
        if matches!(self.orientation, Orientation::Portrait) && w > h {
            std::mem::swap(&mut w, &mut h);
        }
        (w.max(1), h.max(1))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Orientation {
    Portrait,
    Landscape,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleConfig {
    pub background: Background,
    pub title_color: String,
    pub text_color: String,
    pub sunday_color: String,
    pub saturday_color: String,
    pub holiday_color: String,
    pub header_color: String,
    pub grid_color: String,
    pub banner_color: String,
    pub banner_gradient_to: Option<String>,
    /// Colore del testo sui badge/banner mese e sull'header anno.
    pub banner_text_color: String,
    /// Sfondo della riga dei giorni della settimana.
    pub header_bg_color: String,
    /// Raggio angoli (mm) di card, foto e badge.
    pub corner_mm: f32,
    pub shadows: bool,
    pub bold_titles: bool,
    /// Foto mensile a tutta larghezza, senza margini né angoli.
    pub full_bleed: bool,
    /// Cornice bianca (mm) attorno alla foto; 0 = nessuna.
    pub frame_mm: f32,
    pub panel: PanelConfig,
    pub font_path: String,
    pub title_preset: TextStylePreset,
    pub title_preset_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelConfig {
    pub enabled: bool,
    pub color: String,
    pub alpha: f32,
}

impl Default for PanelConfig {
    fn default() -> Self {
        Self { enabled: false, color: "#FFFFFF".into(), alpha: 0.75 }
    }
}

impl Default for StyleConfig {
    fn default() -> Self {
        AppConfig::default().style
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Color(String),
    Gradient { from: String, to: String },
    Image { path: PathBuf, fit: PhotoFit, opacity: f32, veil: String, veil_alpha: f32 },
}

impl Default for Background {
    fn default() -> Self {
        Background::Color("#FFFFFF".into())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PhotoConfig {
    pub path: Option<PathBuf>,
    /// Optional per-month photo overrides (month 1-12). Falls back to `path`.
    #[serde(default)]
    pub per_month: std::collections::BTreeMap<u32, PathBuf>,
    /// Celle data (MensileCelleFoto): foto e/o testo per singolo giorno.
    pub per_date: std::collections::BTreeMap<NaiveDate, DateCell>,
    pub fit: PhotoFit,
    pub rotation_deg: f32,
    pub opacity: f32,
    pub brightness: f32, // -1.0..1.0
    pub contrast: f32,   // 0.0..2.0
    pub saturation: f32, // 0.0..2.0
}

impl Default for PhotoConfig {
    fn default() -> Self {
        Self { path: None, per_month: std::collections::BTreeMap::new(), per_date: std::collections::BTreeMap::new(), fit: PhotoFit::Cover, rotation_deg: 0.0, opacity: 1.0, brightness: 0.0, contrast: 1.0, saturation: 1.0 }
    }
}

impl PhotoConfig {
    pub fn path_for_month(&self, month: u32) -> Option<&PathBuf> {
        self.per_month.get(&month).or(self.path.as_ref())
    }
    pub fn cell_for(&self, date: NaiveDate) -> Option<&DateCell> {
        self.per_date.get(&date)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DateCell {
    pub photo: Option<PathBuf>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PhotoSlotConfig {
    pub preset: PhotoSlotPreset,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Default for PhotoSlotConfig {
    fn default() -> Self {
        Self { preset: PhotoSlotPreset::Center, x: 0.05, y: 0.05, w: 0.9, h: 0.9 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PhotoFit {
    Cover,
    Contain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    pub dir: PathBuf,
    pub basename: String,
    pub export_jpg: bool,
    pub export_pdf: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self { dir: PathBuf::from("output"), basename: "calendar".into(), export_jpg: true, export_pdf: true }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub fn index_monday0(self) -> u32 {
        match self {
            Weekday::Monday => 0,
            Weekday::Tuesday => 1,
            Weekday::Wednesday => 2,
            Weekday::Thursday => 3,
            Weekday::Friday => 4,
            Weekday::Saturday => 5,
            Weekday::Sunday => 6,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CustomHoliday {
    Fixed { month: u32, day: u32, name: String },
    EasterOffset { days: i32, name: String }, // days from Easter Sunday
}

pub fn mm_to_px(mm: f32, dpi: u32) -> u32 {
    ((mm / 25.4) * dpi as f32).round() as u32
}

pub fn parse_hex_color(s: &str) -> (u8, u8, u8, u8) {
    let hex = s.trim().trim_start_matches('#');
    let bytes = match hex.len() {
        6 => (
            u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
            u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
            255,
        ),
        8 => (
            u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
            u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
            u8::from_str_radix(&hex[6..8], 16).unwrap_or(255),
        ),
        _ => (0, 0, 0, 255),
    };
    bytes
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StylePreset { Moderno, Editoriale, Caldo, Minimal }

impl StylePreset {
    pub fn label(self) -> &'static str {
        match self { Self::Moderno => crate::i18n::tr("style.modern"), Self::Editoriale => crate::i18n::tr("style.editorial"), Self::Caldo => crate::i18n::tr("style.warm"), Self::Minimal => "Minimal" }
    }
    pub fn all() -> [StylePreset; 4] { [Self::Moderno, Self::Editoriale, Self::Caldo, Self::Minimal] }

    /// Aggiorna colori, badge, griglia, peso titoli, ombre e angoli. Lo sfondo foto non viene toccato.
    /// Dopo l'applicazione i color picker restano modificabili a mano.
    pub fn apply(self, s: &mut StyleConfig) {
        // [titolo, intestazione, numeri, sabato, domenica, festività, griglia, badge, testo badge, fondo intestazione, sfondo]
        let (c, to, corner, shadows, bold, bleed, frame, panel): ([&str; 11], Option<&str>, f32, bool, bool, bool, f32, Option<f32>) = match self {
            Self::Moderno => (["#1E2A4A", "#475569", "#1F2937", "#3B6FD8", "#D6455D", "#D6455D", "#D5DAE3", "#4F46E5", "#FFFFFF", "#EEF0FF", "#F4F6FB"], Some("#6366F1"), 3.0, true, true, false, 0.0, Some(0.92)),
            Self::Editoriale => (["#111111", "#333333", "#111111", "#2B5C8A", "#B3261E", "#B3261E", "#CFCAC0", "#111111", "#FFFFFF", "#F0EDE6", "#FAF8F4"], None, 0.6, false, true, true, 0.0, None),
            Self::Caldo => (["#5A2E1B", "#8A5A44", "#3B2A22", "#C26A2D", "#B8352B", "#B8352B", "#E6D3BF", "#E07A3F", "#FFFFFF", "#FBE7D2", "#FFF6EC"], Some("#F2A65A"), 4.0, true, false, false, 1.6, Some(0.85)),
            Self::Minimal => (["#111827", "#6B7280", "#111827", "#4B6FA5", "#C0392B", "#C0392B", "#E5E7EB", "#FFFFFF", "#111827", "#F3F4F6", "#FFFFFF"], None, 1.5, false, false, false, 0.0, None),
        };
        s.title_color = c[0].into(); s.header_color = c[1].into(); s.text_color = c[2].into();
        s.saturday_color = c[3].into(); s.sunday_color = c[4].into(); s.holiday_color = c[5].into();
        s.grid_color = c[6].into(); s.banner_color = c[7].into(); s.banner_text_color = c[8].into(); s.header_bg_color = c[9].into();
        s.banner_gradient_to = to.map(String::from);
        if !matches!(s.background, Background::Image { .. }) { s.background = Background::Color(c[10].into()); }
        s.corner_mm = corner; s.shadows = shadows; s.bold_titles = bold; s.full_bleed = bleed; s.frame_mm = frame;
        match panel { Some(a) => { s.panel.enabled = true; s.panel.color = "#FFFFFF".into(); s.panel.alpha = a; } None => s.panel.enabled = false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Block {
    pub id: String,
    pub kind: BlockKind,
    pub rect_norm: RectNorm, // x,y,w,h normalized 0..1 (page)
    pub z: i32,
    /// Mese fisso 1..12; None = eredita/auto (usa mese pagina + month_offset).
    pub month: Option<u8>,
    /// Offset mesi rispetto al mese base (0=stesso). Usato per auto e per incolla/duplica.
    pub month_offset: i32,
    /// Offset anni rispetto all'anno globale (0=stesso).
    pub year_offset: i32,
    pub style: BlockStyle,
}
impl Default for Block {
    fn default() -> Self { Self { id: "b1".into(), kind: BlockKind::Photo, rect_norm: RectNorm { x:0.05,y:0.05,w:0.9,h:0.4 }, z:0, month: None, month_offset: 0, year_offset: 0, style: BlockStyle::default() } }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind { Photo, MonthGrid, MiniMonth, Text, Notes, Shape, Clipart }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextStyleKind { Normal, Bold, Italic, Pill, Banner, Ribbon }
impl Default for TextStyleKind { fn default() -> Self { Self::Normal } }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextStylePreset { None, Outline, Shadow3D, Gradient, Arc }
impl Default for TextStylePreset { fn default() -> Self { Self::None } }
impl TextStylePreset {
    pub fn label(self) -> &'static str {
        match self { Self::None=>crate::i18n::tr("fx.none"), Self::Outline=>crate::i18n::tr("fx.outline"), Self::Shadow3D=>crate::i18n::tr("fx.shadow"), Self::Gradient=>crate::i18n::tr("bg.gradient"), Self::Arc=>crate::i18n::tr("fx.arc") }
    }
    pub fn all() -> [Self;5] { [Self::None, Self::Outline, Self::Shadow3D, Self::Gradient, Self::Arc] }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign { Left, Center, Right }
impl Default for TextAlign { fn default() -> Self { Self::Center } }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GridMode { Grid, VerticalList, SplitRange }
impl Default for GridMode { fn default() -> Self { Self::Grid } }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct RectNorm { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Default for RectNorm { fn default() -> Self { Self { x:0.0,y:0.0,w:0.2,h:0.2 } } }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct BlockStyle {
    pub rounded: f32,  // mm
    pub border: f32,   // mm
    pub border_color: String,
    pub fill: Option<String>,
    pub text: String,
    pub text_color: String,
    pub font_size: f32, // mm-ish scale
    pub rot: f32,       // degrees (render)
    pub text_style: TextStyleKind,
    pub align: TextAlign,
    pub grid_mode: GridMode,
    pub day_start: u32,
    pub day_end: u32,
    pub text_preset: TextStylePreset,
    pub text_preset_color: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    /// Font del blocco; vuoto = font del progetto.
    pub font_path: String,
    /// Clipart: `builtin:<nome>` o percorso di un file SVG/PNG.
    pub clipart: String,
    pub opacity: f32,
}
impl Default for BlockStyle {
    fn default() -> Self {
        Self { rounded: 2.0, border: 0.0, border_color: "#333333".into(), fill: None, text: String::new(), text_color: "#111827".into(), font_size: 6.0, rot: 0.0,
            text_style: TextStyleKind::Normal, align: TextAlign::Center, grid_mode: GridMode::Grid, day_start: 1, day_end: 31,
            text_preset: TextStylePreset::None, text_preset_color: "#1F6AA5".into(),
            bold: false, italic: false, strike: false, font_path: String::new(),
            clipart: String::new(), opacity: 1.0 }
    }
}

pub fn default_custom_blocks() -> Vec<Block> {
    vec![
        Block { id:"photo1".into(), kind:BlockKind::Photo, rect_norm:RectNorm{x:0.05,y:0.05,w:0.90,h:0.42}, z:0, month: None, month_offset:0, year_offset:0,
            style: BlockStyle { rounded:2.0, border:0.0, fill:None, ..BlockStyle::default() } },
        Block { id:"title1".into(), kind:BlockKind::Text, rect_norm:RectNorm{x:0.05,y:0.48,w:0.90,h:0.07}, z:10, month: None, month_offset:0, year_offset:0,
            style: BlockStyle { text:"{{month}} {{year}}".into(), font_size:10.0, text_color:"#1F2937".into(), ..BlockStyle::default() } },
        Block { id:"grid1".into(), kind:BlockKind::MonthGrid, rect_norm:RectNorm{x:0.05,y:0.56,w:0.90,h:0.38}, z:5, month: None, month_offset:0, year_offset:0,
            style: BlockStyle { rounded:1.0, border:0.4, border_color:"#9CA3AF".into(), fill:Some("#FFFFFFCC".into()), ..BlockStyle::default() } },
    ]
}
