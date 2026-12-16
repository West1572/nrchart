use super::{line, Number, Style, WheelLayout, CENTER};
use crate::{geometry::spread, Houses};
use std::fmt::{self, Write};

const NAMES: [&str; 12] = [
    "Asc", "II", "III", "IC", "V", "VI", "Dsc", "VIII", "IX", "MC", "XI", "XII",
];

const TICK_EXTENSION: f64 = 22.0;
const MARKER_OFFSET: f64 = 32.0;
// Leave room for the MC circle (7 px including stroke) and the label box.
const MARKER_TO_LABEL: f64 = 32.0;
const LABEL_RADIUS: f64 = WheelLayout::DEFAULT.band_outer + MARKER_OFFSET + MARKER_TO_LABEL;
// Half-diagonal of a 40 × 18 box for VIII and two raised digits at 13/9 px.
const LABEL_CLEARANCE: f64 = 22.0;
pub(super) const PADDING: f64 = LABEL_RADIUS + LABEL_CLEARANCE + 6.0 - CENTER;
// At the label radius an 8° gap gives a chord over 49 px.
const LABEL_GAP: f64 = 8.0;

pub(super) fn write_houses(
    svg: &mut String,
    houses: &Houses,
    layout: &WheelLayout,
    theme: &Style,
) -> fmt::Result {
    let cusps: [_; 12] = std::array::from_fn(|i| houses.cusp(i + 1).unwrap());
    let tick = layout.band_outer + TICK_EXTENSION;
    let marker = layout.band_outer + MARKER_OFFSET;
    let axis = theme.axis_stroke_width;
    let mc_radius = theme.mc_radius;
    writeln!(svg, r#"<g id="houses" fill="none">"#)?;
    for (i, cusp) in cusps.iter().enumerate() {
        // Each angle reaches the centre independently: opposite houses
        // need not be exactly 180 degrees apart.
        let (color, width, start, end) = match i + 1 {
            1 => (theme.axis_asc, axis, 0.0, marker),
            7 => (theme.axis_asc, axis, 0.0, tick),
            10 => (theme.axis_mc, axis, 0.0, marker - mc_radius),
            4 => (theme.axis_mc, axis, 0.0, tick),
            _ => (theme.cusp, theme.cusp_stroke_width, layout.aspect, tick),
        };
        let at = |r| layout.point(r, cusp.degrees());
        writeln!(svg, r#"<g stroke="{color}" stroke-width="{width}">"#)?;
        line(svg, at(start), at(end))?;
        if start == layout.aspect && theme.cusp_band != theme.cusp {
            writeln!(svg, r#"<g stroke="{}">"#, theme.cusp_band)?;
            line(svg, at(layout.band_inner), at(layout.band_outer))?;
            writeln!(svg, "</g>")?;
        }
        let (x, y) = at(marker);
        match i + 1 {
            1 => writeln!(
                svg,
                r#"<path d="M {} {} l {} {} v {} Z" stroke="none" fill="{color}"/>"#,
                Number(x - theme.arrow_tip_offset),
                Number(y),
                Number(theme.arrow_length),
                Number(-theme.arrow_half_height),
                Number(2.0 * theme.arrow_half_height)
            )?,
            10 => writeln!(
                svg,
                r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                Number(x),
                Number(y),
                Number(mc_radius)
            )?,
            _ => {}
        }
        writeln!(svg, "</g>")?;
    }
    writeln!(
        svg,
        r#"<g fill="{}" font-family="{}" font-size="{}" text-anchor="middle">"#,
        theme.house_label,
        theme.font_family,
        Number(theme.house_size)
    )?;
    let display = spread(&cusps.map(|c| c.degrees()), LABEL_GAP);
    for ((name, cusp), longitude) in NAMES.into_iter().zip(cusps).zip(display) {
        let (x, y) = layout.point(LABEL_RADIUS, longitude);
        writeln!(
            svg,
            r#"<text x="{}" y="{}">{name}<tspan font-size="{}" baseline-shift="5">{}</tspan></text>"#,
            Number(x),
            Number(y + 5.0),
            Number(theme.index_size),
            cusp.degree_in_sign()
        )?;
    }
    writeln!(svg, "</g>\n</g>")
}
