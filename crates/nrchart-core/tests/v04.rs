use nrchart_core::{parse, render, Body, Diagnostic, Mode, Orientation};

fn errors(source: &str, expected: &[(usize, usize, &str)]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(l, c, m)| Diagnostic::new(l, c, m))
        .collect();
    assert_eq!(parse(source).unwrap_err(), expected, "{source}");
}

#[test]
fn blocks_and_references() {
    for (s, l, c, m) in [
        (
            "  natal",
            1,
            3,
            "'natal' is no longer supported; write 'chart' instead",
        ),
        ("settings\nend", 2, 4, "expected 'chart'"),
        (
            "chart\n chart",
            2,
            2,
            "the short form is allowed only for a single chart",
        ),
        (
            "chart\n settings\nend",
            2,
            2,
            "settings must appear once at most, before the chart",
        ),
        ("chart\n end", 2, 2, "unexpected 'end'"),
        (" settings\nchart", 1, 2, "expected 'end' for 'settings'"),
        (" chart as X", 1, 2, "expected 'end' for 'chart'"),
        ("chart\n aspects A", 2, 2, "expected 'end' for 'aspects'"),
        ("chart as 2x\nend", 1, 10, "invalid chart name '2x'"),
        ("chart as End\nend", 1, 10, "invalid chart name 'End'"),
        ("chart\naspects X\nend", 2, 9, "unknown chart 'X'"),
        (
            "settings\norient asc X\nend\nchart",
            2,
            12,
            "unknown chart 'X'",
        ),
        (
            "chart\naspects A\nend\n aspects a\nend",
            4,
            2,
            "duplicate aspect layer for 'A' (first defined on line 2)",
        ),
        (
            "chart\nSUN -90- MAR",
            2,
            5,
            "move this aspect into 'aspects A … end'",
        ),
        (
            "chart as b\n SUN -TRI- MAR\nend",
            2,
            6,
            "move this aspect into 'aspects B … end'",
        ),
        ("chart\nnode yes", 2, 6, "expected 'mean' or 'true'"),
        (
            "chart\nlilith true",
            2,
            8,
            "expected 'mean' or 'osculating'",
        ),
        (
            "chart\nnode true\n node mean",
            3,
            2,
            "duplicate setting 'node' (first defined on line 2)",
        ),
        (
            "chart\naspects A\n mode bad\nend",
            3,
            7,
            "expected 'manual', 'auto' or 'off'",
        ),
        (
            "chart\naspects A\nmode off\nmode manual\nend",
            4,
            1,
            "duplicate setting 'mode' (first defined on line 3)",
        ),
    ] {
        errors(s, &[(l, c, m)]);
    }
}

#[test]
fn settings_errors() {
    for (s, l, c, m) in [
        (" color red", 2, 2, "unknown setting 'color'"),
        (
            "theme ink\n theme neoregul-light",
            3,
            2,
            "duplicate setting 'theme' (first defined on line 2)",
        ),
        (
            "theme pink",
            2,
            7,
            "unknown theme 'pink'; expected neoregul, neoregul-light, neoregul-gold, classic, slate or ink",
        ),
        ("canvas 0", 2, 8, "canvas must be a positive integer"),
        ("canvas 1.5", 2, 8, "canvas must be a positive integer"),
        ("angles    %% comment", 2, 7, "expected 'on' or 'off'"),
        ("labels no", 2, 8, "expected 'on' or 'off'"),
        (
            "orient x",
            2,
            8,
            "expected 'orient aries' or 'orient asc [ID]'",
        ),
        (
            "orient aries A",
            2,
            14,
            "expected 'orient aries' or 'orient asc [ID]'",
        ),
        (
            "orient asc",
            2,
            8,
            "orient asc requires ASC or H1 in chart 'A'",
        ),
        ("kinds 45", 2, 7, "unknown aspect kind '45'"),
        ("kinds TRI 120", 2, 11, "duplicate aspect kind '120'"),
        ("kinds", 2, 6, "expected 'major', 'all' or an aspect kind"),
        (
            "orb TRI 1\n orb 120 2",
            3,
            2,
            "duplicate setting 'orb 120' (first defined on line 2)",
        ),
        (
            "orb all 15.0000000000000001",
            2,
            9,
            "orb must be between 0 and 15 degrees inclusive",
        ),
        (
            "orb all -1",
            2,
            9,
            "orb must be between 0 and 15 degrees inclusive",
        ),
        (
            "orb all",
            2,
            8,
            "orb must be between 0 and 15 degrees inclusive",
        ),
    ] {
        errors(&format!("settings\n{s}\nend\nchart"), &[(l, c, m)]);
    }
}

