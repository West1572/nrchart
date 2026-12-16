mod aspects;
mod houses;
mod policy;

use crate::exact::Angle;
use crate::{
    Aspect, AspectKind, Body, BodyRef, Chart, Diagnostic, Filter, Layer, Longitude, Mode,
    Orientation, Placement, Point, Settings, Sign, Wheel,
};
use std::collections::BTreeMap;

type Bodies = [Option<(usize, Angle)>; Body::ALL.len()];
type Keys = BTreeMap<String, usize>;

#[derive(Default)]
struct Collector {
    wheel: Wheel,
    bodies: Bodies,
    houses: houses::Declarations,
    keys: Keys,
    /// An ASC or H1 line was written, even if it had errors.
    asc_declared: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Start,
    Settings,
    Short,
    Named,
    Closed,
    Aspects,
    Done,
}

/// Parses an NRChart v0.5 document and reports diagnostics in source order.
pub fn parse(source: &str) -> Result<Chart, Vec<Diagnostic>> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut diagnostics = Vec::new();
    let mut chart = Chart::default();
    let mut collectors = Vec::new();
    let mut names = BTreeMap::new();
    let mut short = false;
    let mut global = Keys::new();
    let mut layers = Vec::new();
    let mut slots = BTreeMap::new();
    let mut orient = None;
    let mut block = Block::Start;
    let mut opening = None;
    let mut settings_seen = false;
    let mut chart_seen = false;
    for (i, source) in source.lines().enumerate() {
        let mut line = Line {
            number: i + 1,
            column: 1,
            rest: source,
            diagnostics: &mut diagnostics,
        };
        let Some(first) = line.next_token() else {
            continue;
        };
        let key = first.text.to_ascii_lowercase();
        if matches!(key.as_str(), "settings" | "chart" | "natal" | "aspects") {
            if let Some(error) = opening.take() {
                line.diagnostics.push(error);
            }
            if key == "aspects" && !chart_seen {
                line.error(first.column, "expected 'chart'");
                chart_seen = true;
            }
            match key.as_str() {
                "settings" => {
                    if settings_seen || chart_seen {
                        line.error(
                            first.column,
                            "settings must appear once at most, before the chart",
                        );
                    }
                    settings_seen = true;
                    block = Block::Settings;
                    line.finish("settings");
                }
                "chart" | "natal" => {
                    if key == "natal" {
                        line.error(
                            first.column,
                            format!(
                                "'{}' is no longer supported; write 'chart' instead",
                                first.text
                            ),
                        );
                    }
                    if !layers.is_empty() {
                        line.error(first.column, "charts must precede aspect layers");
                    }
                    if collectors.len() >= 4 {
                        line.error(first.column, "at most four charts are allowed");
                    }
                    chart_seen = true;
                    let mut collector = Collector::default();
                    collector.wheel.name = "A".into();
                    collector.wheel.title = line.quoted("title");
                    block = Block::Short;
                    if let Some(t) = line.next_token() {
                        if t.text.eq_ignore_ascii_case("as") {
                            block = Block::Named;
                            if let Some(id) = line.id(t) {
                                collector.wheel.name = id.text.to_ascii_uppercase();
                                let name = &collector.wheel.name;
                                if let Some((_, n)) = names.get(name) {
                                    line.error(
                                        id.column,
                                        format!(
                                            "duplicate chart '{name}' (first defined on line {n})"
                                        ),
                                    );
                                } else {
                                    names.insert(name.clone(), (collectors.len(), line.number));
                                }
                            }
                            line.finish("header");
                        } else {
                            line.trailing(
                                t,
                                if collector.wheel.title.is_some() {
                                    "title"
                                } else {
                                    "header"
                                },
                            );
                        }
                    }
                    short |= block == Block::Short;
                    if short && !collectors.is_empty() {
                        line.error(
                            first.column,
                            "the short form is allowed only for a single chart",
                        );
                    }
                    if block == Block::Short {
                        names
                            .entry("A".into())
                            .or_insert((collectors.len(), line.number));
                    }
                    collectors.push(collector);
                }
                _ => {
                    let mut current = LayerBlock::default();
                    if let Some(wheels) = line.layer_header(first, &names) {
                        let mut pair = wheels;
                        pair.sort();
                        if let Some((original, n)) = slots.get(&pair) {
                            let [a, b]: [usize; 2] = *original;
                            let mut label = format!("'{}'", collectors[a].wheel.name);
                            if a != b {
                                label.push_str(&format!(" and '{}'", collectors[b].wheel.name));
                            }
                            let message = format!(
                                "duplicate aspect layer for {label} (first defined on line {n})"
                            );
                            line.error(first.column, message);
                        } else {
                            slots.insert(pair, (wheels, line.number));
                            current.layer.wheels = wheels;
                            current.valid = true;
                        }
                    }
                    layers.push(current);
                    block = Block::Aspects;
                }
            }
            if block != Block::Short {
                opening = Some(Diagnostic::new(
                    line.number,
                    first.column,
                    format!("expected 'end' for '{key}'"),
                ));
            }
            continue;
        }
        if key == "end" {
            block = match block {
                Block::Settings => Block::Start,
                Block::Named => Block::Closed,
                Block::Aspects => Block::Done,
                _ => {
                    line.error(first.column, "unexpected 'end'");
                    block
                }
            };
            opening = None;
            line.finish("end");
            continue;
        }
        match block {
            Block::Settings => line.setting(first, &mut chart.settings, &mut global, &mut orient),
            Block::Aspects => {
                let current = layers.last_mut().unwrap();
                match key.as_str() {
                    "mode" | "kinds" | "orb" => {
                        line.policy(first, &mut current.layer, &mut current.keys)
                    }
                    _ => {
                        if let Some(a) = line.aspect(first, current.layer.wheels) {
                            current.pending.push(a)
                        }
                    }
                }
            }
            Block::Start | Block::Short | Block::Named => {
                if block == Block::Start {
                    line.error(first.column, "expected 'chart'");
                    chart_seen = true;
                    block = Block::Short;
                    short = true;
                    let mut collector = Collector::default();
                    collector.wheel.name = "A".into();
                    collectors.push(collector);
                }
                collectors.last_mut().unwrap().item(&mut line, first, &key);
            }
            _ => line.error(first.column, format!("unexpected '{}'", first.text)),
        }
    }
    if let Some(error) = opening {
        diagnostics.push(error);
    }
    if !chart_seen {
        let mut lines = source.split('\n');
        let last = lines.next_back().unwrap();
        diagnostics.push(Diagnostic::new(
            lines.count() + 1,
            last.chars().count() + 1,
            "expected 'chart'",
        ));
    }
    if let Some((number, asc, id)) = orient {
        let index = match id {
            Some(t) => names
                .get(&t.text.to_ascii_uppercase())
                .map(|&(i, _)| i)
                .or_else(|| {
                    diagnostics.push(Diagnostic::new(
                        number,
                        t.column,
                        format!("unknown chart '{}'", t.text),
                    ));
                    None
                }),
            None => Some(0),
        };
        if let Some(i) = index {
            chart.settings.orient = Some(Orientation::Asc(i));
            if let Some(c) = collectors.get(i).filter(|c| !c.asc_declared) {
                diagnostics.push(Diagnostic::new(
                    number,
                    asc.column,
                    format!("orient asc requires ASC or H1 in chart '{}'", c.wheel.name),
                ));
            }
        }
    }
    chart.wheels = collectors
        .into_iter()
        .map(|c| c.finish(&mut diagnostics))
        .collect();
    chart.title = chart
        .settings
        .title
        .clone()
        .or_else(|| match chart.wheels.as_slice() {
            [wheel] => wheel.title.clone(),
            _ => None,
        });
    for mut block in layers {
        aspects::validate(
            block.pending,
            &mut block.layer,
            &chart,
            &mut diagnostics,
            block.valid,
        );
        chart.layers.push(block.layer);
    }
    if diagnostics.is_empty() {
        chart.aspects = crate::aspects::resolve(&chart);
        Ok(chart)
    } else {
        diagnostics.sort_by_key(|e| (e.line, e.column));
        Err(diagnostics)
    }
}

