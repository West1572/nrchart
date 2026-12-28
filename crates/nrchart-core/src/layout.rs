//! Unrounded chart geometry in viewBox coordinates.
use crate::geometry::{
    point, spread_by, WheelLayout, MIN_GAP, TICK_LENGTH_10_DEG, TICK_LENGTH_1_DEG,
    TICK_LENGTH_5_DEG,
};

use crate::{theme::Theme, AspectKind, BodyRef, Chart, Density, EffectiveDisplay, Placement, Sign};

mod houses;
mod planets;
pub(crate) use houses::{AxisMarker, HouseLayout, Stroke};
use planets::body_box;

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
    pub line_numbers: Vec<(Point, usize)>,
    pub badges: Vec<(Point, usize)>,
    pub legend: Point,
    pub rings: Vec<Ring<'a>>,
    pub aspects: Option<Vec<AspectLayout>>,
    pub mask_size: f64,
    pub density: Option<Density>,
    pub show_legend: bool,
    pub numbered: bool,
}

pub(crate) struct Sector {
    pub sign: Sign,
    pub divider: Segment,
    pub end: Point,
    pub glyph: Point,
}

pub(crate) struct Ring<'a> {
    pub houses: Option<HouseLayout>,
    pub inner: f64,
    pub outer: f64,
    pub number: usize,
    pub number_radius: f64,
    pub number_size: f64,
    pub badge: Point,
    pub caption: &'a str,
    pub accent: &'a str,
    pub pointer: &'a str,
    pub glyph_radius: f64,
    pub track_outer: f64,
    pub bodies: Vec<BodyLayout<'a>>,
}

#[derive(Clone)]
pub(crate) struct BodyLayout<'a> {
    pub placement: &'a Placement,
    pub degrees: bool,
    pub display: f64,
    pub draw_pointer: bool,
    pub exact: Point,
    pub control: Point,
    pub pointer_end: Point,
    pub pointer_path: Vec<Point>,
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

#[derive(Clone, Copy)]
struct Profile {
    side: f64,
    canvas_side: f64,
    aspect: f64,
    band_inner: f64,
    band_outer: f64,
    axis_label: f64,
}

impl Profile {
    fn contains(self, bounds: TextBox) -> bool {
        let margin = if self.side == 512.0 { 4.0 } else { 8.0 };
        let extent = self.canvas_side / 2. - margin + PLACEMENT_EPS;
        bounds.0 .0 >= CENTER - extent
            && bounds.1 .0 <= CENTER + extent
            && bounds.0 .1 >= CENTER - extent
            && bounds.1 .1 <= CENTER + extent
    }

    fn multi(density: Density) -> Self {
        let mut profile = Self::new(density);
        profile.canvas_side += if density == Density::Dense {
            52.0
        } else {
            48.0
        };
        profile.axis_label += if density == Density::Dense { 14.0 } else { 8.0 };
        profile
    }

    fn new(density: Density) -> Self {
        match density {
            Density::Dense => Self {
                side: 768.0,
                canvas_side: 768.0,
                aspect: 168.0,
                band_inner: 302.0,
                band_outer: 346.0,
                axis_label: 362.0,
            },
            Density::Compact => Self {
                side: 512.0,
                canvas_side: 512.0,
                aspect: 62.0,
                band_inner: 192.0,
                band_outer: 222.0,
                axis_label: 238.0,
            },
        }
    }
}

pub(crate) fn layout<'a>(chart: &'a Chart, theme: &Theme) -> Layout<'a> {
    let count = chart.wheels.len();
    let density = chart
        .settings
        .density
        .or((count > 1).then_some(Density::Dense));
    let profile = density.map(|density| {
        if count > 1 {
            Profile::multi(density)
        } else {
            Profile::new(density)
        }
    });
    let dense = profile.is_some();
    let single_dense = dense && count == 1;
    let multi_dense = dense && !single_dense;
    let numbers = crate::model::resolved_wheel_numbers(&chart.wheels)
        .expect("wheel numbers are validated before layout");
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
    if let Some(p) = profile {
        wheel.aspect = if single_dense {
            match density.expect("single density") {
                Density::Dense => 213.0,
                Density::Compact => 137.0,
            }
        } else {
            p.aspect
        };
        wheel.band_inner = p.band_inner;
        wheel.band_outer = p.band_outer;
    }
    let ring_width = profile.map_or(0.0, |p| (p.band_inner - p.aspect) / count as f64);
    let mut rings = Vec::new();
    for (index, source) in chart.wheels.iter().enumerate() {
        let display = source.effective_display_for_count(&chart.settings, count);
        let mut local = WheelLayout {
            origin: wheel.origin,
            ..WheelLayout::DEFAULT
        };
        let mut outer = local.band_inner;
        let mut inner = local.aspect;
        let mut number_radius = local.planet_glyph + 20.0;
        let mut track_outer = outer;
        if let Some(p) = profile {
            outer = p.band_inner - index as f64 * ring_width;
            inner = outer - ring_width;
            if single_dense {
                track_outer = outer;
                local.aspect = wheel.aspect;
                local.band_inner = p.band_inner;
                local.band_outer = p.band_outer;
                local.planet_glyph = p.band_inner
                    - if matches!(density, Some(Density::Compact)) {
                        22.0
                    } else {
                        29.0
                    };
                local.label = p.band_inner
                    - if matches!(density, Some(Density::Compact)) {
                        36.0
                    } else {
                        54.0
                    };
            } else {
                track_outer = outer - if index == 0 { TICK_LENGTH_10_DEG } else { 0.0 };
                local.aspect = inner;
                local.band_inner = outer;
                local.band_outer = outer;
                let inset = if matches!(density, Some(Density::Compact)) {
                    16.0
                } else {
                    18.0
                };
                local.planet_glyph =
                    (outer - inset).min(track_outer - 50.0 * theme.planet_scale - 2.0);
                local.label = (local.planet_glyph - 25.0).max(inner + 7.0);
                number_radius = inner + ring_width * 0.55;
            }
        }
        let houses = houses::layout(
            source,
            &display,
            &local,
            &wheel,
            theme,
            profile,
            single_dense,
        );
        let mut ring = Ring::new(
            source,
            &local,
            &display,
            density.filter(|_| multi_dense),
            single_dense,
            track_outer,
            theme,
        );
        ring.houses = houses;
        ring.inner = inner;
        ring.outer = outer;
        ring.number = numbers[index];
        ring.number_radius = number_radius;
        ring.number_size = match density {
            Some(Density::Dense) => 10.0,
            Some(Density::Compact) => 8.5,
            None => 0.0,
        };
        let accent = source.accent.as_deref().filter(|_| theme.document_accents);
        ring.accent = accent.unwrap_or(theme.layer_accents[numbers[index] - 1]);
        ring.pointer = if multi_dense {
            ring.accent
        } else {
            accent.unwrap_or(theme.pointer)
        };
        if !multi_dense && !display.degrees && display.retrograde {
            ring.place_single_retrogrades(theme, &local);
        }
        if multi_dense {
            planets::annotate(&mut ring, &local, &display, theme);
            ring.place_house_labels(&local, theme);
        }
        rings.push(ring);
    }
    if dense {
        if multi_dense || chart.wheels[0].number.is_some() {
            place_ring_numbers(&mut rings, theme);
        }
        spread_axis_labels(
            &mut rings,
            &wheel,
            profile.expect("dense profile"),
            single_dense,
        );
    }

    let numbered = count > 1 || chart.wheels[0].number.is_some();
    let legend = dense && numbered && chart.settings.legend.unwrap_or(true);
    let (canvas, view_box, legend_position) = if let Some(p) = profile {
        let caption_width = rings
            .iter()
            .map(|r| r.caption.chars().count())
            .max()
            .unwrap_or(0) as f64
            * 15.0
            + 48.0;
        let width = if legend {
            p.canvas_side.max(caption_width)
        } else {
            p.canvas_side
        };
        let height = p.canvas_side
            + if legend {
                16.0 + 22.0 * count as f64
            } else {
                0.0
            };
        let left = CENTER - width / 2.0;
        let top = CENTER - p.canvas_side / 2.0;
        (
            (width, height),
            ((left, top), (width, height)),
            (left + 16.0, top + p.canvas_side + 20.0),
        )
    } else {
        let mut padding = rings[0].houses.as_ref().map_or(0.0, HouseLayout::padding);
        if theme.house_frame {
            padding = padding.max(HouseLayout::frame(display_labels(chart)));
        }
        let size = 2.0 * (CENTER + padding);
        (
            (size, size),
            ((-padding, -padding), (size, size)),
            (0.0, 0.0),
        )
    };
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
    let ticks = degree_ticks(&wheel);
    let mut badges = Vec::new();
    let mut line_numbers = Vec::new();
    let aspects = (!chart.aspects.is_empty())
        .then(|| aspects(chart, &wheel, &rings, theme, &mut badges, &mut line_numbers));
    Layout {
        title: chart
            .settings
            .title
            .as_deref()
            .or(match chart.wheels.as_slice() {
                [wheel] => wheel.title.as_deref(),
                _ => None,
            }),
        canvas,
        view_box,
        center,
        wheel,
        sectors,
        ticks,
        line_numbers,
        badges,
        legend: legend_position,
        rings,
        aspects,
        mask_size: 2.0 * CENTER,
        density,
        show_legend: legend,
        numbered,
    }
}

fn degree_ticks(wheel: &WheelLayout) -> Vec<Segment> {
    (0..360)
        .map(|degree| {
            let length = if degree % 10 == 0 {
                TICK_LENGTH_10_DEG
            } else if degree % 5 == 0 {
                TICK_LENGTH_5_DEG
            } else {
                TICK_LENGTH_1_DEG
            };
            (
                wheel.point(wheel.band_inner, f64::from(degree)),
                wheel.point(wheel.band_inner - length, f64::from(degree)),
            )
        })
        .collect()
}

fn display_labels(chart: &Chart) -> bool {
    chart.wheels[0].effective_display(&chart.settings).labels
}

// Treat tangencies and near-equal costs alike across math libraries.
// This tolerance is for placement only, never for comparing source longitudes.
const PLACEMENT_EPS: f64 = 1e-8;

struct AxisItem {
    metrics: houses::LabelMetrics,
    ring: usize,
    label: usize,
    exact: f64,
    display: f64,
    radius: f64,
}

