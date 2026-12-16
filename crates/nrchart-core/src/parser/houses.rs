use super::{Angle, Line, Token};
use crate::{Diagnostic, Houses, Longitude};

#[derive(Default)]
pub(super) struct Declarations {
    lines: [Option<usize>; 6],
    last: Option<(usize, usize)>,
    cusps: [Option<(Longitude, Angle)>; 6],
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
        if n <= 6 {
            if let Some(first) = self.lines[n - 1] {
                line.error(
                    code.column,
                    format!("duplicate house 'H{n}' (first defined on line {first})"),
                );
            } else {
                self.lines[n - 1] = Some(line.number);
            }
        }
        let position = line.next_token();
        let (longitude, retrograde) = line.position(code, position);
        if let Some(r) = retrograde {
            line.error(r.column, "a house cusp cannot be retrograde");
        }
        if let Some(longitude) = longitude {
            if n <= 6
                && !line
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
        (value, exact): (Longitude, Angle),
    ) {
        if let Some(prev) = self.previous {
            if n < prev {
                line.error(column, format!("house 'H{n}' is declared after 'H{prev}'; declare houses in order H1 to H6"));
                return;
            }
            // Sort around the first valid cusp without summing floating-point gaps.
            let (_, origin) = self.cusps.iter().flatten().next().unwrap();
            let (prior, previous) = self.cusps[prev - 1].as_ref().unwrap();
            if !self.zodiac_error && !exact.follows(previous, origin) {
                let message = if &exact == previous {
                    format!("cusp of 'H{n}' ({}) coincides with 'H{prev}' ({}); every house must span more than 0°", label(value), label(*prior))
                } else if let Some((first, _)) =
                    self.cusps[0].as_ref().filter(|(_, angle)| *angle == exact)
                {
                    format!("cusp of 'H{n}' ({}) coincides with 'H1' ({}); every house must span more than 0°", label(value), label(*first))
                } else {
                    format!(
                        "cusp of 'H{n}' ({}) does not follow 'H{prev}' ({}) in zodiac order",
                        label(value),
                        label(*prior)
                    )
                };
                line.error(position, message);
                self.zodiac_error = true;
            } else if n == 6
                && !self.zodiac_error
                && self.cusps[0].is_some()
                && !origin.opposite().follows(&exact, origin)
            {
                line.error(
                    position,
                    "cusp of 'H6' must precede the derived cusp of 'H7' in zodiac order",
                );
                self.zodiac_error = true;
            }
        }
        self.previous = Some(n);
        self.cusps[n - 1] = Some((value, exact));
    }

    pub(super) fn finish(self, wheel: &mut crate::Wheel, diagnostics: &mut Vec<Diagnostic>) {
        let Some((line, column)) = self.last else {
            return;
        };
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

        if self.cusps.iter().any(Option::is_none) || self.zodiac_error {
            return;
        }
        let required = self.cusps.map(Option::unwrap);
        let cusps = std::array::from_fn(|i| {
            let value = required[i % 6].0;
            if i < 6 {
                value
            } else {
                value.opposite()
            }
        });
        wheel.asc.get_or_insert_with(|| crate::Point {
            longitude: cusps[0],
            exact: required[0].1.clone(),
            derived: true,
        });
        wheel.mc.get_or_insert_with(|| crate::Point {
            longitude: cusps[9],
            exact: required[3].1.opposite(),
            derived: true,
        });
        let exact = std::array::from_fn(|i| {
            if i < 6 {
                required[i].1.clone()
            } else {
                required[i - 6].1.opposite()
            }
        });
        wheel.houses = Some(Houses(cusps, exact));
    }
}
