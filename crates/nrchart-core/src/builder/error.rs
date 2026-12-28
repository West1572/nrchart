use super::*;
use std::fmt;

/// Location within a declaration.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
#[non_exhaustive]
pub enum Part {
    /// The declaration as a whole.
    Entity,
    /// Wheel identifier.
    Id,
    /// First wheel reference.
    LeftWheel,
    /// Second wheel reference.
    RightWheel,
    /// Setting value.
    Value,
    /// Longitude.
    Position,
    /// Motion flag.
    Retrograde,
    /// First endpoint.
    FirstBody,
    /// Aspect kind.
    Operator,
    /// Second endpoint.
    SecondBody,
    /// Zero-based list item.
    Kind(usize),
}

/// Identity of a declaration.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum Entity {
    /// Canonical wheel name.
    Wheel(String),
    /// Wheel names in the original order.
    Layer([String; 2]),
    /// Scoped setting.
    Setting(Key),
    /// Body placement.
    Body(Body),
    /// Axis point.
    Axis(Axis),
    /// One-based cusp.
    House(u8),
    /// Manual aspect endpoints.
    Pair([BodyRef; 2]),
    /// Filter member.
    Kind(AspectKind),
}

/// Directive identity within a scope.
#[derive(Debug, Clone, PartialEq, Eq, Ord, PartialOrd)]
#[non_exhaustive]
pub enum Key {
    /// Drawing title.
    Title,
    /// Palette.
    Theme,
    /// Canvas size.
    Canvas,
    /// Orientation.
    Orient,
    /// Ring density.
    Density,
    /// Legend visibility.
    Legend,
    /// Chart numbers at aspect endpoints.
    AspectNumbers,
    /// Stable ring number.
    Number,
    /// Visibility.
    Display(Switch),
    /// Ring colour.
    Accent,
    /// Legend.
    Label,
    /// External identifier.
    Reference,
    /// House system metadata.
    HouseSystem,
    /// Node metadata.
    Node,
    /// Lilith metadata.
    Lilith,
    /// Aspect generation policy.
    Mode,
    /// Kind selection.
    Kinds,
    /// Tolerance for one kind or all.
    Orb(Option<AspectKind>),
    /// Unrecognized key in an incomplete record.
    Unknown(String),
}

/// Machine-readable validation failure.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// First declaration already exists.
    Duplicate {
        /// Repeated entity.
        entity: Entity,
        /// First location.
        first: Origin,
        /// First component.
        first_part: Part,
    },
    /// No wheels were supplied.
    MissingWheel,
    /// More than four wheels.
    TooManyWheels,
    /// Implicit name in a multi-wheel drawing.
    ImplicitWheelInGroup,
    /// A wheel followed a comparison.
    WheelAfterLayer,
    /// Invalid or reserved identifier.
    InvalidId(String),
    /// Unresolved reference.
    UnknownWheel(String),
    /// Both sides explicitly name the same wheel.
    RepeatedWheel(String),
    /// Orientation needs an ascendant.
    MissingAsc {
        /// Canonical wheel name.
        id: String,
        /// Location of the selected wheel, even when names repeat.
        declaration: Origin,
    },
    /// Unsupported palette.
    UnknownTheme(String),
    /// Invalid canvas side.
    InvalidCanvas,
    /// Invalid ring colour.
    InvalidAccent,
    /// Ring number outside 1 through 4.
    InvalidNumber(u8),
    /// Two charts declared the same ring number.
    DuplicateNumber {
        /// Repeated number.
        number: u8,
        /// First declaration location.
        first: Origin,
    },
    /// No aspect kinds supplied.
    EmptyKinds,
    /// Invalid decimal tolerance for a kind or all kinds.
    InvalidOrb(Option<AspectKind>),
    /// House outside 1 through 12.
    InvalidHouse(u8),
    /// Required cusps absent.
    MissingHouses(Vec<u8>),
    /// Required cusps out of declaration order.
    HouseOrder {
        /// Current cusp.
        house: u8,
        /// Previous cusp.
        previous: u8,
    },
    /// Zero house span.
    Coincident {
        /// Current and earlier cusps.
        houses: [u8; 2],
        /// Corresponding positions.
        positions: [Longitude; 2],
    },
    /// Cusps out of zodiac order.
    ZodiacOrder {
        /// Current and previous cusps.
        houses: [u8; 2],
        /// Corresponding positions.
        positions: [Longitude; 2],
    },
    /// Sixth cusp reaches or passes the seventh.
    OppositeBoundary,
    /// Motion specified on a fixed point.
    RetrogradeForbidden(Entity),
    /// Manual declaration in automatic mode.
    ManualInAuto,
    /// Missing endpoint.
    Unplaced(BodyRef),
    /// Identical endpoints.
    SelfAspect(BodyRef),
    /// Exact deviation exceeds the allowed tolerance.
    OutsideOrb {
        /// Ordered pair.
        endpoints: [BodyRef; 2],
        /// Declared relationship.
        kind: AspectKind,
        /// Separation rounded to hundredths.
        separation_degrees: String,
        /// Normalized tolerance.
        limit_degrees: String,
    },
    /// Caller supplied an incomplete record.
    Incomplete,
    /// Numeric longitude error.
    InvalidPosition(PositionError),
}

