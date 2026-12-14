//! Run with cargo run -p nrchart-core --example glyphs_preview.
//! Writes glyphs-preview.svg in the current directory.

use nrchart_core::glyphs::{body_glyph, sign_glyph};
use nrchart_core::{Body, Sign};
use std::fmt::Write as _;
use std::{fs, io};

fn main() -> io::Result<()> {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="816" height="510" viewBox="0 0 816 510">
<rect width="816" height="510" fill="#FFF8E1"/>
<g font-family="sans-serif" font-size="13" fill="#2C2C2C">
<text x="24" y="28">Zodiac signs · 64 px</text>
<text x="24" y="234">Planets · 64 px</text>
<text x="24" y="448">Signs and planets · 16 px</text>
"##,
    );
    let signs = Sign::ALL.map(|sign| (sign.name(), sign_glyph(sign)));
    let bodies = Body::ALL.map(|body| (body.name(), body_glyph(body)));

    for (glyphs, top) in [(&signs[..], 38), (&bodies[..], 244)] {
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

    for (index, (_, path)) in signs.into_iter().chain(bodies).enumerate() {
        let group_gap = if index < Sign::ALL.len() { 0 } else { 22 };
        write_glyph(&mut svg, 24 + index * 34 + group_gap, 465, 16, path);
    }
    svg.push_str("</g>\n</svg>\n");
    fs::write("glyphs-preview.svg", svg)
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
