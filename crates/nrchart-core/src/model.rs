use crate::exact::Angle;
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
#[derive(Debug, Clone, PartialEq)]
pub struct Longitude {
    pub(crate) exact: Angle,
    degrees: f64,
    whole_minutes: u32,
}

impl Longitude {
    /// Normalizes finite degrees into [0, 360). Returns `None` for non-finite input.
    /// Canonical whole minutes retain their exact minute value. Otherwise the
    /// normalized float's shortest round-trip decimal supplies the exact angle.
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
        let exact = if degrees == f64::from(nearest) / 60.0 {
            Angle::minutes(nearest)
        } else {
            Angle::components(&[&degrees.to_string()], 0)?
        };
        let whole_minutes = nearest - u32::from(degrees < f64::from(nearest) / 60.0);
        Some(Self {
            exact,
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
            exact: Angle::minutes(minutes),
        })
    }

    /// Returns the stored longitude in decimal degrees.
    pub fn degrees(&self) -> f64 {
        self.degrees
    }

    /// Returns the zodiac sign of the whole arc-minute position.
    pub fn sign(&self) -> Sign {
        Sign::ALL[(self.whole_minutes / MINUTES_PER_SIGN) as usize]
    }

    /// Returns the degree within the sign, from 0 to 29.
    pub fn degree_in_sign(&self) -> u8 {
        (self.whole_minutes % MINUTES_PER_SIGN / 60) as u8
    }

    /// Returns the arc-minute within the degree, from 0 to 59.
    pub fn minute(&self) -> u8 {
        (self.whole_minutes % 60) as u8
    }

    pub(crate) fn from_exact(degrees: f64, exact: Angle) -> Self {
        Self {
            degrees,
            whole_minutes: exact.whole_minutes(),
            exact,
        }
    }

    pub(crate) fn opposite(&self) -> Self {
        let minutes = (self.whole_minutes + 10800) % 21600;
        let degrees = if self.whole_minutes < 10800 {
            (self.degrees + 180.0).min(360.0_f64.next_down())
        } else {
            self.degrees - 180.0
        };
        Self {
            degrees,
            whole_minutes: minutes,
            exact: self.exact.opposite(),
        }
    }
}

impl Wheel {
    pub(crate) fn position(&self, body: Body) -> Option<&Angle> {
        self.placements
            .iter()
            .find(|p| p.body == body)
            .map(|p| &p.longitude.exact)
    }
}

/// The position and motion of a body in a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    /// Stable index in the wheel's declaration order.
    pub id: usize,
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
        self.0.get(number.checked_sub(1)?).cloned()
    }
}

/// Ring density of a drawing. Selects one of the two fixed radial profiles.
///
/// The default depends on the number of charts: a single chart keeps the legacy
/// layout unless a density is requested, while several charts default to
/// [`Dense`](Self::Dense).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    /// Regular profile: 768 × 768 viewBox units with a 692-unit zodiac.
    Dense,
    /// Compact profile: 512 × 512 viewBox units with a 444-unit zodiac.
    Compact,
}

/// Optional chart-level visibility overrides.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DisplaySwitches {
    /// House grid visibility.
    pub houses: Option<bool>,
    /// Common axis visibility.
    pub angles: Option<bool>,
    /// Ascendant axis override.
    pub asc_dsc: Option<bool>,
    /// Midheaven axis override.
    pub mc_ic: Option<bool>,
    /// Label visibility.
    pub labels: Option<bool>,
    /// Cusp degree superscripts.
    pub cusp_degrees: Option<bool>,
    /// Retrograde markers.
    pub retrograde: Option<bool>,
    /// Planet degree and minute labels.
    pub degrees: Option<bool>,
}

/// Visibility after applying chart overrides and drawing defaults.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EffectiveDisplay {
    /// House grid visibility.
    pub houses: bool,
    /// Ascendant axis visibility.
    pub asc_dsc: bool,
    /// Midheaven axis visibility.
    pub mc_ic: bool,
    /// Label visibility.
    pub labels: bool,
    /// Cusp degree superscripts.
    pub cusp_degrees: bool,
    /// Retrograde markers.
    pub retrograde: bool,
    /// Planet degree and minute labels.
    pub degrees: bool,
}

impl Wheel {
    /// Resolve visibility against the current drawing settings, as for a single chart.
    pub fn effective_display(&self, global: &Settings) -> EffectiveDisplay {
        self.effective_display_for_count(global, 1)
    }

    /// Resolve visibility for a drawing with `count` charts.
    ///
    /// Cusp degrees default on for a single chart and off for several, and
    /// retrograde markers default off for four charts and on otherwise. A
    /// chart override wins over a setting, which wins over the automatic
    /// default.
    pub(crate) fn effective_display_for_count(
        &self,
        global: &Settings,
        count: usize,
    ) -> EffectiveDisplay {
        let local = self.display;
        EffectiveDisplay {
            houses: local.houses.or(global.houses).unwrap_or(true),
            labels: local.labels.or(global.labels).unwrap_or(true),
            asc_dsc: local
                .asc_dsc
                .or(local.angles)
                .or(global.asc_dsc)
                .or(global.angles)
                .unwrap_or(true),
            mc_ic: local
                .mc_ic
                .or(local.angles)
                .or(global.mc_ic)
                .or(global.angles)
                .unwrap_or(true),
            cusp_degrees: local
                .cusp_degrees
                .or(global.cusp_degrees)
                .unwrap_or(count == 1),
            retrograde: local.retrograde.or(global.retrograde).unwrap_or(count < 4),
            degrees: local.degrees.or(global.degrees).unwrap_or(count == 1),
        }
    }
}

