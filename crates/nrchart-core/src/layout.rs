//! Unrounded chart geometry in viewBox coordinates.
use crate::geometry::{
    point, spread_by, WheelLayout, MIN_GAP, TICK_LENGTH_10_DEG, TICK_LENGTH_1_DEG,
    TICK_LENGTH_5_DEG,
};

use crate::{theme::Style, AspectKind, BodyRef, Chart, Placement, Sign};

mod houses;
pub(crate) use houses::{AxisMarker, HouseLayout, Stroke};

const CENTER: f64 = 300.0;
pub(crate) type Point = (f64, f64);
type Segment = (Point, Point);

pub(crate) struct Layout<'a> {
    pub title: Option<&'a str>,
    pub canvas: Point,
    pub view_box: (Point, Point),
    pub center: Point,
    pub wheel: WheelLayout,
    pub sectors: [Sector; 12],
    pub ticks: Vec<Segment>,
    pub houses: Option<HouseLayout>,
    pub rings: Vec<Ring<'a>>,
    pub aspects: Option<Vec<AspectLayout>>,
    pub mask_size: f64,
}

pub(crate) struct Sector {
    pub sign: Sign,
    pub divider: Segment,
    pub end: Point,
    pub glyph: Point,
}

pub(crate) struct Ring<'a> {
    pub glyph_radius: f64,
    pub label_radius: f64,
    pub bodies: Vec<BodyLayout<'a>>,
}

pub(crate) struct BodyLayout<'a> {
    pub placement: &'a Placement,
    pub exact: Point,
    pub control: Point,
    pub pointer_end: Point,
    pub glyph: Point,
    pub label: Option<Point>,
    pub retrograde: Option<Point>,
}

#[derive(Clone, Copy)]
pub(crate) enum AspectLayout {
    Conjunction(Point),
    Chord {
        kind: AspectKind,
        from: Point,
        to: Point,
        glyph: Point,
    },
}

pub(crate) fn layout<'a>(chart: &'a Chart, theme: &Style) -> Layout<'a> {
    let data = chart.wheels.first();
    let wheel = WheelLayout {
        origin: match chart.settings.orient {
            Some(crate::Orientation::Asc(index)) => chart
                .wheels
                .get(index)
                .and_then(|w| w.asc.as_ref())
                .map_or(0.0, |asc| asc.longitude.degrees()),
            _ => 0.0,
        },
        ..WheelLayout::DEFAULT
    };
    let houses =
        data.and_then(|w| houses::layout(w, &w.effective_display(&chart.settings), &wheel, theme));
    let padding = houses.as_ref().map_or(0.0, HouseLayout::padding);

    let size = 2.0 * (CENTER + padding);
    let center = (CENTER, CENTER);
    let sign_radius = (wheel.band_outer + wheel.band_inner) / 2.0;
    let sectors = Sign::ALL.map(|sign| {
        let start = sign.start_longitude();
        Sector {
            sign,
            divider: (
                wheel.point(wheel.band_outer, start),
                wheel.point(wheel.band_inner, start),
            ),
            end: wheel.point(wheel.band_outer, start + 30.0),
            glyph: wheel.point(sign_radius, start + 15.0),
        }
    });
    let ticks = (0..360)
        .map(|degree| {
            let length = match degree {
                degree if degree % 10 == 0 => TICK_LENGTH_10_DEG,
                degree if degree % 5 == 0 => TICK_LENGTH_5_DEG,
                _ => TICK_LENGTH_1_DEG,
            };
            let longitude = f64::from(degree);

            (
                wheel.point(wheel.band_inner, longitude),
                wheel.point(wheel.band_inner - length, longitude),
            )
        })
        .collect();
    let rings = chart
        .wheels
        .first()
        .map(|w| Ring::new(w, &wheel, w.effective_display(&chart.settings).labels))
        .into_iter()
        .collect();
    let aspects =
        (!chart.aspects.is_empty()).then(|| aspects(chart, &wheel, houses.as_ref(), theme));
    Layout {
        title: chart
            .settings
            .title
            .as_deref()
            .or(match chart.wheels.as_slice() {
                [wheel] => wheel.title.as_deref(),
                _ => None,
            }),
        canvas: (size, size),
        view_box: ((-padding, -padding), (size, size)),
        center,
        wheel,
        sectors,
        ticks,
        houses,
        rings,
        aspects,
        mask_size: 2.0 * CENTER,
    }
}

