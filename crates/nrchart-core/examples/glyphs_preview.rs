//! Run with cargo run -p nrchart-core --example glyphs_preview.
//! Writes glyphs-preview.svg in the current directory.

use nrchart_core::glyphs::{
    body_glyph, sign_glyph, ASPECT_PATHS, LILITH_PATH, NORTH_NODE_PATH, SOUTH_NODE_PATH,
};
use nrchart_core::{Body, Sign};
use std::fmt::Write as _;
use std::{fs, io};

fn main() -> io::Result<()> {
    fs::write("glyphs-preview.svg", preview())
}

fn preview() -> String {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="816" height="780" viewBox="0 0 816 780">
<rect width="816" height="780" fill="#FFF8E1"/>
<g font-family="sans-serif" font-size="13" fill="#2C2C2C">
<text x="24" y="28">Zodiac signs · 64 px</text>
<text x="24" y="234">Planets, lunar nodes and Lilith · 64 px</text>
<text x="24" y="534">Major aspects · 64 px</text>
<text x="24" y="652">All glyphs · 25 px</text>
<text x="24" y="720">All glyphs · 16 px</text>
"##,
    );
    let signs = Sign::ALL.map(|sign| (sign.name(), sign_glyph(sign)));
    let bodies = Body::ALL.map(|body| (body.name(), body_glyph(body)));

    let points = [
        ("North Node", NORTH_NODE_PATH),
        ("South Node", SOUTH_NODE_PATH),
        ("Lilith", LILITH_PATH),
    ];
    let aspects = [
        ("Conjunction", ASPECT_PATHS[0]),
        ("Sextile", ASPECT_PATHS[1]),
        ("Square", ASPECT_PATHS[2]),
        ("Trine", ASPECT_PATHS[3]),
        ("Opposition", ASPECT_PATHS[4]),
    ];

    for (glyphs, top) in [
        (&signs[..], 38),
        (&bodies[..], 244),
        (&points[..], 424),
        (&aspects[..], 544),
    ] {
        for (index, &(name, path)) in glyphs.iter().enumerate() {
            let x = 56 + index % 6 * 128;
            let y = top + index / 6 * 90;
            write_glyph(&mut svg, x, y, 64, path);
            writeln!(
                svg,
                r#"<text x="{}" y="{}" text-anchor="middle">{name}</text>"#,
                x + 32,
                y + 80
            )
            .unwrap();
        }
    }

    for (index, (_, path)) in signs
        .into_iter()
        .chain(bodies)
        .chain(points)
        .chain(aspects)
        .enumerate()
    {
        let x = 18 + index * 26;
        write_glyph(&mut svg, x, 665, 25, path);
        write_glyph(&mut svg, x + 4, 733, 16, path);
    }
    svg.push_str("</g>\n</svg>\n");
    svg
}

#[test]
fn preview_includes_new_glyphs_at_each_size() {
    let svg = preview();
    for path in [NORTH_NODE_PATH, SOUTH_NODE_PATH, LILITH_PATH]
        .into_iter()
        .chain(ASPECT_PATHS)
    {
        assert_eq!(svg.matches(path).count(), 3, "{path}");
    }
}

fn write_glyph(svg: &mut String, x: usize, y: usize, size: usize, path: &str) {
    writeln!(
        svg,
        r##"<svg x="{x}" y="{y}" width="{size}" height="{size}" viewBox="0 0 100 100">
<path d="{path}" fill="none" stroke="#3B1F6B" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/>
</svg>"##
    )
    .unwrap();
}
