use std::fmt;

/// A sign of the zodiac.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    /// Aries.
    Aries,
    /// Taurus.
    Taurus,
    /// Gemini.
    Gemini,
    /// Cancer.
    Cancer,
    /// Leo.
    Leo,
    /// Virgo.
    Virgo,
    /// Libra.
    Libra,
    /// Scorpio.
    Scorpio,
    /// Sagittarius.
    Sagittarius,
    /// Capricorn.
    Capricorn,
    /// Aquarius.
    Aquarius,
    /// Pisces.
    Pisces,
}

impl Sign {
    /// All signs in zodiac order.
    pub const ALL: [Self; 12] = [
        Self::Aries,
        Self::Taurus,
        Self::Gemini,
        Self::Cancer,
        Self::Leo,
        Self::Virgo,
        Self::Libra,
        Self::Scorpio,
        Self::Sagittarius,
        Self::Capricorn,
        Self::Aquarius,
        Self::Pisces,
    ];

    /// The zero-based zodiac index, starting at Aries.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The starting ecliptic longitude of this sign, in degrees.
    pub fn start_longitude(self) -> f64 {
        (self.index() * 30) as f64
    }

    /// The full English name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Aries => "Aries",
            Self::Taurus => "Taurus",
            Self::Gemini => "Gemini",
            Self::Cancer => "Cancer",
            Self::Leo => "Leo",
            Self::Virgo => "Virgo",
            Self::Libra => "Libra",
            Self::Scorpio => "Scorpio",
            Self::Sagittarius => "Sagittarius",
            Self::Capricorn => "Capricorn",
            Self::Aquarius => "Aquarius",
            Self::Pisces => "Pisces",
        }
    }

    /// The three-letter English abbreviation.
    pub fn abbr(self) -> &'static str {
        &self.name()[..3]
    }

    /// Looks up a sign by its full name or abbreviation, ignoring ASCII case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|sign| {
            name.eq_ignore_ascii_case(sign.name()) || name.eq_ignore_ascii_case(sign.abbr())
        })
    }
}

impl fmt::Display for Sign {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A celestial body supported by NRChart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Body {
    /// Sun.
    Sun,
    /// Moon.
    Moon,
    /// Mercury.
    Mercury,
    /// Venus.
    Venus,
    /// Mars.
    Mars,
    /// Jupiter.
    Jupiter,
    /// Saturn.
    Saturn,
    /// Uranus.
    Uranus,
    /// Neptune.
    Neptune,
    /// Pluto.
    Pluto,
    /// North lunar node.
    NorthNode,
    /// South lunar node.
    SouthNode,
    /// Lilith.
    Lilith,
}

impl Body {
    /// All supported bodies in specification order.
    pub const ALL: [Self; 13] = [
        Self::Sun,
        Self::Moon,
        Self::Mercury,
        Self::Venus,
        Self::Mars,
        Self::Jupiter,
        Self::Saturn,
        Self::Uranus,
        Self::Neptune,
        Self::Pluto,
        Self::NorthNode,
        Self::SouthNode,
        Self::Lilith,
    ];

    /// The full English name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sun => "Sun",
            Self::Moon => "Moon",
            Self::Mercury => "Mercury",
            Self::Venus => "Venus",
            Self::Mars => "Mars",
            Self::Jupiter => "Jupiter",
            Self::Saturn => "Saturn",
            Self::Uranus => "Uranus",
            Self::Neptune => "Neptune",
            Self::Pluto => "Pluto",
            Self::NorthNode => "NorthNode",
            Self::SouthNode => "SouthNode",
            Self::Lilith => "Lilith",
        }
    }

    /// Three-letter body code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Sun => "SUN",
            Self::Moon => "LUN",
            Self::Mercury => "MER",
            Self::Venus => "VEN",
            Self::Mars => "MAR",
            Self::Jupiter => "JUP",
            Self::Saturn => "SAT",
            Self::Uranus => "URA",
            Self::Neptune => "NEP",
            Self::Pluto => "PLU",
            Self::NorthNode => "NOD",
            Self::SouthNode => "SND",
            Self::Lilith => "LIL",
        }
    }

    /// Looks up a body by its full name or code, ignoring ASCII case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|body| {
            name.eq_ignore_ascii_case(body.name()) || name.eq_ignore_ascii_case(body.code())
        })
    }
}

impl fmt::Display for Body {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

const MINUTES_PER_SIGN: u32 = 30 * 60;

/// An ecliptic longitude in [0, 360) and its truncated display position.
/// Source decimals can round across a minute boundary when converted to f64.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Longitude {
    degrees: f64,
    whole_minutes: u32,
}

