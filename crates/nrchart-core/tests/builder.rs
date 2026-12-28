use nrchart_core::{
    builder::{recovery::Target, *},
    parse, render, render_chart, AspectKind, Body, ChartBuilder, Longitude, Mode, Orientation,
    Sign,
};

fn lon(value: &str) -> Longitude {
    Longitude::decimal(value).unwrap()
}

#[test]
fn chart_number_errors_keep_the_setting_origin() {
    for number in [0, 5, u8::MAX] {
        let mut builder = ChartBuilder::new();
        builder
            .wheel(Some("a"), None, Origin(1))
            .setting(WheelSetting::Number(number), Origin(42));
        let errors = builder.build().unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].kind, ErrorKind::InvalidNumber(number));
        assert_eq!(errors[0].wheel.as_deref(), Some("A"));
        assert_eq!(errors[0].origin, Origin(42));
        assert_eq!(errors[0].part, Part::Value);
    }
}

#[test]
fn independent_errors_keep_their_origins_and_parts() {
    let mut b = ChartBuilder::new();
    b.setting(
        Setting::Filter(Rule::Orb(None, "15.0000000000000001".into())),
        Origin(41),
    );
    let w = b.wheel(Some("b"), None, Origin(99));
    w.place(Body::Sun, lon("0"), false, Origin(17))
        .place(Body::Sun, lon("2"), false, Origin(3));
    for (n, v) in (1..=6).zip(["0", "30", "29", "90", "120", "150"]) {
        w.cusp(n, lon(v), Origin(100 + n as usize));
    }
    b.layer("X", Some("B"), Origin(10)).aspect(
        Body::Mars,
        AspectKind::Square,
        Body::Venus,
        Origin(1),
    );
    b.layer("b", None, Origin(20))
        .aspect(Body::Sun, AspectKind::Square, Body::Venus, Origin(21));
    let errors = b.build().unwrap_err();
    assert_eq!(errors.len(), 5, "{errors:?}");
    let error = |n| errors.iter().find(|e| e.origin == Origin(n)).unwrap();
    assert_eq!(error(41).kind, ErrorKind::InvalidOrb(None));
    assert_eq!(
        error(3).kind,
        ErrorKind::Duplicate {
            entity: Entity::Body(Body::Sun),
            first: Origin(17),
            first_part: Part::Entity
        }
    );
    assert!(matches!(
        error(103).kind,
        ErrorKind::ZodiacOrder { houses: [3, 2], .. }
    ));
    assert_eq!(error(103).part, Part::Position);
    assert_eq!(error(10).kind, ErrorKind::UnknownWheel("X".into()));
    assert_eq!(error(10).part, Part::LeftWheel);
    assert!(matches!(error(21).kind,ErrorKind::Unplaced(r) if r.body==Body::Venus));
    assert_eq!(error(21).part, Part::SecondBody);
    assert!(error(21).to_string().contains("chart 'B'"));
    for e in errors {
        assert!(!e.to_string().contains("line "));
    }
}

#[test]
fn incomplete_records_keep_only_independent_errors() {
    let mut b = ChartBuilder::new();
    b.setting(Setting::Orient(Facing::Asc(None)), Origin(1));
    let w = b.wheel(None, None, Origin(2));
    w.incomplete(Target::Body(Body::Sun), false, Origin(3))
        .place(Body::Sun, lon("0"), false, Origin(4));
    for n in 1..=6 {
        w.incomplete(Target::House(n), false, Origin(n.into()));
    }
    b.incomplete_layer("A", None, Origin(5)).aspect(
        Body::Mars,
        AspectKind::Square,
        Body::Sun,
        Origin(6),
    );
    b.layer("A", None, Origin(7)).incomplete_aspect(
        Some(Body::Moon),
        None,
        Some(Body::Sun),
        Origin(8),
    );
    let errors = b.build().unwrap_err();
    assert_eq!(
        errors
            .iter()
            .filter(|e| e.kind == ErrorKind::Incomplete)
            .count(),
        9
    );
    let rest: Vec<_> = errors
        .iter()
        .filter(|e| e.kind != ErrorKind::Incomplete)
        .collect();
    assert_eq!(rest.len(), 1);
    assert!(matches!(rest[0].kind,ErrorKind::Unplaced(r) if r.body==Body::Moon));
    assert_eq!(rest[0].origin, Origin(8));
}

