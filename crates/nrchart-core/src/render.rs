use std::fmt::{self, Write};

use crate::glyphs::{body_fill, body_glyph, sign_glyph, ASPECT_PATHS};
use crate::layout::{layout, AspectLayout, Layout, Point, Ring};
use crate::theme::{self, Theme};
use crate::{parse, validation, AspectKind, Chart, Density, Diagnostic};

mod houses;

/// Overrides for a single render.
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct RenderOptions {
    /// Override the document theme (default `neoregul`).
    pub theme: Option<String>,
    /// Override the document density.
    pub density: Option<Density>,
}

impl RenderOptions {
    /// Creates render options with an optional theme override.
    pub fn with_theme(theme: Option<String>) -> Self {
        Self {
            theme,
            ..Self::default()
        }
    }
}

/// Parses and renders a standalone SVG with the default options.
pub fn render(source: &str) -> Result<String, Vec<Diagnostic>> {
    render_with_options(source, &RenderOptions::default())
}

/// Renders with explicit options. Invalid options are reported without a source location.
pub fn render_with_options(
    source: &str,
    options: &RenderOptions,
) -> Result<String, Vec<Diagnostic>> {
    let chart = parse(source)?;
    let mut current = chart.clone();
    if options.density.is_some() {
        current.settings.density = options.density;
    }
    let style = theme::resolve(options.theme.as_deref().or(chart.settings.theme.as_deref()))
        .map_err(|message| vec![Diagnostic::new(0, 0, message)])?;
    render_styled(&current, style)
}

/// Renders a chart as a standalone SVG using its document theme.
/// Settings and wheel titles, and layer declarations, take precedence over
/// the parse-time snapshots in `Chart::title` and `Chart::aspects`.
///
/// Requires one to four wheels (which may be empty), at most one placement
/// per body and valid manual lines even in disabled layers. Endpoint wheels
/// must follow header order. Model errors use (0, 0) unless a manual line
/// retains its source line, in which case the column is 1.
pub fn render_chart(chart: &Chart) -> Result<String, Vec<Diagnostic>> {
    if !validation::wheel_count(chart.wheels.len()) {
        return Err(vec![Diagnostic::new(0, 0, "expected one to four wheels")]);
    }
    let style = theme::resolve(chart.settings.theme.as_deref())
        .map_err(|message| vec![Diagnostic::new(0, 0, message)])?;
    render_chart_with_theme(chart, style)
}

/// Renders a chart like [`render_chart`] with the given theme. The document
/// theme in `chart.settings.theme` is ignored.
pub fn render_chart_with_theme(chart: &Chart, style: &Theme) -> Result<String, Vec<Diagnostic>> {
    if !validation::wheel_count(chart.wheels.len()) {
        return Err(vec![Diagnostic::new(0, 0, "expected one to four wheels")]);
    }
    let model_error = |message| vec![Diagnostic::new(0, 0, message)];
    let mut current = chart.clone();
    if let Some(crate::Orientation::Asc(i)) = current.settings.orient {
        let wheel = current
            .wheels
            .get_mut(i)
            .ok_or_else(|| model_error("unknown orientation wheel"))?;
        if wheel.asc.is_none() {
            let Some(houses) = &wheel.houses else {
                return Err(vec![Diagnostic::new(
                    0,
                    0,
                    format!("orient asc requires ASC or H1 in chart '{}'", wheel.name),
                )]);
            };
            wheel.asc = Some(crate::Point {
                longitude: houses.0[0].clone(),
                derived: true,
            });
        }
    }
    if let Some(value) = &chart.settings.canvas {
        validation::validate_canvas(value).map_err(model_error)?;
    }
    for layer in &chart.layers {
        if layer
            .wheels
            .iter()
            .any(|&i| !validation::wheel_index(i, chart.wheels.len()))
        {
            return Err(model_error("unknown aspect layer wheel"));
        }
    }
    // The exact resolver expects validated decimal strings, including after edits.
    for filter in
        std::iter::once(&chart.settings.filter).chain(chart.layers.iter().map(|l| &l.filter))
    {
        for value in filter.all.iter().chain(filter.orbs.values()) {
            validation::validate_orb_value(value).map_err(model_error)?;
        }
    }
    crate::builder::validate_layers(chart)?;
    current.aspects = crate::aspects::resolve(chart);
    render_styled(&current, style)
}

