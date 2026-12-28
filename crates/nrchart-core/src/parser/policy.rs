use super::*;

pub(super) fn switch(key: &str) -> Option<Switch> {
    Some(match key {
        "houses" => Switch::Houses,
        "angles" => Switch::Angles,
        "asc-dsc" => Switch::AscDsc,
        "mc-ic" => Switch::McIc,
        "labels" => Switch::Labels,
        "cusp-degrees" => Switch::CuspDegrees,
        "retrograde" => Switch::Retrograde,
        "degrees" => Switch::Degrees,
        _ => return None,
    })
}

impl<'a> Line<'a, '_> {
    pub(super) fn flag(&mut self, t: Token) -> Option<bool> {
        match t.text.to_ascii_lowercase().as_str() {
            "on" => Some(true),
            "off" => Some(false),
            _ => {
                self.error(t.column, "expected 'on' or 'off'");
                None
            }
        }
    }

    pub(super) fn setting(&mut self, site: &mut Site<'a>, key: &str, b: &mut ChartBuilder) {
        let first = site.first;
        let at = Origin(self.number);
        if key == "title" {
            if let Some(v) = self.required_text(first) {
                b.setting(Setting::Title(v), at);
            } else {
                b.incomplete_setting(Key::Title, at);
            }
            return;
        }
        if matches!(key, "orb" | "kinds") {
            if let Some(rule) = self.rule(site, key) {
                b.setting(Setting::Filter(rule), at);
            } else if key == "kinds" {
                b.incomplete_setting(Key::Kinds, at);
            }
            return;
        }
        let t = self.argument(first);
        site.value = t;
        let setting = match key {
            "theme" => Setting::Theme(t.text.into()),
            "canvas" => Setting::Canvas(t.text.into()),
            "density" => match t.text.to_ascii_lowercase().as_str() {
                "dense" => Setting::Density(crate::Density::Dense),
                "compact" => Setting::Density(crate::Density::Compact),
                _ => {
                    self.error(t.column, "expected 'dense' or 'compact'");
                    b.incomplete_setting(Key::Density, at);
                    return;
                }
            },
            "legend" => {
                let Some(v) = self.flag(t) else {
                    b.incomplete_setting(Key::Legend, at);
                    self.finish(key);
                    return;
                };
                Setting::Legend(v)
            }
            "aspect-numbers" => {
                let Some(v) = self.flag(t) else {
                    b.incomplete_setting(Key::AspectNumbers, at);
                    self.finish(key);
                    return;
                };
                Setting::AspectNumbers(v)
            }
            "orient" => {
                let msg = "expected 'orient aries' or 'orient asc [ID]'";
                match t.text.to_ascii_lowercase().as_str() {
                    "asc" => {
                        let id = self.next_token();
                        if let Some(id) = id {
                            site.last = id;
                            if validate_id(id.text).is_err() {
                                b.setting(Setting::Orient(Facing::Asc(Some(id.text.into()))), at);
                                return;
                            }
                        }
                        Setting::Orient(Facing::Asc(id.map(|t| t.text.to_owned())))
                    }
                    "aries" => {
                        if let Some(extra) = self.next_token() {
                            self.error(extra.column, msg)
                        }
                        Setting::Orient(Facing::Aries)
                    }
                    _ => {
                        self.error(t.column, msg);
                        b.incomplete_setting(Key::Orient, at);
                        return;
                    }
                }
            }
            _ => {
                let Some(k) = switch(key) else {
                    b.incomplete_setting(Key::Unknown(key.into()), at);
                    self.error(first.column, format!("unknown setting '{}'", first.text));
                    return;
                };
                let Some(v) = self.flag(t) else {
                    b.incomplete_setting(Key::Display(k), at);
                    self.finish(key);
                    return;
                };
                Setting::Display(k, v)
            }
        };
        b.setting(setting, at);
        self.finish(key)
    }

    pub(super) fn layer_item(
        &mut self,
        site: &mut Site<'a>,
        key: &str,
        l: &mut LayerBuilder,
        manual: &mut Vec<usize>,
    ) {
        let at = Origin(self.number);
        match key {
            "mode" => {
                let t = self.argument(site.first);
                let mode = match t.text.to_ascii_lowercase().as_str() {
                    "manual" => Some(Mode::Manual),
                    "auto" => Some(Mode::Auto),
                    "off" => Some(Mode::Off),
                    _ => {
                        self.error(t.column, "expected 'manual', 'auto' or 'off'");
                        None
                    }
                };
                if let Some(mode) = mode {
                    l.policy(Policy::Mode(mode), at);
                } else {
                    l.incomplete_setting(Key::Mode, at);
                }
                self.finish(key)
            }
            "kinds" | "orb" => {
                if let Some(rule) = self.rule(site, key) {
                    l.policy(Policy::Filter(rule), at);
                } else if key == "kinds" {
                    l.incomplete_setting(Key::Kinds, at);
                }
            }
            _ => self.aspect(site, l, manual),
        }
    }

    fn rule(&mut self, site: &mut Site<'a>, key: &str) -> Option<Rule> {
        let t = self.argument(site.first);
        site.value = t;
        let rule = if key == "orb" {
            let k = if t.text.eq_ignore_ascii_case("all") {
                None
            } else {
                Some(self.kind(t)?)
            };
            site.value = self.argument(t);
            Rule::Orb(k, site.value.text.into())
        } else {
            Rule::Kinds(match t.text.to_ascii_lowercase().as_str() {
                "" => {
                    self.error(t.column, "expected 'major', 'all' or an aspect kind");
                    return None;
                }
                "major" => Kinds::Major,
                "all" => Kinds::All,
                _ => {
                    let mut next = Some(t);
                    let mut kinds = Vec::new();
                    while let Some(t) = next {
                        if let Some(k) = self.kind(t) {
                            site.kinds.push(t);
                            kinds.push(k)
                        }
                        next = self.next_token();
                    }
                    if kinds.is_empty() {
                        return None;
                    }
                    Kinds::List(kinds)
                }
            })
        };
        self.finish(key);
        Some(rule)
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