#[test]
fn orientation_recovery_is_local_even_with_duplicate_names() {
    for source in [
        "chart\nchart\nH1 1",
        "chart as X\nend\nchart as x\nASC 1\nend",
    ] {
        let errors = parse(&format!("settings\norient asc\nend\n{source}")).unwrap_err();
        assert!(errors[0].message.starts_with("orient asc requires"));
    }
    let errors = parse("settings\norient asc\nend\nchart\nH1 -90- MAR").unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.starts_with("move this aspect"));
}

#[test]
fn exact_components_preserve_float_bits_and_truncated_minutes() {
    for (d, m, s, seconds) in [
        ("12.5", None, None, "45000"),
        ("12", Some("30.5"), None, "45030"),
        ("12", Some("30"), Some("15.25"), "45015.25"),
        (
            "29",
            Some("59"),
            Some("59.9999999999999999999"),
            "107999.9999999999999999999",
        ),
    ] {
        let v = Longitude::in_sign(Sign::Aries, d, m, s).unwrap();
        assert_eq!(v.exact_arcseconds(), seconds);
        let degrees = (d.parse::<f64>().unwrap()
            + m.unwrap_or("0").parse::<f64>().unwrap() / 60.0
            + s.unwrap_or("0").parse::<f64>().unwrap() / 3600.0)
            .min(30.0_f64.next_down());
        assert_eq!(v.degrees().to_bits(), degrees.to_bits());
    }
    assert_eq!(
        lon("40.39563895600193").degrees().to_bits(),
        40.39563895600193_f64.to_bits()
    );
    assert_eq!(lon("143.2499999999999999999999").minute(), 14);
    assert_eq!(
        lon("359.9999999999999999999999").degrees(),
        360.0_f64.next_down()
    );
    assert_eq!(
        Longitude::from_degrees(1. / 60.)
            .unwrap()
            .exact_arcseconds(),
        "60"
    );
    assert_eq!(
        Longitude::from_degrees(-0.25).unwrap().exact_arcseconds(),
        "1295100"
    );
}

#[test]
fn exact_manual_orbs_across_the_seam_and_source_lines() {
    for (end, valid) in [
        ("32.00000000000000000001", true),
        ("32.00000000000000000002", false),
    ] {
        let mut b = ChartBuilder::new();
        b.wheel(None, None, Origin(1))
            .place(Body::Sun, lon("359.00000000000000000001"), false, Origin(2))
            .place(Body::Mars, lon(end), true, Origin(3));
        b.layer("a", None, Origin(4)).aspect(
            Body::Sun,
            AspectKind::SemiSextile,
            Body::Mars,
            Origin(5),
        );
        if valid {
            let c = b.build().unwrap();
            assert_eq!(c.layers[0].lines[0].source_line(), None);
            assert_eq!(c.aspects[0].line, 0);
            let s = format!(
                "chart\nSUN 359.00000000000000000001\nMAR {end} R\naspects A\nSUN -30- MAR\nend"
            );
            assert_eq!(parse(&s).unwrap().aspects[0].source_line(), Some(5));
            assert_eq!(render_chart(&c).unwrap(), render(&s).unwrap())
        } else {
            let errors = b.build().unwrap_err();
            assert_eq!(errors[0].origin, Origin(5));
            assert_eq!(errors[0].part, Part::Operator);
            assert!(matches!(errors[0].kind, ErrorKind::OutsideOrb { .. }))
        }
    }
}

#[test]
fn edited_placements_drive_search_orbs_and_exact_ties() {
    let source = |body: &str, pos: &str| {
        format!("chart\nSUN 0\n{body} {pos}\naspects A\nmode auto\norb all 15\nend")
    };
    let mut c = parse(&source("MAR", "45")).unwrap();
    let before = render_chart(&c).unwrap();
    c.wheels[0].placements[1].longitude = lon("45.000000000000000001");
    assert_ne!(render_chart(&c).unwrap(), before);
    assert_eq!(
        render_chart(&c).unwrap(),
        render(&source("MAR", "45.000000000000000001")).unwrap()
    );
    c.wheels[0].placements[1].body = Body::Moon;
    assert_eq!(
        render_chart(&c).unwrap(),
        render(&source("LUN", "45.000000000000000001")).unwrap()
    );
    c.layers[0].filter.all = Some("3".into());
    c.wheels[0].placements[1].longitude = lon("33.000000000000000001");
    assert_eq!(
        render_chart(&c).unwrap(),
        render("chart\nSUN 0\nLUN 33.000000000000000001").unwrap()
    );
}

