//! Original zodiac, body and aspect glyphs on a shared 100 × 100 view box.
//!
//! Except for body fills, draw with no fill, round caps and joins, and a stroke width of 7 units.

use crate::{Body, Sign};

/// Zodiac signs in increasing ecliptic longitude from Aries.
pub(crate) const SIGN_PATHS: [&str; 12] = [
    // Aries
    "M 50 86 C 50 63 47 15 28 15 C 13 15 9 31 16 43 M 50 86 C 50 63 53 15 72 15 C 87 15 91 31 84 43",
    // Taurus
    "M 50 36 A 25 25 0 1 1 50 86 A 25 25 0 1 1 50 36 Z M 50 36 C 29 36 31 14 13 14 M 50 36 C 71 36 69 14 87 14",
    // Gemini
    "M 15 14 Q 50 28 85 14 M 15 86 Q 50 72 85 86 M 34 20 L 34 80 M 66 20 L 66 80",
    // Cancer
    "M 37 35 A 12 12 0 1 1 13 35 A 12 12 0 1 1 37 35 Z M 18 25 C 37 10 66 10 85 25 M 63 65 A 12 12 0 1 1 87 65 A 12 12 0 1 1 63 65 Z M 82 75 C 63 90 34 90 15 75",
    // Leo
    "M 40 60 A 13 13 0 1 1 14 60 A 13 13 0 1 1 40 60 Z M 39 64 C 44 52 33 43 33 30 C 33 8 68 7 68 29 C 68 46 53 61 53 75 C 53 89 73 91 86 76",
    // Virgo
    "M 12 22 Q 24 22 24 35 L 24 72 M 24 37 C 24 20 47 17 47 34 L 47 72 M 47 37 C 47 20 70 17 70 34 L 70 66 Q 70 85 86 86 M 61 84 C 77 77 87 66 87 54 C 87 43 76 41 70 51",
    // Libra
    "M 13 59 L 36 59 C 19 43 31 23 50 23 C 69 23 81 43 64 59 L 87 59 M 13 77 L 87 77",
    // Scorpio
    "M 12 22 Q 24 22 24 35 L 24 72 M 24 37 C 24 20 47 17 47 34 L 47 72 M 47 37 C 47 20 70 17 70 34 L 70 69 Q 70 83 87 83 M 80 76 L 87 83 L 80 90",
    // Sagittarius
    "M 15 85 L 84 16 M 55 16 L 84 16 L 84 45 M 27 48 L 52 73",
    // Capricorn
    "M 12 27 Q 26 18 30 35 L 38 61 L 48 30 C 54 12 70 18 65 34 C 61 47 53 58 54 71 C 55 88 82 89 87 72 C 92 55 69 48 62 62 Q 54 77 40 82",
    // Aquarius
    "M 12 41 L 28 28 L 37 41 L 53 28 L 62 41 L 78 28 L 88 41 M 12 72 L 28 59 L 37 72 L 53 59 L 62 72 L 78 59 L 88 72",
    // Pisces
    "M 18 14 Q 59 50 18 86 M 82 14 Q 41 50 82 86 M 15 50 L 85 50",
];

/// Sun, Moon, Mercury, Venus, Mars, Jupiter, Saturn, Uranus, Neptune and Pluto.
pub(crate) const BODY_PATHS: [&str; 10] = [
    // Sun
    "M 86 50 A 36 36 0 1 1 14 50 A 36 36 0 1 1 86 50 Z M 49 50 L 51 50",
    // Moon
    "M 61 14 A 37 37 0 1 0 83 75 A 35 35 0 0 1 61 14 Z",
    // Mercury
    "M 30 13 Q 50 33 70 13 M 50 24 A 19 19 0 1 1 50 62 A 19 19 0 1 1 50 24 Z M 50 62 L 50 87 M 36 74 L 64 74",
    // Venus
    "M 50 14 A 23 23 0 1 1 50 60 A 23 23 0 1 1 50 14 Z M 50 60 L 50 86 M 34 73 L 66 73",
    // Mars
    "M 61 61 A 24 24 0 1 1 13 61 A 24 24 0 1 1 61 61 Z M 54 44 L 84 14 M 59 14 L 84 14 L 84 39",
    // Jupiter
    "M 21 29 C 21 14 46 10 49 26 C 52 43 34 53 21 61 L 82 61 M 64 18 L 64 86",
    // Saturn
    "M 34 14 L 34 68 M 18 30 L 51 30 M 34 61 C 45 38 72 38 69 58 C 67 72 53 85 66 87 Q 75 88 82 79",
    // Uranus
    "M 18 19 L 18 59 M 82 19 L 82 59 M 18 39 L 82 39 M 50 14 L 50 64 M 50 64 A 11 11 0 1 1 50 86 A 11 11 0 1 1 50 64 Z",
    // Neptune
    "M 23 18 L 23 33 C 23 62 77 62 77 33 L 77 18 M 15 26 L 23 18 L 31 26 M 69 26 L 77 18 L 85 26 M 50 13 L 50 87 M 42 21 L 50 13 L 58 21 M 33 72 L 67 72",
    // Pluto
    "M 50 13 A 12 12 0 1 1 50 37 A 12 12 0 1 1 50 13 Z M 25 28 C 25 63 75 63 75 28 M 50 54 L 50 87 M 34 72 L 66 72",
];

