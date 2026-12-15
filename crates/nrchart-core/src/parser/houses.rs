use super::{Line, Token};
use crate::{Diagnostic, Houses, Longitude};

#[derive(Default)]
pub(super) struct Declarations {
    lines: [Option<usize>; 12],
    last: Option<(usize, usize)>,
    cusps: [Option<Longitude>; 12],
    previous: Option<usize>,
    zodiac_error: bool,
}

fn label(value: Longitude) -> String {
    format!(
        "{}°{:02}' {}",
        value.degree_in_sign(),
        value.minute(),
        value.sign().abbr()
    )
}

impl Declarations {
    pub(super) fn parse_line<'a>(&mut self, line: &mut Line<'a, '_>, code: Token<'a>) -> bool {
        let Some(digits) = code.text.strip_prefix(['H', 'h']) else {
            return false;
        };
        let Ok(n @ 1..=12) = digits.parse::<usize>() else {
            return false;
        };
        if digits.starts_with(['0', '+']) {
            return false;
        }
        self.last = Some((line.number, code.column));
        if let Some(first) = self.lines[n - 1] {
            line.error(
                code.column,
                format!("duplicate house 'H{n}' (first defined on line {first})"),
            );
        } else {
            self.lines[n - 1] = Some(line.number);
        }
        let position = line.next_token();
        if let Some((longitude, retrograde)) = line.position(code, position) {
            if let Some(r) = retrograde {
                line.error(r.column, "a house cusp cannot be retrograde");
            }
            if !line
                .diagnostics
                .last()
                .is_some_and(|d| d.line == line.number)
            {
                self.record(line, n, code.column, position.unwrap().column, longitude);
            }
        }
        true
    }

    fn record(
        &mut self,
        line: &mut Line<'_, '_>,
        n: usize,
        column: usize,
        position: usize,
        value: Longitude,
    ) {
        if let Some(prev) = self.previous {
            if n < prev {
                line.error(column, format!("house 'H{n}' is declared after 'H{prev}'; declare houses in order H1 to H12"));
                return;
            }
            // Sort around the first valid cusp without summing floating-point gaps.
            let origin = self.cusps.iter().flatten().next().unwrap().degrees();
            let key = |x: Longitude| (x.degrees() < origin, x.degrees());
            let prior = self.cusps[prev - 1].unwrap();
            if !self.zodiac_error && key(value) <= key(prior) {
                let message = if let Some(first) =
                    self.cusps[0].filter(|first| first.degrees() == value.degrees())
                {
                    format!("cusp of 'H{n}' ({}) coincides with 'H1' ({}); every house must span more than 0°", label(value), label(first))
                } else {
                    format!(
                        "cusp of 'H{n}' ({}) does not follow 'H{prev}' ({}) in zodiac order",
                        label(value),
                        label(prior)
                    )
                };
                line.error(position, message);
                self.zodiac_error = true;
            }
        }
        self.previous = Some(n);
        self.cusps[n - 1] = Some(value);
    }

    pub(super) fn finish(self, diagnostics: &mut Vec<Diagnostic>) -> Option<Houses> {
        let (line, column) = self.last?;
        let missing: Vec<_> = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.is_none())
            .map(|(i, _)| format!("H{}", i + 1))
            .collect();
        if !missing.is_empty() {
            diagnostics.push(Diagnostic::new(
                line,
                column,
                format!("missing houses {}", missing.join(", ")),
            ));
        }
        if self.cusps.iter().all(Option::is_some) && !self.zodiac_error {
            Some(Houses(self.cusps.map(Option::unwrap)))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{parse, render, Diagnostic};

    const SET: &str = "h1 0 Sag\nH2 240.00000000000003\nH3 300\nH4 330\nH5 0\nH6 0.000000000000001\nH7 60\nH8 95.1667\nH9 120\nH10 0:30:0.5 Vir\nH11 180\nH12 239.99999999999997\n";

    #[test]
    fn mixed_lines_wrap_and_tiny_gaps() {
        let plain = "natal\nSUN 0\nSUN -SQR- MAR\nMAR 90\n";
        let source = format!(
            "natal\n{}MAR 90\n",
            SET.replace("H3", "SUN 0\nSUN -SQR- MAR\nH3")
        );
        assert!(parse(plain).unwrap().wheels[0].houses.is_none());
        assert_eq!(render(&source).unwrap(), render(plain).unwrap());
        let chart = parse(&source).unwrap();
        let houses = chart.wheels[0].houses.as_ref().unwrap();
        assert_eq!(houses.cusp(0), None);
        assert_eq!(houses.cusp(13), None);
        assert_eq!(houses.cusp(1).unwrap().degrees(), 240.0);
        assert_eq!(houses.cusp(8).unwrap().degrees(), 95.1667);
        assert_eq!(houses.cusp(10).unwrap().degrees(), 150.5 + 0.5 / 3600.0);
        assert!(houses.cusp(12).unwrap().degrees() < 240.0);
    }

    #[test]
    fn position_errors_match_bodies_and_skip_order_checks() {
        for bad in [
            "",
            " 12:60 Tau",
            " 360",
            " x",
            " 3 Nope",
            " 3:2",
            " 1.5:3 Ari",
            " 1 Ari extra",
        ] {
            let body = parse(&format!("natal\n  SUN{bad}")).unwrap_err();
            let source = format!(
                "natal\n{}",
                SET.replace("H10 0:30:0.5 Vir", &format!("  H10{bad}"))
            );
            let expected: Vec<_> = body
                .into_iter()
                .map(|d| Diagnostic::new(11, d.column, d.message))
                .collect();
            assert_eq!(parse(&source).unwrap_err(), expected);
        }
    }

    #[test]
    fn only_first_zodiac_violation_is_reported() {
        let source = format!(
            "natal\n{}",
            SET.replace("H5 0", "  H5   330")
                .replace("H8 95.1667", "H8 20")
        );
        assert_eq!(
            parse(&source).unwrap_err(),
            [Diagnostic::new(
                6,
                8,
                "cusp of 'H5' (0°00' Pis) does not follow 'H4' (0°00' Pis) in zodiac order"
            )]
        );
    }

    #[test]
    fn invalid_line_does_not_set_declaration_order() {
        let source = format!("natal\nH12 1 r\n{}", SET.split("H12").next().unwrap());
        assert_eq!(
            parse(&source).unwrap_err(),
            [Diagnostic::new(2, 7, "a house cusp cannot be retrograde")]
        );
    }

    #[test]
    fn missing_and_duplicate_use_declaration_locations() {
        let source = format!("natal\n{}  h1 250\nSUN 0", SET.replace("H3 300\n", ""));
        assert_eq!(
            parse(&source).unwrap_err(),
            [
                Diagnostic::new(13, 3, "duplicate house 'H1' (first defined on line 2)"),
                Diagnostic::new(13, 3, "missing houses H3"),
            ]
        );
    }

    #[test]
    fn misplaced_declaration_skips_zodiac_check() {
        let source = format!(
            "natal\n{}",
            SET.replace("H3 300\nH4 330", "H4 330\n H3 300")
        );
        assert_eq!(
            parse(&source).unwrap_err(),
            [Diagnostic::new(
                5,
                2,
                "house 'H3' is declared after 'H4'; declare houses in order H1 to H12"
            ),]
        );
    }

    #[test]
    fn cusp_on_first_longitude_names_h1() {
        for (old, n, column) in [("H7 60", 7, 4), ("H12 239.99999999999997", 12, 5)] {
            let source = format!("natal\n{}", SET.replace(old, &format!("H{n} 240")));
            assert_eq!(parse(&source).unwrap_err(), [Diagnostic::new(n+1, column,
                format!("cusp of 'H{n}' (0°00' Sag) coincides with 'H1' (0°00' Sag); every house must span more than 0°"))]);
        }
    }

    #[test]
    fn cusp_minutes_follow_source_digits_like_body_minutes() {
        for position in ["143.249999999999999999999", "23:14.999999999999999999 Leo"] {
            let houses = SET.replace("H9 120", &format!("H9 {position}"));
            let chart = parse(&format!("natal\nSUN {position}\n{houses}")).unwrap();
            let wheel = &chart.wheels[0];
            let cusp = wheel.houses.as_ref().unwrap().cusp(9).unwrap();
            assert_eq!(cusp, wheel.placements[0].longitude);
            assert_eq!(cusp.minute(), 14);
            let invalid = houses.replace("H10 0:30:0.5 Vir", "H10 140");
            assert_eq!(
                parse(&format!("natal\n{invalid}")).unwrap_err(),
                [Diagnostic::new(
                    11,
                    5,
                    "cusp of 'H10' (20°00' Leo) does not follow 'H9' (23°14' Leo) in zodiac order"
                )]
            );
        }
    }
}
