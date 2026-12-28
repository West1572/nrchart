use crate::{parse, Body, Density, Diagnostic, Sign};

fn assert_errors(source: &str, expected: &[(usize, usize, &str)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(line, column, message)| Diagnostic::new(line, column, message))
        .collect();
    assert_eq!(parse(source).unwrap_err(), expected, "source: {source:?}");
}

#[test]
fn parses_example() {
    let chart = parse(include_str!("../../../examples/example.nrchart")).unwrap();
    assert_eq!(chart.title.as_deref(), Some("Example"));
    assert_eq!(chart.wheels[0].placements.len(), 10);
    let expected = [
        (Body::Sun, 143.25, false),
        (Body::Moon, 334.0 + 2.0 / 60.0, false),
        (Body::Mercury, 151.5, true),
        (Body::Venus, 107.8, false),
        (Body::Mars, 239.0 + 59.0 / 60.0, false),
        (Body::Jupiter, 68.0, false),
        (Body::Saturn, 282.0 + 34.0 / 60.0, true),
        (Body::Uranus, 303.0 + 17.0 / 60.0, false),
        (Body::Neptune, 350.0 + 5.0 / 60.0, false),
        (Body::Pluto, 265.67, false),
    ];
    for (placement, (body, degrees, retrograde)) in chart.wheels[0].placements.iter().zip(expected)
    {
        assert_eq!(placement.body, body);
        assert_eq!(placement.longitude.degrees(), degrees);
        assert_eq!(placement.retrograde, retrograde);
    }
    let neptune = &chart.wheels[0].placements[8].longitude;
    assert_eq!(
        (neptune.sign(), neptune.degree_in_sign(), neptune.minute()),
        (Sign::Pisces, 20, 5)
    );
}

#[test]
fn parses_empty_chart() {
    assert_eq!(parse("chart").unwrap().wheels[0].name, "A");
    assert_eq!(parse("chart \"\"").unwrap().title.as_deref(), Some(""));
}
#[test]
fn preserves_title_and_handles_lexical_rules() {
    let chart = parse("\u{feff}%% before\r\n\tChArT\t\" é %%  title \t\"%% after\r\n\tpLuTo\t23:15\tLEO\tr%% placement\r\nsun 143 R\r\n").unwrap();
    assert_eq!(chart.title.as_deref(), Some(" é %%  title \t"));
    assert_eq!(chart.wheels[0].placements[0].body, Body::Pluto);
    assert_eq!(chart.wheels[0].placements[0].longitude.degrees(), 143.25);
    assert_eq!(chart.wheels[0].placements[1].body, Body::Sun);
    assert_eq!(chart.wheels[0].placements[1].longitude.degrees(), 143.0);
    assert!(chart.wheels[0]
        .placements
        .iter()
        .all(|placement| placement.retrograde));
}

#[test]
fn accepts_each_position_form() {
    for (position, expected) in [
        ("23 Leo", 143.0),
        ("023:015:000 Leo", 143.25),
        ("23:0 Leo", 143.0),
        ("23:15 Leo", 143.25),
        ("23:15:0 Leo", 143.25),
        ("23.25 Leo", 143.25),
        ("23:15.5 Leo", 143.0 + 15.5 / 60.0),
        ("10:23:44.30024 TAU", 40.0 + 23.0 / 60.0 + 44.30024 / 3600.0),
        ("01:02:03 Ari", 1.0 + 2.0 / 60.0 + 3.0 / 3600.0),
        ("29.9999 TAU", 59.9999),
        ("29:59:59.99 Ari", 29.0 + 59.0 / 60.0 + 59.99 / 3600.0),
        ("000143", 143.0),
        ("40.39563895600193", 40.39563895600193),
    ] {
        let chart = parse(&format!("chart\nSun {position}")).unwrap();
        assert!((chart.wheels[0].placements[0].longitude.degrees() - expected).abs() < 1e-12);
    }
    let chart = parse("chart\nSun 359.999999999999999999999999\nMoon 0").unwrap();
    assert_eq!(
        chart.wheels[0].placements[0].longitude.degrees(),
        360.0_f64.next_down()
    );
    assert_eq!(chart.wheels[0].placements[1].longitude.degrees(), 0.0);
}