fn spread_axis_labels(
    rings: &mut [Ring],
    wheel: &WheelLayout,
    profile: Profile,
    single_dense: bool,
) {
    let mut items = Vec::new();
    let mut ticks = Vec::new();
    let mut fixed = Vec::new();
    for (ring_index, ring) in rings.iter().enumerate() {
        for line in ring.houses.iter().flat_map(|h| &h.lines) {
            if single_dense {
                ticks.push(line.segment);
            } else if let Some(segment) = line.extension {
                ticks.push(segment);
            }
            if let Some(AxisMarker::Arrow { tip, base: (a, b) }) = line.marker {
                let min_x = tip.0.min(a.0).min(b.0);
                let max_x = tip.0.max(a.0).max(b.0);
                let min_y = tip.1.min(a.1).min(b.1);
                let max_y = tip.1.max(a.1).max(b.1);
                fixed.push(((min_x - 1.0, min_y - 1.0), (max_x + 1.0, max_y + 1.0)));
            }
            if let Some(AxisMarker::Circle { center, radius }) = line.marker {
                fixed.push((
                    (center.0 - radius - 1.0, center.1 - radius - 1.0),
                    (center.0 + radius + 1.0, center.1 + radius + 1.0),
                ));
            }
        }
        for (label_index, label) in ring
            .houses
            .iter()
            .flat_map(|h| &h.labels)
            .enumerate()
            .filter(|(_, label)| label.axis || single_dense)
        {
            items.push(AxisItem {
                metrics: label.metrics(),
                ring: ring_index,
                label: label_index,
                exact: label.longitude.rem_euclid(360.0),
                display: 0.0,
                radius: profile.axis_label,
            });
        }
    }
    if items.is_empty() {
        return;
    }
    items.sort_by(|a, b| {
        a.exact
            .total_cmp(&b.exact)
            .then(a.ring.cmp(&b.ring))
            .then(a.label.cmp(&b.label))
    });
    let mut largest_gap = -1.0;
    let mut start = 0;
    for index in 0..items.len() {
        let next = if index + 1 == items.len() {
            items[0].exact + 360.0
        } else {
            items[index + 1].exact
        };
        let gap = next - items[index].exact;
        if gap > largest_gap + PLACEMENT_EPS {
            largest_gap = gap;
            start = (index + 1) % items.len();
        }
    }
    items.rotate_left(start);
    let mut turn = 0.0;
    let mut previous = None;
    for item in &mut items {
        let mut value = item.exact + turn;
        if previous.is_some_and(|previous| value < previous - PLACEMENT_EPS) {
            turn += 360.0;
            value += 360.0;
        }
        item.exact = value;
        item.display = value;
        previous = Some(value);
    }

    // Place in tick order after the largest original gap. Later labels avoid
    // earlier ones, and the last also avoids the first across the seam.
    let context = AxisContext {
        wheel,
        profile,
        ticks: &ticks,
        fixed: &fixed,
    };
    let mut boxes = Vec::new();
    for index in 0..items.len() {
        let lower = if index == 0 {
            f64::NEG_INFINITY
        } else {
            items[index - 1].display
        };
        let upper = if index == 0 {
            f64::INFINITY
        } else {
            items[0].display + 360.0
        };
        let item = &items[index];
        let search = |lo, hi, ctx: &AxisContext| {
            search_axis_label(item.exact, item.metrics, lo, hi, &boxes, ctx)
        };
        let full_turn = |ctx: &AxisContext| search(f64::NEG_INFINITY, f64::INFINITY, ctx);
        let (display, radius) = search(lower, upper, &context)
            // A tightly packed group can exhaust the ordered interval.
            .or_else(|| full_turn(&context))
            // A custom theme can make a marker larger than the canvas.
            .or_else(|| {
                full_turn(&AxisContext {
                    fixed: &[],
                    ..context
                })
            })
            .expect("free label space outside the zodiac");
        items[index].display = display;
        items[index].radius = radius;
        boxes.push(axis_bounds(wheel, radius, display, items[index].metrics).1);
    }

    for item in items {
        let label = &mut rings[item.ring].houses.as_mut().expect("axis house").labels[item.label];
        let (position, _) = axis_bounds(wheel, item.radius, item.display, item.metrics);
        label.position = position;
        let angular = (item.display - item.exact).abs().to_radians() * profile.axis_label;
        let radial = item.radius - profile.axis_label;
        if single_dense && angular.hypot(radial) > 28.0 + PLACEMENT_EPS {
            label.leader = Some((
                wheel.point(profile.band_outer + 8.0, item.exact),
                wheel.point(item.radius - 16.0, item.display),
            ));
        }
        label.longitude = item.display.rem_euclid(360.0);
    }
}

fn axis_bounds(
    wheel: &WheelLayout,
    radius: f64,
    longitude: f64,
    metrics: houses::LabelMetrics,
) -> (Point, TextBox) {
    let (x, y) = wheel.point(radius, longitude);
    let position = (x, y + (metrics.ascent - 2.) / 2.);
    (position, text_box(position, metrics.width, metrics.ascent))
}

fn axis_fits(
    profile: Profile,
    bounds: TextBox,
    index: usize,
    boxes: &[TextBox],
    ticks: &[Segment],
    fixed: &[TextBox],
) -> bool {
    profile.contains(bounds)
        && point_box_distance((CENTER, CENTER), &bounds) >= profile.band_outer + 2. - PLACEMENT_EPS
        && !fixed.iter().any(|other| boxes_overlap(&bounds, other))
        && !boxes
            .iter()
            .enumerate()
            .any(|(i, other)| i != index && boxes_overlap(&bounds, other))
        && ticks
            .iter()
            .all(|&segment| segment_box_distance(segment, &bounds) >= 2. - PLACEMENT_EPS)
}

struct AxisContext<'a> {
    wheel: &'a WheelLayout,
    profile: Profile,
    ticks: &'a [Segment],
    fixed: &'a [TextBox],
}

fn search_axis_label(
    exact: f64,
    metrics: houses::LabelMetrics,
    lower: f64,
    upper: f64,
    boxes: &[TextBox],
    context: &AxisContext,
) -> Option<(f64, f64)> {
    let AxisContext {
        wheel,
        profile,
        ticks,
        fixed,
    } = *context;
    // Keep an isolated label on its own ray, just past its mark. Only spread
    // it when another label occupies that nearest clear position.
    if profile.canvas_side > profile.side && exact >= lower && exact <= upper {
        for radial_step in 0..=80 {
            let radius = profile.axis_label + f64::from(radial_step);
            let (_, bounds) = axis_bounds(wheel, radius, exact, metrics);
            if !profile.contains(bounds) {
                break;
            }
            if axis_fits(profile, bounds, 0, &[], ticks, fixed) {
                if axis_fits(profile, bounds, boxes.len(), boxes, ticks, fixed) {
                    return Some((exact, radius));
                }
                break;
            }
        }
    }
    let mut best = None;
    let mut best_distance = f64::INFINITY;
    for step in 0..=1440 {
        let offset = ((step + 1) / 2) as f64 / 4.0;
        let angular = offset.to_radians() * profile.axis_label;
        if angular >= best_distance - PLACEMENT_EPS {
            break;
        }
        let display = exact + if step % 2 == 1 { -offset } else { offset };
        if display < lower - PLACEMENT_EPS || display > upper + PLACEMENT_EPS {
            continue;
        }
        for radial_step in 0..=80 {
            let radial = f64::from(radial_step);
            let radius = profile.axis_label + radial;
            let distance = angular.hypot(
                radial
                    * if profile.canvas_side > profile.side {
                        3.0
                    } else {
                        1.0
                    },
            );
            if distance >= best_distance - PLACEMENT_EPS {
                break;
            }
            let (_, bounds) = axis_bounds(wheel, radius, display, metrics);
            // The box only moves farther out along this ray.
            if !profile.contains(bounds) {
                break;
            }
            if axis_fits(profile, bounds, boxes.len(), boxes, ticks, fixed) {
                best = Some((display, radius));
                best_distance = distance;
                break;
            }
        }
    }
    best
}

fn segment_box_distance((from, to): Segment, bounds: &TextBox) -> f64 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let mut enter: f64 = 0.0;
    let mut leave: f64 = 1.0;
    let mut intersects = true;
    for (p, q) in [
        (-dx, from.0 - bounds.0 .0),
        (dx, bounds.1 .0 - from.0),
        (-dy, from.1 - bounds.0 .1),
        (dy, bounds.1 .1 - from.1),
    ] {
        if p.abs() <= PLACEMENT_EPS {
            if q < -PLACEMENT_EPS {
                intersects = false;
                break;
            }
            continue;
        }
        let ratio = q / p;
        if p < 0.0 {
            enter = enter.max(ratio);
        } else {
            leave = leave.min(ratio);
        }
    }
    if intersects && enter <= leave + PLACEMENT_EPS {
        return 0.0;
    }
    point_box_distance(from, bounds)
        .min(point_box_distance(to, bounds))
        .min(
            [
                (bounds.0 .0, bounds.0 .1),
                (bounds.0 .0, bounds.1 .1),
                (bounds.1 .0, bounds.0 .1),
                (bounds.1 .0, bounds.1 .1),
            ]
            .into_iter()
            .map(|corner| distance_to_segment(corner, (from, to)))
            .fold(f64::INFINITY, f64::min),
        )
}

impl WheelLayout {
    fn point(&self, radius: f64, longitude: f64) -> (f64, f64) {
        point(CENTER, CENTER, radius, longitude - self.origin)
    }
}

impl BodyLayout<'_> {
    fn pointer_segments(&self) -> impl Iterator<Item = Segment> + '_ {
        std::iter::once(self.exact)
            .chain(self.pointer_path.iter().copied())
            .zip(
                self.pointer_path
                    .iter()
                    .copied()
                    .chain(std::iter::once(self.pointer_end)),
            )
            .filter(|_| self.draw_pointer)
    }

    fn pointer_distance(&self, p: Point) -> f64 {
        self.pointer_segments()
            .map(|line| distance_to_segment(p, line))
            .fold(f64::INFINITY, f64::min)
    }

    fn glyph_footprint(&self, theme: &Theme) -> TextBox {
        let mut bounds = body_box(self.placement.body, self.glyph, theme);
        if !self.degrees {
            if let Some(retrograde) = self.retrograde {
                let retrograde = text_box(retrograde, 8.0, theme.label_size);
                bounds.0 .0 = bounds.0 .0.min(retrograde.0 .0);
                bounds.0 .1 = bounds.0 .1.min(retrograde.0 .1);
                bounds.1 .0 = bounds.1 .0.max(retrograde.1 .0);
                bounds.1 .1 = bounds.1 .1.max(retrograde.1 .1);
            }
        }
        bounds
    }
}

// Preserve eight degrees for ordinary neighbours and allow twelve after R.
fn spread_single_retrograde(placements: &[&Placement], exact: &[f64]) -> Vec<f64> {
    let n = exact.len();
    if n < 2 {
        return exact.to_vec();
    }
    let mut order: Vec<_> = (0..n).collect();
    order.sort_by(|&a, &b| {
        placements[a]
            .longitude
            .exact
            .cmp(&placements[b].longitude.exact)
            .then(a.cmp(&b))
    });
    let mut cut = 0;
    let mut max_gap = -1.0;
    for i in 0..n {
        let gap = (exact[order[(i + 1) % n]] - exact[order[i]]).rem_euclid(360.0);
        if gap > max_gap {
            max_gap = gap;
            cut = (i + 1) % n;
        }
    }
    order.rotate_left(cut);
    let mut targets = Vec::new();
    let mut offsets = Vec::new();
    let mut turn = 0.0;
    let mut previous = exact[order[0]];
    let mut offset = 0.0;
    for (i, &id) in order.iter().enumerate() {
        if i > 0 {
            if exact[id] < previous {
                turn += 360.0;
            }
            offset += if placements[order[i - 1]].retrograde {
                12.0
            } else {
                MIN_GAP
            };
        }
        targets.push(exact[id] + turn - offset);
        offsets.push(offset);
        previous = exact[id];
    }
    let projected = planets::project(&targets, 0.0);
    let values: Vec<_> = projected.iter().zip(&offsets).map(|(v, o)| v + o).collect();
    let seam_gap = if placements[*order.last().unwrap()].retrograde {
        12.0
    } else {
        MIN_GAP
    };
    if values[0] + 360.0 - values[n - 1] < seam_gap - PLACEMENT_EPS {
        return spread_by(exact, 12.0, |a, b| {
            placements[a]
                .longitude
                .exact
                .cmp(&placements[b].longitude.exact)
        });
    }
    let mut result = vec![0.0; n];
    for (i, id) in order.into_iter().enumerate() {
        result[id] = values[i].rem_euclid(360.0);
    }
    result
}

