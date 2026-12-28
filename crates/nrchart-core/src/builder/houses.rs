use super::*;
use recovery::Target;

/// A single wheel under construction.
#[derive(Default)]
pub struct WheelBuilder {
    pub(super) wheel: Wheel,
    pub(super) named: bool,
    pub(super) origin: Origin,
    pub(super) scope: Scope,
    pub(super) houses: Cusps,
    pub(super) asc_declared: bool,
    pub(super) axes: [Option<Origin>; 2],
    pub(super) bodies: [Option<Origin>; Body::ALL.len()],
    pub(super) number_origin: Option<Origin>,
}

impl WheelBuilder {
    /// Append a placement in display order.
    pub fn place(
        &mut self,
        body: Body,
        value: Longitude,
        retrograde: bool,
        at: Origin,
    ) -> &mut Self {
        self.record(Target::Body(body), Some(value), retrograde, at)
    }

    /// Add a cusp numbered 1 through 12. Supplied opposite cusps are ignored.
    pub fn cusp(&mut self, number: u8, value: Longitude, at: Origin) -> &mut Self {
        self.record(Target::House(number), Some(value), false, at)
    }

    /// Supply an explicit ascendant or midheaven.
    pub fn axis(&mut self, axis: Axis, value: Longitude, at: Origin) -> &mut Self {
        self.record(Target::Axis(axis), Some(value), false, at)
    }

    pub(super) fn record(
        &mut self,
        target: Target,
        value: Option<Longitude>,
        retrograde: bool,
        at: Origin,
    ) -> &mut Self {
        self.asc_declared |= matches!(target, Target::Axis(Axis::Asc) | Target::House(1));
        let scope = &mut self.scope;
        match target {
            Target::Body(body) => {
                let slot = &mut self.bodies[body as usize];
                if validation::placed(&self.wheel.placements, body) {
                    if let Some(first) = *slot {
                        scope.duplicate(at, Part::Entity, Entity::Body(body), first)
                    }
                } else if let Some(longitude) = value {
                    *slot = Some(at);
                    self.wheel.placements.push(Placement {
                        id: self.wheel.placements.len(),
                        body,
                        longitude,
                        retrograde,
                    })
                }
            }
            Target::Axis(axis) => {
                let slot = &mut self.axes[axis as usize];
                if retrograde {
                    scope.error(
                        at,
                        Part::Retrograde,
                        ErrorKind::RetrogradeForbidden(Entity::Axis(axis)),
                    )
                }
                if let Some(first) = *slot {
                    scope.duplicate(at, Part::Entity, Entity::Axis(axis), first)
                } else {
                    *slot = Some(at);
                    let point = value.map(|longitude| Point {
                        longitude,
                        derived: false,
                    });
                    match axis {
                        Axis::Asc => self.wheel.asc = point,
                        Axis::Mc => self.wheel.mc = point,
                    }
                }
            }
            Target::House(n) => {
                if retrograde {
                    scope.error(
                        at,
                        Part::Retrograde,
                        ErrorKind::RetrogradeForbidden(Entity::House(n)),
                    )
                }
                self.houses.record(n, value, at, scope)
            }
        }
        self
    }
}

#[derive(Default)]
pub(super) struct Cusps {
    // A malformed cusp still counts toward completeness and uniqueness.
    declared: [Option<Origin>; 6],
    last: Option<Origin>,
    values: [Option<Longitude>; 6],
    previous: Option<u8>,
    zodiac_error: bool,
}

impl Cusps {
    fn record(&mut self, n: u8, value: Option<Longitude>, at: Origin, scope: &mut Scope) {
        if !(1..=12).contains(&n) {
            scope.error(at, Part::Entity, ErrorKind::InvalidHouse(n));
            return;
        }
        self.last = Some(at);
        if n > 6 {
            return;
        }
        let i = usize::from(n - 1);
        if let Some(first) = self.declared[i] {
            scope.duplicate(at, Part::Entity, Entity::House(n), first);
            return;
        }
        self.declared[i] = Some(at);
        let Some(value) = value else { return };
        // Compare around the first valid cusp so wrapping through zero is exact.
        if let Some(prev) = self.previous {
            if n < prev {
                scope.error(
                    at,
                    Part::Entity,
                    ErrorKind::HouseOrder {
                        house: n,
                        previous: prev,
                    },
                );
                return;
            }
            if let (Some(prior), Some(origin)) = (
                &self.values[usize::from(prev - 1)],
                self.values.iter().flatten().next(),
            ) {
                if !self.zodiac_error && !value.exact.follows(&prior.exact, &origin.exact) {
                    let (other, position) = if value.exact != prior.exact
                        && self.values[0].is_some()
                        && value.exact == origin.exact
                    {
                        (1, origin)
                    } else {
                        (prev, prior)
                    };
                    let houses = [n, other];
                    let positions = [value.clone(), position.clone()];
                    let kind = if value.exact == position.exact {
                        ErrorKind::Coincident { houses, positions }
                    } else {
                        ErrorKind::ZodiacOrder { houses, positions }
                    };
                    scope.error(at, Part::Position, kind);
                    self.zodiac_error = true;
                } else if n == 6
                    && !self.zodiac_error
                    && self.values[0].is_some()
                    && !origin.exact.opposite().follows(&value.exact, &origin.exact)
                {
                    scope.error(at, Part::Position, ErrorKind::OppositeBoundary);
                    self.zodiac_error = true;
                }
            }
        }
        self.previous = Some(n);
        self.values[i] = Some(value)
    }

    pub(super) fn finish(self, wheel: &mut Wheel, scope: &mut Scope) {
        let Some(at) = self.last else { return };
        let missing: Vec<_> = self
            .declared
            .iter()
            .enumerate()
            .filter(|(_, o)| o.is_none())
            .map(|(i, _)| i as u8 + 1)
            .collect();
        if !missing.is_empty() {
            scope.error(at, Part::Entity, ErrorKind::MissingHouses(missing))
        }
        if self.zodiac_error {
            return;
        }
        let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] = self.values else {
            return;
        };
        let opposite = [
            a.opposite(),
            b.opposite(),
            c.opposite(),
            d.opposite(),
            e.opposite(),
            f.opposite(),
        ];
        wheel.asc.get_or_insert_with(|| Point {
            longitude: a.clone(),
            derived: true,
        });
        wheel.mc.get_or_insert_with(|| Point {
            longitude: opposite[3].clone(),
            derived: true,
        });
        let [g, h, i, j, k, l] = opposite;
        wheel.houses = Some(Houses([a, b, c, d, e, f, g, h, i, j, k, l]));
    }
}
