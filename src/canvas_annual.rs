//! Modalità annuale del Custom Canvas: rigenera i blocchi e conserva quelli mensili.
use crate::config::{AnnualMonths, AppConfig, Block, BlockKind, BlockStyle, RectNorm, Template};
use crate::textblocks::{is_user_block, is_user_text};
use serde::{Deserialize, Serialize};

/// Prefisso dei mini-mesi generati.
pub const MINI_ID: &str = "annual_m";
const TITLE_ID: &str = "annual_title";

/// Stato mensile salvato; la sua presenza è il flag "canvas annuale".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanvasBackup {
    pub months: u32,
    pub page_index: u32,
    pub blocks: Vec<Block>,
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> RectNorm { RectNorm { x, y, w, h } }
fn is_title(b: &Block) -> bool { b.kind == BlockKind::Text && (b.style.text.contains("{{month}}") || b.style.text.contains("{{year}}")) }

/// Titolo (solo anno) + foto + 12 mini-mesi secondo `pos`.
pub fn annual_layout(monthly: &[Block], pos: AnnualMonths) -> Vec<Block> {
    let mut out = Vec::new();
    let mut title = monthly.iter().filter(|b| is_title(b) && !is_user_text(b)).max_by_key(|b| b.z).cloned().unwrap_or_else(|| Block {
        id: TITLE_ID.into(), kind: BlockKind::Text, rect_norm: RectNorm::default(), z: 10, month: None, month_offset: 0, year_offset: 0,
        style: BlockStyle { font_size: 10.0, ..BlockStyle::default() },
    });
    title.rect_norm = rect(0.04, 0.02, 0.92, 0.08);
    title.style.text = "{{year}}".into();
    title.style.rot = 0.0;
    (title.month, title.month_offset, title.year_offset) = (None, 0, 0);
    let title_id = title.id.clone();
    out.push(title);
    // gli altri testi restano dove sono
    out.extend(monthly.iter().filter(|b| b.kind == BlockKind::Text && b.id != title_id && (is_user_text(b) || !is_title(b))).cloned());
    out.extend(monthly.iter().filter(|b| b.kind == BlockKind::Clipart).cloned());

    // area foto e area mesi (x, y, w, h, colonne)
    let (photo, areas): (RectNorm, Vec<(RectNorm, usize)>) = match pos {
        AnnualMonths::Sides => (rect(0.28, 0.12, 0.44, 0.84), vec![(rect(0.03, 0.12, 0.23, 0.84), 1), (rect(0.74, 0.12, 0.23, 0.84), 1)]),
        AnnualMonths::Top => (rect(0.04, 0.63, 0.92, 0.33), vec![(rect(0.03, 0.12, 0.94, 0.49), 4)]),
        AnnualMonths::Bottom => (rect(0.04, 0.12, 0.92, 0.33), vec![(rect(0.03, 0.47, 0.94, 0.49), 4)]),
    };
    let photos: Vec<&Block> = monthly.iter().filter(|b| b.kind == BlockKind::Photo).collect();
    let n = photos.len().max(1) as f32;
    for (i, p) in photos.into_iter().enumerate() {
        let mut p = p.clone();
        p.rect_norm = rect(photo.x + photo.w / n * i as f32, photo.y, photo.w / n - 0.005, photo.h);
        p.style.rot = 0.0;
        out.push(p);
    }

    let src = monthly.iter().find(|b| matches!(b.kind, BlockKind::MonthGrid | BlockKind::MiniMonth));
    let mut style = src.map_or_else(BlockStyle::default, |b| b.style.clone());
    (style.font_size, style.rot, style.day_start, style.day_end) = (6.0, 0.0, 1, 31);
    let per_area = 12 / areas.len();
    for m in 0..12usize {
        let (a, cols) = areas[m / per_area];
        let k = m % per_area;
        let (cw, ch) = (a.w / cols as f32, a.h / (per_area / cols) as f32);
        out.push(Block {
            id: format!("{MINI_ID}{:02}", m + 1), kind: BlockKind::MiniMonth,
            rect_norm: rect(a.x + cw * (k % cols) as f32, a.y + ch * (k / cols) as f32, cw - 0.008, ch - 0.008),
            z: 5, month: Some(m as u8 + 1), month_offset: 0, year_offset: 0, style: style.clone(),
        });
    }
    out
}

impl AppConfig {
    pub fn canvas_is_annual(&self) -> bool { self.canvas_backup.is_some() }

    /// Entra/esce dall'annuale; restituisce l'indice pagina da mostrare.
    pub fn set_canvas_annual(&mut self, on: bool, page_index: u32) -> u32 {
        if on {
            if self.canvas_backup.is_none() {
                let blocks = self.custom_blocks.clone();
                self.custom_blocks = annual_layout(&blocks, self.calendar.annual_months);
                self.canvas_backup = Some(CanvasBackup { months: self.calendar.months, page_index, blocks });
            }
            self.calendar.months = 1;
            return 0;
        }
        let Some(b) = self.canvas_backup.take() else { return page_index };
        let added = self.user_blocks(&b.blocks);
        self.custom_blocks = self.with_current_texts(b.blocks);
        self.custom_blocks.extend(added);
        self.calendar.months = if b.months > 1 { b.months } else { 12 };
        b.page_index.min(self.calendar.months - 1)
    }