impl<'a> Ring<'a> {
    fn new(
        source: &'a crate::Wheel,
        wheel: &WheelLayout,
        display: &EffectiveDisplay,
        multi: Option<Density>,
        single_dense: bool,
        track_outer: f64,
        theme: &Theme,
    ) -> Self {
        let mut placements: Vec<_> = source.placements.iter().collect();
        if multi.is_some() {
            placements.sort_by(|a, b| {
                a.longitude
                    .exact
                    .cmp(&b.longitude.exact)
                    .then((a.body as usize).cmp(&(b.body as usize)))
            });
        }
        let mut ring = Self {
            houses: None,
            inner: wheel.aspect,
            outer: wheel.band_inner,
            number: 1,
            number_radius: wheel.planet_glyph + 20.0,
            number_size: 0.0,
            badge: (0., 0.),
            accent: "",
            pointer: "",
            caption: source
                .label
                .as_deref()
                .or(source.title.as_deref())
                .unwrap_or(""),
            glyph_radius: wheel.planet_glyph,
            track_outer,
            bodies: Vec::with_capacity(placements.len()),
        };
        let exact: Vec<_> = placements
            .iter()
            .map(|p| body_degrees(&p.longitude))
            .collect();
        let position = |i: usize| &placements[i].longitude.exact;
        let displays = if let Some(density) = multi {
            planets::spread(&placements, &exact, source, display, wheel, density, theme)
        } else {
            if !display.degrees && display.retrograde && placements.iter().any(|p| p.retrograde) {
                spread_single_retrograde(&placements, &exact)
            } else {
                spread_by(&exact, MIN_GAP, |a, b| position(a).cmp(position(b)))
            }
        };
        for ((placement, display_longitude), longitude) in
            placements.into_iter().zip(displays).zip(exact)
        {
            let (x, y) = wheel.point(wheel.label, display_longitude);
            let glyph = wheel.point(ring.glyph_radius, display_longitude);
            ring.bodies.push(BodyLayout {
                placement,
                degrees: display.degrees,
                display: display_longitude,
                draw_pointer: multi.is_none(),
                exact: wheel.point(wheel.band_inner, longitude),
                control: wheel.point(wheel.band_inner, display_longitude),
                pointer_end: wheel.point(ring.glyph_radius + 13.0, display_longitude),
                pointer_path: Vec::new(),
                glyph,
                label: (display.labels && display.degrees).then_some((x, y + 3.0)),
                retrograde: if multi.is_none() && placement.retrograde && display.retrograde {
                    if !display.degrees {
                        if single_dense {
                            planets::retrograde_candidates(placement, glyph, theme)
                                .into_iter()
                                .find(|&at| {
                                    ring_contains_text(
                                        text_box(at, 8., theme.label_size),
                                        ring.inner + 1.,
                                        track_outer - 1.,
                                    )
                                })
                        } else {
                            compact_retrograde(glyph, ring.inner + 1.0, track_outer - 1.0, theme)
                        }
                    } else if single_dense {
                        Some(wheel.point(wheel.label - 12.0, display_longitude))
                    } else {
                        Some((x, y + 14.0))
                    }
                } else {
                    None
                },
            });
        }
        ring
    }

    // Place the visible R after all glyphs, pointers and house strokes exist.
    fn place_single_retrogrades(&mut self, theme: &Theme, wheel: &WheelLayout) {
        let mut occupied: Vec<_> = self
            .bodies
            .iter()
            .map(|body| body_box(body.placement.body, body.glyph, theme))
            .collect();
        let ticks = degree_ticks(wheel);
        let mut markers: Vec<Point> = Vec::new();
        let mut pointers = Vec::new();
        for body in &self.bodies {
            let mut previous = body.exact;
            for step in 1..=24 {
                let t = step as f64 / 24.0;
                let u = 1.0 - t;
                let at = (
                    u * u * body.exact.0
                        + 2.0 * u * t * body.control.0
                        + t * t * body.pointer_end.0,
                    u * u * body.exact.1
                        + 2.0 * u * t * body.control.1
                        + t * t * body.pointer_end.1,
                );
                pointers.push((previous, at));
                previous = at;
            }
        }
        // Connected retrograde neighbours share a side, including across 0°.
        let n = self.bodies.len();
        let mut group: Vec<usize> = (0..n).collect();
        for i in 0..n {
            for j in 0..i {
                if self.bodies[i].placement.retrograde && self.bodies[j].placement.retrograde {
                    let delta = (self.bodies[i].display - self.bodies[j].display + 180.0)
                        .rem_euclid(360.0)
                        - 180.0;
                    if delta.abs() <= 14.0 + PLACEMENT_EPS {
                        let from = group[i];
                        let to = group[j];
                        for g in &mut group {
                            if *g == from {
                                *g = to;
                            }
                        }
                    }
                }
            }
        }
        let mut left_group = vec![false; n];
        for (i, body) in self
            .bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| b.placement.retrograde)
        {
            let ((_, _), (right, bottom)) = body_box(body.placement.body, body.glyph, theme);
            let bounds = text_box((right + 4.5, bottom + 2.0), 8.0, theme.label_size);
            let line_block = self
                .houses
                .iter()
                .flat_map(|h| &h.lines)
                .any(|line| segment_box_distance(line.segment, &bounds) < 1.0 - PLACEMENT_EPS);
            let long_tick = ticks
                .iter()
                .step_by(10)
                .any(|&line| segment_box_distance(line, &bounds) < 1.0 - PLACEMENT_EPS);
            left_group[group[i]] |= line_block || long_tick;
        }
        for i in 0..self.bodies.len() {
            if !self.bodies[i].placement.retrograde {
                continue;
            }
            let glyph = self.bodies[i].glyph;
            let ((left, _), (right, bottom)) =
                body_box(self.bodies[i].placement.body, glyph, theme);
            let on_left = left_group[group[i]];
            let preferred = [(if on_left { left - 4.5 } else { right + 4.5 }, bottom + 2.0)];
            let grid = (-28_i32..=28).flat_map(|dy| {
                (-28_i32..=28)
                    .map(move |dx| (glyph.0 + f64::from(dx) * 2.0, glyph.1 + f64::from(dy) * 2.0))
            });
            let mut best: Option<(usize, f64, Point)> = None;
            for (index, at) in preferred.into_iter().chain(grid).enumerate() {
                let bounds = text_box(at, 8.0, theme.label_size);
                if (on_left && bounds.1 .0 > left) || (!on_left && bounds.0 .0 < right) {
                    continue;
                }
                let distance = (at.0 - glyph.0).hypot(at.1 - glyph.1);
                if index >= 1
                    && best
                        .as_ref()
                        .is_some_and(|(c, d, _)| *c == 0 && distance >= *d)
                {
                    continue;
                }
                let mut conflicts = usize::from(self.bodies.iter().enumerate().any(|(j, body)| {
                    j != i && (at.0 - body.glyph.0).hypot(at.1 - body.glyph.1) < distance + 2.0
                }));
                conflicts += usize::from(
                    markers
                        .iter()
                        .any(|p| (at.0 - p.0).hypot(at.1 - p.1) < 18.0),
                );
                conflicts += usize::from(!ring_contains_text(
                    bounds,
                    self.inner + 1.0,
                    self.track_outer - 1.0,
                ));
                conflicts += occupied
                    .iter()
                    .filter(|other| boxes_overlap(other, &bounds))
                    .count();
                conflicts += pointers
                    .iter()
                    .filter(|&&line| segment_box_distance(line, &bounds) < 1.0 - PLACEMENT_EPS)
                    .count();
                conflicts += self
                    .houses
                    .iter()
                    .flat_map(|houses| &houses.lines)
                    .filter(|line| {
                        segment_box_distance(line.segment, &bounds) < 1.0 - PLACEMENT_EPS
                    })
                    .count();
                let max_radius = [
                    bounds.0,
                    bounds.1,
                    (bounds.0 .0, bounds.1 .1),
                    (bounds.1 .0, bounds.0 .1),
                ]
                .iter()
                .map(|p| (p.0 - CENTER).hypot(p.1 - CENTER))
                .fold(0.0, f64::max);
                if max_radius >= wheel.band_inner - TICK_LENGTH_10_DEG - 1.0 {
                    conflicts += 1000
                        * usize::from(ticks.iter().any(|&line| {
                            segment_box_distance(line, &bounds) < 1.0 - PLACEMENT_EPS
                        }));
                }
                if index == 0 && conflicts == 0 {
                    best = Some((0, distance, at));
                    break;
                }
                if best
                    .as_ref()
                    .is_none_or(|(c, d, _)| conflicts < *c || (conflicts == *c && distance < *d))
                {
                    best = Some((conflicts, distance, at));
                }
            }
            let at = best.expect("retrograde candidate grid is nonempty").2;
            self.bodies[i].retrograde = Some(at);
            occupied.push(text_box(at, 8.0, theme.label_size));
            markers.push(at);
        }
    }

    fn number_at(&self, angle: f64) -> Point {
        point(CENTER, CENTER, self.number_radius, angle)
    }

    fn number_conflicts(&self, angle: f64, theme: &Theme) -> usize {
        let p = self.number_at(angle);
        let mut conflicts = self
            .houses
            .iter()
            .flat_map(|h| &h.lines)
            .filter(|line| {
                distance_to_segment(p, line.segment) < self.number_size + 3.0 - PLACEMENT_EPS
            })
            .count();
        conflicts += self
            .houses
            .iter()
            .flat_map(|h| &h.labels)
            .filter(|label| !label.axis && label.touches_badge(p, self.number_size))
            .count();
        conflicts += self
            .bodies
            .iter()
            .map(|body| {
                usize::from(if body.degrees {
                    (p.0 - body.glyph.0).hypot(p.1 - body.glyph.1)
                        < self.number_size + 50.0 * theme.planet_scale + 2.0 - PLACEMENT_EPS
                } else {
                    point_box_distance(p, &body.glyph_footprint(theme))
                        < self.number_size + 1.0 - PLACEMENT_EPS
                }) + usize::from(body.pointer_distance(p) < self.number_size + 4.0 - PLACEMENT_EPS)
                    + usize::from(body.label.is_some_and(|(x, y)| {
                        (p.0 - x).hypot(p.1 - y) < self.number_size + 13.0 - PLACEMENT_EPS
                    }))
                    + usize::from(
                        body.degrees
                            && body.retrograde.is_some_and(|(x, y)| {
                                (p.0 - x).hypot(p.1 - y) < self.number_size + 6.0 - PLACEMENT_EPS
                            }),
                    )
            })
            .sum::<usize>();
        conflicts
    }

    fn number_fits(&self, angle: f64, theme: &Theme) -> bool {
        self.number_conflicts(angle, theme) == 0
    }

    fn place_house_labels(&mut self, wheel: &WheelLayout, theme: &Theme) {
        let Some(houses) = &mut self.houses else {
            return;
        };
        let labels = std::mem::take(&mut houses.labels);
        for mut label in labels {
            if !label.axis {
                // Keep the sector midpoint and vary only the radial inset.
                let fits = [10., 8., 12., 16.].into_iter().any(|inset| {
                    let (x, y) = wheel.point(self.inner + inset, label.longitude);
                    label.position = (x, y + 3.);
                    !self.house_label_conflicts(&label, theme)
                });
                if !fits {
                    continue;
                }
            }
            self.houses.as_mut().unwrap().labels.push(label);
        }
    }

    fn body_boxes(&self, theme: &Theme) -> Vec<(usize, TextBox)> {
        self.bodies
            .iter()
            .enumerate()
            .flat_map(|(index, body)| {
                body.label
                    .map(|at| text_box(at, theme.label_length, theme.label_size))
                    .into_iter()
                    .chain(
                        body.retrograde
                            .filter(|_| body.degrees)
                            .map(|at| text_box(at, 8.0, theme.label_size)),
                    )
                    .map(move |bounds| (index, bounds))
            })
            .collect()
    }

    fn house_label_conflicts(&self, label: &houses::Label, theme: &Theme) -> bool {
        let houses = self.houses.as_ref().expect("house label");
        let own = label.bounds();
        if !ring_contains_text(own, self.inner, self.outer)
            || houses
                .lines
                .iter()
                .any(|line| segment_box_distance(line.segment, &own) < 1.0 - PLACEMENT_EPS)
            || self
                .body_boxes(theme)
                .iter()
                .any(|(_, other)| boxes_overlap(&own, other))
        {
            return true;
        }
        if houses.labels.iter().any(|other| {
            other.name != label.name && !other.axis && boxes_overlap(&own, &other.bounds())
        }) {
            return true;
        }
        self.bodies.iter().any(|body| {
            boxes_overlap(&body.glyph_footprint(theme), &own)
                || body
                    .pointer_segments()
                    .any(|line| segment_box_distance(line, &own) < 1.0 - PLACEMENT_EPS)
        })
    }
}

