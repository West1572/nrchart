use nrchart_core::render;

fn charts(count: usize, density: &str, legend: &str) -> String {
    let mut source = format!("settings\n  density {density}\n  legend {legend}\nend\n");
    for (index, id) in ["A", "B", "C", "D"].into_iter().take(count).enumerate() {
        source.push_str(&format!(
            "chart \"Chart {index}\" as {id}\n  SUN {}\nend\n",
            index * 30
        ));
    }
    source
}

#[test]
fn density_profiles_and_canvas_only_scales() {
    let dense = render(&charts(1, "dense", "off")).unwrap();
    assert!(dense.starts_with(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-84 -84 768 768\" width=\"768\" height=\"768\">"
    ));
    let compact = render(&charts(1, "compact", "off")).unwrap();
    assert!(compact.starts_with(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"44 44 512 512\" width=\"512\" height=\"512\">"
    ));
    let scaled =
        render(&charts(1, "compact", "off").replace("legend off", "legend off\n  canvas 900"))
            .unwrap();
    assert!(scaled.contains("viewBox=\"44 44 512 512\" width=\"900\" height=\"900\""));
    assert_eq!(
        compact.split_once(">").unwrap().1,
        scaled.split_once(">").unwrap().1
    );
}

#[test]
fn unnumbered_dense_single_has_no_ring_number_or_legend() {
    let plain = render("settings\n  density dense\nend\nchart\n  SUN 10").unwrap();
    assert!(plain.contains("viewBox=\"-84 -84 768 768\" width=\"768\" height=\"768\""));
    assert!(!plain.contains("id=\"legend\""));
    assert!(!plain.contains("r=\"10\" fill=\"#FFCE64\""));

    let numbered =
        render("settings\n  density dense\nend\nchart as A\n  number 1\n  SUN 10\nend").unwrap();
    assert!(numbered.contains("viewBox=\"-84 -84 768 806\" width=\"768\" height=\"806\""));
    assert!(numbered.contains("id=\"legend\""));
    assert!(numbered.contains("r=\"10\" fill=\"#FFCE64\""));
}

#[test]
fn source_order_remains_outermost_first() {
    let svg = render(&charts(4, "dense", "off")).unwrap();
    for (number, radius) in [(1, "302"), (2, "268.5"), (3, "235"), (4, "201.5")] {
        let group = format!("id=\"ring-{number}\"");
        let start = svg.find(&group).unwrap();
        let end = svg[start..].find("</g>").unwrap() + start;
        assert!(svg[start..end].contains(&format!("r=\"{radius}\"")));
    }
}

#[test]
fn explicit_numbers_keep_badges_and_theme_colours() {
    let svg = render(
        "settings\n  legend off\nend\n\
         chart \"A\" as A\n  number 1\n  SUN 10\nend\n\
         chart \"C\" as C\n  number 3\n  SUN 20\nend",
    )
    .unwrap();
    assert!(svg.contains("id=\"ring-1\" stroke=\"#FFCE64\""));
    assert!(svg.contains("id=\"ring-3\" stroke=\"#69DCD9\""));
    assert!(svg.contains("id=\"planets-1\" fill=\"none\" stroke=\"#FFCE64\""));
    assert!(svg.contains("id=\"planets-3\" fill=\"none\" stroke=\"#69DCD9\""));
    assert!(!svg.contains("id=\"ring-2\""));
    assert!(svg.contains(">3</text>"));

    let accented = render(
        "settings\n  density dense\n  legend off\nend\n\
         chart \"C\" as C\n  number 3\n  accent #123456\n  SUN 20\nend",
    )
    .unwrap();
    assert!(accented.contains("r=\"10\" fill=\"#123456\""));
    assert!(!accented.contains("id=\"ring-3\""));
}

#[test]
fn unnumbered_charts_take_the_lowest_free_numbers() {
    let svg = render(
        "settings\n  legend off\nend\n\
         chart \"A\" as A\n  SUN 10\nend\n\
         chart \"B\" as B\n  number 1\n  SUN 20\nend",
    )
    .unwrap();
    assert!(svg.contains("id=\"ring-2\" stroke=\"#BFACFF\""));
    assert!(svg.contains("id=\"ring-1\" stroke=\"#FFCE64\""));
    let first = svg.find("id=\"ring-2\"").unwrap();
    let second = svg.find("id=\"ring-1\"").unwrap();
    assert!(first < second, "source order remains outermost first");
}

#[test]
fn legend_changes_only_the_canvas() {
    let on = render(&charts(2, "dense", "on")).unwrap();
    let off = render(&charts(2, "dense", "off")).unwrap();
    assert!(on.contains("viewBox=\"-110 -110 820 880\" width=\"820\" height=\"880\""));
    assert!(off.contains("viewBox=\"-110 -110 820 820\" width=\"820\" height=\"820\""));
    assert!(on.contains("id=\"legend\""));
    assert!(!off.contains("id=\"legend\""));
    for element in ["r=\"346\"", "r=\"302\"", "r=\"168\""] {
        assert!(on.contains(element));
        assert!(off.contains(element));
    }
}

