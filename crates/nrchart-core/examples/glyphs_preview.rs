//! Run with cargo run -p nrchart-core --example glyphs_preview.
//! Writes glyphs-preview.svg in the current directory.

use nrchart_core::glyphs::{body_fill, body_glyph, sign_glyph, ASPECT_PATHS};
use nrchart_core::{Body, Sign};
use std::fmt::Write as _;
use std::{fs, io};

fn main() -> io::Result<()> {
    fs::write("glyphs-preview.svg", preview())
}

fn preview() -> String {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="864" height="780" viewBox="0 0 864 780">
<rect width="864" height="780" fill="#FFF8E1"/>
<g font-family="sans-serif" font-size="13" fill="#2C2C2C">
<text x="24" y="28">Zodiac signs · 64 px</text>
<text x="24" y="234">Planets, lunar nodes and Lilith · 64 px</text>
<text x="24" y="534">Major and minor aspects · 64 px</text>
<text x="24" y="652">All glyphs · 25 px</text>
<text x="24" y="720">All glyphs · 16 px</text>
"##,
    );
    let signs = Sign::ALL.map(|sign| (sign.name(), sign_glyph(sign), None));
    let bodies = Body::ALL.map(|body| (body.name(), body_glyph(body), body_fill(body)));

    let names = [
        "Conjunction",
        "Semi-sextile",
        "Sextile",
        "Square",
        "Trine",
        "Quincunx",
        "Opposition",
    ];
    let mut names = names.into_iter();
    let aspects = ASPECT_PATHS.map(|path| (names.next().unwrap(), path, None));

    for (glyphs, top, columns) in [
        (&signs[..], 38, 6),
        (&bodies[..], 244, 6),
        (&aspects[..], 544, 7),
    ] {
        for (index, &(name, path, fill)) in glyphs.iter().enumerate() {
            let x = 432 * (2 * (index % columns) + 1) / columns - 32;
            let y = top + index / columns * 90;
            write_glyph(&mut svg, x, y, 64, path, fill);
            writeln!(
                svg,
                r#"<text x="{}" y="{}" text-anchor="middle">{name}</text>"#,
                x + 32,
                y + 80
            )
            .unwrap();
        }
    }

    for (index, (_, path, fill)) in signs.into_iter().chain(bodies).chain(aspects).enumerate() {
        let x = 18 + index * 26;
        write_glyph(&mut svg, x, 665, 25, path, fill);
        write_glyph(&mut svg, x + 4, 733, 16, path, fill);
    }
    svg.push_str("</g>\n</svg>\n");
    svg
}

#[test]
fn preview_includes_new_glyphs_at_each_size() {
    use nrchart_core::glyphs::{LILITH_FILL_PATH, LILITH_PATH, NORTH_NODE_PATH, SOUTH_NODE_PATH};
    let svg = preview();
    for path in [
        NORTH_NODE_PATH,
        SOUTH_NODE_PATH,
        LILITH_PATH,
        LILITH_FILL_PATH,
    ]
    .into_iter()
    .chain(ASPECT_PATHS)
    {
        assert_eq!(svg.matches(path).count(), 3, "{path}");
    }
}

fn write_glyph(svg: &mut String, x: usize, y: usize, size: usize, path: &str, fill: Option<&str>) {
    writeln!(
        svg,
        r##"<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 100 100">"##
    )
    .unwrap();
    if let Some(solid) = fill {
        writeln!(svg, r##"<path d="{solid}" fill="#3B1F6B" stroke="none"/>"##).unwrap();
    }
    writeln!(svg, r##"<path d="{path}" fill="none" stroke="#3B1F6B" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##
    )
    .unwrap();
}