impl WheelLayout {
    fn point(&self, radius: f64, longitude: f64) -> (f64, f64) {
        point(CENTER, CENTER, radius, longitude - self.origin)
    }
}

impl<'a> Ring<'a> {
    fn new(source: &'a crate::Wheel, wheel: &WheelLayout, labels: bool) -> Self {
        let placements = &source.placements;
        let mut ring = Self {
            glyph_radius: wheel.planet_glyph,
            label_radius: wheel.label,
            bodies: Vec::with_capacity(placements.len()),
        };
        let exact: Vec<_> = placements.iter().map(|p| p.longitude.degrees()).collect();
        let position = |i: usize| &source.positions[placements[i].body as usize];
        let displays = spread_by(&exact, MIN_GAP, |a, b| position(a).cmp(position(b)));
        for (placement, display) in placements.iter().zip(displays) {
            let (x, y) = wheel.point(ring.label_radius, display);
            ring.bodies.push(BodyLayout {
                placement,
                exact: wheel.point(wheel.band_inner, placement.longitude.degrees()),
                // Approach the glyph radially. A straight chord from a crowded
                // cluster can cross neighboring glyphs before reaching its target.
                control: wheel.point(wheel.band_inner, display),
                pointer_end: wheel.point(ring.glyph_radius + 13.0, display),
                glyph: wheel.point(ring.glyph_radius, display),
                label: labels.then_some((x, y + 3.0)),
                retrograde: placement.retrograde.then_some((x, y + 14.0)),
            });
        }
        ring
    }
}

fn aspects(
    chart: &Chart,
    layout: &WheelLayout,
    houses: Option<&HouseLayout>,
    theme: &Style,
) -> Vec<AspectLayout> {
    let mut items = Vec::new();
    let mut placed = Vec::new();
    let longitude = |reference: BodyRef| {
        chart
            .wheels
            .get(reference.wheel)?
            .placements
            .iter()
            .find(|p| p.body == reference.body)
            .map(|p| p.longitude.degrees())
    };
    for aspect in &chart.aspects {
        let a = longitude(aspect.from).expect("validated aspect endpoint");
        let b = longitude(aspect.to).expect("validated aspect endpoint");
        if aspect.kind == AspectKind::Conjunction {
            // Keep a half-turn positive to break ties counterclockwise.
            let arc = (b - a).rem_euclid(360.0);
            let arc = if arc > 180.0 { arc - 360.0 } else { arc };

            items.push(AspectLayout::Conjunction(
                layout.point(layout.aspect, a + arc / 2.0),
            ));
            continue;
        }
        let from = layout.point(layout.aspect, a);
        let to = layout.point(layout.aspect, b);

        let glyph = aspect_position(from, to, &placed, houses, theme);
        placed.push(glyph);
        items.push(AspectLayout::Chord {
            kind: aspect.kind,
            from,
            to,
            glyph,
        });
    }
    items
}

const EPS: f64 = 1e-10;

// In chord coordinates the chord is the x axis. Intersect it with each
// obstacle expanded by the gap radius to get open forbidden intervals.
fn disc_interval((x, y): Point, radius: f64) -> Option<(f64, f64)> {
    let squared = radius * radius - y * y;
    (squared > EPS).then(|| {
        let span = squared.sqrt();
        (x - span, x + span)
    })
}