type TextBox = (Point, Point);

fn text_box((x, y): Point, width: f64, height: f64) -> TextBox {
    ((x - width / 2.0, y - height), (x + width / 2.0, y + 2.0))
}

fn boxes_overlap(a: &TextBox, b: &TextBox) -> bool {
    a.0 .0 < b.1 .0 - PLACEMENT_EPS
        && a.1 .0 > b.0 .0 + PLACEMENT_EPS
        && a.0 .1 < b.1 .1 - PLACEMENT_EPS
        && a.1 .1 > b.0 .1 + PLACEMENT_EPS
}

fn point_box_distance((x, y): Point, ((left, top), (right, bottom)): &TextBox) -> f64 {
    let nearest_x = x.clamp(*left, *right);
    let nearest_y = y.clamp(*top, *bottom);
    (x - nearest_x).hypot(y - nearest_y)
}

fn ring_contains_text(((left, top), (right, bottom)): TextBox, inner: f64, outer: f64) -> bool {
    [(left, top), (left, bottom), (right, top), (right, bottom)]
        .into_iter()
        .all(|(x, y)| {
            let radius = (x - CENTER).hypot(y - CENTER);
            radius >= inner - PLACEMENT_EPS && radius <= outer + PLACEMENT_EPS
        })
}

fn compact_retrograde(glyph: Point, inner: f64, outer: f64, theme: &Theme) -> Option<Point> {
    let half = 50.0 * theme.planet_scale;
    [
        (glyph.0 + half + 6.0, glyph.1 + half + 2.0),
        (glyph.0 - half - 6.0, glyph.1 + half + 2.0),
        (glyph.0 + half + 6.0, glyph.1 - half - 4.0),
        (glyph.0 - half - 6.0, glyph.1 - half - 4.0),
    ]
    .into_iter()
    .find(|&candidate| ring_contains_text(text_box(candidate, 8.0, theme.label_size), inner, outer))
}