fn render_styled(chart: &Chart, theme: &Theme) -> Result<String, Vec<Diagnostic>> {
    for wheel in &chart.wheels {
        if let Some(accent) = &wheel.accent {
            if !validation::accent(accent) {
                return Err(vec![Diagnostic::new(0, 0, "invalid ring accent")]);
            }
        }
        for (i, placement) in wheel.placements.iter().enumerate() {
            if validation::placed(&wheel.placements[..i], placement.body) {
                return Err(vec![Diagnostic::new(
                    0,
                    0,
                    format!("duplicate placement for '{}'", placement.body.code()),
                )]);
            }
        }
    }
    if let Err(message) = crate::model::resolved_wheel_numbers(&chart.wheels) {
        return Err(vec![Diagnostic::new(0, 0, message)]);
    }
    let density = chart
        .settings
        .density
        .or((chart.wheels.len() > 1).then_some(Density::Dense));
    let mut adjusted = *theme;
    if let Some(density) = density {
        let compact = matches!(density, Density::Compact);
        adjusted.sign_scale = if compact { 0.19 } else { 0.28 };
        adjusted.planet_scale = if compact {
            if chart.wheels.len() > 1 {
                0.12
            } else {
                0.13
            }
        } else if chart.wheels.len() == 4 {
            0.15
        } else {
            0.20
        };
        adjusted.aspect_scale = if compact { 0.10 } else { 0.12 };
        adjusted.gap_radius = if compact { 6.5 } else { 8.0 };
        adjusted.axis_stroke_width = 1.4;
        adjusted.house_size = 10.0;
        adjusted.index_size = 10.0;
        adjusted.label_size = 10.0;
    }
    let theme = if density.is_some() { &adjusted } else { theme };
    let mut svg = String::new();
    write_chart(&mut svg, chart, &layout(chart, theme), theme)
        .expect("writing to a String cannot fail");
    Ok(svg)
}

fn write_text(svg: &mut String, title: &str) {
    for character in title.chars() {
        match character {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            '"' => svg.push_str("&quot;"),
            '\'' => svg.push_str("&apos;"),
            '\t'
            | '\n'
            | '\r'
            | '\u{20}'..='\u{d7ff}'
            | '\u{e000}'..='\u{fffd}'
            | '\u{10000}'..='\u{10ffff}' => svg.push(character),
            _ => svg.push('\u{fffd}'),
        }
    }
}

fn write_chart(svg: &mut String, chart: &Chart, layout: &Layout, theme: &Theme) -> fmt::Result {
    let ((x, y), (w, h)) = layout.view_box;
    let (left, top, width, height) = (Number(x), Number(y), Number(w), Number(h));
    let (cw, ch) = match &chart.settings.canvas {
        Some(canvas) => {
            let height = canvas.parse::<f64>().expect("validated canvas") * layout.canvas.1
                / layout.canvas.0;
            (canvas.clone(), Number(height).to_string())
        }
        None => (
            Number(layout.canvas.0).to_string(),
            Number(layout.canvas.1).to_string(),
        ),
    };
    writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} {top} {width} {height}" width="{cw}" height="{ch}">"#
    )?;
    if let Some(title) = layout.title {
        svg.push_str("<title>");
        write_text(svg, title);
        svg.push_str("</title>\n");
    }

    let dense = layout.density.is_some();
    let multi_dense = dense && layout.rings.len() > 1;
    let mut groups = Vec::new();
    for (index, wheel) in chart.wheels.iter().enumerate() {
        let labels = &wheel.labels;
        let mut entries = Vec::new();
        for (key, value) in [
            ("ref", &wheel.reference),
            ("house-system", &labels.house_system),
            ("node", &labels.node),
            ("lilith", &labels.lilith),
        ] {
            if let Some(value) = value {
                entries.push(format!("{key} {value}"));
            }
        }
        if !entries.is_empty() {
            let description = entries.join(", ");
            groups.push(if multi_dense {
                format!("Ring {}: {description}", layout.rings[index].number)
            } else {
                description
            });
        }
    }
    if !groups.is_empty() {
        svg.push_str("<desc>");
        write_text(svg, &groups.join("; "));
        svg.push_str("</desc>\n");
    }
    if let Some(fill) = theme.canvas {
        writeln!(
            svg,
            r#"<rect x="{left}" y="{top}" width="{width}" height="{height}" fill="{fill}"/>"#
        )?;
    }
    write_wheel(svg, layout, theme)?;

    for ring in &layout.rings {
        let suffix = if multi_dense {
            format!("-{}", ring.number)
        } else {
            String::new()
        };
        if multi_dense {
            writeln!(
                svg,
                r#"<g id="ring{suffix}" stroke="{}" stroke-width="{}">"#,
                ring.accent,
                Number(theme.aspect_ring_width)
            )?;
            dot(svg, layout.center, ring.outer, "none")?;
            writeln!(svg, "</g>")?;
        }
        if let Some(houses) = &ring.houses {
            houses::write_houses(
                svg,
                houses,
                theme,
                &suffix,
                multi_dense.then_some(ring.accent),
                dense && !multi_dense,
            )?;
        }
        if !ring.bodies.is_empty() {
            write_planets(svg, ring, theme, &suffix, multi_dense)?;
        }
    }
    writeln!(
        svg,
        r#"<circle cx="{0}" cy="{4}" r="{1}" fill="none" stroke="{2}" stroke-width="{3}"/>"#,
        Number(layout.center.0),
        Number(layout.wheel.aspect),
        theme.aspect_ring,
        Number(theme.aspect_ring_width),
        Number(layout.center.1)
    )?;

    if let Some(items) = &layout.aspects {
        write_aspects(
            svg,
            items,
            !multi_dense && layout.rings[0].houses.is_some(),
            layout.mask_size,
            theme,
        )?;
    }
    if dense && layout.numbered {
        write_annotations(svg, layout, theme)?;
    }
    writeln!(svg, "</svg>")
}