#[derive(Default)]
struct LayerBlock<'a> {
    layer: Layer,
    keys: Keys,
    pending: Vec<aspects::Pending<'a>>,
    valid: bool,
}

impl Collector {
    fn item<'a>(&mut self, line: &mut Line<'a, '_>, first: Token<'a>, key: &str) {
        let before = line.diagnostics.len();
        match key {
            "accent" | "label" | "ref" => {
                line.unique(first, key, "setting", &mut self.keys);
                match key {
                    "label" => self.wheel.label = line.required_text(first),
                    "ref" => self.wheel.reference = line.required_text(first),
                    _ => {
                        let t = line.argument(first);
                        if t.text.len() == 7
                            && t.text
                                .strip_prefix('#')
                                .is_some_and(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
                        {
                            self.wheel.accent = Some(t.text.into());
                        } else {
                            line.error(t.column, "expected accent colour #RRGGBB");
                        }
                        line.finish(key);
                    }
                }
                return;
            }
            "houses" | "angles" | "asc-dsc" | "mc-ic" | "labels" => {
                line.display(first, key, &mut self.wheel.display, &mut self.keys);
                return;
            }
            _ => {}
        }
        if matches!(key, "asc" | "h1") {
            self.asc_declared = true;
        }
        line.skip_spaces();
        let (rest, column) = (line.rest, line.column);
        let second = line.next_token().filter(|_| key != "house-system");
        if let Some(op) = second.filter(|t| malformed_operator(t.text, line.rest)) {
            if op.text.starts_with('-') && op.text.ends_with('-') && op.text.len() > 2 {
                line.error(
                    op.column,
                    format!("move this aspect into 'aspects {} … end'", self.wheel.name),
                );
            } else {
                line.malformed(op);
            }
            return;
        }
        (line.rest, line.column) = (rest, column);
        if self.houses.parse_line(line, first) {
            return;
        }
        if matches!(key, "asc" | "mc") {
            let name = key.to_ascii_uppercase();
            line.unique(first, &name, "angle", &mut self.keys);
            let pos = line.next_token();
            let (longitude, r) = line.position(first, pos);
            if let Some(r) = r {
                line.error(r.column, format!("{name} cannot be retrograde"));
            }
            if let Some((longitude, exact)) = longitude {
                if line.diagnostics.len() == before {
                    let point = Some(Point {
                        longitude,
                        exact,
                        derived: false,
                    });
                    if key == "asc" {
                        self.wheel.asc = point;
                    } else {
                        self.wheel.mc = point;
                    }
                }
            }
        } else if key == "house-system" {
            line.unique(first, key, "setting", &mut self.keys);
            self.wheel.labels.house_system = line.required_text(first);
        } else if key == "node"
            || (key == "lilith"
                && !rest.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.'))
        {
            line.unique(first, key, "setting", &mut self.keys);
            let value = line.argument(first);
            let v = value.text.to_ascii_lowercase();
            if key == "node" {
                if matches!(v.as_str(), "true" | "mean") {
                    self.wheel.labels.node = Some(v);
                } else {
                    line.error(value.column, "expected 'mean' or 'true'");
                }
            } else if matches!(v.as_str(), "mean" | "osculating") {
                self.wheel.labels.lilith = Some(v);
            } else {
                line.error(value.column, "expected 'mean' or 'osculating'");
            }
            line.finish(key);
        } else {
            let pos = line.next_token();
            let id = self.wheel.placements.len();
            if let Some(p) = line.placement(first, pos, &mut self.bodies, id) {
                self.wheel.placements.push(p);
            }
        }
    }

    fn finish(mut self, errors: &mut Vec<Diagnostic>) -> Wheel {
        self.wheel.positions = self.bodies.map(|v| v.map(|(_, a)| a));
        self.houses.finish(&mut self.wheel, errors);
        self.wheel
    }
}

#[derive(Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    column: usize,
}

