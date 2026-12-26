//! Commutazione Mensile <-> Annuale con ripristino.
use crate::config::{AppConfig, CalendarKind, ModuleToggles, PageConfig, Template};
use crate::render::{tinte::canvas_index, varianti::spec};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub struct Snapshot {
    prev_template: Template,
    applied: Template,
    prev_months: u32,
    prev_start_month: u32,
    prev_split: bool,
    prev_page: PageConfig,
    prev_modules: ModuleToggles,
    prev_page_modules: BTreeMap<u32, ModuleToggles>,
    prev_photo: Option<PathBuf>,
    prev_photos: BTreeMap<u32, PathBuf>,
    prev_index: u32,
}

impl Snapshot {
    /// Lo snapshot vale solo finché il template è quello applicato dal toggle.
    pub fn is_valid(&self, cfg: &AppConfig) -> bool { cfg.calendar.template == self.applied }
    pub fn prev_label(&self) -> &'static str { self.prev_template.label() }
}

pub fn available(cfg: &AppConfig) -> bool {
    canvas_index(cfg.calendar.template).is_none()
}

/// (equivalente, è diretto)
pub fn counterpart(t: Template, kind: CalendarKind) -> (Template, bool) {
    use Template::*;
    match t {
        MonthlyWall => return (AnnualWall, true),
        AnnualWall => return (MonthlyWall, true),
        DeskMonthly => return (DeskAnnual, true),
        DeskAnnual => return (DeskMonthly, true),
        _ => {}
    }
    let annual = !t.is_annual();
    if let Some(s) = spec(t) {
        let mut near = Template::all().into_iter().filter_map(spec)
            .filter(|c| c.cat == s.cat && c.annual == annual && !c.weekly() && (c.size.0 > c.size.1) == (s.size.0 > s.size.1));
        if let Some(c) = near.clone().find(|c| c.theme == s.theme && c.size == s.size) { return (c.t, false); }
        if let Some(c) = near.next() { return (c.t, false); }
    }
    let safe = match (kind, annual) {
        (CalendarKind::Wall, true) => AnnualWall,
        (CalendarKind::Wall, false) => MonthlyWall,
        (_, true) => DeskAnnual,
        (_, false) => DeskMonthly,
    };
    (safe, false)
}

fn clamp_page(cfg: &AppConfig, i: u32) -> u32 { i.min(cfg.page_count().saturating_sub(1)) }

/// Passa all'altro periodo; restituisce (snapshot, nuovo indice pagina, messaggio).
pub fn switch(cfg: &mut AppConfig, index: u32) -> (Snapshot, u32, String) {
    let (target, direct) = counterpart(cfg.calendar.template, cfg.calendar.kind);
    let snap = Snapshot {
        prev_template: cfg.calendar.template,
        applied: target,
        prev_months: cfg.calendar.months,
        prev_start_month: cfg.calendar.start_month,
        prev_split: cfg.calendar.split_photo,
        prev_page: cfg.page.clone(),
        prev_modules: cfg.modules.clone(),
        prev_page_modules: cfg.page_modules.clone(),
        prev_photo: cfg.photo.path.clone(),
        prev_photos: cfg.photo.per_month.clone(),
        prev_index: index,
    };
    cfg.apply_template(target);
    let msg = if direct { crate::i18n::trf("toggle.to", &[&(target.label())]) }
        else { crate::i18n::trf("toggle.fallback", &[&(target.label())]) };
    (snap, clamp_page(cfg, index), msg)
}

/// Ripristina il layout precedente; le foto assegnate nel frattempo restano.
pub fn restore(cfg: &mut AppConfig, s: Snapshot) -> u32 {
    cfg.apply_template(s.prev_template);
    cfg.calendar.months = s.prev_months;
    cfg.calendar.start_month = s.prev_start_month;
    cfg.calendar.split_photo = s.prev_split;
    cfg.page = s.prev_page;
    cfg.modules = s.prev_modules;
    cfg.page_modules = s.prev_page_modules;
    if cfg.photo.path.is_none() { cfg.photo.path = s.prev_photo; }
    for (m, p) in s.prev_photos { cfg.photo.per_month.entry(m).or_insert(p); }
    clamp_page(cfg, s.prev_index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_restores_layout_and_keeps_photos() {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::MonthlyWall);
        cfg.calendar.start_month = 3;
        cfg.photo.per_month.insert(5, "a.jpg".into());
        let (snap, i, _) = switch(&mut cfg, 11);
        assert_eq!((cfg.calendar.template, i), (Template::AnnualWall, 0));
        assert!(snap.is_valid(&cfg));
        cfg.photo.per_month.insert(6, "b.jpg".into());
        assert_eq!(restore(&mut cfg, snap), 11);
        assert_eq!((cfg.calendar.template, cfg.calendar.months, cfg.calendar.start_month), (Template::MonthlyWall, 12, 3));
        assert_eq!(cfg.photo.per_month.len(), 2);
    }

    #[test]
    fn every_template_has_an_opposite_counterpart() {
        for t in Template::all() {
            let mut cfg = AppConfig::default();
            cfg.apply_template(t);
            if !available(&cfg) || cfg.calendar.template == Template::CustomCanvas { continue; }
            let (c, _) = counterpart(t, cfg.calendar.kind);
            assert_ne!(c.is_annual(), t.is_annual(), "{t:?} -> {c:?}");
        }
    }
}
