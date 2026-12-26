//! Varianti parete/tavolo/organizer/tascabili: layout descritti come dati, un solo renderer.
use crate::calendar::{add_months, build_holidays, build_month_grid, month_name, weekday_headers};
use crate::config::{AppConfig, CalendarKind, PhotoSlotPreset, Template};
use crate::render::monthly::{self, SlotRect};
use crate::render::util::*;
use ab_glyph::FontArc;
use anyhow::Result;
use chrono::{Datelike, Duration, NaiveDate};
use image::{Rgba, RgbaImage};

#[derive(Clone, Copy, PartialEq)]
pub enum Cat { Parete, Tavolo, Organizer, Tascabile, Poster }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Theme { Std, Pastel, Dark, Mono, Bicolor, Neon, Tinta(u8), Multi(u8) }
type R = [f32; 4]; // x, y, w, h relativi all'area contenuto

#[derive(Clone, Copy, Debug)]
pub enum El {
    Photo(R),
    Title(R),
    /// griglia del mese (offset in mesi)
    Grid(R, i32),
    /// elenco verticale dei giorni
    List(R, i32),
    /// 12 mesi in N colonne (true = ordine per colonne)
    Year(R, u32, bool),
    Minis(R),
    Strip(R),
    Lines(R, &'static str, u32),
    Holidays(R),
    Moon(R),
    Promo(R),
    Week(R),
    Hours(R),
    /// mesi `da..da+n` in N colonne
    Months(R, u32, u32, u32),
    /// foto con bordo bianco, ruotata di N gradi
    Polaroid(R, f32),
    Badge(R),
    Quote(R),
    /// decorazioni procedurali
    Map(R),
    Flowers,
    Frame(f32),
    /// titolo su fascia scura
    DarkTitle(R),
    /// tabella Giorno/Nota
    Table(R, u32),
    /// 12 mesi con fasi lunari
    LunarYear(R, u32),
    /// 12 mesi in riquadri dai bordi colorati
    ColorYear(R, u32),
    /// 12 card-mese con testata colorata e ombra
    Cards(R, u32),
    /// 4 trimestri con testata propria
    Quarters(R),
    /// triangoli angolari a tutta pagina
    Geo,
    /// festoni in testa
    Bunting,
}
use El::*;

impl El {
    /// Riquadro normalizzato dell'elemento, se ne ha uno.
    #[cfg(test)]
    pub fn rect(&self) -> Option<R> {
        match *self {
            Photo(r) | Title(r) | Grid(r, _) | List(r, _) | Year(r, ..) | Minis(r) | Strip(r) | Lines(r, ..) | Holidays(r)
            | Moon(r) | Promo(r) | Week(r) | Hours(r) | Months(r, ..) | Polaroid(r, _) | Badge(r) | Quote(r) | Map(r)
            | DarkTitle(r) | Table(r, _) | LunarYear(r, _) | ColorYear(r, _) | Cards(r, _) | Quarters(r) => Some(r),
            Flowers | Frame(_) | Geo | Bunting => None,
        }
    }
}
use crate::render::tinte::{Palette, PALETTES};
use crate::render::multi::{Scheme, SCHEMES};
use imageproc::{drawing::draw_polygon_mut, point::Point};

pub struct Spec {
    pub t: Template,
    pub label: &'static str,
    pub hint: &'static str,
    pub cat: Cat,
    pub size: (f32, f32),
    pub theme: Theme,
    pub annual: bool,
    /// mesi coperti da ogni foglio
    pub step: u32,
    pub front: &'static [El],
    pub back: &'static [El],
}

macro_rules! spec {
    ($t:ident, $label:literal, $hint:literal, $cat:ident, $w:literal x $h:literal, $th:expr, $annual:literal, $step:literal, $front:expr, $back:expr) => {
        Spec { t: Template::$t, label: $label, hint: $hint, cat: Cat::$cat, size: ($w, $h), theme: { #[allow(unused_imports)] use Theme::*; $th }, annual: $annual, step: $step, front: $front, back: $back }
    };
}

const TITLE: El = Title([0.0, 0.0, 1.0, 0.11]);
const BODY: R = [0.0, 0.13, 1.0, 0.87];

pub static SPECS: [Spec; 201] = [
    spec!(PareteFotoTopClean, "Parete · foto top clean", "foto ampia, griglia pulita", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.52]), Title([0.0, 0.53, 1.0, 0.07]), Grid([0.0, 0.61, 1.0, 0.39], 0)], &[]),
    spec!(PareteSplitFotoMese, "Parete · split foto/mese", "foto e mese affiancati", Parete, 297.0 x 210.0, Std, false, 1,
        &[Photo([0.0, 0.0, 0.48, 1.0]), Title([0.5, 0.0, 0.5, 0.12]), Grid([0.5, 0.14, 0.5, 0.86], 0)], &[]),
    spec!(PareteOlandeseCompatto, "Parete · olandese compatto", "3 mesi in colonna, ricorrenze", Parete, 297.0 x 210.0, Std, false, 3,
        &[TITLE, List([0.0, 0.13, 0.32, 0.87], 0), List([0.34, 0.13, 0.32, 0.87], 1), List([0.68, 0.13, 0.32, 0.87], 2)], &[]),
    spec!(PareteBordoPromo, "Parete · bordo promo", "note rapide e fascia promo", Parete, 210.0 x 297.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 1.0, 0.59], 0), Lines([0.0, 0.74, 1.0, 0.14], "Note", 3), Promo([0.0, 0.9, 1.0, 0.1])], &[]),
    spec!(PareteLunaMarea, "Parete · luna e sole", "fasi lunari, alba/tramonto", Parete, 210.0 x 297.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 1.0, 0.79], 0), Moon([0.0, 0.93, 1.0, 0.07])], &[]),
    spec!(PareteEditorialeScuro, "Parete · editoriale scuro", "header scuro, contrasto alto", Parete, 210.0 x 297.0, Dark, false, 1,
        &[Title([0.0, 0.0, 1.0, 0.2]), Grid([0.0, 0.22, 1.0, 0.78], 0)], &[]),

    spec!(TavoloTriangoloClassico, "Tavolo · triangolo", "fronte foto, retro griglia e mini", Tavolo, 210.0 x 148.0, Std, false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.84]), Title([0.0, 0.86, 1.0, 0.14])],
        &[TITLE, Grid([0.0, 0.13, 0.72, 0.87], 0), Minis([0.74, 0.13, 0.26, 0.87])]),
    spec!(TavoloFotoQuadrata, "Tavolo · foto quadrata", "cornice quadrata + griglia", Tavolo, 148.0 x 210.0, Std, false, 1,
        &[Photo([0.1, 0.0, 0.8, 0.539]), Title([0.0, 0.55, 1.0, 0.07]), Grid([0.0, 0.63, 1.0, 0.37], 0)], &[]),
    spec!(TavoloMemoRighe, "Tavolo · memo a righe", "griglia ridotta + appunti", Tavolo, 210.0 x 148.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 0.58, 0.87], 0), Lines([0.61, 0.13, 0.39, 0.87], "Appunti", 11)], &[]),
    spec!(TavoloDoppioCollage, "Tavolo · doppio collage", "2 foto + barra giorni", Tavolo, 210.0 x 148.0, Std, false, 1,
        &[Photo([0.0, 0.0, 0.495, 0.62]), Photo([0.505, 0.0, 0.495, 0.62]), Title([0.0, 0.64, 1.0, 0.12]), Strip([0.0, 0.79, 1.0, 0.21])], &[]),
    spec!(TavoloMinimalPastello, "Tavolo · minimal pastello", "pastello + numeri settimana", Tavolo, 210.0 x 148.0, Pastel, false, 1,
        &[TITLE, Grid(BODY, 0)], &[]),
    spec!(TavoloAgendaUfficio, "Tavolo · agenda ufficio", "numeri grandi + festività", Tavolo, 210.0 x 148.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 0.72, 0.87], 0), Holidays([0.74, 0.13, 0.26, 0.87])], &[]),

    spec!(OrganizerSettimanaOrizz, "Organizer · settimana", "1 pag a settimana, 2 fasce", Organizer, 297.0 x 210.0, Std, false, 1,
        &[TITLE, Week(BODY)], &[]),
    spec!(OrganizerBlocchiOre, "Organizer · blocchi ore", "mattina/pomeriggio + priorità", Organizer, 297.0 x 210.0, Std, false, 1,
        &[TITLE, Hours([0.0, 0.13, 0.68, 0.87]), Lines([0.71, 0.13, 0.29, 0.38], "Priorità", 5), Grid([0.71, 0.54, 0.29, 0.46], 0)], &[]),
    spec!(OrganizerMensileNote, "Organizer · mese e note", "mese + checklist e obiettivi", Organizer, 297.0 x 210.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 0.7, 0.87], 0), Lines([0.72, 0.13, 0.28, 0.43], "☐ Checklist", 8), Lines([0.72, 0.58, 0.28, 0.42], "Obiettivi", 6)], &[]),
    spec!(OrganizerBimestre, "Organizer · bimestre", "2 mesi affiancati", Organizer, 297.0 x 210.0, Std, false, 2,
        &[TITLE, Grid([0.0, 0.13, 0.49, 0.87], 0), Grid([0.51, 0.13, 0.49, 0.87], 1)], &[]),
    spec!(OrganizerProgetti, "Organizer · progetti", "griglia, scadenze, KPI", Organizer, 297.0 x 210.0, Std, false, 1,
        &[TITLE, Grid([0.0, 0.13, 0.62, 0.61], 0), Lines([0.65, 0.13, 0.35, 0.61], "Scadenze", 10),
          Lines([0.0, 0.77, 0.32, 0.23], "KPI 1", 3), Lines([0.34, 0.77, 0.32, 0.23], "KPI 2", 3), Lines([0.68, 0.77, 0.32, 0.23], "KPI 3", 3)], &[]),
    spec!(OrganizerPulitoA5, "Organizer · pulito A5", "elenco giorni leggibile", Organizer, 148.0 x 210.0, Std, false, 1,
        &[TITLE, List(BODY, 0)], &[]),

    spec!(PocketWalletCard, "Tascabile · wallet card", "tessera 12 mesi", Tascabile, 85.0 x 55.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.13]), Year([0.0, 0.14, 1.0, 0.86], 6, false)], &[]),
    spec!(PocketPiega3Ante, "Tascabile · 3 ante", "fronte/retro, 4 mesi per anta", Tascabile, 255.0 x 180.0, Std, true, 1,
        &[Year([0.0, 0.0, 1.0, 1.0], 3, true)],
        &[Title([0.0, 0.0, 0.32, 1.0]), Holidays([0.34, 0.0, 0.66, 1.0])]),
    spec!(PocketAnnoFeste, "Tascabile · anno e feste", "anno + festività", Tascabile, 105.0 x 148.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.09, 1.0, 0.61], 3, false), Holidays([0.0, 0.72, 1.0, 0.28])], &[]),
    spec!(PocketMicroFoto, "Tascabile · micro foto", "mini foto, alto contrasto", Tascabile, 55.0 x 85.0, Mono, true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.28]), Title([0.0, 0.29, 1.0, 0.07]), Year([0.0, 0.37, 1.0, 0.63], 3, false)], &[]),
    spec!(PocketBicolore, "Tascabile · bicolore", "testata colorata", Tascabile, 85.0 x 55.0, Bicolor, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.17]), Year([0.0, 0.19, 1.0, 0.81], 4, false)], &[]),
    spec!(PocketMonoUfficio, "Tascabile · mono ufficio", "bianco/nero, stampa veloce", Tascabile, 148.0 x 105.0, Mono, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Year([0.0, 0.12, 1.0, 0.88], 4, false)], &[]),

    spec!(Poster2x2, "Poster · collage 2×2", "4 foto + anno", Poster, 297.0 x 420.0, Std, true, 1,
        &[Photo([0.0000, 0.0000, 0.4940, 0.2440]), Photo([0.5060, 0.0000, 0.4940, 0.2440]), Photo([0.0000, 0.2560, 0.4940, 0.2440]), Photo([0.5060, 0.2560, 0.4940, 0.2440]), Title([0.0, 0.51, 1.0, 0.06]), Year([0.0, 0.58, 1.0, 0.42], 4, false)], &[]),
    spec!(Poster3x3, "Poster · collage 3×3", "9 foto + anno", Poster, 297.0 x 420.0, Std, true, 1,
        &[Photo([0.0000, 0.0000, 0.3267, 0.1767]), Photo([0.3367, 0.0000, 0.3267, 0.1767]), Photo([0.6733, 0.0000, 0.3267, 0.1767]), Photo([0.0000, 0.1867, 0.3267, 0.1767]), Photo([0.3367, 0.1867, 0.3267, 0.1767]), Photo([0.6733, 0.1867, 0.3267, 0.1767]), Photo([0.0000, 0.3733, 0.3267, 0.1767]), Photo([0.3367, 0.3733, 0.3267, 0.1767]), Photo([0.6733, 0.3733, 0.3267, 0.1767]), Title([0.0, 0.56, 1.0, 0.05]), Year([0.0, 0.62, 1.0, 0.38], 4, false)], &[]),
    spec!(PosterMosaico, "Poster · mosaico stretto", "7 foto senza spazi ampi", Poster, 297.0 x 420.0, Std, true, 1,
        &[Photo([0.0, 0.0, 0.64, 0.34]), Photo([0.645, 0.0, 0.355, 0.1675]), Photo([0.645, 0.1725, 0.355, 0.1675]), Photo([0.0000, 0.3450, 0.2462, 0.1550]), Photo([0.2512, 0.3450, 0.2462, 0.1550]), Photo([0.5025, 0.3450, 0.2462, 0.1550]), Photo([0.7537, 0.3450, 0.2462, 0.1550]), Title([0.0, 0.51, 1.0, 0.06]), Year([0.0, 0.58, 1.0, 0.42], 4, false)], &[]),
    spec!(PosterStrip, "Poster · strip laterale", "4 foto in colonna", Poster, 420.0 x 297.0, Std, true, 1,
        &[Photo([0.0000, 0.0000, 0.2400, 0.2410]), Photo([0.0000, 0.2530, 0.2400, 0.2410]), Photo([0.0000, 0.5060, 0.2400, 0.2410]), Photo([0.0000, 0.7590, 0.2400, 0.2410]), Title([0.27, 0.0, 0.73, 0.1]), Year([0.27, 0.12, 0.73, 0.88], 4, false)], &[]),
    spec!(PosterBadge, "Poster · collage con badge", "5 foto, anno in evidenza", Poster, 297.0 x 420.0, Std, true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.3]), Photo([0.0000, 0.3100, 0.2425, 0.1700]), Photo([0.2525, 0.3100, 0.2425, 0.1700]), Photo([0.5050, 0.3100, 0.2425, 0.1700]), Photo([0.7575, 0.3100, 0.2425, 0.1700]), Badge([0.38, 0.215, 0.24, 0.17]), Year([0.0, 0.51, 1.0, 0.49], 3, false)], &[]),
    spec!(PosterPolaroid, "Poster · polaroid sfalsate", "5 polaroid inclinate", Poster, 297.0 x 420.0, Std, true, 1,
        &[Polaroid([0.02, 0.02, 0.34, 0.24], -7.0), Polaroid([0.33, 0.04, 0.34, 0.24], 4.0), Polaroid([0.64, 0.01, 0.34, 0.24], -3.0), Polaroid([0.14, 0.24, 0.34, 0.24], 5.0), Polaroid([0.52, 0.25, 0.34, 0.24], -6.0), Title([0.0, 0.51, 1.0, 0.06]), Year([0.0, 0.58, 1.0, 0.42], 4, false)], &[]),
    spec!(PosterCornice, "Poster · cornice colorata", "bordo spesso, foto singola", Poster, 297.0 x 420.0, Std, true, 1,
        &[Frame(12.0), Photo([0.0, 0.0, 1.0, 0.45]), Title([0.0, 0.46, 1.0, 0.07]), Year([0.0, 0.54, 1.0, 0.46], 3, false)], &[]),
    spec!(PosterFotoTop, "Poster · foto in alto", "foto a tutta larghezza", Poster, 297.0 x 420.0, Std, true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.58]), Title([0.0, 0.59, 1.0, 0.06]), Year([0.0, 0.66, 1.0, 0.34], 4, false)], &[]),
    spec!(PosterMesiLati, "Poster · mesi ai lati", "foto centrale, 6+6 mesi", Poster, 420.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.1]), Months([0.0, 0.12, 0.2, 0.88], 1, 6, 1), Photo([0.22, 0.12, 0.56, 0.88]), Months([0.8, 0.12, 0.2, 0.88], 7, 6, 1)], &[]),
    spec!(PosterFotoBasso, "Poster · foto in basso", "anno sopra, riquadro foto sotto", Poster, 297.0 x 420.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.07]), Year([0.0, 0.08, 1.0, 0.52], 3, false), Photo([0.0, 0.62, 1.0, 0.38])], &[]),
    spec!(PosterNeon, "Poster · neon scuro", "alto contrasto", Poster, 297.0 x 420.0, Neon, true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.33]), Title([0.0, 0.34, 1.0, 0.11]), Year([0.0, 0.47, 1.0, 0.53], 3, false)], &[]),
    spec!(PosterFloreale, "Poster · pastello floreale", "fiori e tinte tenui", Poster, 297.0 x 420.0, Pastel, true, 1,
        &[Flowers, Title([0.0, 0.03, 1.0, 0.08]), Photo([0.15, 0.13, 0.7, 0.32]), Year([0.04, 0.48, 0.92, 0.48], 3, false)], &[]),
    spec!(PosterCitazione, "Poster · citazione", "frase grande in alto", Poster, 297.0 x 420.0, Std, true, 1,
        &[Quote([0.0, 0.0, 1.0, 0.24]), Photo([0.0, 0.25, 1.0, 0.27]), Title([0.0, 0.53, 1.0, 0.05]), Year([0.0, 0.59, 1.0, 0.41], 4, false)], &[]),
    spec!(PosterMappa, "Poster · mappa viaggi", "mappa stilizzata + foto", Poster, 297.0 x 420.0, Std, true, 1,
        &[Map([0.0, 0.0, 1.0, 0.45]), Polaroid([0.03, 0.04, 0.27, 0.18], -5.0), Polaroid([0.69, 0.22, 0.27, 0.18], 6.0), Title([0.0, 0.46, 1.0, 0.06]), Year([0.0, 0.53, 1.0, 0.47], 4, false)], &[]),
    spec!(PosterNote, "Poster · note laterali", "anno + riquadro note", Poster, 420.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 0.73, 0.1]), Year([0.0, 0.12, 0.73, 0.88], 4, false), Photo([0.76, 0.0, 0.24, 0.35]), Lines([0.76, 0.38, 0.24, 0.62], "Note", 16)], &[]),
    spec!(PosterTrittico, "Poster · trittico", "3 foto verticali", Poster, 420.0 x 297.0, Std, true, 1,
        &[Photo([0.0000, 0.0000, 0.3253, 0.4800]), Photo([0.3373, 0.0000, 0.3253, 0.4800]), Photo([0.6747, 0.0000, 0.3253, 0.4800]), Title([0.0, 0.49, 1.0, 0.08]), Year([0.0, 0.58, 1.0, 0.42], 6, false)], &[]),
    spec!(PosterPanorama, "Poster · panorama affiancato", "grande foto a sinistra", Poster, 420.0 x 297.0, Std, true, 1,
        &[Photo([0.0, 0.0, 0.55, 1.0]), Title([0.57, 0.0, 0.43, 0.1]), Year([0.57, 0.12, 0.43, 0.88], 3, false)], &[]),
    spec!(PosterMinimalBN, "Poster · minimal B/N", "foto piccola, tanto bianco", Poster, 297.0 x 420.0, Mono, true, 1,
        &[Title([0.0, 0.02, 1.0, 0.1]), Photo([0.2, 0.15, 0.6, 0.25]), Year([0.0, 0.45, 1.0, 0.55], 3, false)], &[]),

    spec!(PareteFotoMini, "Parete · foto top e mini mesi", "foto, griglia e mesi vicini", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.55]), Title([0.0, 0.56, 1.0, 0.07]), Grid([0.0, 0.64, 0.74, 0.36], 0), Minis([0.76, 0.64, 0.24, 0.36])], &[]),
    spec!(PareteSplitDestra, "Parete · split orizzontale", "griglia a sinistra, foto a destra", Parete, 420.0 x 297.0, Std, false, 1,
        &[Title([0.0, 0.0, 0.52, 0.1]), Grid([0.0, 0.12, 0.52, 0.7], 0), Lines([0.0, 0.84, 0.52, 0.16], "Note", 2), Photo([0.55, 0.0, 0.45, 1.0])], &[]),
    spec!(PareteCollage4, "Parete · collage 2×2", "4 foto + griglia", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 0.495, 0.27]), Photo([0.505, 0.0, 0.495, 0.27]), Photo([0.0, 0.275, 0.495, 0.27]), Photo([0.505, 0.275, 0.495, 0.27]), Title([0.0, 0.555, 1.0, 0.07]), Grid([0.0, 0.635, 1.0, 0.365], 0)], &[]),
    spec!(PareteCornicePastello, "Parete · cornice pastello", "bordo rosa, celle pastello", Parete, 210.0 x 297.0, Pastel, false, 1,
        &[Frame(12.0), Photo([0.0, 0.0, 1.0, 0.45]), Title([0.0, 0.46, 1.0, 0.08]), Grid([0.0, 0.56, 1.0, 0.44], 0)], &[]),
    spec!(PareteTestataScura, "Parete · testata scura", "fascia scura tra foto e mese", Parete, 210.0 x 297.0, Std, false, 1,
        &[DarkTitle([0.0, 0.0, 1.0, 0.14]), Photo([0.0, 0.15, 1.0, 0.42]), Grid([0.0, 0.59, 1.0, 0.41], 0)], &[]),
    spec!(PareteFotoPromo, "Parete · fascia promo", "foto, mese e promo", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.43, 1.0, 0.07]), Grid([0.0, 0.51, 1.0, 0.37], 0), Promo([0.0, 0.9, 1.0, 0.1])], &[]),
    spec!(PareteTreStrisce, "Parete · 3 foto a strisce", "tre foto verticali", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 0.325, 0.5]), Photo([0.3375, 0.0, 0.325, 0.5]), Photo([0.675, 0.0, 0.325, 0.5]), Title([0.0, 0.51, 1.0, 0.07]), Grid([0.0, 0.59, 1.0, 0.41], 0)], &[]),
    spec!(PareteRetroCopertina, "Parete · copertina + griglia", "fronte foto, retro mese", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.88]), Title([0.0, 0.9, 1.0, 0.1])], &[Title([0.0, 0.0, 1.0, 0.1]), Grid([0.0, 0.12, 1.0, 0.88], 0)]),
    spec!(PareteRetroPolaroid, "Parete · polaroid fronte/retro", "polaroid, poi griglia", Parete, 210.0 x 297.0, Pastel, false, 1,
        &[Polaroid([0.04, 0.03, 0.6, 0.4], -6.0), Polaroid([0.36, 0.42, 0.6, 0.4], 5.0), Title([0.0, 0.88, 1.0, 0.1])], &[Title([0.0, 0.0, 1.0, 0.1]), Grid([0.0, 0.12, 1.0, 0.62], 0), Minis([0.25, 0.76, 0.5, 0.24])]),
    spec!(PareteRetroTabella, "Parete · verticale + tabella", "foto, poi griglia e note", Parete, 210.0 x 297.0, Std, false, 1,
        &[Photo([0.08, 0.0, 0.84, 1.0])], &[Title([0.0, 0.0, 1.0, 0.09]), Grid([0.0, 0.11, 1.0, 0.48], 0), Table([0.0, 0.62, 1.0, 0.38], 10)]),
    spec!(PareteRetroOlandese, "Parete · olandese 3 colonne", "foto, poi 3 mesi a elenco", Parete, 297.0 x 210.0, Std, false, 3,
        &[Photo([0.0, 0.0, 1.0, 1.0])], &[Title([0.0, 0.0, 1.0, 0.1]), List([0.0000, 0.12, 0.32, 0.88], 0), List([0.3400, 0.12, 0.32, 0.88], 1), List([0.6800, 0.12, 0.32, 0.88], 2)]),
    spec!(PareteRetroCollage, "Parete · collage + griglia", "fronte 4 foto, retro mese", Parete, 297.0 x 210.0, Std, false, 1,
        &[Photo([0.0, 0.0, 0.495, 0.49]), Photo([0.505, 0.0, 0.495, 0.49]), Photo([0.0, 0.51, 0.495, 0.49]), Photo([0.505, 0.51, 0.495, 0.49])], &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.87], 0)]),
    spec!(PareteAnnoOlandese, "Parete · anno olandese", "12 mesi a elenco", Parete, 420.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.07]), List([0.0000, 0.09, 0.16, 0.45], 0), List([0.1680, 0.09, 0.16, 0.45], 1), List([0.3360, 0.09, 0.16, 0.45], 2), List([0.5040, 0.09, 0.16, 0.45], 3), List([0.6720, 0.09, 0.16, 0.45], 4), List([0.8400, 0.09, 0.16, 0.45], 5), List([0.0000, 0.55, 0.16, 0.45], 6), List([0.1680, 0.55, 0.16, 0.45], 7), List([0.3360, 0.55, 0.16, 0.45], 8), List([0.5040, 0.55, 0.16, 0.45], 9), List([0.6720, 0.55, 0.16, 0.45], 10), List([0.8400, 0.55, 0.16, 0.45], 11)], &[]),
    spec!(PareteAnnoLunario, "Parete · lunario annuale", "fasi lunari su 12 mesi", Parete, 210.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.07]), LunarYear([0.0, 0.09, 1.0, 0.91], 3)], &[]),
    spec!(PareteAnnoUfficio, "Parete · agenda ufficio", "anno, festività e note", Parete, 420.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.1, 0.72, 0.9], 4, false), Holidays([0.74, 0.1, 0.26, 0.48]), Lines([0.74, 0.62, 0.26, 0.38], "Note", 9)], &[]),
    spec!(PareteAnnoColori, "Parete · anno a bordi colorati", "un colore per mese", Parete, 210.0 x 297.0, Std, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), ColorYear([0.0, 0.11, 1.0, 0.89], 3)], &[]),
    spec!(PareteAnnoContrasto, "Parete · anno alto contrasto", "bianco/nero", Parete, 420.0 x 297.0, Mono, true, 1,
        &[Title([0.0, 0.0, 1.0, 0.1]), Year([0.0, 0.12, 1.0, 0.88], 4, false)], &[]),
    spec!(PareteAnnoFoto, "Parete · anno con foto", "foto a sinistra, 12 mesi", Parete, 420.0 x 297.0, Std, true, 1,
        &[Photo([0.0, 0.0, 0.4, 1.0]), Title([0.42, 0.0, 0.58, 0.09]), Year([0.42, 0.11, 0.58, 0.89], 3, false)], &[]),

    spec!(TintaPosterPrimavera, "Poster · primavera", "palette primavera", Poster, 297.0 x 420.0, Tinta(0), true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.43, 1.0, 0.07]), Year([0.0, 0.52, 1.0, 0.48], 4, false)], &[]),
    spec!(TintaPosterEstate, "Poster · estate", "palette estate", Poster, 297.0 x 420.0, Tinta(1), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.1, 1.0, 0.56], 3, false), Photo([0.0, 0.68, 1.0, 0.32])], &[]),
    spec!(TintaPosterAutunno, "Poster · autunno", "palette autunno", Poster, 297.0 x 420.0, Tinta(2), true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.43, 1.0, 0.07]), Year([0.0, 0.52, 1.0, 0.48], 4, false)], &[]),
    spec!(TintaPosterInverno, "Poster · inverno", "palette inverno", Poster, 297.0 x 420.0, Tinta(3), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.1, 1.0, 0.56], 3, false), Photo([0.0, 0.68, 1.0, 0.32])], &[]),
    spec!(TintaPosterLilla, "Poster · lilla pastello", "palette lilla pastello", Poster, 297.0 x 420.0, Tinta(4), true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.43, 1.0, 0.07]), Year([0.0, 0.52, 1.0, 0.48], 4, false)], &[]),
    spec!(TintaPosterFesta, "Poster · festa floreale", "palette festa floreale", Poster, 297.0 x 420.0, Tinta(5), true, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.1, 1.0, 0.56], 3, false), Photo([0.0, 0.68, 1.0, 0.32])], &[]),
    spec!(TintaPosterNeon, "Poster · neon", "palette neon", Poster, 297.0 x 420.0, Tinta(6), true, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.43, 1.0, 0.07]), Year([0.0, 0.52, 1.0, 0.48], 4, false)], &[]),
    spec!(TintaPosterBicolore, "Poster · bicolore", "palette bicolore", Poster, 297.0 x 420.0, Tinta(7), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Year([0.0, 0.1, 1.0, 0.56], 3, false), Photo([0.0, 0.68, 1.0, 0.32])], &[]),
    spec!(TintaParetePrimavera, "Parete · primavera", "palette primavera", Parete, 210.0 x 297.0, Tinta(0), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.46]), Title([0.0, 0.47, 1.0, 0.08]), Grid([0.0, 0.57, 1.0, 0.43], 0)], &[]),
    spec!(TintaPareteEstate, "Parete · estate", "palette estate", Parete, 210.0 x 297.0, Tinta(1), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.64], 0), Lines([0.0, 0.8, 1.0, 0.2], "Note", 4)], &[]),
    spec!(TintaPareteAutunno, "Parete · autunno", "palette autunno", Parete, 210.0 x 297.0, Tinta(2), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.46]), Title([0.0, 0.47, 1.0, 0.08]), Grid([0.0, 0.57, 1.0, 0.43], 0)], &[]),
    spec!(TintaPareteInverno, "Parete · inverno", "palette inverno", Parete, 210.0 x 297.0, Tinta(3), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.64], 0), Lines([0.0, 0.8, 1.0, 0.2], "Note", 4)], &[]),
    spec!(TintaPareteLilla, "Parete · lilla pastello", "palette lilla pastello", Parete, 210.0 x 297.0, Tinta(4), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.46]), Title([0.0, 0.47, 1.0, 0.08]), Grid([0.0, 0.57, 1.0, 0.43], 0)], &[]),
    spec!(TintaPareteFesta, "Parete · festa floreale", "palette festa floreale", Parete, 210.0 x 297.0, Tinta(5), false, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.64], 0), Lines([0.0, 0.8, 1.0, 0.2], "Note", 4)], &[]),
    spec!(TintaPareteNeon, "Parete · neon", "palette neon", Parete, 210.0 x 297.0, Tinta(6), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.46]), Title([0.0, 0.47, 1.0, 0.08]), Grid([0.0, 0.57, 1.0, 0.43], 0)], &[]),
    spec!(TintaPareteBicolore, "Parete · bicolore", "palette bicolore", Parete, 210.0 x 297.0, Tinta(7), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.64], 0), Lines([0.0, 0.8, 1.0, 0.2], "Note", 4)], &[]),
    spec!(TintaTavoloPrimavera, "Tavolo · primavera", "palette primavera", Tavolo, 210.0 x 148.0, Tinta(0), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 0.72, 0.85], 0), Minis([0.74, 0.15, 0.26, 0.85])], &[]),
    spec!(TintaTavoloEstate, "Tavolo · estate", "palette estate", Tavolo, 210.0 x 148.0, Tinta(1), false, 1,
        &[Photo([0.0, 0.0, 0.42, 1.0]), Title([0.44, 0.0, 0.56, 0.14]), Grid([0.44, 0.16, 0.56, 0.84], 0)], &[]),
    spec!(TintaTavoloAutunno, "Tavolo · autunno", "palette autunno", Tavolo, 210.0 x 148.0, Tinta(2), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 0.72, 0.85], 0), Minis([0.74, 0.15, 0.26, 0.85])], &[]),
    spec!(TintaTavoloInverno, "Tavolo · inverno", "palette inverno", Tavolo, 210.0 x 148.0, Tinta(3), false, 1,
        &[Photo([0.0, 0.0, 0.42, 1.0]), Title([0.44, 0.0, 0.56, 0.14]), Grid([0.44, 0.16, 0.56, 0.84], 0)], &[]),
    spec!(TintaTavoloLilla, "Tavolo · lilla pastello", "palette lilla pastello", Tavolo, 210.0 x 148.0, Tinta(4), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 0.72, 0.85], 0), Minis([0.74, 0.15, 0.26, 0.85])], &[]),
    spec!(TintaTavoloFesta, "Tavolo · festa floreale", "palette festa floreale", Tavolo, 210.0 x 148.0, Tinta(5), false, 1,
        &[Flowers, Photo([0.0, 0.0, 0.42, 1.0]), Title([0.44, 0.0, 0.56, 0.14]), Grid([0.44, 0.16, 0.56, 0.84], 0)], &[]),
    spec!(TintaTavoloNeon, "Tavolo · neon", "palette neon", Tavolo, 210.0 x 148.0, Tinta(6), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 0.72, 0.85], 0), Minis([0.74, 0.15, 0.26, 0.85])], &[]),
    spec!(TintaTavoloBicolore, "Tavolo · bicolore", "palette bicolore", Tavolo, 210.0 x 148.0, Tinta(7), false, 1,
        &[Photo([0.0, 0.0, 0.42, 1.0]), Title([0.44, 0.0, 0.56, 0.14]), Grid([0.44, 0.16, 0.56, 0.84], 0)], &[]),
    spec!(TintaOrganizerPrimavera, "Organizer · primavera", "palette primavera", Organizer, 297.0 x 210.0, Tinta(0), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 0.7, 0.87], 0), Lines([0.72, 0.13, 0.28, 0.87], "☐ Da fare", 14)], &[]),
    spec!(TintaOrganizerEstate, "Organizer · estate", "palette estate", Organizer, 297.0 x 210.0, Tinta(1), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Hours([0.0, 0.13, 0.68, 0.87]), Lines([0.71, 0.13, 0.29, 0.4], "Priorità", 5), Grid([0.71, 0.56, 0.29, 0.44], 0)], &[]),
    spec!(TintaOrganizerAutunno, "Organizer · autunno", "palette autunno", Organizer, 297.0 x 210.0, Tinta(2), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 0.7, 0.87], 0), Lines([0.72, 0.13, 0.28, 0.87], "☐ Da fare", 14)], &[]),
    spec!(TintaOrganizerInverno, "Organizer · inverno", "palette inverno", Organizer, 297.0 x 210.0, Tinta(3), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Hours([0.0, 0.13, 0.68, 0.87]), Lines([0.71, 0.13, 0.29, 0.4], "Priorità", 5), Grid([0.71, 0.56, 0.29, 0.44], 0)], &[]),
    spec!(TintaOrganizerLilla, "Organizer · lilla pastello", "palette lilla pastello", Organizer, 297.0 x 210.0, Tinta(4), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 0.7, 0.87], 0), Lines([0.72, 0.13, 0.28, 0.87], "☐ Da fare", 14)], &[]),
    spec!(TintaOrganizerFesta, "Organizer · festa floreale", "palette festa floreale", Organizer, 297.0 x 210.0, Tinta(5), false, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.11]), Hours([0.0, 0.13, 0.68, 0.87]), Lines([0.71, 0.13, 0.29, 0.4], "Priorità", 5), Grid([0.71, 0.56, 0.29, 0.44], 0)], &[]),
    spec!(TintaOrganizerNeon, "Organizer · neon", "palette neon", Organizer, 297.0 x 210.0, Tinta(6), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 0.7, 0.87], 0), Lines([0.72, 0.13, 0.28, 0.87], "☐ Da fare", 14)], &[]),
    spec!(TintaOrganizerBicolore, "Organizer · bicolore", "palette bicolore", Organizer, 297.0 x 210.0, Tinta(7), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Hours([0.0, 0.13, 0.68, 0.87]), Lines([0.71, 0.13, 0.29, 0.4], "Priorità", 5), Grid([0.71, 0.56, 0.29, 0.44], 0)], &[]),
    spec!(TintaTascabilePrimavera, "Tascabile · primavera", "palette primavera", Tascabile, 85.0 x 55.0, Tinta(0), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.16]), Year([0.0, 0.18, 1.0, 0.82], 6, false)], &[]),
    spec!(TintaTascabileEstate, "Tascabile · estate", "palette estate", Tascabile, 105.0 x 148.0, Tinta(1), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), Year([0.0, 0.11, 1.0, 0.89], 3, false)], &[]),
    spec!(TintaTascabileAutunno, "Tascabile · autunno", "palette autunno", Tascabile, 85.0 x 55.0, Tinta(2), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.16]), Year([0.0, 0.18, 1.0, 0.82], 6, false)], &[]),
    spec!(TintaTascabileInverno, "Tascabile · inverno", "palette inverno", Tascabile, 105.0 x 148.0, Tinta(3), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), Year([0.0, 0.11, 1.0, 0.89], 3, false)], &[]),
    spec!(TintaTascabileLilla, "Tascabile · lilla pastello", "palette lilla pastello", Tascabile, 85.0 x 55.0, Tinta(4), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.16]), Year([0.0, 0.18, 1.0, 0.82], 6, false)], &[]),
    spec!(TintaTascabileFesta, "Tascabile · festa floreale", "palette festa floreale", Tascabile, 105.0 x 148.0, Tinta(5), true, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.09]), Year([0.0, 0.11, 1.0, 0.89], 3, false)], &[]),
    spec!(TintaTascabileNeon, "Tascabile · neon", "palette neon", Tascabile, 85.0 x 55.0, Tinta(6), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.16]), Year([0.0, 0.18, 1.0, 0.82], 6, false)], &[]),
    spec!(TintaTascabileBicolore, "Tascabile · bicolore", "palette bicolore", Tascabile, 105.0 x 148.0, Tinta(7), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), Year([0.0, 0.11, 1.0, 0.89], 3, false)], &[]),

    spec!(PosterMultiCard, "Poster · card arcobaleno", "12 card con testate colorate", Poster, 297.0 x 420.0, Multi(0), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Cards([0.0, 0.1, 1.0, 0.9], 3)], &[]),
    spec!(PosterMultiGeo, "Poster · geometrico", "angoli bicolore", Poster, 297.0 x 420.0, Multi(1), true, 1,
        &[Geo, Photo([0.12, 0.04, 0.76, 0.34]), Title([0.12, 0.4, 0.76, 0.07]), Cards([0.04, 0.49, 0.92, 0.47], 4)], &[]),
    spec!(PosterMultiFesta, "Poster · festa pastello", "festoni e banner", Poster, 297.0 x 420.0, Multi(2), true, 1,
        &[Bunting, Title([0.05, 0.05, 0.9, 0.1]), Photo([0.0, 0.17, 1.0, 0.27]), Year([0.0, 0.46, 1.0, 0.54], 3, false)], &[]),
    spec!(PareteMultiRossoOro, "Parete · rosso e oro", "testata ad alto impatto", Parete, 210.0 x 297.0, Multi(3), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.19]), Photo([0.0, 0.2, 1.0, 0.34]), Grid([0.0, 0.56, 1.0, 0.44], 0)], &[]),
    spec!(PareteMultiStagioni, "Parete · stagioni in fiore", "colori di stagione", Parete, 210.0 x 297.0, Multi(4), false, 1,
        &[Flowers, Photo([0.08, 0.04, 0.84, 0.42]), Title([0.0, 0.48, 1.0, 0.08]), Grid([0.0, 0.58, 1.0, 0.42], 0)], &[]),
    spec!(PareteMultiPromo, "Parete · split e contatti", "foto, mese, fascia contatti", Parete, 297.0 x 210.0, Multi(0), false, 1,
        &[Photo([0.0, 0.0, 0.46, 0.86]), Title([0.48, 0.0, 0.52, 0.13]), Grid([0.48, 0.15, 0.52, 0.71], 0), Promo([0.0, 0.88, 1.0, 0.12])], &[]),
    spec!(TavoloMultiPastello, "Tavolo · split pastello", "foto + griglia", Tavolo, 210.0 x 148.0, Multi(5), false, 1,
        &[Photo([0.0, 0.0, 0.43, 1.0]), Title([0.45, 0.0, 0.55, 0.15]), Grid([0.45, 0.17, 0.55, 0.83], 0)], &[]),
    spec!(TavoloMultiNotte, "Tavolo · notte oro", "scuro + righe note", Tavolo, 210.0 x 148.0, Multi(6), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 0.68, 0.84], 0), Lines([0.71, 0.16, 0.29, 0.84], "Note", 9)], &[]),
    spec!(TavoloMultiViola, "Tavolo · viola e blu", "fronte cover, retro mese", Tavolo, 210.0 x 148.0, Multi(7), false, 1,
        &[Photo([0.06, 0.05, 0.88, 0.7]), Title([0.06, 0.78, 0.88, 0.2])], &[Title([0.0, 0.0, 1.0, 0.15]), Grid([0.0, 0.17, 1.0, 0.83], 0)]),
    spec!(OrganizerMultiMese, "Organizer · mese a colori", "testata mensile + note", Organizer, 297.0 x 210.0, Multi(0), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.72, 0.86], 0), Lines([0.74, 0.14, 0.26, 0.86], "Da fare", 12)], &[]),
    spec!(OrganizerMultiTrimestre, "Organizer · trimestre", "3 mesi, 3 colori", Organizer, 297.0 x 210.0, Multi(4), false, 3,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.15, 0.325, 0.55], 0), Grid([0.3375, 0.15, 0.325, 0.55], 1), Grid([0.675, 0.15, 0.325, 0.55], 2), Lines([0.0, 0.74, 1.0, 0.26], "Appunti del trimestre", 4)], &[]),
    spec!(PocketMultiAnno, "Tascabile · arcobaleno", "mesi a colori", Tascabile, 85.0 x 55.0, Multi(0), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.15]), Year([0.0, 0.17, 1.0, 0.83], 6, false)], &[]),
    spec!(PocketMultiTrimestri, "Tascabile · trimestri", "4 testate trimestrali", Tascabile, 105.0 x 148.0, Multi(2), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.08]), Quarters([0.0, 0.1, 1.0, 0.9])], &[]),

    // --- Varianti multicolore per categoria: testate/blocchi/bordi diversi per mese o sezione ---
    spec!(PosterMultiStagioni, "Poster · stagioni in fiore", "fiori + 12 mesi colorati", Poster, 297.0 x 420.0, Multi(8), true, 1,
        &[Flowers, Title([0.04, 0.03, 0.92, 0.08]), Photo([0.06, 0.12, 0.88, 0.28]), Year([0.04, 0.43, 0.92, 0.53], 3, false)], &[]),
    spec!(PosterMultiEstate, "Poster · estate solare", "collage + card estive", Poster, 297.0 x 420.0, Multi(9), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), Polaroid([0.06, 0.11, 0.44, 0.30], -4.0), Polaroid([0.50, 0.11, 0.44, 0.30], 4.0), Cards([0.03, 0.44, 0.94, 0.52], 3)], &[]),
    spec!(PosterMultiAutunno, "Poster · autunno caldo", "cornice + 12 card mensili", Poster, 297.0 x 420.0, Multi(10), true, 1,
        &[Frame(8.0), Title([0.08, 0.04, 0.84, 0.09]), Cards([0.08, 0.15, 0.84, 0.80], 4)], &[]),
    spec!(PosterMultiInverno, "Poster · inverno gelo", "angoli geometrici + anno", Poster, 297.0 x 420.0, Multi(11), true, 1,
        &[Geo, Title([0.10, 0.05, 0.80, 0.10]), Year([0.05, 0.18, 0.90, 0.76], 4, false)], &[]),
    spec!(PosterMultiNatale, "Poster · festa di dicembre", "festoni + anno festivo", Poster, 297.0 x 420.0, Multi(12), true, 1,
        &[Bunting, Title([0.05, 0.06, 0.90, 0.11]), Photo([0.10, 0.19, 0.80, 0.28]), Year([0.04, 0.50, 0.92, 0.46], 3, false)], &[]),
    spec!(PosterMultiNeon, "Poster · neon arcade", "bordi neon + card", Poster, 297.0 x 420.0, Multi(14), true, 1,
        &[Geo, Title([0.04, 0.02, 0.92, 0.08]), Cards([0.04, 0.12, 0.92, 0.84], 3)], &[]),
    spec!(PosterMultiGioiello, "Poster · gioiello scuro", "cornice + badge + anno", Poster, 297.0 x 420.0, Multi(15), true, 1,
        &[Frame(10.0), Title([0.08, 0.04, 0.84, 0.10]), Badge([0.32, 0.16, 0.36, 0.10]), Year([0.06, 0.30, 0.88, 0.65], 4, false)], &[]),

    spec!(PareteMultiPrimavera, "Parete · primavera fiori", "fiori, foto e griglia colorata", Parete, 210.0 x 297.0, Multi(8), false, 1,
        &[Flowers, Photo([0.06, 0.03, 0.88, 0.38]), Title([0.0, 0.43, 1.0, 0.08]), Grid([0.0, 0.53, 1.0, 0.47], 0)], &[]),
    spec!(PareteMultiEstate, "Parete · estate solare", "foto, griglia e fascia", Parete, 210.0 x 297.0, Multi(9), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Photo([0.0, 0.12, 1.0, 0.30]), Grid([0.0, 0.44, 1.0, 0.44], 0), Promo([0.0, 0.90, 1.0, 0.10])], &[]),
    spec!(PareteMultiAutunno, "Parete · autunno caldo", "griglia ampia + note", Parete, 210.0 x 297.0, Multi(10), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.66], 0), Lines([0.0, 0.82, 1.0, 0.18], "Appunti", 4)], &[]),
    spec!(PareteMultiInverno, "Parete · inverno gelo", "cornice, foto e mese", Parete, 297.0 x 210.0, Multi(11), false, 1,
        &[Frame(6.0), Photo([0.05, 0.04, 0.42, 0.92]), Title([0.50, 0.0, 0.48, 0.13]), Grid([0.50, 0.15, 0.48, 0.81], 0)], &[]),
    spec!(PareteMultiFesta, "Parete · festa in fiore", "festoni + foto + griglia", Parete, 210.0 x 297.0, Multi(12), false, 1,
        &[Bunting, Title([0.0, 0.07, 1.0, 0.11]), Photo([0.05, 0.20, 0.90, 0.30]), Grid([0.0, 0.52, 1.0, 0.48], 0)], &[]),
    spec!(PareteMultiNeon, "Parete · neon", "angoli neon + griglia", Parete, 210.0 x 297.0, Multi(14), false, 1,
        &[Geo, Title([0.0, 0.03, 1.0, 0.11]), Grid([0.0, 0.16, 1.0, 0.80], 0)], &[]),
    spec!(PareteMultiScuro, "Parete · gioiello scuro", "griglia + festività", Parete, 210.0 x 297.0, Multi(15), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 0.72, 0.84], 0), Holidays([0.74, 0.16, 0.26, 0.84])], &[]),

    spec!(TavoloMultiPrimavera, "Tavolo · primavera fiori", "fiori, foto e griglia", Tavolo, 210.0 x 148.0, Multi(8), false, 1,
        &[Flowers, Photo([0.0, 0.0, 0.42, 1.0]), Title([0.45, 0.0, 0.55, 0.15]), Grid([0.45, 0.17, 0.55, 0.83], 0)], &[]),
    spec!(TavoloMultiEstate, "Tavolo · estate solare", "foto top + griglia", Tavolo, 210.0 x 148.0, Multi(9), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.42]), Title([0.0, 0.44, 1.0, 0.12]), Grid([0.0, 0.57, 1.0, 0.43], 0)], &[]),
    spec!(TavoloMultiAutunno, "Tavolo · autunno caldo", "griglia + righe appunti", Tavolo, 210.0 x 148.0, Multi(10), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 0.62, 0.84], 0), Lines([0.65, 0.16, 0.35, 0.84], "Note", 10)], &[]),
    spec!(TavoloMultiFesta, "Tavolo · festa", "festoni + foto + mese", Tavolo, 148.0 x 210.0, Multi(12), false, 1,
        &[Bunting, Photo([0.06, 0.07, 0.88, 0.42]), Title([0.0, 0.51, 1.0, 0.10]), Grid([0.0, 0.63, 1.0, 0.37], 0)], &[]),
    spec!(TavoloMultiNeon, "Tavolo · neon", "angoli neon + doppia foto", Tavolo, 210.0 x 148.0, Multi(14), false, 1,
        &[Geo, Photo([0.03, 0.03, 0.46, 0.55]), Photo([0.51, 0.03, 0.46, 0.55]), Title([0.0, 0.60, 1.0, 0.14]), Strip([0.0, 0.78, 1.0, 0.22])], &[]),
    spec!(TavoloMultiGioiello, "Tavolo · gioiello", "fronte cover, retro mese", Tavolo, 210.0 x 148.0, Multi(15), false, 1,
        &[Frame(5.0), Photo([0.05, 0.04, 0.90, 0.72]), Title([0.05, 0.78, 0.90, 0.18])],
        &[Title([0.0, 0.0, 1.0, 0.15]), Grid([0.0, 0.17, 1.0, 0.83], 0)]),

    spec!(OrganizerMultiPrimavera, "Organizer · primavera", "griglia + checklist", Organizer, 297.0 x 210.0, Multi(8), false, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.68, 0.86], 0), Lines([0.71, 0.14, 0.29, 0.86], "Da fare", 12)], &[]),
    spec!(OrganizerMultiEstate, "Organizer · estate", "griglia + festività", Organizer, 297.0 x 210.0, Multi(9), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.74, 0.86], 0), Holidays([0.76, 0.14, 0.24, 0.86])], &[]),
    spec!(OrganizerMultiAutunno, "Organizer · autunno", "griglia stretta + note", Organizer, 148.0 x 210.0, Multi(10), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.52], 0), Lines([0.0, 0.68, 1.0, 0.32], "Appunti", 8)], &[]),
    spec!(OrganizerMultiFesta, "Organizer · festa", "settimanale festivo", Organizer, 297.0 x 210.0, Multi(12), false, 1,
        &[Bunting, Title([0.0, 0.08, 1.0, 0.10]), Week([0.0, 0.20, 1.0, 0.80])], &[]),
    spec!(OrganizerMultiNeon, "Organizer · neon", "settimanale neon", Organizer, 297.0 x 210.0, Multi(14), false, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.12]), Week([0.0, 0.14, 1.0, 0.86])], &[]),
    spec!(OrganizerMultiScuro, "Organizer · gioiello scuro", "griglia + priorità", Organizer, 297.0 x 210.0, Multi(15), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.62, 0.86], 0), Lines([0.65, 0.14, 0.35, 0.86], "Priorità", 11)], &[]),

    spec!(PocketMultiPrimavera, "Tascabile · primavera", "4 trimestri colorati", Tascabile, 105.0 x 148.0, Multi(8), true, 1,
        &[Flowers, Title([0.0, 0.03, 1.0, 0.10]), Quarters([0.0, 0.15, 1.0, 0.82])], &[]),
    spec!(PocketMultiEstate, "Tascabile · estate", "anno 4 colonne", Tascabile, 85.0 x 55.0, Multi(9), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.18]), Year([0.0, 0.20, 1.0, 0.80], 4, false)], &[]),
    spec!(PocketMultiAutunno, "Tascabile · autunno", "12 mesi con bordi", Tascabile, 105.0 x 148.0, Multi(10), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), ColorYear([0.0, 0.11, 1.0, 0.87], 3)], &[]),
    spec!(PocketMultiFesta, "Tascabile · festa", "festoni + anno", Tascabile, 105.0 x 148.0, Multi(12), true, 1,
        &[Bunting, Title([0.0, 0.08, 1.0, 0.10]), Year([0.0, 0.20, 1.0, 0.76], 3, false)], &[]),
    spec!(PocketMultiNeon, "Tascabile · neon", "angoli neon + trimestri", Tascabile, 105.0 x 148.0, Multi(14), true, 1,
        &[Geo, Title([0.0, 0.04, 1.0, 0.10]), Quarters([0.0, 0.16, 1.0, 0.81])], &[]),
    spec!(PocketMultiGioiello, "Tascabile · gioiello", "cornice + card mensili", Tascabile, 105.0 x 148.0, Multi(15), true, 1,
        &[Frame(3.0), Title([0.06, 0.04, 0.88, 0.10]), Cards([0.06, 0.16, 0.88, 0.80], 3)], &[]),
    spec!(PosterMultiOrizzPrimavera, "Poster · primavera orizzontale", "fiori + 12 mesi colorati", Poster, 420.0 x 297.0, Multi(8), true, 1,
        &[Flowers, Title([0.04, 0.03, 0.92, 0.10]), Photo([0.05, 0.15, 0.44, 0.30]), Year([0.04, 0.48, 0.92, 0.48], 4, false)], &[]),
    spec!(PosterMultiOrizzEstate, "Poster · estate orizzontale", "polaroid + card estive", Poster, 420.0 x 297.0, Multi(9), true, 1,
        &[Title([0.04, 0.02, 0.92, 0.10]), Polaroid([0.05, 0.14, 0.28, 0.28], -4.0), Polaroid([0.36, 0.14, 0.28, 0.28], 4.0), Polaroid([0.67, 0.14, 0.28, 0.28], -3.0), Cards([0.04, 0.45, 0.92, 0.51], 4)], &[]),
    spec!(PosterMultiOrizzFesta, "Poster · festa orizzontale", "festoni + anno festivo", Poster, 420.0 x 297.0, Multi(12), true, 1,
        &[Bunting, Title([0.05, 0.08, 0.90, 0.10]), Photo([0.06, 0.20, 0.88, 0.26]), Year([0.04, 0.49, 0.92, 0.47], 4, false)], &[]),
    spec!(PosterMultiOrizzNeon, "Poster · neon orizzontale", "angoli neon + card", Poster, 420.0 x 297.0, Multi(14), true, 1,
        &[Geo, Title([0.04, 0.03, 0.92, 0.09]), Cards([0.04, 0.14, 0.92, 0.82], 4)], &[]),
    spec!(PosterMultiCandy, "Poster · caramella", "cornice + card pastello", Poster, 297.0 x 420.0, Multi(13), true, 1,
        &[Frame(9.0), Title([0.08, 0.04, 0.84, 0.09]), Cards([0.08, 0.15, 0.84, 0.80], 3)], &[]),
    spec!(PareteMultiSameFiori, "Parete · fiori colorati", "fiori + foto + griglia", Parete, 210.0 x 297.0, Multi(8), false, 1,
        &[Flowers, Photo([0.05, 0.03, 0.90, 0.36]), Title([0.0, 0.41, 1.0, 0.10]), Grid([0.0, 0.53, 1.0, 0.47], 0)], &[]),
    spec!(PareteMultiSameCandy, "Parete · candy", "foto pastello + righe note", Parete, 210.0 x 297.0, Multi(13), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Photo([0.0, 0.12, 1.0, 0.36]), Grid([0.0, 0.50, 1.0, 0.36], 0), Lines([0.0, 0.88, 1.0, 0.12], "Note", 3)], &[]),
    spec!(PareteMultiSameOrizzEstate, "Parete · estate orizzontale", "foto ampia + griglia laterale", Parete, 297.0 x 210.0, Multi(9), false, 1,
        &[Photo([0.03, 0.04, 0.48, 0.92]), Title([0.54, 0.0, 0.44, 0.12]), Grid([0.54, 0.14, 0.44, 0.82], 0)], &[]),
    spec!(PareteMultiSameOrizzAutunno, "Parete · autunno orizzontale", "cornice + griglia + festività", Parete, 297.0 x 210.0, Multi(10), false, 1,
        &[Frame(6.0), Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.72, 0.86], 0), Holidays([0.74, 0.14, 0.26, 0.86])], &[]),
    spec!(PareteMultiSameOrizzNeon, "Parete · neon orizzontale", "angoli neon + mese", Parete, 297.0 x 210.0, Multi(14), false, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 1.0, 0.85], 0)], &[]),
    spec!(PareteMultiSepPrimavera, "Parete · fiori foto/mese", "fronte foto fiori, retro mese", Parete, 210.0 x 297.0, Multi(8), false, 1,
        &[Flowers, Photo([0.04, 0.04, 0.92, 0.78]), Title([0.0, 0.84, 1.0, 0.16])], &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.86], 0)]),
    spec!(PareteMultiSepEstate, "Parete · estate foto/mese", "fronte foto estate, retro mese", Parete, 210.0 x 297.0, Multi(9), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.84]), Title([0.0, 0.86, 1.0, 0.14])], &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.68], 0), Lines([0.0, 0.84, 1.0, 0.16], "Appunti", 3)]),
    spec!(PareteMultiSepAutunno, "Parete · autunno foto/mese", "fronte collage, retro griglia", Parete, 210.0 x 297.0, Multi(10), false, 1,
        &[Frame(6.0), Photo([0.05, 0.05, 0.90, 0.72]), Title([0.05, 0.79, 0.90, 0.16])], &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.86], 0)]),
    spec!(PareteMultiSepOrizzFesta, "Parete · festa orizz. foto/mese", "festoni fronte, griglia retro", Parete, 297.0 x 210.0, Multi(12), false, 1,
        &[Bunting, Title([0.0, 0.10, 1.0, 0.12]), Photo([0.05, 0.24, 0.90, 0.70])], &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 1.0, 0.85], 0)]),
    spec!(PareteMultiSepOrizzGioiello, "Parete · gioiello orizz. foto/mese", "cornice scura fronte, mese retro", Parete, 297.0 x 210.0, Multi(15), false, 1,
        &[Frame(8.0), Photo([0.04, 0.04, 0.92, 0.78]), Title([0.04, 0.84, 0.92, 0.12])], &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 1.0, 0.85], 0)]),
    spec!(PareteMultiAnnCandy, "Parete · annuale candy", "12 mesi pastello + note", Parete, 210.0 x 297.0, Multi(13), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), ColorYear([0.0, 0.11, 1.0, 0.68], 3), Lines([0.0, 0.81, 1.0, 0.19], "Appunti", 4)], &[]),
    spec!(PareteMultiAnnOrizzStagioni, "Parete · annuale stagioni", "4 stagioni orizzontali a colori", Parete, 297.0 x 210.0, Multi(4), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Cards([0.03, 0.13, 0.94, 0.84], 4)], &[]),
    spec!(TavoloMultiVertStagioni, "Tavolo · stagioni verticale", "stampa verticale, griglia colorata", Tavolo, 148.0 x 210.0, Multi(4), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 1.0, 0.86], 0)], &[]),
    spec!(TavoloMultiVertCandy, "Tavolo · candy verticale", "foto pastello + mese", Tavolo, 148.0 x 210.0, Multi(13), false, 1,
        &[Photo([0.06, 0.03, 0.88, 0.48]), Title([0.0, 0.53, 1.0, 0.10]), Grid([0.0, 0.65, 1.0, 0.35], 0)], &[]),
    spec!(TavoloMultiVertFesta, "Tavolo · festa verticale", "festoni + foto + griglia", Tavolo, 148.0 x 210.0, Multi(12), false, 1,
        &[Bunting, Photo([0.06, 0.09, 0.88, 0.40]), Title([0.0, 0.51, 1.0, 0.10]), Grid([0.0, 0.63, 1.0, 0.37], 0)], &[]),
    spec!(TavoloMultiVertNeon, "Tavolo · neon verticale", "angoli neon + righe note", Tavolo, 148.0 x 210.0, Multi(14), false, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.66, 0.86], 0), Lines([0.69, 0.14, 0.31, 0.86], "Note", 12)], &[]),
    spec!(TavoloMultiVertGioiello, "Tavolo · gioiello verticale", "cornice scura + mese", Tavolo, 148.0 x 210.0, Multi(15), false, 1,
        &[Frame(5.0), Photo([0.06, 0.04, 0.88, 0.52]), Title([0.0, 0.58, 1.0, 0.10]), Grid([0.0, 0.70, 1.0, 0.30], 0)], &[]),
    spec!(TavoloMultiVertEstate, "Tavolo · estate verticale", "foto solare + card", Tavolo, 148.0 x 210.0, Multi(9), false, 1,
        &[Photo([0.0, 0.0, 1.0, 0.46]), Title([0.0, 0.48, 1.0, 0.10]), Grid([0.0, 0.60, 1.0, 0.40], 0)], &[]),
    spec!(TavoloMultiSepVertFiori, "Tavolo · fiori fronte/retro", "fronte foto fiori, retro mese", Tavolo, 148.0 x 210.0, Multi(8), false, 1,
        &[Flowers, Photo([0.05, 0.05, 0.90, 0.78]), Title([0.0, 0.85, 1.0, 0.15])], &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 1.0, 0.85], 0)]),
    spec!(TavoloMultiSepVertCandy, "Tavolo · candy fronte/retro", "fronte collage, retro mese", Tavolo, 148.0 x 210.0, Multi(13), false, 1,
        &[Photo([0.05, 0.04, 0.90, 0.76]), Title([0.0, 0.82, 1.0, 0.18])], &[Title([0.0, 0.0, 1.0, 0.13]), Grid([0.0, 0.15, 1.0, 0.85], 0)]),
    spec!(TavoloMultiSepPrimavera, "Tavolo · primavera fronte/retro", "fiori e foto, retro griglia", Tavolo, 210.0 x 148.0, Multi(8), false, 1,
        &[Flowers, Photo([0.04, 0.04, 0.92, 0.76]), Title([0.0, 0.82, 1.0, 0.18])], &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 1.0, 0.84], 0)]),
    spec!(TavoloMultiSepAutunno, "Tavolo · autunno fronte/retro", "cornice e foto, retro mese", Tavolo, 210.0 x 148.0, Multi(10), false, 1,
        &[Frame(5.0), Photo([0.04, 0.04, 0.92, 0.76]), Title([0.0, 0.82, 1.0, 0.18])], &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 1.0, 0.84], 0)]),
    spec!(TavoloMultiSepFesta, "Tavolo · festa fronte/retro", "festoni e foto, retro mese", Tavolo, 210.0 x 148.0, Multi(12), false, 1,
        &[Bunting, Photo([0.05, 0.10, 0.90, 0.72]), Title([0.0, 0.84, 1.0, 0.16])], &[Title([0.0, 0.0, 1.0, 0.14]), Grid([0.0, 0.16, 1.0, 0.84], 0)]),
    spec!(TavoloMultiAnnPrimavera, "Tavolo · annuale primavera", "12 mesi floreali", Tavolo, 210.0 x 148.0, Multi(8), true, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.11]), Cards([0.04, 0.13, 0.92, 0.84], 4)], &[]),
    spec!(TavoloMultiAnnEstate, "Tavolo · annuale estate", "12 mesi solari", Tavolo, 210.0 x 148.0, Multi(9), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Year([0.02, 0.13, 0.96, 0.84], 4, false)], &[]),
    spec!(TavoloMultiAnnAutunno, "Tavolo · annuale autunno", "12 mesi caldi con cornice", Tavolo, 210.0 x 148.0, Multi(10), true, 1,
        &[Frame(4.0), Title([0.0, 0.02, 1.0, 0.11]), ColorYear([0.04, 0.15, 0.92, 0.82], 4)], &[]),
    spec!(TavoloMultiAnnInverno, "Tavolo · annuale inverno", "12 mesi ghiaccio", Tavolo, 210.0 x 148.0, Multi(11), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Cards([0.04, 0.13, 0.92, 0.84], 4)], &[]),
    spec!(TavoloMultiAnnFesta, "Tavolo · annuale festa", "festoni + anno festivo", Tavolo, 210.0 x 148.0, Multi(12), true, 1,
        &[Bunting, Title([0.0, 0.08, 1.0, 0.11]), Year([0.02, 0.21, 0.96, 0.76], 4, false)], &[]),
    spec!(TavoloMultiAnnCandy, "Tavolo · annuale candy", "12 mesi pastello", Tavolo, 210.0 x 148.0, Multi(13), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), ColorYear([0.04, 0.13, 0.92, 0.84], 4)], &[]),
    spec!(TavoloMultiAnnNeon, "Tavolo · annuale neon", "angoli neon + anno", Tavolo, 210.0 x 148.0, Multi(14), true, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.11]), Cards([0.04, 0.13, 0.92, 0.84], 4)], &[]),
    spec!(TavoloMultiAnnGioiello, "Tavolo · annuale gioiello", "cornice scura + card", Tavolo, 210.0 x 148.0, Multi(15), true, 1,
        &[Frame(5.0), Title([0.0, 0.02, 1.0, 0.11]), Cards([0.04, 0.15, 0.92, 0.82], 4)], &[]),
    spec!(TavoloMultiAnnStagioni, "Tavolo · annuale stagioni", "4 stagioni in colonne", Tavolo, 210.0 x 148.0, Multi(4), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Quarters([0.04, 0.13, 0.92, 0.84])], &[]),
    spec!(OrganizerMultiVertPrimavera, "Organizer · primavera verticale", "griglia + note floreali", Organizer, 148.0 x 210.0, Multi(8), false, 1,
        &[Flowers, Title([0.0, 0.04, 1.0, 0.10]), Grid([0.0, 0.16, 1.0, 0.54], 0), Lines([0.0, 0.73, 1.0, 0.27], "Appunti", 7)], &[]),
    spec!(OrganizerMultiVertEstate, "Organizer · estate verticale", "griglia + checklist", Organizer, 148.0 x 210.0, Multi(9), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.53], 0), Lines([0.0, 0.69, 1.0, 0.31], "Da fare", 8)], &[]),
    spec!(OrganizerMultiVertAutunno, "Organizer · autunno verticale", "griglia + priorità", Organizer, 148.0 x 210.0, Multi(10), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.56], 0), Lines([0.0, 0.72, 1.0, 0.28], "Priorità", 7)], &[]),
    spec!(OrganizerMultiVertInverno, "Organizer · inverno verticale", "griglia + festività", Organizer, 148.0 x 210.0, Multi(11), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.63], 0), Holidays([0.0, 0.78, 1.0, 0.22])], &[]),
    spec!(OrganizerMultiVertFesta, "Organizer · festa verticale", "festoni + settimana", Organizer, 148.0 x 210.0, Multi(12), false, 1,
        &[Bunting, Title([0.0, 0.08, 1.0, 0.10]), Week([0.0, 0.20, 1.0, 0.80])], &[]),
    spec!(OrganizerMultiVertCandy, "Organizer · candy verticale", "griglia pastello + righe", Organizer, 148.0 x 210.0, Multi(13), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.11]), Grid([0.0, 0.13, 1.0, 0.52], 0), Lines([0.0, 0.68, 1.0, 0.32], "Note", 9)], &[]),
    spec!(OrganizerMultiVertNeon, "Organizer · neon verticale", "angoli neon + ore", Organizer, 148.0 x 210.0, Multi(14), false, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.11]), Hours([0.0, 0.13, 1.0, 0.87])], &[]),
    spec!(OrganizerMultiVertGioiello, "Organizer · gioiello verticale", "cornice scura + griglia", Organizer, 148.0 x 210.0, Multi(15), false, 1,
        &[Frame(4.0), Title([0.0, 0.03, 1.0, 0.10]), Grid([0.0, 0.15, 1.0, 0.85], 0)], &[]),
    spec!(OrganizerMultiStagioni, "Organizer · stagioni", "griglia + obiettivi stagionali", Organizer, 297.0 x 210.0, Multi(4), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.68, 0.86], 0), Lines([0.71, 0.14, 0.29, 0.86], "Obiettivi", 10)], &[]),
    spec!(OrganizerMultiArcobaleno, "Organizer · arcobaleno", "griglia a colori + festività", Organizer, 297.0 x 210.0, Multi(0), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.66, 0.86], 0), Holidays([0.69, 0.14, 0.31, 0.86])], &[]),
    spec!(OrganizerMultiCandy, "Organizer · candy", "blocchi ore pastello", Organizer, 297.0 x 210.0, Multi(13), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Hours([0.0, 0.14, 0.68, 0.86]), Lines([0.71, 0.14, 0.29, 0.86], "Note", 10)], &[]),
    spec!(OrganizerMultiInverno, "Organizer · inverno", "griglia ghiaccio + festività", Organizer, 297.0 x 210.0, Multi(11), false, 1,
        &[Title([0.0, 0.0, 1.0, 0.12]), Grid([0.0, 0.14, 0.74, 0.86], 0), Holidays([0.76, 0.14, 0.24, 0.86])], &[]),
    spec!(PocketMultiArcobaleno, "Tascabile · arcobaleno", "12 mesi colorati", Tascabile, 105.0 x 148.0, Multi(0), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.09]), ColorYear([0.0, 0.11, 1.0, 0.87], 3)], &[]),
    spec!(PocketMultiCandy, "Tascabile · candy", "card mensili pastello", Tascabile, 105.0 x 148.0, Multi(13), true, 1,
        &[Frame(3.0), Title([0.06, 0.04, 0.88, 0.10]), Cards([0.06, 0.16, 0.88, 0.80], 3)], &[]),
    spec!(PocketMultiStagioni, "Tascabile · stagioni", "4 trimestri stagionali", Tascabile, 105.0 x 148.0, Multi(4), true, 1,
        &[Title([0.0, 0.03, 1.0, 0.10]), Quarters([0.0, 0.15, 1.0, 0.82])], &[]),
    spec!(PocketMultiOrizzPrimavera, "Tascabile · primavera orizzontale", "anno compatto floreale", Tascabile, 148.0 x 105.0, Multi(8), true, 1,
        &[Flowers, Title([0.0, 0.0, 1.0, 0.16]), Year([0.02, 0.18, 0.96, 0.78], 4, false)], &[]),
    spec!(PocketMultiOrizzEstate, "Tascabile · estate orizzontale", "anno compatto solare", Tascabile, 148.0 x 105.0, Multi(9), true, 1,
        &[Title([0.0, 0.0, 1.0, 0.16]), Cards([0.04, 0.18, 0.92, 0.78], 4)], &[]),
    spec!(PocketMultiOrizzFesta, "Tascabile · festa orizzontale", "festoni + anno festivo", Tascabile, 148.0 x 105.0, Multi(12), true, 1,
        &[Bunting, Title([0.0, 0.09, 1.0, 0.14]), Year([0.02, 0.25, 0.96, 0.70], 4, false)], &[]),
    spec!(PocketMultiOrizzNeon, "Tascabile · neon orizzontale", "angoli neon + anno", Tascabile, 148.0 x 105.0, Multi(14), true, 1,
        &[Geo, Title([0.0, 0.0, 1.0, 0.16]), Cards([0.04, 0.18, 0.92, 0.78], 4)], &[]),
];

