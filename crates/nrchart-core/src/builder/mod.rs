//! Construct charts from typed declarations and collect validation errors.
use crate::{
    validation, Aspect, AspectKind, Body, BodyRef, Chart, Density, Filter, Houses, Layer,
    Longitude, Mode, Orientation, Placement, Point, Settings, Wheel,
};
use std::collections::BTreeMap;

mod aspects;
mod error;
mod houses;
mod policy;
mod position;
pub mod recovery;
pub use aspects::LayerBuilder;
pub use error::*;
pub use houses::WheelBuilder;
pub use policy::*;
pub use position::*;

/// Opaque caller-defined location. Values need not be unique or ordered.
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub struct Origin(pub usize);

/// Check the syntax and reserved names of a chart identifier.
pub fn validate_id(id: &str) -> Result<(), ErrorKind> {
    let name = id.to_ascii_lowercase();
    const RESERVED: &str = concat!(
        "settings end title theme canvas orient aries asc houses angles labels chart as mc ",
        "node mean true lilith osculating aspects mode manual auto off on kinds major all orb ",
        "neoregul classic slate ink r"
    );
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || RESERVED.split_whitespace().any(|s| s == name)
    {
        Err(ErrorKind::InvalidId(id.into()))
    } else {
        Ok(())
    }
}

#[derive(Default)]
struct Scope {
    keys: BTreeMap<Key, Origin>,
    errors: Vec<BuildError>,
}

impl Scope {
    fn error(&mut self, at: Origin, part: Part, kind: ErrorKind) {
        self.errors.push(BuildError::new(at, part, kind))
    }

    fn duplicate(&mut self, at: Origin, part: Part, entity: Entity, first: Origin) {
        self.error(
            at,
            part,
            ErrorKind::Duplicate {
                entity,
                first,
                first_part: part,
            },
        )
    }

    fn key(&mut self, key: Key, at: Origin) {
        if let Some(&first) = self.keys.get(&key) {
            self.duplicate(at, Part::Entity, Entity::Setting(key), first)
        } else {
            self.keys.insert(key, at);
        }
    }
}

/// Build a drawing in declaration order. Call [Self::build] for all validation results.
///
/// IDs and theme names ignore ASCII case. IDs are stored uppercase and themes
/// lowercase. Titles, labels, references and house system text accept any string.
/// [Longitude::from_degrees] normalizes finite input modulo 360 and uses its
/// shortest decimal, except that canonical whole minutes retain exact minutes.
/// Use [Longitude::decimal] or [Longitude::in_sign] for exact decimal input.
///
/// ```
/// use nrchart_core::{Body, ChartBuilder, Longitude, Mode, Sign, render_chart};
/// use nrchart_core::builder::{Origin, Policy};
/// let mut drawing = ChartBuilder::new();
/// drawing.wheel(Some("A"), Some("Example".into()), Origin(1))
///     .place(Body::Sun, Longitude::decimal("40.39563895600193").unwrap(), false, Origin(2))
///     .place(Body::Mars, Longitude::in_sign(Sign::Leo, "10", Some("23.5"), None).unwrap(), true, Origin(3));
/// drawing.layer("A", None, Origin(4)).policy(Policy::Mode(Mode::Auto), Origin(5));
/// let chart = drawing.build().unwrap();
/// assert!(render_chart(&chart).unwrap().contains("<svg"));
/// ```
#[derive(Default)]
pub struct ChartBuilder {
    origin: Origin,
    scope: Scope,
    settings: Settings,
    orient: Vec<(Origin, Option<String>, bool)>,
    implicit: bool,
    names: BTreeMap<String, (usize, Origin)>,
    wheels: Vec<WheelBuilder>,
    layers: Vec<LayerBuilder>,
    slots: LayerSlots,
}

#[derive(Default)]
struct LayerSlots(BTreeMap<[usize; 2], ([usize; 2], Origin)>);

impl LayerSlots {
    fn claim(&mut self, wheels: [usize; 2], at: Origin) -> Result<(), ([usize; 2], Origin)> {
        let mut key = wheels;
        key.sort();
        match self.0.entry(key) {
            std::collections::btree_map::Entry::Occupied(e) => Err(*e.get()),
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert((wheels, at));
                Ok(())
            }
        }
    }
}

pub(crate) use aspects::validate_layers;

impl ChartBuilder {
    /// Start an empty drawing.
    pub fn new() -> Self {
        Self::default()
    }

    /// Choose the origin for errors on the drawing itself.
    pub fn with_origin(origin: Origin) -> Self {
        Self {
            origin,
            ..Self::default()
        }
    }

    /// Append a wheel. An unnamed wheel has ID A and must be the only wheel.
    pub fn wheel(
        &mut self,
        id: Option<&str>,
        title: Option<String>,
        at: Origin,
    ) -> &mut WheelBuilder {
        self.add_wheel(id, title, at, true)
    }

