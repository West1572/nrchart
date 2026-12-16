//! Unrounded chart geometry in viewBox coordinates.
use crate::geometry::{
    point, spread, WheelLayout, MIN_GAP, TICK_LENGTH_10_DEG, TICK_LENGTH_1_DEG, TICK_LENGTH_5_DEG,
};

use crate::{logo, theme::Style, AspectKind, BodyRef, Chart, Placement, Sign};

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
    pub logo: Option<Logo>,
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
    pub label: Point,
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

pub(crate) struct Logo {
    pub radius: f64,
    pub offset: Point,
    pub scale: f64,
}

pub(crate) fn layout<'a>(chart: &'a Chart, theme: &Style) -> Layout<'a> {
    let houses = chart.wheels.first().and_then(|wheel| wheel.houses.as_ref());
    let wheel = WheelLayout {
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
    let houses = houses.map(|h| houses::layout(h, &wheel, theme));
    let rings = chart
        .wheels
        .first()
        .map(|w| Ring::new(&w.placements, &wheel))
        .into_iter()
        .collect();
    let logo = theme.show_logo.then(|| {
        // The original mark uses a fixed 45% scale inside its 62.5 unit disc.
        let scale = 0.45;
        Logo {
            radius: wheel.logo,
            offset: (
                center.0 - logo::CENTER.0 * scale,
                center.1 - logo::CENTER.1 * scale,
            ),
            scale,
        }
    });
    let clearance = logo.as_ref().map_or(0.0, |l| l.radius + theme.gap_radius);
    let aspects =
        (!chart.aspects.is_empty()).then(|| aspects(chart, &wheel, clearance, theme.gap_radius));
    Layout {
        title: chart.title.as_deref(),
        canvas: (size, size),
        view_box: ((-padding, -padding), (size, size)),
        center,
        wheel,
        sectors,
        ticks,
        houses,
        rings,
        aspects,
        logo,
        mask_size: 2.0 * CENTER,
    }
}

impl WheelLayout {
    fn point(&self, radius: f64, longitude: f64) -> (f64, f64) {
        point(CENTER, CENTER, radius, longitude - self.origin)
    }
}

impl<'a> Ring<'a> {
    fn new(placements: &'a [Placement], wheel: &WheelLayout) -> Self {
        let mut ring = Self {
            glyph_radius: wheel.planet_glyph,
            label_radius: wheel.label,
            bodies: Vec::with_capacity(placements.len()),
        };
        let exact: Vec<_> = placements.iter().map(|p| p.longitude.degrees()).collect();
        for (placement, display) in placements.iter().zip(spread(&exact, MIN_GAP)) {
            let (x, y) = wheel.point(ring.label_radius, display);
            ring.bodies.push(BodyLayout {
                placement,
                exact: wheel.point(wheel.band_inner, placement.longitude.degrees()),
                // Approach the glyph radially. A straight chord from a crowded
                // cluster can cross neighboring glyphs before reaching its target.
                control: wheel.point(wheel.band_inner, display),
                pointer_end: wheel.point(ring.glyph_radius + 13.0, display),
                glyph: wheel.point(ring.glyph_radius, display),
                label: (x, y + 3.0),
                retrograde: placement.retrograde.then_some((x, y + 14.0)),
            });
        }
        ring
    }
}

fn aspects(
    chart: &Chart,
    layout: &WheelLayout,
    clearance: f64,
    gap_radius: f64,
) -> Vec<AspectLayout> {
    let mut items = Vec::new();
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

        items.push(AspectLayout::Chord {
            kind: aspect.kind,
            from,
            to,
            glyph: aspect_position(from, to, clearance),
        });
    }
    // Prefer the less crowded side for a quincunx, considering all
    // chords in source order, including those still at their initial positions.
    for i in 0..items.len() {
        let AspectLayout::Chord {
            kind: AspectKind::Quincunx,
            from,
            to,
            glyph,
        } = items[i]
        else {
            continue;
        };
        let other = aspect_position(to, from, clearance);
        let space = |(x, y): Point| {
            items
                .iter()
                .enumerate()
                .filter_map(|(j, item)| match item {
                    AspectLayout::Chord { glyph: (a, b), .. } if i != j => {
                        Some((x - a).powi(2) + (y - b).powi(2))
                    }
                    _ => None,
                })
                .fold((2.0 * gap_radius).powi(2), f64::min)
        };
        if space(other) > space(glyph) {
            items[i] = AspectLayout::Chord {
                kind: AspectKind::Quincunx,
                from,
                to,
                glyph: other,
            };
        }
    }
    items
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, theme::NEOREGUL};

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
        assert_eq!(glyph, (227.5, 300.0));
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
            houses.lines[9].marker,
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
