//! Wheel geometry and collision spreading in SVG coordinates.

/// Layer radii in SVG units, from the outside of the wheel inward.
pub struct WheelLayout {
    /// Longitude at nine o'clock (Aries by default, or the resolved Ascendant).
    pub origin: f64,
    /// Outer edge of the zodiac band.
    pub band_outer: f64,
    /// Inner edge of the band and start of the degree scale.
    pub band_inner: f64,
    /// Planet glyph centres.
    pub planet_glyph: f64,
    /// Position label centres.
    pub label: f64,
    /// Circle for aspect endpoints at exact longitudes.
    pub aspect: f64,
}

impl WheelLayout {
    /// Layout for the 600 × 600 view box.
    pub const DEFAULT: Self = Self {
        origin: 0.0,
        band_outer: 292.0,
        band_inner: 254.0,
        planet_glyph: 225.0,
        label: 200.0,
        // Allow 14 px for a retrograde marker and 6 px of clearance.
        aspect: 180.0,
    };
}

/// Inward tick length at a 1° division.
pub const TICK_LENGTH_1_DEG: f64 = 6.0;
/// Inward tick length at a 5° division.
pub const TICK_LENGTH_5_DEG: f64 = 10.0;
/// Inward tick length at a 10° division.
pub const TICK_LENGTH_10_DEG: f64 = 14.0;
/// Default angular gap in degrees. At 8°, adjacent centers are about 31 px
/// apart on the glyph ring and 28 px apart on the label ring, even in a
/// ten-body cluster. The 25 px radial separation gives labels their own row.
pub const MIN_GAP: f64 = 8.0;

/// Returns a point on the wheel for a longitude in degrees.
/// Zero is at the left, and increasing longitude moves counterclockwise.
pub fn point(cx: f64, cy: f64, radius: f64, longitude: f64) -> (f64, f64) {
    let (sin, cos) = sin_cos_degrees(longitude);
    (cx - radius * cos, cy + radius * sin)
}