const GRID: &str = "chart\nH1 0\nH2 30\nH3 60\nH4 80\nH5 120\nH6 150";

#[test]
fn houses_and_angles() {
    let chart = parse(GRID).unwrap();
    let wheel = &chart.wheels[0];
    let h = wheel.houses.as_ref().unwrap();
    for n in 1..=6 {
        assert_eq!(
            h.cusp(n + 6).unwrap().degrees(),
            h.cusp(n).unwrap().degrees() + 180.
        );
    }
    assert!(wheel.asc.as_ref().unwrap().derived);
    assert_eq!(wheel.mc.as_ref().unwrap().longitude(), h.cusp(10).unwrap());
    assert_eq!(
        chart,
        parse(&format!("{GRID}\nH12 0\nH9 359\nH7 1\nH7 2")).unwrap()
    );
    let explicit = parse(&format!("{GRID}\nASC 12\nMC 17")).unwrap();
    assert_eq!(explicit.wheels[0].houses, wheel.houses);
    assert!(!explicit.wheels[0].asc.as_ref().unwrap().derived);
    parse("chart\nH1 240\nH2 270\nH3 300\nH4 330\nH5 0\nH6 59.99999999999999999999").unwrap();
    errors(
        "chart\nASC 1 R\nMC 2 R",
        &[
            (2, 7, "ASC cannot be retrograde"),
            (3, 6, "MC cannot be retrograde"),
        ],
    );
    errors(
        "chart\nASC 1\n asc 2",
        &[(3, 2, "duplicate angle 'ASC' (first defined on line 2)")],
    );
    errors(
        "chart\nH1 0\nH2 30\nH3 60\nH4 90\n H12 30",
        &[(6, 2, "missing houses H5, H6")],
    );
    errors(
        &format!("{GRID}\nH7 2 R"),
        &[(8, 6, "a house cusp cannot be retrograde")],
    );
    errors(
        &format!("{GRID}\n H5 10"),
        &[(8, 2, "duplicate house 'H5' (first defined on line 6)")],
    );
    errors(
        &GRID.replace("H3 60\nH4 80", "H4 80\n H3 60"),
        &[(
            5,
            2,
            "house 'H3' is declared after 'H4'; declare houses in order H1 to H6",
        )],
    );
    errors(
        &GRID.replace("H5 120", "H5 42"),
        &[(
            6,
            4,
            "cusp of 'H5' (12°00' Tau) does not follow 'H4' (20°00' Gem) in zodiac order",
        )],
    );
    errors(&GRID.replace("H2 30","H2 0"),&[(3,4,"cusp of 'H2' (0°00' Ari) coincides with 'H1' (0°00' Ari); every house must span more than 0°")]);
    errors(
        &GRID.replace("H6 150", "H6 180"),
        &[(
            7,
            4,
            "cusp of 'H6' must precede the derived cusp of 'H7' in zodiac order",
        )],
    );
}

#[test]
fn document_metadata() {
    let s="settings\ntitle \"\"\ntheme NeoRegul-Light\ncanvas 900\norient asc x_2\nhouses off\nangles off\nasc-dsc on\nmc-ic off\nlabels on\nend\nchart \"Anna\" as X_2\nhouse-system \"A %% & B\"\nnode true\nlilith osculating\nLilith 3 R\nASC 4 Leo\nend\naspects x_2\nmode auto\nend";
    let c = parse(s).unwrap();
    assert_eq!(c.settings.orient, Some(Orientation::Asc(0)));
    assert_eq!(c.settings.asc_dsc, Some(true));
    assert_eq!(c.settings.theme.as_deref(), Some("neoregul-light"));
    assert_eq!(c.wheels[0].title.as_deref(), Some("Anna"));
    assert_eq!(c.wheels[0].placements[0].body, Body::Lilith);
    assert_eq!(c.layers[0].mode, Some(Mode::Auto));
    let svg = render(s).unwrap();
    assert!(svg.contains("<title></title>"));
    assert!(svg.contains("width=\"900\" height=\"900\""));
    assert!(svg.contains("<desc>house-system A %% &amp; B, node true, lilith osculating</desc>"));
}

