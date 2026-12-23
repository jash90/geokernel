//! Charts whose rows have colours of their own.

use super::*;

/// A chart of `rows` sticks or bars, each in its own colour, over ten units.
fn coloured_rows(command: &str, rows: usize) -> Workbench {
    let tags: String = (1..=rows)
        .map(|row| {
            let (r, g) = (row % 256, row / 256);
            format!(r#"<tag key="barColor" barNumber="{row}" value="rgba({r},{g},0,1.0)"/>"#)
        })
        .collect();
    let file = format!(
        r#"<geogebra format="5.0"><construction>
<expression label="xs" exp="Sequence(-5 + 10 k / {rows}, k, 1, {rows})"/>
<element type="list" label="xs"><show object="false" label="false"/></element>
<expression label="ys" exp="Sequence(1 + k / {rows}, k, 1, {rows})"/>
<element type="list" label="ys"><show object="false" label="false"/></element>
<command name="{command}"><input a0="xs" a1="ys"/><output a0="chart"/></command>
<element type="numeric" label="chart"><value val="0"/><show object="true" label="false"/>
<objColor r="153" g="51" b="0" alpha="0.1"/><tags>{tags}</tags></element>
</construction></geogebra>"#
    );
    let mut document = Workbench::default();
    document.load_bytes(file.as_bytes(), "chart").unwrap();
    document
}

#[test]
fn a_chart_of_differently_coloured_rows_stays_within_the_budget() {
    for (command, rows) in [
        ("StickGraph", 2_000),
        ("StickGraph", 10_000),
        ("BarChart", 10_000),
    ] {
        let mut w = Window::of(coloured_rows(command, rows), String::new());
        let c = w.app.wb.construction();
        let chart = c.chart(c.id("chart").unwrap()).unwrap();
        assert_eq!(chart.parts(), rows);
        let counts = w.settled(1);
        println!("{command} of {rows} coloured rows: {counts:?}");
        assert_eq!(counts.raster_quads, 1, "{counts:?}");
        assert!(
            counts.allocs <= 220 && counts.bytes <= 650_000,
            "{counts:?}"
        );
        let builds = crate::draw::charts::builds();
        w.frames(3);
        assert_eq!(crate::draw::charts::builds(), builds, "{command} {rows}");
    }
}