impl Token<'_> {
    fn end_column(self) -> usize {
        self.column + self.text.chars().count()
    }
}

struct Line<'a, 'd> {
    number: usize,
    column: usize,
    rest: &'a str,
    diagnostics: &'d mut Vec<Diagnostic>,
}

impl<'a> Line<'a, '_> {
    fn advance(&mut self, bytes: usize) {
        self.column += self.rest[..bytes].chars().count();
        self.rest = &self.rest[bytes..];
    }

    fn skip_spaces(&mut self) {
        self.advance(self.rest.len() - self.rest.trim_start_matches([' ', '\t']).len());
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        self.skip_spaces();
        let end = self
            .rest
            .bytes()
            .enumerate()
            .find_map(|(i, b)| {
                (matches!(b, b' ' | b'\t')
                    || (b == b'%' && self.rest.as_bytes().get(i + 1) == Some(&b'%')))
                .then_some(i)
            })
            .unwrap_or(self.rest.len());
        if end == 0 {
            return None;
        }
        let token = Token {
            text: &self.rest[..end],
            column: self.column,
        };
        self.advance(end);
        Some(token)
    }

    fn error(&mut self, column: usize, message: impl Into<String>) {
        self.diagnostics
            .push(Diagnostic::new(self.number, column, message));
    }

    fn trailing(&mut self, token: Token<'_>, context: &str) {
        self.error(
            token.column,
            format!("unexpected '{}' after {context}", token.text),
        );
    }

    fn placement(
        &mut self,
        first: Token<'a>,
        position: Option<Token<'a>>,
        bodies: &mut Bodies,
        id: usize,
    ) -> Option<Placement> {
        let before = self.diagnostics.len();
        let body = Body::from_name(first.text);
        if let Some(body) = body {
            if let Some((first_line, _)) = &bodies[body as usize] {
                self.error(
                    first.column,
                    format!(
                        "duplicate body '{}' (first defined on line {first_line})",
                        first.text
                    ),
                );
            }
        } else {
            self.error(first.column, format!("unknown body '{}'", first.text));
        }

        let (position, retrograde) = self.position(first, position);
        let (longitude, exact) = position?;
        if self.diagnostics.len() != before {
            return None;
        }
        let body = body?;
        bodies[body as usize] = Some((self.number, exact));
        Some(Placement {
            id,
            body,
            longitude,
            retrograde: retrograde.is_some(),
        })
    }

    fn position(
        &mut self,
        first: Token<'a>,
        position: Option<Token<'a>>,
    ) -> (Option<(Longitude, Angle)>, Option<Token<'a>>) {
        let Some(position) = position else {
            self.error(first.end_column(), "expected position");
            return (None, None);
        };
        let mut suffix = self.next_token();
        let longitude = if position.text.contains(['°', '\'', '′']) {
            let replacement = colon_suggestion(position.text);
            self.error(
                position.column,
                format!("degree and minute marks are not supported; write {replacement} instead"),
            );
            if suffix.is_some_and(|t| !is_retrograde(t)) {
                self.sign(&mut suffix, position.end_column());
            }
            None
        } else if position.text.contains(':') || suffix.is_some_and(|t| !is_retrograde(t)) {
            let sign = self.sign(&mut suffix, position.end_column());
            let parts = self.sign_degrees(position);
            parts.zip(sign).and_then(|([d, m, s], sign)| {
                let start = sign.start_longitude();
                // Do not round a long decimal just below the sign boundary into the next sign.
                Longitude::from_degrees(
                    (start + d + m / 60.0 + s / 3600.0).min((start + 30.0).next_down()),
                )
                .map(|longitude| {
                    (
                        longitude
                            .with_source_minutes(start as u32 * 60 + source_minutes(position.text)),
                        Angle::new(position.text, start as u32),
                    )
                })
            })
        } else {
            self.absolute_longitude(position)
                .map(|value| (value, Angle::new(position.text, 0)))
        };

        let retrograde = suffix.filter(|t| is_retrograde(*t));
        if retrograde.is_some() {
            suffix = self.next_token();
        }
        if let Some(token) = suffix {
            self.trailing(token, "placement");
        }

        (longitude, retrograde)
    }

    fn sign(&mut self, suffix: &mut Option<Token<'a>>, missing_column: usize) -> Option<Sign> {
        match *suffix {
            None => self.error(missing_column, "expected sign"),
            Some(token) if is_retrograde(token) => self.error(token.column, "expected sign"),
            Some(token) => {
                *suffix = self.next_token();
                let sign = Sign::from_name(token.text);
                if sign.is_none() {
                    self.error(token.column, format!("unknown sign '{}'", token.text));
                }
                return sign;
            }
        }
        None
    }

    fn sign_degrees(&mut self, token: Token<'_>) -> Option<[f64; 3]> {
        let mut parts = token.text.splitn(3, ':').peekable();
        let mut column = token.column;
        let mut values = [0.0; 3];
        for (value, (name, limit)) in
            values
                .iter_mut()
                .zip([("degree", 30), ("minute", 60), ("second", 60)])
        {
            let Some(part) = parts.next() else { break };
            let (whole, fraction) = part
                .split_once('.')
                .map_or((part, None), |(w, f)| (w, Some(f)));
            if !ascii_digits(whole) || fraction.is_some_and(|f| !ascii_digits(f)) {
                self.error(column, format!("invalid {name} '{part}'"));
                return None;
            }
            if fraction.is_some() && parts.peek().is_some() {
                self.error(column, "only the last component may have a fraction");
                return None;
            }
            if whole.parse::<u8>().unwrap_or(u8::MAX) >= limit {
                let range = if fraction.is_some() {
                    format!("[0, {limit})")
                } else {
                    format!("0..={}", limit - 1)
                };
                let hint = if name == "degree" && !token.text.contains(':') {
                    "; omit the sign for an absolute longitude"
                } else {
                    ""
                };
                self.error(
                    column,
                    format!("{name} {part} is out of range {range}{hint}"),
                );
                return None;
            }
            *value = part.parse().expect("validated decimal component");
            column += part.len() + 1;
        }
        Some(values)
    }

    fn absolute_longitude(&mut self, token: Token<'_>) -> Option<Longitude> {
        let (whole, fraction) = token
            .text
            .split_once('.')
            .map_or((token.text, None), |(whole, fraction)| {
                (whole, Some(fraction))
            });
        if !ascii_digits(whole) || fraction.is_some_and(|digits| !ascii_digits(digits)) {
            self.error(token.column, format!("invalid position '{}'", token.text));
            return None;
        }

        // Check the decimal range before rounding to f64.
        let whole = whole.trim_start_matches('0');
        if whole.len() > 3 || (whole.len() == 3 && whole >= "360") {
            self.error(
                token.column,
                format!("longitude {} is out of range [0, 360)", token.text),
            );
            return None;
        }
        let degrees: f64 = token.text.parse().expect("validated decimal longitude");
        // Rounding a decimal just below 360 up to 360 would wrap it to zero.
        Longitude::from_degrees(degrees.min(360.0_f64.next_down()))
            .map(|longitude| longitude.with_source_minutes(source_minutes(token.text)))
    }
}

