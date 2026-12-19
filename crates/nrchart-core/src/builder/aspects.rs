use super::*;
use crate::aspects::{validate_orb, Orb};

/// An internal or between-wheel aspect layer under construction.
#[derive(Default)]
pub struct LayerBuilder {
    pub(super) scope: Scope,
    pub(super) layer: Layer,
    pub(super) valid: bool,
    pending: Vec<Manual>,
}

struct Manual {
    at: Origin,
    from: Option<Body>,
    to: Option<Body>,
    kind: Option<AspectKind>,
    complete: bool,
}

impl LayerBuilder {
    /// Add a manual comparison. Endpoints follow the layer's wheel order.
    pub fn aspect(&mut self, from: Body, kind: AspectKind, to: Body, at: Origin) -> &mut Self {
        self.record(Some(from), Some(kind), Some(to), at, true)
    }

    pub(super) fn record(
        &mut self,
        from: Option<Body>,
        kind: Option<AspectKind>,
        to: Option<Body>,
        at: Origin,
        complete: bool,
    ) -> &mut Self {
        self.pending.push(Manual {
            from,
            to,
            kind,
            at,
            complete,
        });
        self
    }

    pub(super) fn finish(
        mut self,
        chart: &Chart,
        offset: usize,
        errors: &mut Vec<BuildError>,
    ) -> Layer {
        let mut orbs = BTreeMap::new();
        let mut pairs = BTreeMap::new();
        let layer = &mut self.layer;
        let scope = &mut self.scope;
        let auto = layer.mode == Some(Mode::Auto);
        let [left, right] = layer.wheels;
        for Manual {
            at,
            from,
            to,
            kind,
            complete,
        } in self.pending
        {
            if auto {
                scope.error(at, Part::Operator, ErrorKind::ManualInAuto)
            }
            if !self.valid {
                continue;
            }
            let mut lookup = |body: Option<Body>, wheel, part| {
                let r = BodyRef { wheel, body: body? };
                let position = validation::endpoint(&chart.wheels, r);
                if position.is_none() {
                    let mut e = BuildError::new(at, part, ErrorKind::Unplaced(r));
                    e.wheel = Some(chart.wheels[wheel].name.clone());
                    scope.errors.push(e)
                }
                Some((r, position))
            };
            let a = lookup(from, left, Part::FirstBody);
            let b = lookup(to, right, Part::SecondBody);
            let Some(((from, a), (to, b))) = a.zip(b) else {
                continue;
            };
            if from == to {
                scope.error(at, Part::SecondBody, ErrorKind::SelfAspect(from));
                continue;
            }
            let (Some((a, b)), Some(kind)) = (a.zip(b), kind) else {
                continue;
            };
            if !complete || auto {
                continue;
            }
            let mut key = [from, to].map(|r| (r.wheel, r.body as usize));
            key.sort();
            if let Some(&first) = pairs.get(&key) {
                scope.duplicate(at, Part::FirstBody, Entity::Pair([from, to]), first);
                continue;
            }
            // A complete pair occupies its slot even when outside the orb.
            pairs.insert(key, at);
            let orb = orbs
                .entry(kind)
                .or_insert_with(|| Orb::new(kind, &chart.settings.filter, &layer.filter));
            if let Err((separation_degrees, limit_degrees)) = validate_orb(a, b, kind, orb) {
                scope.error(
                    at,
                    Part::Operator,
                    ErrorKind::OutsideOrb {
                        endpoints: [from, to],
                        kind,
                        separation_degrees,
                        limit_degrees,
                    },
                );
                continue;
            }
            layer.lines.push(Aspect {
                id: offset + layer.lines.len(),
                line: 0,
                from,
                to,
                kind,
            })
        }
        errors.append(&mut scope.errors);
        self.layer
    }
}
