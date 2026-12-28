use super::{Point, Profile, Segment, WheelLayout, CENTER};
use crate::{geometry::spread, theme::Theme, EffectiveDisplay, Wheel};
const NAMES: [&str; 12] = [
    "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII",
];

const TICK_EXTENSION: f64 = 22.0;
const MARKER_OFFSET: f64 = 32.0;
// Leave room for the MC circle (7 px including stroke) and the label box.
const MARKER_TO_LABEL: f64 = 32.0;
const LABEL_RADIUS: f64 = WheelLayout::DEFAULT.band_outer + MARKER_OFFSET + MARKER_TO_LABEL;
// Half-diagonal of a 40 × 18 box for VIII and two raised digits at 13/9 px.
const LABEL_CLEARANCE: f64 = 22.0;
const PADDING: f64 = LABEL_RADIUS + LABEL_CLEARANCE + 6.0 - CENTER;
// At the label radius an 8° gap gives a chord over 49 px.
const LABEL_GAP: f64 = 8.0;

pub(crate) struct HouseLayout {
    pub lines: Vec<HouseLine>,
    pub labels: Vec<Label>,
}

pub(crate) struct HouseLine {
    pub segment: Segment,
    pub extension: Option<Segment>,
    pub stroke: Stroke,
    pub marker: Option<AxisMarker>,
}
pub(crate) enum Stroke {
    Asc,
    Mc,
    Cusp(Segment),
}
pub(crate) enum AxisMarker {
    Arrow { tip: Point, base: Segment },
    Circle { center: Point, radius: f64 },
}
pub(crate) struct Label {
    pub name: &'static str,
    pub degree: Option<u8>,
    pub position: Point,
    pub longitude: f64,
    pub leader: Option<Segment>,
    pub axis: bool,
}

// Conservative advances in viewBox units at the fixed 10-unit density
// font size. The name and its raised digits share one middle anchor.
#[derive(Clone, Copy)]
pub(super) struct LabelMetrics {
    pub width: f64,
    pub ascent: f64,
}

impl Label {
    pub(super) fn metrics(&self) -> LabelMetrics {
        let name_width: f64 = self
            .name
            .chars()
            .map(|c| match c {
                'A' | 'V' | 'X' => 7.1,
                's' => 5.4,
                'c' => 5.7,
                'D' => 7.6,
                'M' => 9.4,
                'I' => 3.2,
                'C' => 7.7,
                _ => unreachable!("unknown house or axis letter"),
            })
            .sum();
        let digits = self
            .degree
            .map_or(0, |degree| if degree < 10 { 1 } else { 2 });
        LabelMetrics {
            width: name_width + 6.6 * f64::from(digits),
            ascent: if self.degree.is_some() { 14. } else { 9. },
        }
    }

    pub(super) fn touches_badge(&self, center: Point, radius: f64) -> bool {
        super::point_box_distance(center, &self.bounds()) < radius + 2. - super::PLACEMENT_EPS
    }

    pub(super) fn bounds(&self) -> super::TextBox {
        let metrics = self.metrics();
        super::text_box(self.position, metrics.width, metrics.ascent)
    }
}

impl HouseLayout {
    /// Padding for a full set of houses and axes, whether or not they are drawn.
    pub(super) fn frame(labels: bool) -> f64 {
        if labels {
            PADDING
        } else {
            WheelLayout::DEFAULT.band_outer + MARKER_OFFSET + 7.0 + 6.0 - CENTER
        }
    }

    pub(super) fn padding(&self) -> f64 {
        if !self.labels.is_empty() {
            PADDING
        } else {
            // Reserve the outer marker disc or just the ticks, plus a margin.
            let extent = if self.lines.iter().any(|l| l.marker.is_some()) {
                MARKER_OFFSET + 7.0
            } else {
                TICK_EXTENSION
            };
            WheelLayout::DEFAULT.band_outer + extent + 6.0 - CENTER
        }
    }
}

