//! Resolve immutable declarations before layout.
use crate::{exact::Angle, Aspect, AspectKind, Body, BodyRef, Chart, Filter, Layer, Mode, Wheel};

pub(crate) struct Orb {
    limit: Angle,
    display: String,
}

impl Orb {
    pub(crate) fn new(kind: AspectKind, global: &Filter, local: &Filter) -> Self {
        let display = match local.orb(kind).or_else(|| global.orb(kind)) {
            Some(raw) => {
                let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
                let whole = whole.trim_start_matches('0');
                let whole = if whole.is_empty() { "0" } else { whole };
                match fraction.trim_end_matches('0') {
                    "" => whole.to_owned(),
                    digits => format!("{whole}.{digits}"),
                }
            }
            None => kind.orb().to_string(),
        };
        Self {
            limit: Angle::new(&display, 0),
            display,
        }
    }
}

fn allowed(kind: AspectKind, global: &Filter, local: &Filter) -> bool {
    local
        .kinds
        .as_ref()
        .or(global.kinds.as_ref())
        .is_none_or(|kinds| kinds.contains(&kind))
}

pub(crate) fn validate_orb(
    a: &Angle,
    b: &Angle,
    kind: AspectKind,
    orb: &Orb,
) -> Result<(), String> {
    let separation = a.separation(b);
    if separation.difference(&Angle::new("0", kind.angle().into())) > orb.limit {
        let limit = &orb.display;
        return Err(format!(
            "is {}° apart; expected {}° ± {limit}°",
            separation.rounded_degrees(),
            kind.angle()
        ));
    }
    Ok(())
}

pub(crate) fn resolve(chart: &Chart) -> Vec<Aspect> {
    let global = &chart.settings.filter;
    let mut result = Vec::new();
    // Reserve IDs for all declarations, including hidden and filtered lines.
    let mut next_id = 0;
    for layer in &chart.layers {
        next_id += layer.lines.len();
        if matches!(layer.mode, None | Some(Mode::Manual)) {
            result.extend(
                layer
                    .lines
                    .iter()
                    .filter(|a| allowed(a.kind, global, &layer.filter))
                    .cloned(),
            );
        }
    }
    for layer in &chart.layers {
        if layer.mode == Some(Mode::Auto) {
            search(
                layer.wheels.map(|i| &chart.wheels[i]),
                layer,
                global,
                &mut result,
                &mut next_id,
            );
        }
    }
    result
}