/// Assigns the final ring number for each wheel.
///
/// Explicit [`Wheel::number`] values are reserved and must be unique and in
/// range. Unnumbered wheels take the smallest free number from 1 through 4 in
/// source order. Returns the one-based number for every wheel, or a static
/// error message for an invalid model.
pub(crate) fn resolved_wheel_numbers(wheels: &[Wheel]) -> Result<Vec<usize>, &'static str> {
    let mut used = [false; 4];
    let mut numbers = vec![0usize; wheels.len()];
    for (index, wheel) in wheels.iter().enumerate() {
        if let Some(number) = wheel.number {
            let number = usize::from(number);
            if !(1..=4).contains(&number) {
                return Err("chart number must be between 1 and 4");
            }
            if used[number - 1] {
                return Err("duplicate chart number");
            }
            used[number - 1] = true;
            numbers[index] = number;
        }
    }
    for slot in &mut numbers {
        if *slot == 0 {
            let free = used
                .iter()
                .position(|&taken| !taken)
                .expect("wheel count is validated before numbering");
            used[free] = true;
            *slot = free + 1;
        }
    }
    Ok(numbers)
}

/// One set of body placements and optional house cusps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wheel {
    /// Canonical local chart name.
    pub name: String,
    /// Chart header text.
    pub title: Option<String>,
    /// Explicit sRGB ring colour including the leading hash.
    pub accent: Option<String>,
    /// Legend text overriding the wheel title.
    pub label: Option<String>,
    /// Opaque external identifier supplied by the ref directive.
    pub reference: Option<String>,
    /// Stable ring number, 1 through 4. Assigned by declaration order when absent.
    pub number: Option<u8>,
    /// Local display overrides.
    pub display: DisplaySwitches,
    /// Supplied metadata.
    pub labels: Labels,
    /// Explicit or inferred ascendant.
    pub asc: Option<Point>,
    /// Explicit or inferred midheaven.
    pub mc: Option<Point>,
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

/// A manual or automatically selected aspect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aspect {
    /// Stable index before filtering or layout.
    pub id: usize,
    /// First endpoint.
    pub from: BodyRef,
    /// Second endpoint.
    pub to: BodyRef,
    /// Declared relationship between the endpoints.
    pub kind: AspectKind,
    /// One-based manual source line. Zero indicates an automatic match
    /// or a manual declaration without source information.
    pub line: usize,
}

impl Aspect {
    /// Source line for a manual declaration, or None for automatic matches
    /// and declarations without a source line.
    pub fn source_line(&self) -> Option<usize> {
        (self.line != 0).then_some(self.line)
    }
}

/// Supported aspect types, with their nominal angles in degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd)]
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

/// Optional metadata for one wheel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Labels {
    /// House system name.
    pub house_system: Option<String>,
    /// Node convention.
    pub node: Option<String>,
    /// Lilith convention.
    pub lilith: Option<String>,
}

/// Axis endpoint.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Position for layout.
    pub(crate) longitude: Longitude,
    /// Whether this point came from a house.
    pub derived: bool,
}

impl Point {
    /// Returns the position used for layout.
    pub fn longitude(&self) -> Longitude {
        self.longitude.clone()
    }

    /// Replaces this axis with an explicit position in decimal degrees.
    pub fn set_longitude(&mut self, longitude: Longitude) {
        self.longitude = longitude;
        self.derived = false;
    }
}

/// Selection and exact decimal orb overrides in one scope.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filter {
    /// Explicit selection, or inherit.
    pub kinds: Option<Vec<AspectKind>>,
    /// Default for every kind.
    pub all: Option<String>,
    /// Per-kind overrides.
    pub orbs: std::collections::BTreeMap<AspectKind, String>,
}
impl Filter {
    pub(crate) fn orb(&self, kind: AspectKind) -> Option<&str> {
        self.orbs
            .get(&kind)
            .or(self.all.as_ref())
            .map(String::as_str)
    }
}

/// Drawing orientation.
#[derive(Debug, Clone, PartialEq)]
pub enum Orientation {
    /// Aries at the left.
    Aries,
    /// Align to the ascendant of the wheel at this zero-based index.
    Asc(usize),
}