    fn add_wheel(
        &mut self,
        id: Option<&str>,
        title: Option<String>,
        at: Origin,
        register: bool,
    ) -> &mut WheelBuilder {
        let index = self.wheels.len();
        let mut name = String::from("A");
        if register {
            if !self.layers.is_empty() {
                self.scope
                    .error(at, Part::Entity, ErrorKind::WheelAfterLayer)
            }
            if !validation::wheel_count(index + 1) {
                self.scope.error(at, Part::Entity, ErrorKind::TooManyWheels)
            }
            match id {
                Some(id) => match validate_id(id) {
                    Ok(()) => {
                        name = id.to_ascii_uppercase();
                        if let Some(&(_, first)) = self.names.get(&name) {
                            self.scope
                                .duplicate(at, Part::Id, Entity::Wheel(name.clone()), first)
                        } else {
                            self.names.insert(name.clone(), (index, at));
                        }
                    }
                    Err(e) => self.scope.error(at, Part::Id, e),
                },
                None => {
                    self.names.entry(name.clone()).or_insert((index, at));
                }
            }
            self.implicit |= id.is_none();
            if self.implicit && index > 0 {
                self.scope
                    .error(at, Part::Entity, ErrorKind::ImplicitWheelInGroup)
            }
        } else {
            self.implicit = true;
            self.scope.error(at, Part::Entity, ErrorKind::Incomplete)
        }
        self.wheels.push(WheelBuilder {
            wheel: Wheel {
                name,
                title,
                ..Wheel::default()
            },
            named: id.is_some(),
            origin: at,
            ..WheelBuilder::default()
        });
        &mut self.wheels[index]
    }

    fn lookup(&mut self, id: &str, part: Part, at: Origin) -> Option<usize> {
        if let Err(e) = validate_id(id) {
            self.scope.error(at, part, e);
            return None;
        }
        if let Some(&(i, _)) = self
            .names
            .get(&id.to_ascii_uppercase())
            .filter(|(i, _)| validation::wheel_index(*i, self.wheels.len()))
        {
            Some(i)
        } else {
            self.scope
                .error(at, part, ErrorKind::UnknownWheel(id.to_owned()));
            None
        }
    }

    /// Compare a wheel internally or against a second wheel. Declare wheels first.
    pub fn layer(&mut self, left: &str, right: Option<&str>, at: Origin) -> &mut LayerBuilder {
        self.add_layer(left, right, at, true)
    }

    fn add_layer(
        &mut self,
        left: &str,
        right: Option<&str>,
        at: Origin,
        complete: bool,
    ) -> &mut LayerBuilder {
        let mut layer = LayerBuilder::default();
        let a = self.lookup(left, Part::LeftWheel, at);
        let b = match right {
            Some(id) => self.lookup(id, Part::RightWheel, at),
            None => a,
        };
        if !complete {
            self.scope.error(at, Part::Entity, ErrorKind::Incomplete)
        }
        if let Some((a, b)) = a.zip(b) {
            if a == b && right.is_some() {
                self.scope.error(
                    at,
                    Part::RightWheel,
                    ErrorKind::RepeatedWheel(self.wheels[a].wheel.name.clone()),
                )
            } else if complete {
                if let Err((original, first)) = self.slots.claim([a, b], at) {
                    self.scope.duplicate(
                        at,
                        Part::Entity,
                        Entity::Layer(original.map(|i| self.wheels[i].wheel.name.clone())),
                        first,
                    )
                } else {
                    layer.layer.wheels = [a, b];
                    layer.valid = true;
                }
            }
        }
        let i = self.layers.len();
        self.layers.push(layer);
        &mut self.layers[i]
    }

    /// Resolve references, infer missing axes and compute visible aspects.
    /// Errors are returned in validation order, independent of origin values.
    pub fn build(mut self) -> Result<Chart, Vec<BuildError>> {
        if self.wheels.is_empty() {
            self.scope
                .error(self.origin, Part::Entity, ErrorKind::MissingWheel)
        }
        for (at, id, first) in std::mem::take(&mut self.orient) {
            let index = match id {
                Some(id) => self.lookup(&id, Part::Id, at),
                None => Some(0),
            };
            if let Some(i) = index.filter(|_| first) {
                self.settings.orient = Some(Orientation::Asc(i));
                if let Some(w) = self.wheels.get(i).filter(|w| !w.asc_declared) {
                    self.scope.error(
                        at,
                        Part::Value,
                        ErrorKind::MissingAsc {
                            id: w.wheel.name.clone(),
                            declaration: w.origin,
                        },
                    )
                }
            }
        }
        let mut errors = self.scope.errors;
        let mut numbers = BTreeMap::new();
        for wheel in &self.wheels {
            if let (Some(number), Some(origin)) = (wheel.wheel.number, wheel.number_origin) {
                if let Some(&first) = numbers.get(&number) {
                    errors.push(BuildError::new(
                        origin,
                        Part::Entity,
                        ErrorKind::DuplicateNumber { number, first },
                    ));
                } else {
                    numbers.insert(number, origin);
                }
            }
        }
        let mut chart = Chart {
            settings: self.settings,
            ..Chart::default()
        };
        for mut w in self.wheels {
            w.houses.finish(&mut w.wheel, &mut w.scope);
            if w.named {
                for e in &mut w.scope.errors {
                    e.wheel = Some(w.wheel.name.clone())
                }
            }
            errors.extend(w.scope.errors);
            chart.wheels.push(w.wheel)
        }
        chart.title = chart
            .settings
            .title
            .clone()
            .or_else(|| match chart.wheels.as_slice() {
                [w] => w.title.clone(),
                _ => None,
            });
        let mut offset = 0;
        for layer in self.layers {
            let l = layer.finish(&chart, offset, &mut errors);
            offset += l.lines.len();
            chart.layers.push(l);
        }
        if errors.is_empty() {
            chart.aspects = crate::aspects::resolve(&chart);
            Ok(chart)
        } else {
            Err(errors)
        }
    }
}