pub fn spec(t: Template) -> Option<&'static Spec> {
    match t {
        Template::Extra(i) => super::catalogo::EXTRA.get(usize::from(i)),
        _ => SPECS.iter().find(|s| s.t == t),
    }
}

impl Spec {
    pub fn sides(&self) -> u32 { if self.back.is_empty() { 1 } else { 2 } }
    pub fn weekly(&self) -> bool { self.front.iter().any(|e| matches!(e, Week(_))) }

    pub fn apply(&self, cfg: &mut AppConfig) {
        cfg.calendar.kind = match self.cat {
            Cat::Parete | Cat::Poster => CalendarKind::Wall,
            Cat::Tavolo | Cat::Organizer => CalendarKind::Desk,
            Cat::Tascabile => CalendarKind::Pocket,
        };
        (cfg.page.width_mm, cfg.page.height_mm) = self.size;
        cfg.page.orientation = if self.size.0 > self.size.1 { crate::config::Orientation::Landscape } else { crate::config::Orientation::Portrait };
        if self.cat == Cat::Tascabile { cfg.page.margin_mm = 3.0; }
        // spazio per la cornice a tutta pagina
        if self.front.iter().any(|e| matches!(e, Frame(_))) {
            cfg.page.margin_mm = if self.cat == Cat::Tascabile && matches!(self.t, Template::Extra(_)) { 5.0 } else { 20.0 };
        }
        // settimanale: pochi mesi, ogni pagina a 300 DPI pesa ~35 MB
        cfg.calendar.months = if self.annual { 1 } else if self.weekly() { 3 } else { 12 };
    }