fn write_annotations(svg: &mut String, layout: &Layout, theme: &Theme) -> fmt::Result {
    writeln!(
        svg,
        r#"<g fill="{}" font-family="{}" font-size="{}" text-anchor="middle">"#,
        theme.label,
        theme.font_family,
        if matches!(layout.density, Some(Density::Compact)) {
            "10"
        } else {
            "12"
        }
    )?;
    let badge = |svg: &mut String, (x, y): (f64, f64), i: usize| -> fmt::Result {
        dot(svg, (x - 4., y), 3., layout.rings[i].accent)?;
        writeln!(
            svg,
            r#"<text x="{}" y="{}">{}</text>"#,
            Number(x + 4.),
            Number(y + 4.),
            layout.rings[i].number
        )
    };
    let ring_badge = |svg: &mut String, (x, y): Point, i: usize| -> fmt::Result {
        let compact = matches!(layout.density, Some(Density::Compact));
        dot(
            svg,
            (x, y),
            if compact { 8.5 } else { 10.0 },
            layout.rings[i].accent,
        )?;
        writeln!(
            svg,
            r#"<text x="{}" y="{}" fill="{}">{}</text>"#,
            Number(x),
            Number(y + 4.0),
            theme.disc,
            layout.rings[i].number
        )
    };
    for &((x, y), index) in &layout.line_numbers {
        dot(svg, (x, y), 6.5, theme.glyph_gap)?;
        writeln!(
            svg,
            r#"<text x="{}" y="{}">{}</text>"#,
            Number(x),
            Number(y + 4.),
            layout.rings[index].number
        )?;
    }
    for &(position, index) in &layout.badges {
        badge(svg, position, index)?;
    }
    for (i, ring) in layout.rings.iter().enumerate() {
        ring_badge(svg, ring.badge, i)?;
    }
    if layout.show_legend {
        writeln!(svg, r#"<g id="legend">"#)?;
        let (x, mut y) = layout.legend;
        for (i, ring) in layout.rings.iter().enumerate() {
            badge(svg, (x, y), i)?;
            write!(
                svg,
                r#"<text x="{}" y="{}" text-anchor="start">"#,
                Number(x + 16.),
                Number(y + 4.)
            )?;
            write_text(svg, ring.caption);
            writeln!(svg, "</text>")?;
            y += 22.;
        }
        writeln!(svg, "</g>")?;
    }
    writeln!(svg, "</g>")
}

fn write_aspects(
    svg: &mut String,
    items: &[AspectLayout],
    mask_gaps: bool,
    mask_size: f64,
    theme: &Theme,
) -> fmt::Result {
    let style = |kind| match kind {
        AspectKind::SemiSextile | AspectKind::Quincunx => theme.aspect_minor,
        AspectKind::Square | AspectKind::Opposition => theme.aspect_hard,

        AspectKind::Sextile | AspectKind::Trine | AspectKind::Conjunction => theme.aspect_soft,
    };
    writeln!(
        svg,
        r#"<g id="aspects" stroke-width="{}">"#,
        Number(theme.chord_width)
    )?;
    // Let the house overlay show through gaps instead of painting over it.
    if mask_gaps {
        writeln!(svg, r#"<g mask="url(#aspect-gaps)">"#)?;
    }

    // Preserve paint order for unaffected dots. Only strokes may disappear
    // under a gap, so defer intersecting dots until after the gaps and glyphs.
    let mut foreground = Vec::new();
    let mut paint_dot = |svg: &mut String, p: (f64, f64), radius: f64, color: &'static str| {
        if items.iter().any(|item| {
            matches!(item, AspectLayout::Chord { glyph, .. }
            if (glyph.0-p.0).hypot(glyph.1-p.1) < theme.gap_radius + radius)
        }) {
            foreground.push((p, radius, color));
            Ok(())
        } else {
            dot(svg, p, radius, color)
        }
    };
    for &item in items {
        let (kind, from, to) = match item {
            AspectLayout::Conjunction(position) => {
                paint_dot(
                    svg,
                    position,
                    theme.conjunction_radius,
                    theme.aspect_soft.color,
                )?;
                continue;
            }
            AspectLayout::Chord { kind, from, to, .. } => (kind, from, to),
        };
        let chord = style(kind);
        let color = chord.color;
        write!(
            svg,
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{color}""#,
            Number(from.0),
            Number(from.1),
            Number(to.0),
            Number(to.1)
        )?;
        if let Some(dash) = chord.dash {
            write!(svg, r#" stroke-dasharray="{dash}""#)?;
        }
        writeln!(svg, "/>")?;
        paint_dot(svg, from, theme.endpoint_radius, color)?;
        paint_dot(svg, to, theme.endpoint_radius, color)?;
    }
    let size = Number(mask_size);
    let gap_color = if mask_gaps {
        writeln!(
            svg,
            r#"</g>
<mask id="aspect-gaps" maskUnits="userSpaceOnUse" x="0" y="0" width="{size}" height="{size}">
<rect width="{size}" height="{size}" fill="white"/>"#
        )?;
        "black"
    } else {
        theme.glyph_gap
    };
    // Paint after all chords so later crossings cannot cut through a glyph.

    let markers = items.iter().filter_map(|item| match *item {
        AspectLayout::Chord { glyph, kind, .. } => Some((glyph, kind)),
        AspectLayout::Conjunction(_) => None,
    });
    for (position, _) in markers.clone() {
        dot(svg, position, theme.gap_radius, gap_color)?;
    }
    if mask_gaps {
        writeln!(svg, "</mask>")?;
    }

    for ((x, y), kind) in markers {
        let color = style(kind).color;
        let path = ASPECT_PATHS[usize::from(kind.angle() / 30)];
        writeln!(
            svg,
            r#"<path transform="translate({} {}) scale({}) translate(-50 -50)" d="{path}" fill="none" stroke="{color}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
            Number(x),
            Number(y),
            Number(theme.aspect_scale),
            Number(theme.aspect_glyph_width / theme.aspect_scale)
        )?;
    }
    for (p, radius, color) in foreground {
        dot(svg, p, radius, color)?;
    }
    writeln!(svg, "</g>")
}

fn dot(svg: &mut String, (x, y): (f64, f64), radius: f64, color: &str) -> fmt::Result {
    writeln!(
        svg,
        r#"<circle cx="{}" cy="{}" r="{}" fill="{color}"/>"#,
        Number(x),
        Number(y),
        Number(radius)
    )
}

fn write_wheel(svg: &mut String, chart: &Layout, theme: &Theme) -> fmt::Result {
    let layout = &chart.wheel;
    let center = chart.center;
    dot(svg, center, layout.band_outer, theme.band)?;
    // The full disc underlays the ticks and inner edge.
    if let Some(fills) = theme.sector_fills {
        let r = Number(layout.band_outer);

        let (cx, cy) = (Number(center.0), Number(center.1));
        for (sector, fill) in chart.sectors.iter().zip(fills) {
            let (x, y) = sector.divider.0;
            let (u, v) = sector.end;
            writeln!(
                svg,
                r#"<path fill="{fill}" d="M {cx} {cy} L {} {} A {r} {r} 0 0 0 {} {} Z"/>"#,
                Number(x),
                Number(y),
                Number(u),
                Number(v)
            )?;
        }
    }
    dot(svg, center, layout.band_inner, theme.disc)?;
    writeln!(
        svg,
        r#"<g fill="none" stroke="{}" stroke-width="{}">"#,
        theme.divider,
        Number(theme.divider_width)
    )?;
    for radius in [layout.band_outer, layout.band_inner] {
        dot(svg, center, radius, "none")?;
    }

    for sector in &chart.sectors {
        line(svg, sector.divider.0, sector.divider.1)?;
    }
    svg.push_str("</g>\n");

    glyph_group(
        svg,
        "signs",
        theme.sign_glyph,
        theme.sign_scale,
        theme.sign_width,
    )?;

    for sector in &chart.sectors {
        glyph(
            svg,
            sign_glyph(sector.sign),
            None,
            sector.glyph,
            theme.sign_scale,
        )?;
    }
    svg.push_str("</g>\n");

    writeln!(
        svg,
        r#"<g stroke="{}" stroke-width="{}">"#,
        theme.scale,
        Number(theme.scale_width)
    )?;

    for &(from, to) in &chart.ticks {
        line(svg, from, to)?;
    }
    writeln!(svg, "</g>")
}

fn write_planets(
    svg: &mut String,
    ring: &Ring,
    theme: &Theme,
    suffix: &str,
    dense: bool,
) -> fmt::Result {
    let color = if dense {
        ring.accent
    } else {
        theme.planet_glyph
    };
    writeln!(
        svg,
        r#"<g stroke="{}" stroke-width="{}">"#,
        ring.pointer,
        Number(theme.pointer_width)
    )?;

    for body in &ring.bodies {
        if !body.draw_pointer {
            continue;
        }
        let (x1, y1) = body.exact;
        let (x2, y2) = body.pointer_end;
        if dense {
            write!(
                svg,
                r#"<path fill="none" d="M {} {}"#,
                Number(x1),
                Number(y1)
            )?;
            for &(x, y) in &body.pointer_path {
                write!(svg, " L {} {}", Number(x), Number(y))?;
            }
            writeln!(svg, " L {} {}\"/>", Number(x2), Number(y2))?;
        } else {
            let (cx, cy) = body.control;
            writeln!(
                svg,
                r#"<path fill="none" d="M {} {} Q {} {} {} {}"/>"#,
                Number(x1),
                Number(y1),
                Number(cx),
                Number(cy),
                Number(x2),
                Number(y2),
            )?;
        }
    }
    svg.push_str("</g>\n");

    glyph_group(
        svg,
        &format!("planets{suffix}"),
        color,
        theme.planet_scale,
        theme.planet_width,
    )?;

    for body in &ring.bodies {
        let placement = body.placement;
        glyph(
            svg,
            body_glyph(placement.body),
            body_fill(placement.body).map(|path| (path, color)),
            body.glyph,
            theme.planet_scale,
        )?;
    }
    svg.push_str("</g>\n");

    writeln!(
        svg,
        r#"<g fill="{}" font-family="{}" font-size="{}" text-anchor="middle">"#,
        if dense { ring.accent } else { theme.label },
        theme.font_family,
        Number(theme.label_size)
    )?;

    for body in &ring.bodies {
        let placement = body.placement;
        if let Some((x, y)) = body.label {
            // Keep the label narrower than the 28 px minimum center spacing.
            writeln!(
                svg,
                r#"<text x="{}" y="{}" textLength="{}" lengthAdjust="spacingAndGlyphs">{:02}°{:02}′</text>"#,
                Number(x),
                Number(y),
                Number(theme.label_length),
                placement.longitude.degree_in_sign(),
                placement.longitude.minute(),
            )?;
        }
        if let Some((x, y)) = body.retrograde {
            writeln!(svg, r#"<text x="{}" y="{}">R</text>"#, Number(x), Number(y),)?;
        }
    }
    writeln!(svg, "</g>")
}

fn line(svg: &mut String, (x1, y1): (f64, f64), (x2, y2): (f64, f64)) -> fmt::Result {
    writeln!(
        svg,
        r#"<line x1="{}" y1="{}" x2="{}" y2="{}"/>"#,
        Number(x1),
        Number(y1),
        Number(x2),
        Number(y2)
    )
}

fn glyph_group(svg: &mut String, id: &str, stroke: &str, scale: f64, width: f64) -> fmt::Result {
    writeln!(
        svg,
        r#"<g id="{id}" fill="none" stroke="{stroke}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">"#,
        Number(width / scale)
    )
}

fn glyph(
    svg: &mut String,
    path: &str,
    fill: Option<(&str, &str)>,
    (x, y): (f64, f64),
    scale: f64,
) -> fmt::Result {
    let transform = format_args!(
        "translate({} {}) scale({}) translate({3} {3})",
        Number(x),
        Number(y),
        Number(scale),
        Number(-50.0)
    );
    if let Some((solid, colour)) = fill {
        writeln!(
            svg,
            r#"<path transform="{transform}" d="{solid}" fill="{colour}" stroke="none"/>"#
        )?;
    }
    writeln!(svg, r#"<path transform="{transform}" d="{path}"/>"#)
}

// Wheel values are bounded. Format integer hundredths to avoid a second
// floating-point rounding step and canonicalize both signed zeros.
struct Number(f64);

impl fmt::Display for Number {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hundredths = (self.0 * 100.0).round() as i64;
        if hundredths < 0 {
            out.write_char('-')?;
        }
        let magnitude = hundredths.unsigned_abs();
        let whole = magnitude / 100;
        let fraction = magnitude % 100;
        match fraction {
            0 => write!(out, "{whole}"),
            fraction if fraction % 10 == 0 => write!(out, "{whole}.{}", fraction / 10),
            _ => write!(out, "{whole}.{fraction:02}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = include_str!("../../../examples/example.nrchart");

    #[test]
    fn default_and_explicit_neoregul_match_render_chart() {
        let expected = render_chart(&parse(EXAMPLE).unwrap()).unwrap();
        let mut options = RenderOptions::default();
        assert_eq!(options.theme, None);
        assert_eq!(render_with_options(EXAMPLE, &options).unwrap(), expected);
        for name in ["neoregul", "NeoRegul"] {
            options.theme = Some(name.into());
            assert_eq!(render_with_options(EXAMPLE, &options).unwrap(), expected);
        }
    }

    #[test]
    fn overrides_follow_document_validation() {
        let options = RenderOptions::with_theme(Some("ink".into()));
        let light = "settings\ntheme neoregul-light\nend\nchart";
        assert!(render(light).unwrap().contains("#F0E9F6"));
        assert_eq!(render(light), render_chart(&parse(light).unwrap()));
        assert_eq!(
            render_with_options(light, &options),
            render("settings\ntheme ink\nend\nchart")
        );
        let error = render_with_options("settings\ntheme pink\nend\nchart", &options).unwrap_err();
        assert_eq!((error[0].line, error[0].column), (2, 7));
    }

    #[test]
    fn unknown_theme_lists_available_names() {
        let options = RenderOptions::with_theme(Some("missing".into()));
        assert_eq!(
            render_with_options(EXAMPLE, &options).unwrap_err(),
            vec![Diagnostic::new(
                0,
                0,
                "unknown theme 'missing'; expected neoregul, neoregul-light, neoregul-gold, classic, slate or ink"
            )]
        );
    }

    // Check the XML subset the renderer emits: one root, balanced tags,
    // double-quoted attributes, and the five predefined entities.
    fn assert_well_formed(svg: &str) {
        let mut elements = Vec::new();
        let mut roots = 0;
        let mut remaining = svg;
        while let Some((text, markup)) = remaining.split_once('<') {
            assert_escaped(text);
            if elements.is_empty() {
                assert!(text.trim().is_empty());
            }

            let (tag, rest) = markup.split_once('>').expect("unterminated tag");
            remaining = rest;
            if let Some(name) = tag.strip_prefix('/') {
                assert_eq!(elements.pop(), Some(name));
                continue;
            }

            let (tag, empty) = tag
                .strip_suffix('/')
                .map_or((tag, false), |tag| (tag, true));
            let (name, mut attributes) = tag.split_once(' ').unwrap_or((tag, ""));
            assert_name(name);
            if elements.is_empty() {
                assert_eq!(name, "svg");
                roots += 1;
            }
            if !empty {
                elements.push(name);
            }

            let mut keys = Vec::new();
            while !attributes.is_empty() {
                let (key, value) = attributes.split_once("=\"").expect("unquoted attribute");
                assert_name(key);
                assert!(!keys.contains(&key), "duplicate attribute {key}");
                keys.push(key);
                let (value, rest) = value.split_once('"').expect("unterminated attribute");
                assert_escaped(value);
                assert!(rest.is_empty() || rest.starts_with(' '));
                attributes = rest.trim_start();
            }
        }
        assert!(remaining.trim().is_empty());
        assert!(elements.is_empty());
        assert_eq!(roots, 1);
    }

    fn assert_name(name: &str) {
        assert!(name.starts_with(|c: char| c.is_ascii_alphabetic()));
        assert!(name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
    }

    fn assert_escaped(text: &str) {
        assert!(!text.contains(['<', '>']));
        for entity in text.split('&').skip(1) {
            assert!(
                ["amp;", "lt;", "gt;", "quot;", "apos;"]
                    .iter()
                    .any(|name| entity.starts_with(name)),
                "unescaped ampersand in {text:?}"
            );
        }
    }

    fn glyph_count(svg: &str, group: &str) -> usize {
        let marker = format!(r#"<g id="{group}""#);
        svg.split_once(&marker)
            .and_then(|(_, layer)| layer.split_once("</g>"))
            .map_or(0, |(layer, _)| layer.matches("<path ").count())
    }

    #[test]
    fn example_is_well_formed_and_deterministic() {
        let svg = render(EXAMPLE).unwrap();
        assert_well_formed(&svg);
        assert!(svg.starts_with(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-84 -84 768 768" width="768" height="768">"#
        ));
        assert_eq!(svg, render(EXAMPLE).unwrap());
        assert_eq!(svg, render_chart(&parse(EXAMPLE).unwrap()).unwrap());
        assert_eq!(glyph_count(&svg, "signs"), 12);
        assert_eq!(glyph_count(&svg, "planets"), 10);
        assert!(!svg.contains("NaN"));
        assert!(!svg.contains("inf"));
    }

    fn aspect_elements(svg: &str) -> &str {
        svg.split_once("<g id=\"aspects\"")
            .unwrap()
            .1
            .split_once(">\n")
            .unwrap()
            .1
            .split_once("</g>")
            .unwrap()
            .0
    }

    #[test]
    fn aspect_lines_use_exact_positions_even_when_glyphs_spread() {
        for (kind, color, angle, x, y) in [
            ("SSX", "#B39AC2", 30, 144.12, 390.0),
            ("QNX", "#B39AC2", 150, 455.88, 390.0),
            ("SQR", "#EF9A9A", 90, 300.0, 480.0),
            ("OPP", "#EF9A9A", 180, 480.0, 300.0),
            ("SXT", "#81C784", 60, 210.0, 455.88),
            ("TRI", "#81C784", 120, 390.0, 455.88),
        ] {
            let svg = render(&format!(
                "chart\nSUN 0\nMER 1\nLUN {angle}\nVEN {}\naspects A\nSUN -{kind}- LUN\nend",
                angle - 1
            ))
            .unwrap();
            assert!(aspect_elements(&svg).starts_with(&format!(
                r#"<line x1="120" y1="300" x2="{x}" y2="{y}" stroke="{color}"/>
<circle cx="120" cy="300" r="2.5" fill="{color}"/>
<circle cx="{x}" cy="{y}" r="2.5" fill="{color}"/>
"#
            )));
        }
    }

    #[test]
    fn unobstructed_aspect_gaps_stay_at_midpoints() {
        for (aspect, position) in [
            ("SUN -SQR- MER", "210 390"),
            ("SUN -QNX- VEN", "287.94 345"),
            ("SUN -OPP- LUN", "300 300"),
            ("LUN -OPP- SUN", "300 300"),
        ] {
            let svg = render(&format!(
                "chart\nSUN 0\nMER 90\nVEN 150\nLUN 180\naspects A\n{aspect}\nend"
            ))
            .unwrap();
            assert!(aspect_elements(&svg).contains(&format!("translate({position})")));
        }
    }

    #[test]
    fn conjunction_is_one_dot_on_the_shorter_arc() {
        for (a, b, x, y) in [
            (88, 92, 300, 480),
            (359, 1, 120, 300),
            (1, 359, 120, 300),
            (268, 272, 300, 120),
        ] {
            let svg = render(&format!(
                "chart\nSUN {a}\nMER {b}\naspects A\nSUN -CNJ- MER\nend"
            ))
            .unwrap();
            assert_eq!(
                aspect_elements(&svg),
                format!(
                    r##"<circle cx="{x}" cy="{y}" r="3.5" fill="#81C784"/>
"##
                )
            );
        }
    }

    #[test]
    fn aspects_follow_source_order_after_circle() {
        let svg =
            render("chart\nSUN 0\nMER 60\nLUN 180\naspects A\nSUN -SXT- MER\nSUN -OPP- LUN\nend")
                .unwrap();
        let elements = aspect_elements(&svg);
        assert!(elements.find("#81C784").unwrap() < elements.find("#EF9A9A").unwrap());
        assert!(svg.find(r#"r="180" fill="none""#).unwrap() < svg.find(elements).unwrap());
    }

    #[test]
    fn omitting_aspects_preserves_every_other_byte() {
        let mut chart = parse(EXAMPLE).unwrap();
        chart.layers.clear();
        let reference = include_str!("../../../assets/example.svg");
        let (before, group) = reference.split_once("<g id=\"aspects\"").unwrap();
        let (_, after) = group.split_once("</g>\n").unwrap();
        assert_eq!(render_chart(&chart).unwrap(), format!("{before}{after}"));
    }

    #[test]
    fn conjunction_paints_above_overlapping_gap_and_glyph() {
        for axis in ["", "ASC 90\n"] {
            let svg = render(&format!("chart\n{axis}SUN 0\nLUN 15\nMER 7.5\nVEN 7.5\naspects A\norb all 15\nSUN -30- LUN\nMER -0- VEN\nend")).unwrap();
            let group = svg.split_once("<g id=\"aspects\"").unwrap().1;
            let dot = group
                .find(r#"<circle cx="121.54" cy="323.49" r="3.5""#)
                .unwrap();
            assert!(group.find(r#"translate(123.07 323.29)"#).unwrap() < dot);
            assert!(group.find(r#"cx="123.07" cy="323.29" r="10""#).unwrap() < dot);
            if !axis.is_empty() {
                assert!(group.find("</mask>").unwrap() < dot);
            }
        }
    }

    fn assert_model_error(chart: &Chart, message: &str) {
        let errors = render_chart(chart).unwrap_err();
        assert_eq!(errors, [Diagnostic::new(0, 0, message)]);
        assert_eq!(errors[0].to_string(), message);
    }

    #[test]
    fn model_canvas_requires_positive_ascii_integer() {
        let mut chart = parse("chart").unwrap();
        for invalid in ["600\" data-extra=\"yes", "", "000", "-1", "1.5", "６"] {
            chart.settings.canvas = Some(invalid.into());
            assert_model_error(&chart, "canvas must be a positive integer");
        }
        chart.settings.canvas = Some("900".into());
        assert!(render_chart(&chart)
            .unwrap()
            .contains(r#"width="900" height="900""#));
    }

    #[test]
    fn replacing_derived_axis_updates_both_cusp_coincidences() {
        let source = "chart\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150";
        let mut chart = parse(source).unwrap();
        let asc = chart.wheels[0].asc.as_mut().unwrap();
        asc.set_longitude(crate::Longitude::from_degrees(30.).unwrap());
        assert!(!asc.derived);
        assert_eq!(
            render_chart(&chart).unwrap(),
            render(&format!("{source}\nASC 30")).unwrap()
        );
    }

    #[test]
    fn model_edits_override_parse_snapshots() {
        let mut chart = parse("settings\ntitle \"Old\"\nend\nchart \"Fallback\"\nSUN 0\nMAR 90\naspects A\nSUN -90- MAR\nend").unwrap();
        chart.settings.title = Some("New".into());
        chart.layers[0].mode = Some(crate::Mode::Off);
        let svg = render_chart(&chart).unwrap();
        assert!(svg.contains("<title>New</title>"));
        assert!(!svg.contains("<g id=\"aspects\""));
        chart.settings.title = None;
        assert!(render_chart(&chart)
            .unwrap()
            .contains("<title>Fallback</title>"));
        chart.layers[0].mode = Some(crate::Mode::Auto);
        chart.layers[0].lines.clear();
        chart.layers[0].filter.all = Some("invalid".into());
        assert_model_error(&chart, "orb must be between 0 and 15 degrees inclusive");
        chart.layers[0].filter.all = None;
        chart.layers[0].wheels = [0, 1];
        assert_model_error(&chart, "unknown aspect layer wheel");
    }

    #[test]
    fn rejects_invalid_models() {
        let mut chart = Chart::default();
        assert!(render_chart(&chart).is_err());
        chart.wheels.push(crate::Wheel::default());
        assert!(render_chart(&chart).is_ok());
        chart.wheels.resize(5, crate::Wheel::default());
        assert!(render_chart(&chart).is_err());
        let mut chart = parse("chart\nSUN 0\nMAR 90\naspects A\nSUN -90- MAR\nend").unwrap();
        chart.wheels.push(crate::Wheel::default());
        assert!(render_chart(&chart).is_ok());
        chart.wheels.pop();
        let wheel = &mut chart.wheels[0];
        wheel.placements.push(wheel.placements[0].clone());
        assert!(render_chart(&chart).is_err());
        chart.wheels[0].placements.pop();
        chart.layers[0].lines[0].from.wheel = 1;
        assert!(render_chart(&chart).is_err());
        chart.layers[0].lines[0].from.wheel = 0;
        chart.wheels[0].placements.pop();
        assert_eq!(render_chart(&chart).unwrap_err()[0].line, 5);
    }

    #[test]
    fn header_only_renders_the_empty_wheel() {
        let svg = render("chart").unwrap();
        assert_well_formed(&svg);
        assert_eq!(glyph_count(&svg, "signs"), 12);
        assert_eq!(glyph_count(&svg, "planets"), 0);
        assert_eq!(svg.matches("<line ").count(), 372);
        assert!(!svg.contains("<text "));
        assert!(!svg.contains("<title>"));
    }

    #[test]
    fn invalid_source_returns_all_parse_diagnostics() {
        let source = "chart\nOphiuchus 0\nMoon 361";
        let diagnostics = render(source).unwrap_err();
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics, parse(source).unwrap_err());
    }

    #[test]
    fn title_escapes_xml_metacharacters() {
        let mut chart = parse("chart").unwrap();
        chart.settings.title = Some("<A & B> \"C's\"".into());
        let svg = render_chart(&chart).unwrap();
        assert_well_formed(&svg);
        assert!(svg.contains("<title>&lt;A &amp; B&gt; &quot;C&apos;s&quot;</title>"));
        assert!(render("chart \"Parsed title\"")
            .unwrap()
            .contains("<title>Parsed title</title>"));
    }

    #[test]
    fn numbers_round_half_away_from_zero_and_trim() {
        for (value, expected) in [
            (12.125, "12.13"),
            (-12.125, "-12.13"),
            (12.124, "12.12"),
            (12.5, "12.5"),
            (300.0, "300"),
            (0.07, "0.07"),
            (0.995, "1"),
            (0.0, "0"),
            (-0.0, "0"),
            (-0.004, "0"),
        ] {
            assert_eq!(Number(value).to_string(), expected);
        }
    }

    #[test]
    fn labels_use_exact_degrees_and_minutes_and_a_separate_retrograde_marker() {
        let svg = render("chart\nMoon 4:2 Pisces\nMercury 4:5 Pisces R").unwrap();
        assert_well_formed(&svg);
        assert!(svg.contains(">04°02′</text>"));
        assert!(svg.contains(">04°05′</text>"));
        assert_eq!(svg.matches(">R</text>").count(), 1);
    }
}