/// Validation error at a caller-defined location.
#[derive(Debug, Clone, PartialEq)]
pub struct BuildError {
    /// Caller location.
    pub origin: Origin,
    /// Offending component.
    pub part: Part,
    /// Structured reason.
    pub kind: ErrorKind,
    /// Canonical wheel name for local errors on named wheels.
    pub wheel: Option<String>,
}

impl BuildError {
    pub(super) fn new(origin: Origin, part: Part, kind: ErrorKind) -> Self {
        Self {
            origin,
            part,
            kind,
            wheel: None,
        }
    }
}

impl std::error::Error for BuildError {}
impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ErrorKind::*;
        if let Some(id) = &self.wheel {
            write!(f, "chart '{id}': ")?
        }
        match &self.kind {
            Duplicate { entity, .. } => match entity {
                Entity::Pair([a, b]) => {
                    write!(f, "duplicate aspect between {} and {}", a.body, b.body)
                }
                Entity::Layer([a, b]) => write!(f, "duplicate comparison for {a} and {b}"),
                Entity::Wheel(id) => write!(f, "duplicate chart '{id}'"),
                Entity::Body(b) => write!(f, "duplicate placement for {b}"),
                Entity::Setting(Key::Orb(Some(k))) => write!(f, "duplicate orb for {k:?}"),
                Entity::Setting(Key::Orb(None)) => f.write_str("duplicate default orb"),
                Entity::Setting(Key::Display(k)) => {
                    write!(f, "duplicate visibility setting for {k:?}")
                }
                Entity::Setting(Key::Unknown(name)) => write!(f, "duplicate setting '{name}'"),
                Entity::Setting(key) => write!(f, "duplicate setting {key:?}"),
                Entity::Axis(axis) => write!(f, "duplicate {axis:?}"),
                Entity::House(n) => write!(f, "duplicate house {n}"),
                Entity::Kind(k) => write!(f, "duplicate aspect kind {k:?}"),
            },
            MissingWheel => f.write_str("at least one wheel is required"),
            TooManyWheels => f.write_str("at most four wheels are allowed"),
            ImplicitWheelInGroup => f.write_str("multiple wheels require explicit names"),
            WheelAfterLayer => f.write_str("declare wheels before aspect layers"),
            InvalidId(id) => write!(f, "invalid chart name '{id}'"),
            UnknownWheel(id) => write!(f, "unknown chart '{id}'"),
            RepeatedWheel(id) => write!(f, "both sides refer to chart '{id}'"),
            MissingAsc { id, .. } => write!(f, "ascendant required for chart '{id}'"),
            UnknownTheme(t) => write!(f, "unknown theme '{t}'"),
            InvalidCanvas => f.write_str("canvas must be a positive integer"),
            InvalidAccent => {
                f.write_str("ring colour requires six hexadecimal digits after a hash")
            }
            InvalidNumber(_) => f.write_str("chart number must be between 1 and 4"),
            DuplicateNumber { number, first } => {
                write!(
                    f,
                    "duplicate chart number {number} (first defined on line {})",
                    first.0
                )
            }
            EmptyKinds => f.write_str("at least one aspect kind is required"),
            InvalidOrb(_) => f.write_str("orb must be between 0 and 15 degrees inclusive"),
            InvalidHouse(n) => write!(f, "invalid house number {n}"),
            MissingHouses(ns) => write!(f, "missing house cusps {ns:?}"),
            HouseOrder { house, previous } => {
                write!(f, "house {house} declared after house {previous}")
            }
            Coincident { houses: [a, b], .. } => write!(f, "house cusps {a} and {b} coincide"),
            ZodiacOrder { houses: [a, b], .. } => {
                write!(f, "house {a} does not follow house {b} in zodiac order")
            }
            OppositeBoundary => f.write_str("house 6 must precede house 7"),
            RetrogradeForbidden(_) => f.write_str("only bodies can be retrograde"),
            ManualInAuto => f.write_str("manual aspects are forbidden in automatic mode"),
            Unplaced(r) => write!(f, "{} is not placed", r.body),
            SelfAspect(r) => write!(f, "both endpoints refer to the same {}", r.body),
            OutsideOrb {
                endpoints: [a, b],
                kind,
                separation_degrees,
                limit_degrees,
            } => write!(
                f,
                "{} and {} are {separation_degrees}° apart, expected {}° ± {limit_degrees}°",
                a.body,
                b.body,
                kind.angle()
            ),
            Incomplete => f.write_str("incomplete declaration"),
            InvalidPosition(e) => e.fmt(f),
        }
    }
}
