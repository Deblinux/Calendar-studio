//! Palette colorate (8) per le varianti e preset colorati del Custom Canvas.
use crate::config::{AppConfig, Background, Block, BlockKind, BlockStyle, Orientation, RectNorm, Template, TextStyleKind};

#[derive(Debug)]
pub struct Palette {
    pub bg: (&'static str, &'static str),
    pub head: &'static str,
    pub head_fg: &'static str,
    pub ink: &'static str,
    pub accent: &'static str,
    pub line: &'static str,
    pub cell: &'static str,
    pub weekend: &'static str,
    pub holiday: &'static str,
    /// raggio celle e spessore bordo, in frazioni del lato cella
    pub radius: f32,
    pub border: f32,
}

macro_rules! pal {
    ($a:literal, $b:literal, $h:literal, $hf:literal, $i:literal, $ac:literal, $l:literal, $c:literal, $we:literal, $ho:literal, $r:literal, $bo:literal) => {
        Palette { bg: ($a, $b), head: $h, head_fg: $hf, ink: $i, accent: $ac, line: $l, cell: $c, weekend: $we, holiday: $ho, radius: $r, border: $bo }
    };
}

pub static PALETTES: [Palette; 8] = [
    pal!("#F1FBEF", "#DDF3D6", "#4C9A5B", "#FFFFFF", "#1E3D27", "#2E7D46", "#9CCB9F", "#FFFFFF", "#E5F5DF", "#C2416B", 0.22, 0.03),
    pal!("#FFF8E1", "#FFE7A8", "#F28C28", "#FFFFFF", "#4A2B07", "#D9480F", "#F2B661", "#FFFDF5", "#FFEFC2", "#C92A2A", 0.0, 0.05),
    pal!("#FBF1E6", "#EBCFB2", "#8C3B1E", "#FDF0DC", "#3E2216", "#A0481F", "#B9805A", "#FFF9F1", "#F3DFC8", "#A61E1E", 0.08, 0.04),
    pal!("#EEF6FD", "#CFE3F5", "#245C8E", "#FFFFFF", "#12304D", "#1D5F99", "#8FB6D9", "#FFFFFF", "#E0EEFA", "#B8324F", 0.12, 0.02),
    pal!("#FBF5FF", "#F3E3F7", "#B79CDB", "#2E1F47", "#3D2C57", "#7A55B0", "#D3BFEA", "#FFFFFF", "#FBE4EF", "#C43D74", 0.45, 0.025),
    pal!("#FFF6F6", "#FFE3E8", "#C81E4B", "#FFF4D6", "#43101D", "#B0123F", "#E8A0B0", "#FFFFFF", "#FFEDD5", "#C81E4B", 0.3, 0.035),
    pal!("#0B0B1E", "#1A0B2E", "#FF2BD1", "#0B0B1E", "#F2F2FF", "#00F0FF", "#7B5CFF", "#17172F", "#24143D", "#C6FF3D", 0.15, 0.05),
    pal!("#FFFFFF", "#FFFFFF", "#0F766E", "#FFFFFF", "#111111", "#0F766E", "#0F766E", "#FFFFFF", "#D7F0EC", "#E4572E", 0.0, 0.07),
];

pub const CANVAS: [Template; 23] = [
    Template::TintaCanvasPrimavera, Template::TintaCanvasEstate, Template::TintaCanvasAutunno, Template::TintaCanvasInverno,
    Template::TintaCanvasLilla, Template::TintaCanvasFesta, Template::TintaCanvasNeon, Template::TintaCanvasBicolore,
    Template::TintaCanvasArcobaleno, Template::TintaCanvasStagioni, Template::TintaCanvasFestaMulti,
    Template::TintaCanvasNeonMulti, Template::TintaCanvasNotteGioiello,
    Template::TintaCanvasOrizzArcobaleno, Template::TintaCanvasOrizzPrimavera, Template::TintaCanvasOrizzEstate,
    Template::TintaCanvasOrizzAutunno, Template::TintaCanvasOrizzInverno, Template::TintaCanvasOrizzFesta,
    Template::TintaCanvasOrizzCandy, Template::TintaCanvasOrizzNeon, Template::TintaCanvasOrizzGioiello,
    Template::TintaCanvasOrizzStagioni,
];