impl Longitude {
    /// Normalizes finite degrees into [0, 360). Returns `None` for non-finite input.
    pub fn from_degrees(degrees: f64) -> Option<Self> {
        if !degrees.is_finite() {
            return None;
        }
        let normalized = degrees.rem_euclid(360.0);
        let degrees = if normalized == 360.0 || normalized == 0.0 {
            0.0
        } else {
            normalized
        };
        // Compare with the canonical representation of the nearest whole minute
        // so every minute constructed as n / 60 round-trips.
        let nearest = (degrees * 60.0).round() as u32;
        let whole_minutes = nearest - u32::from(degrees < f64::from(nearest) / 60.0);
        Some(Self {
            degrees,
            whole_minutes,
        })
    }

    /// Constructs a longitude from a sign, degree (0–29), and minute (0–59).
    ///
    /// Returns `None` if the degree or minute is out of range.
    pub fn from_sign(sign: Sign, degree: u8, minute: u8) -> Option<Self> {
        if degree > 29 || minute > 59 {
            return None;
        }
        let minutes =
            sign.index() as u32 * MINUTES_PER_SIGN + u32::from(degree) * 60 + u32::from(minute);
        Some(Self {
            degrees: f64::from(minutes) / 60.0,
            whole_minutes: minutes,
        })
    }

    /// Returns the stored longitude in decimal degrees.
    pub fn degrees(self) -> f64 {
        self.degrees
    }

    /// Returns the zodiac sign of the whole arc-minute position.
    pub fn sign(self) -> Sign {
        Sign::ALL[(self.whole_minutes / MINUTES_PER_SIGN) as usize]
    }

    /// Returns the degree within the sign, from 0 to 29.
    pub fn degree_in_sign(self) -> u8 {
        (self.whole_minutes % MINUTES_PER_SIGN / 60) as u8
    }

    /// Returns the arc-minute within the degree, from 0 to 59.
    pub fn minute(self) -> u8 {
        (self.whole_minutes % 60) as u8
    }

    pub(crate) fn with_source_minutes(mut self, minutes: u32) -> Self {
        debug_assert!(minutes < 12 * MINUTES_PER_SIGN);
        self.whole_minutes = minutes;
        self
    }
}

/// The position and motion of a body in a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// The celestial body.
    pub body: Body,
    /// The body's ecliptic longitude.
    pub longitude: Longitude,
    /// Whether the body is marked as retrograde.
    pub retrograde: bool,
}

/// Twelve house cusps in numerical order.
#[derive(Debug, Clone, PartialEq)]
pub struct Houses(pub(crate) [Longitude; 12]);

impl Houses {
    /// Returns the cusp for house 1 through 12, or None outside that range.
    pub fn cusp(&self, number: usize) -> Option<Longitude> {
        self.0.get(number.checked_sub(1)?).copied()
    }
}

/// One set of body placements and optional house cusps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wheel {
    /// Placements in source order.
    pub placements: Vec<Placement>,
    /// All twelve cusps when houses are declared.
    pub houses: Option<Houses>,
}

/// A body on a particular wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BodyRef {
    /// Zero-based wheel index.
    pub wheel: usize,
    /// Body on the wheel.
    pub body: Body,
}

/// An explicitly declared aspect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aspect {
    /// First endpoint.
    pub from: BodyRef,
    /// Second endpoint.
    pub to: BodyRef,
    /// Declared relationship between the endpoints.
    pub kind: AspectKind,
    /// One-based source line.
    pub line: usize,
}

/// Supported aspect types, with their nominal angles in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AspectKind {
    /// Conjunction (0°).
    Conjunction = 0,
    /// Semi-sextile (30°).
    SemiSextile = 30,
    /// Sextile (60°).
    Sextile = 60,
    /// Square (90°).
    Square = 90,
    /// Trine (120°).
    Trine = 120,
    /// Quincunx (150°).
    Quincunx = 150,
    /// Opposition (180°).
    Opposition = 180,
}

impl AspectKind {
    /// All supported aspects in increasing angle order.
    pub const ALL: [Self; 7] = [
        Self::Conjunction,
        Self::SemiSextile,
        Self::Sextile,
        Self::Square,
        Self::Trine,
        Self::Quincunx,
        Self::Opposition,
    ];

    /// Three-letter aspect code.
    pub fn code(self) -> &'static str {
        match self {
            Self::Conjunction => "CNJ",
            Self::SemiSextile => "SSX",
            Self::Sextile => "SXT",
            Self::Square => "SQR",
            Self::Trine => "TRI",
            Self::Quincunx => "QNX",
            Self::Opposition => "OPP",
        }
    }

    /// Nominal angle in degrees.
    pub fn angle(self) -> u16 {
        self as u16
    }

    /// Maximum allowed deviation from the nominal angle, in degrees.
    pub fn orb(self) -> f64 {
        match self {
            Self::SemiSextile | Self::Quincunx => 3.0,
            _ => 10.0,
        }
    }

    /// Looks up a code ignoring ASCII case.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|kind| code.eq_ignore_ascii_case(kind.code()))
    }

    /// Looks up an integer angle in degrees.
    pub fn from_angle(angle: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| angle == kind.angle())
    }
}

