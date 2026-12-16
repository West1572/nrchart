use std::fmt::{self, Write};

use crate::geometry::{
    point, spread, WheelLayout, MIN_GAP, TICK_LENGTH_10_DEG, TICK_LENGTH_1_DEG, TICK_LENGTH_5_DEG,
};
use crate::glyphs::{body_fill, body_glyph, sign_glyph, ASPECT_PATHS};
use crate::logo;
use crate::theme::{self, Style};
use crate::{parse, AspectKind, BodyRef, Chart, Diagnostic, Sign};

mod houses;

const CENTER: f64 = 300.0;

/// Overrides for a single render.
#[derive(Clone, Debug, Default)]
pub struct RenderOptions {
    /// Theme name. Defaults to `neoregul`, currently the only available theme.
    pub theme: Option<String>,
}

/// Parses and renders a standalone SVG with the default options.
pub fn render(source: &str) -> Result<String, Vec<Diagnostic>> {
    render_with_options(source, &RenderOptions::default())
}

/// Renders with explicit options. Invalid options are reported at line 1, column 1.
pub fn render_with_options(
    source: &str,
    options: &RenderOptions,
) -> Result<String, Vec<Diagnostic>> {
    let chart = parse(source)?;
    let style = theme::resolve(options.theme.as_deref()).map_err(|error| vec![error])?;
    render_styled(&chart, style)
}

/// Renders a chart as a standalone SVG using the neoregul theme.
///
/// Requires exactly one wheel (which may be empty), at most one placement
/// per body and two resolved endpoints for each aspect. Structural errors
/// without a source location are reported at line 1, column 1.
pub fn render_chart(chart: &Chart) -> Result<String, Vec<Diagnostic>> {
    render_styled(chart, &theme::NEOREGUL)
}

fn render_styled(chart: &Chart, theme: &Style) -> Result<String, Vec<Diagnostic>> {
    let [wheel] = chart.wheels.as_slice() else {
        return Err(vec![Diagnostic::new(1, 1, "expected exactly one wheel")]);
    };
    let mut placed = [false; crate::Body::ALL.len()];
    for placement in &wheel.placements {
        let slot = &mut placed[placement.body as usize];
        if *slot {
            return Err(vec![Diagnostic::new(
                1,
                1,
                format!("duplicate placement for '{}'", placement.body.code()),
            )]);
        }
        *slot = true;
    }
    for aspect in &chart.aspects {
        for endpoint in [aspect.from, aspect.to] {
            if endpoint.wheel != 0 || !placed[endpoint.body as usize] {
                return Err(vec![Diagnostic::new(
                    aspect.line.max(1),
                    1,
                    format!(
                        "unresolved aspect endpoint '{}' on wheel {}",
                        endpoint.body.code(),
                        endpoint.wheel
                    ),
                )]);
            }
        }
    }
    let mut svg = String::new();
    write_chart(&mut svg, chart, theme).expect("writing to a String cannot fail");
    Ok(svg)
}

fn write_chart(svg: &mut String, chart: &Chart, theme: &Style) -> fmt::Result {
    let houses = chart.wheels.first().and_then(|wheel| wheel.houses.as_ref());
    let layout = &WheelLayout {
        origin: houses
            .and_then(|h| h.cusp(1))
            .map_or(0.0, |asc| asc.degrees()),
        ..WheelLayout::DEFAULT
    };
    let padding = if houses.is_some() {
        houses::PADDING
    } else {
        0.0
    };
    let start = Number(-padding);
    let size = Number(2.0 * (CENTER + padding));
    writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{start} {start} {size} {size}" width="{size}" height="{size}">"#
    )?;
    if let Some(title) = &chart.title {
        svg.push_str("<title>");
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
        svg.push_str("</title>\n");
    }

    if let Some(fill) = theme.canvas {
        writeln!(
            svg,
            r#"<rect x="{start}" y="{start}" width="{size}" height="{size}" fill="{fill}"/>"#
        )?;
    }
    write_wheel(svg, layout, theme)?;
    if let Some(houses) = houses {
        houses::write_houses(svg, houses, layout, theme)?;
    }
    if let Some(wheel) = chart
        .wheels
        .first()
        .filter(|wheel| !wheel.placements.is_empty())
    {
        write_planets(svg, wheel, layout, theme)?;
    }
    writeln!(
        svg,
        r#"<circle cx="{0}" cy="{0}" r="{1}" fill="none" stroke="{2}" stroke-width="{3}"/>"#,
        Number(CENTER),
        Number(layout.aspect),
        theme.aspect_ring,
        Number(theme.aspect_ring_width)
    )?;
    if !chart.aspects.is_empty() {
        write_aspects(svg, chart, layout, houses.is_some(), theme)?;
    }
    if theme.show_logo {
        write_logo(svg, layout.logo, theme)?;
    }
    writeln!(svg, "</svg>")
}

