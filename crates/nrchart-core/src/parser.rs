//! v0.2 diagnostics, with sample tokens and line numbers:
//!
//! - expected header 'natal', misplaced header 'natal', unterminated title
//! - unexpected 'extra' after header / title / placement / aspect
//! - unknown body 'Earth', duplicate body 'SUN' (first defined on line 2)
//! - expected position, invalid position '1e2', longitude 360 is out of range [0, 360)
//! - expected sign, unknown sign 'Leon'
//! - invalid degree 'x', invalid minute 'x', invalid second 'x'
//! - degree 30 is out of range 0..=29; omit the sign for an absolute longitude
//! - minute 60 is out of range 0..=59,
//!   second 60 is out of range 0..=59 (fractional ranges use [0, 30) or [0, 60))
//! - degree and minute marks are not supported; write 23:15 instead
//! - only the last component may have a fraction
//! - malformed aspect '-SQR'; write it as -SQR- or -90-
//! - expected body, unknown aspect '-XYZ-', unknown aspect angle 45
//! - aspect refers to 'MAR', which is not placed
//! - aspect of 'SUN' with itself
//! - duplicate aspect 'SUN'–'MAR' (first defined on line 2)

mod houses;

use crate::exact::Angle;

type Bodies = [Option<(usize, Angle)>; Body::ALL.len()];

use crate::{
    Aspect, AspectKind, Body, BodyRef, Chart, Diagnostic, Longitude, Placement, Sign, Wheel,
};

/// Parses an NRChart v0.2 source, collecting diagnostics in source order.
pub fn parse(source: &str) -> Result<Chart, Vec<Diagnostic>> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut chart = Chart {
        wheels: vec![Wheel::default()],
        ..Chart::default()
    };
    let mut houses = houses::Declarations::default();
    let mut pending = Vec::new();
    let mut diagnostics = Vec::new();
    let mut first_meaningful_line = true;
    let mut bodies: Bodies = Default::default();

    for (index, line) in source.lines().enumerate() {
        let mut line = Line {
            number: index + 1,
            source: line,
            rest: line,
            diagnostics: &mut diagnostics,
        };
        let Some(first) = line.next_token() else {
            continue;
        };
        let is_header = first.text.eq_ignore_ascii_case("natal");
        if first_meaningful_line {
            first_meaningful_line = false;
            if is_header {
                chart.title = line.title();
                continue;
            }
            line.error(1, "expected header 'natal'");
        } else if is_header {
            line.error(first.column, "misplaced header 'natal'");
            continue;
        }
        if houses.parse_line(&mut line, first) {
            continue;
        }
        let second = line.next_token();
        if let Some(operator) = second.filter(|t| {
            t.text.chars().count() >= 3 && t.text.starts_with('-') && t.text.ends_with('-')
        }) {
            pending.push((line.number, line.source, line.rest, first, operator));
        } else if let Some(operator) = second.filter(|t| malformed_operator(t.text, line.rest)) {
            line.error(
                operator.column,
                format!(
                    "malformed aspect '{}'; write it as -SQR- or -90-",
                    operator.text
                ),
            );
        } else if let Some(placement) = line.placement(first, second, &mut bodies) {
            chart.wheels[0].placements.push(placement);
        }
    }

    chart.wheels[0].houses = houses.finish(&mut diagnostics);
    if first_meaningful_line {
        diagnostics.push(Diagnostic::new(1, 1, "expected header 'natal'"));
    }
    for (number, source, rest, first, operator) in pending {
        let mut line = Line {
            number,
            source,
            rest,
            diagnostics: &mut diagnostics,
        };
        if let Some(aspect) = line.aspect(first, operator, &bodies, &chart) {
            chart.aspects.push(aspect);
        }
    }
    if diagnostics.is_empty() {
        Ok(chart)
    } else {
        diagnostics.sort_by_key(|error| (error.line, error.column));
        Err(diagnostics)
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
    source: &'a str,
    rest: &'a str,
    diagnostics: &'d mut Vec<Diagnostic>,
}

