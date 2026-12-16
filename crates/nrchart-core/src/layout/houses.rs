use super::{Point, Segment, WheelLayout, CENTER};
use crate::{geometry::spread, theme::Style, Houses};
const NAMES: [&str; 12] = [
    "Asc", "II", "III", "IC", "V", "VI", "Dsc", "VIII", "IX", "MC", "XI", "XII",
];

const TICK_EXTENSION: f64 = 22.0;
const MARKER_OFFSET: f64 = 32.0;
// Leave room for the MC circle (7 px including stroke) and the label box.
const MARKER_TO_LABEL: f64 = 32.0;
const LABEL_RADIUS: f64 = WheelLayout::DEFAULT.band_outer + MARKER_OFFSET + MARKER_TO_LABEL;
// Half-diagonal of a 40 × 18 box for VIII and two raised digits at 13/9 px.
const LABEL_CLEARANCE: f64 = 22.0;
pub(super) const PADDING: f64 = LABEL_RADIUS + LABEL_CLEARANCE + 6.0 - CENTER;
// At the label radius an 8° gap gives a chord over 49 px.
const LABEL_GAP: f64 = 8.0;

pub(crate) struct HouseLayout {
    pub lines: Vec<HouseLine>,
    pub labels: Vec<Label>,
}

pub(crate) struct HouseLine {
    pub segment: Segment,
    pub stroke: Stroke,
    pub marker: Option<AxisMarker>,
}
pub(crate) enum Stroke {
    Asc,
    Mc,
    Cusp(Segment),
}
pub(crate) enum AxisMarker {
    Arrow {
        tip: Point,
        edge: Point,
        height: f64,
    },
    Circle {
        center: Point,
        radius: f64,
    },
}
pub(crate) struct Label {
    pub name: &'static str,
    pub degree: u8,
    pub position: Point,
}

pub(super) fn layout(houses: &Houses, layout: &WheelLayout, theme: &Style) -> HouseLayout {
    let cusps: [_; 12] = std::array::from_fn(|i| houses.cusp(i + 1).unwrap());
    let tick = layout.band_outer + TICK_EXTENSION;
    let marker = layout.band_outer + MARKER_OFFSET;

    let mut lines = Vec::new();
    for (i, cusp) in cusps.iter().enumerate() {
        // Each angle reaches the centre independently: opposite houses
        // need not be exactly 180 degrees apart.
        let at = |r| layout.point(r, cusp.degrees());

        let (stroke, start, end) = match i + 1 {
            1 => (Stroke::Asc, 0.0, marker),
            7 => (Stroke::Asc, 0.0, tick),
            10 => (Stroke::Mc, 0.0, marker - theme.mc_radius),
            4 => (Stroke::Mc, 0.0, tick),
            _ => (
                Stroke::Cusp((at(layout.band_inner), at(layout.band_outer))),
                layout.aspect,
                tick,
            ),
        };
        let (x, y) = at(marker);
        let marker = match i + 1 {
            1 => Some(AxisMarker::Arrow {
                tip: (x - theme.arrow_tip_offset, y),
                edge: (theme.arrow_length, -theme.arrow_half_height),
                height: 2.0 * theme.arrow_half_height,
            }),
            10 => Some(AxisMarker::Circle {
                center: (x, y),
                radius: theme.mc_radius,
            }),
            _ => None,
        };
        lines.push(HouseLine {
            segment: (at(start), at(end)),
            stroke,
            marker,
        });
    }
    let display = spread(&cusps.map(|c| c.degrees()), LABEL_GAP);

    let labels = NAMES
        .into_iter()
        .zip(cusps)
        .zip(display)
        .map(|((name, cusp), longitude)| {
            let (x, y) = layout.point(LABEL_RADIUS, longitude);

            Label {
                name,
                degree: cusp.degree_in_sign(),
                position: (x, y + 5.0),
            }
        })
        .collect();
    HouseLayout { lines, labels }
}
