use super::*;

fn label(v: &Longitude) -> String {
    format!(
        "{}°{:02}' {}",
        v.degree_in_sign(),
        v.minute(),
        v.sign().abbr()
    )
}

fn axis(a: Axis) -> &'static str {
    match a {
        Axis::Asc => "ASC",
        Axis::Mc => "MC",
    }
}

impl<'a> Site<'a> {
    fn token(&self, part: Part) -> Token<'a> {
        match part {
            Part::Id | Part::RightWheel | Part::SecondBody => self.last,
            Part::LeftWheel | Part::Value | Part::Position | Part::Operator => self.value,
            Part::Retrograde => self.retrograde,
            Part::Kind(i) => self.kinds[i],
            _ => self.first,
        }
    }

    fn message(&self, e: &BuildError) -> String {
        use ErrorKind::*;
        let a = self.first.text;
        let b = self.last.text;
        let op = self.value.text;
        match &e.kind {
            Duplicate { entity, first, .. } => {
                // Entity is non-exhaustive outside the library.
                #[allow(unreachable_patterns)]
                let what = match entity {
                    Entity::Wheel(id) => format!("chart '{id}'"),
                    Entity::Layer([a, b]) if a == b => format!("aspect layer for '{a}'"),
                    Entity::Layer([a, b]) => format!("aspect layer for '{a}' and '{b}'"),
                    Entity::Body(_) => format!("body '{a}'"),
                    Entity::House(n) => format!("house 'H{n}'"),
                    Entity::Axis(k) => format!("angle '{}'", axis(*k)),
                    Entity::Pair(_) => format!("aspect '{a}'–'{b}'"),
                    Entity::Kind(_) => return format!("duplicate aspect kind '{}'", self.token(e.part).text),
                    Entity::Setting(Key::Orb(k)) => format!("setting 'orb {}'", k.map_or_else(|| "all".into(), |k| k.angle().to_string())),
                    Entity::Setting(_) => format!("setting '{}'", a.to_ascii_lowercase()),
                    _ => return e.to_string(),
                };
                format!("duplicate {what} (first defined on line {})", first.0)
            }
            TooManyWheels => "at most four charts are allowed".into(),
            ImplicitWheelInGroup => "the short form is allowed only for a single chart".into(),
            WheelAfterLayer => "charts must precede aspect layers".into(),
            RepeatedWheel(id) => format!("aspect layer names chart '{id}' twice"),
            MissingAsc { id, .. } => format!("orient asc requires ASC or H1 in chart '{id}'"),
            UnknownTheme(t) => format!("unknown theme '{t}'; expected neoregul, iris, eclipse, classic, slate or ink"),
            InvalidAccent => "expected accent colour #RRGGBB".into(),
            MissingHouses(ns) => format!("missing houses {}", ns.iter().map(|n| format!("H{n}")).collect::<Vec<_>>().join(", ")),
            HouseOrder { house: n, previous: p } => format!("house 'H{n}' is declared after 'H{p}'; declare houses in order H1 to H6"),
            Coincident { houses: [n, p], positions: [v, u] } => format!("cusp of 'H{n}' ({}) coincides with 'H{p}' ({}); every house must span more than 0°", label(v), label(u)),
            ZodiacOrder { houses: [n, p], positions: [v, u] } => format!("cusp of 'H{n}' ({}) does not follow 'H{p}' ({}) in zodiac order", label(v), label(u)),
            OppositeBoundary => "cusp of 'H6' must precede the derived cusp of 'H7' in zodiac order".into(),
            RetrogradeForbidden(Entity::Axis(k)) => format!("{} cannot be retrograde", axis(*k)),
            RetrogradeForbidden(_) => "a house cusp cannot be retrograde".into(),
            ManualInAuto => "manual aspects are not allowed in mode auto".into(),
            Unplaced(_) => format!("aspect refers to '{}', which is not placed", self.token(e.part).text),
            SelfAspect(_) => format!("aspect of '{a}' with itself"),
            OutsideOrb { kind, separation_degrees, limit_degrees, .. } => format!("aspect '{a}' {op} '{b}' is {separation_degrees}° apart; expected {}° ± {limit_degrees}°", kind.angle()),
            _ => e.to_string(),
        }
    }
}

// Equal columns retain emission order: key reservation, syntax, header
// validation, missing delimiters, then deferred cross-record checks.
pub(super) fn merge(
    ds: &mut Vec<Diagnostic>,
    delayed: Vec<Diagnostic>,
    errors: Vec<BuildError>,
    sites: &BTreeMap<usize, Site>,
    asc_tokens: &[Origin],
) {
    use ErrorKind::*;
    let mut before = Vec::new();
    let mut after = Vec::new();
    for e in errors {
        match &e.kind {
            Incomplete | MissingWheel => continue,
            MissingAsc { declaration, .. } if asc_tokens.contains(declaration) => continue,
            _ => {}
        }
        let site = &sites[&e.origin.0];
        let d = Diagnostic::new(e.origin.0, site.token(e.part).column, site.message(&e));
        match e.kind {
            Duplicate {
                entity: Entity::Setting(Key::Unknown(_)),
                ..
            } => before.push(d),
            MissingHouses(_) | ManualInAuto | SelfAspect(_) | Unplaced(_) | OutsideOrb { .. } => {
                after.push(d)
            }
            _ => ds.push(d),
        }
    }
    before.append(ds);
    before.extend(delayed);
    before.extend(after);
    *ds = before
}