pub const CANVAS_LABELS: [&str; 23] = [
    "Canvas · primavera", "Canvas · estate", "Canvas · autunno", "Canvas · inverno",
    "Canvas · lilla pastello", "Canvas · festa floreale", "Canvas · neon", "Canvas · bicolore",
    "Canvas · arcobaleno multi", "Canvas · stagioni multi", "Canvas · festa multi",
    "Canvas · neon multi", "Canvas · notte gioiello",
    "Canvas · arcobaleno orizzontale", "Canvas · primavera orizzontale", "Canvas · estate orizzontale",
    "Canvas · autunno orizzontale", "Canvas · inverno orizzontale", "Canvas · festa orizzontale",
    "Canvas · candy orizzontale", "Canvas · neon orizzontale", "Canvas · gioiello orizzontale",
    "Canvas · stagioni orizzontale",
];

/// Indice dello schema multicolore per i canvas oltre le 8 palette base.
const CANVAS_SCHEMES: [u8; 15] = [0, 4, 12, 14, 15, 0, 8, 9, 10, 11, 12, 13, 14, 15, 4];

/// Preset generati: 10 schemi × 8 disposizioni (specchiature + orientamento).
pub const CANVAS_GEN: u16 = 76;
const GEN_SCHEMES: [u8; 10] = [0, 2, 4, 5, 8, 9, 12, 13, 14, 15];

pub fn canvas_index(t: Template) -> Option<usize> {
    match t {
        Template::CanvasGen(k) => (k < CANVAS_GEN).then(|| CANVAS.len() + usize::from(k)),
        _ => CANVAS.iter().position(|c| *c == t),
    }
}
pub fn canvas_label(i: usize) -> &'static str {
    static GEN: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| {
        (0..usize::from(CANVAS_GEN)).map(|k| format!("Canvas · preset {:02}", k + 1)).collect()
    });
    CANVAS_LABELS.get(i).copied().or_else(|| GEN.get(i - CANVAS_LABELS.len()).map(String::as_str)).unwrap_or("Canvas")
}
pub fn canvas_scheme(i: usize) -> Option<u8> {
    if let Some(k) = i.checked_sub(CANVAS.len()) { return Some(GEN_SCHEMES[k % GEN_SCHEMES.len()]); }
    i.checked_sub(PALETTES.len()).and_then(|k| CANVAS_SCHEMES.get(k).copied())
}

/// Preset: un vero Custom Canvas (blocchi modificabili) con stile e blocchi colorati.
pub fn apply_canvas(cfg: &mut AppConfig, i: usize) {
    if let Some(si) = canvas_scheme(i) {
        match i.checked_sub(CANVAS.len()) {
            None => apply_canvas_multi(cfg, usize::from(si), i >= 13),
            Some(k) => {
                let a = k / GEN_SCHEMES.len();
                apply_canvas_multi(cfg, usize::from(si), a % 2 == 1);
                let mirror = a / 2; // 0 = X, 1 = Y, 2 = XY, 3 = X squadrato
                for b in &mut cfg.custom_blocks {
                    let r = &mut b.rect_norm;
                    if mirror != 1 { r.x = (1.0 - r.x - r.w).max(0.0); }
                    if mirror == 1 || mirror == 2 { r.y = (1.0 - r.y - r.h).max(0.0); }
                    if mirror == 3 { b.style.rounded = 0.0; b.style.border = 2.0; }
                }
            }
        }
        return;
    }
    let p = &PALETTES[i];
    cfg.apply_template(Template::CustomCanvas);
    let s = &mut cfg.style;
    s.background = Background::Gradient { from: p.bg.0.into(), to: p.bg.1.into() };
    s.title_color = p.accent.into();
    s.text_color = p.ink.into();
    s.header_color = p.head_fg.into();
    s.header_bg_color = p.head.into();
    s.grid_color = p.line.into();
    s.saturday_color = p.accent.into();
    s.sunday_color = p.holiday.into();
    s.holiday_color = p.holiday.into();
    s.banner_color = p.head.into();
    s.banner_text_color = p.head_fg.into();
    s.banner_gradient_to = None;

    let block = |id: &str, kind, [x, y, w, h]: [f32; 4], z, style| Block { id: id.into(), kind, rect_norm: RectNorm { x, y, w, h }, z, month: None, month_offset: 0, year_offset: 0, style };
    let boxed = |fill: &str| BlockStyle { rounded: p.radius * 10.0, border: p.border * 15.0, border_color: p.line.into(), fill: Some(fill.into()), text_color: p.ink.into(), ..BlockStyle::default() };
    let title = BlockStyle { text: "{{year}}".into(), font_size: 10.0, text_color: p.head_fg.into(), ..boxed(p.head) };
    // layout alternati: foto in alto / titolo in testa
    let [t, ph, g, n] = if i % 2 == 0 {
        [[0.05, 0.50, 0.90, 0.08], [0.05, 0.04, 0.90, 0.44], [0.05, 0.60, 0.62, 0.36], [0.70, 0.60, 0.25, 0.36]]
    } else {
        [[0.05, 0.03, 0.90, 0.09], [0.05, 0.14, 0.58, 0.34], [0.05, 0.51, 0.90, 0.45], [0.66, 0.14, 0.29, 0.34]]
    };
    cfg.custom_blocks = vec![
        block("title1", BlockKind::Text, t, 10, title),
        block("photo1", BlockKind::Photo, ph, 0, boxed(p.cell)),
        block("grid1", BlockKind::MonthGrid, g, 5, boxed(p.cell)),
        block("notes1", BlockKind::Notes, n, 5, boxed(p.weekend)),
    ];
}

