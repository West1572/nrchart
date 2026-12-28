use super::*;

/// Drawing-wide setting.
#[derive(Debug, Clone, PartialEq)]
pub enum Setting {
    /// Drawing title.
    Title(String),
    /// Palette name.
    Theme(String),
    /// Positive integer side length.
    Canvas(String),
    /// Reference direction.
    Orient(Facing),
    /// Ring density.
    Density(Density),
    /// Legend visibility.
    Legend(bool),
    /// Chart numbers at aspect endpoints.
    AspectNumbers(bool),
    /// Global visibility.
    Display(Switch, bool),
    /// Global aspect policy.
    Filter(Rule),
}

/// Direction at the left of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub enum Facing {
    /// Start of Aries.
    Aries,
    /// Ascendant of the named wheel, or the first wheel.
    Asc(Option<String>),
}

/// Visibility override.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Copy, Eq, Ord, PartialOrd)]
pub enum Switch {
    /// House grid.
    Houses,
    /// Both axes.
    Angles,
    /// Ascendant axis.
    AscDsc,
    /// Midheaven axis.
    McIc,
    /// Position labels.
    Labels,
    /// Cusp degree superscripts.
    CuspDegrees,
    /// Retrograde markers.
    Retrograde,
    /// Planet degree and minute labels.
    Degrees,
}

/// Wheel-specific setting.
#[derive(Debug, Clone, PartialEq)]
pub enum WheelSetting {
    /// Ring colour in #RRGGBB form.
    Accent(String),
    /// Legend text.
    Label(String),
    /// External identifier.
    Reference(String),
    /// House system metadata.
    HouseSystem(String),
    /// Lunar node convention.
    Node(Node),
    /// Lilith convention.
    Lilith(Lilith),
    /// Stable ring number, 1 through 4.
    Number(u8),
    /// Wheel visibility.
    Display(Switch, bool),
}

/// Node convention.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum Node {
    /// Mean node.
    Mean,
    /// True node.
    True,
}

/// Lilith convention.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum Lilith {
    /// Mean position.
    Mean,
    /// Osculating position.
    Osculating,
}

/// Explicit axis point.
#[derive(Debug, Clone, PartialEq, Copy, Eq)]
pub enum Axis {
    /// Ascendant.
    Asc,
    /// Midheaven.
    Mc,
}

/// Layer policy.
#[derive(Debug, Clone, PartialEq)]
pub enum Policy {
    /// Aspect generation mode.
    Mode(Mode),
    /// Local aspect policy.
    Filter(Rule),
}

/// Selection or tolerance override.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Allowed aspect kinds.
    Kinds(Kinds),
    /// Exact decimal degrees for one kind or all kinds.
    Orb(Option<AspectKind>, String),
}

/// Aspect selection.
#[derive(Debug, Clone, PartialEq)]
pub enum Kinds {
    /// The five major kinds.
    Major,
    /// All seven kinds.
    All,
    /// Explicit non-empty selection.
    List(Vec<AspectKind>),
}

impl Scope {
    fn rule(&mut self, filter: &mut Filter, rule: Rule, at: Origin) {
        match rule {
            Rule::Orb(k, v) => {
                self.key(Key::Orb(k), at);
                if validation::validate_orb_value(&v).is_err() {
                    self.error(at, Part::Value, ErrorKind::InvalidOrb(k))
                } else if let Some(k) = k {
                    filter.orbs.insert(k, v);
                } else {
                    filter.all = Some(v)
                }
            }
            Rule::Kinds(selection) => {
                self.key(Key::Kinds, at);
                let kinds = match selection {
                    Kinds::All => AspectKind::ALL.to_vec(),
                    Kinds::Major => AspectKind::ALL
                        .into_iter()
                        .filter(|k| !matches!(k, AspectKind::SemiSextile | AspectKind::Quincunx))
                        .collect(),
                    Kinds::List(list) => {
                        if list.is_empty() {
                            self.error(at, Part::Value, ErrorKind::EmptyKinds)
                        }
                        let mut seen = BTreeMap::new();
                        let mut kinds = Vec::new();
                        for (i, k) in list.into_iter().enumerate() {
                            if let Some(&j) = seen.get(&k) {
                                self.error(
                                    at,
                                    Part::Kind(i),
                                    ErrorKind::Duplicate {
                                        entity: Entity::Kind(k),
                                        first: at,
                                        first_part: Part::Kind(j),
                                    },
                                )
                            } else {
                                seen.insert(k, i);
                                kinds.push(k)
                            }
                        }
                        kinds
                    }
                };
                filter.kinds = Some(kinds)
            }
        }
    }
}