    fn photo_rects(&self, cfg: &AppConfig, side: u32) -> Vec<SlotRect> {
        if cfg.photo_slot.preset == PhotoSlotPreset::NoPhoto { return Vec::new(); }
        let n = monthly::content_norm(cfg);
        let els = if side == 0 { self.front } else { self.back };
        els.iter().filter_map(|e| match e {
            Photo([x, y, w, h]) | Polaroid([x, y, w, h], _) => Some(SlotRect { x: n.x + x * n.w, y: n.y + y * n.h, w: w * n.w, h: h * n.h }),
            _ => None,
        }).collect()
    }
}

/// Riquadri foto della pagina con il mese associato (la seconda foto usa il mese successivo).
pub fn photo_slots(cfg: &AppConfig, month: u32, side: u32) -> Vec<(SlotRect, u32)> {
    let Some(s) = spec(cfg.calendar.template) else { return Vec::new() };
    s.photo_rects(cfg, side).into_iter().enumerate().map(|(i, r)| (r, (month - 1 + i as u32) % 12 + 1)).collect()
}

/// Primo giorno della settimana `i` a partire dal mese iniziale.
pub fn week_start(cfg: &AppConfig, i: u32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(cfg.calendar.year, cfg.calendar.start_month.clamp(1, 12), 1).unwrap_or_default();
    let ws = cfg.calendar.week_start.index_monday0();
    let back = (first.weekday().num_days_from_monday() + 7 - ws) % 7;
    first - Duration::days(i64::from(back)) + Duration::weeks(i64::from(i))
}