impl<'a> Line<'a, '_> {
    fn column(&self) -> usize {
        self.source[..self.source.len() - self.rest.len()]
            .chars()
            .count()
            + 1
    }

    fn skip_spaces(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t']);
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        self.skip_spaces();
        let before_comment = self
            .rest
            .split_once("%%")
            .map_or(self.rest, |(text, _)| text);
        let end = before_comment
            .find([' ', '\t'])
            .unwrap_or(before_comment.len());
        if end == 0 {
            return None;
        }
        let token = Token {
            text: &self.rest[..end],
            column: self.column(),
        };
        self.rest = &self.rest[end..];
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

    fn title(&mut self) -> Option<String> {
        self.skip_spaces();
        let Some(quoted) = self.rest.strip_prefix('"') else {
            if let Some(token) = self.next_token() {
                self.trailing(token, "header");
            }
            return None;
        };
        let Some((title, rest)) = quoted.split_once('"') else {
            self.error(self.column(), "unterminated title");
            return None;
        };
        self.rest = rest;
        if let Some(token) = self.next_token() {
            self.trailing(token, "title");
        }
        Some(title.to_owned())
    }

    fn endpoint(&mut self, token: Token<'_>, bodies: &Bodies) -> Option<BodyRef> {
        let Some(body) = Body::from_name(token.text) else {
            self.error(token.column, format!("unknown body '{}'", token.text));
            return None;
        };
        if bodies[body as usize].is_none() {
            self.error(
                token.column,
                format!("aspect refers to '{}', which is not placed", token.text),
            );
        }
        Some(BodyRef { wheel: 0, body })
    }

    fn aspect(
        &mut self,
        first: Token<'_>,
        operator: Token<'_>,
        bodies: &Bodies,
        chart: &Chart,
    ) -> Option<Aspect> {
        let errors_before = self.diagnostics.len();
        let last = self.next_token();
        if let Some(extra) = self.next_token() {
            self.trailing(extra, "aspect");
        }
        let from = self.endpoint(first, bodies);
        let value = &operator.text[1..operator.text.len() - 1];
        let kind = if ascii_digits(value) {
            let kind = value
                .parse()
                .ok()
                .filter(|_| value == "0" || !value.starts_with('0'))
                .and_then(AspectKind::from_angle);
            if kind.is_none() {
                self.error(operator.column, format!("unknown aspect angle {value}"));
            }
            kind
        } else {
            let kind = AspectKind::from_code(value);
            if kind.is_none() {
                self.error(
                    operator.column,
                    format!("unknown aspect '{}'", operator.text),
                );
            }
            kind
        };
        let Some(last) = last else {
            self.error(operator.end_column(), "expected body");
            return None;
        };
        let to = self.endpoint(last, bodies)?;
        let from = from?;
        if from == to {
            self.error(
                last.column,
                format!("aspect of '{}' with itself", first.text),
            );
            return None;
        }
        // Only valid declarations participate in unordered pair uniqueness.
        if self.diagnostics.len() != errors_before {
            return None;
        }
        if let Some(previous) = chart
            .aspects
            .iter()
            .find(|a| (a.from == from && a.to == to) || (a.from == to && a.to == from))
        {
            self.error(
                first.column,
                format!(
                    "duplicate aspect '{}'–'{}' (first defined on line {})",
                    first.text, last.text, previous.line
                ),
            );
            return None;
        }
        let kind = kind?;
        // A missing header can already have produced an error on this line.
        if !self
            .diagnostics
            .iter()
            .any(|error| error.line == self.number)
        {
            let exact = |reference: BodyRef| &bodies[reference.body as usize].as_ref().unwrap().1;
            if !exact(from).within_orb(exact(to), kind.angle(), kind.orb() as u16) {
                let longitude = |reference: BodyRef| {
                    chart.wheels[reference.wheel]
                        .placements
                        .iter()
                        .find(|p| p.body == reference.body)
                        .expect("resolved aspect endpoint")
                        .longitude
                        .degrees()
                };
                let d = (longitude(from) - longitude(to)).abs();
                let separation = d.min(360.0 - d);
                let degrees = format!("{separation:.2}");
                self.error(
                    operator.column,
                    format!(
                        "aspect '{}' {} '{}' is {}° apart; expected {}° ± {}°",
                        first.text,
                        operator.text,
                        last.text,
                        degrees.trim_end_matches('0').trim_end_matches('.'),
                        kind.angle(),
                        kind.orb()
                    ),
                );
            }
        }
        Some(Aspect {
            from,
            to,
            kind,
            line: self.number,
        })
    }

    fn placement(
        &mut self,
        first: Token<'a>,
        position: Option<Token<'a>>,
        bodies: &mut Bodies,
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

        let ((longitude, exact), retrograde) = self.position(first, position)?;
        if self.diagnostics.len() != before {
            return None;
        }
        let body = body?;
        bodies[body as usize] = Some((self.number, exact));
        Some(Placement {
            body,
            longitude,
            retrograde: retrograde.is_some(),
        })
    }

    fn position(
        &mut self,
        first: Token<'a>,
        position: Option<Token<'a>>,
    ) -> Option<((Longitude, Angle), Option<Token<'a>>)> {
        let Some(position) = position else {
            self.error(first.end_column(), "expected position");
            return None;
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

        Some((longitude?, retrograde))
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
    let stripped = text.trim_end_matches(['\'', '′']);
    if let Some((degree, minute)) = stripped.split_once(['°', ':']) {
        if ascii_digits(degree) && (minute.is_empty() || ascii_digits(minute)) {
            return format!("{degree}:{}", if minute.is_empty() { "00" } else { minute });
        }
    }
    if ascii_digits(stripped) {
        return format!("0:{stripped}");
    }
    "D:M".into()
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
        assert_eq!(
            parse("natal"),
            Ok(Chart {
                wheels: vec![Wheel::default()],
                ..Chart::default()
            })
        );
        assert_eq!(
            parse("natal \"\""),
            Ok(Chart {
                title: Some(String::new()),
                wheels: vec![Wheel::default()],
                ..Chart::default()
            })
        );
    }

    #[test]
    fn preserves_title_and_handles_lexical_rules() {
        let chart = parse("\u{feff}%% before\r\n\tNaTaL\t\" é %%  title \t\"%% after\r\n\tpLuTo\t23:15\tLEO\tr%% placement\r\nsun 143 R\r\n").unwrap();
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
            let chart = parse(&format!("natal\nSun {position}")).unwrap();
            assert!((chart.wheels[0].placements[0].longitude.degrees() - expected).abs() < 1e-12);
        }
        let chart = parse("natal\nSun 359.999999999999999999999999\nMoon 0").unwrap();
        assert_eq!(
            chart.wheels[0].placements[0].longitude.degrees(),
            360.0_f64.next_down()
        );
        assert_eq!(chart.wheels[0].placements[1].longitude.degrees(), 0.0);
    }

    #[test]
    fn reports_header_errors() {
        assert_errors("", &[(1, 1, "expected header 'natal'")]);
        assert_errors(" \r\n\t%% comment\n", &[(1, 1, "expected header 'natal'")]);
        assert_errors(
            "%% comment\n  Sun 143",
            &[(2, 1, "expected header 'natal'")],
        );
        assert_errors(
            "natal\n\tNATAL \"duplicate\"",
            &[(2, 2, "misplaced header 'natal'")],
        );
        assert_errors("natal\t\"é %% still title", &[(1, 7, "unterminated title")]);
        assert_errors(
            "natal \"é\" extra",
            &[(1, 11, "unexpected 'extra' after title")],
        );
        assert_errors("natal extra", &[(1, 7, "unexpected 'extra' after header")]);
    }

    #[test]
    fn reports_unknown_and_duplicate_bodies() {
        assert_errors("natal\n  Sunn 34", &[(2, 3, "unknown body 'Sunn'")]);
        assert_errors(
            "natal\nSun 34\n\tsUN 45",
            &[(3, 2, "duplicate body 'sUN' (first defined on line 2)")],
        );
    }

    #[test]
    fn reports_missing_and_unknown_placement_parts() {
        assert_errors("natal\nSun\t", &[(2, 4, "expected position")]);
        assert_errors("natal\nSun %% note", &[(2, 4, "expected position")]);
        assert_errors("natal\nSun 23:0 ", &[(2, 9, "expected sign")]);
        assert_errors("natal\nSun 23:15 %% note", &[(2, 10, "expected sign")]);
        assert_errors("natal\nSun 23:0 R", &[(2, 10, "expected sign")]);
        assert_errors("natal\nSun 23:15 Leon", &[(2, 11, "unknown sign 'Leon'")]);
        assert_errors(
            "natal\nSun 143 Leo",
            &[(
                2,
                5,
                "degree 143 is out of range 0..=29; omit the sign for an absolute longitude",
            )],
        );
        assert_errors(
            "natal\n\tSun 23:15 Leo r foo bar",
            &[(2, 18, "unexpected 'foo' after placement")],
        );
    }

    #[test]
    fn numbers_with_signs_are_in_sign_degrees() {
        assert_errors(
            "natal\nJUP 30 Tau\nVEN 40.3 TAU",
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
        assert!(parse("natal\nJUP 30\nVEN 40.3").is_ok());
    }

    #[test]
    fn reports_out_of_range_parts() {
        assert_errors(
            "natal\nSun 30:75 Leo",
            &[(2, 5, "degree 30 is out of range 0..=29")],
        );
        assert_errors(
            "natal\nSun 23:75 Leo",
            &[(2, 8, "minute 75 is out of range 0..=59")],
        );
        assert_errors(
            "natal\nSun 360",
            &[(2, 5, "longitude 360 is out of range [0, 360)")],
        );
        assert_errors(
            "natal\nSun 0360.0",
            &[(2, 5, "longitude 0360.0 is out of range [0, 360)")],
        );
    }

    #[test]
    fn rejects_other_position_shapes() {
        for position in [
            "+143", "-143", ".25", "143.", "14e1", "143.2.5", "１２", "NaN",
        ] {
            let message = format!("invalid position '{position}'");
            assert_errors(&format!("natal\nSun {position}"), &[(2, 5, &message)]);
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
                &format!("natal\nSun {position} Leo"),
                &[(2, column, message)],
            );
        }
    }

    #[test]
    fn collects_independent_line_errors_in_order() {
        assert_errors(
            "natal\nSunn 34\nMoon 23:75 Leo\nMercury 360",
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
                (1, 1, "expected header 'natal'"),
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
            let chart = parse(&format!("natal\nSUN {text}")).unwrap();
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
                &format!("natal\nSUN 0\nLUN 90\nSUN {op} LUN"),
                &[(
                    4,
                    5,
                    &format!("malformed aspect '{token}'; write it as -SQR- or -90-"),
                )],
            );
        }
        assert_errors("natal\nSUN -5 Leo\nSUN 0", &[(2, 5, "invalid degree '-5'")]);
        assert_errors(
            "natal\nSUN 0 Leo R extra\nSUN 0",
            &[(2, 13, "unexpected 'extra' after placement")],
        );
    }

    #[test]
    fn recovers_after_removed_marks() {
        assert_errors(
            "natal\nSUN 23°15' Leon R extra",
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
            ("4°02", "4:02"),
            ("4°", "4:00"),
            ("1:2′", "1:2"),
            ("5'", "0:5"),
            ("x°", "D:M"),
        ] {
            assert_errors(
                &format!("natal\n  LUN {position} Leo"),
                &[(
                    2,
                    7,
                    &format!(
                        "degree and minute marks are not supported; write {suggestion} instead"
                    ),
                )],
            );
        }
        assert_errors("natal\nSUN 23:15", &[(2, 10, "expected sign")]);
    }

    #[test]
    fn resolves_mixed_references_in_source_order() {
        let chart = parse("natal\r\nNorthNode -sQr- LUN %% forward\r\nNOD 0 R\r\nMoon 90\r\nSouthNode 2 r\r\nLIL 62 R\r\nLilith -60- SND").unwrap();
        assert_eq!(chart.wheels.len(), 1);
        assert_eq!(chart.wheels[0].placements.len(), 4);
        assert!(chart.wheels[0]
            .placements
            .iter()
            .filter(|p| p.body != Body::Moon)
            .all(|p| p.retrograde));
        assert_eq!(
            chart.aspects,
            [
                Aspect {
                    from: BodyRef {
                        wheel: 0,
                        body: Body::NorthNode
                    },
                    to: BodyRef {
                        wheel: 0,
                        body: Body::Moon
                    },
                    kind: AspectKind::Square,
                    line: 2
                },
                Aspect {
                    from: BodyRef {
                        wheel: 0,
                        body: Body::Lilith
                    },
                    to: BodyRef {
                        wheel: 0,
                        body: Body::SouthNode
                    },
                    kind: AspectKind::Sextile,
                    line: 7
                },
            ]
        );
        assert_eq!(parse("natal\nNOD 1").unwrap().wheels[0].placements.len(), 1);
        for kind in AspectKind::ALL {
            for op in [kind.code().to_owned(), kind.angle().to_string()] {
                assert_eq!(
                    parse(&format!(
                        "natal\nSUN 0\nMAR {}\nSUN -{op}- MAR",
                        kind.angle()
                    ))
                    .unwrap()
                    .aspects[0]
                        .kind,
                    kind
                );
            }
        }
    }

    #[test]
    fn checks_inclusive_orbs_for_every_kind() {
        for kind in AspectKind::ALL {
            let orb = match kind {
                AspectKind::SemiSextile | AspectKind::Quincunx => 3.0,
                _ => 10.0,
            };
            for direction in [-1.0, 1.0] {
                let boundary = f64::from(kind.angle()) + direction * orb;
                if !(0.0..=180.0).contains(&boundary) {
                    continue;
                }
                let chart = |distance| {
                    parse(&format!(
                        "natal\nSUN 0\nMAR {distance}\nSUN -{}- MAR",
                        kind.code()
                    ))
                };
                chart(boundary).unwrap();
                let errors = chart(boundary + direction * 0.001).unwrap_err();
                assert_eq!((errors[0].line, errors[0].column), (4, 5));
            }
        }
        parse("natal\nSUN -30- MAR\nSUN 358\nMAR 31").unwrap();
        parse("natal\nSUN 5\nMAR 355\nSUN -CNJ- MAR").unwrap();
    }

    #[test]
    fn accepts_fractional_positions_at_the_inclusive_orb_limit() {
        parse("natal\nSUN 0:01 Leo\nMAR 10:01 Sco\nSUN -SQR- MAR").unwrap();
        parse("natal\nSUN 31.4\nMAR 64.4\nSUN -SSX- MAR").unwrap();
        assert_errors(
            "natal\nSUN 31.4\nMAR 64.401\nSUN -SSX- MAR",
            &[(
                4,
                5,
                "aspect 'SUN' -SSX- 'MAR' is 33° apart; expected 30° ± 3°",
            )],
        );
    }

    #[test]
    fn reports_orb_errors_at_the_operator() {
        assert_errors(
            "natal\nSUN 0\nMAR 37.5\nSUN -SQR- MAR",
            &[(
                4,
                5,
                "aspect 'SUN' -SQR- 'MAR' is 37.5° apart; expected 90° ± 10°",
            )],
        );
        assert_errors(
            "natal\nSUN 0\nMAR 180\nSUN -CNJ- MAR",
            &[(
                4,
                5,
                "aspect 'SUN' -CNJ- 'MAR' is 180° apart; expected 0° ± 10°",
            )],
        );
        assert_errors(
            "natal\n  Sun -150- mArS\nSUN 358\nMAR 31.126",
            &[(
                2,
                7,
                "aspect 'Sun' -150- 'mArS' is 33.13° apart; expected 150° ± 3°",
            )],
        );
        assert_errors(
            "SUN -SQR- MAR\nSUN 0\nMAR 1",
            &[(1, 1, "expected header 'natal'")],
        );
    }

    #[test]
    fn invalid_aspects_do_not_participate_in_duplicate_checks() {
        let source =
            "natal\nSUN -SQR- MAR\nSUN -XYZ- MAR\nSUN -45- MAR\nSUN -sqr- MAR extra\nSUN 1\nMAR 91";
        assert_errors(
            source,
            &[
                (3, 5, "unknown aspect '-XYZ-'"),
                (4, 5, "unknown aspect angle 45"),
                (5, 15, "unexpected 'extra' after aspect"),
            ],
        );
        let source = "natal\nSUN 1\nMAR 61\nSUN -90- MAR extra\nMAR -60- SUN\nSUN -0- LUN\nLUN -0- SUN\nSUN -0- SUN\nSUN -0- SUN";
        assert_errors(
            source,
            &[
                (4, 14, "unexpected 'extra' after aspect"),
                (6, 9, "aspect refers to 'LUN', which is not placed"),
                (7, 1, "aspect refers to 'LUN', which is not placed"),
                (8, 9, "aspect of 'SUN' with itself"),
                (9, 9, "aspect of 'SUN' with itself"),
            ],
        );
    }

    #[test]
    fn reports_aspect_errors_in_source_order() {
        assert_errors(
            "natal\nSUN 1\nMAR 2\nSUN -090- MAR",
            &[(4, 5, "unknown aspect angle 090")],
        );
        let source = "natal\n  SUN -XYZ- MAR\nSUN -45- Moon\nSUN 1\nMoon 91\nSUN -0- SUN\nLUN -90- SUN\n SUN -TRI- Moon\nSUN -60-\nSUN -90- LUN extra";
        assert_errors(
            source,
            &[
                (2, 7, "unknown aspect '-XYZ-'"),
                (2, 13, "aspect refers to 'MAR', which is not placed"),
                (3, 5, "unknown aspect angle 45"),
                (6, 9, "aspect of 'SUN' with itself"),
                (
                    8,
                    2,
                    "duplicate aspect 'SUN'–'Moon' (first defined on line 7)",
                ),
                (9, 9, "expected body"),
                (10, 14, "unexpected 'extra' after aspect"),
            ],
        );
        assert_errors(
            "natal\nnatal.SUN 1\nMAR -0- natal.LUN",
            &[
                (2, 1, "unknown body 'natal.SUN'"),
                (3, 1, "aspect refers to 'MAR', which is not placed"),
                (3, 9, "unknown body 'natal.LUN'"),
            ],
        );
    }
}
