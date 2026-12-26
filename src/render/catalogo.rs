//! Catalogo generato: layout × schema multicolore. Indici `Template::Extra(i)` salvati nei progetti:
//! aggiungere nuovi gruppi solo IN CODA.
use super::varianti::{Cat, El, El::*, Spec, Theme};
use crate::config::{Orientation, Template};
use std::sync::LazyLock;

type L = (&'static str, (f32, f32), &'static [El], &'static [El]);

const V: (f32, f32) = (210.0, 297.0);
const O: (f32, f32) = (297.0, 210.0);
const DO: (f32, f32) = (210.0, 148.0);
const DV: (f32, f32) = (148.0, 210.0);
const T: El = Title([0.0, 0.0, 1.0, 0.11]);

const POSTER: [L; 4] = [
    ("card e foto", (297.0, 420.0), &[Photo([0.0, 0.0, 1.0, 0.34]), Title([0.0, 0.36, 1.0, 0.07]), Cards([0.0, 0.45, 1.0, 0.55], 4)], &[]),
    ("trimestri", (297.0, 420.0), &[Title([0.0, 0.0, 1.0, 0.08]), Photo([0.0, 0.1, 1.0, 0.3]), Quarters([0.0, 0.43, 1.0, 0.57])], &[]),
    ("dittico", (420.0, 297.0), &[Photo([0.0, 0.0, 0.24, 0.49]), Photo([0.0, 0.51, 0.24, 0.49]), Title([0.26, 0.0, 0.74, 0.11]), ColorYear([0.26, 0.13, 0.74, 0.87], 4)], &[]),
    ("festoni", (420.0, 297.0), &[Bunting, Title([0.0, 0.09, 0.62, 0.11]), Year([0.0, 0.22, 0.62, 0.78], 4, false), Photo([0.65, 0.09, 0.35, 0.91])], &[]),
];
const WALL_SAME: [L; 4] = [
    ("fascia alta", V, &[T, Photo([0.0, 0.13, 1.0, 0.4]), Grid([0.0, 0.55, 1.0, 0.45], 0)], &[]),
    ("colonna mini", O, &[Photo([0.0, 0.0, 0.5, 1.0]), Title([0.52, 0.0, 0.48, 0.11]), Grid([0.52, 0.13, 0.48, 0.6], 0), Minis([0.52, 0.76, 0.48, 0.24])], &[]),
    ("foto bassa", V, &[T, Grid([0.0, 0.13, 1.0, 0.48], 0), Photo([0.0, 0.64, 1.0, 0.36])], &[]),
    ("doppio mese", O, &[T, Grid([0.0, 0.13, 0.49, 0.64], 0), Grid([0.51, 0.13, 0.49, 0.64], 1), Lines([0.0, 0.8, 1.0, 0.2], "Note", 3)], &[]),
];
const WALL_SEP: [L; 6] = [
    ("copertina piena", V, &[Photo([0.0, 0.0, 1.0, 0.87]), Title([0.0, 0.89, 1.0, 0.11])], &[T, Grid([0.0, 0.13, 1.0, 0.87], 0)]),
    ("dittico e note", V, &[Photo([0.0, 0.0, 1.0, 0.495]), Photo([0.0, 0.505, 1.0, 0.495])], &[T, Grid([0.0, 0.13, 1.0, 0.6], 0), Lines([0.0, 0.76, 1.0, 0.24], "Note", 5)]),
    ("orizzontale e mini", O, &[Photo([0.0, 0.0, 1.0, 1.0])], &[T, Grid([0.0, 0.13, 0.72, 0.87], 0), Minis([0.74, 0.13, 0.26, 0.87])]),
    ("trittico", O, &[Photo([0.0, 0.0, 0.325, 0.84]), Photo([0.3375, 0.0, 0.325, 0.84]), Photo([0.675, 0.0, 0.325, 0.84]), Title([0.0, 0.87, 1.0, 0.13])], &[T, Grid([0.0, 0.13, 0.7, 0.87], 0), Holidays([0.72, 0.13, 0.28, 0.87])]),
    ("festa", V, &[Bunting, Photo([0.0, 0.1, 1.0, 0.76]), Title([0.0, 0.89, 1.0, 0.11])], &[Bunting, Title([0.0, 0.09, 1.0, 0.1]), Grid([0.0, 0.21, 1.0, 0.79], 0)]),
    ("angoli elenco", O, &[Geo, Photo([0.08, 0.06, 0.84, 0.76]), Title([0.0, 0.85, 1.0, 0.12])], &[T, List([0.0, 0.13, 0.49, 0.87], 0), Grid([0.51, 0.13, 0.49, 0.87], 0)]),
];
const WALL_YEAR: [L; 6] = [
    ("anno a card", V, &[T, Cards([0.0, 0.13, 1.0, 0.87], 3)], &[]),
    ("anno orizzontale", O, &[T, Cards([0.0, 0.13, 1.0, 0.87], 4)], &[]),
    ("quattro stagioni", V, &[T, Photo([0.0, 0.13, 1.0, 0.27]), Quarters([0.0, 0.42, 1.0, 0.58])], &[]),
    ("anno e foto", O, &[Photo([0.66, 0.0, 0.34, 1.0]), Title([0.0, 0.0, 0.64, 0.11]), ColorYear([0.0, 0.13, 0.64, 0.87], 4)], &[]),
    ("anno e feste", V, &[T, Year([0.0, 0.13, 1.0, 0.64], 3, false), Holidays([0.0, 0.79, 1.0, 0.21])], &[]),
    ("anno festoni", O, &[Bunting, Title([0.0, 0.09, 1.0, 0.11]), Year([0.0, 0.22, 1.0, 0.78], 6, false)], &[]),
];
const DESK_SAME: [L; 4] = [
    ("foto sinistra", DO, &[Photo([0.0, 0.0, 0.42, 1.0]), Title([0.44, 0.0, 0.56, 0.15]), Grid([0.44, 0.17, 0.56, 0.83], 0)], &[]),
    ("foto e striscia", DO, &[Photo([0.0, 0.0, 1.0, 0.6]), Title([0.0, 0.62, 1.0, 0.14]), Strip([0.0, 0.79, 1.0, 0.21])], &[]),
    ("verticale", DV, &[T, Photo([0.0, 0.13, 1.0, 0.37]), Grid([0.0, 0.52, 1.0, 0.48], 0)], &[]),
    ("due mesi", DO, &[T, Grid([0.0, 0.13, 0.49, 0.87], 0), Grid([0.51, 0.13, 0.49, 0.87], 1)], &[]),
];
const DESK_SEP: [L; 6] = [
    ("fronte pieno", DO, &[Photo([0.0, 0.0, 1.0, 0.83]), Title([0.0, 0.85, 1.0, 0.15])], &[T, Grid([0.0, 0.13, 1.0, 0.87], 0)]),
    ("dittico", DO, &[Photo([0.0, 0.0, 0.495, 0.83]), Photo([0.505, 0.0, 0.495, 0.83]), Title([0.0, 0.85, 1.0, 0.15])], &[T, Grid([0.0, 0.13, 0.62, 0.87], 0), Lines([0.64, 0.13, 0.36, 0.87], "Note", 9)]),
    ("verticale", DV, &[Photo([0.0, 0.0, 1.0, 0.86]), Title([0.0, 0.88, 1.0, 0.12])], &[T, Grid([0.0, 0.13, 1.0, 0.6], 0), Minis([0.0, 0.76, 1.0, 0.24])]),
    ("elenco", DV, &[Photo([0.06, 0.04, 0.88, 0.78]), Title([0.0, 0.86, 1.0, 0.12])], &[T, List([0.0, 0.13, 1.0, 0.87], 0)]),
    ("trittico", DO, &[Photo([0.0, 0.0, 0.325, 1.0]), Photo([0.3375, 0.0, 0.325, 1.0]), Photo([0.675, 0.0, 0.325, 1.0])], &[T, Grid([0.0, 0.13, 0.68, 0.87], 0), Holidays([0.7, 0.13, 0.3, 0.87])]),
    ("angoli", DO, &[Geo, Photo([0.1, 0.06, 0.8, 0.74]), Title([0.0, 0.83, 1.0, 0.14])], &[Geo, T, Grid([0.0, 0.13, 1.0, 0.87], 0)]),
];
const DESK_YEAR: [L; 5] = [
    ("anno a card", DO, &[T, Cards([0.0, 0.13, 1.0, 0.87], 4)], &[]),
    ("anno e foto", DO, &[Photo([0.0, 0.0, 0.34, 1.0]), Title([0.36, 0.0, 0.64, 0.13]), ColorYear([0.36, 0.15, 0.64, 0.85], 4)], &[]),
    ("anno verticale", DV, &[T, Year([0.0, 0.13, 1.0, 0.87], 3, false)], &[]),
    ("stagioni e foto", DV, &[Photo([0.0, 0.0, 1.0, 0.3]), Title([0.0, 0.32, 1.0, 0.08]), Quarters([0.0, 0.42, 1.0, 0.58])], &[]),
    ("anno largo", DO, &[T, Year([0.0, 0.13, 1.0, 0.87], 6, false)], &[]),
];
const ORGANIZER: [L; 4] = [
    ("planner e feste", O, &[Bunting, Title([0.0, 0.09, 1.0, 0.11]), Week([0.0, 0.22, 0.7, 0.78]), Holidays([0.72, 0.22, 0.28, 0.78])], &[]),
    ("mese e ore", O, &[T, Grid([0.0, 0.13, 0.5, 0.87], 0), Hours([0.52, 0.13, 0.48, 0.87])], &[]),
    ("tabella", DV, &[T, Grid([0.0, 0.13, 1.0, 0.42], 0), Table([0.0, 0.58, 1.0, 0.42], 8)], &[]),
    ("appunti", DV, &[Bunting, Title([0.0, 0.09, 1.0, 0.11]), List([0.0, 0.22, 0.48, 0.78], 0), Lines([0.52, 0.22, 0.48, 0.78], "Appunti", 14)], &[]),
];
const POCKET: [L; 5] = [
    ("card", (105.0, 148.0), &[T, Cards([0.0, 0.13, 1.0, 0.87], 3)], &[]),
    ("wallet", (85.0, 55.0), &[Title([0.0, 0.0, 1.0, 0.16]), ColorYear([0.0, 0.18, 1.0, 0.82], 6)], &[]),
    ("foto", (105.0, 148.0), &[Photo([0.0, 0.0, 1.0, 0.3]), Title([0.0, 0.32, 1.0, 0.08]), ColorYear([0.0, 0.42, 1.0, 0.58], 4)], &[]),
    ("stagioni", (148.0, 105.0), &[Title([0.0, 0.0, 1.0, 0.16]), Quarters([0.0, 0.18, 1.0, 0.82])], &[]),
    ("fronte e retro", (85.0, 55.0), &[Photo([0.0, 0.0, 1.0, 0.72]), Title([0.0, 0.75, 1.0, 0.25])], &[Year([0.0, 0.0, 1.0, 1.0], 6, false)]),
];

const NOMI: [&str; 16] = ["arcobaleno", "geometrico", "pastello", "rosso e oro", "stagioni", "pastello split", "notte", "viola",
    "primavera", "estate", "autunno", "inverno", "natale", "caramella", "neon", "gioiello"];

/// Solo schemi con almeno tre tinte.
const SCELTI: [usize; 10] = [0, 2, 4, 5, 8, 9, 12, 13, 14, 15];

/// (categoria, etichetta, layout, quantità, annuale)
const GRUPPI: [(Cat, &str, &[L], usize, bool); 9] = [
    (Cat::Poster, "Poster", &POSTER, 4, true),
    (Cat::Parete, "Parete", &WALL_SAME, 4, false),
    (Cat::Parete, "Parete F/R", &WALL_SEP, 39, false),
    (Cat::Parete, "Parete", &WALL_YEAR, 38, true),
    (Cat::Tavolo, "Tavolo", &DESK_SAME, 21, false),
    (Cat::Tavolo, "Tavolo F/R", &DESK_SEP, 41, false),
    (Cat::Tavolo, "Tavolo", &DESK_YEAR, 40, true),
    (Cat::Organizer, "Organizer", &ORGANIZER, 16, false),
    (Cat::Tascabile, "Tascabile", &POCKET, 21, true),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DesignMode { Periodic, Annual }

#[derive(Clone, Copy)]
pub struct TemplateEntry {
    pub id: Template,
    pub category: Cat,
    pub orientation: Orientation,
    /// indice del `LayoutKind` nel gruppo
    pub layout: usize,
    pub palette_id: u8,
    /// cornice del preset in mm (0 = nessuna)
    pub frame_mm: u8,
    pub design_mode: DesignMode,
}

/// Aggiunge la cornice del preset al layout (una sola allocazione per processo).
fn framed(els: &'static [El], mm: u8) -> &'static [El] {
    if mm == 0 || els.is_empty() { return els; }
    let mut v = vec![Frame(f32::from(mm))];
    v.extend_from_slice(els);
    Box::leak(v.into_boxed_slice())
}

pub static EXTRA: LazyLock<Vec<Spec>> = LazyLock::new(|| {
    let mut v: Vec<Spec> = Vec::new();
    // giro 0: varianti originali (indici stabili); giro 1: +50 per sezione con preset cornice
    for preset in [false, true] {
        for (cat, prefix, layouts, n, annual) in GRUPPI {
            for k in 0..if preset { 50 } else { n } {
                let (l, q) = (k % layouts.len(), k / layouts.len());
                let (name, size, front, back) = layouts[l];
                let mm = match (preset, q < SCELTI.len(), cat == Cat::Tascabile) {
                    (false, ..) => 0,
                    (true, true, false) => 3,
                    (true, false, false) => 7,
                    (true, true, true) => 1,
                    (true, false, true) => 3,
                };
                let e = TemplateEntry {
                    id: Template::Extra(v.len() as u16),
                    category: cat,
                    orientation: if size.0 > size.1 { Orientation::Landscape } else { Orientation::Portrait },
                    layout: l,
                    palette_id: SCELTI[(q + 3 * l + 1) % SCELTI.len()] as u8,
                    frame_mm: mm,
                    design_mode: if annual { DesignMode::Annual } else { DesignMode::Periodic },
                };
                let deco = match e.frame_mm { 0 => "", 7 => " · cornice larga", 3 if cat == Cat::Tascabile => " · cornice larga", _ => " · cornice" };
                let label: &'static str = Box::leak(format!("{prefix} · {name} {}{deco}", NOMI[usize::from(e.palette_id)]).into_boxed_str());
                debug_assert_eq!(layouts[e.layout].0, name);
                v.push(Spec { t: e.id, label, hint: if e.orientation == Orientation::Landscape { "multicolore · orizzontale" } else { "multicolore · verticale" }, cat: e.category, size, theme: Theme::Multi(e.palette_id),
                    annual: e.design_mode == DesignMode::Annual, step: 1, front: framed(front, mm), back: framed(back, mm) });
            }
        }
    }
    v
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_positive_margins_and_cells() {
        let mut ids = std::collections::HashSet::new();
        for t in Template::all() { assert!(ids.insert(t), "id duplicato {t:?}"); }
        for s in EXTRA.iter() {
            let mut cfg = crate::config::AppConfig::default();
            cfg.apply_template(s.t);
            let m = cfg.page.margin_mm;
            let (w, h) = (cfg.page.width_mm - 2.0 * m, cfg.page.height_mm - 2.0 * m);
            assert!(m > 0.0 && w > 0.0 && h > 0.0, "{}", s.label);
            for [x, y, rw, rh] in s.front.iter().chain(s.back).filter_map(El::rect) {
                assert!(x >= 0.0 && y >= 0.0 && x + rw <= 1.001 && y + rh <= 1.001, "fuori pagina: {}", s.label);
                assert!(rw * w / 7.0 > 0.5 && rh * h / 7.0 > 0.5, "cella troppo piccola: {}", s.label);
            }
        }
    }
}