pub fn week_count(cfg: &AppConfig) -> u32 {
    let (y, m) = add_months(cfg.calendar.year, cfg.calendar.start_month, cfg.calendar.months.max(1) as i32);
    let end = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
    (((end - week_start(cfg, 0)).num_days() + 6) / 7).max(1) as u32
}

struct Ctx<'a> { cfg: &'a AppConfig, c: RgbaImage, f: FontArc, theme: Theme, spec: &'static Spec, month_no: u32 }
type A = (i32, i32, i32, i32);

impl Ctx<'_> {
    fn multi(&self) -> Option<&'static Scheme> {
        match self.theme { Theme::Multi(i) => SCHEMES.get(usize::from(i)), _ => None }
    }
    fn pal(&self) -> Option<&'static Palette> {
        match self.theme { Theme::Tinta(i) => PALETTES.get(usize::from(i)), _ => None }
    }
    fn ink(&self) -> Rgba<u8> {
        if let Some(s) = self.multi() { return rgba(s.ink); }
        if let Some(p) = self.pal() { return rgba(p.ink); }
        match self.theme { Theme::Dark | Theme::Neon => Rgba([240, 240, 244, 255]), Theme::Mono => Rgba([0, 0, 0, 255]), _ => rgba(&self.cfg.style.text_color) }
    }
    fn accent(&self) -> Rgba<u8> {
        // testi: colore del mese, schiarito nei temi pastello/scuri
        if let Some(s) = self.multi() { return if s.head_fg == "#FFFFFF" { rgba(s.months[self.month_no as usize - 1]) } else { rgba(s.sat) }; }
        if let Some(p) = self.pal() { return rgba(p.accent); }
        match self.theme { Theme::Neon => Rgba([0, 245, 255, 255]), Theme::Dark => Rgba([255, 196, 87, 255]), Theme::Mono => Rgba([0, 0, 0, 255]), _ => rgba(&self.cfg.style.title_color) }
    }
    fn line(&self) -> Rgba<u8> {
        if let Some(s) = self.multi() { return rgba(s.trim); }
        if let Some(p) = self.pal() { return rgba(p.line); }
        match self.theme { Theme::Neon => Rgba([255, 45, 200, 255]), Theme::Dark => Rgba([95, 100, 112, 255]), Theme::Mono => Rgba([0, 0, 0, 255]), _ => rgba(&self.cfg.style.grid_color) }
    }
    fn day_color(&self, weekday0: u32, holiday: bool) -> Rgba<u8> {
        let (s, c) = (&self.cfg.style, &self.cfg.calendar);
        if let Some(s) = self.multi() {
            return rgba(if (holiday && c.highlight_holidays) || weekday0 == 6 { s.sun } else if weekday0 == 5 { s.sat } else { s.ink });
        }
        if let Some(p) = self.pal() {
            return if (holiday && c.highlight_holidays) || weekday0 == 6 { rgba(p.holiday) } else if weekday0 == 5 { rgba(p.accent) } else { rgba(p.ink) };
        }
        if self.theme == Theme::Mono { return self.ink(); }
        if self.theme == Theme::Neon {
            return if weekday0 == 6 || (holiday && c.highlight_holidays) { Rgba([255, 45, 200, 255]) }
                else if weekday0 == 5 { Rgba([180, 255, 60, 255]) } else { self.ink() };
        }
        if holiday && c.highlight_holidays { rgba(&s.holiday_color) }
        else if weekday0 == 6 && c.highlight_weekends { rgba(&s.sunday_color) }
        else if weekday0 == 5 && c.highlight_weekends { rgba(&s.saturday_color) }
        else { self.ink() }
    }
    /// Testo in un riquadro: ridotto finché entra; `center` centra in orizzontale.
    fn text(&mut self, (x, y, w, h): A, text: &str, color: Rgba<u8>, bold: bool, center: bool) {
        if w < 3 || h < 3 { return; }
        let size = h as f32 * 0.82;
        // riduce in proporzione alla larghezza; tronca solo i testi molto lunghi
        let avail = w * 9 / 10;
        let full = text_size(&self.f, size, text).0.max(1);
        let scaled = size * (avail as f32 / full as f32).min(1.0);
        let (t, s) = if scaled >= size * 0.4 || text.chars().count() <= 5 { (text.to_string(), scaled) } else { fit_text_scaled(&self.f, size * 0.4, size * 0.4, text, avail) };
        let (tw, th) = text_size(&self.f, s, &t);
        let tx = if center { x + (w - tw) / 2 } else { x };
        draw_text_w(&mut self.c, &self.f, tx, y + (h - th) / 2, s, color, &t, bold);
    }
    fn boxed(&mut self, (x, y, w, h): A) {
        let l = self.line();
        stroke_rrect(&mut self.c, x, y, w.max(1) as u32, h.max(1) as u32, 0.0, l, 1.0);
    }
    fn holiday(&self, d: NaiveDate) -> Option<String> {
        let h = build_holidays(d.year(), d.month(), &self.cfg.custom_holidays, &self.cfg.locale.primary);
        h.names_for(d.day()).first().cloned()
    }

    /// Griglia mensile; `big` aggiunge nomi festività, `moon` i marcatori lunari.
    fn month(&mut self, (x, y, w, h): A, (year, month): (i32, u32), titled: bool, big: bool, moon: bool) {
        let weeks_col = self.theme == Theme::Pastel;
        let grid = build_month_grid(year, month, self.cfg.calendar.week_start);
        let th = if titled { h / 8 } else { 0 };
        if titled {
            let name = month_name(month, &self.cfg.locale.primary).to_string();
            if let Some(s) = self.multi() {
                fill_rrect(&mut self.c, x, y, w.max(1) as u32, th.max(1) as u32, th as f32 * 0.25, rgba(s.months[month as usize - 1]), 1.0);
                self.text((x, y, w, th), &name, rgba(s.head_fg), true, true);
            } else {
                self.text((x, y, w, th), &name, self.accent(), true, true);
            }
        }
        let wk = if weeks_col { w / 16 } else { 0 };
        let head = (h - th) / 9;
        let cw = (w - wk) / 7;
        let ch = (h - th - head) / grid.weeks.len().max(1) as i32;
        if cw < 2 || ch < 2 { return; }
        let start = self.cfg.calendar.week_start.index_monday0();
        for (i, n) in weekday_headers(self.cfg.calendar.week_start, &self.cfg.locale.primary).iter().enumerate() {
            let mut col = self.day_color((start + i as u32) % 7, false);
            if let Some(p) = self.pal() {
                fill_rect(&mut self.c, x + wk + i as i32 * cw, y + th, cw as u32, head.max(1) as u32, rgba(p.head));
                col = rgba(p.head_fg);
            }
            if let Some(s) = self.multi() {
                let day = ((start + i as u32) % 7) as usize;
                fill_rect(&mut self.c, x + wk + i as i32 * cw + 1, y + th, (cw - 2).max(1) as u32, head.max(1) as u32, rgba(s.days[day]));
                col = rgba(s.head_fg);
            }
            // celle strette (mini mesi): solo l'iniziale
            let n: String = if cw < head * 2 { n.chars().take(1).collect() } else { n.clone() };
            self.text((x + wk + i as i32 * cw, y + th, cw, head), &n, col, true, true);
        }
        let holidays = build_holidays(year, month, &self.cfg.custom_holidays, &self.cfg.locale.primary);
        for (row, week) in grid.weeks.iter().enumerate() {
            let cy = y + th + head + row as i32 * ch;
            if let (true, Some(d)) = (weeks_col, week.iter().flatten().next()) {
                let n = NaiveDate::from_ymd_opt(year, month, *d).map(|d| d.iso_week().week().to_string()).unwrap_or_default();
                self.text((x, cy, wk, ch / 3), &n, self.line(), false, true);
            }
            for (col, day) in week.iter().enumerate() {
                let cx = x + wk + col as i32 * cw;
                if self.theme == Theme::Pastel {
                    const P: [[u8; 3]; 7] = [[253,232,232],[254,240,220],[253,249,215],[226,244,226],[222,240,250],[232,230,250],[248,228,242]];
                    let [r, g, b] = P[col];
                    fill_rect(&mut self.c, cx + 1, cy + 1, (cw - 2).max(1) as u32, (ch - 2).max(1) as u32, Rgba([r, g, b, 255]));
                }
                if let Some(s) = self.multi() {
                    let weekend = (start + col as u32) % 7 >= 5;
                    let (bx, by, bw, bh) = (cx + 1, cy + 1, (cw - 2).max(1) as u32, (ch - 2).max(1) as u32);
                    fill_rrect(&mut self.c, bx, by, bw, bh, cw.min(ch) as f32 * 0.1, rgba(if weekend { s.weekend } else { s.cell }), 1.0);
                    if big { stroke_rrect(&mut self.c, bx, by, bw, bh, cw.min(ch) as f32 * 0.1, rgba(s.trim), 1.0); }
                } else if let Some(p) = self.pal() {
                    let side = cw.min(ch) as f32;
                    let gap = (side * 0.04).max(0.0) as i32;
                    let (bw, bh) = ((cw - 2 * gap).max(1) as u32, (ch - 2 * gap).max(1) as u32);
                    let weekend = (start + col as u32) % 7 >= 5;
                    fill_rrect(&mut self.c, cx + gap, cy + gap, bw, bh, side * p.radius, rgba(if weekend { p.weekend } else { p.cell }), 1.0);
                    if big { stroke_rrect(&mut self.c, cx + gap, cy + gap, bw, bh, side * p.radius, rgba(p.line), (side * p.border).max(1.0)); }
                } else if big { self.boxed((cx, cy, cw, ch)); }
                let Some(day) = *day else { continue };
                let hol = holidays.is_holiday(day);
                let color = self.day_color((start + col as u32) % 7, hol);
                let s = day.to_string();
                if big {
                    self.text((cx + cw / 12, cy + 1, cw / 2, (ch * 2 / 5).min(cw / 2)), &s, color, true, false);
                    if self.cfg.calendar.show_holiday_names {
                        if let Some(n) = holidays.names_for(day).first() {
                            self.text((cx + 2, cy + ch * 3 / 4, cw - 4, ch / 5), n, color, false, false);
                        }
                    }
                } else {
                    self.text((cx, cy, cw, ch), &s, color, hol, true);
                }
                if moon {
                    if let Some(q) = NaiveDate::from_ymd_opt(year, month, day).and_then(moon_quarter) {
                        self.moon_icon(cx + cw * 3 / 4, cy + ch / 10, (cw.min(ch) / 6).max(3), q);
                    }
                }
            }
        }
    }

    /// 0 nuova, 1 primo quarto, 2 piena, 3 ultimo quarto.
    fn moon_icon(&mut self, x: i32, y: i32, d: i32, q: u8) {
        let (ink, d_u, r) = (self.ink(), d as u32, d as f32 / 2.0);
        if q == 0 { fill_rrect(&mut self.c, x, y, d_u, d_u, r, ink, 1.0); return; }
        if q != 2 { fill_rect(&mut self.c, if q == 1 { x + d / 2 } else { x }, y + 1, (d / 2).max(1) as u32, (d - 2).max(1) as u32, ink); }
        stroke_rrect(&mut self.c, x, y, d_u, d_u, r, ink, 1.0);
    }

    fn list(&mut self, (x, y, w, h): A, (year, month): (i32, u32)) {
        let l = self.line();
        let head = h / 14;
        let name = format!("{} {}", month_name(month, &self.cfg.locale.primary), year);
        self.text((x, y, w, head), &name, self.accent(), true, false);
        let n = crate::calendar::days_in_month(year, month);
        let row = (h - head) / 31;
        for day in 1..=n {
            let Some(date) = NaiveDate::from_ymd_opt(year, month, day) else { continue };
            let ry = y + head + (day as i32 - 1) * row;
            let hol = self.holiday(date);
            let col = self.day_color(date.weekday().num_days_from_monday(), hol.is_some());
            self.text((x, ry, w / 8, row), &day.to_string(), col, true, false);
            if let (Some(t), true) = (hol, self.cfg.calendar.show_holiday_names) { self.text((x + w / 6, ry, w * 5 / 6, row), &t, col, false, false); }
            draw_line_h(&mut self.c, x, ry + row - 1, w, 1, l);
        }
    }

    fn lines(&mut self, (x, y, w, h): A, label: &str, n: u32) {
        let l = self.line();
        let head = h / (n as i32 + 1);
        self.text((x, y, w, head), label, self.accent(), true, false);
        for i in 1..=n as i32 {
            draw_line_h(&mut self.c, x, y + head + i * (h - head) / n as i32 - 1, w, 1, l);
        }
    }

    fn holidays(&mut self, (x, y, w, h): A, year: i32, month: Option<u32>) {
        let mut items = Vec::new();
        for m in month.map_or(1..=12, |m| m..=m) {
            let map = build_holidays(year, m, &self.cfg.custom_holidays, &self.cfg.locale.primary);
            items.extend(map.by_day.iter().filter_map(|(d, n)| n.first().map(|n| format!("{d:02}/{m:02} {n}"))));
        }
        let cols = if w > h { 2 } else { 1 };
        let rows = (items.len() as i32 + cols - 1) / cols;
        let row = h / (rows.max(6) + 1);
        self.text((x, y, w, row), "Festività", self.accent(), true, false);
        for (i, t) in items.iter().enumerate() {
            let (c, r) = (i as i32 / rows.max(1), i as i32 % rows.max(1));
            self.text((x + c * w / cols, y + (r + 1) * row, w / cols - 2, row), t, self.ink(), false, false);
        }
    }

    fn week(&mut self, (x, y, w, h): A, first: NaiveDate) {
        let l = self.line();
        let headers = weekday_headers(self.cfg.calendar.week_start, &self.cfg.locale.primary);
        let (cw, ch) = (w / 4, h / 2);
        for i in 0..8i32 {
            let cell = (x + (i % 4) * cw, y + (i / 4) * ch, cw, ch);
            self.boxed(cell);
            let pad = cw / 20;
            let head = (cell.0 + pad, cell.1 + pad, cw - 2 * pad, ch / 9);
            if i == 7 { self.text(head, "Note", self.accent(), true, false); }
            else {
                let d = first + Duration::days(i64::from(i));
                let hol = self.holiday(d);
                let col = self.day_color(d.weekday().num_days_from_monday(), hol.is_some());
                self.text(head, &format!("{} {}/{}", headers[i as usize], d.day(), d.month()), col, true, false);
                if let Some(t) = hol { self.text((head.0, head.1 + head.3, head.2, ch / 12), &t, col, false, false); }
            }
            for k in 3..10 { draw_line_h(&mut self.c, cell.0 + pad, cell.1 + k * ch / 10, cw - 2 * pad, 1, l); }
        }
    }

    fn hours(&mut self, (x, y, w, h): A) {
        let l = self.line();
        let cw = w * 49 / 100;
        for (k, (name, from)) in [("Mattina", 7), ("Pomeriggio", 14)].into_iter().enumerate() {
            let cx = x + k as i32 * (w - cw);
            let row = h / 8;
            self.text((cx, y, cw, row * 2 / 3), name, self.accent(), true, false);
            for i in 0..7 {
                let ry = y + (i + 1) * row;
                self.text((cx, ry, cw / 5, row / 2), &format!("{:02}:00", from + i), self.ink(), false, false);
                draw_line_h(&mut self.c, cx, ry, cw, 1, l);
            }
        }
    }

    fn frame(&mut self, t: u32) {
        let (w, h) = self.c.dimensions();
        let col = if self.theme == Theme::Pastel { Rgba([244, 184, 204, 255]) } else { rgba(&self.cfg.style.saturday_color) };
        for (x, y, fw, fh) in [(0, 0, w, t), (0, h.saturating_sub(t), w, t), (0, 0, t, h), (w.saturating_sub(t), 0, t, h)] {
            fill_rect(&mut self.c, x as i32, y as i32, fw, fh, col);
        }
    }

    fn triangle(&mut self, p: [(i32, i32); 3], c: Rgba<u8>) {
        draw_polygon_mut(&mut self.c, &p.map(|(x, y)| Point::new(x, y)), c);
    }

    fn geo(&mut self) {
        let Some(s) = self.multi() else { return };
        let (w, h) = (self.c.width() as i32, self.c.height() as i32);
        self.triangle([(0, 0), (w * 3 / 5, 0), (0, h / 4)], rgba(s.months[0]));
        self.triangle([(w, h), (w * 2 / 5, h), (w, h * 3 / 4)], rgba(s.months[1]));
        self.triangle([(w, 0), (w * 4 / 5, 0), (w, h / 10)], rgba(s.months[1]));
        self.triangle([(0, h), (w / 5, h), (0, h * 9 / 10)], rgba(s.months[0]));
    }

    fn bunting(&mut self) {
        let Some(s) = self.multi() else { return };
        let w = self.c.width() as i32;
        let f = w / 16;
        for i in 0..16 {
            self.triangle([(i * f + 1, 0), ((i + 1) * f - 1, 0), (i * f + f / 2, f * 3 / 4)], rgba(s.months[i as usize % 12]));
        }
    }

    /// Fiori stilizzati ai quattro angoli.
    fn flowers(&mut self) {
        let (w, h) = (self.c.width() as i32, self.c.height() as i32);
        let u = w / 40;
        for (i, (cx, cy)) in [(2, 2), (w / u - 2, 3), (3, h / u - 2), (w / u - 3, h / u - 3), (6, 1), (w / u - 1, 7)].into_iter().enumerate() {
            let col = match self.theme {
                // multicolore: tinta del mese corrente e delle due stagioni successive
                Theme::Multi(n) => rgba(SCHEMES[usize::from(n) % SCHEMES.len()].months[(self.month_no as usize - 1 + (i % 3) * 3) % 12]),
                _ => [Rgba([244, 166, 188, 255]), Rgba([186, 170, 236, 255]), Rgba([250, 196, 130, 255])][i % 3],
            };
            let mut dot = |dx: i32, dy: i32, d: i32, c| fill_rrect(&mut self.c, cx * u + dx - d / 2, cy * u + dy - d / 2, d as u32, d as u32, d as f32 / 2.0, c, 0.9);
            for (dx, dy) in [(0, -u), (u, 0), (0, u), (-u, 0)] { dot(dx, dy, u * 3 / 2, col); }
            dot(0, 0, u, Rgba([255, 226, 120, 255]));
        }
    }

    /// Mappa decorativa (non geografica): reticolo, terre e itinerario a punti.
    fn map(&mut self, (x, y, w, h): A) {
        fill_rect(&mut self.c, x, y, w as u32, h as u32, Rgba([205, 229, 240, 255]));
        for (lx, ly, lw, lh) in [(5, 12, 28, 34), (20, 40, 16, 42), (44, 10, 22, 26), (48, 34, 18, 40), (62, 14, 32, 34), (76, 62, 18, 22)] {
            fill_rrect(&mut self.c, x + lx * w / 100, y + ly * h / 100, (lw * w / 100) as u32, (lh * h / 100) as u32, (w / 14) as f32, Rgba([214, 226, 188, 255]), 1.0);
        }
        for i in 1..8 {
            fill_rect(&mut self.c, x + i * w / 8, y, 1, h as u32, Rgba([255, 255, 255, 255]));
            fill_rect(&mut self.c, x, y + i * h / 8, w as u32, 1, Rgba([255, 255, 255, 255]));
        }
        let stops = [(16, 30), (30, 62), (52, 22), (62, 55), (82, 40)];
        let d = (w / 60).max(2);
        let ink = self.ink();
        for p in stops.windows(2) {
            for k in 0..14 {
                let px = x + (p[0].0 * (14 - k) + p[1].0 * k) * w / 1400;
                let py = y + (p[0].1 * (14 - k) + p[1].1 * k) * h / 1400;
                fill_rrect(&mut self.c, px, py, (d / 2).max(1) as u32, (d / 2).max(1) as u32, d as f32 / 4.0, ink, 0.8);
            }
        }
        for (sx, sy) in stops {
            fill_rrect(&mut self.c, x + sx * w / 100 - d, y + sy * h / 100 - d, (2 * d) as u32, (2 * d) as u32, d as f32, Rgba([214, 60, 60, 255]), 1.0);
        }
    }

    fn element(&mut self, el: El, area: A, (year, month): (i32, u32), first: NaiveDate) {
        let annual = self.spec.annual;
        let rect = |[x, y, w, h]: R| (area.0 + (x * area.2 as f32) as i32, area.1 + (y * area.3 as f32) as i32, (w * area.2 as f32) as i32, (h * area.3 as f32) as i32);
        match el {
            Photo(_) | Polaroid(..) | Frame(_) | Flowers | Map(_) => {} // sfondo e foto: disegnati prima
            DarkTitle(r) => {
                let (x, y, w, h) = rect(r);
                fill_rect(&mut self.c, x, y, w.max(1) as u32, h.max(1) as u32, Rgba([28, 30, 38, 255]));
                let t = format!("{} {}", month_name(month, &self.cfg.locale.primary), year);
                self.text((x, y + h / 6, w, h * 2 / 3), &t, Rgba([255, 255, 255, 255]), true, true);
            }
            Table(r, rows) => {
                let (x, y, w, h) = rect(r);
                let rh = h / (rows as i32 + 1);
                let split = w / 5;
                self.text((x, y, split, rh), "Giorno", self.accent(), true, true);
                self.text((x + split, y, w - split, rh), "Nota", self.accent(), true, true);
                for i in 0..=rows as i32 {
                    self.boxed((x, y + i * rh, split, rh));
                    self.boxed((x + split, y + i * rh, w - split, rh));
                }
            }
            LunarYear(r, cols) | ColorYear(r, cols) => {
                let (x, y, w, h) = rect(r);
                let (cols, rows) = (cols.max(1) as i32, 12u32.div_ceil(cols.max(1)) as i32);
                let lunar = matches!(el, LunarYear(..));
                for m in 0..12i32 {
                    let gap = w / 80;
                    let a = (x + (m % cols) * w / cols + gap, y + (m / cols) * h / rows + gap, w / cols - 2 * gap, h / rows - 2 * gap);
                    if !lunar {
                        const P: [[u8; 3]; 6] = [[214, 68, 68], [230, 140, 40], [200, 170, 30], [60, 150, 80], [50, 120, 200], [130, 80, 180]];
                        let [cr, cg, cb] = P[m as usize % 6];
                        stroke_rrect(&mut self.c, a.0, a.1, a.2.max(1) as u32, a.3.max(1) as u32, gap as f32, Rgba([cr, cg, cb, 255]), (gap / 2).max(1) as f32);
                    }
                    self.month((a.0 + gap / 2, a.1 + gap / 2, a.2 - gap, a.3 - gap), (year, m as u32 + 1), true, false, lunar);
                }
            }
            Months(r, from, n, cols) => {
                let (x, y, w, h) = rect(r);
                let (cols, rows) = (cols.max(1) as i32, n.div_ceil(cols.max(1)) as i32);
                for i in 0..n as i32 {
                    let gap = h / 80;
                    self.month((x + (i % cols) * w / cols, y + (i / cols) * h / rows, w / cols, h / rows - gap), (year, from + i as u32), true, false, false);
                }
            }
            Badge(r) => {
                let (x, y, w, h) = rect(r);
                let d = w.min(h);
                let (bx, by) = (x + (w - d) / 2, y + (h - d) / 2);
                fill_rrect(&mut self.c, bx, by, d as u32, d as u32, d as f32 / 2.0, rgba(&self.cfg.style.banner_color), 1.0);
                stroke_rrect(&mut self.c, bx, by, d as u32, d as u32, d as f32 / 2.0, Rgba([255, 255, 255, 255]), (d / 30).max(1) as f32);
                self.text((bx + d / 10, by + d / 3, d * 4 / 5, d / 3), &year.to_string(), rgba(&self.cfg.style.banner_text_color), true, true);
            }
            Quote(r) => {
                let (x, y, w, h) = rect(r);
                let custom = self.cfg.template_opts.promo_text.trim();
                let q = if custom.is_empty() || custom == "Promozione" { "Un anno di momenti da ricordare" } else { custom };
                // due righe, spezzate sullo spazio più vicino alla metà
                let cut = q.match_indices(' ').map(|(i, _)| i).min_by_key(|i| i.abs_diff(q.len() / 2)).unwrap_or(q.len());
                let (a, b) = q.split_at(cut);
                let lines = [format!("“{a}"), format!("{}”", b.trim())];
                for (i, l) in lines.iter().enumerate() {
                    self.text((x, y + i as i32 * h * 2 / 5, w, h * 2 / 5), l, self.accent(), true, true);
                }
                self.text((x, y + h * 4 / 5, w, h / 6), &year.to_string(), self.ink(), false, true);
            }
            Title(r) => {
                let a = rect(r);
                let name = month_name(month, &self.cfg.locale.primary);
                let t = if annual { year.to_string() } else if self.spec.weekly() { format!("Settimana {} · {} {}", first.iso_week().week(), name, year) }
                    else { format!("{name} {year}") };
                let banner = self.theme == Theme::Bicolor || self.theme == Theme::Dark;
                if self.theme == Theme::Neon {
                    let l = self.line();
                    stroke_rrect(&mut self.c, a.0, a.1, a.2.max(1) as u32, a.3.max(1) as u32, a.3 as f32 / 6.0, l, (a.3 / 25).max(1) as f32);
                }
                let color = if let Some(s) = self.multi() {
                    let (w, h) = (a.2.max(1) as u32, a.3.max(1) as u32);
                    fill_rrect(&mut self.c, a.0, a.1, w, h, a.3 as f32 * 0.12, rgba(s.months[month as usize - 1]), 1.0);
                    // filetto: 12 segmenti (annuale) o colore di bordo
                    let strip = (a.3 / 10).max(1);
                    if annual {
                        for (i, c) in s.months.iter().enumerate() {
                            fill_rect(&mut self.c, a.0 + i as i32 * a.2 / 12, a.1 + a.3 - strip, (a.2 / 12 + 1) as u32, strip as u32, rgba(c));
                        }
                    } else {
                        fill_rect(&mut self.c, a.0, a.1 + a.3 - strip, w, strip as u32, rgba(s.trim));
                    }
                    rgba(s.head_fg)
                } else if let Some(p) = self.pal() {
                    fill_rrect(&mut self.c, a.0, a.1, a.2.max(1) as u32, a.3.max(1) as u32, a.3 as f32 * p.radius, rgba(p.head), 1.0);
                    rgba(p.head_fg)
                } else if banner {
                    let bg = if self.theme == Theme::Dark { Rgba([8, 9, 12, 255]) } else { rgba(&self.cfg.style.banner_color) };
                    fill_rect(&mut self.c, a.0, a.1, a.2.max(1) as u32, a.3.max(1) as u32, bg);
                    if self.theme == Theme::Dark { self.accent() } else { rgba(&self.cfg.style.banner_text_color) }
                } else { self.accent() };
                self.text((a.0, a.1 + a.3 / 8, a.2, a.3 * 3 / 4), &t, color, true, true);
            }
            Grid(r, off) => {
                let big = r[2] > 0.4;
                let moon = self.spec.front.iter().any(|e| matches!(e, Moon(_)));
                self.month(rect(r), add_months(year, month, off), self.spec.step > 1, big, moon);
            }
            List(r, off) => self.list(rect(r), add_months(year, month, off)),
            Year(r, cols, by_col) => {
                let (x, y, w, h) = rect(r);
                let (cols, rows) = (cols as i32, 12 / cols as i32);
                for m in 0..12 {
                    let (c, rw) = if by_col { (m / rows, m % rows) } else { (m % cols, m / cols) };
                    let gap = w / 80;
                    self.month((x + c * w / cols + gap, y + rw * h / rows, w / cols - 2 * gap, h / rows - gap), (year, m as u32 + 1), true, false, false);
                }
            }
            Minis(r) => {
                let (x, y, w, h) = rect(r);
                self.month((x, y, w, h * 47 / 100), add_months(year, month, -1), true, false, false);
                self.month((x, y + h * 53 / 100, w, h * 47 / 100), add_months(year, month, 1), true, false, false);
            }
            Strip(r) => {
                let (x, y, w, h) = rect(r);
                let n = crate::calendar::days_in_month(year, month) as i32;
                for d in 1..=n {
                    let Some(date) = NaiveDate::from_ymd_opt(year, month, d as u32) else { continue };
                    let (cx, cw) = (x + (d - 1) * w / n, w / n);
                    let col = self.day_color(date.weekday().num_days_from_monday(), self.holiday(date).is_some());
                    let initial: String = weekday_headers(crate::config::Weekday::Monday, &self.cfg.locale.primary)[date.weekday().num_days_from_monday() as usize].chars().take(1).collect();
                    self.boxed((cx, y, cw, h));
                    self.text((cx, y, cw, h / 2), &initial, col, false, true);
                    self.text((cx, y + h / 2, cw, (h / 2).min(cw)), &d.to_string(), col, true, true);
                }
            }
            Lines(r, label, n) => self.lines(rect(r), label, n),
            Holidays(r) => self.holidays(rect(r), year, (!annual).then_some(month)),
            Moon(r) => {
                let (x, y, w, h) = rect(r);
                crate::render::templates::draw_moon_sun_strip(self.cfg, &mut self.c, &self.f, x, y, w, h, year, month);
            }
            Promo(r) if self.multi().is_some() => {
                let (x, y, w, h) = rect(r);
                let Some(s) = self.multi() else { return };
                let promo = self.cfg.template_opts.promo_text.clone();
                for (i, (t, m)) in [(promo.as_str(), 6), ("Tel. ____________", 10), ("Web ____________", 0)].into_iter().enumerate() {
                    let cx = x + i as i32 * w / 3;
                    fill_rect(&mut self.c, cx, y, (w / 3 - 2).max(1) as u32, h.max(1) as u32, rgba(s.months[m]));
                    self.text((cx + w / 60, y + h / 4, w / 3 - w / 30, h / 2), t, rgba(s.head_fg), true, true);
                }
            }
            Geo | Bunting => {}
            Cards(r, cols) => {
                let (x, y, w, h) = rect(r);
                let (cols, rows) = (cols.max(1) as i32, 12u32.div_ceil(cols.max(1)) as i32);
                for m in 0..12i32 {
                    let gap = w / 60;
                    let (cx, cy) = (x + (m % cols) * w / cols + gap / 2, y + (m / cols) * h / rows + gap / 2);
                    let (cw, ch) = ((w / cols - gap).max(1), (h / rows - gap).max(1));
                    draw_shadow(&mut self.c, cx, cy, cw as u32, ch as u32, gap as f32, gap as f32 * 0.6);
                    let fill = self.multi().map_or(Rgba([255, 255, 255, 255]), |s| rgba(s.cell));
                    fill_rrect(&mut self.c, cx, cy, cw as u32, ch as u32, gap as f32, fill, 1.0);
                    self.month((cx + gap / 3, cy + gap / 3, cw - 2 * gap / 3, ch - 2 * gap / 3), (year, m as u32 + 1), true, false, false);
                }
            }
            Quarters(r) => {
                let (x, y, w, h) = rect(r);
                for q in 0..4i32 {
                    let (qy, qh) = (y + q * h / 4, h / 4 - h / 100);
                    let head = qh / 7;
                    let col = self.multi().map_or(self.accent(), |s| rgba(s.months[q as usize * 3]));
                    let fg = self.multi().map_or(Rgba([255, 255, 255, 255]), |s| rgba(s.head_fg));
                    fill_rrect(&mut self.c, x, qy, w.max(1) as u32, head.max(1) as u32, head as f32 * 0.3, col, 1.0);
                    self.text((x, qy, w, head), &format!("{}° trimestre", q + 1), fg, true, true);
                    for k in 0..3i32 {
                        self.month((x + k * w / 3 + w / 100, qy + head + 1, w / 3 - w / 50, qh - head - 2), (year, (q * 3 + k) as u32 + 1), true, false, false);
                    }
                }
            }
            Promo(r) => {
                let (x, y, w, h) = rect(r);
                fill_rect(&mut self.c, x, y, w.max(1) as u32, h.max(1) as u32, rgba(&self.cfg.style.banner_color));
                let t = self.cfg.template_opts.promo_text.clone();
                self.text((x + w / 40, y + h / 4, w * 19 / 20, h / 2), &t, rgba(&self.cfg.style.banner_text_color), true, true);
            }
            Week(r) => self.week(rect(r), first),
            Hours(r) => self.hours(rect(r)),
        }
    }
}