/// Canvas multicolore: schemi a 12 colori mese, blocchi e bordi differenziati per sezione.
fn apply_canvas_multi(cfg: &mut AppConfig, i: usize, landscape: bool) {
    use crate::render::multi::SCHEMES;
    let s = &SCHEMES[i % SCHEMES.len()];
    cfg.multi_scheme = Some(i as u8);
    cfg.apply_template(Template::CustomCanvas);
    cfg.multi_scheme = Some(i as u8);
    if landscape {
        cfg.page.orientation = Orientation::Landscape;
        cfg.page.width_mm = 297.0; cfg.page.height_mm = 210.0;
    }
    let st = &mut cfg.style;
    st.background = Background::Gradient { from: s.bg.0.into(), to: s.bg.1.into() };
    st.header_bg_color = s.months[0].into();
    st.title_color = s.months[3].into();
    st.text_color = s.ink.into();
    st.header_color = s.head_fg.into();
    st.grid_color = s.trim.into();
    st.saturday_color = s.sat.into();
    st.sunday_color = s.sun.into();
    st.holiday_color = s.sun.into();
    st.banner_color = s.months[6].into();
    st.banner_text_color = s.head_fg.into();
    st.banner_gradient_to = Some(s.months[9].into());

    let block = |id: &str, kind, month: Option<u8>, [x, y, w, h]: [f32; 4], z, fill: &str, border: &str, txt: &str, text_color: &str| Block {
        id: id.into(), kind, rect_norm: RectNorm { x, y, w, h }, z, month, month_offset: 0, year_offset: 0,
        style: BlockStyle { rounded: 3.0, border: 0.8, border_color: border.into(), fill: Some(fill.into()), text: txt.into(), text_color: text_color.into(), text_style: TextStyleKind::Banner, ..BlockStyle::default() },
    };
    cfg.custom_blocks = if landscape {
        vec![
            block("title1", BlockKind::Text, None, [0.04, 0.03, 0.92, 0.10], 10, s.months[0], s.trim, "{{month}} {{year}}", s.head_fg),
            block("photo1", BlockKind::Photo, None, [0.04, 0.16, 0.44, 0.40], 0, s.cell, s.months[3], "", s.ink),
            block("mini1", BlockKind::MiniMonth, Some(2), [0.51, 0.16, 0.45, 0.18], 5, s.months[1], s.trim, "", s.head_fg),
            block("mini2", BlockKind::MiniMonth, Some(8), [0.51, 0.38, 0.45, 0.18], 5, s.months[7], s.trim, "", s.head_fg),
            block("grid1", BlockKind::MonthGrid, None, [0.04, 0.60, 0.62, 0.36], 5, s.cell, s.months[6], "", s.ink),
            block("notes1", BlockKind::Notes, None, [0.69, 0.60, 0.27, 0.36], 5, s.weekend, s.months[9], "Note", s.ink),
        ]
    } else {
        vec![
            block("title1", BlockKind::Text, None, [0.04, 0.03, 0.92, 0.09], 10, s.months[0], s.trim, "{{month}} {{year}}", s.head_fg),
            block("photo1", BlockKind::Photo, None, [0.04, 0.14, 0.58, 0.33], 0, s.cell, s.months[3], "", s.ink),
            block("mini1", BlockKind::MiniMonth, Some(2), [0.65, 0.14, 0.31, 0.33], 5, s.months[1], s.trim, "", s.head_fg),
            block("mini2", BlockKind::MiniMonth, Some(8), [0.04, 0.50, 0.31, 0.25], 5, s.months[7], s.trim, "", s.head_fg),
            block("grid1", BlockKind::MonthGrid, None, [0.38, 0.50, 0.58, 0.45], 5, s.cell, s.months[6], "", s.ink),
            block("notes1", BlockKind::Notes, None, [0.04, 0.78, 0.31, 0.17], 5, s.weekend, s.months[9], "Note", s.ink),
        ]
    };
}