fn arrow_interval(vertices: [Point; 3], radius: f64) -> Option<(f64, f64)> {
    if vertices.iter().all(|p| p.1 >= radius - EPS) || vertices.iter().all(|p| p.1 <= -radius + EPS)
    {
        return None;
    }
    // The expanded triangle is convex. Its extreme intersections come
    // from the rounded corners or the parallel offsets of the three edges.
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for (i, &(x, y)) in vertices.iter().enumerate() {
        if let Some((a, b)) = disc_interval((x, y), radius) {
            lo = lo.min(a);
            hi = hi.max(b);
        }
        let (u, v) = vertices[(i + 1) % 3];
        let (dx, dy) = (u - x, v - y);
        if dy.abs() <= EPS {
            continue;
        }
        let scale = radius / dx.hypot(dy);
        for offset in [-scale, scale] {
            let t = -(y + offset * dx) / dy;
            if (0.0..=1.0).contains(&t) {
                let hit = x - offset * dy + t * dx;
                lo = lo.min(hit);
                hi = hi.max(hit);
            }
        }
    }
    (lo < hi).then_some((lo, hi))
}

fn aspect_position(
    from: Point,
    to: Point,
    placed: &[Point],
    houses: Option<&HouseLayout>,
    theme: &Style,
) -> Point {
    let mid = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    let (dx, dy) = (from.0 - mid.0, from.1 - mid.1);
    let half = dx.hypot(dy);
    let limit = half - theme.gap_radius - theme.endpoint_radius;
    if limit <= 0.0 {
        return mid;
    }
    let (ux, uy) = (dx / half, dy / half);
    let project = |(x, y): Point| {
        let (x, y) = (x - mid.0, y - mid.1);
        (x * ux + y * uy, x * uy - y * ux)
    };
    let mut intervals: Vec<_> = placed
        .iter()
        .filter_map(|&p| disc_interval(project(p), 2.0 * theme.gap_radius))
        .collect();
    if let Some(houses) = houses {
        for marker in houses.lines.iter().filter_map(|line| line.marker.as_ref()) {
            intervals.extend(match *marker {
                AxisMarker::Circle { center, radius } => disc_interval(
                    project(center),
                    radius + theme.axis_stroke_width / 2.0 + theme.gap_radius,
                ),
                AxisMarker::Arrow { tip, base: (a, b) } => {
                    arrow_interval([tip, a, b].map(project), theme.gap_radius)
                }
            });
        }
    }
    // Merge only strict overlaps. A shared boundary is a legal tangent.
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in intervals {
        if let Some(last) = merged.last_mut() {
            if lo < last.1 - EPS {
                last.1 = last.1.max(hi);
                continue;
            }
        }
        merged.push((lo, hi));
    }
    let Some((left, right)) = merged.into_iter().find(|&(lo, hi)| lo < -EPS && hi > EPS) else {
        return mid;
    };
    let offset = if right <= -left + EPS { right } else { left };
    if offset.abs() > limit + EPS {
        return mid;
    }
    (mid.0 + offset * ux, mid.1 + offset * uy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, theme::NEOREGUL};

    #[test]
    fn spreading_breaks_float_ties_by_source_angle_then_input_order() {
        for (sun, later) in [("10.00000000000000001", true), ("10.0", false)] {
            let chart = parse(&format!("chart\nSUN {sun}\nLUN 10")).unwrap();
            let l = layout(&chart, &NEOREGUL);
            let bodies = &l.rings[0].bodies;
            assert_eq!(bodies[0].exact, bodies[1].exact);
            assert_eq!(bodies[0].glyph.1 > bodies[1].glyph.1, later);
        }
    }

    #[test]
    fn nearest_clear_gap_prefers_first_endpoint_and_allows_tangency() {
        let place =
            |points: &[Point]| aspect_position((-90., 0.), (90., 0.), points, None, &NEOREGUL);
        assert_eq!(place(&[(0., 0.)]), (-20., 0.));
        assert_eq!(place(&[(0., 0.), (-30., 0.)]), (20., 0.));
        assert_eq!(place(&[(0., 0.), (-40., 0.)]), (-20., 0.));
        assert_eq!(place(&[(0., 20.)]), (0., 0.));
        assert_eq!(place(&[(5., 12.)]), (-11., 0.));
        assert_eq!(
            aspect_position((-32., 0.), (32., 0.), &[(0., 0.)], None, &NEOREGUL),
            (0., 0.)
        );
    }

    #[test]
    fn axis_markers_clear_every_possible_gap() {
        let chart = parse(include_str!("../../../examples/houses.nrchart")).unwrap();
        let l = layout(&chart, &NEOREGUL);
        let reach = l.wheel.aspect + NEOREGUL.gap_radius;
        for line in l.houses.unwrap().lines {
            match line.marker {
                Some(AxisMarker::Circle {
                    center: (x, y),
                    radius,
                }) => assert!(
                    (x - CENTER).hypot(y - CENTER) - radius - NEOREGUL.axis_stroke_width / 2.0
                        > reach
                ),
                Some(AxisMarker::Arrow { tip, base: (a, b) }) => {
                    let distance = (tip.0 - CENTER).hypot(tip.1 - CENTER);
                    let extent = |p: Point| (p.0 - tip.0).hypot(p.1 - tip.1);
                    assert!(distance - extent(a).max(extent(b)) > reach);
                }
                None => {}
            }
        }
    }

    #[test]
    fn only_visible_markers_displace_gaps() {
        // Probe the actual markers with chords beyond the usual aspect ring.
        let probe = |settings: &str, x: f64, y: f64| {
            let chart = parse(&format!("settings\n{settings}\nend\nchart\nASC 0\nMC 90")).unwrap();
            let l = layout(&chart, &NEOREGUL);
            aspect_position(
                (x - 90., y),
                (x + 90., y),
                &[],
                l.houses.as_ref(),
                &NEOREGUL,
            )
        };
        // The base is at x=-14, the tip at -29. Test both flat and round ends.
        assert_eq!(probe("", -15., 300.), (-4., 300.));
        assert_eq!(probe("", -29., 300.), (-39., 300.));
        assert_eq!(probe("asc-dsc off", -15., 300.), (-15., 300.));
        // Include half the MC stroke width and allow exact tangency.
        assert_eq!(probe("", 300., 624.), (283., 624.));
        assert_eq!(probe("", 300., 641.), (300., 641.));
        assert_eq!(probe("mc-ic off", 300., 624.), (300., 624.));
    }

    #[test]
    fn cosmogram_spreads_glyphs_but_preserves_exact_endpoints() {
        let chart =
            parse("chart\n SUN 0\n MER 2\n LUN 180\naspects A\n SUN -OPP- LUN\nend\n").unwrap();
        let l = layout(&chart, &NEOREGUL);
        assert_eq!(l.center, (300.0, 300.0));
        assert_eq!(l.wheel.origin, 0.0);
        assert_eq!(l.canvas, (600.0, 600.0));
        assert!(l.houses.is_none());
        let bodies = &l.rings[0].bodies;
        assert_eq!(bodies[0].exact, (46.0, 300.0));
        assert!(bodies[0].glyph.1 < 300.0 && bodies[1].glyph.1 > 300.0);
        let AspectLayout::Chord {
            from, to, glyph, ..
        } = l.aspects.unwrap()[0]
        else {
            panic!()
        };
        assert_eq!(from, (120.0, 300.0));
        assert_eq!(to, (480.0, 300.0));
        assert_eq!(glyph, (300.0, 300.0));
    }

    const GRID: &str = "chart\nH1 30\nH2 60\nH3 90\nH4 120\nH5 150\nH6 180\n";

    #[test]
    fn orientation_uses_resolved_asc_even_when_hidden() {
        let chart = parse(GRID).unwrap();
        let l = layout(&chart, &NEOREGUL);
        assert_eq!(l.wheel.origin, 0.0);
        let explicit = parse(&format!(
            "settings\norient asc\nhouses off\nangles off\nend\n{GRID}ASC 47"
        ))
        .unwrap();
        let l = layout(&explicit, &NEOREGUL);
        assert_eq!(l.wheel.origin, 47.0);
        assert!(l.houses.is_none());
        assert_eq!(l.canvas, (600.0, 600.0));
    }

    #[test]
    fn only_exact_axis_matches_replace_cusps_on_both_sides() {
        for (asc, count) in [("0 Gem", 12), ("60.0000000000000000001", 14)] {
            let chart = parse(&format!("{GRID}ASC {asc}")).unwrap();
            let houses = layout(&chart, &NEOREGUL).houses.unwrap();
            assert_eq!(houses.lines.len(), count);
            assert_eq!(houses.labels.len(), count);
            for name in ["II", "VIII"] {
                assert_eq!(
                    houses.labels.iter().any(|label| label.name == name),
                    count == 14
                );
            }
            for name in ["I", "VII", "Asc", "Dsc", "MC", "IC"] {
                assert!(houses.labels.iter().any(|label| label.name == name));
            }
        }
    }

    #[test]
    fn individual_switches_override_angles_in_either_order() {
        for switches in [
            "asc-dsc off\nangles on",
            "angles on\nasc-dsc off",
            "angles off\nmc-ic on",
            "mc-ic on\nangles off",
        ] {
            let chart = parse(&format!("settings\n{switches}\nend\n{GRID}")).unwrap();
            let houses = layout(&chart, &NEOREGUL).houses.unwrap();
            let names: Vec<_> = houses.labels.iter().map(|l| l.name).collect();
            assert_eq!(
                names,
                ["MC", "IC", "I", "II", "III", "V", "VI", "VII", "VIII", "IX", "XI", "XII"]
            );
            assert_eq!(
                houses.lines.iter().filter(|l| l.marker.is_some()).count(),
                1
            );
        }
    }

    #[test]
    fn single_asc_rotates_arrow_and_retains_retrograde_without_labels() {
        let chart = parse("settings\nlabels off\nend\nchart\nASC 90\nMER 12 R").unwrap();
        let l = layout(&chart, &NEOREGUL);
        let houses = l.houses.unwrap();
        assert_eq!(houses.lines.len(), 2);
        assert!(houses.labels.is_empty());
        let Some(AxisMarker::Arrow { tip, base }) = houses.lines[0].marker else {
            panic!()
        };
        assert_eq!(tip, (300.0, 629.0));
        assert_eq!(base, ((293.0, 614.0), (307.0, 614.0)));
        let body = &l.rings[0].bodies[0];
        assert!(body.label.is_none() && body.retrograde.is_some());
    }

    #[test]
    fn houses_rotate_about_the_same_center() {
        let chart = parse(include_str!("../../../examples/houses.nrchart")).unwrap();
        let l = layout(&chart, &NEOREGUL);
        assert_eq!(l.center, (300.0, 300.0));
        assert_eq!(l.wheel.origin, 259.0);
        assert_eq!(l.view_box, ((-84.0, -84.0), (768.0, 768.0)));
        let houses = l.houses.unwrap();
        assert_eq!(houses.lines[0].segment, (l.center, (-24.0, 300.0)));
        assert!(matches!(
            houses.lines[2].marker,
            Some(AxisMarker::Circle { .. })
        ));
        assert_eq!(houses.labels.len(), 12);
        let AspectLayout::Chord { from, to, .. } = l.aspects.unwrap()[1] else {
            panic!()
        };
        let bodies = &l.rings[0].bodies;
        assert_eq!(
            from,
            l.wheel
                .point(180.0, bodies[1].placement.longitude.degrees())
        );
        assert_eq!(
            to,
            l.wheel
                .point(180.0, bodies[9].placement.longitude.degrees())
        );
    }
}