impl ChartBuilder {
    /// Add a global directive. Repeated keys are reported at build time.
    pub fn setting(&mut self, setting: Setting, at: Origin) -> &mut Self {
        let s = &mut self.settings;
        let scope = &mut self.scope;
        match setting {
            Setting::Filter(r) => scope.rule(&mut s.filter, r, at),
            Setting::Title(t) => {
                scope.key(Key::Title, at);
                s.title = Some(t)
            }
            Setting::Theme(t) => {
                scope.key(Key::Theme, at);
                if crate::theme::resolve(Some(&t)).is_ok() {
                    s.theme = Some(t.to_ascii_lowercase())
                } else {
                    scope.error(at, Part::Value, ErrorKind::UnknownTheme(t))
                }
            }
            Setting::Canvas(v) => {
                scope.key(Key::Canvas, at);
                if validation::validate_canvas(&v).is_ok() {
                    s.canvas = Some(v.trim_start_matches('0').into())
                } else {
                    scope.error(at, Part::Value, ErrorKind::InvalidCanvas)
                }
            }
            Setting::Density(d) => {
                scope.key(Key::Density, at);
                s.density = Some(d)
            }
            Setting::Legend(v) => {
                scope.key(Key::Legend, at);
                s.legend = Some(v)
            }
            Setting::AspectNumbers(v) => {
                scope.key(Key::AspectNumbers, at);
                s.aspect_numbers = Some(v)
            }
            Setting::Orient(f) => {
                let first = !scope.keys.contains_key(&Key::Orient);
                scope.key(Key::Orient, at);
                match f {
                    Facing::Aries => {
                        if first {
                            s.orient = Some(Orientation::Aries)
                        }
                    }
                    Facing::Asc(id) => {
                        if let Some(e) = id.as_deref().and_then(|id| validate_id(id).err()) {
                            scope.error(at, Part::Id, e)
                        } else {
                            self.orient.push((at, id, first))
                        }
                    }
                }
            }
            Setting::Display(k, v) => {
                scope.key(Key::Display(k), at);
                *match k {
                    Switch::Houses => &mut s.houses,
                    Switch::Angles => &mut s.angles,
                    Switch::AscDsc => &mut s.asc_dsc,
                    Switch::McIc => &mut s.mc_ic,
                    Switch::Labels => &mut s.labels,
                    Switch::CuspDegrees => &mut s.cusp_degrees,
                    Switch::Retrograde => &mut s.retrograde,
                    Switch::Degrees => &mut s.degrees,
                } = Some(v)
            }
        }
        self
    }
}

impl WheelBuilder {
    /// Add metadata or a visibility override.
    pub fn setting(&mut self, setting: WheelSetting, at: Origin) -> &mut Self {
        let w = &mut self.wheel;
        let key = match setting {
            WheelSetting::Accent(v) => {
                if validation::accent(&v) {
                    w.accent = Some(v)
                } else {
                    self.scope.error(at, Part::Value, ErrorKind::InvalidAccent)
                }
                Key::Accent
            }
            WheelSetting::Label(v) => {
                w.label = Some(v);
                Key::Label
            }
            WheelSetting::Reference(v) => {
                w.reference = Some(v);
                Key::Reference
            }
            WheelSetting::HouseSystem(v) => {
                w.labels.house_system = Some(v);
                Key::HouseSystem
            }
            WheelSetting::Node(v) => {
                w.labels.node = Some(
                    match v {
                        Node::True => "true",
                        Node::Mean => "mean",
                    }
                    .into(),
                );
                Key::Node
            }
            WheelSetting::Lilith(v) => {
                w.labels.lilith = Some(
                    match v {
                        Lilith::Osculating => "osculating",
                        Lilith::Mean => "mean",
                    }
                    .into(),
                );
                Key::Lilith
            }
            WheelSetting::Number(n) => {
                if (1..=4).contains(&n) {
                    w.number = Some(n);
                    self.number_origin = Some(at);
                } else {
                    self.scope
                        .error(at, Part::Value, ErrorKind::InvalidNumber(n));
                }
                Key::Number
            }
            WheelSetting::Display(k, v) => {
                let s = &mut w.display;
                *match k {
                    Switch::Houses => &mut s.houses,
                    Switch::Angles => &mut s.angles,
                    Switch::AscDsc => &mut s.asc_dsc,
                    Switch::McIc => &mut s.mc_ic,
                    Switch::Labels => &mut s.labels,
                    Switch::CuspDegrees => &mut s.cusp_degrees,
                    Switch::Retrograde => &mut s.retrograde,
                    Switch::Degrees => &mut s.degrees,
                } = Some(v);
                Key::Display(k)
            }
        };
        self.scope.key(key, at);
        self
    }
}

impl LayerBuilder {
    /// Set a policy for every comparison in this layer, including earlier declarations.
    pub fn policy(&mut self, policy: Policy, at: Origin) -> &mut Self {
        match policy {
            Policy::Mode(m) => {
                self.scope.key(Key::Mode, at);
                self.layer.mode = Some(m)
            }
            Policy::Filter(r) => self.scope.rule(&mut self.layer.filter, r, at),
        }
        self
    }
}
