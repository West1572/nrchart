//! Wheel themes: the palette, stroke widths and glyph sizes of an SVG.
//!
//! Pick a built-in theme by name with [`builtin`], or derive a custom one from a
//! built-in theme with [`Theme::owned`] and draw with [`crate::render_chart_with_theme`]:
//!
//! ```
//! use nrchart_core::theme::Theme;
//!
//! let mut mine = Theme::owned("neoregul-light").unwrap();
//! mine.disc = "#FFFCF6";
//! mine.glyph_gap = "#FFFCF6";
//! ```
//!
//! Colours are written into SVG paint attributes as given, so any CSS paint works,
//! including `var(--name)` for inline SVG. Strings are not escaped: supply valid
//! double-quoted attribute values.

/// Stroke paint of one aspect family.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chord {
    /// Line, endpoint and glyph colour.
    pub color: &'static str,
    /// SVG `stroke-dasharray` of the line, or a solid line.
    pub dash: Option<&'static str>,
}

/// Complete SVG style of a drawing. Sizes and widths are in viewBox units.
///
/// Build a custom theme by cloning a built-in one with [`Theme::owned`] and
/// mutating its fields. This keeps your code compiling when a later version
/// adds fields.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Background behind the wheel, or a transparent canvas.
    pub canvas: Option<&'static str>,
    /// Per-sign band fills from Aries, replacing `band`.
    pub sector_fills: Option<[&'static str; 12]>,
    /// Inner disc fill.
    pub disc: &'static str,
    /// Zodiac band fill.
    pub band: &'static str,
    /// Band edges and sign dividers.
    pub divider: &'static str,
    /// Band edge and divider width.
    pub divider_width: f64,
    /// Degree scale ticks.
    pub scale: &'static str,
    /// Degree scale width.
    pub scale_width: f64,
    /// Body pointers on the scale.
    pub pointer: &'static str,
    /// Body pointer width.
    pub pointer_width: f64,
    /// Sign glyph stroke.
    pub sign_glyph: &'static str,
    /// Sign glyph scale.
    pub sign_scale: f64,
    /// Sign glyph stroke width after scaling.
    pub sign_width: f64,
    /// Body glyph stroke and solid fill.
    pub planet_glyph: &'static str,
    /// Body glyph scale.
    pub planet_scale: f64,
    /// Body glyph stroke width after scaling.
    pub planet_width: f64,
    /// Font family of all text.
    pub font_family: &'static str,
    /// Position labels, retrograde markers, ring numbers and the legend.
    pub label: &'static str,
    /// Position label font size.
    pub label_size: f64,
    /// Position label text length.
    pub label_length: f64,
    /// House and axis labels.
    pub house_label: &'static str,
    /// House and axis label font size.
    pub house_size: f64,
    /// Superscript font size.
    pub index_size: f64,
    /// House cusps inside the band.
    pub cusp: &'static str,
    /// House cusps crossing the band.
    pub cusp_band: &'static str,
    /// House cusp width.
    pub cusp_stroke_width: f64,
    /// Ascendant–Descendant axis.
    pub axis_asc: &'static str,
    /// MC–IC axis.
    pub axis_mc: &'static str,
    /// Axis width.
    pub axis_stroke_width: f64,
    /// MC marker radius.
    pub mc_radius: f64,
    /// Ascendant arrow length.
    pub arrow_length: f64,
    /// Ascendant arrow half height.
    pub arrow_half_height: f64,
    /// Ascendant arrow tip offset beyond the axis.
    pub arrow_tip_offset: f64,
    /// Aspect ring stroke.
    pub aspect_ring: &'static str,
    /// Aspect ring width.
    pub aspect_ring_width: f64,
    /// Aspect line width.
    pub chord_width: f64,
    /// Square and opposition.
    pub aspect_hard: Chord,
    /// Conjunction, sextile and trine.
    pub aspect_soft: Chord,
    /// Semi-sextile and quincunx.
    pub aspect_minor: Chord,
    /// Fill behind aspect glyphs and ring numbers.
    pub glyph_gap: &'static str,
    /// Clear radius around aspect glyphs.
    pub gap_radius: f64,
    /// Aspect endpoint radius.
    pub endpoint_radius: f64,
    /// Conjunction dot radius.
    pub conjunction_radius: f64,
    /// Aspect glyph scale.
    pub aspect_scale: f64,
    /// Aspect glyph stroke width after scaling.
    pub aspect_glyph_width: f64,
    /// SVG `stroke-dasharray` of the MC–IC axis, or a solid line.
    pub mc_dash: Option<&'static str>,
    /// Error colour for interfaces built around the wheel.
    pub error: &'static str,
    /// Whether a chart's own `accent` replaces the ring accent and pointer colour.
    pub document_accents: bool,
    /// Whether a single wheel keeps the frame of houses and axes without them, so it is drawn at one size.
    pub house_frame: bool,
    /// Ring accents from the outer ring inwards.
    pub layer_accents: [&'static str; 4],
}

/// Names accepted by [`builtin`], as listed in diagnostics.
pub const NAMES: &str = "neoregul, neoregul-light, neoregul-gold, classic, slate or ink";

/// Looks up a built-in theme, ignoring ASCII case.
pub fn builtin(name: &str) -> Option<&'static Theme> {
    match name.to_ascii_lowercase().as_str() {
        "neoregul" => Some(&NEOREGUL),
        "neoregul-light" => Some(&NEOREGUL_LIGHT),
        "neoregul-gold" => Some(&NEOREGUL_GOLD),
        "classic" => Some(&CLASSIC),
        "slate" => Some(&SLATE),
        "ink" => Some(&INK),
        _ => None,
    }
}

