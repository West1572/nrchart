use super::{BuildError, ErrorKind, Origin, Part};
use crate::{exact::Angle, validation::ascii_digits, Longitude, Sign};
use std::fmt;

/// Numeric part of a longitude.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum Component {
    /// Absolute degrees.
    Absolute,
    /// Degrees within the sign.
    Degree,
    /// Arcminutes.
    Minute,
    /// Arcseconds.
    Second,
}

/// Why a component is invalid.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
#[non_exhaustive]
pub enum PositionProblem {
    /// Expected an unsigned decimal.
    InvalidDecimal,
    /// Only the last component may have a fraction.
    FractionBeforeLast,
    /// Outside the component's half-open range.
    OutOfRange,
    /// Seconds require minutes.
    MissingMinute,
}

/// First numeric error in a longitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionError {
    /// Offending component.
    pub component: Component,
    /// Failed constraint.
    pub reason: PositionProblem,
}

impl PositionError {
    /// Attach the caller's location to this error.
    pub fn at(self, origin: Origin) -> BuildError {
        BuildError::new(origin, Part::Position, ErrorKind::InvalidPosition(self))
    }
}

impl std::error::Error for PositionError {}
impl fmt::Display for PositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use PositionProblem::*;
        let part = match self.component {
            Component::Absolute => "longitude",
            Component::Degree => "degree",
            Component::Minute => "minute",
            Component::Second => "second",
        };
        match self.reason {
            InvalidDecimal => write!(f, "invalid decimal for {part}"),
            FractionBeforeLast => f.write_str("only the last component may have a fraction"),
            OutOfRange => write!(f, "{part} must be in [0, {})", self.component.limit()),
            MissingMinute => f.write_str("seconds require minutes"),
        }
    }
}

impl Component {
    fn limit(self) -> u32 {
        match self {
            Self::Absolute => 360,
            Self::Degree => 30,
            _ => 60,
        }
    }

    fn check(self, s: &str, last: bool) -> Result<f64, PositionError> {
        use PositionProblem::*;
        let error = |reason| PositionError {
            component: self,
            reason,
        };
        let (whole, frac) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b)));
        if !ascii_digits(whole) || frac.is_some_and(|v| !ascii_digits(v)) {
            return Err(error(InvalidDecimal));
        }
        if !last && frac.is_some() {
            return Err(error(FractionBeforeLast));
        }
        if whole.parse::<u32>().map_or(true, |v| v >= self.limit()) {
            return Err(error(OutOfRange));
        }
        s.parse().map_err(|_| error(InvalidDecimal))
    }
}

impl Longitude {
    /// Absolute decimal degrees in [0, 360), retaining every fractional digit.
    pub fn decimal(value: &str) -> Result<Self, PositionError> {
        let degrees = Component::Absolute
            .check(value, true)?
            .min(360.0_f64.next_down());
        Self::from_parts(&[value], 0, degrees)
    }

    /// Degrees in [0, 30) with optional minutes and seconds in [0, 60).
    /// Only the last supplied component may include a decimal fraction.
    pub fn in_sign(
        sign: Sign,
        degree: &str,
        minute: Option<&str>,
        second: Option<&str>,
    ) -> Result<Self, PositionError> {
        let start = sign.start_longitude();
        let d = Component::Degree.check(degree, minute.is_none() && second.is_none())?;
        if second.is_some() && minute.is_none() {
            return Err(PositionError {
                component: Component::Minute,
                reason: PositionProblem::MissingMinute,
            });
        }
        let m = Component::Minute.check(minute.unwrap_or("0"), second.is_none())?;
        let s = Component::Second.check(second.unwrap_or("0"), true)?;
        // Keep the addition order stable for layout, even at a sign boundary.
        let degrees = (start + d + m / 60.0 + s / 3600.0).min((start + 30.0).next_down());
        Self::from_parts(
            &[degree, minute.unwrap_or("0"), second.unwrap_or("0")],
            start as u32,
            degrees,
        )
    }

    fn from_parts(parts: &[&str], offset: u32, degrees: f64) -> Result<Self, PositionError> {
        let exact = Angle::components(parts, offset).ok_or(PositionError {
            component: Component::Absolute,
            reason: PositionProblem::InvalidDecimal,
        })?;
        Ok(Self::from_exact(degrees, exact))
    }

    /// Exact absolute arcseconds as a normalized decimal string.
    pub fn exact_arcseconds(&self) -> String {
        self.exact.decimal()
    }
}