#[test]
fn policies_and_exact_decimal_orbs() {
    let s="settings\nkinds major\norb TRI 0\norb all 15\nend\nchart\nSUN 359\nMoon 123.50000000000000000001\nMAR 29\naspects A\nSUN -120- Moon\nMars -SSX- SUN\norb 120 4.50000000000000000001\norb all 0\nkinds 30\nend";
    let c = parse(s).unwrap();
    assert_eq!(c.layers[0].lines.len(), 2);
    assert_eq!(c.aspects.len(), 1);
    assert_eq!(c.aspects[0].id, 1);
    assert_eq!(c.aspects[0].from.body, Body::Mars);
    assert_eq!(c.aspects[0].to.body, Body::Sun);
    assert!(parse(&s.replace("kinds 30", "mode off"))
        .unwrap()
        .aspects
        .is_empty());
    errors(
        &s.replace("4.50000000000000000001", "4.5"),
        &[(
            11,
            5,
            "aspect 'SUN' -120- 'Moon' is 124.5° apart; expected 120° ± 4.5°",
        )],
    );
    errors(
        &s.replace("kinds 30", "mode auto"),
        &[
            (11, 5, "manual aspects are not allowed in mode auto"),
            (12, 6, "manual aspects are not allowed in mode auto"),
        ],
    );
}

#[test]
fn manual_diagnostics() {
    for (line, col, msg) in [
        (
            "SUN - 90 - MAR",
            5,
            "malformed aspect '-'; write it as -90-",
        ),
        ("SUN -XYZ- MAR", 5, "unknown aspect '-XYZ-'"),
        ("SUN -45- MAR", 5, "unknown aspect angle 45"),
        ("SUN -90-", 9, "expected body"),
        ("SUN -90- ASC", 10, "unknown body 'ASC'"),
        ("SUN -90- a.MAR", 10, "unknown body 'a.MAR'"),
        (
            "SUN -90- Moon",
            10,
            "aspect refers to 'Moon', which is not placed",
        ),
        ("SUN -90- Sun", 10, "aspect of 'SUN' with itself"),
        (
            "SUN -90- MAR",
            5,
            "aspect 'SUN' -90- 'MAR' is 37.5° apart; expected 90° ± 10°",
        ),
    ] {
        errors(
            &format!("chart\nSUN 0\nMAR 37.5\naspects A\n{line}\nend"),
            &[(5, col, msg)],
        );
    }
    errors(
        "chart\nSUN 0\nMAR 90\naspects A\nSUN -90- MAR\n Mars -TRI- Sun\nend",
        &[(
            6,
            2,
            "duplicate aspect 'Mars'–'Sun' (first defined on line 5)",
        )],
    );
}

#[test]
fn independent_endpoint_errors_survive_invalid_operators() {
    errors(
        "chart\nSUN 1\naspects A\n  SUN -XYZ- MAR\nMAR -0- a.LUN\nend",
        &[
            (4, 7, "unknown aspect '-XYZ-'"),
            (4, 13, "aspect refers to 'MAR', which is not placed"),
            (5, 1, "aspect refers to 'MAR', which is not placed"),
            (5, 9, "unknown body 'a.LUN'"),
        ],
    );
}

#[test]
fn exact_limits_and_ignored_cusps() {
    for kind in nrchart_core::AspectKind::ALL {
        for op in [kind.code().to_string(), kind.angle().to_string()] {
            let distance = if kind.angle() == 180 {
                170.0
            } else {
                f64::from(kind.angle()) + kind.orb()
            };
            let s=format!("chart\nSUN 0\nMAR {distance}\naspects A\nmode manual\nkinds all\nSUN -{op}- MAR\nend");
            assert_eq!(parse(&s).unwrap().aspects[0].kind, kind);
        }
    }
    parse("chart\nSUN 358\nMAR 31\naspects A\nSUN -30- MAR\nend").unwrap();
    assert!(parse("chart\nSUN 0\nMAR 33.0000000005\naspects A\nSUN -30- MAR\nend").is_err());
    for position in ["143.249999999999999999999", "23:14.999999999999999999 Leo"] {
        let s = GRID.replace("H6 150", &format!("H6 {position}"));
        let c = parse(&s).unwrap();
        let h = c.wheels[0].houses.as_ref().unwrap();
        assert_eq!(h.cusp(12).unwrap().minute(), 14);
    }
    errors(
        &format!("{GRID}\nH12 360"),
        &[(8, 5, "longitude 360 is out of range [0, 360)")],
    );
}

#[test]
fn orient_asc_accepts_an_erroneous_h1_or_asc_without_a_second_error() {
    errors(
        "settings\norient asc\nend\nchart\nH1 abc\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\n",
        &[(5, 4, "invalid position 'abc'")],
    );
    errors(
        "settings\norient asc\nend\nchart\nASC 0 R\n",
        &[(5, 7, "ASC cannot be retrograde")],
    );
}