#[test]
fn reports_header_errors() {
    assert_errors("", &[(1, 1, "expected 'chart'")]);
    assert_errors(" \r\n\t%% comment\n", &[(3, 1, "expected 'chart'")]);
    assert_errors("%% comment\n  Sun 143", &[(2, 3, "expected 'chart'")]);
    assert_errors(
        "chart\n\tCHART \"duplicate\"",
        &[(2, 2, "the short form is allowed only for a single chart")],
    );
    assert_errors("chart\t\"é %% still title", &[(1, 7, "unterminated title")]);
    assert_errors(
        "chart \"é\" extra",
        &[(1, 11, "unexpected 'extra' after title")],
    );
    assert_errors("chart extra", &[(1, 7, "unexpected 'extra' after header")]);
}

#[test]
fn reports_unknown_and_duplicate_bodies() {
    assert_errors("chart\n  Sunn 34", &[(2, 3, "unknown body 'Sunn'")]);
    assert_errors(
        "chart\nSun 34\n\tsUN 45",
        &[(3, 2, "duplicate body 'sUN' (first defined on line 2)")],
    );
}

#[test]
fn reports_missing_and_unknown_placement_parts() {
    assert_errors("chart\nSun\t", &[(2, 4, "expected position")]);
    assert_errors("chart\nSun %% note", &[(2, 4, "expected position")]);
    assert_errors("chart\nSun 23:0 ", &[(2, 9, "expected sign")]);
    assert_errors("chart\nSun 23:15 %% note", &[(2, 10, "expected sign")]);
    assert_errors("chart\nSun 23:0 R", &[(2, 10, "expected sign")]);
    assert_errors("chart\nSun 23:15 Leon", &[(2, 11, "unknown sign 'Leon'")]);
    assert_errors(
        "chart\nSun 143 Leo",
        &[(
            2,
            5,
            "degree 143 is out of range 0..=29; omit the sign for an absolute longitude",
        )],
    );
    assert_errors(
        "chart\n\tSun 23:15 Leo r foo bar",
        &[(2, 18, "unexpected 'foo' after placement")],
    );
}

#[test]
fn numbers_with_signs_are_in_sign_degrees() {
    assert_errors(
        "chart\nJUP 30 Tau\nVEN 40.3 TAU",
        &[
            (
                2,
                5,
                "degree 30 is out of range 0..=29; omit the sign for an absolute longitude",
            ),
            (
                3,
                5,
                "degree 40.3 is out of range [0, 30); omit the sign for an absolute longitude",
            ),
        ],
    );
    assert!(parse("chart\nJUP 30\nVEN 40.3").is_ok());
}

#[test]
fn reports_out_of_range_parts() {
    assert_errors(
        "chart\nSun 30:75 Leo",
        &[(2, 5, "degree 30 is out of range 0..=29")],
    );
    assert_errors(
        "chart\nSun 23:75 Leo",
        &[(2, 8, "minute 75 is out of range 0..=59")],
    );
    assert_errors(
        "chart\nSun 360",
        &[(2, 5, "longitude 360 is out of range [0, 360)")],
    );
    assert_errors(
        "chart\nSun 0360.0",
        &[(2, 5, "longitude 0360.0 is out of range [0, 360)")],
    );
}

#[test]
fn rejects_other_position_shapes() {
    for position in [
        "+143", "-143", ".25", "143.", "14e1", "143.2.5", "１２", "NaN",
    ] {
        let message = format!("invalid position '{position}'");
        assert_errors(&format!("chart\nSun {position}"), &[(2, 5, &message)]);
    }
    for (position, column, message) in [
        (":15", 5, "invalid degree ''"),
        ("23:", 8, "invalid minute ''"),
        ("23:９", 8, "invalid minute '９'"),
        ("1.5:2", 5, "only the last component may have a fraction"),
        ("1:2.5:3", 7, "only the last component may have a fraction"),
        ("1:2:3:4", 9, "invalid second '3:4'"),
        ("1:2:60", 9, "second 60 is out of range 0..=59"),
        ("30.1:0", 5, "only the last component may have a fraction"),
        ("1:60.5", 7, "minute 60.5 is out of range [0, 60)"),
        ("1:2:60.1", 9, "second 60.1 is out of range [0, 60)"),
    ] {
        assert_errors(
            &format!("chart\nSun {position} Leo"),
            &[(2, column, message)],
        );
    }
}

#[test]
fn collects_independent_line_errors_in_order() {
    assert_errors(
        "chart\nSunn 34\nMoon 23:75 Leo\nMercury 360",
        &[
            (2, 1, "unknown body 'Sunn'"),
            (3, 9, "minute 75 is out of range 0..=59"),
            (4, 9, "longitude 360 is out of range [0, 360)"),
        ],
    );
}