#[test]
fn cusp_degrees_and_retrograde_have_multi_defaults() {
    let single = "settings\n  density dense\n  legend off\n  angles off\nend\n\
        chart \"A\" as A\n  H1 0\n  H2 30\n  H3 60\n  H4 90\n  H5 120\n  H6 150\nend";
    assert!(render(single).unwrap().contains("<tspan"));
    assert!(
        !render(&single.replace("angles off", "angles off\n  cusp-degrees off"))
            .unwrap()
            .contains("<tspan")
    );

    let multiple = single.replace("  H6 150\nend", "  H6 150\nend\nchart \"B\" as B\nend");
    let svg = render(&multiple).unwrap();
    assert!(!svg.contains("<tspan"));
    assert!(svg.contains(">I</text>"));
    let with_degrees =
        render(&multiple.replace("angles off", "angles off\n  cusp-degrees on")).unwrap();
    assert!(with_degrees.contains("<tspan"));

    let four = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../spec/conformance/v0.5/valid/four.nrchart"
    ));
    assert!(!render(four).unwrap().contains(">R</text>"));
    let three = "chart as A\nend\nchart as B\nend\nchart as C\n  SUN 90 R\nend";
    assert!(render(three).unwrap().contains(">R</text>"));
}

#[test]
fn degrees_and_aspect_numbers_defaults_and_overrides() {
    let source = "settings\n  density dense\n  legend off\nend\n\
        chart as A\n  SUN 0 R\n  LUN 180\nend\n\
        chart as B\n  SUN 180 R\nend\n\
        aspects A\n  SUN -180- LUN\nend";
    let default = render(source).unwrap();
    assert!(!default.contains("°"));
    assert!(default.contains(">R</text>"));
    assert!(!default.contains("r=\"3\" fill="));
    assert!(default.contains("r=\"2.5\""));

    let off = render(&source.replace(
        "legend off",
        "legend off\n  degrees off\n  aspect-numbers off",
    ))
    .unwrap();
    assert_eq!(default, off);

    let on = render(&source.replace("legend off", "legend on\n  degrees on\n  aspect-numbers on"))
        .unwrap();
    assert!(on.contains("°"));
    assert!(on.contains("r=\"3\" fill="));

    let labels_off =
        render(&source.replace("legend off", "legend off\n  labels off\n  degrees on")).unwrap();
    assert!(!labels_off.contains("°"));
    assert!(labels_off.contains(">R</text>"));

    let single = render(
        "settings\n  aspect-numbers on\nend\nchart\n  SUN 0\n  LUN 180\naspects A\n  SUN -180- LUN\nend",
    )
    .unwrap();
    assert!(!single.contains("r=\"3\" fill="));
}

#[test]
fn single_density_keeps_single_houses_axes_colours_and_pointers() {
    for density in ["dense", "compact"] {
        let source = format!(
            "settings\n  density {density}\nend\nchart \"A\" as A\n  H1 0\n  H2 30\n  H3 60\n  H4 90\n  H5 120\n  H6 150\n  SUN 30 R\nend"
        );
        let svg = render(&source).unwrap();
        let aspect_radius = if density == "dense" { 213 } else { 137 };
        assert!(svg.contains(&format!("r=\"{aspect_radius}\"")));
        assert!(svg.contains("<g id=\"houses\" fill=\"none\">"));
        assert!(svg.contains("<line x1=\"300\" y1=\"300\""));
        assert!(svg.contains("id=\"planets\" fill=\"none\" stroke=\"#F9C06E\""));
        assert!(svg.contains(" Q "));
        assert!(svg.contains("<tspan"));
        assert!(!svg.contains("id=\"ring-1\""));
        assert!(!svg.contains("id=\"planets-1\""));
    }

    let off = render("settings\n  density compact\n  degrees off\nend\nchart\n  SUN 0 R").unwrap();
    assert!(!off.contains("°"));
    assert!(off.contains(">R</text>"));
}

#[test]
fn ten_planets_per_sign_in_four_charts_always_render_deterministically() {
    let bodies = [
        "SUN", "LUN", "MER", "VEN", "MAR", "JUP", "SAT", "URA", "NEP", "PLU",
    ];
    let mut source = String::from("settings\n  density compact\n  retrograde on\nend\n");
    for (chart, id) in ["A", "B", "C", "D"].into_iter().enumerate() {
        source.push_str(&format!("chart \"Chart {chart}\" as {id}\n"));
        for (index, body) in bodies.into_iter().enumerate() {
            source.push_str(&format!("  {body} {} R\n", chart * 30 + index));
        }
        source.push_str("end\n");
    }
    let first = render(&source).unwrap();
    let second = render(&source).unwrap();
    assert_eq!(first, second);
    assert!(!first.contains("°"));
    for number in 1..=4 {
        assert!(first.contains(&format!("id=\"planets-{number}\"")));
    }
}

#[test]
fn house_and_axis_text_uses_natural_width() {
    for density in ["dense", "compact"] {
        let mut source = format!("settings\ndensity {density}\ndegrees on\nend\nchart as A\nASC 16\nMC 107\nH1 0\nH2 30\nH3 60\nH4 90\nH5 120\nH6 150\nSUN 230\nend");
        for _ in 0..2 {
            let svg = render(&source).unwrap();
            for label in ["Asc", "Dsc", "MC", "IC", "II"] {
                let line = svg
                    .lines()
                    .find(|line| line.contains(&format!(">{label}<")))
                    .unwrap();
                assert!(
                    !line.contains("textLength") && !line.contains("lengthAdjust"),
                    "{line}"
                );
            }
            assert!(svg
                .lines()
                .any(|line| line.contains("textLength") && line.contains("20°00′")));
            source.push_str("\nchart as B\nend");
        }
    }
}

#[test]
fn multi_chart_canvas_respects_density_limits() {
    for count in [2, 4] {
        let dense = render(&charts(count, "dense", "off")).unwrap();
        let compact = render(&charts(count, "compact", "off")).unwrap();
        assert!(dense.contains("viewBox=\"-110 -110 820 820\" width=\"820\" height=\"820\""));
        assert!(compact.contains("viewBox=\"20 20 560 560\" width=\"560\" height=\"560\""));
    }
}