fn search(
    [left, right]: [&Wheel; 2],
    layer: &Layer,
    global: &Filter,
    result: &mut Vec<Aspect>,
    next_id: &mut usize,
) {
    let [first, second] = layer.wheels;
    let rules: Vec<_> = AspectKind::ALL
        .into_iter()
        .filter(|&kind| allowed(kind, global, &layer.filter))
        .map(|kind| {
            (
                kind,
                Angle::new("0", kind.angle().into()),
                Orb::new(kind, global, &layer.filter).limit,
            )
        })
        .collect();
    for (i, from) in Body::ALL.into_iter().enumerate() {
        let Some(a) = &left.positions[from as usize] else {
            continue;
        };
        let start = if first == second { i + 1 } else { 0 };
        for &to in &Body::ALL[start..] {
            let Some(b) = &right.positions[to as usize] else {
                continue;
            };
            let separation = a.separation(b);
            // AspectKind orders equal deviations by increasing angle.
            let best = rules
                .iter()
                .filter_map(|(kind, angle, limit)| {
                    let delta = separation.difference(angle);
                    (delta <= *limit).then_some((delta, *kind))
                })
                .min();
            if let Some((_, kind)) = best {
                result.push(Aspect {
                    id: *next_id,
                    line: 0,
                    kind,
                    from: BodyRef {
                        wheel: first,
                        body: from,
                    },
                    to: BodyRef {
                        wheel: second,
                        body: to,
                    },
                });
                *next_id += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn exact_boundary_and_hidden_validation() {
        let source = "chart\nSUN 0\nLUN 0:3:36 Ari\naspects A\norb all 0.06\nmode auto\nend";
        let beyond = source.replace("36 Ari", "36.00000000000000001 Ari");
        assert_eq!(parse(source).unwrap().aspects.len(), 1);
        assert!(parse(&beyond).unwrap().aspects.is_empty());
        let hidden = |s: &str| s.replace("mode auto", "mode off\nSUN -0- LUN");
        assert!(parse(&hidden(source)).unwrap().aspects.is_empty());
        let errors = parse(&hidden(&beyond)).unwrap_err();
        assert_eq!((errors[0].line, errors[0].column), (7, 5));
        assert!(errors[0].message.contains("expected 0° ± 0.06°"));
    }

    #[test]
    fn wrapped_tie_and_exact_neighbors() {
        let source = "chart\nSUN 359\nLUN 44\naspects A\nmode auto\norb all 15\nend";
        for (value, angle) in [
            ("43.99999999999999999999", 30),
            ("44", 30),
            ("44.00000000000000000001", 60),
        ] {
            let chart = parse(&source.replace("44", value)).unwrap();
            assert_eq!(chart.aspects.len(), 1);
            assert_eq!(chart.aspects[0].kind.angle(), angle);
            assert_eq!(chart.aspects[0].source_line(), None);
            assert!(chart.layers[0].lines.is_empty());
        }
    }

    #[test]
    fn body_order_and_policy_precedence() {
        let source = "settings\nkinds SSX\norb SQR 0\nend\nchart\nLIL 181\nMAR 91\nSUN 359\nLUN 29\nASC 89\nMC 179\naspects A\nmode auto\nkinds major\norb SQR 2\norb all 0\nend";
        let chart = parse(source).unwrap();
        use Body::*;
        let pairs = chart
            .aspects
            .iter()
            .map(|a| (a.from.body, a.to.body))
            .collect::<Vec<_>>();
        assert_eq!(pairs, [(Sun, Mars), (Mars, Lilith)]);
        let all = parse(
            &source
                .replace("kinds major", "kinds all")
                .replace("orb all 0", "orb all 3"),
        )
        .unwrap();
        assert_eq!(
            all.aspects
                .iter()
                .map(|a| (a.from.body, a.to.body))
                .collect::<Vec<_>>(),
            [
                (Sun, Moon),
                (Sun, Mars),
                (Sun, Lilith),
                (Moon, Mars),
                (Moon, Lilith),
                (Mars, Lilith)
            ]
        );
    }

    #[test]
    fn four_charts_resolve_manual_lines_before_automatic_pairs() {
        use Body::*;
        let chart = parse(
            "chart as B
MAR 90
SUN 0
end
chart as A
LUN 180
SUN 0
end
chart as C
VEN 90
SUN 0
end
chart as D
MAR 180
SUN 0
end
aspects A and B
mode auto
end
aspects D and C
MAR -90- VEN
SUN -0- SUN
end
aspects B
mode auto
end
aspects A and D
mode off
SUN -0- SUN
end
aspects C
VEN -90- SUN
end",
        )
        .unwrap();
        let pairs = chart
            .aspects
            .iter()
            .map(|a| {
                (
                    a.id,
                    a.from.wheel,
                    a.from.body,
                    a.to.wheel,
                    a.to.body,
                    a.kind.angle(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            pairs,
            [
                (0, 3, Mars, 2, Venus, 90),
                (1, 3, Sun, 2, Sun, 0),
                (3, 2, Venus, 2, Sun, 90),
                (4, 1, Sun, 0, Sun, 0),
                (5, 1, Sun, 0, Mars, 90),
                (6, 1, Moon, 0, Sun, 180),
                (7, 1, Moon, 0, Mars, 90),
                (8, 0, Sun, 0, Mars, 90),
            ]
        );
    }

    #[test]
    fn between_layers_inherit_and_replace_policies_independently() {
        let source = "settings
kinds SSX
orb SSX 2
orb all 0
end
chart as A
SUN 359
end
chart as B
SUN 31
MAR 90
end
chart as C
SUN 31
MAR 90
end
aspects A and B
mode auto
end
aspects A and C
mode auto
kinds all
orb SQR 1
orb all 0
end
aspects B and C
SUN -0- SUN
SUN -60- MAR
kinds CNJ
orb all 1
end";
        let chart = parse(source).unwrap();
        let matches = chart
            .aspects
            .iter()
            .map(|a| (a.id, a.to.wheel, a.kind.angle()))
            .collect::<Vec<_>>();
        assert_eq!(matches, [(0, 2, 0), (2, 1, 30), (3, 2, 90)]);
    }

    #[test]
    fn between_charts_compare_exact_deviations_across_the_seam() {
        let source = "chart as A\nSUN 359\nend\nchart as B\nSUN 44\nend\naspects A and B\nmode auto\norb all 15\nend";
        let beyond = source.replace("44", "44.000000000000000001");
        assert_eq!(parse(source).unwrap().aspects[0].kind.angle(), 30);
        assert_eq!(parse(&beyond).unwrap().aspects[0].kind.angle(), 60);
        let hidden = |s: &str| s.replace("mode auto", "mode off\nSUN -30- SUN");
        assert!(parse(&hidden(source)).unwrap().aspects.is_empty());
        let errors = parse(&hidden(&beyond)).unwrap_err();
        assert_eq!((errors[0].line, errors[0].column), (9, 5));
        assert!(errors[0].message.contains("expected 30° ± 15°"));
    }
}