fn malformed_operator(token: &str, rest: &str) -> bool {
    if token.ends_with('-') {
        return true;
    }
    let Some(inner) = token.strip_prefix('-') else {
        return false;
    };
    // A negative number is still a position unless followed by a body.
    let next = rest
        .trim_start_matches([' ', '\t'])
        .split([' ', '\t', '%'])
        .next()
        .unwrap_or_default();
    inner.starts_with(|c: char| c.is_ascii_alphabetic())
        || (ascii_digits(inner) && (Body::from_name(next).is_some() || next == "-"))
}

// Called only after validating the components and their ranges.
fn source_minutes(text: &str) -> u32 {
    let mut parts = text.split(':');
    let degrees = parts.next().unwrap();
    let (whole, fraction) = degrees.split_once('.').unwrap_or((degrees, ""));
    let minutes = if let Some(part) = parts.next() {
        part.split('.').next().unwrap().parse::<u32>().unwrap()
    } else {
        // Multiply the decimal fraction by 60 from right to left. Only the
        // carry into the integer part survives truncation, even for long inputs.
        fraction.bytes().rev().fold(0, |carry, digit| {
            (u32::from(digit - b'0') * 60 + carry) / 10
        })
    };
    whole.parse::<u32>().unwrap() * 60 + minutes
}

