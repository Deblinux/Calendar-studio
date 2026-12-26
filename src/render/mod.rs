pub mod catalogo;
pub mod extra;
pub mod monthly;
pub mod templates;
pub mod multi;
pub mod tinte;
pub mod util;
pub mod varianti;

use crate::config::AppConfig;
use anyhow::{Context, Result};
use image::{DynamicImage, RgbaImage};
use printpdf::{ColorSpace, Image as PdfImage, ImageTransform, ImageXObject, Mm, PdfDocument, Px};
use std::fs;

pub struct RenderedPage {
    pub label: String,
    pub image: RgbaImage,
}

pub fn render_all(cfg: &AppConfig) -> Result<Vec<RenderedPage>> {
    let mut pages = Vec::new();
    let n = cfg.page_count();
    for i in 0..n {
        let (year, month) = cfg.page_ym(i);
        let img = monthly::render_page_at(cfg, i)?;
        let spec = varianti::spec(cfg.calendar.template);
        let label = if spec.is_some_and(|s| s.weekly()) {
            varianti::week_start(cfg, i).format("%Y-%m-%d").to_string()
        } else if spec.is_some_and(|s| s.sides() == 2) {
            format!("{:04}-{:02}_{}", year, month, if i % 2 == 0 { "fronte" } else { "retro" })
        } else if n == 1 && cfg.calendar.template.is_annual() {
            format!("{:04}", cfg.calendar.year)
        } else if cfg.splits_photo() {
            format!("{:04}-{:02}_{}", year, month, if i % 2 == 0 { "foto" } else { "griglia" })
        } else {
            format!("{:04}-{:02}", year, month)
        };
        pages.push(RenderedPage { label, image: img });
    }
    Ok(pages)
}

pub fn export_jpg(pages: &[RenderedPage], cfg: &AppConfig) -> Result<Vec<std::path::PathBuf>> {
    fs::create_dir_all(&cfg.output.dir).context("create output dir")?;
    let mut out = Vec::new();
    for p in pages {
        let path = cfg.output.dir.join(format!("{}_{}.jpg", cfg.output.basename, p.label));
        let rgb = DynamicImage::ImageRgba8(p.image.clone()).into_rgb8();
        rgb.save(&path).with_context(|| format!("save jpg {}", path.display()))?;
        out.push(path);
    }
    Ok(out)
}

pub fn export_pdf(pages: &[RenderedPage], cfg: &AppConfig) -> Result<std::path::PathBuf> {
    fs::create_dir_all(&cfg.output.dir).context("create output dir")?;
    anyhow::ensure!(!pages.is_empty(), "nessuna pagina da esportare");
    let (w_px, h_px) = pages[0].image.dimensions();
    let (w_mm, h_mm) = px_to_mm(w_px, h_px, cfg.page.dpi.max(1));
    let (doc, page1, layer1) = PdfDocument::new(&cfg.output.basename, Mm(w_mm), Mm(h_mm), "Layer 1");
    let font = doc.add_builtin_font(printpdf::BuiltinFont::Helvetica).ok(); // not used for drawing; images carry text

    for (i, p) in pages.iter().enumerate() {
        let (page, layer) = if i == 0 { (page1, layer1) } else { doc.add_page(Mm(w_mm), Mm(h_mm), "Layer 1") };
        let current_layer = doc.get_page(page).get_layer(layer);
        let rgb = image::DynamicImage::ImageRgba8(p.image.clone()).to_rgb8();
        let image_xobject = ImageXObject {
            width: Px(p.image.width() as usize),
            height: Px(p.image.height() as usize),
            color_space: ColorSpace::Rgb,
            bits_per_component: printpdf::ColorBits::Bit8,
            interpolate: true,
            image_data: rgb.as_raw().clone(),
            image_filter: None,
            smask: None,
            clipping_bbox: None,
        };
        let pdf_image = PdfImage::from(image_xobject);
        pdf_image.add_to_layer(current_layer.clone(), ImageTransform {
            translate_x: Some(Mm(0.0)),
            translate_y: Some(Mm(0.0)),
            rotate: None,
            scale_x: Some(1.0),
            scale_y: Some(1.0),
            dpi: Some(cfg.page.dpi as f32),
        });
        let _ = &font; // silence
    }

    let path = cfg.output.dir.join(format!("{}.pdf", cfg.output.basename));
    let file = fs::File::create(&path).with_context(|| format!("create pdf {}", path.display()))?;
    let mut writer = std::io::BufWriter::new(file);
    doc.save(&mut writer).context("save pdf")?;
    Ok(path)
}

fn px_to_mm(w: u32, h: u32, dpi: u32) -> (f32, f32) {
    (w as f32 * 25.4 / dpi as f32, h as f32 * 25.4 / dpi as f32)
}
