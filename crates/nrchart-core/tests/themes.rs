use nrchart_core::{
    parse, render, render_chart, render_chart_with_theme, render_with_options,
    theme::{self, Chord, Theme},
    Chart, RenderOptions,
};

const HOUSES: &str = include_str!("../../../examples/houses.nrchart");
const BUILT_IN: [(&str, Theme); 6] = [
    ("neoregul", theme::NEOREGUL),
    ("neoregul-light", theme::NEOREGUL_LIGHT),
    ("neoregul-gold", theme::NEOREGUL_GOLD),
    ("classic", theme::CLASSIC),
    ("slate", theme::SLATE),
    ("ink", theme::INK),
];

fn view_box(chart: &Chart, theme: &Theme) -> String {
    let svg = render_chart_with_theme(chart, theme).unwrap();
    let (_, rest) = svg.split_once("viewBox=\"").unwrap();
    rest.split_once('"').unwrap().0.to_owned()
}

#[test]
fn built_in_names_resolve_and_match_the_listed_order() {
    for (name, expected) in BUILT_IN {
        assert_eq!(theme::builtin(name), Some(&expected));
        assert_eq!(
            theme::builtin(&name.to_ascii_uppercase()),
            theme::builtin(name)
        );
        let source = format!("settings\ntheme {name} %% comment\nend\nchart");
        assert_eq!(
            render(&source).unwrap(),
            render_chart_with_theme(&parse("chart").unwrap(), &expected).unwrap()
        );
    }
    let names = BUILT_IN.map(|(name, _)| name);
    assert_eq!(
        theme::NAMES,
        format!("{} or {}", names[..5].join(", "), names[5])
    );
}

#[test]
fn removed_themes_are_unknown() {
    for name in ["iris", "eclipse"] {
        assert!(theme::builtin(name).is_none());
        let message = format!("unknown theme '{name}'; expected {}", theme::NAMES);
        let error = render(&format!("settings\ntheme {name}\nend\nchart")).unwrap_err();
        assert_eq!((error[0].line, error[0].column), (2, 7));
        assert_eq!(error[0].message, message);
        let options = RenderOptions {
            theme: Some(name.into()),
        };
        let error = render_with_options("chart", &options).unwrap_err();
        assert_eq!((error[0].line, error[0].column), (0, 0));
        assert_eq!(error[0].message, message);
        // The names are no longer reserved.
        render(&format!("chart as {name}\nend")).unwrap();
    }
}

#[test]
fn built_in_themes_are_standalone() {
    for (name, theme) in BUILT_IN {
        assert!(!format!("{theme:?}").contains("var("), "{name}");
        assert!(theme.document_accents, "{name}");
        assert_eq!(
            theme.house_frame,
            name.starts_with("neoregul") && name != "neoregul-gold"
        );
    }
}

#[test]
fn custom_theme_replaces_the_document_theme() {
    const CUSTOM: Theme = Theme {
        disc: "var(--disc)",
        aspect_soft: Chord {
            color: "#123456",
            dash: Some("4 2"),
        },
        document_accents: false,
        ..theme::NEOREGUL
    };
    let source = "settings\ntheme ink\nend\nchart\naccent #112233\nSUN 0\nLUN 120\naspects A\nSUN -120- LUN\nend";
    let mut chart = parse(source).unwrap();
    let svg = render_chart_with_theme(&chart, &CUSTOM).unwrap();
    assert!(svg.contains(r#"fill="var(--disc)""#));
    assert!(svg.contains("#123456") && svg.contains(r#"stroke-dasharray="4 2""#));
    assert!(svg.contains(theme::NEOREGUL.band));
    assert!(!svg.contains("#112233"));
    assert!(render_chart(&chart).unwrap().contains("#112233"));

    chart.settings.theme = Some("missing".into());
    assert_eq!(render_chart_with_theme(&chart, &CUSTOM).unwrap(), svg);
    assert!(render_chart(&chart).is_err());

    chart.wheels.clear();
    assert_eq!(
        render_chart_with_theme(&chart, &CUSTOM).unwrap_err()[0].message,
        "expected one to four wheels"
    );
}

#[test]
fn house_frame_keeps_one_view_box() {
    for labels in [true, false] {
        let mut with = parse(HOUSES).unwrap();
        with.settings.labels = Some(labels);
        let mut without = with.clone();
        without.settings.houses = Some(false);
        without.settings.angles = Some(false);
        let mut empty = parse("chart").unwrap();
        empty.settings.labels = Some(labels);
        for theme in [theme::NEOREGUL, theme::NEOREGUL_LIGHT] {
            let expected = view_box(&with, &theme);
            assert_eq!(expected, view_box(&with, &theme::NEOREGUL_GOLD));
            assert_eq!(expected, view_box(&without, &theme));
            assert_eq!(expected, view_box(&empty, &theme));
        }
        assert_eq!(view_box(&without, &theme::NEOREGUL_GOLD), "0 0 600 600");
    }
}

#[test]
fn house_frame_leaves_several_charts_unchanged() {
    let chart = parse("chart as A\nSUN 0\nend\nchart as B\nSUN 90\nend").unwrap();
    assert_eq!(
        view_box(&chart, &theme::NEOREGUL),
        view_box(&chart, &theme::NEOREGUL_GOLD)
    );
}