fn colon_suggestion(text: &str) -> String {
    let decimal = |part: &str| match part.split_once('.') {
        Some((whole, fraction)) => ascii_digits(whole) && ascii_digits(fraction),
        None => ascii_digits(part),
    };
    let stripped = text.trim_end_matches(['\'', '′']);
    if let Some((degree, minute)) = stripped.split_once(['°', ':']) {
        if ascii_digits(degree) && (minute.is_empty() || decimal(minute)) {
            return format!("{degree}:{}", if minute.is_empty() { "00" } else { minute });
        }
    }
    if decimal(stripped) {
        return format!("0:{stripped}");
    }
    "D:M".into()
}

pub(crate) fn validate_canvas(value: &str) -> Result<(), &'static str> {
    if ascii_digits(value) && value.contains(|c| c != '0') {
        Ok(())
    } else {
        Err("canvas must be a positive integer")
    }
}

pub(crate) fn validate_orb_value(value: &str) -> Result<(), &'static str> {
    let (whole, frac) = value
        .split_once('.')
        .map_or((value, None), |(w, f)| (w, Some(f)));
    if !ascii_digits(whole)
        || frac.is_some_and(|f| !ascii_digits(f))
        || whole.parse::<u32>().map_or(true, |n| {
            n > 15 || (n == 15 && frac.is_some_and(|f| f.contains(|c| c != '0')))
        })
    {
        Err("orb must be between 0 and 15 degrees inclusive")
    } else {
        Ok(())
    }
}