fn write_aspects(
    svg: &mut String,
    chart: &Chart,
    layout: &WheelLayout,
    mask_gaps: bool,
    theme: &Style,
) -> fmt::Result {
    let clearance = if theme.show_logo {
        layout.logo + theme.gap_radius
    } else {
        0.0
    };
    let mut markers = Vec::new();
    let longitude = |reference: BodyRef| {
        chart
            .wheels
            .get(reference.wheel)?
            .placements
            .iter()
            .find(|p| p.body == reference.body)
            .map(|p| p.longitude.degrees())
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
    for aspect in &chart.aspects {
        let a = longitude(aspect.from).expect("validated aspect endpoint");
        let b = longitude(aspect.to).expect("validated aspect endpoint");
        let chord = match aspect.kind {
            AspectKind::SemiSextile | AspectKind::Quincunx => theme.aspect_minor,
            AspectKind::Square | AspectKind::Opposition => theme.aspect_hard,
            AspectKind::Sextile | AspectKind::Trine => theme.aspect_soft,
            AspectKind::Conjunction => {
                // Keep a half-turn positive to break ties counterclockwise.
                let arc = (b - a).rem_euclid(360.0);
                let arc = if arc > 180.0 { arc - 360.0 } else { arc };
                dot(
                    svg,
                    layout.point(layout.aspect, a + arc / 2.0),
                    theme.conjunction_radius,
                    theme.aspect_soft.color,
                )?;
                continue;
            }
        };
        let color = chord.color;
        let from = layout.point(layout.aspect, a);
        let to = layout.point(layout.aspect, b);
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
        dot(svg, from, theme.endpoint_radius, color)?;
        dot(svg, to, theme.endpoint_radius, color)?;
        let position = aspect_position(from, to, clearance);
        let alternate =
            (aspect.kind == AspectKind::Quincunx).then(|| aspect_position(to, from, clearance));
        markers.push((position, color, aspect.kind, alternate));
    }
    let gap_color = if mask_gaps {
        writeln!(
            svg,
            r#"</g>
<mask id="aspect-gaps" maskUnits="userSpaceOnUse" x="0" y="0" width="600" height="600">
<rect width="600" height="600" fill="white"/>"#
        )?;
        "black"
    } else {
        theme.glyph_gap
    };
    // Paint after all chords so later crossings cannot cut through a glyph.
    for i in 0..markers.len() {
        let (position, _, _, alternate) = markers[i];
        // Both sides are equally close. Prefer a free gap for a quincunx
        // while keeping oppositions on the first body's side.
        if let Some(other) = alternate {
            let space = |(x, y): (f64, f64)| {
                markers
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| i != *j)
                    .map(|(_, &((a, b), ..))| (x - a).powi(2) + (y - b).powi(2))
                    .fold((2.0 * theme.gap_radius).powi(2), f64::min)
            };
            if space(other) > space(position) {
                markers[i].0 = other;
            }
        }
        dot(svg, markers[i].0, theme.gap_radius, gap_color)?;
    }
    if mask_gaps {
        writeln!(svg, "</mask>")?;
    }
    for ((x, y), color, kind, _) in markers {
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
    writeln!(svg, "</g>")
}

fn aspect_position(from: (f64, f64), to: (f64, f64), clearance: f64) -> (f64, f64) {
    let x = (from.0 + to.0) / 2.0;
    let y = (from.1 + to.1) / 2.0;
    let distance_squared = (x - CENTER).powi(2) + (y - CENTER).powi(2);
    if distance_squared >= clearance * clearance {
        return (x, y);
    }
    // The radius to the midpoint is perpendicular to the chord. Move along
    // the chord toward the first body until the gap clears the logo disc.
    let dx = from.0 - x;
    let dy = from.1 - y;
    let factor = ((clearance * clearance - distance_squared) / (dx * dx + dy * dy)).sqrt();
    (x + dx * factor, y + dy * factor)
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

fn write_logo(svg: &mut String, radius: f64, theme: &Style) -> fmt::Result {
    circle(svg, radius, theme.disc)?;
    // Reserve padding around the mark and centre using the emitted scale.
    let scale = (radius / 140.0 * 100.0).round() / 100.0;
    writeln!(
        svg,
        r#"<g id="logo" transform="translate({} {}) scale({})">"#,
        Number(CENTER - logo::CENTER.0 * scale),
        Number(CENTER - logo::CENTER.1 * scale),
        Number(scale)
    )?;
    writeln!(
        svg,
        r##"<path fill="{}" d="{}"/>"##,
        theme.logo_lion,
        logo::LION
    )?;
    writeln!(
        svg,
        r##"<path fill="{}" d="{}"/>"##,
        theme.logo_sun,
        logo::SUN
    )?;
    writeln!(svg, "</g>")
}

fn write_wheel(svg: &mut String, layout: &WheelLayout, theme: &Style) -> fmt::Result {
    circle(svg, layout.band_outer, theme.band)?;
    // The full disc underlays the ticks and inner edge.
    if let Some(fills) = theme.sector_fills {
        let r = Number(layout.band_outer);
        let c = Number(CENTER);
        for (sign, fill) in Sign::ALL.into_iter().zip(fills) {
            let start = sign.start_longitude();
            let (x, y) = layout.point(layout.band_outer, start);
            let (u, v) = layout.point(layout.band_outer, start + 30.0);
            writeln!(
                svg,
                r#"<path fill="{fill}" d="M {c} {c} L {} {} A {r} {r} 0 0 0 {} {} Z"/>"#,
                Number(x),
                Number(y),
                Number(u),
                Number(v)
            )?;
        }
    }
    circle(svg, layout.band_inner, theme.disc)?;
    writeln!(
        svg,
        r#"<g fill="none" stroke="{}" stroke-width="{}">"#,
        theme.divider,
        Number(theme.divider_width)
    )?;
    for radius in [layout.band_outer, layout.band_inner] {
        circle(svg, radius, "none")?;
    }
    for sign in Sign::ALL {
        let longitude = sign.start_longitude();
        line(
            svg,
            layout.point(layout.band_outer, longitude),
            layout.point(layout.band_inner, longitude),
        )?;
    }
    svg.push_str("</g>\n");

    glyph_group(
        svg,
        "signs",
        theme.sign_glyph,
        theme.sign_scale,
        theme.sign_width,
    )?;
    let sign_radius = (layout.band_outer + layout.band_inner) / 2.0;
    for sign in Sign::ALL {
        glyph(
            svg,
            sign_glyph(sign),
            None,
            layout.point(sign_radius, sign.start_longitude() + 15.0),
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
    for degree in 0..360 {
        let length = match degree {
            degree if degree % 10 == 0 => TICK_LENGTH_10_DEG,
            degree if degree % 5 == 0 => TICK_LENGTH_5_DEG,
            _ => TICK_LENGTH_1_DEG,
        };
        let longitude = f64::from(degree);
        line(
            svg,
            layout.point(layout.band_inner, longitude),
            layout.point(layout.band_inner - length, longitude),
        )?;
    }
    writeln!(svg, "</g>")
}

fn write_planets(
    svg: &mut String,
    wheel: &crate::Wheel,
    layout: &WheelLayout,
    theme: &Style,
) -> fmt::Result {
    let exact: Vec<_> = wheel
        .placements
        .iter()
        .map(|p| p.longitude.degrees())
        .collect();
    let display = spread(&exact, MIN_GAP);
    writeln!(
        svg,
        r#"<g stroke="{}" stroke-width="{}">"#,
        theme.pointer,
        Number(theme.pointer_width)
    )?;
    for (&exact, &display) in exact.iter().zip(&display) {
        let (x1, y1) = layout.point(layout.band_inner, exact);
        let (cx, cy) = layout.point(layout.band_inner, display);
        let (x2, y2) = layout.point(layout.planet_glyph + 13.0, display);
        // Approach the glyph radially. A straight chord from a crowded
        // cluster can cross neighboring glyphs before reaching its target.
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
    svg.push_str("</g>\n");

    glyph_group(
        svg,
        "planets",
        theme.planet_glyph,
        theme.planet_scale,
        theme.planet_width,
    )?;
    for (placement, &longitude) in wheel.placements.iter().zip(&display) {
        glyph(
            svg,
            body_glyph(placement.body),
            body_fill(placement.body).map(|path| (path, theme.planet_glyph)),
            layout.point(layout.planet_glyph, longitude),
            theme.planet_scale,
        )?;
    }
    svg.push_str("</g>\n");

    writeln!(
        svg,
        r#"<g fill="{}" font-family="{}" font-size="{}" text-anchor="middle">"#,
        theme.label,
        theme.font_family,
        Number(theme.label_size)
    )?;
    for (placement, &longitude) in wheel.placements.iter().zip(&display) {
        let (x, y) = layout.point(layout.label, longitude);
        // Keep the label narrower than the 28 px minimum center spacing.
        writeln!(
            svg,
            r#"<text x="{}" y="{}" textLength="{}" lengthAdjust="spacingAndGlyphs">{:02}°{:02}′</text>"#,
            Number(x),
            Number(y + 3.0),
            Number(theme.label_length),
            placement.longitude.degree_in_sign(),
            placement.longitude.minute(),
        )?;
        if placement.retrograde {
            writeln!(
                svg,
                r#"<text x="{}" y="{}">R</text>"#,
                Number(x),
                Number(y + 14.0),
            )?;
        }
    }
    writeln!(svg, "</g>")
}

impl WheelLayout {
    fn point(&self, radius: f64, longitude: f64) -> (f64, f64) {
        point(CENTER, CENTER, radius, longitude - self.origin)
    }
}

fn circle(svg: &mut String, radius: f64, fill: &str) -> fmt::Result {
    writeln!(
        svg,
        r#"<circle cx="{0}" cy="{0}" r="{1}" fill="{fill}"/>"#,
        Number(CENTER),
        Number(radius)
    )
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
        options.theme = Some("neoregul".into());
        assert_eq!(render_with_options(EXAMPLE, &options).unwrap(), expected);
    }

    #[test]
    fn unknown_theme_lists_available_names() {
        let options = RenderOptions {
            theme: Some("missing".into()),
        };
        assert_eq!(
            render_with_options(EXAMPLE, &options).unwrap_err(),
            vec![Diagnostic::new(
                1,
                1,
                "unknown theme 'missing'; available themes: neoregul"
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
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 600" width="600" height="600">"#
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
            ("SSX", "#8E44AD", 30, 144.12, 390.0),
            ("QNX", "#8E44AD", 150, 455.88, 390.0),
            ("SQR", "#D62828", 90, 300.0, 480.0),
            ("OPP", "#D62828", 180, 480.0, 300.0),
            ("SXT", "#2E9E44", 60, 210.0, 455.88),
            ("TRI", "#2E9E44", 120, 390.0, 455.88),
        ] {
            let svg = render(&format!(
                "natal\nSUN 0\nMER 1\nLUN {angle}\nVEN {}\nSUN -{kind}- LUN",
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
    fn aspect_gaps_clear_the_logo_and_follow_the_first_body() {
        for (aspect, position) in [
            ("SUN -SQR- MER", "210 390"),
            ("SUN -QNX- VEN", "234.28 330.62"),
            ("SUN -OPP- LUN", "227.5 300"),
            ("LUN -OPP- SUN", "372.5 300"),
        ] {
            let svg = render(&format!("natal\nSUN 0\nMER 90\nVEN 150\nLUN 180\n{aspect}")).unwrap();
            assert!(aspect_elements(&svg).contains(&format!("translate({position})")));
        }
    }

    #[test]
    fn quincunx_uses_the_free_side_when_an_opposition_occupies_its_gap() {
        let svg =
            render("natal\nSUN 0\nVEN 150\nMER 25\nLUN 205\nSUN -QNX- VEN\nMER -OPP- LUN").unwrap();
        assert!(aspect_elements(&svg).contains("translate(341.6 359.38)"));
    }

    #[test]
    fn conjunction_is_one_dot_on_the_shorter_arc() {
        for (a, b, x, y) in [
            (88, 92, 300, 480),
            (359, 1, 120, 300),
            (1, 359, 120, 300),
            (268, 272, 300, 120),
        ] {
            let svg = render(&format!("natal\nSUN {a}\nMER {b}\nSUN -CNJ- MER")).unwrap();
            assert_eq!(
                aspect_elements(&svg),
                format!(
                    r##"<circle cx="{x}" cy="{y}" r="3.5" fill="#2E9E44"/>
"##
                )
            );
        }
    }

    #[test]
    fn aspects_follow_source_order_between_circle_and_logo_disc() {
        let svg = render("natal\nSUN 0\nMER 60\nLUN 180\nSUN -SXT- MER\nSUN -OPP- LUN").unwrap();
        let elements = aspect_elements(&svg);
        assert!(elements.find("#2E9E44").unwrap() < elements.find("#D62828").unwrap());
        assert!(svg.find(r#"r="180" fill="none""#).unwrap() < svg.find(elements).unwrap());
        assert!(svg.find(elements).unwrap() < svg.find(r#"r="62.5" fill="#).unwrap());
    }

    #[test]
    fn omitting_aspects_preserves_every_other_byte() {
        let mut chart = parse(EXAMPLE).unwrap();
        chart.aspects.clear();
        let reference = include_str!("../../../assets/example.svg");
        let (before, group) = reference.split_once("<g id=\"aspects\"").unwrap();
        let (_, after) = group.split_once("</g>\n").unwrap();
        assert_eq!(render_chart(&chart).unwrap(), format!("{before}{after}"));
    }

    #[test]
    fn rejects_invalid_models() {
        let mut chart = Chart::default();
        assert!(render_chart(&chart).is_err());
        chart.wheels.push(crate::Wheel::default());
        assert!(render_chart(&chart).is_ok());
        chart.wheels.push(chart.wheels[0].clone());
        assert!(render_chart(&chart).is_err());
        let mut chart = parse("natal\nSUN 0\nMAR 90\nSUN -90- MAR").unwrap();
        chart.wheels.push(crate::Wheel::default());
        assert!(render_chart(&chart).is_err());
        chart.wheels.pop();
        let wheel = &mut chart.wheels[0];
        wheel.placements.push(wheel.placements[0].clone());
        assert!(render_chart(&chart).is_err());
        chart.wheels[0].placements.pop();
        chart.aspects[0].from.wheel = 1;
        assert!(render_chart(&chart).is_err());
        chart.aspects[0].from.wheel = 0;
        chart.wheels[0].placements.pop();
        assert_eq!(render_chart(&chart).unwrap_err()[0].line, 4);
    }

    #[test]
    fn header_only_renders_the_empty_wheel() {
        let svg = render("natal").unwrap();
        assert_well_formed(&svg);
        assert_eq!(glyph_count(&svg, "signs"), 12);
        assert_eq!(glyph_count(&svg, "planets"), 0);
        assert_eq!(svg.matches("<line ").count(), 372);
        assert!(!svg.contains("<text "));
        assert!(!svg.contains("<title>"));
    }

    #[test]
    fn logo_disc_overlays_the_aspect_area_on_every_wheel() {
        for source in ["natal", EXAMPLE] {
            let svg = render(source).unwrap();
            let (wheel, centre) = svg
                .split_once(r#"<circle cx="300" cy="300" r="180" fill="none""#)
                .unwrap();
            assert!(!wheel.contains(r#"id="logo""#));
            assert!(centre.starts_with(r##" stroke="#D4870A""##));
            let (_, mark) = centre
                .split_once(r##"<circle cx="300" cy="300" r="62.5" fill="#FFF8E1"/>"##)
                .unwrap();
            assert_eq!(glyph_count(mark, "logo"), 2);
            assert!(mark.ends_with("</g>\n</svg>\n"));
        }
    }

    #[test]
    fn invalid_source_returns_all_parse_diagnostics() {
        let source = "natal\nOphiuchus 0\nMoon 361";
        let diagnostics = render(source).unwrap_err();
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics, parse(source).unwrap_err());
    }

    #[test]
    fn title_escapes_xml_metacharacters() {
        let svg = render_chart(&Chart {
            title: Some("<A & B> \"C's\"".into()),
            ..parse("natal").unwrap()
        })
        .unwrap();
        assert_well_formed(&svg);
        assert!(svg.contains("<title>&lt;A &amp; B&gt; &quot;C&apos;s&quot;</title>"));
        assert!(render("natal \"Parsed title\"")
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
        let svg = render("natal\nMoon 4:2 Pisces\nMercury 4:5 Pisces R").unwrap();
        assert_well_formed(&svg);
        assert!(svg.contains(">04°02′</text>"));
        assert!(svg.contains(">04°05′</text>"));
        assert_eq!(svg.matches(">R</text>").count(), 1);
    }
}