/// Explicit document settings. Missing values use renderer defaults.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Settings {
    /// Drawing title override.
    pub title: Option<String>,
    /// Palette name.
    pub theme: Option<String>,
    /// Positive decimal integer in pixels.
    pub canvas: Option<String>,
    /// Reference direction.
    pub orient: Option<Orientation>,
    /// Ring density. The default depends on the number of charts.
    pub density: Option<Density>,
    /// Whether to draw the legend under the wheel.
    pub legend: Option<bool>,
    /// House grid visibility.
    pub houses: Option<bool>,
    /// Common axis visibility.
    pub angles: Option<bool>,
    /// Ascendant axis override.
    pub asc_dsc: Option<bool>,
    /// Midheaven axis override.
    pub mc_ic: Option<bool>,
    /// Label visibility.
    pub labels: Option<bool>,
    /// Cusp degree superscripts.
    pub cusp_degrees: Option<bool>,
    /// Retrograde markers.
    pub retrograde: Option<bool>,
    /// Planet degree and minute labels.
    pub degrees: Option<bool>,
    /// Chart numbers at aspect endpoints. Defaults off for several charts.
    pub aspect_numbers: Option<bool>,
    /// Global aspect defaults.
    pub filter: Filter,
}

/// Aspect generation policy.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Mode {
    /// Draw selected declarations.
    #[default]
    Manual,
    /// Search placed bodies.
    Auto,
    /// Validate declarations without drawing.
    Off,
}

/// Aspect declarations and policy for a pair of wheels.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layer {
    /// Stable source wheel indices, equal for an internal layer.
    pub wheels: [usize; 2],
    /// Explicit mode, defaulting to manual.
    pub mode: Option<Mode>,
    /// Local aspect overrides.
    pub filter: Filter,
    /// Validated lines before visibility filtering.
    pub lines: Vec<Aspect>,
}

/// A drawing with its wheels and aspect layers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chart {
    /// Global directives.
    pub settings: Settings,
    /// Layers in declaration order.
    pub layers: Vec<Layer>,
    /// Parse-time snapshot. Rendering uses settings.title, then the sole wheel's title.
    pub title: Option<String>,
    /// Wheels in source order.
    pub wheels: Vec<Wheel>,
    /// Parse-time snapshot of visible aspects. Edit layers to change rendering.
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

    fn wheel(number: Option<u8>, display: DisplaySwitches) -> Wheel {
        Wheel {
            number,
            display,
            ..Wheel::default()
        }
    }

    #[test]
    fn unnumbered_charts_take_the_lowest_free_numbers_in_source_order() {
        // First unnumbered + second explicit 1 => numbers 2, 1.
        let wheels = vec![
            wheel(None, DisplaySwitches::default()),
            wheel(Some(1), DisplaySwitches::default()),
        ];
        assert_eq!(resolved_wheel_numbers(&wheels).unwrap(), [2, 1]);

        let wheels = vec![
            wheel(Some(3), DisplaySwitches::default()),
            wheel(None, DisplaySwitches::default()),
            wheel(Some(1), DisplaySwitches::default()),
            wheel(None, DisplaySwitches::default()),
        ];
        assert_eq!(resolved_wheel_numbers(&wheels).unwrap(), [3, 2, 1, 4]);
    }

    #[test]
    fn wheel_numbers_reject_duplicates_and_out_of_range() {
        let wheels = vec![
            wheel(Some(2), DisplaySwitches::default()),
            wheel(Some(2), DisplaySwitches::default()),
        ];
        assert_eq!(
            resolved_wheel_numbers(&wheels),
            Err("duplicate chart number")
        );
        assert_eq!(
            resolved_wheel_numbers(&[wheel(Some(0), DisplaySwitches::default())]),
            Err("chart number must be between 1 and 4")
        );
        assert_eq!(
            resolved_wheel_numbers(&[wheel(Some(5), DisplaySwitches::default())]),
            Err("chart number must be between 1 and 4")
        );
    }

    #[test]
    fn effective_display_resolves_cusp_degrees_and_retrograde_by_count() {
        let settings = Settings::default();
        let single = wheel(None, DisplaySwitches::default());
        assert!(
            single
                .effective_display_for_count(&settings, 1)
                .cusp_degrees
        );
        assert!(
            !single
                .effective_display_for_count(&settings, 2)
                .cusp_degrees
        );
        assert!(single.effective_display_for_count(&settings, 3).retrograde);
        assert!(!single.effective_display_for_count(&settings, 4).retrograde);
        assert!(single.effective_display_for_count(&settings, 1).degrees);
        assert!(!single.effective_display_for_count(&settings, 2).degrees);

        let settings = Settings {
            cusp_degrees: Some(true),
            retrograde: Some(true),
            degrees: Some(true),
            ..Settings::default()
        };
        assert!(
            single
                .effective_display_for_count(&settings, 2)
                .cusp_degrees
        );
        assert!(single.effective_display_for_count(&settings, 4).retrograde);
        assert!(single.effective_display_for_count(&settings, 2).degrees);

        let local = wheel(
            None,
            DisplaySwitches {
                cusp_degrees: Some(false),
                retrograde: Some(false),
                degrees: Some(false),
                ..DisplaySwitches::default()
            },
        );
        assert!(!local.effective_display_for_count(&settings, 1).cusp_degrees);
        assert!(!local.effective_display_for_count(&settings, 1).retrograde);
        assert!(!local.effective_display_for_count(&settings, 1).degrees);
    }
}