#[test]
fn collects_independent_errors_on_a_line_and_recovers_from_missing_header() {
    assert_errors(
        "\tSunn 30:75 Leon r foo\nMoon 0",
        &[
            (1, 2, "expected 'chart'"),
            (1, 2, "unknown body 'Sunn'"),
            (1, 7, "degree 30 is out of range 0..=29"),
            (1, 13, "unknown sign 'Leon'"),
            (1, 20, "unexpected 'foo' after placement"),
        ],
    );
}

#[test]
fn truncates_source_minutes_before_binary_rounding() {
    for (text, expected) in [
        ("143.25", 15),
        ("23:15 Leo", 15),
        ("0:01 Leo", 1),
        ("143.249999999999999999999", 14),
        ("23:14.999999999999999999 Leo", 14),
        ("29:59:59.99999 Leo", 59),
        ("10:59.999999 Leo", 59),
        ("359.999999999", 59),
    ] {
        let chart = parse(&format!("chart\nSUN {text}")).unwrap();
        assert_eq!(
            chart.wheels[0].placements[0].longitude.minute(),
            expected,
            "{text}"
        );
    }
}

#[test]
fn malformed_operators_and_failed_placements_do_not_reserve_bodies() {
    for op in ["-SQR", "SQR-", "- CNJ -", "-90", "90-"] {
        let token = op.split_whitespace().next().unwrap();
        assert_errors(
            &format!("chart\nSUN 0\nLUN 90\nSUN {op} LUN"),
            &[(
                4,
                5,
                &format!("malformed aspect '{token}'; write it as -90-"),
            )],
        );
    }
    assert_errors("chart\nSUN -5 Leo\nSUN 0", &[(2, 5, "invalid degree '-5'")]);
    assert_errors(
        "chart\nSUN 0 Leo R extra\nSUN 0",
        &[(2, 13, "unexpected 'extra' after placement")],
    );
}

#[test]
fn recovers_after_removed_marks() {
    assert_errors(
        "chart\nSUN 23°15' Leon R extra",
        &[
            (
                2,
                5,
                "degree and minute marks are not supported; write 23:15 instead",
            ),
            (2, 12, "unknown sign 'Leon'"),
            (2, 19, "unexpected 'extra' after placement"),
        ],
    );
}

#[test]
fn rejects_removed_marks_at_position_start() {
    for (position, suggestion) in [
        ("23°15'", "23:15"),
        ("23°15′", "23:15"),
        ("23°15.5′", "23:15.5"),
        ("4°02", "4:02"),
        ("4°", "4:00"),
        ("1:2′", "1:2"),
        ("5'", "0:5"),
        ("x°", "D:M"),
    ] {
        assert_errors(
            &format!("chart\n  LUN {position} Leo"),
            &[(
                2,
                7,
                &format!("degree and minute marks are not supported; write {suggestion} instead"),
            )],
        );
    }
    assert_errors("chart\nSUN 23:15", &[(2, 10, "expected sign")]);
}

#[test]
fn prohibited_retrograde_survives_invalid_positions() {
    for (input, column, message) in [
        ("ASC 360 R", 9, "ASC cannot be retrograde"),
        ("H1 30 Ari R", 11, "a house cusp cannot be retrograde"),
        ("MC 23°15′ Leo R extra", 15, "MC cannot be retrograde"),
    ] {
        let errors = parse(&format!("chart\n{input}")).unwrap_err();
        assert!(errors.contains(&Diagnostic::new(2, column, message)));
        assert!(errors.iter().any(|e| e.line == 2 && e.column < column));
    }
}

#[test]
fn coincident_adjacent_cusps_after_first() {
    assert_errors("chart\nH1 0\nH2 30\nH3 30\nH4 90\nH5 120\nH6 150", &[(4,4,"cusp of 'H3' (0°00' Tau) coincides with 'H2' (0°00' Tau); every house must span more than 0°")]);
}

#[test]
fn out_of_orb_pair_still_counts() {
    assert_errors(
        "chart\nSUN 0\nLUN 90\naspects A\nSUN -60- LUN\nLUN -90- SUN\nend",
        &[
            (
                5,
                5,
                "aspect 'SUN' -60- 'LUN' is 90° apart; expected 60° ± 10°",
            ),
            (
                6,
                1,
                "duplicate aspect 'LUN'–'SUN' (first defined on line 5)",
            ),
        ],
    );
}

