use super::{line, Number, Theme};
use crate::layout::{AxisMarker, HouseLayout, Stroke};
use std::fmt::{self, Write};

pub(super) fn write_houses(
    svg: &mut String,
    houses: &HouseLayout,
    theme: &Theme,
    suffix: &str,
    accent: Option<&str>,
    single_dense: bool,
) -> fmt::Result {
    writeln!(svg, r#"<g id="houses{suffix}" fill="none">"#)?;

    for item in &houses.lines {
        let color = accent.unwrap_or(match item.stroke {
            Stroke::Asc => theme.axis_asc,
            Stroke::Mc => theme.axis_mc,
            Stroke::Cusp(_) => theme.cusp,
        });
        let width = match item.stroke {
            Stroke::Asc | Stroke::Mc => theme.axis_stroke_width,
            Stroke::Cusp(_) => theme.cusp_stroke_width,
        };
        writeln!(svg, r#"<g stroke="{color}" stroke-width="{width}">"#)?;

        let dash = matches!(item.stroke, Stroke::Mc)
            .then_some(theme.mc_dash)
            .flatten();
        if let Some(pattern) = dash {
            writeln!(svg, r#"<g stroke-dasharray="{pattern}">"#)?;
        }
        line(svg, item.segment.0, item.segment.1)?;
        if let Some((from, to)) = item.extension {
            line(svg, from, to)?;
        }
        if dash.is_some() {
            writeln!(svg, "</g>")?;
        }
        if let Stroke::Cusp((from, to)) = item.stroke {
            if from != to && theme.cusp_band != theme.cusp {
                writeln!(svg, r#"<g stroke="{}">"#, theme.cusp_band)?;

                line(svg, from, to)?;
                writeln!(svg, "</g>")?;
            }
        }
        match item.marker {
            Some(AxisMarker::Arrow {
                tip: (x, y),
                base: ((x1, y1), (x2, y2)),
            }) => writeln!(
                svg,
                r#"<path d="M {} {} L {} {} L {} {} Z" stroke="none" fill="{color}"/>"#,
                Number(x),
                Number(y),
                Number(x1),
                Number(y1),
                Number(x2),
                Number(y2)
            )?,
            Some(AxisMarker::Circle {
                center: (x, y),
                radius,
            }) => writeln!(
                svg,
                r#"<circle cx="{}" cy="{}" r="{}"/>"#,
                Number(x),
                Number(y),
                Number(radius)
            )?,
            _ => {}
        }
        writeln!(svg, "</g>")?;
    }
    writeln!(
        svg,
        r#"<g fill="{}" font-family="{}" font-size="{}" text-anchor="middle">"#,
        accent.unwrap_or(theme.house_label),
        theme.font_family,
        Number(theme.house_size)
    )?;

    for label in &houses.labels {
        let (x, y) = label.position;
        let name = label.name;
        let color = accent.unwrap_or(theme.house_label);
        if let Some((from, to)) = label.leader {
            writeln!(
                svg,
                r#"<g stroke="{color}" stroke-width="0.6" fill="none">"#
            )?;
            line(svg, from, to)?;
            writeln!(svg, "</g>")?;
        }
        write!(svg, r#"<text x="{}" y="{}""#, Number(x), Number(y))?;
        if single_dense || (accent.is_some() && label.axis) {
            write!(svg, r#" textLength="28" lengthAdjust="spacingAndGlyphs""#)?;
        }
        write!(svg, ">{name}")?;
        if let Some(degree) = label.degree {
            write!(
                svg,
                r#"<tspan font-size="{}" baseline-shift="5">{degree}</tspan>"#,
                Number(theme.index_size)
            )?;
        }
        writeln!(svg, "</text>")?;
    }
    writeln!(svg, "</g>\n</g>")
}