fn distance_to_segment((x, y): Point, ((a, b), (c, d)): Segment) -> f64 {
    let (dx, dy) = (c - a, d - b);
    let t = (((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy)).clamp(0., 1.);
    (x - a - t * dx).hypot(y - b - t * dy)
}

fn place_ring_numbers(rings: &mut [Ring], theme: &Theme) {
    // Search from screen noon, independent of the chart orientation.
    let directions = || {
        (0_i32..1440).map(|i| {
            let step = (i + 1) / 2;
            270. + f64::from(if i % 2 == 1 { -step } else { step }) / 4.
        })
    };
    // Prefer a shared column with breathing room on both sides of each stroke.
    let shared = directions()
        .find(|&angle| {
            rings.iter().all(|r| {
                r.houses.iter().flat_map(|h| &h.lines).all(|line| {
                    distance_to_segment(r.number_at(angle), line.segment)
                        > r.number_size + 6. + PLACEMENT_EPS
                }) && r.number_fits(angle, theme)
            })
        })
        .or_else(|| directions().find(|&angle| rings.iter().all(|r| r.number_fits(angle, theme))));
    for ring in rings {
        let mut angle = shared
            .or_else(|| directions().find(|&a| ring.number_fits(a, theme)))
            .or_else(|| directions().min_by_key(|&angle| ring.number_conflicts(angle, theme)))
            .expect("at least one ring-number direction");
        if ring.number_conflicts(angle, theme) > 0 {
            let mut best = (
                ring.number_conflicts(angle, theme),
                angle,
                ring.number_radius,
            );
            for fraction in [0.35, 0.65, 0.45] {
                ring.number_radius = ring.inner + (ring.outer - ring.inner) * fraction;
                for candidate in directions() {
                    let score = ring.number_conflicts(candidate, theme);
                    if score < best.0 {
                        best = (score, candidate, ring.number_radius);
                    }
                    if score == 0 {
                        break;
                    }
                }
                if best.0 == 0 {
                    break;
                }
            }
            angle = best.1;
            ring.number_radius = best.2;
        }
        for _ in 0..12 {
            if ring.number_conflicts(angle, theme) == 0 {
                break;
            }
            let badge = ring.number_at(angle);
            if let Some(houses) = &mut ring.houses {
                houses
                    .labels
                    .retain(|label| label.axis || !label.touches_badge(badge, ring.number_size));
            }
            angle = directions()
                .find(|&candidate| ring.number_fits(candidate, theme))
                .or_else(|| {
                    directions().min_by_key(|&candidate| ring.number_conflicts(candidate, theme))
                })
                .expect("at least one ring-number direction");
        }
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
    theme: &Theme,
    badges: &mut Vec<(Point, usize)>,
    line_numbers: &mut Vec<(Point, usize)>,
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
    let mut fans = std::collections::BTreeMap::new();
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

        if rings.len() > 1 {
            for (reference, start, end, mask) in [
                (aspect.from, from, to, masks[0]),
                (aspect.to, to, from, masks[1]),
            ] {
                let key = chart.wheels[reference.wheel]
                    .position(reference.body)
                    .expect("validated endpoint");
                fans.entry(key)
                    .or_insert_with(Vec::new)
                    .push((start, end, mask));
            }
        }
        annotate(a, masks[0]);
        annotate(b, masks[1]);
        let glyph = aspect_position(
            from,
            to,
            &placed,
            rings.iter().filter_map(|r| r.houses.as_ref()),
            theme,
            rings.len() > 1,
        );
        placed.push(glyph);
        items.push(AspectLayout::Chord {
            kind: aspect.kind,
            from,
            to,
            glyph,
        });
    }
    if rings.len() > 1 && chart.settings.aspect_numbers.unwrap_or(false) {
        let dots: Vec<_> = ends
            .iter()
            .map(|e| layout.point(layout.aspect, e.0))
            .collect();
        for fan in fans.values() {
            label_pair(fan, &dots, &placed, line_numbers);
        }
        for (angle, mask) in clusters(ends) {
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

// Anchor at a real dot. Removing its whole neighbourhood bounds displacement
// even for a chain of close endpoints wrapping around the circle.
fn clusters(mut ends: Vec<(f64, u8)>) -> Vec<(f64, u8)> {
    let near = |a: f64, b: f64| {
        let d = (a - b).abs();
        d.min(360. - d) < 8.
    };
    let mut result = Vec::new();
    while !ends.is_empty() {
        let mut best = 0;
        let mut angle = 360.;
        for &(a, _) in &ends {
            let count = ends.iter().filter(|e| near(a, e.0)).count();
            if count > best || (count == best && a < angle) {
                best = count;
                angle = a;
            }
        }
        if best == 1 {
            result.extend(ends);
            break;
        }
        let mut mask = 0;
        ends.retain(|&(a, m)| {
            if near(a, angle) {
                mask |= m;
                false
            } else {
                true
            }
        });
        result.push((angle, mask));
    }
    result
}

// Commit both labels together. Stagger them so narrow forks remain legible.
fn label_pair(
    fan: &[(Point, Point, u8)],
    dots: &[Point],
    glyphs: &[Point],
    numbers: &mut Vec<(Point, usize)>,
) {
    let &[(_, _, a), (_, _, b)] = fan else { return };
    if a == b || !a.is_power_of_two() || !b.is_power_of_two() {
        return;
    }
    let mut pair = [((0., 0.), 0); 2];
    for (i, &(p, q, mask)) in fan.iter().enumerate() {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let length = dx.hypot(dy);
        let offset = if mask < a.max(b) { 32. } else { 48. };
        if length <= 2. * offset {
            return;
        }
        let at = (p.0 + dx * offset / length, p.1 + dy * offset / length);
        let distance = |(x, y): Point| (at.0 - x).hypot(at.1 - y);
        if distance_to_segment(at, (p, fan[1 - i].1)) < 8.
            || dots.iter().any(|&d| distance(d) < 11.)
            || glyphs.iter().any(|&g| distance(g) < 17.)
            || numbers.iter().any(|&(n, _)| distance(n) < 14.)
        {
            return;
        }
        pair[i] = (at, mask.trailing_zeros() as usize);
    }
    numbers.extend(pair);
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
    theme: &Theme,
    dense: bool,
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
    let fallback_intervals = intervals.clone();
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
    if !dense {
        let Some((left, right)) = merged
            .iter()
            .copied()
            .find(|&(lo, hi)| lo < -EPS && hi > EPS)
        else {
            return mid;
        };
        let offset = if right <= -left + EPS { right } else { left };
        if offset.abs() > limit + EPS {
            return mid;
        }
        return (mid.0 + offset * ux, mid.1 + offset * uy);
    }
    let mut best: Option<f64> = None;
    let mut consider = |from: f64, to: f64| {
        let candidate = 0.0_f64.clamp(from, to);
        let replace = best.is_none_or(|current| {
            candidate.abs() < current.abs() - EPS
                || ((candidate.abs() - current.abs()).abs() <= EPS && candidate > current)
        });
        if replace {
            best = Some(candidate);
        }
    };
    let mut cursor = -limit;
    for (lo, hi) in merged {
        if hi < -limit || lo > limit {
            continue;
        }
        let lo = lo.max(-limit);
        let hi = hi.min(limit);
        if cursor <= lo {
            consider(cursor, lo);
        }
        cursor = cursor.max(hi);
    }
    if cursor <= limit {
        consider(cursor, limit);
    }
    let offset = best.unwrap_or_else(|| least_aspect_overlap(limit, &fallback_intervals));
    (mid.0 + offset * ux, mid.1 + offset * uy)
}

fn least_aspect_overlap(limit: f64, intervals: &[(f64, f64)]) -> f64 {
    let mut candidates = vec![0.0, -limit, limit];
    for &(lo, hi) in intervals {
        if hi < -limit || lo > limit {
            continue;
        }
        let lo = lo.max(-limit);
        let hi = hi.min(limit);
        candidates.extend([lo, (lo + hi) / 2.0, hi]);
    }
    let mut best: Option<(usize, f64, f64)> = None;
    for candidate in candidates {
        let mut count = 0;
        let mut depth = 0.0;
        for &(lo, hi) in intervals {
            if candidate > lo + EPS && candidate < hi - EPS {
                count += 1;
                depth += (candidate - lo).min(hi - candidate);
            }
        }
        let replace = best.is_none_or(|(best_count, best_depth, current)| {
            count < best_count
                || (count == best_count
                    && (depth < best_depth - EPS
                        || ((depth - best_depth).abs() <= EPS
                            && (candidate.abs() < current.abs() - EPS
                                || ((candidate.abs() - current.abs()).abs() <= EPS
                                    && candidate > current)))))
        });
        if replace {
            best = Some((count, depth, candidate));
        }
    }
    best.map_or(0.0, |(_, _, candidate)| candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, theme::NEOREGUL_GOLD};

    #[test]
    fn spreading_breaks_float_ties_by_source_angle_then_input_order() {
        for (sun, later) in [("10.00000000000000001", true), ("10.0", false)] {
            let chart = parse(&format!("chart\nSUN {sun}\nLUN 10")).unwrap();
            let l = layout(&chart, &NEOREGUL_GOLD);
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
            let drawing = layout(&chart, &NEOREGUL_GOLD);
            let bodies = &drawing.rings[0].bodies;
            assert!(bodies[0].glyph.1 < bodies[1].glyph.1);
        }
    }

    #[test]
    fn nearest_clear_gap_prefers_first_endpoint_and_allows_tangency() {
        let place = |points: &[Point]| {
            aspect_position((-90., 0.), (90., 0.), points, None, &NEOREGUL_GOLD, false)
        };
        assert_eq!(place(&[(0., 0.)]), (-20., 0.));
        assert_eq!(place(&[(0., 0.), (-30., 0.)]), (20., 0.));
        assert_eq!(place(&[(0., 0.), (-40., 0.)]), (-20., 0.));
        assert_eq!(place(&[(0., 20.)]), (0., 0.));
        assert_eq!(place(&[(5., 12.)]), (-11., 0.));
        assert_eq!(
            aspect_position(
                (-32., 0.),
                (32., 0.),
                &[(0., 0.)],
                None,
                &NEOREGUL_GOLD,
                false
            ),
            (0., 0.)
        );
    }

    #[test]
    fn axis_markers_clear_every_possible_gap() {
        let chart = parse(include_str!("../../../examples/houses.nrchart")).unwrap();
        let l = layout(&chart, &NEOREGUL_GOLD);
        let reach = l.wheel.aspect + NEOREGUL_GOLD.gap_radius;
        for line in &l.rings[0].houses.as_ref().unwrap().lines {
            match line.marker {
                Some(AxisMarker::Circle {
                    center: (x, y),
                    radius,
                }) => assert!(
                    (x - CENTER).hypot(y - CENTER) - radius - NEOREGUL_GOLD.axis_stroke_width / 2.0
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
            let l = layout(&chart, &NEOREGUL_GOLD);
            aspect_position(
                (x - 90., y),
                (x + 90., y),
                &[],
                l.rings[0].houses.as_ref(),
                &NEOREGUL_GOLD,
                false,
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
        let l = layout(&chart, &NEOREGUL_GOLD);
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
        let l = layout(&chart, &NEOREGUL_GOLD);
        assert_eq!(l.wheel.origin, 0.0);
        let explicit = parse(&format!(
            "settings\norient asc\nhouses off\nangles off\nend\n{GRID}ASC 47"
        ))
        .unwrap();
        let l = layout(&explicit, &NEOREGUL_GOLD);
        assert_eq!(l.wheel.origin, 47.0);
        assert!(l.rings[0].houses.is_none());
        assert_eq!(l.canvas, (600.0, 600.0));
    }

    #[test]
    fn only_coinciding_axes_replace_cusps_on_both_sides() {
        for (asc, count) in [("0 Gem", 12), ("60.00000001", 14)] {
            let chart = parse(&format!("{GRID}ASC {asc}")).unwrap();
            let houses = layout(&chart, &NEOREGUL_GOLD)
                .rings
                .remove(0)
                .houses
                .unwrap();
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

    fn house_names(chart: &Chart) -> Vec<Vec<&'static str>> {
        layout(chart, &NEOREGUL_GOLD)
            .rings
            .iter()
            .map(|ring| {
                let houses = ring.houses.as_ref().unwrap();
                houses.labels.iter().map(|label| label.name).collect()
            })
            .collect()
    }

    const AXES_REPLACE_CUSPS: [&str; 12] = [
        "Asc", "Dsc", "MC", "IC", "II", "III", "V", "VI", "VIII", "IX", "XI", "XII",
    ];

    #[test]
    fn axes_replace_cusps_despite_f64_error() {
        // The supplied H4 and the axes differ in the last digits.
        let body = "H1 157.86700438154753\nH2 180\nH3 208\nH4 238.8971640357475\nH5 272\nH6 306\nASC 157.86700438154756\nMC 58.89716403574746\n";
        let single = parse(&format!("chart\n{body}")).unwrap();
        assert_eq!(house_names(&single), [AXES_REPLACE_CUSPS]);
        let double = parse(&format!("chart as A\n{body}end\nchart as B\n{body}end")).unwrap();
        assert_eq!(
            house_names(&double),
            [[
                "Asc", "Dsc", "MC", "IC", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX",
                "X", "XI", "XII",
            ]; 2]
        );
    }

    #[test]
    fn axes_replace_cusps_across_the_zodiac_seam() {
        let below = 360.0_f64.next_down();
        for (asc, h1) in [(below, 0.0), (0.0, below), (4.3e-14, below)] {
            let mut chart = parse(&format!(
                "chart\nH1 {h1}\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150"
            ))
            .unwrap();
            chart.wheels[0]
                .asc
                .as_mut()
                .unwrap()
                .set_longitude(crate::Longitude::from_degrees(asc).unwrap());
            assert_eq!(house_names(&chart), [AXES_REPLACE_CUSPS]);
        }
    }

    #[test]
    fn axis_tolerance_is_a_billionth_of_a_degree() {
        for (asc, replaced) in [
            ("30.000000001", true),
            ("29.999999999", true),
            ("30.0000000010001", false),
            ("29.9999999989999", false),
        ] {
            let chart = parse(&format!("{GRID}ASC {asc}")).unwrap();
            let names = &house_names(&chart)[0];
            for name in ["I", "VII"] {
                assert_eq!(!names.contains(&name), replaced, "{asc}");
            }
        }
    }

    #[test]
    fn axis_replaces_only_the_nearest_cusp() {
        let grid = GRID.replace("H2 60", "H2 30.0000000001");
        for (asc, kept, replaced) in [
            ("30", ["II", "VIII"], ["I", "VII"]),
            ("30.00000000009", ["I", "VII"], ["II", "VIII"]),
        ] {
            let chart = parse(&format!("{grid}ASC {asc}")).unwrap();
            let names = &house_names(&chart)[0];
            assert!(kept.iter().all(|name| names.contains(name)));
            assert!(!replaced.iter().any(|name| names.contains(name)));
        }
    }

    #[test]
    fn equal_houses_keep_the_separate_midheaven() {
        let chart = parse(&format!("{GRID}ASC 30\nMC 295")).unwrap();
        assert_eq!(
            house_names(&chart),
            [[
                "Asc", "Dsc", "MC", "IC", "II", "III", "IV", "V", "VI", "VIII", "IX", "X", "XI",
                "XII"
            ]]
        );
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
            let houses = layout(&chart, &NEOREGUL_GOLD)
                .rings
                .remove(0)
                .houses
                .unwrap();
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
        let l = layout(&chart, &NEOREGUL_GOLD);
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
        let l = layout(&chart, &NEOREGUL_GOLD);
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

    #[test]
    fn retrograde_stays_two_units_from_glyph_and_inside_ring_at_every_degree() {
        for density in [Density::Dense, Density::Compact] {
            let mut theme = NEOREGUL_GOLD;
            theme.planet_scale = if density == Density::Compact {
                0.13
            } else {
                0.20
            };
            for degree in 0..360 {
                let source = format!(
                    "chart as A\nSUN {degree} R\nend\nchart as B\nSUN {} R\nend",
                    (degree + 90) % 360
                );
                let chart = parse(&source).unwrap();
                let result = layout(&chart, &theme);
                for ring in result.rings {
                    for body in ring.bodies {
                        let Some(retrograde) = body.retrograde else {
                            continue;
                        };
                        let bounds = text_box(retrograde, 8.0, theme.label_size);
                        assert!(ring_contains_text(
                            bounds,
                            ring.inner + 1.0,
                            ring.track_outer - 1.0,
                        ));
                        let ((glyph_left, _), (glyph_right, _)) =
                            body_box(body.placement.body, body.glyph, &theme);
                        let gap = (bounds.0 .0 - glyph_right)
                            .max(glyph_left - bounds.1 .0)
                            .max(0.0);
                        assert!((0.5 - 1e-8..=2.0 + 1e-8).contains(&gap));
                        assert_eq!(
                            point_box_distance(retrograde, &body.glyph_footprint(&theme)),
                            0.0
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn retrograde_without_degrees_shares_the_planet_footprint() {
        let chart = parse("chart as A\nSUN 0 R\nend\nchart as B\nSUN 90 R\nend").unwrap();
        let result = layout(&chart, &NEOREGUL_GOLD);
        for ring in result.rings {
            for body in ring.bodies {
                assert!(!body.degrees);
                assert!(body.label.is_none());
                let retrograde = body.retrograde.unwrap();
                assert!(ring_contains_text(
                    text_box(retrograde, 8.0, NEOREGUL_GOLD.label_size),
                    ring.inner + 1.0,
                    ring.track_outer - 1.0,
                ));
                assert_eq!(
                    point_box_distance(retrograde, &body.glyph_footprint(&NEOREGUL_GOLD)),
                    0.0
                );
            }
        }
    }

    #[test]
    fn isolated_retrograde_prefers_lower_right() {
        let chart = parse("settings\ndegrees off\nend\nchart as A\nSUN 0 R\nend").unwrap();
        let result = layout(&chart, &NEOREGUL_GOLD);
        let body = &result.rings[0].bodies[0];
        let (_, (right, bottom)) = body_box(body.placement.body, body.glyph, &NEOREGUL_GOLD);
        assert_eq!(body.retrograde, Some((right + 4.5, bottom + 2.0)));
    }

    #[test]
    fn single_retrograde_clears_all_scale_ticks_at_every_rotation() {
        for density in ["", "density dense\n", "density compact\n"] {
            for degree in 0..360 {
                let source = format!("settings\n{density}degrees off\norient asc A\nend\nchart as A\nASC {degree}\nURANUS 276 R\nNEPTUNE 282 R\nSATURN 289 R\nend\n");
                let chart = parse(&source).unwrap();
                let result = layout(&chart, &NEOREGUL_GOLD);
                let mut side = None;
                for body in &result.rings[0].bodies {
                    let at = body.retrograde.expect("R remains visible");
                    let current_side = at.0 < body.glyph.0;
                    if let Some(first) = side {
                        assert_eq!(current_side, first, "{density} {degree}°");
                    }
                    side = Some(current_side);
                    let bounds = text_box(
                        body.retrograde.expect("R remains visible"),
                        8.0,
                        NEOREGUL_GOLD.label_size,
                    );
                    assert!(result.ticks.iter().all(|&tick| segment_box_distance(tick, &bounds) >= 1.0 - PLACEMENT_EPS), "{density} {degree}°: {bounds:?}");
                }
            }
        }
    }

    #[test]
    fn clustered_single_retrogrades_clear_planets_and_each_other() {
        for density in ["", "density dense\n", "density compact\n"] {
            let source = format!("settings\n{density}degrees off\nend\nchart as A\nURANUS 276 R\nNEPTUNE 282 R\nSATURN 289 R\nend\n");
            let chart = parse(&source).unwrap();
            let result = layout(&chart, &NEOREGUL_GOLD);
            let ring = &result.rings[0];
            let mut placed = Vec::new();
            for body in &ring.bodies {
                let at = body.retrograde.expect("every R must remain visible");
                let bounds = text_box(at, 8.0, NEOREGUL_GOLD.label_size);
                assert!(
                    ring_contains_text(bounds, ring.inner + 1.0, ring.track_outer - 1.0),
                    "{density}"
                );
                assert!(
                    ring.bodies.iter().all(|other| !boxes_overlap(
                        &bounds,
                        &body_box(other.placement.body, other.glyph, &NEOREGUL_GOLD)
                    )),
                    "{density}"
                );
                assert!(
                    placed.iter().all(|other| !boxes_overlap(&bounds, other)),
                    "{density}"
                );
                let distance = (at.0 - body.glyph.0).hypot(at.1 - body.glyph.1);
                assert!(
                    ring.bodies
                        .iter()
                        .filter(|other| other.placement.body != body.placement.body)
                        .all(|other| (at.0 - other.glyph.0).hypot(at.1 - other.glyph.1)
                            >= distance + 2.0 - PLACEMENT_EPS),
                    "{density}"
                );
                assert!(
                    ring.houses
                        .iter()
                        .flat_map(|house| &house.lines)
                        .all(|line| segment_box_distance(line.segment, &bounds)
                            >= 1.0 - PLACEMENT_EPS)
                );
                for other in &ring.bodies {
                    let mut previous = other.exact;
                    for step in 1..=24 {
                        let t = step as f64 / 24.0;
                        let u = 1.0 - t;
                        let at = (
                            u * u * other.exact.0
                                + 2.0 * u * t * other.control.0
                                + t * t * other.pointer_end.0,
                            u * u * other.exact.1
                                + 2.0 * u * t * other.control.1
                                + t * t * other.pointer_end.1,
                        );
                        assert!(
                            segment_box_distance((previous, at), &bounds) >= 1.0 - PLACEMENT_EPS,
                            "{density}"
                        );
                        previous = at;
                    }
                }
                placed.push(bounds);
            }
        }
    }

    #[test]
    fn retrograde_fallback_remains_visible_without_ring_space() {
        let chart = parse("settings\ndegrees off\nend\nchart as A\nSUN 0 R\nend").unwrap();
        let mut result = layout(&chart, &NEOREGUL_GOLD);
        let ring = &mut result.rings[0];
        ring.inner = ring.track_outer + 1.0;
        ring.place_single_retrogrades(&NEOREGUL_GOLD, &result.wheel);
        let first = ring.bodies[0].retrograde.expect("fallback retains R");
        assert!(!ring_contains_text(
            text_box(first, 8.0, NEOREGUL_GOLD.label_size),
            ring.inner + 1.0,
            ring.track_outer - 1.0
        ));
        ring.place_single_retrogrades(&NEOREGUL_GOLD, &result.wheel);
        assert_eq!(ring.bodies[0].retrograde, Some(first));
    }

    #[test]
    fn crowded_single_chart_never_drops_retrogrades() {
        let source = "settings\ndegrees off\nend\nchart as A\nSUN 0 R\nLUN 0 R\nMER 0 R\nVEN 0 R\nMAR 0 R\nJUP 0 R\nSAT 0 R\nURA 0 R\nNEP 0 R\nPLU 0 R\nend";
        let chart = parse(source).unwrap();
        let result = layout(&chart, &NEOREGUL_GOLD);
        assert_eq!(
            result.rings[0]
                .bodies
                .iter()
                .filter(|body| body.retrograde.is_some())
                .count(),
            10
        );
    }

    #[test]
    fn axis_placement_is_stable_at_tangencies() {
        let profile = Profile::new(Density::Dense);
        let wheel = WheelLayout::DEFAULT;
        // At zero degrees the left edge is exactly on the canvas margin.
        let metrics = houses::LabelMetrics {
            width: 28.,
            ascent: 14.,
        };
        let (_, ((left, top), (right, bottom))) =
            axis_bounds(&wheel, profile.axis_label, 0., metrics);
        for delta in [-1e-9, 0., 1e-9] {
            let ticks = [((right + 2. + delta, top), (right + 2. + delta, bottom))];
            let fixed = [((left, bottom + delta), (right, bottom + 20.))];
            let boxes = [((left, top - 20.), (right, top + delta))];
            let context = AxisContext {
                wheel: &wheel,
                profile,
                ticks: &ticks,
                fixed: &fixed,
            };
            let shifted = ((left + delta, top), (right + delta, bottom));
            assert!(axis_fits(
                profile,
                shifted,
                boxes.len(),
                &boxes,
                &ticks,
                &fixed
            ));
            assert_eq!(
                search_axis_label(0., metrics, delta, 360., &boxes, &context),
                Some((0., profile.axis_label))
            );
            let band_edge = CENTER - profile.band_outer - 2. + delta;
            let bounds = ((band_edge - 28., top), (band_edge, bottom));
            assert!(axis_fits(profile, bounds, 0, &[], &[], &[]));
        }
        let inside_band = ((left + 2., top), (right + 2., bottom));
        assert!(!axis_fits(profile, inside_band, 0, &[], &[], &[]));
    }

    #[test]
    fn single_density_house_labels_fit_lines_markers_band_and_canvas() {
        for density in [Density::Dense, Density::Compact] {
            let (name, profile) = match density {
                Density::Dense => ("dense", Profile::new(density)),
                Density::Compact => ("compact", Profile::new(density)),
            };
            // Match the keyword independently of the checkout's line endings.
            let source = include_str!("../../../examples/houses.nrchart").replacen(
                "settings",
                &format!("settings\ndensity {name}\nlegend off"),
                1,
            );
            let chart = parse(&source).unwrap();
            assert_eq!(chart.settings.density, Some(density));
            assert_eq!(chart.settings.legend, Some(false));
            let result = layout(&chart, &NEOREGUL_GOLD);
            let houses = result.rings[0].houses.as_ref().unwrap();
            assert_eq!(houses.labels.len(), 12);
            assert!(houses.lines[0].segment.0 == result.center);
            let ticks: Vec<_> = houses.lines.iter().map(|line| line.segment).collect();
            let fixed: Vec<_> = houses
                .lines
                .iter()
                .filter_map(|line| line.marker.as_ref())
                .map(|marker| match *marker {
                    AxisMarker::Arrow { tip, base: (a, b) } => (
                        (tip.0.min(a.0).min(b.0) - 1.0, tip.1.min(a.1).min(b.1) - 1.0),
                        (tip.0.max(a.0).max(b.0) + 1.0, tip.1.max(a.1).max(b.1) + 1.0),
                    ),
                    AxisMarker::Circle { center, radius } => (
                        (center.0 - radius - 1.0, center.1 - radius - 1.0),
                        (center.0 + radius + 1.0, center.1 + radius + 1.0),
                    ),
                })
                .collect();
            let boxes: Vec<_> = houses.labels.iter().map(houses::Label::bounds).collect();
            for (index, label) in houses.labels.iter().enumerate() {
                assert!(
                    axis_fits(profile, boxes[index], index, &boxes, &ticks, &fixed),
                    "{name} {}",
                    label.name,
                );
            }
            assert!(result.rings[0]
                .bodies
                .iter()
                .all(|body| body.pointer_path.is_empty()));
            let expected_aspect = if density == Density::Compact {
                137.0
            } else {
                213.0
            };
            assert_eq!(result.wheel.aspect, expected_aspect);
            let mut saw_retrograde = false;
            let radius = |p: Point| (p.0 - CENTER).hypot(p.1 - CENTER);
            for body in &result.rings[0].bodies {
                let glyph_radius = radius(body.glyph);
                let label_radius = radius(body.label.unwrap());
                assert!(glyph_radius > label_radius);
                let glyph_extent = if density == Density::Compact {
                    6.5
                } else {
                    10.0
                };
                assert!(glyph_radius + glyph_extent < result.wheel.band_inner - TICK_LENGTH_10_DEG);
                if let Some(retrograde) = body.retrograde {
                    saw_retrograde = true;
                    let retrograde_radius = radius(retrograde);
                    assert!(retrograde_radius > expected_aspect);
                    assert!(retrograde_radius < label_radius);
                }
            }
            assert!(saw_retrograde);
        }
    }
}

#[cfg(test)]
mod several_charts {
    use super::*;
    use crate::parse;

    const THEMES: [&str; 6] = [
        "neoregul",
        "neoregul-light",
        "neoregul-gold",
        "classic",
        "slate",
        "ink",
    ];

    fn distance(p: Point, q: Point) -> f64 {
        (p.0 - q.0).hypot(p.1 - q.1)
    }

    #[test]
    fn clusters_wrap_and_ignore_input_order() {
        let mut ends = vec![(356., 1), (0., 2), (4., 4), (8., 8)];
        let expected = vec![(0., 7), (8., 8)];
        assert_eq!(clusters(ends.clone()), expected);
        ends.reverse();
        assert_eq!(clusters(ends), expected);
    }

    #[test]
    fn crowded_numbers_stay_local_and_clear_in_every_theme() {
        for count in 2..=4 {
            let mut source = String::from("settings\naspect-numbers on\ndegrees on\nend\n");
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!(
                    "chart as {id}\nSUN 356\nMER 359\nVEN 1\nMAR 3\nLUN 6\nJUP 180\nend\n"
                ));
            }
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!("aspects {id}\nmode auto\nend\n"));
            }
            let chart = parse(&source).unwrap();
            for name in THEMES {
                let result = layout(&chart, crate::theme::resolve(Some(name)).unwrap());
                let badges = &result.badges;
                assert_eq!(badges.len(), 2 * count);
                for (i, &(p, ring)) in badges.iter().enumerate() {
                    assert_eq!(ring, i % count);
                    for &(other, _) in &badges[..i] {
                        assert!(distance(p, other) > 17.9);
                    }
                }
                // Every contributing dot must have its ring in reach, including
                // the outermost slot at radius 228 and the 4-unit text offset.
                for item in result.aspects.unwrap() {
                    let dots = match item {
                        AspectLayout::Conjunction(p) => [p, p],
                        AspectLayout::Chord { from, to, .. } => [from, to],
                    };
                    for dot in dots {
                        for i in 0..count {
                            assert!(badges.iter().any(
                                |&((x, y), ring)| ring == i && distance((x + 4., y), dot) < 77.
                            ));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn shared_longitude_labels_both_chords_or_neither() {
        for count in 2..=4 {
            for (end, expected) in [(120, 2), (92, 0)] {
                let mut source = format!(
                    "settings\naspect-numbers on\nend\nchart as A\nSUN 0\nMAR 90\nend\nchart as B\nSUN 0\nMAR {end}\nend\n"
                );
                for id in ["C", "D"].iter().take(count - 2) {
                    source.push_str(&format!("chart as {id}\nSUN 30\nend\n"));
                }
                source.push_str("aspects A\nmode auto\nend\naspects B\nmode auto\nend\n");
                let chart = parse(&source).unwrap();
                for name in THEMES {
                    let theme = crate::theme::resolve(Some(name)).unwrap();
                    let result = layout(&chart, theme);
                    let labels = &result.line_numbers;
                    assert_eq!(labels.len(), expected);
                    let start = result.wheel.point(result.wheel.aspect, 0.);
                    for i in 0..2 {
                        assert!(result
                            .badges
                            .iter()
                            .any(|&(p, r)| r == i && distance(start, p) < 33.));
                    }
                    for (i, &(p, ring)) in labels.iter().enumerate() {
                        assert_eq!(ring, i);
                        assert!((distance(p, start) - [32., 48.][i]).abs() < 1e-8);
                        let to = result.wheel.point(result.wheel.aspect, [90., 120.][i]);
                        assert!(distance_to_segment(p, (start, to)) < 1e-8);
                        assert!(labels[..i]
                            .iter()
                            .all(|&(other, _)| distance(p, other) >= 14.));
                        assert!(result
                            .badges
                            .iter()
                            .all(|&(other, _)| distance(p, other) > 15.));
                        for item in result.aspects.as_ref().unwrap() {
                            let AspectLayout::Chord {
                                from, to, glyph, ..
                            } = *item
                            else {
                                panic!()
                            };
                            assert!(distance(p, glyph) >= 17.);
                            assert!(distance(p, from) >= 11. && distance(p, to) >= 11.);
                        }
                    }
                    if expected == 2 {
                        let themed =
                            source.replacen("settings\n", &format!("settings\ntheme {name}\n"), 1);
                        let svg = crate::render(&themed).unwrap();
                        assert_eq!(
                            svg.matches(&format!(r#"r="6.5" fill="{}""#, theme.glyph_gap))
                                .count(),
                            2
                        );
                    }
                }
            }
        }
    }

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
        let chart = parse("settings\naspect-numbers on\nend\nchart as A\nSUN 359\nMAR 1\nend\nchart as B\nSUN 358\nMAR 2\nend\naspects A\nSUN -0- MAR\nend\naspects B\nSUN -0- MAR\nend").unwrap();
        let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
        assert_eq!(result.aspects.unwrap().len(), 2);
        assert_eq!(
            result.badges.iter().map(|b| b.1).collect::<Vec<_>>(),
            [0, 1]
        );
    }

    #[test]
    fn axes_stay_in_their_ring_and_labels_clear_the_band_and_canvas() {
        for density in [Density::Dense, Density::Compact] {
            for count in [2, 4] {
                let name = match density {
                    Density::Dense => "dense",
                    Density::Compact => "compact",
                };
                let mut source = format!("settings\ndensity {name}\nlegend off\nend\n");
                for (chart, id) in ["A", "B", "C", "D"].into_iter().take(count).enumerate() {
                    let base = chart * 37;
                    source.push_str(&format!(
                        "chart as {id}\nH1 {}\nH2 {}\nH3 {}\nH4 {}\nH5 {}\nH6 {}\nASC {}\nMC {}\nSUN 15\nend\n",
                        base,
                        base + 30,
                        base + 60,
                        base + 90,
                        base + 120,
                        base + 150,
                        base + 3,
                        base + 93,
                    ));
                }
                let chart = parse(&source).unwrap();
                let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
                let profile = Profile::multi(density);
                let compact = density == Density::Compact;
                let margin = if compact { 4.0 } else { 8.0 };
                let left = CENTER - profile.canvas_side / 2.0 + margin;
                let right = CENTER + profile.canvas_side / 2.0 - margin;
                let mut labels = Vec::new();
                for ring in &result.rings {
                    let houses = ring.houses.as_ref().unwrap();
                    for line in &houses.lines {
                        if !matches!(line.stroke, Stroke::Asc | Stroke::Mc) {
                            continue;
                        }
                        assert!(!matches!(line.marker, Some(AxisMarker::Circle { .. })));
                        for endpoint in [line.segment.0, line.segment.1] {
                            let radius = distance(endpoint, result.center);
                            assert!(radius >= ring.inner - 1e-8 && radius <= ring.outer + 1e-8);
                        }
                        let extension = line.extension.unwrap();
                        let mut radii = [
                            distance(extension.0, result.center),
                            distance(extension.1, result.center),
                        ];
                        radii.sort_by(f64::total_cmp);
                        assert!((radii[0] - (profile.band_outer + 2.0)).abs() < 1e-8);
                        assert!(
                            (radii[1] - (profile.band_outer + if compact { 14.0 } else { 22.0 }))
                                .abs()
                                < 1e-8
                        );
                    }
                    for label in houses.labels.iter().filter(|label| label.axis) {
                        let bounds = label.bounds();
                        assert!(bounds.0 .0 >= left && bounds.1 .0 <= right);
                        assert!(bounds.0 .1 >= left && bounds.1 .1 <= right);
                        assert!(
                            point_box_distance(result.center, &bounds) >= profile.band_outer + 2.0,
                            "{name} {} at {:?}: distance {}, bounds {:?}",
                            label.name,
                            label.position,
                            point_box_distance(result.center, &bounds),
                            bounds,
                        );
                        assert!(
                            labels.iter().all(|other| !boxes_overlap(&bounds, other)),
                            "{name} {} at {:?}: bounds {:?}; previous {:?}",
                            label.name,
                            label.position,
                            bounds,
                            labels,
                        );
                        labels.push(bounds);
                    }
                }
            }
        }
    }

    #[test]
    fn axis_labels_preserve_circular_tick_order() {
        for density in [Density::Dense, Density::Compact] {
            let name = if density == Density::Compact {
                "compact"
            } else {
                "dense"
            };
            let mut source = format!("settings\ndensity {name}\nlegend off\nend\n");
            for chart in 0..4 {
                let base = chart * 10;
                source.push_str(&format!(
                    "chart as {}\nASC {}\nMC {}\nend\n",
                    ["A", "B", "C", "D"][chart],
                    base + 10,
                    base + 100,
                ));
            }
            let chart = parse(&source).unwrap();
            let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
            let mut entries = Vec::new();
            for (ring, wheel) in result.rings.iter().enumerate() {
                let base = ring * 10;
                for label in wheel
                    .houses
                    .iter()
                    .flat_map(|houses| &houses.labels)
                    .filter(|label| label.axis)
                {
                    let offset = match label.name {
                        "Asc" => 10,
                        "Dsc" => 190,
                        "MC" => 100,
                        "IC" => 280,
                        _ => panic!("axis label"),
                    };
                    entries.push((base + offset, ring, label.name, label.longitude));
                }
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(b.2)));
            let mut largest_gap = 0;
            let mut start = 0;
            for index in 0..entries.len() {
                let next = if index + 1 == entries.len() {
                    entries[0].0 + 360
                } else {
                    entries[index + 1].0
                };
                let gap = next - entries[index].0;
                if gap > largest_gap {
                    largest_gap = gap;
                    start = (index + 1) % entries.len();
                }
            }
            entries.rotate_left(start);
            let mut turn = 0;
            let mut previous_exact = None;
            let mut previous_display = None;
            for (exact, _, name, display) in entries {
                if previous_exact.is_some_and(|previous| exact < previous) {
                    turn += 360;
                }
                let display = display + f64::from(turn);
                if let Some(previous) = previous_display {
                    assert!(display + EPS >= previous, "{name} {name} is out of order");
                }
                previous_exact = Some(exact);
                previous_display = Some(display);
            }
        }
    }

    #[test]
    fn oversized_custom_marker_does_not_push_labels_off_canvas() {
        let chart = parse("settings\ndensity compact\nend\nchart as A\nMC 17\nend").unwrap();
        let mut theme = crate::theme::NEOREGUL_GOLD;
        theme.mc_radius = 1000.;
        let result = layout(&chart, &theme);
        let profile = Profile::new(Density::Compact);
        let labels = &result.rings[0].houses.as_ref().unwrap().labels;
        assert_eq!(labels.len(), 2);
        for label in labels {
            assert!(profile.contains(label.bounds()));
        }
    }

    #[test]
    fn axis_labels_fit_at_every_degree_and_ring_count() {
        for (density, name) in [(Density::Dense, "dense"), (Density::Compact, "compact")] {
            for near in [false, true] {
                for degree in 0..360 {
                    let mut source = format!("settings\ndensity {name}\nlegend off\nend\n");
                    for (i, id) in ["A", "B", "C", "D"].into_iter().enumerate() {
                        let axis = (degree + if near { i } else { 0 }) % 360;
                        source.push_str(&format!(
                            "chart as {id}\nASC {axis}\nMC {}\nend\n",
                            (axis + 90) % 360
                        ));
                        let chart = parse(&source).unwrap();
                        let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
                        let profile = if i == 0 {
                            Profile::new(density)
                        } else {
                            Profile::multi(density)
                        };
                        if i > 0 {
                            let mut ordered = Vec::new();
                            for (ring_index, ring) in result.rings.iter().enumerate() {
                                let axis = (degree + if near { ring_index } else { 0 }) % 360;
                                for (label_index, label) in
                                    ring.houses.iter().flat_map(|h| &h.labels).enumerate()
                                {
                                    let offset = match label.name {
                                        "Asc" => 0,
                                        "MC" => 90,
                                        "Dsc" => 180,
                                        "IC" => 270,
                                        _ => unreachable!(),
                                    };
                                    ordered.push((
                                        (axis + offset) % 360,
                                        ring_index,
                                        label_index,
                                        label.longitude,
                                    ));
                                }
                            }
                            ordered.sort_by_key(|entry| (entry.0, entry.1, entry.2));
                            let descents = (0..ordered.len())
                                .filter(|&j| {
                                    ordered[(j + 1) % ordered.len()].3 + EPS < ordered[j].3
                                })
                                .count();
                            assert!(
                                descents <= 1,
                                "{name} {} charts, {degree}°, near={near}: {ordered:?}",
                                i + 1
                            );
                        }
                        let houses = result
                            .rings
                            .iter()
                            .filter_map(|r| r.houses.as_ref())
                            .collect::<Vec<_>>();
                        assert_eq!(houses.len(), i + 1);
                        let mut placed = Vec::new();
                        for house in &houses {
                            assert_eq!(house.labels.len(), 4);
                            for label in &house.labels {
                                let bounds = label.bounds();
                                let info = || {
                                    format!(
                                        "{name} {} charts, {degree}° {} {bounds:?}",
                                        i + 1,
                                        label.name
                                    )
                                };
                                assert!(profile.contains(bounds), "{}", info());
                                assert!(
                                    point_box_distance(result.center, &bounds)
                                        >= profile.band_outer + 2. - EPS,
                                    "{}",
                                    info()
                                );
                                for line in houses.iter().flat_map(|h| &h.lines) {
                                    if let Some(extension) = line.extension {
                                        assert!(
                                            segment_box_distance(extension, &bounds) >= 2.0 - EPS,
                                            "{}",
                                            info()
                                        );
                                    }
                                    if let Some(AxisMarker::Arrow { tip, base: (a, b) }) =
                                        line.marker
                                    {
                                        for edge in [(tip, a), (a, b), (b, tip)] {
                                            assert!(
                                                segment_box_distance(edge, &bounds) >= 1. - EPS,
                                                "{}",
                                                info()
                                            );
                                        }
                                    }
                                }
                                assert!(
                                    !placed.iter().any(|other| boxes_overlap(&bounds, other)),
                                    "{}",
                                    info()
                                );
                                placed.push(bounds);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn isolated_multi_axis_labels_stay_on_the_tick_at_every_degree() {
        for density in ["dense", "compact"] {
            for degree in 0..360 {
                let source = format!("settings\ndensity {density}\nlegend off\nend\nchart as A\nASC {degree}\nend\nchart as B\nend\n");
                let chart = parse(&source).unwrap();
                let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
                for label in &result.rings[0].houses.as_ref().unwrap().labels {
                    let exact = if label.name == "Asc" {
                        degree
                    } else {
                        (degree + 180) % 360
                    };
                    assert!(
                        (label.longitude - exact as f64).abs() < EPS,
                        "{density} {degree} {}",
                        label.name
                    );
                    assert!(label.leader.is_none());
                }
            }
        }
    }

    #[test]
    fn isolated_axes_stay_near_their_ticks_at_every_degree() {
        for density in [Density::Dense, Density::Compact] {
            let profile = Profile::new(density);
            let name = if density == Density::Compact {
                "compact"
            } else {
                "dense"
            };
            for degree in 0..360 {
                let source = format!(
                    "settings\ndensity {name}\nlegend off\nend\nchart as A\nASC {degree}\nend"
                );
                let chart = parse(&source).unwrap();
                let result = layout(&chart, &crate::theme::NEOREGUL_GOLD);
                let houses = result.rings[0].houses.as_ref().unwrap();
                let ticks: Vec<_> = houses
                    .lines
                    .iter()
                    .filter_map(|line| line.extension)
                    .collect();
                let fixed: Vec<_> = houses
                    .lines
                    .iter()
                    .filter_map(|line| line.marker.as_ref())
                    .map(|marker| {
                        let AxisMarker::Arrow { tip, base: (a, b) } = *marker else {
                            panic!("Asc arrow")
                        };
                        (
                            (tip.0.min(a.0).min(b.0) - 1.0, tip.1.min(a.1).min(b.1) - 1.0),
                            (tip.0.max(a.0).max(b.0) + 1.0, tip.1.max(a.1).max(b.1) + 1.0),
                        )
                    })
                    .collect();
                let boxes: Vec<_> = houses.labels.iter().map(houses::Label::bounds).collect();
                for (index, label) in houses.labels.iter().enumerate() {
                    let expected = if label.name == "Asc" {
                        f64::from(degree)
                    } else {
                        f64::from(degree) + 180.0
                    };
                    let difference = (label.longitude - expected).abs().rem_euclid(360.0);
                    let difference = difference.min(360.0 - difference);
                    assert!(difference <= 12.0, "{name} {degree}: {difference}");
                    assert!(
                        axis_fits(profile, boxes[index], index, &boxes, &ticks, &fixed),
                        "{name} {degree} {}",
                        label.name
                    );
                    if difference.to_radians() * profile.axis_label > 28.0 {
                        assert!(label.leader.is_some());
                    }
                }
            }
        }
    }

    #[test]
    fn pointers_stay_inside_and_ring_numbers_find_free_positions() {
        for density in [Density::Dense, Density::Compact] {
            let mut theme = crate::theme::NEOREGUL_GOLD;
            theme.planet_scale = if density == Density::Compact {
                0.13
            } else {
                0.15
            };
            let name = if density == Density::Compact {
                "compact"
            } else {
                "dense"
            };
            let mut source = format!("settings\ndensity {name}\nlegend off\nend\n");
            for id in ["A", "B", "C", "D"] {
                source.push_str(&format!(
                    "chart as {id}\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nSUN 0\nLUN 2\nMER 4\nVEN 6\nMAR 8\nJUP 10\nSAT 12\nURA 14\nNEP 16\nPLU 18\nNOD 20\nSND 22\nend\n"
                ));
            }
            let chart = parse(&source).unwrap();
            let result = layout(&chart, &theme);
            for ring in result.rings {
                let angle = (ring.badge.1 - CENTER)
                    .atan2(CENTER - ring.badge.0)
                    .to_degrees()
                    .rem_euclid(360.0);
                let nearest_pointer = ring
                    .bodies
                    .iter()
                    .map(|body| body.pointer_distance(ring.badge))
                    .fold(f64::INFINITY, f64::min);
                let nearest_house = ring
                    .houses
                    .iter()
                    .flat_map(|houses| &houses.lines)
                    .map(|line| distance_to_segment(ring.badge, line.segment))
                    .fold(f64::INFINITY, f64::min);
                let nearest_glyph = ring
                    .bodies
                    .iter()
                    .map(|body| point_box_distance(ring.badge, &body.glyph_footprint(&theme)))
                    .fold(f64::INFINITY, f64::min);
                let mut best = (usize::MAX, 0.0);
                for step in 0..1440 {
                    let offset = ((step + 1) / 2) as f64 / 4.0;
                    let candidate = 270.0 + if step % 2 == 1 { -offset } else { offset };
                    let score = ring.number_conflicts(candidate, &theme);
                    if score < best.0 {
                        best = (score, candidate);
                    }
                }
                assert_eq!(
                    ring.number_conflicts(angle, &theme),
                    0,
                    "{name} ring angle {angle}: pointer {nearest_pointer}, house {nearest_house}, glyph {nearest_glyph}; best {best:?}"
                );
                for body in ring.bodies.into_iter().filter(|b| b.draw_pointer) {
                    let mut previous = body.exact;
                    for next in body
                        .pointer_path
                        .iter()
                        .copied()
                        .chain(std::iter::once(body.pointer_end))
                    {
                        for step in 0..=50 {
                            let t = f64::from(step) / 50.0;
                            let p = (
                                previous.0 + (next.0 - previous.0) * t,
                                previous.1 + (next.1 - previous.1) * t,
                            );
                            let radius = distance(p, result.center);
                            assert!(
                                radius >= ring.inner && radius <= ring.outer + EPS,
                                "{name} pointer radius {} outside {}..{}: p {:?}",
                                radius,
                                ring.inner,
                                ring.outer,
                                p,
                            );
                        }
                        previous = next;
                    }
                }
            }
        }
    }

    #[test]
    fn compact_four_planets_clear_ring_badges_and_axis_markers() {
        let source = include_str!("../../../spec/conformance/v0.5/valid/four.nrchart").replacen(
            "settings\n",
            "settings\ndensity compact\n",
            1,
        );
        let chart = parse(&source).unwrap();
        let mut theme = *crate::theme::resolve(chart.settings.theme.as_deref()).unwrap();
        theme.planet_scale = 0.13;
        theme.label_size = 10.0;
        let result = layout(&chart, &theme);
        for ring in result.rings {
            assert!(ring.number_fits(
                (ring.badge.1 - CENTER)
                    .atan2(CENTER - ring.badge.0)
                    .to_degrees(),
                &theme
            ));
            for (i, body) in ring.bodies.iter().enumerate() {
                let bounds = body.glyph_footprint(&theme);
                for other in &ring.bodies[..i] {
                    assert!(!boxes_overlap(&bounds, &other.glyph_footprint(&theme)));
                }
                for house in ring.houses.iter().flat_map(|h| &h.lines) {
                    match house.marker {
                        Some(AxisMarker::Arrow { tip, base: (a, b) }) => {
                            let arrow = (
                                (tip.0.min(a.0).min(b.0), tip.1.min(a.1).min(b.1)),
                                (tip.0.max(a.0).max(b.0), tip.1.max(a.1).max(b.1)),
                            );
                            assert!(!boxes_overlap(&bounds, &arrow));
                        }
                        Some(AxisMarker::Circle { .. }) => panic!("unexpected multi-ring circle"),
                        None => {}
                    }
                }
            }
            for label in ring.houses.iter().flat_map(|h| &h.labels) {
                assert!(label.axis || !ring.house_label_conflicts(label, &theme));
            }
        }
    }

    #[test]
    fn planet_glyphs_clear_ring_boundaries_in_both_densities() {
        for density in [Density::Dense, Density::Compact] {
            let mut theme = crate::theme::NEOREGUL_GOLD;
            theme.planet_scale = if density == Density::Compact {
                0.13
            } else {
                0.15
            };
            let name = if density == Density::Compact {
                "compact"
            } else {
                "dense"
            };
            let mut source = format!("settings\ndensity {name}\nlegend off\nend\n");
            for id in ["A", "B", "C", "D"] {
                source.push_str(&format!(
                    "chart as {id}\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nSUN 0\nLUN 2\nMER 4\nVEN 6\nMAR 8\nJUP 10\nSAT 12\nURA 14\nNEP 16\nPLU 18\nNOD 20\nSND 22\nend\n"
                ));
            }
            let chart = parse(&source).unwrap();
            let result = layout(&chart, &theme);
            for ring in result.rings {
                for body in ring.bodies {
                    let radius = distance(body.glyph, result.center);
                    let half = 50.0 * theme.planet_scale;
                    assert!(radius - half > ring.inner);
                    assert!(radius + half < ring.outer);
                }
            }
        }
    }
}

#[cfg(test)]
mod ring_numbers {
    use super::*;
    use crate::{parse, theme};

    #[test]
    fn screen_noon_then_clockwise_on_ties() {
        let chart = parse("chart as A\nSUN 0\nend\nchart as B\nSUN 90\nend").unwrap();
        let result = layout(&chart, &theme::NEOREGUL_GOLD);
        for ring in &result.rings {
            assert_eq!(ring.badge, ring.number_at(270.));
        }
        let chart = parse("chart as A\nSUN 270\nend\nchart as B\nSUN 90\nend").unwrap();
        let result = layout(&chart, &theme::NEOREGUL_GOLD);
        for ring in &result.rings {
            assert_eq!(ring.badge, ring.number_at(265.5));
        }
    }

    #[test]
    fn crowded_rings_share_a_clear_direction_in_every_theme() {
        for count in 2..=4 {
            let mut source = String::from("settings\naspect-numbers on\ndegrees on\nend\n");
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!("chart as {id}\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nASC 263\nMC 275\nSUN 270\nLUN 90\nMER 268 R\nVEN 269\nMAR 271\nJUP 274\nSAT 272 R\nURA 260\nNEP 258\nPLU 285\nend\n"));
            }
            for id in ["A", "B", "C", "D"].iter().take(count) {
                source.push_str(&format!("aspects {id}\nSUN -180- LUN\nend\n"));
            }
            let chart = parse(&source).unwrap();
            for name in [
                "neoregul",
                "neoregul-light",
                "neoregul-gold",
                "classic",
                "slate",
                "ink",
            ] {
                let result = layout(&chart, theme::resolve(Some(name)).unwrap());
                assert_eq!(result.badges.len(), 2 * count);
                let mut direction = None;
                for ring in &result.rings {
                    let (x, y) = ring.badge;
                    let distance = |(u, v): Point| (x - u).hypot(y - v);
                    let radius = ring.number_radius;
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
                    assert!(houses.labels.iter().all(|l| distance(l.position) > 17.));
                    for body in &ring.bodies {
                        assert!(distance(body.glyph) > 24.);
                        assert!(distance(body.label.unwrap()) > 21.);
                        if let Some(p) = body.retrograde {
                            assert!(distance(p) > 18.);
                        }
                        let mut previous = body.exact;
                        for next in body
                            .pointer_path
                            .iter()
                            .copied()
                            .chain(std::iter::once(body.pointer_end))
                        {
                            for i in 0..=50 {
                                let t = f64::from(i) / 50.;
                                assert!(
                                    distance((
                                        previous.0 + (next.0 - previous.0) * t,
                                        previous.1 + (next.1 - previous.1) * t
                                    )) > ring.number_size
                                );
                            }
                            previous = next;
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn disjoint_free_arcs_use_each_rings_nearest_direction() {
        let chart = parse("chart as A\nASC 0\nend\nchart as B\nASC 0\nend").unwrap();
        let mut result = layout(&chart, &theme::NEOREGUL_GOLD);
        // Block complementary semicircles with synthetic radial strokes.
        for (ring, start) in result.rings.iter_mut().zip([180, 0]) {
            let lines = &mut ring.houses.as_mut().unwrap().lines;
            lines.clear();
            for degree in (start..=start + 180).step_by(4) {
                let at = |r| point(CENTER, CENTER, r, f64::from(degree));
                lines.push(houses::HouseLine {
                    segment: (at(160.), at(500.)),
                    extension: None,
                    stroke: Stroke::Asc,
                    marker: None,
                });
            }
        }
        place_ring_numbers(&mut result.rings, &theme::NEOREGUL_GOLD);
        let outer = &result.rings[0];
        assert_eq!(outer.badge, outer.number_at(177.25));
        let inner = &result.rings[1];
        assert_eq!(inner.badge, inner.number_at(270.));
    }
}