#[test]
fn quoted_text_rejects_bare_cr() {
    for (source, line, column) in [
        ("chart \"é\rb\"", 1, 9),
        ("settings\ntitle \"a\rb\"\nend\nchart", 2, 9),
        ("chart\nhouse-system \"a\rb\"", 2, 16),
    ] {
        assert_errors(source, &[(line, column, "line break in quoted text")]);
    }
    parse("chart \"a%%b\"\r\nhouse-system \"c\"\r\n").unwrap();
}

#[test]
fn long_kind_list_keeps_unicode_columns_and_attached_comments() {
    let source = format!(
        "settings\nkinds é {}0%%ignored\nend\nchart",
        "0 ".repeat(20000)
    );
    let errors = parse(&source).unwrap_err();
    assert_eq!(errors.len(), 20001);
    assert_eq!(
        errors.last().unwrap(),
        &Diagnostic::new(2, 40009, "duplicate aspect kind '0'")
    );
}

#[test]
fn long_zero_orb_does_not_expand_diagnostics() {
    let source = format!(
        "chart\nSUN 0\nLUN 90\nMAR 91\naspects A\norb all 0.{}\nSUN -60- MAR\n{}end",
        "0".repeat(10000),
        "SUN -60- LUN\n".repeat(100)
    );
    let errors = parse(&source).unwrap_err();
    assert_eq!(errors.len(), 101);
    assert!(errors[0].message.ends_with("± 0°"));
    assert!(errors.iter().map(|e| e.message.len()).sum::<usize>() < source.len());
}

#[test]
fn chart_numbers_are_explicit_and_contextual() {
    let chart = parse(
        "chart as A\n  number 1\n  SUN 10\nend\nchart as B\n  SUN 20\nend\n\
         chart as C\n  number 3\nend",
    )
    .unwrap();
    assert_eq!(chart.wheels[0].number, Some(1));
    assert_eq!(chart.wheels[1].number, None);
    assert_eq!(chart.wheels[2].number, Some(3));
    // The word is contextual: an ID named 'number' is still valid.
    parse("chart as number\nend").unwrap();
}

#[test]
fn chart_number_value_errors_point_at_the_token() {
    for (value, column) in [("0", 10), ("5", 10), ("two", 10), ("1.5", 10)] {
        assert_errors(
            &format!("chart as A\n  number {value}\nend"),
            &[(2, column, "chart number must be between 1 and 4")],
        );
    }
}

#[test]
fn duplicate_chart_numbers_point_at_the_second_occurrence() {
    assert_errors(
        "chart as A\n  number 2\nend\nchart as B\n  number 2\nend",
        &[(5, 3, "duplicate chart number 2 (first defined on line 2)")],
    );
}

#[test]
fn density_legend_and_switch_settings_parse() {
    let chart = parse(
        "settings\n  density compact\n  legend off\n  cusp-degrees off\n  retrograde on\n  degrees off\n  aspect-numbers on\nend\n\
         chart as A\n  cusp-degrees on\n  retrograde off\n  degrees on\nend",
    )
    .unwrap();
    assert_eq!(chart.settings.density, Some(Density::Compact));
    assert_eq!(chart.settings.legend, Some(false));
    assert_eq!(chart.settings.cusp_degrees, Some(false));
    assert_eq!(chart.settings.retrograde, Some(true));
    assert_eq!(chart.settings.degrees, Some(false));
    assert_eq!(chart.settings.aspect_numbers, Some(true));
    assert_eq!(chart.wheels[0].display.cusp_degrees, Some(true));
    assert_eq!(chart.wheels[0].display.retrograde, Some(false));
    assert_eq!(chart.wheels[0].display.degrees, Some(true));
}

#[test]
fn density_legend_and_settings_duplicates_are_reported() {
    assert_errors(
        "settings\ndensity loose\nend\nchart",
        &[(2, 9, "expected 'dense' or 'compact'")],
    );
    assert_errors(
        "settings\nlegend maybe\nend\nchart",
        &[(2, 8, "expected 'on' or 'off'")],
    );
    assert_errors(
        "settings\ndensity dense\ndensity compact\nend\nchart",
        &[(
            3,
            1,
            "duplicate setting 'density' (first defined on line 2)",
        )],
    );
    assert_errors(
        "settings\nlegend on\nlegend off\nend\nchart",
        &[(3, 1, "duplicate setting 'legend' (first defined on line 2)")],
    );
    assert_errors(
        "settings\naspect-numbers on\naspect-numbers off\nend\nchart",
        &[(
            3,
            1,
            "duplicate setting 'aspect-numbers' (first defined on line 2)",
        )],
    );
}