pub(super) fn layout(
    data: &Wheel,
    settings: &EffectiveDisplay,
    layout: &WheelLayout,
    global: &WheelLayout,
    theme: &Theme,
    profile: Option<Profile>,
    single_dense: bool,
) -> Option<HouseLayout> {
    let dense = profile.is_some() && !single_dense;
    let tick = if dense {
        global.band_outer
            + if profile.expect("density profile").side == 768.0 {
                22.0
            } else {
                14.0
            }
    } else if single_dense {
        global.band_outer + 8.0
    } else {
        layout.band_outer + TICK_EXTENSION
    };
    let label_radius = if dense || single_dense {
        profile.expect("density profile").axis_label
    } else {
        LABEL_RADIUS
    };
    let marker = layout.band_outer + if single_dense { 15.0 } else { MARKER_OFFSET };
    let mut lines = Vec::new();
    let mut ends = Vec::new();
    let mut positions = Vec::new();
    for (point, visible, names, asc) in [
        (&data.asc, settings.asc_dsc, ["Asc", "Dsc"], true),
        (&data.mc, settings.mc_ic, ["MC", "IC"], false),
    ] {
        let Some(point) = point.as_ref().filter(|_| visible) else {
            continue;
        };
        ends.extend([
            point.longitude.exact.clone(),
            point.longitude.exact.opposite(),
        ]);
        for (i, longitude) in [point.longitude.clone(), point.longitude.opposite()]
            .into_iter()
            .enumerate()
        {
            let at = |r| layout.point(r, longitude.degrees());
            let (end, symbol) = if dense && asc && i == 0 {
                let tip = at(tick);
                let (x, y) = at(tick
                    - if profile.expect("density profile").side == 768.0 {
                        10.0
                    } else {
                        6.5
                    });
                let (ux, uy) = at(1.0);
                let dx = (uy - CENTER) * theme.arrow_half_height;
                let dy = (CENTER - ux) * theme.arrow_half_height;
                (
                    tick,
                    Some(AxisMarker::Arrow {
                        tip,
                        base: ((x - dx, y - dy), (x + dx, y + dy)),
                    }),
                )
            } else if dense || i == 1 {
                (tick, None)
            } else if asc {
                let tip = at(marker + theme.arrow_tip_offset);
                let (x, y) = at(marker + theme.arrow_tip_offset - theme.arrow_length);
                // The base is perpendicular to the outward radius.
                let (ux, uy) = at(1.0);
                let dx = (uy - CENTER) * theme.arrow_half_height;
                let dy = (CENTER - ux) * theme.arrow_half_height;
                (
                    marker,
                    Some(AxisMarker::Arrow {
                        tip,
                        base: ((x - dx, y - dy), (x + dx, y + dy)),
                    }),
                )
            } else {
                (
                    marker - theme.mc_radius,
                    Some(AxisMarker::Circle {
                        center: at(marker),
                        radius: theme.mc_radius,
                    }),
                )
            };
            let segment_end = if dense { layout.band_outer } else { end };
            lines.push(HouseLine {
                segment: (at(if dense { layout.aspect } else { 0.0 }), at(segment_end)),
                extension: dense.then(|| (at(global.band_outer + 2.0), at(tick))),
                stroke: if asc { Stroke::Asc } else { Stroke::Mc },
                marker: symbol,
            });
            positions.push((
                names[i],
                longitude.degrees(),
                longitude.degree_in_sign(),
                true,
            ));
        }
    }

    if let Some(houses) = data.houses.as_ref().filter(|_| settings.houses) {
        // An axis and its cusp share one stroke. Dense layouts still retain the
        // house number at the sector midpoint.
        let replaced: Vec<_> = ends
            .iter()
            .filter_map(|end| {
                (0..12)
                    .map(|i| (end.separation(&houses.0[i].exact), i))
                    .min()
                    .filter(|(separation, _)| separation.is_negligible())
                    .map(|(_, i)| i)
            })
            .collect();
        for (i, name) in NAMES.into_iter().enumerate() {
            if !dense && replaced.contains(&i) {
                continue;
            }
            let cusp = houses.0[i].clone();
            if !dense || !replaced.contains(&i) {
                let at = |r| layout.point(r, cusp.degrees());
                lines.push(HouseLine {
                    segment: (
                        at(layout.aspect),
                        at(if dense { layout.band_outer } else { tick }),
                    ),
                    extension: None,
                    stroke: Stroke::Cusp((at(layout.band_inner), at(layout.band_outer))),
                    marker: None,
                });
            }
            let longitude = if dense {
                let next = houses.0[(i + 1) % 12].degrees();
                cusp.degrees() + (next - cusp.degrees()).rem_euclid(360.0) / 2.0
            } else {
                cusp.degrees()
            };
            positions.push((name, longitude, cusp.degree_in_sign(), false));
        }
    }
    if lines.is_empty() {
        return None;
    }
    if !settings.labels {
        positions.clear();
    }
    let longitudes: Vec<_> = positions
        .iter()
        .map(|(_, longitude, _, _)| *longitude)
        .collect();
    let legacy = (!dense && !single_dense).then(|| spread(&longitudes, LABEL_GAP));
    let labels = positions
        .into_iter()
        .enumerate()
        .map(|(index, (name, original, degree, axis))| {
            let longitude = legacy.as_ref().map_or(original, |spread| spread[index]);
            let radius = if dense && !axis {
                layout.aspect + 10.0
            } else {
                label_radius
            };
            let (x, y) = layout.point(radius, longitude);
            Label {
                name,
                degree: (axis || settings.cusp_degrees).then_some(degree),
                position: (x, y + if dense { 3.0 } else { 5.0 }),
                longitude: original,
                leader: None,
                axis,
            }
        })
        .collect();
    Some(HouseLayout { lines, labels })
}