/// Some(quarto) se la fase cambia in quel giorno.
fn moon_quarter(d: NaiveDate) -> Option<u8> {
    let base = NaiveDate::from_ymd_opt(2000, 1, 6)?;
    let q = |d: NaiveDate| (((d - base).num_days() as f64 / 29.530_588_853).rem_euclid(1.0) * 4.0).floor() as u8 % 4;
    let now = q(d);
    (now != q(d - Duration::days(1))).then_some(now)
}

/// Pagina di una variante: `week` è l'indice settimana (solo settimanali), `side` 0 fronte / 1 retro.
pub fn render(cfg: &AppConfig, spec: &'static Spec, year: i32, month: u32, side: u32, week: Option<u32>) -> Result<RgbaImage> {
    let (w, h) = cfg.page.pixel_size();
    let canvas = match spec.theme {
        Theme::Multi(i) => {
            let s = &SCHEMES[usize::from(i) % SCHEMES.len()];
            make_background(w, h, &crate::config::Background::Gradient { from: s.bg.0.into(), to: s.bg.1.into() })
        }
        Theme::Tinta(i) => {
            let p = &PALETTES[usize::from(i) % PALETTES.len()];
            make_background(w, h, &crate::config::Background::Gradient { from: p.bg.0.into(), to: p.bg.1.into() })
        }
        Theme::Dark => RgbaImage::from_pixel(w, h, Rgba([22, 24, 29, 255])),
        Theme::Neon => RgbaImage::from_pixel(w, h, Rgba([10, 8, 24, 255])),
        Theme::Mono => RgbaImage::from_pixel(w, h, Rgba([255, 255, 255, 255])),
        Theme::Pastel => RgbaImage::from_pixel(w, h, Rgba([255, 250, 246, 255])),
        _ => make_background(w, h, &cfg.style.background),
    };
    let first = match week {
        Some(i) => week_start(cfg, i),
        None => week_start(cfg, 0).max(NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default()),
    };
    let mut ctx = Ctx { cfg, c: canvas, f: load_font(&cfg.style.font_path)?, theme: spec.theme, spec, month_no: month.clamp(1, 12) };
    let els = if side == 0 { spec.front } else { spec.back };
    for el in els {
        match *el {
            Flowers => ctx.flowers(),
            Geo => ctx.geo(),
            Bunting => ctx.bunting(),
            Frame(mm) => ctx.frame((mm / 25.4 * cfg.page.dpi as f32) as u32),
            Map([x, y, mw, mh]) => {
                let (ax, ay, aw, ah) = monthly::rect_pixels(cfg, monthly::content_norm(cfg));
                ctx.map((ax + (x * aw as f32) as i32, ay + (y * ah as f32) as i32, (mw * aw as f32) as i32, (mh * ah as f32) as i32));
            }
            _ => {}
        }
    }
    let angles: Vec<Option<f32>> = els.iter().filter_map(|e| match e { Photo(_) => Some(None), Polaroid(_, a) => Some(Some(*a)), _ => None }).collect();
    for ((r, m), angle) in photo_slots(cfg, month, side).into_iter().zip(angles) {
        let (x, y, pw, ph) = monthly::rect_pixels(cfg, r);
        let path = cfg.photo.path_for_month(m);
        let paint = |c: &mut RgbaImage, x: i32, y: i32, w: u32, h: u32| match &path {
            Some(p) => place_photo_path(c, &cfg.photo, Some(p.as_path()), x.into(), y.into(), w, h),
            None => draw_photo_placeholder(c, x, y, w, h, rgba(&cfg.style.saturday_color)),
        };
        match angle {
            None => paint(&mut ctx.c, x, y, pw, ph),
            Some(deg) => {
                // cartoncino su tela più grande, poi ruotato
                let (pad, b) = (pw.max(ph) / 4, pw / 18);
                let mut card = RgbaImage::new(pw + 2 * pad, ph + 2 * pad);
                fill_rect(&mut card, pad as i32, pad as i32, pw, ph, Rgba([255, 255, 255, 255]));
                stroke_rrect(&mut card, pad as i32, pad as i32, pw, ph, 0.0, Rgba([170, 170, 170, 255]), 1.0);
                paint(&mut card, (pad + b) as i32, (pad + b) as i32, pw.saturating_sub(2 * b).max(1), ph.saturating_sub(5 * b).max(1));
                let rot = imageproc::geometric_transformations::rotate_about_center(&card, deg.to_radians(),
                    imageproc::geometric_transformations::Interpolation::Bilinear, Rgba([0, 0, 0, 0]));
                image::imageops::overlay(&mut ctx.c, &rot, i64::from(x) - i64::from(pad), i64::from(y) - i64::from(pad));
            }
        }
    }
    let (x, y, aw, ah) = monthly::rect_pixels(cfg, monthly::content_norm(cfg));
    let area = (x, y, aw as i32, ah as i32);
    // velatura chiara dietro il testo (sotto le foto resta lo sfondo)
    if matches!(spec.theme, Theme::Std | Theme::Bicolor) {
        for el in els {
            if let Grid([rx, ry, rw, rh], _) | List([rx, ry, rw, rh], _) | Year([rx, ry, rw, rh], ..) | Week([rx, ry, rw, rh]) | Holidays([rx, ry, rw, rh]) | Months([rx, ry, rw, rh], ..) | Table([rx, ry, rw, rh], _)
                | LunarYear([rx, ry, rw, rh], _) | ColorYear([rx, ry, rw, rh], _) = *el {
                fill_rrect(&mut ctx.c, area.0 + (rx * aw as f32) as i32, area.1 + (ry * ah as f32) as i32, (rw * aw as f32) as u32, (rh * ah as f32) as u32, 4.0, Rgba([255, 255, 255, 255]), 0.93);
            }
        }
    }
    for el in els {
        ctx.element(*el, area, (year, month), first);
    }
    Ok(ctx.c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variants_render_and_paginate() -> Result<()> {
        for s in &SPECS {
            let mut cfg = AppConfig::default();
            cfg.apply_template(s.t);
            cfg.page.dpi = 48;
            for side in 0..s.sides() { monthly::render_page_at(&cfg, side)?; }
            assert!(cfg.page_count() >= 1, "{}", s.label);
        }
        for (cat, n) in [(Cat::Parete, 54), (Cat::Tavolo, 43), (Cat::Organizer, 34), (Cat::Tascabile, 29), (Cat::Poster, 41)] {
            assert_eq!(SPECS.iter().filter(|s| s.cat == cat).count(), n);
        }
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::OrganizerBimestre);
        assert_eq!(cfg.page_count(), 6);
        cfg.apply_template(Template::OrganizerSettimanaOrizz);
        assert!((13..=15).contains(&cfg.page_count()));
        Ok(())
    }

    #[test]
    fn generated_catalog_is_multicolor_distinct_and_serializable() -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        let mut labels = std::collections::HashSet::new();
        for s in SPECS.iter().chain(crate::render::catalogo::EXTRA.iter()) {
            let new_label = labels.insert(s.label);
            let mut cfg = AppConfig::default();
            cfg.apply_template(s.t);
            cfg.page.dpi = 48;
            let mut px = Vec::new();
            let mut hues = std::collections::HashSet::new();
            for side in 0..s.sides() {
                let img = monthly::render_page_at(&cfg, side)?;
                for p in img.pixels() {
                    let [r, g, b, _] = p.0.map(f32::from);
                    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
                    if max - min < 45.0 { continue; }
                    let h = if max == r { ((g - b) / (max - min)).rem_euclid(6.0) } else if max == g { (b - r) / (max - min) + 2.0 } else { (r - g) / (max - min) + 4.0 };
                    hues.insert((h * 2.0) as u8);
                }
                px.extend(img.into_raw());
            }
            if let Template::Extra(_) = s.t {
                assert!(new_label, "etichetta doppia: {}", s.label);
                assert!(hues.len() >= 3, "monocromatico: {} {hues:?}", s.label);
                assert!(seen.insert(px), "duplicato: {}", s.label);
                let json = serde_json::to_string(&cfg.calendar)?;
                assert_eq!(serde_json::from_str::<crate::config::CalendarConfig>(&json)?.template, s.t);
                assert_eq!(toml::from_str::<crate::config::CalendarConfig>(&toml::to_string(&cfg.calendar)?)?.template, s.t);
            } else {
                seen.insert(px);
            }
        }
        // export 300 DPI di una variante generata
        let dir = tempfile::tempdir()?;
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::Extra(0));
        cfg.page.dpi = 300;
        cfg.output.dir = dir.path().into();
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(image::image_dimensions(&jpg[0])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }

    #[test]
    fn palette_variants_and_canvas_presets_are_distinct() -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        let tinted = SPECS.iter().filter(|s| matches!(s.theme, Theme::Tinta(_))).map(|s| s.t);
        for t in tinted.chain(crate::render::tinte::CANVAS) {
            let mut cfg = AppConfig::default();
            cfg.apply_template(t);
            cfg.page.dpi = 48;
            assert!(seen.insert(monthly::render_page_at(&cfg, 0)?.into_raw()), "duplicato: {t:?}");
        }
        assert_eq!(seen.len(), 63);
        // export 300 DPI di un preset canvas
        let dir = tempfile::tempdir()?;
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::TintaCanvasNeon);
        assert_eq!(cfg.calendar.template, Template::CustomCanvas);
        cfg.calendar.months = 1;
        cfg.output.dir = dir.path().into();
        cfg.page.dpi = 300;
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(image::image_dimensions(&jpg[0])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }

    #[test]
    fn multicolor_templates_use_many_hues_and_export() -> Result<()> {
        let multi: Vec<_> = SPECS.iter().filter(|s| matches!(s.theme, Theme::Multi(_))).collect();
        assert_eq!(multi.len(), 101);
        for s in &multi {
            let mut cfg = AppConfig::default();
            cfg.apply_template(s.t);
            cfg.page.dpi = 48;
            let mut hues = std::collections::HashSet::new();
            for side in 0..s.sides() {
                for p in monthly::render_page_at(&cfg, side)?.pixels() {
                    let [r, g, b, _] = p.0.map(f32::from);
                    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
                    if max - min < 45.0 { continue; }
                    let h = if max == r { ((g - b) / (max - min)).rem_euclid(6.0) } else if max == g { (b - r) / (max - min) + 2.0 } else { (r - g) / (max - min) + 4.0 };
                    hues.insert((h * 2.0) as u8);
                }
            }
            assert!(hues.len() >= 3, "monocromatico: {} {hues:?}", s.label);
        }
        let dir = tempfile::tempdir()?;
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::PosterMultiCard);
        cfg.output.dir = dir.path().into();
        cfg.page.dpi = 300;
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(image::image_dimensions(&jpg[0])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }

    #[test]
    fn new_wall_templates_are_distinct() -> Result<()> {
        let mut seen = std::collections::HashSet::new();
        for s in SPECS.iter().filter(|s| s.cat == Cat::Parete) {
            let mut cfg = AppConfig::default();
            cfg.apply_template(s.t);
            cfg.page.dpi = 48;
            let mut px = monthly::render_page_at(&cfg, 0)?.into_raw();
            if s.sides() == 2 { px.extend(monthly::render_page_at(&cfg, 1)?.into_raw()); }
            assert!(seen.insert(px), "duplicato: {}", s.label);
        }
        // export reale 300 DPI fronte/retro
        let dir = tempfile::tempdir()?;
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::PareteRetroTabella);
        cfg.calendar.months = 1;
        cfg.output.dir = dir.path().into();
        cfg.page.dpi = 300;
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(jpg.len(), 2);
        assert_eq!(image::image_dimensions(&jpg[1])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }

    #[test]
    fn posters_are_distinct_and_export_300dpi() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let posters: Vec<_> = SPECS.iter().filter(|s| s.cat == Cat::Poster).collect();
        let mut seen = std::collections::HashSet::new();
        for s in &posters {
            let mut cfg = AppConfig::default();
            cfg.apply_template(s.t);
            cfg.page.dpi = 48;
            assert!(seen.insert(monthly::render_page_at(&cfg, 0)?.into_raw()), "duplicato: {}", s.label);
        }
        // un export reale a 300 DPI (A3, polaroid)
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::PosterPolaroid);
        cfg.page.dpi = 300;
        cfg.output.dir = dir.path().into();
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(image::image_dimensions(&jpg[0])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }

    #[test]
    fn duplex_exports_jpg_and_pdf_300dpi() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::PocketPiega3Ante);
        cfg.page.dpi = 300;
        cfg.output.dir = dir.path().into();
        let pages = crate::render::render_all(&cfg)?;
        let jpg = crate::render::export_jpg(&pages, &cfg)?;
        assert_eq!(jpg.len(), 2);
        assert_ne!(jpg[0], jpg[1]);
        assert_eq!(image::image_dimensions(&jpg[0])?, cfg.page.pixel_size());
        crate::print::check_pdf(&crate::render::export_pdf(&pages, &cfg)?)?;
        Ok(())
    }
}