/// North lunar node, with a circle at each foot of the arch.
pub const NORTH_NODE_PATH: &str = "M 36 73 C 9 44 24 16 50 16 C 76 16 91 44 64 73 M 36 73 A 11 11 0 1 1 14 73 A 11 11 0 1 1 36 73 Z M 64 73 A 11 11 0 1 1 86 73 A 11 11 0 1 1 64 73 Z";

/// South lunar node, the vertical reflection of the North Node.
pub const SOUTH_NODE_PATH: &str = "M 36 27 C 9 56 24 84 50 84 C 76 84 91 56 64 27 M 36 27 A 11 11 0 1 1 14 27 A 11 11 0 1 1 36 27 Z M 64 27 A 11 11 0 1 1 86 27 A 11 11 0 1 1 64 27 Z";

/// Stroked cross beneath Black Moon Lilith's solid crescent.
pub const LILITH_PATH: &str = "M 50 56 L 50 89 M 34 74 L 66 74";

/// Paint in the glyph colour without a stroke.
pub const LILITH_FILL_PATH: &str = "M 30 12 C 84 0 84 72 30 58 C 55 54 55 16 30 12 Z";

/// Aspect paths in increasing angle order (CNJ, SSX, SXT, SQR, TRI, QNX, OPP).
pub const ASPECT_PATHS: [&str; 7] = [
    // Conjunction
    "M 58 64 A 22 22 0 1 1 14 64 A 22 22 0 1 1 58 64 Z M 52 48 L 86 14",
    // Semi-sextile
    "M 13 74 L 87 74 M 20 22 L 50 74 L 80 22",
    // Sextile
    "M 13 50 L 87 50 M 31 17 L 69 83 M 31 83 L 69 17",
    // Square
    "M 18 18 L 82 18 L 82 82 L 18 82 Z",
    // Trine
    "M 50 16 L 88 82 L 12 82 Z",
    // Quincunx
    "M 13 26 L 87 26 M 20 78 L 50 26 L 80 78",
    // Opposition
    "M 44 71 A 15 15 0 1 1 14 71 A 15 15 0 1 1 44 71 Z M 40 60 L 60 40 M 56 29 A 15 15 0 1 1 86 29 A 15 15 0 1 1 56 29 Z",
];

/// Returns the SVG path data for a zodiac sign.
pub fn sign_glyph(sign: Sign) -> &'static str {
    SIGN_PATHS[sign.index()]
}

/// Optional solid layer beneath the stroked [body_glyph].
pub fn body_fill(body: Body) -> Option<&'static str> {
    (body == Body::Lilith).then_some(LILITH_FILL_PATH)
}

/// Returns the stroked path for a celestial body. See also [body_fill].
pub fn body_glyph(body: Body) -> &'static str {
    match body {
        Body::NorthNode => NORTH_NODE_PATH,
        Body::SouthNode => SOUTH_NODE_PATH,
        Body::Lilith => LILITH_PATH,
        _ => BODY_PATHS[body as usize],
    }
}

#[cfg(test)]
mod tests {
    use super::{
        body_glyph, sign_glyph, Body, Sign, ASPECT_PATHS, BODY_PATHS, LILITH_PATH, NORTH_NODE_PATH,
        SIGN_PATHS, SOUTH_NODE_PATH,
    };

    #[test]
    fn typed_lookups_match_canonical_path_order() {
        for (index, sign) in Sign::ALL.into_iter().enumerate() {
            assert_eq!(sign_glyph(sign), SIGN_PATHS[index], "{sign}");
        }
        let paths = BODY_PATHS
            .into_iter()
            .chain([NORTH_NODE_PATH, SOUTH_NODE_PATH, LILITH_PATH]);
        assert!(Body::ALL.into_iter().map(body_glyph).eq(paths));
    }

    #[test]
    fn all_glyphs_have_valid_path_data() {
        for path in SIGN_PATHS
            .into_iter()
            .chain(BODY_PATHS)
            .chain([NORTH_NODE_PATH, SOUTH_NODE_PATH, LILITH_PATH])
            .chain(Body::ALL.into_iter().filter_map(super::body_fill))
            .chain(ASPECT_PATHS)
        {
            // The authored paths separate every command and number with whitespace.
            let mut tokens = path.split_ascii_whitespace();
            assert!(matches!(tokens.clone().next(), Some("M" | "m")), "{path}");

            while let Some(command) = tokens.next() {
                let count = match command {
                    "M" | "L" => 2,
                    "Q" => 4,
                    "C" => 6,
                    "A" => 7,
                    "Z" => 0,
                    _ => panic!("Unexpected command {command} in {path}"),
                };

                for index in 0..count {
                    let token = tokens.next().unwrap_or_else(|| {
                        panic!("Missing argument {} for {command} in {path}", index + 1)
                    });
                    let (integer, fraction) = token.split_once('.').unwrap_or((token, ""));
                    assert!(
                        !integer.is_empty()
                            && integer.bytes().all(|byte| byte.is_ascii_digit())
                            && fraction.len() <= 2
                            && fraction.bytes().all(|byte| byte.is_ascii_digit())
                            && (!token.contains('.') || !fraction.is_empty()),
                        "Invalid number {token} in {path}"
                    );
                    assert!(
                        token.parse::<f64>().unwrap() <= 100.0,
                        "Out of bounds in {path}"
                    );
                    if command == "A" && matches!(index, 3 | 4) {
                        assert!(matches!(token, "0" | "1"), "Invalid arc flag in {path}");
                    }
                }
            }
        }
    }
}
