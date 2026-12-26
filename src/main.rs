mod calendar;
mod canvas_annual;
mod config;
mod gui;
mod print;
mod theme;
mod toggle;
mod i18n;
mod history;
mod ui_fonts;
mod clipart;
mod textblocks;
mod tplthumbs;
mod project;
mod render;
mod usertpl;

use anyhow::{Context, Result};
use config::AppConfig;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();

    // Default: GUI. CLI mode only with --cli (or explicit --config for headless use).
    let cli_mode = args.iter().any(|a| a == "--cli" || a == "--config");

    if !cli_mode {
        gui::run().map_err(|e| anyhow::anyhow!("GUI error: {e}"))?;
        return Ok(());
    }

    let cfg_path = args
        .iter()
        .position(|a| a == "--config")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    let cfg = match cfg_path {
        Some(p) => load_config(&p)?,
        None => {
            // write default config for convenience on first run
            let p = PathBuf::from("config.example.toml");
            if !p.exists() {
                let toml = toml::to_string_pretty(&AppConfig::default())?;
                fs::write(&p, toml).context("write example config")?;
                eprintln!("Config di esempio creata: {}", p.display());
            }
            AppConfig::default()
        }
    };

    let pages = render::render_all(&cfg)?;
    if cfg.output.export_jpg {
        let paths = render::export_jpg(&pages, &cfg)?;
        for p in paths {
            println!("JPG: {}", p.display());
        }
    }
    if cfg.output.export_pdf {
        let path = render::export_pdf(&pages, &cfg)?;
        println!("PDF: {}", path.display());
    }
    Ok(())
}

fn load_config(path: &PathBuf) -> Result<AppConfig> {
    let content = fs::read_to_string(path).with_context(|| format!("read config {}", path.display()))?;
    let mut cfg: AppConfig = if path.extension().and_then(|s| s.to_str()) == Some("json") {
        serde_json::from_str(&content).context("parse json config")?
    } else {
        toml::from_str(&content).context("parse toml config")?
    };
    cfg.sanitize();
    Ok(cfg)
}