fn sin_cos_degrees(longitude: f64) -> (f64, f64) {
    let angle = normalize(longitude);
    let quadrant = (angle / 90.0) as u32;
    let degrees = angle - f64::from(quadrant) * 90.0;
    let reflected = degrees > 45.0;
    let radians = if reflected { 90.0 - degrees } else { degrees } * (std::f64::consts::PI / 180.0);
    let x2 = radians * radians;

    // Taylor polynomials through x^13 and x^14. On [0, π/4] the
    // first omitted terms bound the errors by 3e-14 and 2e-15, respectively.
    let sin = radians
        * (1.0
            - x2 * (1.0 / 6.0
                - x2 * (1.0 / 120.0
                    - x2 * (1.0 / 5040.0
                        - x2 * (1.0 / 362880.0 - x2 * (1.0 / 39916800.0 - x2 / 6227020800.0))))));
    let cos = 1.0
        - x2 * (1.0 / 2.0
            - x2 * (1.0 / 24.0
                - x2 * (1.0 / 720.0
                    - x2 * (1.0 / 40320.0
                        - x2 * (1.0 / 3628800.0
                            - x2 * (1.0 / 479001600.0 - x2 / 87178291200.0))))));

    let (sin, cos) = if reflected { (cos, sin) } else { (sin, cos) };
    match quadrant {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

struct Cluster {
    first: usize,
    len: usize,
    mean: f64,
}

impl Cluster {
    fn half_width(&self, gap: f64) -> f64 {
        (self.len - 1) as f64 * gap / 2.0
    }

    fn overlaps(&self, next: &Self, next_offset: f64, gap: f64) -> bool {
        // Ignore roundoff at touching boundaries so spreading is stable on repeat.
        let separation = next.mean + next_offset - self.mean;
        let required = self.half_width(gap) + gap + next.half_width(gap);
        separation + 1e-12 < required
    }

    fn merge(&mut self, next: Self, next_offset: f64) {
        let combined_len = self.len + next.len;
        self.mean +=
            (next.mean + next_offset - self.mean) * (next.len as f64 / combined_len as f64);
        self.len = combined_len;
    }
}

fn normalize(longitude: f64) -> f64 {
    let wrapped = longitude.rem_euclid(360.0);
    // Rounding can produce 360 for tiny negative inputs. Canonicalize signed zero too.
    if wrapped == 360.0 || wrapped == 0.0 {
        0.0
    } else {
        wrapped
    }
}

/// Spreads glyphs around the wheel and returns their display longitudes in
/// input index order, in `[0, 360)`. Equal longitudes follow input index order
/// around the wheel.
///
/// Longitudes must be finite and are expected in `[0, 360)`. Finite values
/// outside that range are normalized defensively. The requested gap is
/// nonnegative and capped at an even division of the circle.
pub fn spread(longitudes: &[f64], min_gap: f64) -> Vec<f64> {
    spread_by(longitudes, min_gap, |a, b| {
        normalize(longitudes[a]).total_cmp(&normalize(longitudes[b]))
    })
}

pub(crate) fn spread_by(
    longitudes: &[f64],
    min_gap: f64,
    compare: impl Fn(usize, usize) -> std::cmp::Ordering,
) -> Vec<f64> {
    let n = longitudes.len();
    let mut display: Vec<_> = longitudes.iter().copied().map(normalize).collect();
    if n < 2 {
        return display;
    }

    let gap = min_gap.min(360.0 / n as f64);
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by(|&a, &b| compare(a, b));

    let mut clusters: Vec<_> = order
        .iter()
        .enumerate()
        .map(|(first, &index)| Cluster {
            first,
            len: 1,
            mean: display[index],
        })
        .collect();

    // Overlapping neighbors must touch in the minimum-displacement layout.
    // Pool them and center the combined run on its members' mean. At the
    // seam, lift the first cluster by one turn before pooling it with the last.
    while clusters.len() > 1 {
        if let Some(i) = clusters
            .windows(2)
            .position(|pair| pair[0].overlaps(&pair[1], 0.0, gap))
        {
            let next = clusters.remove(i + 1);
            clusters[i].merge(next, 0.0);
        } else if clusters.last().unwrap().overlaps(&clusters[0], 360.0, gap) {
            let first = clusters.remove(0);
            clusters.last_mut().unwrap().merge(first, 360.0);
        } else {
            break;
        }
    }

    for cluster in clusters {
        let start = cluster.mean - cluster.half_width(gap);
        for offset in 0..cluster.len {
            let index = order[(cluster.first + offset) % n];
            display[index] = normalize(start + offset as f64 * gap);
        }
    }
    display
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-9;

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= EPSILON,
            "{actual} != {expected}"
        );
    }

    fn assert_longitudes(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len());
        for (&actual, &expected) in actual.iter().zip(expected) {
            let delta = (actual - expected).abs();
            assert!(
                delta.min(360.0 - delta) <= EPSILON,
                "{actual} != {expected}"
            );
        }
    }

    fn assert_layout(input: &[f64], output: &[f64], requested_gap: f64) {
        assert_eq!(input.len(), output.len());
        assert!(output.iter().all(|angle| (0.0..360.0).contains(angle)));

        let mut order: Vec<_> = (0..input.len()).collect();
        order.sort_by(|&a, &b| input[a].total_cmp(&input[b]).then(a.cmp(&b)));
        let gap = requested_gap.min(360.0 / input.len() as f64);
        let mut total = 0.0;
        for (&a, &b) in order.iter().zip(order.iter().cycle().skip(1)) {
            let distance = (output[b] - output[a]).rem_euclid(360.0);
            assert!(distance + EPSILON >= gap, "{distance} < {gap}");
            total += distance;
        }
        // Exactly one turn in input order rules out a permutation of the glyphs.
        assert_close(total, 360.0);
    }

    #[test]
    fn point_uses_svg_cardinal_directions() {
        for (longitude, expected) in [
            (0.0, (25.0, 50.0)),
            (90.0, (35.0, 60.0)),
            (180.0, (45.0, 50.0)),
            (270.0, (35.0, 40.0)),
        ] {
            let (x, y) = point(35.0, 50.0, 10.0, longitude);
            assert_close(x, expected.0);
            assert_close(y, expected.1);
        }
    }

    #[test]
    fn polynomial_matches_standard_trig_across_octants() {
        for sample in -72_000..=72_000 {
            let degrees = f64::from(sample) / 100.0;
            let (sin, cos) = sin_cos_degrees(degrees);
            let (expected_sin, expected_cos) = degrees.to_radians().sin_cos();
            assert!((sin - expected_sin).abs() < 1e-12, "sine at {degrees}°");
            assert!((cos - expected_cos).abs() < 1e-12, "cosine at {degrees}°");
        }
    }

    #[test]
    fn empty_single_and_unnormalized_inputs() {
        assert!(spread(&[], MIN_GAP).is_empty());
        assert_eq!(spread(&[121.5], MIN_GAP), [121.5]);
        assert_eq!(spread(&[-1.0], MIN_GAP), [359.0]);
        assert_eq!(spread(&[-f64::EPSILON], MIN_GAP), [0.0]);
        assert_eq!(spread(&[720.0], MIN_GAP), [0.0]);
    }

    #[test]
    fn separates_close_bodies_and_leaves_isolated_bodies_unchanged() {
        let input = [51.0, 180.0, 50.0];
        let output = spread(&input, MIN_GAP);
        assert_longitudes(&output, &[54.5, 180.0, 46.5]);
        assert_layout(&input, &output, MIN_GAP);
    }

    #[test]
    fn merges_overlaps_created_when_spreading_across_zero() {
        let pair = [1.0, 359.0];
        assert_longitudes(&spread(&pair, MIN_GAP), &[4.0, 356.0]);

        let input = [9.0, 1.0, 359.0, 90.0];
        let output = spread(&input, MIN_GAP);
        assert_longitudes(&output, &[11.0, 3.0, 355.0, 90.0]);
        assert_layout(&input, &output, MIN_GAP);
    }

    #[test]
    fn ten_coincident_bodies_spread_in_input_order() {
        let input = [5.0; 10];
        let output = spread(&input, MIN_GAP);
        assert_longitudes(
            &output,
            &[329.0, 337.0, 345.0, 353.0, 1.0, 9.0, 17.0, 25.0, 33.0, 41.0],
        );
        assert_layout(&input, &output, MIN_GAP);
    }

    #[test]
    fn caps_impossible_gap_at_even_spacing() {
        let input = [12.0, 13.0, 64.0, 48.0, 180.0, 357.0, 5.0];
        let output = spread(&input, 60.0);
        assert_layout(&input, &output, 60.0);
        assert_eq!(output, spread(&output, 60.0));
    }

    #[test]
    fn deterministic_samples_preserve_spacing_order_and_positions_on_repeat() {
        let mut seed = 42_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 8
        };

        for sample in 0..600 {
            let n = 2 + sample % 9;
            let gap = match sample % 4 {
                0 => MIN_GAP,
                1 => 1.0 + f64::from(next() % 100),
                2 => 360.0 / n as f64,
                _ => 120.0,
            };
            let span = if sample % 2 == 0 { 20.0 } else { 360.0 };
            let origin = 350.0 + f64::from(next() % 20);
            let input: Vec<_> = (0..n)
                .map(|_| normalize(origin + span * f64::from(next() % 500) / 500.0))
                .collect();

            let output = spread(&input, gap);
            assert_layout(&input, &output, gap);
            assert_eq!(output, spread(&output, gap));
        }
    }
}
