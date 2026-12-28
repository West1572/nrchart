use nrchart_core::{parse, render, render_chart, Diagnostic, EffectiveDisplay, Orientation};

#[test]
fn contextual_names_and_all_ten_layers() {
    let ids = ["And", "accent", "Label", "ref"];
    let mut source = String::new();
    for name in ids {
        source.push_str(&format!("chart as {name}\nend\n"));
    }
    for (i, name) in ids.iter().enumerate() {
        source.push_str(&format!("aspects {name}\nend\n"));
        for other in &ids[..i] {
            source.push_str(&format!("aspects {name} and {other}\nmode off\nend\n"));
        }
    }
    let chart = parse(&source).unwrap();
    assert_eq!(chart.layers.len(), 10);
    assert_eq!(chart.layers[1].wheels, [1, 1]);
    assert_eq!(chart.layers[2].wheels, [1, 0]);
    assert_eq!(chart.wheels[0].name, "AND");
    source.push_str("aspects AND and ACCENT\nend");
    assert_eq!(
        parse(&source).unwrap_err(),
        [Diagnostic::new(
            35,
            1,
            "duplicate aspect layer for 'ACCENT' and 'AND' (first defined on line 13)"
        )]
    );
}

#[test]
fn side_order_and_metadata_are_local() {
    let chart = parse(
        r#"settings
orient asc iN_2
end
chart "Outer" as Out
SUN 0
MAR 90
node true
ASC 18
end
chart "Inner" as In_2
accent #aBC000
ref "  a:B  "
label ""
node mean
ASC 20
SUN 0
MAR 90
end
aspects in_2 and OUT
SUN -0- SUN
SUN -90- MAR
MAR -90- SUN
end
aspects out
SUN -90- MAR
end"#,
    )
    .unwrap();
    assert_eq!(chart.title, None);
    assert_eq!(chart.settings.orient, Some(Orientation::Asc(1)));
    let inner = &chart.wheels[1];
    assert_eq!(inner.name, "IN_2");
    assert_eq!(inner.accent.as_deref(), Some("#aBC000"));
    assert_eq!(inner.label.as_deref(), Some(""));
    assert_eq!(inner.reference.as_deref(), Some("  a:B  "));
    assert_eq!(inner.labels.node.as_deref(), Some("mean"));
    assert_eq!(chart.wheels[0].labels.node.as_deref(), Some("true"));
    assert_eq!(chart.layers[0].wheels, [1, 0]);
    assert_eq!(chart.layers[0].lines.len(), 3);
    for line in &chart.layers[0].lines {
        assert_eq!([line.from.wheel, line.to.wheel], [1, 0]);
    }
    assert_eq!(chart.layers[1].lines.len(), 1);
}

#[test]
fn duplicate_placements_and_axes_are_local() {
    let errors =
        parse("chart as A\nSUN 0\nASC 0\nend\nchart as B\nSUN 1\nASC 1\nsun 2\nASC 2\nend")
            .unwrap_err();
    assert_eq!(
        errors,
        [
            Diagnostic::new(8, 1, "duplicate body 'sun' (first defined on line 6)"),
            Diagnostic::new(9, 1, "duplicate angle 'ASC' (first defined on line 7)")
        ]
    );
}

#[test]
fn bare_orientation_and_display_precedence() {
    let chart=parse("settings\norient asc\nmc-ic off\nlabels off\nend\nchart as X\nASC 1\nangles on\nasc-dsc off\nlabels on\nhouses off\nend\nchart as Y\nend").unwrap();
    assert_eq!(chart.settings.orient, Some(Orientation::Asc(0)));
    let mut first = EffectiveDisplay::default();
    first.houses = false;
    first.asc_dsc = false;
    first.mc_ic = true;
    first.labels = true;
    first.cusp_degrees = true;
    first.retrograde = true;
    first.degrees = true;
    assert_eq!(chart.wheels[0].effective_display(&chart.settings), first);
    let mut second = EffectiveDisplay::default();
    second.houses = true;
    second.asc_dsc = true;
    second.mc_ic = false;
    second.labels = false;
    second.cusp_degrees = true;
    second.retrograde = true;
    second.degrees = true;
    assert_eq!(chart.wheels[1].effective_display(&chart.settings), second);
}