#[test]
fn invalid_inputs_return_errors_without_panicking() {
    let max = Origin(usize::MAX);
    let long = "9".repeat(20000);
    for bad in [
        "", "-1", "1:2", "１２", "1e-3", "NaN", "0.", "+1", "\0", &long,
    ] {
        assert!(Longitude::decimal(bad).is_err());
        for (d, m, s) in [
            (bad, None, None),
            ("1", Some(bad), None),
            ("1", Some("2"), Some(bad)),
        ] {
            let e = Longitude::in_sign(Sign::Leo, d, m, s).unwrap_err().at(max);
            assert_eq!(e.origin, max);
            assert!(!e.to_string().is_empty())
        }
        let mut b = ChartBuilder::new();
        b.setting(Setting::Canvas(bad.into()), max);
        b.wheel(Some(bad), None, max)
            .setting(WheelSetting::Accent(bad.into()), max)
            .cusp(0, lon("1"), max)
            .cusp(255, lon("2"), max);
        b.layer(bad, Some(bad), max)
            .policy(Policy::Mode(Mode::Auto), max)
            .policy(Policy::Filter(Rule::Orb(None, bad.into())), max);
        assert!(b.build().is_err());
        let mut chart = parse("chart\naspects A\nmode auto\nend").unwrap();
        chart.layers[0].filter.all = Some(bad.into());
        assert!(render_chart(&chart).is_err());
        chart.settings.orient = Some(Orientation::Asc(usize::MAX));
        assert!(render_chart(&chart).is_err());
    }
    for f in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(Longitude::from_degrees(f).is_none())
    }
    for f in [f64::MAX, f64::MIN, f64::MIN_POSITIVE, f64::from_bits(1)] {
        Longitude::from_degrees(f).unwrap().sign();
    }
    assert_eq!(
        Longitude::in_sign(Sign::Leo, "1", None, Some("2"))
            .unwrap_err()
            .reason,
        PositionProblem::MissingMinute
    );
    assert_eq!(
        ChartBuilder::with_origin(max).build().unwrap_err()[0].origin,
        max
    );
}

#[test]
fn canonical_names_scope_duplicates_and_allow_contextual_words() {
    let mut b = ChartBuilder::new();
    b.setting(Setting::Theme("NEOREGUL-LiGHT".into()), Origin(1));
    b.wheel(
        Some("Ref"),
        Some("text \"with quotes\"\n".into()),
        Origin(2),
    );
    b.wheel(Some("AnD"), None, Origin(3));
    b.layer("and", Some("ref"), Origin(4));
    let c = b.build().unwrap();
    assert_eq!(c.settings.theme.as_deref(), Some("neoregul-light"));
    assert_eq!(c.wheels[0].name, "REF");
    assert_eq!(c.layers[0].wheels, [1, 0]);
    assert!(render_chart(&c)
        .unwrap()
        .contains("&quot;with quotes&quot;"));

    let mut b = ChartBuilder::new();
    b.wheel(Some("B"), None, Origin(25));
    b.wheel(Some("A"), None, Origin(11));
    b.wheel(Some("b"), None, Origin(8));
    b.layer("a", Some("B"), Origin(40));
    b.layer("b", Some("A"), Origin(30)).aspect(
        Body::Mars,
        AspectKind::Square,
        Body::Sun,
        Origin(7),
    );
    let errors = b.build().unwrap_err();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].origin, Origin(8));
    assert_eq!(
        errors[0].kind,
        ErrorKind::Duplicate {
            entity: Entity::Wheel("B".into()),
            first: Origin(25),
            first_part: Part::Id
        }
    );
    assert_eq!(errors[1].origin, Origin(30));
    assert_eq!(
        errors[1].kind,
        ErrorKind::Duplicate {
            entity: Entity::Layer(["A".into(), "B".into()]),
            first: Origin(40),
            first_part: Part::Entity
        }
    );
}

#[test]
fn diagnostics_keep_emission_order_at_equal_columns() {
    let errors = parse("settings\nbad\nbad\nend\nchart\naspects A\nmode auto\nSUN -XYZ- SUN\nend")
        .unwrap_err();
    let messages = |line, column| {
        errors
            .iter()
            .filter(|e| (e.line, e.column) == (line, column))
            .map(|e| e.message.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        messages(3, 1),
        [
            "duplicate setting 'bad' (first defined on line 2)",
            "unknown setting 'bad'"
        ]
    );
    assert_eq!(
        messages(8, 5),
        [
            "unknown aspect '-XYZ-'",
            "manual aspects are not allowed in mode auto"
        ]
    );
    assert_eq!(
        messages(8, 11),
        [
            "aspect refers to 'SUN', which is not placed",
            "aspect of 'SUN' with itself"
        ]
    );
}