pub(crate) fn resolve(name: Option<&str>) -> Result<&'static Theme, String> {
    let name = name.unwrap_or("neoregul");
    builtin(name).ok_or_else(|| format!("unknown theme '{name}'; expected {NAMES}"))
}

impl Theme {
    /// Returns an owned copy of a built-in theme so it can be customized.
    ///
    /// Accepts the same names as [`builtin`], ignoring ASCII case. This is the
    /// way to build a custom theme: clone a built-in and mutate its fields.
    ///
    /// ```
    /// use nrchart_core::theme::Theme;
    ///
    /// let mut mine = Theme::owned("ink").unwrap();
    /// mine.disc = "#EEEEEE";
    /// assert_eq!(mine.canvas, Some("#FFFFFF"));
    /// assert!(Theme::owned("missing").is_err());
    /// ```
    pub fn owned(name: &str) -> Result<Self, String> {
        resolve(Some(name)).cloned()
    }
}

// NEOREGUL and NEOREGUL_LIGHT colours: NeoRegul design tokens v1.1.0.
// Update both palettes and this version together when the tokens change.

/// Dark violet with gold glyphs and dividers. The default.
pub const NEOREGUL: Theme = Theme {
    canvas: Some("#1E192B"),
    disc: "#23182D",
    band: "#311550",
    divider: "#F9AC4A",
    scale: "#B3A5C5",
    pointer: "#F9AC4A",
    sign_glyph: "#FBD49A",
    planet_glyph: "#F9C06E",
    font_family: "Inter, 'Helvetica Neue', Arial, sans-serif",
    label: "#F9C06E",
    house_label: "#FFFFFF",
    cusp: "#B3A5C5",
    cusp_band: "#B3A5C5",
    axis_asc: "#EF9A9A",
    axis_mc: "#90CAF9",
    aspect_ring: "#F9AC4A",
    glyph_gap: "#23182D",
    error: "#EF9A9A",
    aspect_hard: Chord {
        color: "#EF9A9A",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#81C784",
        dash: None,
    },
    aspect_minor: Chord {
        color: "#B39AC2",
        dash: None,
    },
    house_frame: true,
    layer_accents: ["#FFCE64", "#BFACFF", "#69DCD9", "#FF9DB8"],
    ..NEOREGUL_GOLD
};

/// Violet glyphs, a pale lilac band and gold dividers on white.
pub const NEOREGUL_LIGHT: Theme = Theme {
    canvas: Some("#FFFFFF"),
    disc: "#FFFFFF",
    band: "#F0E9F6",
    divider: "#D98825",
    scale: "#5F6672",
    pointer: "#D98825",
    sign_glyph: "#563477",
    planet_glyph: "#563477",
    font_family: "Inter, 'Helvetica Neue', Arial, sans-serif",
    label: "#563477",
    house_label: "#211F26",
    cusp: "#5F6672",
    cusp_band: "#5F6672",
    axis_asc: "#C62828",
    axis_mc: "#385D80",
    aspect_ring: "#D98825",
    glyph_gap: "#FFFFFF",
    error: "#C62828",
    aspect_hard: Chord {
        color: "#C62828",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#2E7D32",
        dash: None,
    },
    aspect_minor: Chord {
        color: "#825F96",
        dash: None,
    },
    house_frame: true,
    layer_accents: ["#482071", "#905300", "#006766", "#96395A"],
    ..NEOREGUL_GOLD
};

