use super::*;
use crate::Body;

#[derive(Clone, Copy)]
struct GlyphBounds {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

// Browser-measured geometry of the original paths, before applying the viewBox stroke.
const BODY_BOUNDS: [GlyphBounds; 10] = [
    GlyphBounds {
        left: 14.0,
        top: 14.0,
        right: 86.0,
        bottom: 86.0,
    },
    GlyphBounds {
        left: 18.23,
        top: 13.55,
        right: 83.0,
        bottom: 87.55,
    },
    GlyphBounds {
        left: 30.0,
        top: 13.0,
        right: 70.0,
        bottom: 87.0,
    },
    GlyphBounds {
        left: 27.0,
        top: 14.0,
        right: 73.0,
        bottom: 86.0,
    },
    GlyphBounds {
        left: 13.0,
        top: 14.0,
        right: 84.0,
        bottom: 85.0,
    },
    GlyphBounds {
        left: 21.0,
        top: 15.73,
        right: 82.0,
        bottom: 86.0,
    },
    GlyphBounds {
        left: 18.0,
        top: 14.0,
        right: 82.0,
        bottom: 87.1,
    },
    GlyphBounds {
        left: 18.0,
        top: 14.0,
        right: 82.0,
        bottom: 86.0,
    },
    GlyphBounds {
        left: 15.0,
        top: 13.0,
        right: 85.0,
        bottom: 87.0,
    },
    GlyphBounds {
        left: 25.0,
        top: 13.0,
        right: 75.0,
        bottom: 87.0,
    },
];

fn glyph_bounds(body: Body) -> GlyphBounds {
    match body {
        Body::NorthNode | Body::SouthNode => GlyphBounds {
            left: 14.0,
            top: 16.0,
            right: 86.0,
            bottom: 84.0,
        },
        Body::Lilith => GlyphBounds {
            left: 30.0,
            top: 10.64,
            right: 70.5,
            bottom: 89.0,
        },
        _ => BODY_BOUNDS[body as usize],
    }
}

pub(super) fn body_box(body: Body, (x, y): Point, theme: &Theme) -> TextBox {
    let b = glyph_bounds(body);
    let scale = theme.planet_scale;
    let stroke = theme.planet_width / 2.;
    (
        (
            x + (b.left - 50.) * scale - stroke,
            y + (b.top - 50.) * scale - stroke,
        ),
        (
            x + (b.right - 50.) * scale + stroke,
            y + (b.bottom - 50.) * scale + stroke,
        ),
    )
}

fn spacing(placements: &[&Placement], density: Density, theme: &Theme) -> f64 {
    let width = placements
        .iter()
        .map(|p| {
            let b = glyph_bounds(p.body);
            (b.right - b.left) * theme.planet_scale + theme.planet_width
        })
        .fold(0., f64::max);
    let unit = Profile::new(density).side / 768.;
    (width + 4.5 * unit).clamp(17. * unit, 20. * unit)
}

// Subtract the required spacing to turn the separation constraints into
// monotonicity. Adjacent violating pools merge at their weighted mean.
pub(super) fn project(targets: &[f64], gap: f64) -> Vec<f64> {
    let mut pools: Vec<(usize, f64)> = Vec::new();
    for (i, &target) in targets.iter().enumerate() {
        let mut mean = target - i as f64 * gap;
        let mut count = 1;
        while let Some(&(n, prev)) = pools.last() {
            if prev <= mean + PLACEMENT_EPS {
                break;
            }
            pools.pop();
            mean = (mean * count as f64 + prev * n as f64) / (count + n) as f64;
            count += n;
        }
        pools.push((count, mean));
    }
    let mut result = Vec::with_capacity(targets.len());
    for (n, mean) in pools {
        for _ in 0..n {
            let i = result.len();
            result.push(if n == 1 {
                targets[i]
            } else {
                mean + i as f64 * gap
            });
        }
    }
    result
}

pub(super) fn spread(
    placements: &[&Placement],
    exact: &[f64],
    source: &crate::Wheel,
    display: &EffectiveDisplay,
    wheel: &WheelLayout,
    density: Density,
    theme: &Theme,
) -> Vec<f64> {
    if exact.is_empty() {
        return Vec::new();
    }
    let mut cut = 0;
    let mut largest = exact[0] + 360. - exact[exact.len() - 1];
    for (i, pair) in exact.windows(2).enumerate() {
        if pair[1] - pair[0] > largest + PLACEMENT_EPS {
            cut = i + 1;
            largest = pair[1] - pair[0];
        }
    }
    let targets: Vec<_> = exact[cut..]
        .iter()
        .copied()
        .chain(exact[..cut].iter().map(|x| x + 360.))
        .collect();
    let radius = wheel.planet_glyph;
    let padding =
        if !display.degrees && display.retrograde && placements.iter().any(|p| p.retrograde) {
            3.0 * Profile::new(density).side / 768.0
        } else {
            0.0
        };
    let gap = ((spacing(placements, density, theme) + padding) / radius).to_degrees();
    let projected = project(&targets, gap);
    let mut positions = projected.clone();
    let mid = (positions[0] + positions[positions.len() - 1]) / 2.;
    for (angle, visible) in [(&source.asc, display.asc_dsc), (&source.mc, display.mc_ic)] {
        let Some(angle) = angle.as_ref().filter(|_| visible) else {
            continue;
        };
        let start = angle.longitude.degrees();
        for axis in [start, start + 180.] {
            let axis = mid + (axis - mid + 180.).rem_euclid(360.) - 180.;
            // Project the visible box on the axis normal. A boundary on a
            // pool clips only the touching end and its packed neighbours.
            let (sin, cos) = (axis - wheel.origin).to_radians().sin_cos();
            let limit = |i: usize, side: f64| {
                let body = placements[(i + cut) % placements.len()].body;
                let ((l, t), (r, b)) = body_box(body, (0., 0.), theme);
                let extent =
                    (-side * sin * l).max(-side * sin * r) + (-side * cos * t).max(-side * cos * b);
                axis + side
                    * ((extent + theme.axis_stroke_width / 2. + 0.3) / radius)
                        .asin()
                        .to_degrees()
            };
            // Keep packed neighbours on their respective sides. For an
            // isolated asymmetric glyph choose the closer of the two edges.
            let split = positions
                .iter()
                .enumerate()
                .position(|(i, &p)| {
                    let alone = (i == 0 || p - positions[i - 1] > gap + PLACEMENT_EPS)
                        && (i + 1 == positions.len() || positions[i + 1] - p > gap + PLACEMENT_EPS);
                    let boundary = if alone {
                        (limit(i, -1.) + limit(i, 1.)) / 2.
                    } else {
                        axis
                    };
                    p >= boundary - PLACEMENT_EPS
                })
                .unwrap_or(positions.len());
            if (split == 0 || positions[split - 1] <= limit(split - 1, -1.) + PLACEMENT_EPS)
                && (split == positions.len()
                    || positions[split] >= limit(split, 1.) - PLACEMENT_EPS)
            {
                continue;
            }
            let mut candidate = positions.clone();
            if split > 0 {
                let bound = limit(split - 1, -1.);
                for (j, p) in candidate[..split].iter_mut().rev().enumerate() {
                    *p = p.min(bound - j as f64 * gap);
                }
            }
            if split < candidate.len() {
                let bound = limit(split, 1.);
                for (j, p) in candidate[split..].iter_mut().enumerate() {
                    *p = p.max(bound + j as f64 * gap);
                }
            }
            if candidate[0] + 360. - candidate[candidate.len() - 1] >= gap - PLACEMENT_EPS
                && candidate
                    .iter()
                    .zip(&projected)
                    .all(|(p, t)| (p - t).abs() <= gap + PLACEMENT_EPS)
            {
                positions = candidate;
            }
        }
    }
    positions.rotate_right(cut);
    positions.into_iter().map(|x| x.rem_euclid(360.)).collect()
}

pub(super) fn retrograde_candidates(
    placement: &Placement,
    glyph: Point,
    theme: &Theme,
) -> [Point; 2] {
    let ((left, _), (right, bottom)) = body_box(placement.body, glyph, theme);
    [(right + 6., bottom + 2.), (left - 6., bottom + 2.)]
}

fn arc(body: &BodyLayout) -> f64 {
    (body.display - body_degrees(&body.placement.longitude) + 180.).rem_euclid(360.) - 180.
}

pub(super) fn annotate(
    ring: &mut Ring,
    wheel: &WheelLayout,
    display: &EffectiveDisplay,
    theme: &Theme,
) {
    // All pointers use the same radial interpolation. At each radius their
    // angles remain ordered, even for a cluster straddling zero.
    let boxes: Vec<_> = ring
        .bodies
        .iter()
        .map(|b| body_box(b.placement.body, b.glyph, theme))
        .collect();
    let clearance = theme.pointer_width / 2. + 0.35;
    let lane = boxes
        .iter()
        .map(|&((l, t), (r, b))| {
            let x = (l - CENTER).abs().max((r - CENTER).abs()) + clearance;
            let y = (t - CENTER).abs().max((b - CENTER).abs()) + clearance;
            x.hypot(y)
        })
        .fold(0., f64::max);
    let max_arc = ring
        .bodies
        .iter()
        .map(|body| arc(body).abs())
        .fold(1., f64::max);
    let steps = (max_arc - PLACEMENT_EPS).ceil() as usize;
    for (body, &((l, t), (r, b))) in ring.bodies.iter_mut().zip(&boxes) {
        let delta = arc(body);
        body.draw_pointer = delta.abs().to_radians() * ring.glyph_radius > 3. + PLACEMENT_EPS;
        if !body.draw_pointer {
            continue;
        }
        let exact = body_degrees(&body.placement.longitude);
        let outer = ring.outer;
        body.exact = wheel.point(outer, exact);
        body.pointer_path = (1..=steps)
            .map(|i| {
                let f = i as f64 / steps as f64;
                wheel.point(outer + (lane - outer) * f, exact + delta * f)
            })
            .collect();
        let (x, y) = body.glyph;
        let (dx, dy) = (
            (x - CENTER) / ring.glyph_radius,
            (y - CENTER) / ring.glyph_radius,
        );
        let edge = |d: f64, lo: f64, hi: f64| {
            if d < -PLACEMENT_EPS {
                lo / d
            } else if d > PLACEMENT_EPS {
                hi / d
            } else {
                f64::INFINITY
            }
        };
        let offset = edge(dx, l - x - clearance, r - x + clearance).min(edge(
            dy,
            t - y - clearance,
            b - y + clearance,
        ));
        body.pointer_end = wheel.point(ring.glyph_radius + offset, body.display);
    }
    if !display.retrograde {
        return;
    }
    let mut occupied = boxes;
    occupied.extend(ring.body_boxes(theme).into_iter().map(|(_, bounds)| bounds));
    let mut options = Vec::new();
    for (i, body) in ring.bodies.iter().enumerate() {
        if !body.placement.retrograde {
            continue;
        }
        let ((left, top), (right, bottom)) = body_box(body.placement.body, body.glyph, theme);
        let mut candidates = retrograde_candidates(body.placement, body.glyph, theme).to_vec();
        for dy in [2.0, -4.0, 6.0, -8.0, 10.0, -12.0] {
            for x in [right + 4.5, left - 4.5, right + 6.0, left - 6.0] {
                candidates.push((x, if dy >= 0.0 { bottom + dy } else { top + dy }));
            }
        }
        candidates.retain(|&at| {
            let bounds = text_box(at, 8., theme.label_size);
            let own = (at.0 - body.glyph.0).hypot(at.1 - body.glyph.1);
            ring_contains_text(bounds, ring.inner + 1., ring.track_outer - 1.)
                && !ring
                    .houses
                    .iter()
                    .flat_map(|h| &h.lines)
                    .any(|line| segment_box_distance(line.segment, &bounds) < 1. - PLACEMENT_EPS)
                && !occupied.iter().any(|other| boxes_overlap(other, &bounds))
                && !ring
                    .bodies
                    .iter()
                    .flat_map(BodyLayout::pointer_segments)
                    .any(|line| segment_box_distance(line, &bounds) < 1. - PLACEMENT_EPS)
                && !ring.bodies.iter().enumerate().any(|(j, other)| {
                    j != i && (at.0 - other.glyph.0).hypot(at.1 - other.glyph.1) < own
                })
        });
        candidates.dedup();
        options.push((i, candidates));
    }
    options.sort_by_key(|(_, candidates)| candidates.len());
    let mut placements = Vec::new();
    let mut attempts = 0;
    if assign_retrogrades(&options, 0, &mut placements, &mut attempts, theme) {
        for (i, at) in placements {
            ring.bodies[i].retrograde = Some(at);
        }
    } else {
        // A partial ring falsely describes omitted retrograde planets as direct.
        for body in &mut ring.bodies {
            body.retrograde = None;
        }
    }
}

// Bounded backtracking prevents a greedy earlier R from hiding an otherwise
// placeable ring. The budget keeps adversarial 13-body inputs predictable.
fn assign_retrogrades(
    options: &[(usize, Vec<Point>)],
    index: usize,
    placed: &mut Vec<(usize, Point)>,
    attempts: &mut usize,
    theme: &Theme,
) -> bool {
    if index == options.len() {
        return true;
    }
    for &at in &options[index].1 {
        if *attempts >= 20_000 {
            return false;
        }
        *attempts += 1;
        let bounds = text_box(at, 8.0, theme.label_size);
        if placed
            .iter()
            .any(|(_, p)| boxes_overlap(&bounds, &text_box(*p, 8.0, theme.label_size)))
        {
            continue;
        }
        placed.push((options[index].0, at));
        if assign_retrogrades(options, index + 1, placed, attempts, theme) {
            return true;
        }
        placed.pop();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, render, theme::NEOREGUL_GOLD};

    fn check_ring(ring: &Ring, density: Density, theme: &Theme) {
        let bodies = &ring.bodies;
        let placements: Vec<_> = bodies.iter().map(|b| b.placement).collect();
        let gap = spacing(&placements, density, theme);
        let unit = Profile::new(density).side / 768.;
        assert!((17. * unit..=20. * unit).contains(&gap));
        let mut turn = 0.;
        let mut shift_sum = 0.;
        let boxes: Vec<_> = bodies
            .iter()
            .flat_map(|b| {
                std::iter::once(body_box(b.placement.body, b.glyph, theme))
                    .chain(b.retrograde.map(|p| text_box(p, 8., theme.label_size)))
            })
            .collect();
        for (i, body) in bodies.iter().enumerate() {
            let next = &bodies[(i + 1) % bodies.len()];
            let angle = (next.display - body.display).rem_euclid(360.);
            turn += angle;
            assert!(angle.to_radians() * ring.glyph_radius + EPS >= gap);
            let shift = arc(body).to_radians() * ring.glyph_radius;
            shift_sum += shift;
            assert!(shift.abs() <= (bodies.len() as f64 / 2. + 1.) * gap + EPS);
            assert_eq!(body.draw_pointer, shift.abs() > 3.);
            if !body.draw_pointer {
                continue;
            }
            let exact = point(
                CENTER,
                CENTER,
                ring.outer,
                body_degrees(&body.placement.longitude),
            );
            assert_eq!(body.exact, exact);
            let mut radius = ring.outer;
            assert!(!body.pointer_path.is_empty());
            for segment in body.pointer_segments() {
                let (x, y) = segment.1;
                let r = (x - CENTER).hypot(y - CENTER);
                assert!(
                    r <= radius + EPS && r > ring.glyph_radius,
                    "{r} {radius} {:?} {segment:?}",
                    body.placement.body
                );
                radius = r;
                for bounds in &boxes {
                    assert!(
                        segment_box_distance(segment, bounds) > theme.pointer_width / 2.,
                        "{density:?} ring {} {:?} {segment:?} {bounds:?}",
                        ring.number,
                        body.placement.body
                    );
                }
            }
        }
        assert!((turn - 360.).abs() < EPS);
        if ring.houses.is_none() {
            assert!(shift_sum.abs() < EPS);
        }
    }

    #[test]
    fn clustered_glyphs_remain_local_ordered_and_connected_across_zero() {
        let codes = [
            "SUN", "LUN", "MER", "VEN", "MAR", "JUP", "SAT", "URA", "NEP", "PLU",
        ];
        for (density, name, scale) in [
            (Density::Dense, "dense", 0.15),
            (Density::Compact, "compact", 0.12),
        ] {
            let theme = Theme {
                planet_scale: scale,
                axis_stroke_width: 1.4,
                label_size: 10.,
                ..NEOREGUL_GOLD
            };
            for start in [0, 30, 60, 90, 358] {
                for tied in [false, true] {
                    let source = |reverse: bool| {
                        let mut text = format!("settings\ndensity {name}\nretrograde on\nend\n");
                        for id in ["A", "B", "C", "D"] {
                            text.push_str(&format!("chart as {id}\n"));
                            if !tied && id != "C" {
                                text.push_str(&format!(
                                    "ASC {}\nMC {}\n",
                                    (start + 3) % 360,
                                    (start + 93) % 360
                                ));
                            }
                            for i in 0..codes.len() {
                                let j = if reverse { codes.len() - 1 - i } else { i };
                                let at = if tied { start } else { (start + j / 2) % 360 };
                                text.push_str(&format!("{} {at} R\n", codes[j]));
                            }
                            text.push_str("end\n");
                        }
                        text
                    };
                    let input = source(false);
                    assert_eq!(render(&input).unwrap(), render(&source(true)).unwrap());
                    let chart = parse(&input).unwrap();
                    for ring in layout(&chart, &theme).rings {
                        check_ring(&ring, density, &theme);
                        if tied {
                            for pair in ring.bodies.windows(2) {
                                let step = (pair[1].display - pair[0].display).rem_euclid(360.);
                                let required = spacing(
                                    &chart.wheels[0].placements.iter().collect::<Vec<_>>(),
                                    density,
                                    &theme,
                                );
                                let extra = 3.0 * Profile::new(density).side / 768.0;
                                assert!(
                                    (step.to_radians() * ring.glyph_radius - required - extra)
                                        .abs()
                                        < EPS
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn asc_225_retrograde_cluster_renders_all_three() {
        let source = "settings\ndensity dense\nretrograde on\nend\nchart as A\nASC 225\nURANUS 276 R\nNEPTUNE 282 R\nSATURN 289 R\nend\nchart as B\nend";
        let chart = parse(source).unwrap();
        let mut theme = NEOREGUL_GOLD;
        theme.planet_scale = 0.20;
        theme.axis_stroke_width = 1.4;
        theme.label_size = 10.0;
        let result = layout(&chart, &theme);
        assert_eq!(
            result.rings[0]
                .bodies
                .iter()
                .filter(|b| b.retrograde.is_some())
                .count(),
            3
        );
    }

    #[test]
    fn multi_retrogrades_are_all_or_none_at_every_rotation() {
        for (density, name) in [(Density::Dense, "dense"), (Density::Compact, "compact")] {
            for count in [2, 3, 4] {
                let mut zeros = 0;
                let mut theme = NEOREGUL_GOLD;
                theme.planet_scale = if density == Density::Compact {
                    0.12
                } else if count == 4 {
                    0.15
                } else {
                    0.20
                };
                theme.label_size = 10.0;
                theme.axis_stroke_width = 1.4;
                for angle in 0..360 {
                    let mut source =
                        format!("settings\ndensity {name}\nretrograde on\nlegend off\nend\n");
                    for i in 0..count {
                        source.push_str(&format!(
                            "chart as {}\nASC {}\nURA {} R\nNEP {} R\nSAT {} R\nend\n",
                            ["A", "B", "C", "D"][i],
                            (225 + angle) % 360,
                            (276 + angle) % 360,
                            (282 + angle) % 360,
                            (289 + angle) % 360
                        ));
                    }
                    let chart = parse(&source).unwrap();
                    let result = layout(&chart, &theme);
                    for ring in &result.rings {
                        let shown = ring
                            .bodies
                            .iter()
                            .filter(|b| b.retrograde.is_some())
                            .count();
                        assert!(
                            shown == 0 || shown == 3,
                            "{name} {count} charts, {angle}°: {shown}"
                        );
                        if shown == 0 {
                            zeros += 1;
                        }
                    }
                }
                println!("{name} {count} rings: {zeros}/{} zero rings", count * 360);
            }
        }
    }

    #[test]
    fn pointer_threshold_is_stable_under_roundoff() {
        let theme = Theme {
            planet_scale: 0.20,
            ..NEOREGUL_GOLD
        };
        let chart = parse("chart as A\nSUN 0\nLUN 0\nend\nchart as B\nend").unwrap();
        let radius = layout(&chart, &theme).rings[0].glyph_radius;
        let gap = spacing(
            &chart.wheels[0].placements.iter().collect::<Vec<_>>(),
            Density::Dense,
            &theme,
        );
        for delta in [-1e-9, 0., 1e-9, 1e-6] {
            // PAVA divides the missing spacing equally between these bodies.
            let angle = ((gap - 2. * (3. + delta)) / radius).to_degrees();
            let chart = parse(&format!(
                "chart as A\nSUN 0\nLUN {angle}\nend\nchart as B\nend"
            ))
            .unwrap();
            for body in &layout(&chart, &theme).rings[0].bodies {
                assert_eq!(body.draw_pointer, delta == 1e-6);
            }
        }
    }

    #[test]
    fn only_a_visible_local_axis_moves_an_isolated_body() {
        let chart = parse("chart as A\nASC 0\nSUN 359\nLUN 55\nend\nchart as B\nangles off\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nSUN 0\nLUN 15\nend").unwrap();
        let theme = Theme {
            planet_scale: 0.2,
            axis_stroke_width: 1.4,
            ..NEOREGUL_GOLD
        };
        let result = layout(&chart, &theme);
        let a = &result.rings[0];
        let sun = &a.bodies[1];
        assert_eq!(a.bodies[0].display, 55.);
        assert!(sun.display < 359. && sun.draw_pointer);
        let bounds = body_box(Body::Sun, sun.glyph, &theme);
        let separation = segment_box_distance(a.houses.as_ref().unwrap().lines[0].segment, &bounds);
        assert!((separation - 1.).abs() < EPS);
        let b = &result.rings[1];
        assert_eq!(b.bodies[0].display, 0.);
        assert_eq!(b.bodies[1].display, 15.);
        assert!(b.bodies.iter().all(|body| !body.draw_pointer));
    }
}
