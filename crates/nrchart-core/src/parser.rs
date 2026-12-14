use crate::{Body, Chart, Diagnostic, Longitude, Placement, Sign};

/// Parses an NRChart v0.1 source, collecting diagnostics in source order.
pub fn parse(source: &str) -> Result<Chart, Vec<Diagnostic>> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let mut chart = Chart::default();
    let mut diagnostics = Vec::new();
    let mut first_meaningful_line = true;
    let mut body_lines = [None; Body::ALL.len()];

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
        if let Some(placement) = line.placement(first, &mut body_lines) {
            chart.placements.push(placement);
        }
    }

    if first_meaningful_line {
        diagnostics.push(Diagnostic::new(1, 1, "expected header 'natal'"));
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
        (!title.is_empty()).then(|| title.to_owned())
    }

    fn placement(
        &mut self,
        first: Token<'a>,
        body_lines: &mut [Option<usize>; Body::ALL.len()],
    ) -> Option<Placement> {
        let body = Body::from_name(first.text);
        if let Some(body) = body {
            let first_line = body_lines[body as usize].get_or_insert(self.number);
            if *first_line != self.number {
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

        let Some(position) = self.next_token() else {
            self.error(first.end_column(), "expected position");
            return None;
        };
        let mut suffix = self.next_token();
        let longitude = if let Some(separator) = position.text.find(['°', ':']) {
            let degrees = self.sign_degrees(position, separator);
            let sign = self.sign(&mut suffix, position.end_column());
            degrees
                .zip(sign)
                .and_then(|((degree, minute), sign)| Longitude::from_sign(sign, degree, minute))
        } else {
            self.absolute_longitude(position)
        };

        let retrograde = suffix.is_some_and(is_retrograde);
        if retrograde {
            suffix = self.next_token();
        }
        if let Some(token) = suffix {
            self.trailing(token, "placement");
        }

        Some(Placement {
            body: body?,
            longitude: longitude?,
            retrograde,
        })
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

    fn sign_degrees(&mut self, token: Token<'_>, separator: usize) -> Option<(u8, u8)> {
        let degree_text = &token.text[..separator];
        let degree = self.angle_part(degree_text, token.column, "degree", 29)?;

        if let Some(minutes) = token.text[separator..].strip_prefix('°') {
            if minutes.is_empty() {
                return Some((degree, 0));
            }
            let minutes = minutes.strip_suffix(['\'', '′']).unwrap_or(minutes);
            let minute = self.angle_part(minutes, token.column + separator + 1, "minute", 59)?;
            Some((degree, minute))
        } else {
            let minutes = &token.text[separator + 1..];
            let minute = self.angle_part(minutes, token.column + separator + 1, "minute", 59)?;
            Some((degree, minute))
        }
    }

    fn angle_part(&mut self, digits: &str, column: usize, name: &str, max: u8) -> Option<u8> {
        if digits.len() > 2 || !ascii_digits(digits) {
            self.error(column, format!("invalid {name} '{digits}'"));
            return None;
        }
        let value: u8 = digits.parse().expect("one or two ASCII digits");
        if value > max {
            self.error(column, format!("{name} {digits} is out of range 0..={max}"));
            return None;
        }
        Some(value)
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
        assert_eq!(chart.placements.len(), 10);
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
        for (placement, (body, degrees, retrograde)) in chart.placements.iter().zip(expected) {
            assert_eq!(placement.body, body);
            assert_eq!(placement.longitude.degrees(), degrees);
            assert_eq!(placement.retrograde, retrograde);
        }
        let neptune = chart.placements[8].longitude;
        assert_eq!(
            (neptune.sign(), neptune.degree_in_sign(), neptune.minute()),
            (Sign::Pisces, 20, 5)
        );
    }

    #[test]
    fn parses_empty_chart() {
        assert_eq!(parse("natal"), Ok(Chart::default()));
        assert_eq!(parse("natal \"\""), Ok(Chart::default()));
    }

    #[test]
    fn preserves_title_and_handles_lexical_rules() {
        let chart = parse("\u{feff}%% before\r\n\tNaTaL\t\" é %%  title \t\"%% after\r\n\tpLuTo\t23°15′\tLEO\tr%% placement\r\nsun 143 R\r\n").unwrap();
        assert_eq!(chart.title.as_deref(), Some(" é %%  title \t"));
        assert_eq!(chart.placements[0].body, Body::Pluto);
        assert_eq!(chart.placements[0].longitude.degrees(), 143.25);
        assert_eq!(chart.placements[1].body, Body::Sun);
        assert_eq!(chart.placements[1].longitude.degrees(), 143.0);
        assert!(chart
            .placements
            .iter()
            .all(|placement| placement.retrograde));
    }

    #[test]
    fn accepts_each_position_form() {
        for position in [
            "23°15' Leo",
            "23°15′ Leo",
            "23°15 Leo",
            "23:15 Leo",
            "143.25",
        ] {
            let chart = parse(&format!("natal\nSun {position}")).unwrap();
            assert_eq!(chart.placements[0].longitude.degrees(), 143.25);
        }
        for position in ["23° Leo", "23:0 Leo", "23°0 Leo", "000143"] {
            let chart = parse(&format!("natal\nSun {position}")).unwrap();
            assert_eq!(chart.placements[0].longitude.degrees(), 143.0);
        }
        let chart = parse("natal\nSun 359.999999999999999999999999\nMoon 0").unwrap();
        assert_eq!(
            chart.placements[0].longitude.degrees(),
            360.0_f64.next_down()
        );
        assert_eq!(chart.placements[1].longitude.degrees(), 0.0);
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
        assert_errors("natal\nSun 23° ", &[(2, 8, "expected sign")]);
        assert_errors("natal\nSun 23°15′ %% note", &[(2, 11, "expected sign")]);
        assert_errors("natal\nSun 23° R", &[(2, 9, "expected sign")]);
        assert_errors("natal\nSun 23°15′ Leon", &[(2, 12, "unknown sign 'Leon'")]);
        assert_errors(
            "natal\nSun 143 Leo",
            &[(2, 9, "unexpected 'Leo' after placement")],
        );
        assert_errors(
            "natal\n\tSun 23°15′ Leo r foo bar",
            &[(2, 19, "unexpected 'foo' after placement")],
        );
    }

    #[test]
    fn reports_out_of_range_parts() {
        assert_errors(
            "natal\nSun 30°75′ Leo",
            &[(2, 5, "degree 30 is out of range 0..=29")],
        );
        assert_errors(
            "natal\nSun 23°75′ Leo",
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
            ("023°", 5, "invalid degree '023'"),
            ("°15", 5, "invalid degree ''"),
            ("23°015", 8, "invalid minute '015'"),
            ("23:15′", 8, "invalid minute '15′'"),
            ("23°′", 8, "invalid minute ''"),
            ("23:", 8, "invalid minute ''"),
            ("23°９", 8, "invalid minute '９'"),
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
            "natal\nSunn 34\nMoon 23°75′ Leo\nMercury 360",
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
            "\tSunn 30°75′ Leon r foo\nMoon 0",
            &[
                (1, 1, "expected header 'natal'"),
                (1, 2, "unknown body 'Sunn'"),
                (1, 7, "degree 30 is out of range 0..=29"),
                (1, 14, "unknown sign 'Leon'"),
                (1, 21, "unexpected 'foo' after placement"),
            ],
        );
    }
}