fn ascii_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_retrograde(token: Token<'_>) -> bool {
    token.text.eq_ignore_ascii_case("r")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn assert_errors(source: &str, expected: &[(usize, usize, &str)]) {
        let expected: Vec<_> = expected
            .iter()
            .map(|&(line, column, message)| Diagnostic::new(line, column, message))
            .collect();
        assert_eq!(parse(source).unwrap_err(), expected, "source: {source:?}");
    }

    #[test]
    fn parses_example() {
        let chart = parse(include_str!("../../../examples/example.nrchart")).unwrap();
        assert_eq!(chart.title.as_deref(), Some("Example"));
        assert_eq!(chart.wheels[0].placements.len(), 10);
        let expected = [
            (Body::Sun, 143.25, false),
            (Body::Moon, 334.0 + 2.0 / 60.0, false),
            (Body::Mercury, 151.5, true),
            (Body::Venus, 107.8, false),
            (Body::Mars, 239.0 + 59.0 / 60.0, false),
            (Body::Jupiter, 68.0, false),
            (Body::Saturn, 282.0 + 34.0 / 60.0, true),
            (Body::Uranus, 303.0 + 17.0 / 60.0, false),
            (Body::Neptune, 350.0 + 5.0 / 60.0, false),
            (Body::Pluto, 265.67, false),
        ];
        for (placement, (body, degrees, retrograde)) in
            chart.wheels[0].placements.iter().zip(expected)
        {
            assert_eq!(placement.body, body);
            assert_eq!(placement.longitude.degrees(), degrees);
            assert_eq!(placement.retrograde, retrograde);
        }
        let neptune = chart.wheels[0].placements[8].longitude;
        assert_eq!(
            (neptune.sign(), neptune.degree_in_sign(), neptune.minute()),
            (Sign::Pisces, 20, 5)
        );
    }

    #[test]
    fn parses_empty_chart() {
        assert_eq!(parse("chart").unwrap().wheels[0].name, "A");
        assert_eq!(parse("chart \"\"").unwrap().title.as_deref(), Some(""));
    }
    #[test]
    fn preserves_title_and_handles_lexical_rules() {
        let chart = parse("\u{feff}%% before\r\n\tChArT\t\" é %%  title \t\"%% after\r\n\tpLuTo\t23:15\tLEO\tr%% placement\r\nsun 143 R\r\n").unwrap();
        assert_eq!(chart.title.as_deref(), Some(" é %%  title \t"));
        assert_eq!(chart.wheels[0].placements[0].body, Body::Pluto);
        assert_eq!(chart.wheels[0].placements[0].longitude.degrees(), 143.25);
        assert_eq!(chart.wheels[0].placements[1].body, Body::Sun);
        assert_eq!(chart.wheels[0].placements[1].longitude.degrees(), 143.0);
        assert!(chart.wheels[0]
            .placements
            .iter()
            .all(|placement| placement.retrograde));
    }

    #[test]
    fn accepts_each_position_form() {
        for (position, expected) in [
            ("23 Leo", 143.0),
            ("023:015:000 Leo", 143.25),
            ("23:0 Leo", 143.0),
            ("23:15 Leo", 143.25),
            ("23:15:0 Leo", 143.25),
            ("23.25 Leo", 143.25),
            ("23:15.5 Leo", 143.0 + 15.5 / 60.0),
            ("10:23:44.30024 TAU", 40.0 + 23.0 / 60.0 + 44.30024 / 3600.0),
            ("01:02:03 Ari", 1.0 + 2.0 / 60.0 + 3.0 / 3600.0),
            ("29.9999 TAU", 59.9999),
            ("29:59:59.99 Ari", 29.0 + 59.0 / 60.0 + 59.99 / 3600.0),
            ("000143", 143.0),
            ("40.39563895600193", 40.39563895600193),
        ] {
            let chart = parse(&format!("chart\nSun {position}")).unwrap();
            assert!((chart.wheels[0].placements[0].longitude.degrees() - expected).abs() < 1e-12);
        }
        let chart = parse("chart\nSun 359.999999999999999999999999\nMoon 0").unwrap();
        assert_eq!(
            chart.wheels[0].placements[0].longitude.degrees(),
            360.0_f64.next_down()
        );
        assert_eq!(chart.wheels[0].placements[1].longitude.degrees(), 0.0);
    }

    #[test]
    fn reports_header_errors() {
        assert_errors("", &[(1, 1, "expected 'chart'")]);
        assert_errors(" \r\n\t%% comment\n", &[(3, 1, "expected 'chart'")]);
        assert_errors("%% comment\n  Sun 143", &[(2, 3, "expected 'chart'")]);
        assert_errors(
            "chart\n\tCHART \"duplicate\"",
            &[(2, 2, "the short form is allowed only for a single chart")],
        );
        assert_errors("chart\t\"é %% still title", &[(1, 7, "unterminated title")]);
        assert_errors(
            "chart \"é\" extra",
            &[(1, 11, "unexpected 'extra' after title")],
        );
        assert_errors("chart extra", &[(1, 7, "unexpected 'extra' after header")]);
    }

    #[test]
    fn reports_unknown_and_duplicate_bodies() {
        assert_errors("chart\n  Sunn 34", &[(2, 3, "unknown body 'Sunn'")]);
        assert_errors(
            "chart\nSun 34\n\tsUN 45",
            &[(3, 2, "duplicate body 'sUN' (first defined on line 2)")],
        );
    }

    #[test]
    fn reports_missing_and_unknown_placement_parts() {
        assert_errors("chart\nSun\t", &[(2, 4, "expected position")]);
        assert_errors("chart\nSun %% note", &[(2, 4, "expected position")]);
        assert_errors("chart\nSun 23:0 ", &[(2, 9, "expected sign")]);
        assert_errors("chart\nSun 23:15 %% note", &[(2, 10, "expected sign")]);
        assert_errors("chart\nSun 23:0 R", &[(2, 10, "expected sign")]);
        assert_errors("chart\nSun 23:15 Leon", &[(2, 11, "unknown sign 'Leon'")]);
        assert_errors(
            "chart\nSun 143 Leo",
            &[(
                2,
                5,
                "degree 143 is out of range 0..=29; omit the sign for an absolute longitude",
            )],
        );
        assert_errors(
            "chart\n\tSun 23:15 Leo r foo bar",
            &[(2, 18, "unexpected 'foo' after placement")],
        );
    }

    #[test]
    fn numbers_with_signs_are_in_sign_degrees() {
        assert_errors(
            "chart\nJUP 30 Tau\nVEN 40.3 TAU",
            &[
                (
                    2,
                    5,
                    "degree 30 is out of range 0..=29; omit the sign for an absolute longitude",
                ),
                (
                    3,
                    5,
                    "degree 40.3 is out of range [0, 30); omit the sign for an absolute longitude",
                ),
            ],
        );
        assert!(parse("chart\nJUP 30\nVEN 40.3").is_ok());
    }

    #[test]
    fn reports_out_of_range_parts() {
        assert_errors(
            "chart\nSun 30:75 Leo",
            &[(2, 5, "degree 30 is out of range 0..=29")],
        );
        assert_errors(
            "chart\nSun 23:75 Leo",
            &[(2, 8, "minute 75 is out of range 0..=59")],
        );
        assert_errors(
            "chart\nSun 360",
            &[(2, 5, "longitude 360 is out of range [0, 360)")],
        );
        assert_errors(
            "chart\nSun 0360.0",
            &[(2, 5, "longitude 0360.0 is out of range [0, 360)")],
        );
    }

    #[test]
    fn rejects_other_position_shapes() {
        for position in [
            "+143", "-143", ".25", "143.", "14e1", "143.2.5", "１２", "NaN",
        ] {
            let message = format!("invalid position '{position}'");
            assert_errors(&format!("chart\nSun {position}"), &[(2, 5, &message)]);
        }
        for (position, column, message) in [
            (":15", 5, "invalid degree ''"),
            ("23:", 8, "invalid minute ''"),
            ("23:９", 8, "invalid minute '９'"),
            ("1.5:2", 5, "only the last component may have a fraction"),
            ("1:2.5:3", 7, "only the last component may have a fraction"),
            ("1:2:3:4", 9, "invalid second '3:4'"),
            ("1:2:60", 9, "second 60 is out of range 0..=59"),
            ("30.1:0", 5, "only the last component may have a fraction"),
            ("1:60.5", 7, "minute 60.5 is out of range [0, 60)"),
            ("1:2:60.1", 9, "second 60.1 is out of range [0, 60)"),
        ] {
            assert_errors(
                &format!("chart\nSun {position} Leo"),
                &[(2, column, message)],
            );
        }
    }

    #[test]
    fn collects_independent_line_errors_in_order() {
        assert_errors(
            "chart\nSunn 34\nMoon 23:75 Leo\nMercury 360",
            &[
                (2, 1, "unknown body 'Sunn'"),
                (3, 9, "minute 75 is out of range 0..=59"),
                (4, 9, "longitude 360 is out of range [0, 360)"),
            ],
        );
    }

    #[test]
    fn collects_independent_errors_on_a_line_and_recovers_from_missing_header() {
        assert_errors(
            "\tSunn 30:75 Leon r foo\nMoon 0",
            &[
                (1, 2, "expected 'chart'"),
                (1, 2, "unknown body 'Sunn'"),
                (1, 7, "degree 30 is out of range 0..=29"),
                (1, 13, "unknown sign 'Leon'"),
                (1, 20, "unexpected 'foo' after placement"),
            ],
        );
    }

    #[test]
    fn truncates_source_minutes_before_binary_rounding() {
        for (text, expected) in [
            ("143.25", 15),
            ("23:15 Leo", 15),
            ("0:01 Leo", 1),
            ("143.249999999999999999999", 14),
            ("23:14.999999999999999999 Leo", 14),
            ("29:59:59.99999 Leo", 59),
            ("10:59.999999 Leo", 59),
            ("359.999999999", 59),
        ] {
            let chart = parse(&format!("chart\nSUN {text}")).unwrap();
            assert_eq!(
                chart.wheels[0].placements[0].longitude.minute(),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn malformed_operators_and_failed_placements_do_not_reserve_bodies() {
        for op in ["-SQR", "SQR-", "- CNJ -", "-90", "90-"] {
            let token = op.split_whitespace().next().unwrap();
            assert_errors(
                &format!("chart\nSUN 0\nLUN 90\nSUN {op} LUN"),
                &[(
                    4,
                    5,
                    &format!("malformed aspect '{token}'; write it as -90-"),
                )],
            );
        }
        assert_errors("chart\nSUN -5 Leo\nSUN 0", &[(2, 5, "invalid degree '-5'")]);
        assert_errors(
            "chart\nSUN 0 Leo R extra\nSUN 0",
            &[(2, 13, "unexpected 'extra' after placement")],
        );
    }

    #[test]
    fn recovers_after_removed_marks() {
        assert_errors(
            "chart\nSUN 23°15' Leon R extra",
            &[
                (
                    2,
                    5,
                    "degree and minute marks are not supported; write 23:15 instead",
                ),
                (2, 12, "unknown sign 'Leon'"),
                (2, 19, "unexpected 'extra' after placement"),
            ],
        );
    }

    #[test]
    fn rejects_removed_marks_at_position_start() {
        for (position, suggestion) in [
            ("23°15'", "23:15"),
            ("23°15′", "23:15"),
            ("23°15.5′", "23:15.5"),
            ("4°02", "4:02"),
            ("4°", "4:00"),
            ("1:2′", "1:2"),
            ("5'", "0:5"),
            ("x°", "D:M"),
        ] {
            assert_errors(
                &format!("chart\n  LUN {position} Leo"),
                &[(
                    2,
                    7,
                    &format!(
                        "degree and minute marks are not supported; write {suggestion} instead"
                    ),
                )],
            );
        }
        assert_errors("chart\nSUN 23:15", &[(2, 10, "expected sign")]);
    }

    #[test]
    fn prohibited_retrograde_survives_invalid_positions() {
        for (input, column, message) in [
            ("ASC 360 R", 9, "ASC cannot be retrograde"),
            ("H1 30 Ari R", 11, "a house cusp cannot be retrograde"),
            ("MC 23°15′ Leo R extra", 15, "MC cannot be retrograde"),
        ] {
            let errors = parse(&format!("chart\n{input}")).unwrap_err();
            assert!(errors.contains(&Diagnostic::new(2, column, message)));
            assert!(errors.iter().any(|e| e.line == 2 && e.column < column));
        }
    }

    #[test]
    fn coincident_adjacent_cusps_after_first() {
        assert_errors("chart\nH1 0\nH2 30\nH3 30\nH4 90\nH5 120\nH6 150", &[(4,4,"cusp of 'H3' (0°00' Tau) coincides with 'H2' (0°00' Tau); every house must span more than 0°")]);
    }

    #[test]
    fn out_of_orb_pair_still_counts() {
        assert_errors(
            "chart\nSUN 0\nLUN 90\naspects A\nSUN -60- LUN\nLUN -90- SUN\nend",
            &[
                (
                    5,
                    5,
                    "aspect 'SUN' -60- 'LUN' is 90° apart; expected 60° ± 10°",
                ),
                (
                    6,
                    1,
                    "duplicate aspect 'LUN'–'SUN' (first defined on line 5)",
                ),
            ],
        );
    }

    #[test]
    fn quoted_text_rejects_bare_cr() {
        for (source, line, column) in [
            ("chart \"é\rb\"", 1, 9),
            ("settings\ntitle \"a\rb\"\nend\nchart", 2, 9),
            ("chart\nhouse-system \"a\rb\"", 2, 16),
        ] {
            assert_errors(source, &[(line, column, "line break in quoted text")]);
        }
        parse("chart \"a%%b\"\r\nhouse-system \"c\"\r\n").unwrap();
    }

    #[test]
    fn long_kind_list_keeps_unicode_columns_and_attached_comments() {
        let source = format!(
            "settings\nkinds é {}0%%ignored\nend\nchart",
            "0 ".repeat(20000)
        );
        let errors = parse(&source).unwrap_err();
        assert_eq!(errors.len(), 20001);
        assert_eq!(
            errors.last().unwrap(),
            &Diagnostic::new(2, 40009, "duplicate aspect kind '0'")
        );
    }

    #[test]
    fn long_zero_orb_does_not_expand_diagnostics() {
        let source = format!(
            "chart\nSUN 0\nLUN 90\nMAR 91\naspects A\norb all 0.{}\nSUN -60- MAR\n{}end",
            "0".repeat(10000),
            "SUN -60- LUN\n".repeat(100)
        );
        let errors = parse(&source).unwrap_err();
        assert_eq!(errors.len(), 101);
        assert!(errors[0].message.ends_with("± 0°"));
        assert!(errors.iter().map(|e| e.message.len()).sum::<usize>() < source.len());
    }
}
