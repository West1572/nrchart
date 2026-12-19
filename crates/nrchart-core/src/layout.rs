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
    pub badges: Vec<(Point, usize)>,
    pub legend: Point,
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
    pub houses: Option<HouseLayout>,
    pub outer: f64,
    pub badge: Point,
    pub caption: &'a str,
    pub accent: &'a str,
    pub pointer: &'a str,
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

// Only body geometry needs a common projection across equivalent input forms.
fn body_degrees(position: &crate::Longitude) -> f64 {
    let seconds: f64 = position
        .exact_arcseconds()
        .parse()
        .expect("decimal arcseconds");
    (seconds / 3600.).min(360.0_f64.next_down())
}

pub(crate) fn layout<'a>(chart: &'a Chart, theme: &Style) -> Layout<'a> {
    let count = chart.wheels.len();
    let multi = count > 1;
    let mut wheel = WheelLayout {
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
    // Build outwards, leaving the central chord geometry unchanged.
    // 160 + 80 per ring + 14 for ticks + 38 for the band + 8 margin
    // gives the trial sides of 760, 920 and 1080 before annotations.
    if multi {
        wheel.aspect = 160.0;
    }
    let mut rings = Vec::new();
    let mut radius = wheel.aspect
        + if multi && !chart.aspects.is_empty() {
            18.0 * count as f64
        } else {
            0.0
        };
    for (index, source) in chart.wheels.iter().enumerate().rev() {
        let display = source.effective_display(&chart.settings);
        let mut local = WheelLayout {
            origin: wheel.origin,
            ..WheelLayout::DEFAULT
        };
        if multi {
            local.aspect = radius;
            local.label = radius + 21.0;
            local.planet_glyph = radius + 46.0;
            local.band_inner = radius + 80.0;
            local.band_outer = local.band_inner;
        }
        let houses = houses::layout(source, &display, &local, theme, multi);
        radius = local.band_inner;
        if multi && houses.is_some() {
            radius += if display.labels { 76.0 } else { 32.0 };
        }
        let mut ring = Ring::new(source, &local, display.labels, multi);
        ring.houses = houses;
        ring.outer = radius;
        ring.accent = source
            .accent
            .as_deref()
            .unwrap_or(theme.layer_accents[index]);
        ring.pointer = source.accent.as_deref().unwrap_or(theme.pointer);
        rings.push(ring);
    }
    rings.reverse();
    if multi {
        place_ring_numbers(&mut rings);
    }
    let mut padding = rings[0].houses.as_ref().map_or(0.0, HouseLayout::padding);
    let mut size = 2.0 * (CENTER + padding);
    let mut top = -padding;
    let mut legend = (0., 0.);
    if multi {
        wheel.band_inner = radius + TICK_LENGTH_10_DEG;
        wheel.band_outer = wheel.band_inner + 38.0;
        let half = wheel.band_outer + 8.0;
        let width = rings
            .iter()
            .map(|r| r.caption.chars().count())
            .max()
            .unwrap_or(0) as f64
            * 15.0
            + 64.0;
        size = (2.0 * half + count as f64 * 22.0 + 8.0).max(width);
        padding = size / 2.0 - CENTER;
        top = CENTER - half;
        legend = (CENTER - half + 20.0, CENTER + half + 12.0);
        if width > 2.0 * half {
            legend.0 = 20.0 - padding;
        }
    }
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
    let mut badges = Vec::new();
    let aspects =
        (!chart.aspects.is_empty()).then(|| aspects(chart, &wheel, &rings, theme, &mut badges));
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
        view_box: ((-padding, top), (size, size)),
        center,
        wheel,
        sectors,
        ticks,
        badges,
        legend,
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
    fn new(source: &'a crate::Wheel, wheel: &WheelLayout, labels: bool, multi: bool) -> Self {
        let placements = &source.placements;
        let mut ring = Self {
            houses: None,
            outer: wheel.band_inner,
            badge: (0., 0.),
            accent: "",
            pointer: "",
            caption: source
                .label
                .as_deref()
                .or(source.title.as_deref())
                .unwrap_or(""),
            glyph_radius: wheel.planet_glyph,
            label_radius: wheel.label,
            bodies: Vec::with_capacity(placements.len()),
        };
        let exact: Vec<_> = placements
            .iter()
            .map(|p| body_degrees(&p.longitude))
            .collect();
        let position = |i: usize| &placements[i].longitude.exact;
        let gap = if multi {
            (34.0 / ring.label_radius).to_degrees()
        } else {
            MIN_GAP
        };
        let displays = spread_by(&exact, gap, |a, b| position(a).cmp(position(b)));
        for ((placement, display), longitude) in placements.iter().zip(displays).zip(exact) {
            let (x, y) = wheel.point(ring.label_radius, display);
            ring.bodies.push(BodyLayout {
                placement,
                exact: wheel.point(wheel.band_inner, longitude),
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

    fn number_at(&self, angle: f64) -> Point {
        point(CENTER, CENTER, self.glyph_radius + 20., angle)
    }

    fn number_fits(&self, angle: f64) -> bool {
        let p = self.number_at(angle);
        // The track is 66 units outside the ring's inner edge, beyond
        // endpoint annotations. Position labels are 45 units inward
        // and house labels 63 outward. Only strokes and bodies can reach it.
        self.houses
            .iter()
            .flat_map(|h| &h.lines)
            .all(|line| distance_to_segment(p, line.segment) >= 17.)
            && self.bodies.iter().all(|body| {
                // The quadratic pointer stays within 10.5 units of its
                // chord: control and end differ by 21, weighted by 2t(1-t).
                (p.0 - body.glyph.0).hypot(p.1 - body.glyph.1) >= 26.
                    && distance_to_segment(p, (body.exact, body.pointer_end)) >= 24.
            })
    }
}

fn distance_to_segment((x, y): Point, ((a, b), (c, d)): Segment) -> f64 {
    let (dx, dy) = (c - a, d - b);
    let t = (((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    (x - a - t * dx).hypot(y - b - t * dy)
}

fn place_ring_numbers(rings: &mut [Ring]) {
    // Search from screen noon, independent of the chart orientation.
    let directions = || {
        (0_i32..1440).map(|i| {
            let step = (i + 1) / 2;
            270. + f64::from(if i % 2 == 1 { -step } else { step }) / 4.
        })
    };
    let shared = directions().find(|&angle| rings.iter().all(|r| r.number_fits(angle)));
    for ring in rings {
        let angle = shared
            .or_else(|| directions().find(|&a| ring.number_fits(a)))
            .unwrap_or(270.);
        ring.badge = ring.number_at(angle);
    }
}

// Keep declaration order and direction. The map only indexes the first
// occurrence. Each endpoint bitset contains one bit per contributing ring.
fn visible_aspects(chart: &Chart) -> Vec<(&crate::Aspect, [u8; 2])> {
    let mut visible: Vec<(&crate::Aspect, [u8; 2])> = Vec::new();
    let mut seen = std::collections::BTreeMap::new();
    for aspect in &chart.aspects {
        let exact = |r: BodyRef| chart.wheels[r.wheel].position(r.body);
        let (a, b) = (exact(aspect.from), exact(aspect.to));
        let masks = [1u8 << aspect.from.wheel, 1u8 << aspect.to.wheel];
        if chart.wheels.len() > 1 && a.is_some() && b.is_some() {
            let key = (aspect.kind.angle(), a.min(b), a.max(b));
            let (index, reversed) = *seen.entry(key).or_insert((visible.len(), a > b));
            if index < visible.len() {
                let (_, contributors) = &mut visible[index];
                let side = usize::from(reversed != (a > b));
                contributors[side] |= masks[0];
                contributors[1 - side] |= masks[1];
                continue;
            }
        }
        visible.push((aspect, masks));
    }
    visible
}

fn aspects(
    chart: &Chart,
    layout: &WheelLayout,
    rings: &[Ring],
    theme: &Style,
    badges: &mut Vec<(Point, usize)>,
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
            .map(|p| body_degrees(&p.longitude))
    };
    let mut ends: Vec<(f64, u8)> = Vec::new();
    let mut annotate = |longitude: f64, mask: u8| {
        let angle = longitude.rem_euclid(360.);
        if let Some(end) = ends.iter_mut().find(|e| e.0 == angle) {
            end.1 |= mask;
        } else {
            ends.push((angle, mask));
        }
    };
    for (aspect, masks) in visible_aspects(chart) {
        let a = longitude(aspect.from).expect("validated aspect endpoint");
        let b = longitude(aspect.to).expect("validated aspect endpoint");
        if aspect.kind == AspectKind::Conjunction {
            // Keep a half-turn positive to break ties counterclockwise.
            let arc = (b - a).rem_euclid(360.0);
            let arc = if arc > 180.0 { arc - 360.0 } else { arc };

            annotate(a + arc / 2., masks[0] | masks[1]);
            items.push(AspectLayout::Conjunction(
                layout.point(layout.aspect, a + arc / 2.0),
            ));
            continue;
        }
        let from = layout.point(layout.aspect, a);
        let to = layout.point(layout.aspect, b);

        annotate(a, masks[0]);
        annotate(b, masks[1]);
        let glyph = aspect_position(
            from,
            to,
            &placed,
            rings.iter().filter_map(|r| r.houses.as_ref()),
            theme,
        );
        placed.push(glyph);
        items.push(AspectLayout::Chord {
            kind: aspect.kind,
            from,
            to,
            glyph,
        });
    }
    if rings.len() > 1 {
        let angles: Vec<_> = ends.iter().map(|e| e.0).collect();
        for ((_, mask), angle) in ends.into_iter().zip(crate::geometry::spread(&angles, 7.5)) {
            let mut radius = layout.aspect + 14.;
            for index in 0..rings.len() {
                if mask & (1 << index) != 0 {
                    badges.push((layout.point(radius, angle), index));
                    radius += 18.;
                }
            }
        }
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

fn aspect_position<'a>(
    from: Point,
    to: Point,
    placed: &[Point],
    houses: impl IntoIterator<Item = &'a HouseLayout>,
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
    for houses in houses {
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
    fn equivalent_longitudes_preserve_exact_glyph_order() {
        let source = |moon: &str| format!("chart\nSUN 0.17\nLUN {moon}");
        let decimal = source("0.17000000000000000001");
        let minutes = source("0:10.2000000000000000006 Ari");
        assert_eq!(
            crate::render(&decimal).unwrap(),
            crate::render(&minutes).unwrap()
        );
        for text in [decimal, minutes] {
            let chart = parse(&text).unwrap();
            let drawing = layout(&chart, &NEOREGUL);
            let bodies = &drawing.rings[0].bodies;
            assert!(bodies[0].glyph.1 < bodies[1].glyph.1);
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
        for line in &l.rings[0].houses.as_ref().unwrap().lines {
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
                l.rings[0].houses.as_ref(),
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
        assert!(l.rings[0].houses.is_none());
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
        assert!(l.rings[0].houses.is_none());
        assert_eq!(l.canvas, (600.0, 600.0));
    }

    #[test]
    fn only_exact_axis_matches_replace_cusps_on_both_sides() {
        for (asc, count) in [("0 Gem", 12), ("60.0000000000000000001", 14)] {
            let chart = parse(&format!("{GRID}ASC {asc}")).unwrap();
            let houses = layout(&chart, &NEOREGUL).rings.remove(0).houses.unwrap();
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
            let houses = layout(&chart, &NEOREGUL).rings.remove(0).houses.unwrap();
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
        let houses = l.rings[0].houses.as_ref().unwrap();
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
        let houses = l.rings[0].houses.as_ref().unwrap();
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

#[cfg(test)]
mod several_charts {
    use super::*;
    use crate::parse;

    #[test]
    fn exact_pairs_preserve_first_direction_and_match_reversed_contributors() {
        let chart = parse("chart as A\nSUN 90\nMAR 0\nend\nchart as B\nSUN 0\nMAR 90\nVEN 90.000000000000000001\nend\naspects A\nSUN -90- MAR\nend\naspects B\nSUN -90- MAR\nSUN -90- VEN\nend").unwrap();
        let visible = visible_aspects(&chart);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].0.from.wheel, 0);
        assert_eq!(visible[0].1, [3, 3]);
        assert_eq!(visible[1].1, [2, 2]);
    }

    #[test]
    fn distinct_conjunctions_with_one_midpoint_keep_both_dots() {
        let chart = parse("chart as A\nSUN 359\nMAR 1\nend\nchart as B\nSUN 358\nMAR 2\nend\naspects A\nSUN -0- MAR\nend\naspects B\nSUN -0- MAR\nend").unwrap();
        let result = layout(&chart, &crate::theme::NEOREGUL);
        assert_eq!(result.aspects.unwrap().len(), 2);
        assert_eq!(
            result.badges.iter().map(|b| b.1).collect::<Vec<_>>(),
            [0, 1]
        );
    }
}

#[cfg(test)]
mod ring_numbers {
    use super::*;
    use crate::{parse, theme};

    #[test]
    fn screen_noon_then_clockwise_on_ties() {
        let chart = parse("chart as A\nSUN 0\nend\nchart as B\nSUN 90\nend").unwrap();
        let result = layout(&chart, &theme::NEOREGUL);
        for ring in &result.rings {
            assert_eq!(ring.badge, ring.number_at(270.));
        }
        let chart = parse("chart as A\nSUN 270\nend\nchart as B\nSUN 90\nend").unwrap();
        let result = layout(&chart, &theme::NEOREGUL);
        for ring in &result.rings {
            assert_eq!(ring.badge, ring.number_at(265.5));
        }
    }

    #[test]
    fn crowded_rings_share_a_clear_direction_in_every_theme() {
        for count in 2..=4 {
            let mut source = String::new();
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!("chart as {id}\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nASC 263\nMC 275\nSUN 270\nLUN 90\nMER 268 R\nVEN 269\nMAR 271\nJUP 274\nSAT 272 R\nURA 260\nNEP 258\nPLU 285\nend\n"));
            }
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!("aspects {id}\nSUN -180- LUN\nend\n"));
            }
            let chart = parse(&source).unwrap();
            for name in ["neoregul", "iris", "classic", "ink", "slate", "eclipse"] {
                let result = layout(&chart, theme::resolve(Some(name)).unwrap());
                assert_eq!(result.badges.len(), 2 * count);
                let mut direction = None;
                for ring in &result.rings {
                    let (x, y) = ring.badge;
                    let distance = |(u, v): Point| (x - u).hypot(y - v);
                    let radius = ring.glyph_radius + 20.;
                    assert!((distance(result.center) - radius).abs() < 1e-8);
                    let unit = ((x - CENTER) / radius, (y - CENTER) / radius);
                    let (a, b) = *direction.get_or_insert(unit);
                    assert!((a - unit.0).hypot(b - unit.1) < 1e-8);
                    assert!(result.badges.iter().all(|&(p, _)| distance(p) > 20.));
                    let houses = ring.houses.as_ref().unwrap();
                    for line in &houses.lines {
                        assert!(distance_to_segment(ring.badge, line.segment) > 16.);
                        match line.marker {
                            Some(AxisMarker::Circle { center, .. }) => {
                                assert!(distance(center) > 18.)
                            }
                            Some(AxisMarker::Arrow { tip, base }) => {
                                assert!(distance(tip) > 12.);
                                assert!(distance_to_segment(ring.badge, base) > 12.);
                            }
                            None => {}
                        }
                    }
                    assert!(houses.labels.iter().all(|l| distance(l.position) > 32.));
                    for body in &ring.bodies {
                        assert!(distance(body.glyph) > 24.);
                        assert!(distance(body.label.unwrap()) > 28.);
                        if let Some(p) = body.retrograde {
                            assert!(distance(p) > 18.);
                        }
                        for i in 0..=50 {
                            let t = f64::from(i) / 50.;
                            let q = |a, b, c| {
                                a * (1. - t) * (1. - t) + 2. * b * t * (1. - t) + c * t * t
                            };
                            assert!(
                                distance((
                                    q(body.exact.0, body.control.0, body.pointer_end.0),
                                    q(body.exact.1, body.control.1, body.pointer_end.1)
                                )) > 12.
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn disjoint_free_arcs_use_each_rings_nearest_direction() {
        let chart = parse("chart as A\nASC 0\nend\nchart as B\nASC 0\nend").unwrap();
        let mut result = layout(&chart, &theme::NEOREGUL);
        // Block complementary semicircles with synthetic radial strokes.
        for (ring, start) in result.rings.iter_mut().zip([180, 0]) {
            let lines = &mut ring.houses.as_mut().unwrap().lines;
            lines.clear();
            for degree in (start..=start + 180).step_by(4) {
                let at = |r| point(CENTER, CENTER, r, f64::from(degree));
                lines.push(houses::HouseLine {
                    segment: (at(160.), at(500.)),
                    stroke: Stroke::Asc,
                    marker: None,
                });
            }
        }
        place_ring_numbers(&mut result.rings);
        let outer = &result.rings[0];
        assert_eq!(outer.badge, outer.number_at(177.25));
        let inner = &result.rings[1];
        assert_eq!(inner.badge, inner.number_at(270.));
    }
}
