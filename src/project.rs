//! Salvataggio progetti `.calproj` (JSON) e bozza di autosave.
use crate::config::{AppConfig, Background};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const FORMAT: &str = "calendar-maker-project";
const VERSION: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[derive(Default)]
pub enum PhotoMode {
    #[default]
    Paths, // percorsi assoluti
    Relative, // relativi al file di progetto
    Embed, // byte in base64 nel JSON
}

impl PhotoMode {
    pub fn all() -> [Self; 3] { [Self::Paths, Self::Relative, Self::Embed] }
    pub fn label(self) -> &'static str {
        match self { Self::Paths => "Percorsi", Self::Relative => "Relativi", Self::Embed => "Incorporate" }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectFile {
    pub format: String,
    #[serde(alias = "version")]
    pub schema_version: u32,
    pub photo_mode: PhotoMode,
    /// chiave (percorso relativo) -> base64, solo per PhotoMode::Embed
    pub photos: BTreeMap<String, String>,
    pub config: AppConfig,
}

impl Default for ProjectFile {
    fn default() -> Self {
        Self { format: FORMAT.into(), schema_version: VERSION, photo_mode: PhotoMode::Paths, photos: BTreeMap::new(), config: AppConfig::default() }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Draft {
    pub auto_restore: bool,
    pub config: Option<AppConfig>,
}

impl Default for Draft {
    fn default() -> Self { Self { auto_restore: false, config: None } }
}

/// Visita tutti i percorsi foto/logo/sfondo della config.
fn visit_paths(cfg: &mut AppConfig, f: &mut impl FnMut(&mut PathBuf)) {
    if let Some(p) = &mut cfg.photo.path { f(p); }
    for p in cfg.photo.per_month.values_mut() { f(p); }
    for c in cfg.photo.per_date.values_mut() {
        if let Some(p) = &mut c.photo { f(p); }
    }
    if let Some(p) = &mut cfg.logo_path { f(p); }
    if let Background::Image { path, .. } = &mut cfg.style.background { f(path); }
}

fn skip_empty(p: &Path) -> bool { p.as_os_str().is_empty() }

pub fn config_dir() -> PathBuf {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let base = base.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.unwrap_or_else(std::env::temp_dir).join("calendar_maker")
}

fn hash_path(p: &Path) -> String {
    let mut h: u64 = 1469598103934665603;
    for b in p.to_string_lossy().bytes() { h ^= b as u64; h = h.wrapping_mul(1099511628211); }
    format!("{h:016x}")
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | ((c.get(1).copied().unwrap_or(0) as u32) << 8) | c.get(2).copied().unwrap_or(0) as u32;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        out.push(if c.len() > 1 { B64[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if c.len() > 2 { B64[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0u32;
    for b in s.bytes() {
        if b == b'=' { break; }
        if b == b'\n' || b == b'\r' || b == b' ' { continue; }
        let v = B64.iter().position(|&x| x == b)? as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; }
    }
    Some(out)
}

fn rel_path(target: &Path, base: &Path) -> Option<PathBuf> {
    let t: Vec<_> = target.components().collect();
    let b: Vec<_> = base.components().collect();
    let n = t.iter().zip(&b).take_while(|(a, c)| a == c).count();
    if n < 2 { return None; } // solo radice/drive in comune -> assoluto
    let mut out = PathBuf::new();
    for _ in n..b.len() { out.push(".."); }
    for c in &t[n..] { out.push(c.as_os_str()); }
    if out.as_os_str().is_empty() { None } else { Some(out) }
}

impl ProjectFile {
    fn from_config(cfg: &AppConfig, mode: PhotoMode, base: Option<&Path>, warnings: &mut Vec<String>) -> Self {
        let mut out = cfg.clone();
        let mut photos = BTreeMap::new();
        let mut idx = 0usize;
        visit_paths(&mut out, &mut |p| {
            if skip_empty(p) { return; }
            match mode {
                PhotoMode::Paths => {}
                PhotoMode::Relative => {
                    // relativo se possibile (anche con ../), altrimenti resta assoluto
                    if p.is_absolute() {
                        if let Some(rel) = base.and_then(|b| rel_path(p, b)) { *p = rel; }
                    }
                }
                PhotoMode::Embed => {
                    idx += 1;
                    match fs::read(p.as_path()) {
                        Ok(bytes) => {
                            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("photo");
                            let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect();
                            let key = format!("{idx:03}_{safe}");
                            photos.insert(key.clone(), b64_encode(&bytes));
                            *p = Path::new("photos").join(key);
                        }
                        Err(e) => warnings.push(format!("{}: {e}", p.display())),
                    }
                }
            }
        });
        Self { format: FORMAT.into(), schema_version: VERSION, photo_mode: mode, photos, config: out }
    }

    fn into_config(self, project_dir: &Path) -> Result<AppConfig> {
        let mut cfg = self.config;
        match self.photo_mode {
            PhotoMode::Paths => {}
            PhotoMode::Relative => visit_paths(&mut cfg, &mut |p| {
                if !skip_empty(p) && !p.is_absolute() { *p = project_dir.join(&*p); }
            }),
            PhotoMode::Embed => {
                let assets = config_dir().join("assets").join(hash_path(project_dir));
                fs::create_dir_all(&assets).context("create asset dir")?;
                for (key, b64) in &self.photos {
                    // una chiave come "../x" scriverebbe fuori dalla cartella assets
                    anyhow::ensure!(Path::new(key).file_name() == Some(key.as_ref()), "nome foto non valido: {key}");
                    let bytes = b64_decode(b64).with_context(|| format!("decode foto {key}"))?;
                    fs::write(assets.join(key), bytes).with_context(|| format!("write foto {key}"))?;
                }
                visit_paths(&mut cfg, &mut |p| {
                    if let Ok(rel) = p.strip_prefix("photos") { *p = assets.join(rel); }
                });
            }
        }
        cfg.sanitize();
        Ok(cfg)
    }
}

/// Scrive su file temporaneo e rinomina: un errore non tronca il file esistente.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, data).with_context(|| format!("write {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("write {}", path.display()))
}

pub fn save(cfg: &AppConfig, path: &Path, mode: PhotoMode) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    let pf = ProjectFile::from_config(cfg, mode, path.parent(), &mut warnings);
    write_atomic(path, serde_json::to_string_pretty(&pf)?.as_bytes())?;
    Ok(warnings)
}

pub fn open(path: &Path) -> Result<AppConfig> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    // compatibilità: JSON grezzo di AppConfig (senza wrapper progetto)
    let pf: ProjectFile = serde_json::from_str(&text)
        .or_else(|_| serde_json::from_str::<AppConfig>(&text).map(|config| ProjectFile { config, ..Default::default() }))?;
    if pf.schema_version > VERSION { anyhow::bail!("progetto creato da una versione più recente (schema {})", pf.schema_version); }
    pf.into_config(path.parent().unwrap_or_else(|| Path::new(".")))
}

pub fn draft_path() -> PathBuf { config_dir().join("draft.json") }

pub fn save_draft(cfg: &AppConfig, auto_restore: bool) -> Result<()> {
    let path = draft_path();
    if let Some(dir) = path.parent() { fs::create_dir_all(dir)?; }
    let draft = Draft { auto_restore, config: Some(cfg.clone()) };
    write_atomic(&path, serde_json::to_string_pretty(&draft)?.as_bytes())
}

pub fn load_draft() -> Option<Draft> {
    let mut d: Draft = serde_json::from_str(&fs::read_to_string(draft_path()).ok()?).ok()?;
    if let Some(c) = &mut d.config { c.sanitize(); }
    Some(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_traversal_and_bad_values() {
        let mut pf = ProjectFile { photo_mode: PhotoMode::Embed, ..Default::default() };
        pf.photos.insert("../evil".into(), "QQ==".into());
        assert!(pf.into_config(Path::new("/tmp/cm-test")).is_err());
        let mut c = AppConfig::default();
        c.page.width_mm = f32::NAN;
        c.page.dpi = 0;
        c.calendar.start_month = 99;
        c.output.basename = "a/b".into();
        c.sanitize();
        assert_eq!((c.page.width_mm, c.page.dpi, c.calendar.start_month, c.output.basename.as_str()), (210.0, 48, 12, "a_b"));
    }
    #[test]
    fn rel_paths() {
        assert_eq!(rel_path(Path::new("/a/b/c/x.jpg"), Path::new("/a/b/p")), Some(PathBuf::from("../c/x.jpg")));
        assert_eq!(rel_path(Path::new("/x/y.jpg"), Path::new("/a/b")), None);
    }
}
