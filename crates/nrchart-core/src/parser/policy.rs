use super::*;

pub(super) type OrientRef<'a> = (usize, Token<'a>, Option<Token<'a>>);

impl<'a> Line<'a, '_> {
    pub(super) fn finish(&mut self, context: &str) {
        if let Some(t) = self.next_token() {
            self.trailing(t, context);
        }
    }
    pub(super) fn argument(&mut self, key: Token<'a>) -> Token<'a> {
        self.next_token().unwrap_or(Token {
            text: "",
            column: key.end_column(),
        })
    }
    pub(super) fn unique(&mut self, t: Token<'_>, key: &str, what: &str, keys: &mut Keys) {
        if let Some(n) = keys.get(key) {
            self.error(
                t.column,
                format!("duplicate {what} '{key}' (first defined on line {n})"),
            );
        } else {
            keys.insert(key.into(), self.number);
        }
    }
    pub(super) fn quoted(&mut self, context: &str) -> Option<String> {
        self.skip_spaces();
        let quoted = self.rest.strip_prefix('"')?;
        let Some((text, rest)) = quoted.split_once('"') else {
            self.error(self.column, format!("unterminated {context}"));
            self.advance(self.rest.len());
            return None;
        };
        let column = self.column;
        self.advance(self.rest.len() - rest.len());
        if let Some((prefix, _)) = text.split_once('\r') {
            self.error(
                column + 1 + prefix.chars().count(),
                "line break in quoted text",
            );
            return None;
        }
        if !rest.is_empty() && !rest.starts_with([' ', '\t']) && !rest.starts_with("%%") {
            if let Some(t) = self.next_token() {
                self.trailing(t, context);
            }
        }
        Some(text.into())
    }
    pub(super) fn required_text(&mut self, key: Token<'a>) -> Option<String> {
        self.skip_spaces();
        if !self.rest.starts_with('"') {
            let t = self.argument(key);
            self.error(t.column, "expected quoted text");
            return None;
        }
        let text = self.quoted(key.text);
        self.finish(key.text);
        text
    }
    pub(super) fn check_name(&mut self, id: Token<'_>, name: &str) {
        if !id.text.eq_ignore_ascii_case(name) {
            self.error(id.column, format!("unknown chart '{}'", id.text));
        }
    }
    pub(super) fn id(&mut self, key: Token<'a>) -> Option<Token<'a>> {
        let t = self.argument(key);
        let name = t.text.to_ascii_lowercase();
        const RESERVED: &str = concat!(
            "settings end title theme canvas orient aries asc houses angles labels chart as mc ",
            "node mean true lilith osculating aspects mode manual auto off on kinds major all orb ",
            "neoregul iris eclipse classic slate ink r"
        );
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || RESERVED.split_whitespace().any(|s| s == name)
        {
            self.error(t.column, format!("invalid chart name '{}'", t.text));
            None
        } else {
            Some(t)
        }
    }
    pub(super) fn setting(
        &mut self,
        first: Token<'a>,
        s: &mut Settings,
        keys: &mut Keys,
        orient: &mut Option<OrientRef<'a>>,
    ) {
        let key = first.text.to_ascii_lowercase();
        if matches!(key.as_str(), "orb" | "kinds") {
            self.filter(first, &mut s.filter, keys);
            return;
        }
        self.unique(first, &key, "setting", keys);
        if key == "title" {
            s.title = self.required_text(first);
            return;
        }
        let t = self.argument(first);
        let v = t.text.to_ascii_lowercase();
        match key.as_str() {
            "theme" => match crate::theme::resolve(Some(t.text)) {
                Ok(_) => s.theme = Some(v),
                Err(message) => self.error(t.column, message),
            },
            "canvas" => {
                if ascii_digits(&v) && v.contains(|c| c != '0') {
                    s.canvas = Some(v.trim_start_matches('0').into());
                } else {
                    self.error(t.column, "canvas must be a positive integer");
                }
            }
            "orient" => {
                let msg = "expected 'orient aries' or 'orient asc [ID]'";
                match v.as_str() {
                    "asc" => {
                        self.skip_spaces();
                        let id = if self.rest.is_empty() || self.rest.starts_with("%%") {
                            None
                        } else {
                            let Some(id) = self.id(t) else { return };
                            Some(id)
                        };
                        *orient = Some((self.number, t, id));
                        s.orient = Some(Orientation::Asc(id.map(|i| i.text.to_ascii_uppercase())));
                    }
                    "aries" => {
                        s.orient = Some(Orientation::Aries);
                        if let Some(extra) = self.next_token() {
                            self.error(extra.column, msg);
                        }
                    }
                    _ => {
                        self.error(t.column, msg);
                        return;
                    }
                }
            }
            "houses" | "angles" | "asc-dsc" | "mc-ic" | "labels" => {
                let target = match key.as_str() {
                    "houses" => &mut s.houses,
                    "angles" => &mut s.angles,
                    "asc-dsc" => &mut s.asc_dsc,
                    "mc-ic" => &mut s.mc_ic,
                    _ => &mut s.labels,
                };
                match v.as_str() {
                    "on" => *target = Some(true),
                    "off" => *target = Some(false),
                    _ => self.error(t.column, "expected 'on' or 'off'"),
                }
            }
            _ => {
                self.error(first.column, format!("unknown setting '{}'", first.text));
                return;
            }
        }
        self.finish(&key);
    }

    pub(super) fn policy(&mut self, first: Token<'a>, layer: &mut Layer, keys: &mut Keys) {
        if first.text.eq_ignore_ascii_case("mode") {
            self.unique(first, "mode", "setting", keys);
            let t = self.argument(first);
            layer.mode = match t.text.to_ascii_lowercase().as_str() {
                "manual" => Some(Mode::Manual),
                "auto" => Some(Mode::Auto),
                "off" => Some(Mode::Off),
                _ => {
                    self.error(t.column, "expected 'manual', 'auto' or 'off'");
                    None
                }
            };
            self.finish("mode");
        } else {
            self.filter(first, &mut layer.filter, keys);
        }
    }
    fn filter(&mut self, first: Token<'a>, filter: &mut Filter, keys: &mut Keys) {
        let t = self.argument(first);
        if first.text.eq_ignore_ascii_case("orb") {
            let kind = if t.text.eq_ignore_ascii_case("all") {
                None
            } else {
                let Some(k) = self.kind(t) else { return };
                Some(k)
            };
            let target = kind.map_or_else(|| "all".to_owned(), |k| k.angle().to_string());
            self.unique(first, &format!("orb {target}"), "setting", keys);
            let v = self.argument(t);
            let (whole, frac) = v
                .text
                .split_once('.')
                .map_or((v.text, None), |(w, f)| (w, Some(f)));
            if !ascii_digits(whole)
                || frac.is_some_and(|f| !ascii_digits(f))
                || whole.parse::<u32>().map_or(true, |n| {
                    n > 15 || (n == 15 && frac.is_some_and(|f| f.contains(|c| c != '0')))
                })
            {
                self.error(v.column, "orb must be between 0 and 15 degrees inclusive");
            } else if let Some(k) = kind {
                filter.orbs.insert(k, v.text.into());
            } else {
                filter.all = Some(v.text.into());
            }
            self.finish("orb");
        } else {
            self.unique(first, "kinds", "setting", keys);
            let mut kinds = Vec::new();
            match t.text.to_ascii_lowercase().as_str() {
                "" => self.error(t.column, "expected 'major', 'all' or an aspect kind"),
                "all" => kinds.extend(AspectKind::ALL),
                "major" => kinds.extend(
                    AspectKind::ALL
                        .into_iter()
                        .filter(|k| !matches!(k, AspectKind::SemiSextile | AspectKind::Quincunx)),
                ),
                _ => {
                    let mut next = Some(t);
                    while let Some(t) = next {
                        if let Some(k) = self.kind(t) {
                            if kinds.contains(&k) {
                                self.error(t.column, format!("duplicate aspect kind '{}'", t.text));
                            } else {
                                kinds.push(k);
                            }
                        }
                        next = self.next_token();
                    }
                }
            }
            filter.kinds = Some(kinds);
            self.finish("kinds");
        }
    }
    fn kind(&mut self, t: Token<'_>) -> Option<AspectKind> {
        let kind = parse_kind(t.text);
        if kind.is_none() {
            self.error(t.column, format!("unknown aspect kind '{}'", t.text));
        }
        kind
    }
}

pub(super) fn parse_kind(text: &str) -> Option<AspectKind> {
    AspectKind::from_code(text).or_else(|| {
        AspectKind::ALL
            .into_iter()
            .find(|k| k.angle().to_string() == text)
    })
}