    /// Blocchi aggiunti a mano mentre il canvas era annuale.
    fn user_blocks(&self, monthly: &[Block]) -> Vec<Block> {
        self.custom_blocks.iter()
            .filter(|b| !b.id.starts_with(MINI_ID) && b.id != TITLE_ID && !monthly.iter().any(|m| m.id == b.id))
            .cloned().collect()
    }

    /// I testi liberi mantengono modifiche ed eliminazioni fatte in annuale.
    fn with_current_texts(&self, blocks: Vec<Block>) -> Vec<Block> {
        blocks.into_iter()
            .filter_map(|b| if is_user_block(&b) { self.custom_blocks.iter().find(|c| c.id == b.id).cloned() } else { Some(b) })
            .collect()
    }

    /// Riposiziona i blocchi dopo un cambio di "Mesi annuale".
    pub fn relayout_canvas(&mut self) {
        let Some(monthly) = self.canvas_backup.as_ref().map(|b| b.blocks.clone()) else { return };
        let added = self.user_blocks(&monthly);
        self.custom_blocks = self.with_current_texts(annual_layout(&monthly, self.calendar.annual_months));
        self.custom_blocks.extend(added);
    }

    /// N. mesi = 1 significa annuale; N. mesi > 1 torna mensile (progetti caricati, CLI).
    pub fn sync_canvas_annual(&mut self) {
        if self.calendar.template != Template::CustomCanvas { return; }
        let months = self.calendar.months;
        if months == 1 {
            self.set_canvas_annual(true, 0);
        } else if self.canvas_is_annual() {
            self.set_canvas_annual(false, 0);
            self.calendar.months = months;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::monthly::{block_month_year, render_custom_canvas};

    fn canvas() -> AppConfig {
        let mut cfg = AppConfig::default();
        cfg.apply_template(Template::CustomCanvas);
        cfg.custom_blocks = crate::config::default_custom_blocks();
        cfg.calendar.months = 12;
        cfg.page.dpi = 48;
        cfg.photo.per_month.insert(1, "a.jpg".into());
        cfg
    }

    #[test]
    fn annual_has_year_title_twelve_minis_and_one_page() {
        let mut cfg = canvas();
        let monthly = cfg.custom_blocks.clone();
        assert_eq!(cfg.set_canvas_annual(true, 11), 0);
        assert_eq!(cfg.page_count(), 1);
        assert!(cfg.custom_blocks.iter().any(|b| b.kind == BlockKind::Text && b.style.text == "{{year}}"));
        let months: Vec<u32> = cfg.custom_blocks.iter().filter(|b| b.kind == BlockKind::MiniMonth).map(|b| block_month_year(2026, 7, b).1).collect();
        assert_eq!(months, (1..=12).collect::<Vec<_>>());
        assert!(!cfg.custom_blocks.iter().any(|b| b.kind == BlockKind::MonthGrid));
        assert_eq!(cfg.set_canvas_annual(false, 0), 11);
        assert_eq!((cfg.custom_blocks, cfg.calendar.months), (monthly, 12));
        assert_eq!(cfg.photo.per_month.len(), 1);
    }

    #[test]
    fn positions_move_blocks_and_change_pixels() {
        let mut cfg = canvas();
        cfg.set_canvas_annual(true, 0);
        let mut pages = Vec::new();
        for pos in AnnualMonths::all() {
            cfg.calendar.annual_months = pos;
            cfg.relayout_canvas();
            assert!(cfg.custom_blocks.iter().all(|b| { let r = b.rect_norm; r.x >= 0.0 && r.y >= 0.0 && r.w > 0.0 && r.h > 0.0 && r.x + r.w <= 1.0 && r.y + r.h <= 1.0 }));
            pages.push(render_custom_canvas(&cfg, 2026, 1).map(|i| i.into_raw()).expect("render"));
        }
        assert!(pages[0] != pages[1] && pages[1] != pages[2] && pages[0] != pages[2]);
    }

    #[test]
    fn single_month_sync_user_blocks_and_reload() -> anyhow::Result<()> {
        let mut cfg = canvas();
        cfg.calendar.months = 1;
        cfg.sanitize();
        assert!(cfg.canvas_is_annual());
        let mut extra = cfg.custom_blocks[0].clone();
        extra.id = "b99".into();
        cfg.custom_blocks.push(extra);
        let mut back: AppConfig = serde_json::from_str(&serde_json::to_string(&cfg)?)?;
        assert!(back.canvas_is_annual());
        back.set_canvas_annual(false, 0);
        assert_eq!(back.calendar.months, 12);
        assert_eq!(back.custom_blocks.len(), 4);
        // cambiare template ripristina i blocchi mensili
        cfg.apply_template(Template::MonthlyWall);
        assert!(!cfg.canvas_is_annual() && cfg.custom_blocks.iter().any(|b| b.kind == BlockKind::MonthGrid));
        Ok(())
    }
}