#[test]
fn render_boundary_and_single_chart_equivalence() {
    let source = "chart as X\nend\nchart as Y\nend";
    for result in [render(source), render_chart(&parse(source).unwrap())] {
        assert!(result.unwrap().contains(r#"id="legend""#));
    }
    let short = render("settings\nlabels off\nangles off\nend\nchart\nSUN 1\nASC 0").unwrap();
    assert_eq!(
        short,
        render("chart as X\nlabels off\nangles off\nSUN 1\nASC 0\nend").unwrap()
    );
}

#[test]
fn edited_orientation_must_reference_a_wheel() {
    let mut chart = parse("chart\nASC 0").unwrap();
    chart.settings.orient = Some(Orientation::Asc(1));
    assert_eq!(
        render_chart(&chart).unwrap_err(),
        [Diagnostic::new(0, 0, "unknown orientation wheel")]
    );
}

#[test]
fn ring_ids_metadata_and_overrides() {
    let source = include_str!("../../../spec/conformance/v0.5/valid/two.nrchart");
    let options = nrchart_core::RenderOptions::with_theme(Some("ink".into()));
    let svg = nrchart_core::render_with_options(source, &options).unwrap();
    assert!(svg.contains("<desc>Ring 1: house-system Whole Sign, node true, lilith mean; Ring 2: ref record-42</desc>"));
    assert!(svg.contains("Ben &amp; Co"));
    assert!(svg.contains(r##"fill="#905300""##));
    let mut ids = std::collections::BTreeSet::new();
    for suffix in svg.split(" id=\"").skip(1) {
        assert!(ids.insert(suffix.split('"').next().unwrap()));
    }
    assert!(ids.contains("houses-1") && ids.contains("houses-2"));
    let single = render("chart\naccent #112233\nref \"A&B\"\nSUN 0").unwrap();
    assert!(single.contains(r##"stroke="#112233""##));
    assert!(single.contains("<desc>ref A&amp;B</desc>"));
    assert!(!single.contains("legend"));
}

#[test]
fn repeated_orientation_resolves_all_ids_but_only_uses_the_first() {
    let errors = |first: &str, second: &str| {
        parse(&format!(
            "settings\norient {first}\norient {second}\nend\nchart"
        ))
        .unwrap_err()
    };
    let duplicate = Diagnostic::new(3, 1, "duplicate setting 'orient' (first defined on line 2)");
    assert_eq!(
        errors("asc X", "asc Y"),
        [
            Diagnostic::new(2, 12, "unknown chart 'X'"),
            duplicate.clone(),
            Diagnostic::new(3, 12, "unknown chart 'Y'")
        ]
    );
    assert_eq!(errors("aries", "asc A"), [duplicate]);
}

#[test]
fn directives_take_precedence_over_incomplete_operators() {
    let errors = |line: &str| parse(&format!("chart\n{line}")).unwrap_err();
    for axis in ["ASC", "MC"] {
        assert_eq!(
            errors(&format!("{axis} -abc R")),
            [
                Diagnostic::new(2, axis.len() + 2, "invalid position '-abc'"),
                Diagnostic::new(2, axis.len() + 7, format!("{axis} cannot be retrograde"))
            ]
        );
    }
    assert_eq!(
        errors("H1 -abc R"),
        [
            Diagnostic::new(2, 1, "missing houses H2, H3, H4, H5, H6"),
            Diagnostic::new(2, 4, "invalid position '-abc'"),
            Diagnostic::new(2, 9, "a house cusp cannot be retrograde")
        ]
    );
    assert_eq!(
        errors("node -abc"),
        [Diagnostic::new(2, 6, "expected 'mean' or 'true'")]
    );
    assert_eq!(
        errors("H1 -90- MAR"),
        [Diagnostic::new(
            2,
            4,
            "move this aspect into 'aspects A … end'"
        )]
    );
    assert_eq!(
        errors("SUN -abc"),
        [Diagnostic::new(
            2,
            5,
            "malformed aspect '-abc'; write it as -90-"
        )]
    );
}
