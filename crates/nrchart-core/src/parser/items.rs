use super::*;

impl<'a> Line<'a, '_> {
    pub(super) fn item(
        &mut self,
        site: &mut Site<'a>,
        key: &str,
        w: &mut WheelBuilder,
        name: &str,
        missing_header: bool,
    ) {
        let first = site.first;
        let at = Origin(self.number);
        if let Some(k) = policy::switch(key) {
            let t = self.argument(first);
            if let Some(v) = self.flag(t) {
                w.setting(WheelSetting::Display(k, v), at);
            } else {
                w.incomplete_setting(Key::Display(k), at);
            }
            self.finish(key);
            return;
        }
        match key {
            "label" | "ref" | "house-system" => {
                let (key, make): (Key, fn(String) -> WheelSetting) = match key {
                    "label" => (Key::Label, WheelSetting::Label),
                    "ref" => (Key::Reference, WheelSetting::Reference),
                    _ => (Key::HouseSystem, WheelSetting::HouseSystem),
                };
                if let Some(text) = self.required_text(first) {
                    w.setting(make(text), at);
                } else {
                    w.incomplete_setting(key, at);
                }
                return;
            }
            "accent" => {
                site.value = self.argument(first);
                w.setting(WheelSetting::Accent(site.value.text.into()), at);
                self.finish(key);
                return;
            }
            "number" => {
                let t = self.argument(first);
                site.value = t;
                let number = t.text.parse::<u8>().ok().filter(|n| (1..=4).contains(n));
                if let Some(n) = number {
                    w.setting(WheelSetting::Number(n), at);
                } else {
                    self.error(t.column, "chart number must be between 1 and 4");
                    w.incomplete_setting(Key::Number, at);
                }
                self.finish(key);
                return;
            }
            _ => {}
        }
        self.skip_spaces();
        let rest = self.rest;
        let pos = self.next_token();
        let house = key
            .strip_prefix('h')
            .filter(|v| !v.starts_with(['0', '+']))
            .and_then(|v| v.parse::<u8>().ok())
            .filter(|n| (1..=12).contains(n));
        if let Some(op) = pos {
            if op.text.starts_with('-') && op.text.ends_with('-') && op.text.len() > 2 {
                self.error(
                    op.column,
                    format!("move this aspect into 'aspects {name} … end'"),
                );
                return;
            }
            if house.is_none()
                && !matches!(key, "asc" | "mc" | "node")
                && malformed_operator(op.text, self.rest)
            {
                self.malformed(op);
                return;
            }
        }
        if key == "node"
            || (key == "lilith"
                && !rest.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.'))
        {
            let t = pos.unwrap_or(Token {
                text: "",
                column: first.end_column(),
            });
            match (key, t.text.to_ascii_lowercase().as_str()) {
                ("node", "mean") => {
                    w.setting(WheelSetting::Node(Node::Mean), at);
                }
                ("node", "true") => {
                    w.setting(WheelSetting::Node(Node::True), at);
                }
                ("node", _) => {
                    self.error(t.column, "expected 'mean' or 'true'");
                    w.incomplete_setting(Key::Node, at);
                }
                (_, "mean") => {
                    w.setting(WheelSetting::Lilith(Lilith::Mean), at);
                }
                (_, "osculating") => {
                    w.setting(WheelSetting::Lilith(Lilith::Osculating), at);
                }
                _ => {
                    self.error(t.column, "expected 'mean' or 'osculating'");
                    w.incomplete_setting(Key::Lilith, at);
                }
            }
            self.finish(key);
            return;
        }
        let before = self.diagnostics.len();
        let target = match key {
            "asc" => Some(Target::Axis(Axis::Asc)),
            "mc" => Some(Target::Axis(Axis::Mc)),
            _ => {
                if let Some(n) = house {
                    Some(Target::House(n))
                } else {
                    self.body(first).map(Target::Body)
                }
            }
        };
        site.value = pos.unwrap_or_default();
        let (value, r) = self.position(first, pos);
        site.retrograde = r.unwrap_or_default();
        let Some(target) = target else { return };
        let value = value.filter(|_| {
            self.diagnostics.len() == before
                && !(missing_header && matches!(target, Target::House(_)))
        });
        match (target, value, r.is_some()) {
            (Target::Body(body), Some(v), retro) => {
                w.place(body, v, retro, at);
            }
            (Target::House(n), Some(v), false) => {
                w.cusp(n, v, at);
            }
            (Target::Axis(k), Some(v), false) => {
                w.axis(k, v, at);
            }
            _ => {
                w.incomplete(target, r.is_some(), at);
            }
        }
    }

    fn body(&mut self, t: Token) -> Option<Body> {
        let body = Body::from_name(t.text);
        if body.is_none() {
            self.error(t.column, format!("unknown body '{}'", t.text))
        }
        body
    }

    pub(super) fn malformed(&mut self, op: Token<'_>) {
        self.error(
            op.column,
            format!("malformed aspect '{}'; write it as -90-", op.text),
        );
    }

    pub(super) fn aspect(
        &mut self,
        site: &mut Site<'a>,
        layer: &mut LayerBuilder,
        manual: &mut Vec<usize>,
    ) {
        let first = site.first;
        let before = self.diagnostics.len();
        let operator = self.argument(first);
        let Some(value) = operator
            .text
            .strip_prefix('-')
            .and_then(|v| v.strip_suffix('-'))
            .filter(|v| !v.is_empty())
        else {
            self.malformed(operator);
            return;
        };
        site.value = operator;
        let from = self.body(first);
        let kind = policy::parse_kind(value);
        if kind.is_none() {
            self.error(
                operator.column,
                if ascii_digits(value) {
                    format!("unknown aspect angle {value}")
                } else {
                    format!("unknown aspect '{}'", operator.text)
                },
            );
        }
        let to = if let Some(last) = self.next_token() {
            site.last = last;
            self.body(last)
        } else {
            self.error(operator.end_column(), "expected body");
            None
        };
        self.finish("aspect");

        let at = Origin(self.number);
        if let (Some(a), Some(k), Some(b), true) =
            (from, kind, to, before == self.diagnostics.len())
        {
            layer.aspect(a, k, b, at);
            manual.push(self.number)
        } else {
            layer.incomplete_aspect(from, kind, to, at);
        }
    }

    fn position(
        &mut self,
        first: Token<'a>,
        position: Option<Token<'a>>,
    ) -> (Option<Longitude>, Option<Token<'a>>) {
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
            let mut parts = position.text.splitn(3, ':');
            let result = Longitude::in_sign(
                sign.unwrap_or(Sign::Aries),
                parts.next().unwrap_or_default(),
                parts.next(),
                parts.next(),
            );
            self.numeric(position, result).filter(|_| sign.is_some())
        } else {
            self.numeric(position, Longitude::decimal(position.text))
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

    fn numeric(&mut self, t: Token, result: Result<Longitude, PositionError>) -> Option<Longitude> {
        let err = match result {
            Ok(v) => return Some(v),
            Err(e) => e,
        };
        let (i, name, limit) = match err.component {
            Component::Absolute => (0, "position", 360),
            Component::Degree => (0, "degree", 30),
            Component::Minute => (1, "minute", 60),
            Component::Second => (2, "second", 60),
        };
        let mut parts = t.text.splitn(3, ':');
        let col = t.column
            + parts
                .by_ref()
                .take(i)
                .map(|p| p.chars().count() + 1)
                .sum::<usize>();
        let part = parts.next().unwrap_or_default();
        let message = match err.reason {
            PositionProblem::FractionBeforeLast => {
                "only the last component may have a fraction".into()
            }
            PositionProblem::OutOfRange if err.component == Component::Absolute => {
                format!("longitude {part} is out of range [0, 360)")
            }
            PositionProblem::OutOfRange => {
                let range = if part.contains('.') {
                    format!("[0, {limit})")
                } else {
                    format!("0..={}", limit - 1)
                };
                let hint = if i == 0 && !t.text.contains(':') {
                    "; omit the sign for an absolute longitude"
                } else {
                    ""
                };
                format!("{name} {part} is out of range {range}{hint}")
            }
            _ => format!("invalid {name} '{part}'"),
        };
        self.error(col, message);
        None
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

fn is_retrograde(token: Token<'_>) -> bool {
    token.text.eq_ignore_ascii_case("r")
}