/// Cream disc, violet band and gold dividers on a transparent canvas.
pub const NEOREGUL_GOLD: Theme = Theme {
    canvas: None,
    sector_fills: None,
    disc: "#FFF8E1",
    band: "#3B1F6B",
    divider: "#D4870A",
    divider_width: 1.3,
    scale: "#2C2C2C",
    scale_width: 0.65,
    pointer: "#D4870A",
    pointer_width: 0.85,
    sign_glyph: "#F0B429",
    sign_scale: 0.3,
    sign_width: 1.8,
    planet_glyph: "#3B1F6B",
    planet_scale: 0.25,
    planet_width: 1.8,
    font_family: "Montserrat, 'Open Sans', sans-serif",
    label: "#2C2C2C",
    label_size: 9.5,
    label_length: 25.0,
    house_label: "#2C2C2C",
    house_size: 13.0,
    index_size: 9.0,
    cusp: "#2C2C2C",
    cusp_band: "#2C2C2C",
    cusp_stroke_width: 0.7,
    axis_asc: "#CE3038",
    axis_mc: "#206BC4",
    axis_stroke_width: 2.8,
    mc_radius: 5.6,
    arrow_length: 15.0,
    arrow_half_height: 7.0,
    arrow_tip_offset: 5.0,
    aspect_ring: "#D4870A",
    aspect_ring_width: 0.8,
    chord_width: 1.2,
    aspect_hard: Chord {
        color: "#D62828",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#2E9E44",
        dash: None,
    },
    aspect_minor: Chord {
        color: "#8E44AD",
        dash: None,
    },
    glyph_gap: "#FFF8E1",
    gap_radius: 10.0,
    endpoint_radius: 2.5,
    conjunction_radius: 3.5,
    aspect_scale: 0.16,
    aspect_glyph_width: 1.6,
    mc_dash: None,
    error: "#B51A26",
    document_accents: true,
    house_frame: false,
    layer_accents: ["#3B1F6B", "#905300", "#006766", "#96395A"],
};

/// Four element colours on white.
pub const CLASSIC: Theme = Theme {
    canvas: Some("#FFFFFF"),
    sector_fills: Some([
        "#FFD6CF", "#CDECD7", "#FFF1B9", "#CFDFFF", "#FFD6CF", "#CDECD7", "#FFF1B9", "#CFDFFF",
        "#FFD6CF", "#CDECD7", "#FFF1B9", "#CFDFFF",
    ]),
    disc: "#EFF6FF",
    band: "#FFD6CF",
    divider: "#526981",
    scale: "#506781",
    pointer: "#516882",
    sign_glyph: "#192D43",
    planet_glyph: "#18314E",
    label: "#15283C",
    house_label: "#15283C",
    cusp: "#506781",
    cusp_band: "#506781",
    axis_asc: "#B42038",
    axis_mc: "#005B98",
    aspect_ring: "#526981",
    glyph_gap: "#EFF6FF",
    error: "#AA1626",
    aspect_hard: Chord {
        color: "#B72E20",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#006659",
        dash: Some("7 3"),
    },
    aspect_minor: Chord {
        color: "#753894",
        dash: Some("2 3"),
    },
    layer_accents: ["#18488A", "#9D4008", "#00675A", "#713F95"],
    font_family: "Arial, sans-serif",
    ..NEOREGUL_GOLD
};

/// Graphite.
pub const SLATE: Theme = Theme {
    canvas: Some("#181B20"),
    disc: "#20252C",
    band: "#303944",
    divider: "#9AAABB",
    scale: "#A6B6C7",
    pointer: "#98ABBC",
    sign_glyph: "#EBF5FF",
    planet_glyph: "#F2F7FC",
    label: "#E1E8F0",
    house_label: "#E1E8F0",
    cusp: "#A6B6C7",
    cusp_band: "#A6B6C7",
    axis_asc: "#FF8992",
    axis_mc: "#77C7FF",
    aspect_ring: "#9AAABB",
    glyph_gap: "#20252C",
    error: "#FF9D9D",
    aspect_hard: Chord {
        color: "#FFA175",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#65D7EA",
        dash: Some("7 3"),
    },
    aspect_minor: Chord {
        color: "#D5ADFF",
        dash: Some("2 3"),
    },
    layer_accents: ["#A1CFFF", "#FFBD74", "#77E0B9", "#E4ABFF"],
    font_family: "Arial, sans-serif",
    ..NEOREGUL_GOLD
};

/// Black and white.
pub const INK: Theme = Theme {
    canvas: Some("#FFFFFF"),
    disc: "#FFFFFF",
    band: "#FFFFFF",
    divider: "#000000",
    scale: "#000000",
    pointer: "#000000",
    sign_glyph: "#000000",
    planet_glyph: "#000000",
    label: "#000000",
    house_label: "#000000",
    cusp: "#000000",
    cusp_band: "#000000",
    axis_asc: "#000000",
    axis_mc: "#000000",
    aspect_ring: "#000000",
    glyph_gap: "#FFFFFF",
    error: "#000000",
    aspect_hard: Chord {
        color: "#000000",
        dash: None,
    },
    aspect_soft: Chord {
        color: "#000000",
        dash: Some("7 3"),
    },
    aspect_minor: Chord {
        color: "#000000",
        dash: Some("2 3"),
    },
    layer_accents: ["#000000", "#000000", "#000000", "#000000"],
    font_family: "Arial, sans-serif",
    scale_width: 0.9,
    pointer_width: 1.0,
    cusp_stroke_width: 1.0,
    aspect_ring_width: 1.0,
    chord_width: 1.5,
    mc_dash: Some("12 4"),
    ..NEOREGUL_GOLD
};
