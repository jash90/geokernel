//! The tool Copy Visual Style between charts, against the files
//! `saved-chart-parts-027` and `saved-chart-parts-028` record.

use super::chart_parts_tests::{
    colored, edit, opened, recorded, restored, saved, set_number, tags_of,
};
use super::Workbench;
use geo_kernel::kernel::chart_parts::PartStyle;
use std::collections::BTreeMap;

/// The tags a recording has. The reference also writes an empty list for a
/// chart whose parts have no styles, the port writes none.
fn recorded_tags(case: u32) -> BTreeMap<String, Vec<String>> {
    let mut tags = tags_of(&recorded(case));
    tags.retain(|_, tags| !tags.is_empty());
    tags
}

/// The opacity of a part as the reference reads it, a float.
fn opaque(alpha: f32, style: PartStyle) -> PartStyle {
    PartStyle {
        alpha: Some(f64::from(alpha)),
        ..style
    }
}

fn hatched(fill: u8, angle: i32, distance: i32) -> PartStyle {
    PartStyle {
        fill: Some(fill),
        angle: Some(angle),
        distance: Some(distance),
        ..Default::default()
    }
}

fn styled(script: &str, charts: &[(&str, &[(u32, PartStyle)])]) -> Workbench {
    let mut wb = Workbench::from_script(script).unwrap();
    for (label, parts) in charts {
        let parts = parts.iter().cloned().collect();
        edit(&mut wb, label, |style| style.parts = Some(parts));
    }
    wb
}

/// The charts of the case 27 before the tool is used.
fn charts() -> Workbench {
    let gray = colored([7, 8, 9]);
    styled(
        "pie = PieChart({1, 2, 3, 4})\nbars = BarChart({1, 2, 3}, {2, 3, 4})\n\
         plain = BarChart({1, 2, 3, 4, 5}, {1, 1, 1, 1, 1})\n\
         slices = PieChart({1, 1, 1, 1, 1})\n\
         columns = BarChart({1, 2, 3, 4, 5}, {1, 2, 3, 2, 1})\n\
         cleared = PieChart({3, 2, 1})\nstick = StickGraph({1, 2, 3}, {2, 3, 1})",
        &[
            (
                "pie",
                &[
                    (2, opaque(0.3, colored([200, 10, 20]))),
                    (3, hatched(1, 45, 10)),
                ],
            ),
            (
                "bars",
                &[
                    (1, colored([10, 20, 30])),
                    (2, opaque(0.5, PartStyle::default())),
                ],
            ),
            (
                "slices",
                &[(2, opaque(0.7, hatched(6, 0, 20))), (5, colored([1, 2, 3]))],
            ),
            (
                "columns",
                &[(1, colored([4, 5, 6])), (5, colored([1, 2, 3]))],
            ),
            (
                "cleared",
                &[(1, gray.clone()), (3, opaque(0.2, gray.clone()))],
            ),
            ("stick", &[(1, gray.clone()), (2, gray.clone()), (3, gray)]),
        ],
    )
}

/// One use of the tool for each pair of a target and its source.
fn copy_styles(wb: &mut Workbench, pairs: &[(&str, &str)]) {
    for pair in pairs {
        let [target, source] = [pair.0, pair.1].map(|label| wb.construction.id(label).unwrap());
        wb.copy_visual_style(source, target);
    }
    wb.finish_style_edits();
}

#[test]
fn the_tool_copies_the_colors_of_the_parts_and_nothing_else_of_them() {
    let expected = recorded_tags(27);
    let file = charts().export_ggb(None).unwrap();
    for mut wb in [charts(), opened(&file)] {
        let before = saved(&wb);
        copy_styles(
            &mut wb,
            &[
                ("slices", "pie"),
                ("columns", "pie"),
                ("cleared", "plain"),
                ("stick", "bars"),
            ],
        );
        assert_eq!(saved(&wb), expected);
        assert_eq!(saved(&restored(&wb)), expected);
        assert!(wb.undo());
        assert_eq!(saved(&wb), before);
        assert!(wb.redo());
        assert_eq!(saved(&wb), expected);
    }
}

#[test]
fn an_undefined_bar_chart_gives_the_colors_of_the_bars_it_had() {
    let gray = [(1, colored([7, 8, 9]))];
    let mut wb = styled(
        "k = 1\nn = 2\ngone = BarChart({1, 2, 3}, {2, 3, 4}, k)\npie = PieChart({k, 2, 3})\n\
         bars = BarChart({1, 2, 3}, {2, 3, 4})\nfirst = BarChart({1, 2, 3}, {1, 1, 1})\n\
         second = BarChart({1, 2, 3}, {1, 2, 1})\n\
         few = BarChart(Sequence(i, i, 1, n), Sequence(i, i, 1, n))",
        &[
            ("gone", &[(3, colored([200, 10, 20]))]),
            (
                "bars",
                &[(1, colored([10, 20, 30])), (3, colored([40, 50, 60]))],
            ),
            ("first", &gray),
            ("second", &gray),
        ],
    );
    set_number(&mut wb, "k", -1.0);
    copy_styles(
        &mut wb,
        &[("first", "gone"), ("second", "pie"), ("few", "bars")],
    );
    set_number(&mut wb, "n", 3.0);
    let expected = recorded_tags(28);
    assert_eq!(saved(&wb), expected);
    assert_eq!(saved(&restored(&wb)), expected);
}

#[test]
fn another_object_and_colors_without_room_in_the_journal_leave_the_bars() {
    let bars = "BarChart(Sequence(i, i, 1, 500), Sequence(1, i, 1, 500))";
    let many: Vec<_> = (1..=460)
        .map(|part| (part, colored([200, 200, 200])))
        .collect();
    let mut wb = styled(
        &format!("k = 1\nmany = {bars}\nbars = {bars}"),
        &[("many", &many), ("bars", &[(1, colored([1, 2, 3]))])],
    );
    edit(&mut wb, "bars", |style| {
        style.caption = Some("x".repeat(4000))
    });
    let before = saved(&wb);
    for source in ["k", "many"] {
        copy_styles(&mut wb, &[("bars", source)]);
        assert_eq!(saved(&wb), before, "{source}");
        assert_eq!(saved(&restored(&wb)), before, "{source}");
    }
    edit(&mut wb, "bars", |style| style.caption = None);
    copy_styles(&mut wb, &[("bars", "many")]);
    assert_eq!(saved(&wb)["bars"], before["many"]);
}