/// A chart with one wheel in v0.2.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    /// The chart title, if supplied.
    pub title: Option<String>,
    /// Wheels in source order.
    pub wheels: Vec<Wheel>,
    /// Explicit aspects in source order.
    pub aspects: Vec<Aspect>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position(longitude: Longitude) -> (Sign, u8, u8) {
        (
            longitude.sign(),
            longitude.degree_in_sign(),
            longitude.minute(),
        )
    }

    #[test]
    fn sign_boundaries() {
        for (degrees, expected) in [
            (0.0, (Sign::Aries, 0, 0)),
            (29.999, (Sign::Aries, 29, 59)),
            (29.9999, (Sign::Aries, 29, 59)),
            (30.0, (Sign::Taurus, 0, 0)),
            (359.999, (Sign::Pisces, 29, 59)),
            (360.0 - 1e-9, (Sign::Pisces, 29, 59)),
        ] {
            assert_eq!(
                position(Longitude::from_degrees(degrees).unwrap()),
                expected
            );
        }
    }

    #[test]
    fn normalizes_finite_degrees_and_canonicalizes_zero() {
        for degrees in [360.0, -360.0, -0.0, -f64::MIN_POSITIVE] {
            assert_eq!(
                Longitude::from_degrees(degrees)
                    .unwrap()
                    .degrees()
                    .to_bits(),
                0
            );
        }
        assert_eq!(Longitude::from_degrees(-0.25).unwrap().degrees(), 359.75);
    }

    #[test]
    fn rejects_invalid_longitudes() {
        for degrees in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(Longitude::from_degrees(degrees), None);
        }
        assert_eq!(Longitude::from_sign(Sign::Aries, 30, 0), None);
        assert_eq!(Longitude::from_sign(Sign::Aries, 0, 60), None);
    }

    #[test]
    fn every_whole_arc_minute_round_trips() {
        for (index, sign) in Sign::ALL.into_iter().enumerate() {
            assert_eq!(sign.index(), index);
            assert_eq!(sign.start_longitude(), (index * 30) as f64);
            for degree in 0..30 {
                for minute in 0..60 {
                    let expected = (sign, degree, minute);
                    assert_eq!(
                        position(Longitude::from_sign(sign, degree, minute).unwrap()),
                        expected
                    );
                    let total_minutes =
                        (index * 30 + usize::from(degree)) * 60 + usize::from(minute);
                    let longitude = Longitude::from_degrees(total_minutes as f64 / 60.0).unwrap();
                    assert_eq!(position(longitude), expected);
                }
            }
        }
    }

    #[test]
    fn aspect_codes_and_angles() {
        for (kind, (code, angle)) in AspectKind::ALL.into_iter().zip([
            ("CNJ", 0),
            ("SSX", 30),
            ("SXT", 60),
            ("SQR", 90),
            ("TRI", 120),
            ("QNX", 150),
            ("OPP", 180),
        ]) {
            assert_eq!((kind.code(), kind.angle()), (code, angle));
            assert_eq!(
                AspectKind::from_code(&code.to_ascii_lowercase()),
                Some(kind)
            );
            assert_eq!(AspectKind::from_angle(angle), Some(kind));
        }
        assert_eq!(AspectKind::from_angle(45), None);
        assert_eq!(AspectKind::from_code("XYZ"), None);
    }

    #[test]
    fn names_are_case_insensitive() {
        for sign in Sign::ALL {
            assert_eq!(Sign::from_name(sign.name()), Some(sign));
            assert_eq!(
                Sign::from_name(&sign.name().to_ascii_uppercase()),
                Some(sign)
            );
            assert_eq!(Sign::from_name(sign.abbr()), Some(sign));
            assert_eq!(
                Sign::from_name(&sign.abbr().to_ascii_lowercase()),
                Some(sign)
            );
            assert_eq!(sign.to_string(), sign.name());
        }
        assert_eq!(Body::from_name("MOO"), None);
        for (body, code) in Body::ALL.into_iter().zip([
            "SUN", "LUN", "MER", "VEN", "MAR", "JUP", "SAT", "URA", "NEP", "PLU", "NOD", "SND",
            "LIL",
        ]) {
            assert_eq!(body.code(), code);
            assert_eq!(Body::from_name(&code.to_ascii_lowercase()), Some(body));
            assert_eq!(Body::from_name(body.name()), Some(body));
            assert_eq!(
                Body::from_name(&body.name().to_ascii_lowercase()),
                Some(body)
            );
            assert_eq!(body.to_string(), body.name());
        }
        assert_eq!(Sign::from_name("Ophiuchus"), None);
        assert_eq!(Body::from_name("Earth"), None);
    }
}
