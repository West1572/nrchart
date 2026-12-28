//! Compile the production adapter as an external client. Private core items
//! cannot resolve here, even when they are visible to the library parser.
pub use nrchart_core::*;
#[path = "../src/parser/mod.rs"]
mod adapter;

use builder::*;
use std::{fs, path::Path};

const AT: Origin = Origin(77);

fn display(s: DisplaySwitches, mut apply: impl FnMut(Switch, bool)) {
    for (key, value) in [
        (Switch::Houses, s.houses),
        (Switch::Angles, s.angles),
        (Switch::AscDsc, s.asc_dsc),
        (Switch::McIc, s.mc_ic),
        (Switch::Labels, s.labels),
        (Switch::CuspDegrees, s.cusp_degrees),
        (Switch::Retrograde, s.retrograde),
        (Switch::Degrees, s.degrees),
    ] {
        if let Some(v) = value {
            apply(key, v)
        }
    }
}

fn rules(f: &Filter, mut apply: impl FnMut(Rule)) {
    if let Some(kinds) = &f.kinds {
        apply(Rule::Kinds(Kinds::List(kinds.clone())))
    }
    if let Some(v) = &f.all {
        apply(Rule::Orb(None, v.clone()))
    }
    for (&k, v) in &f.orbs {
        apply(Rule::Orb(Some(k), v.clone()))
    }
}

// Replay only the public declarations. Leave inferred points, opposite
// cusps, visible aspects and all IDs to the builder.
fn rebuild(chart: &Chart) -> Chart {
    let mut b = ChartBuilder::new();
    let s = &chart.settings;
    if let Some(t) = &s.title {
        b.setting(Setting::Title(t.clone()), AT);
    }
    if let Some(t) = &s.theme {
        b.setting(Setting::Theme(t.clone()), AT);
    }
    if let Some(v) = &s.canvas {
        b.setting(Setting::Canvas(v.clone()), AT);
    }
    if let Some(o) = &s.orient {
        let facing = match o {
            Orientation::Aries => Facing::Aries,
            Orientation::Asc(i) => Facing::Asc(Some(chart.wheels[*i].name.clone())),
        };
        b.setting(Setting::Orient(facing), AT);
    }
    if let Some(d) = s.density {
        b.setting(Setting::Density(d), AT);
    }
    if let Some(v) = s.legend {
        b.setting(Setting::Legend(v), AT);
    }
    if let Some(v) = s.aspect_numbers {
        b.setting(Setting::AspectNumbers(v), AT);
    }
    let mut switches = DisplaySwitches::default();
    switches.houses = s.houses;
    switches.angles = s.angles;
    switches.asc_dsc = s.asc_dsc;
    switches.mc_ic = s.mc_ic;
    switches.labels = s.labels;
    switches.cusp_degrees = s.cusp_degrees;
    switches.retrograde = s.retrograde;
    switches.degrees = s.degrees;
    display(switches, |k, v| {
        b.setting(Setting::Display(k, v), AT);
    });
    rules(&s.filter, |r| {
        b.setting(Setting::Filter(r), AT);
    });

    for w in &chart.wheels {
        let wheel = b.wheel(Some(&w.name), w.title.clone(), AT);
        display(w.display, |k, v| {
            wheel.setting(WheelSetting::Display(k, v), AT);
        });
        if let Some(v) = &w.label {
            wheel.setting(WheelSetting::Label(v.clone()), AT);
        }
        if let Some(v) = &w.reference {
            wheel.setting(WheelSetting::Reference(v.clone()), AT);
        }
        if let Some(v) = &w.accent {
            wheel.setting(WheelSetting::Accent(v.clone()), AT);
        }
        if let Some(n) = w.number {
            wheel.setting(WheelSetting::Number(n), AT);
        }
        if let Some(v) = &w.labels.house_system {
            wheel.setting(WheelSetting::HouseSystem(v.clone()), AT);
        }
        if let Some(v) = &w.labels.node {
            wheel.setting(
                WheelSetting::Node(if v == "mean" { Node::Mean } else { Node::True }),
                AT,
            );
        }
        if let Some(v) = &w.labels.lilith {
            wheel.setting(
                WheelSetting::Lilith(if v == "mean" {
                    Lilith::Mean
                } else {
                    Lilith::Osculating
                }),
                AT,
            );
        }
        for (k, p) in [(Axis::Asc, &w.asc), (Axis::Mc, &w.mc)] {
            if let Some(point) = p.as_ref().filter(|p| !p.derived) {
                wheel.axis(k, point.longitude(), AT);
            }
        }
        if let Some(h) = &w.houses {
            for n in 1..=6 {
                wheel.cusp(n, h.cusp(n.into()).unwrap(), AT);
            }
        }
        for p in &w.placements {
            wheel.place(p.body, p.longitude.clone(), p.retrograde, AT);
        }
    }
    for l in &chart.layers {
        let [a, c] = l.wheels;
        let layer = b.layer(
            &chart.wheels[a].name,
            (a != c).then_some(chart.wheels[c].name.as_str()),
            AT,
        );
        if let Some(mode) = l.mode {
            layer.policy(Policy::Mode(mode), AT);
        }
        rules(&l.filter, |r| {
            layer.policy(Policy::Filter(r), AT);
        });
        for line in &l.lines {
            layer.aspect(line.from.body, line.kind, line.to.body, AT);
        }
    }
    b.build().unwrap()
}

fn check_inputs(path: &Path) {
    let mut count = 0;
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "nrchart") {
            continue;
        }
        count += 1;
        let source = fs::read_to_string(&path).unwrap();
        let parsed = adapter::parse(&source);
        assert_eq!(parsed, parse(&source), "{path:?}");
        match parsed {
            Err(errors) => assert_eq!(render(&source).unwrap_err(), errors, "{path:?}"),
            Ok(chart) => {
                let built = rebuild(&chart);
                let mut expected = chart.clone();
                for a in expected.layers.iter_mut().flat_map(|l| &mut l.lines) {
                    assert!(a.source_line().is_some());
                    a.line = 0
                }
                for a in &mut expected.aspects {
                    a.line = 0
                }
                assert_eq!(built, expected, "{path:?}");
                assert_eq!(
                    render_chart(&built).unwrap(),
                    render(&source).unwrap(),
                    "{path:?}"
                )
            }
        }
    }
    assert!(count > 0, "{path:?}")
}

#[test]
fn public_api_matches_examples_and_all_conformance_inputs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    check_inputs(&root.join("examples"));
    for version in ["v0.2", "v0.3", "v0.4", "v0.5", "v0.6"] {
        for group in ["valid", "invalid"] {
            check_inputs(&root.join("spec/conformance").join(version).join(group))
        }
    }
}
