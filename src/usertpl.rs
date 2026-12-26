//! Template utente: JSON in `<config>/calendar_maker/templates/`.
use crate::config::*;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const FORMAT: &str = "calendar-maker-template";
const SCHEMA: u32 = 1;

/// Niente foto e niente anno: i blocchi usano month_offset/year_offset relativi.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UserTemplate {
    pub format: String,
    pub schema_version: u32,
    pub name: String,
    pub calendar: CalendarConfig,
    pub page: PageConfig,
    pub style: StyleConfig,
    pub photo_slot: PhotoSlotConfig,
    pub blocks: Vec<Block>,
    pub modules: Option<ModuleToggles>,
    pub page_modules: std::collections::BTreeMap<u32, ModuleToggles>,
    #[serde(default)]
    pub split_photo: bool,
    pub template_opts: Option<TemplateOptions>,
    /// Layout mensile di un Custom Canvas salvato in modalità annuale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canvas_backup: Option<crate::canvas_annual::CanvasBackup>,
}

impl UserTemplate {
    pub fn from_cfg(name: &str, cfg: &AppConfig) -> Self {
        Self {
            format: FORMAT.into(), schema_version: SCHEMA, name: name.into(),
            calendar: cfg.calendar.clone(), page: cfg.page.clone(), style: cfg.style.clone(),
            photo_slot: cfg.photo_slot.clone(), blocks: cfg.custom_blocks.clone(),
            modules: Some(cfg.modules), page_modules: cfg.page_modules.clone(),
            split_photo: cfg.calendar.split_photo,
            template_opts: Some(cfg.template_opts.clone()),
            canvas_backup: cfg.canvas_backup.clone(),
        }
    }
    /// Applica mantenendo anno, mese iniziale, foto, locale e output del progetto.
    pub fn apply(&self, cfg: &mut AppConfig) {
        cfg.set_canvas_annual(false, 0); // non trascinare il backup del progetto corrente
        let (y, sm) = (cfg.calendar.year, cfg.calendar.start_month);
        cfg.calendar = self.calendar.clone();
        cfg.calendar.year = y;
        cfg.calendar.start_month = sm;
        cfg.page = self.page.clone();
        cfg.style = self.style.clone();
        cfg.photo_slot = self.photo_slot.clone();
        let texts: Vec<_> = cfg.custom_blocks.iter().filter(|b| crate::textblocks::is_user_block(b)).cloned().collect();
        cfg.custom_blocks = self.blocks.clone();
        cfg.canvas_backup = self.canvas_backup.clone();
        cfg.keep_texts(texts);
        cfg.modules = self.modules.unwrap_or_else(|| ModuleToggles::for_template(cfg.calendar.template));
        cfg.page_modules = self.page_modules.clone();
        cfg.calendar.split_photo = self.split_photo;
        if let Some(o) = &self.template_opts { cfg.template_opts = o.clone(); }
        cfg.sanitize();
    }
}

pub fn dir() -> PathBuf { crate::project::config_dir().join("templates") }

fn parse(path: &Path) -> Result<UserTemplate> {
    let t: UserTemplate = serde_json::from_str(&fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?)
        .context(crate::i18n::tr("tpl.invalid"))?;
    if t.format != FORMAT { bail!(crate::i18n::tr("tpl.foreign")); }
    if t.schema_version > SCHEMA { bail!(crate::i18n::tr("tpl.newer")); }
    Ok(t)
}

pub fn list() -> Vec<(PathBuf, UserTemplate)> { list_in(&dir()) }

pub fn list_in(dir: &Path) -> Vec<(PathBuf, UserTemplate)> {
    let mut v: Vec<_> = json_files(dir).filter_map(|p| parse(&p).ok().map(|t| (p, t))).collect();
    v.sort_by_key(|(_, t)| t.name.to_lowercase());
    v
}

/// File .json presenti, validi o no.
pub fn json_files(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
}

fn unique_path(d: &Path, name: &str) -> PathBuf {
    let slug: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let slug = if slug.trim_matches('-').is_empty() { "template".into() } else { slug };
    let mut p = d.join(format!("{slug}.json"));
    let mut n = 2;
    while p.exists() { p = d.join(format!("{slug}-{n}.json")); n += 1; }
    p
}

pub fn save(t: &UserTemplate) -> Result<PathBuf> { save_in(&dir(), t) }

pub fn save_in(d: &Path, t: &UserTemplate) -> Result<PathBuf> {
    fs::create_dir_all(d).context("create templates dir")?;
    let p = unique_path(d, &t.name);
    crate::project::write_atomic(&p, serde_json::to_string_pretty(t)?.as_bytes())?;
    Ok(p)
}

pub fn rename(path: &Path, new_name: &str) -> Result<()> {
    let mut t = parse(path)?;
    if new_name.trim().is_empty() { bail!(crate::i18n::tr("tpl.empty_name")); }
    t.name = new_name.trim().into();
    crate::project::write_atomic(path, serde_json::to_string_pretty(&t)?.as_bytes())
}

pub fn delete(path: &Path) -> Result<()> { fs::remove_file(path).context("delete template") }

pub fn export(path: &Path, dest: &Path) -> Result<()> { fs::copy(path, dest).map(|_| ()).context("export template") }

pub fn import(src: &Path) -> Result<PathBuf> { save(&parse(src)?) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip_keeps_year() {
        let mut cfg = AppConfig::default();
        cfg.custom_blocks = default_custom_blocks();
        cfg.custom_blocks[2].year_offset = 1;
        let t = UserTemplate::from_cfg("x", &cfg);
        let t2: UserTemplate = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        let mut other = AppConfig::default();
        other.calendar.year = 1999;
        t2.apply(&mut other);
        assert_eq!(other.calendar.year, 1999);
        assert_eq!(other.custom_blocks[2].year_offset, 1);
    }

    #[test]
    fn save_list_rename_delete_in_temp_dir() -> Result<()> {
        let d = tempfile::tempdir()?;
        let t = UserTemplate::from_cfg("Mio", &AppConfig::default());
        let a = save_in(d.path(), &t)?;
        let b = save_in(d.path(), &t)?;
        assert_ne!(a, b);
        fs::write(d.path().join("rotto.json"), "{")?;
        assert_eq!((list_in(d.path()).len(), json_files(d.path()).count()), (2, 3));
        rename(&a, "Zeta")?;
        assert_eq!(list_in(d.path())[1].1.name, "Zeta");
        delete(&b)?;
        assert_eq!(list_in(d.path()).len(), 1);
        Ok(())
    }

    #[test]
    fn annual_canvas_template_keeps_monthly_layout_text_and_clipart() -> Result<()> {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::CustomCanvas);
        cfg.custom_blocks = default_custom_blocks();
        cfg.calendar.months = 12;
        crate::textblocks::add_text(&mut cfg.custom_blocks);
        crate::clipart::add(&mut cfg.custom_blocks, crate::clipart::builtin_id("cuore"), 0.7);
        cfg.set_canvas_annual(true, 0);
        let t: UserTemplate = serde_json::from_str(&serde_json::to_string(&UserTemplate::from_cfg("a", &cfg))?)?;
        let mut other = AppConfig::default();
        t.apply(&mut other);
        assert!(other.canvas_is_annual());
        assert_eq!(other.page_count(), 1);
        other.set_canvas_annual(false, 0);
        assert_eq!(other.page_count(), 12);
        assert!(other.custom_blocks.iter().any(|b| b.kind == BlockKind::MonthGrid));
        for id in ["txt1", "clip1"] { assert!(other.custom_blocks.iter().any(|b| b.id == id), "{id}"); }
        Ok(())
    }
}
