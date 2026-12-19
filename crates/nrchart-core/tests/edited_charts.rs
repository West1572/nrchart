use nrchart_core::{parse, render_chart, AspectKind, Chart, Diagnostic, Mode, Orientation};

const MANUAL: &str = "chart\nSUN 0\nMAR 90\naspects A\nSUN -90- MAR\nend";

#[test]
fn edited_manual_lines_are_checked_before_visibility() {
    for mode in [None, Some(Mode::Off)] {
        let mut chart = parse(MANUAL).unwrap();
        chart.layers[0].mode = mode;
        render_chart(&chart).unwrap();
        chart.layers[0].lines[0].kind = AspectKind::Conjunction;
        let error = &render_chart(&chart).unwrap_err()[0];
        assert_eq!((error.line, error.column), (5, 1));
        assert!(error.message.contains("90° apart"));
        let layer = &mut chart.layers[0];
        layer.lines[0].kind = AspectKind::Square;
        let mut reversed = layer.lines[0].clone();
        std::mem::swap(&mut reversed.from, &mut reversed.to);
        layer.lines.push(reversed);
        assert!(render_chart(&chart).unwrap_err()[0]
            .message
            .contains("duplicate"));
        chart.layers[0].lines.pop();
        let line = &mut chart.layers[0].lines[0];
        line.to = line.from;
        assert!(render_chart(&chart).unwrap_err()[0]
            .message
            .contains("same"));
    }
    let mut chart = parse(MANUAL).unwrap();
    chart.layers[0].mode = Some(Mode::Auto);
    assert!(render_chart(&chart).unwrap_err()[0]
        .message
        .contains("automatic"));
}

#[test]
fn edited_layers_keep_ordered_sides_and_unordered_slots() {
    let mut chart = parse("chart as A\nSUN 0\nend\nchart as B\nSUN 0\nend\naspects B and A\nmode off\nSUN -0- SUN\nend").unwrap();
    render_chart(&chart).unwrap();
    let line = &mut chart.layers[0].lines[0];
    std::mem::swap(&mut line.from, &mut line.to);
    assert_eq!(render_chart(&chart).unwrap_err()[0].line, 9);
    chart.layers[0].lines.clear();
    let mut second = chart.layers[0].clone();
    second.wheels.reverse();
    chart.layers.push(second);
    assert_eq!(
        render_chart(&chart).unwrap_err(),
        [Diagnostic::new(0, 0, "duplicate aspect layer")]
    );
}

#[test]
fn model_locations_require_a_source_line() {
    let check = |chart: &Chart| {
        let error = &render_chart(chart).unwrap_err()[0];
        assert_eq!((error.line, error.column), (0, 0));
    };
    check(&Chart::default());
    let mut chart = parse(MANUAL).unwrap();
    let duplicate = chart.wheels[0].placements[0].clone();
    chart.wheels[0].placements.push(duplicate);
    check(&chart);
    chart.wheels[0].placements.truncate(1);
    chart.layers[0].lines[0].line = 0;
    check(&chart);
}

#[test]
fn edited_orientation_uses_only_the_selected_wheel() {
    let mut chart = parse("chart as A\nASC 20\nend\nchart as B\nend").unwrap();
    chart.settings.orient = Some(Orientation::Asc(1));
    assert_eq!(
        render_chart(&chart).unwrap_err(),
        [Diagnostic::new(
            0,
            0,
            "orient asc requires ASC or H1 in chart 'B'"
        )]
    );
    let mut grid =
        parse("settings\norient asc\nend\nchart\nH1 15\nH2 45\nH3 75\nH4 105\nH5 135\nH6 165")
            .unwrap();
    let svg = render_chart(&grid).unwrap();
    grid.wheels[0].asc = None;
    assert_eq!(render_chart(&grid).unwrap(), svg);
}
