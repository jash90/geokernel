//! The bars and slices of a chart in the properties window: the buttons that
//! choose one (`ColorPanel.addSelectionBar`, `FillingPanelD.addSelectionBar`),
//! and what the fields of the two tabs then show and change.

use super::property_window::{click_label, click_tab, offered, open, reopened, settle, type_into};
use super::*;
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::NodeT;
use geo_app_core::properties::{Dialog, Field, Tab};
use Field::{Color, FillOpacity, FillSymbol, FillType, HatchAngle, HatchDistance};

const BARS: &str = "chart = BarChart({1, 2, 3}, {4, 5, 6})";
const ALL_BARS: &str = "Wszystkie kolumny";

/// The buttons that are built, each with whether it is pressed.
fn buttons(h: &Harness<'_, App>) -> Vec<(String, bool)> {
    let part = |label: &str| {
        let starts = [
            "Wszystkie kolumny",
            "Wszystkie wycinki",
            "Kolumna ",
            "Wycinek ",
        ];
        starts.iter().any(|start| label.starts_with(start))
    };
    h.query_all_by_role(Role::Button)
        .filter_map(|node| {
            let node = node.accesskit_node();
            let label = node.label().filter(|label| part(label))?;
            Some((label, node.toggled() == Some(Toggled::True)))
        })
        .collect()
}

fn pressed(h: &Harness<'_, App>) -> Vec<String> {
    let pressed = buttons(h).into_iter().filter(|(_, pressed)| *pressed);
    pressed.map(|(label, _)| label).collect()
}

/// The properties of all `labels` in one window.
fn open_all(h: &mut Harness<'_, App>, labels: &[&str]) {
    let wb = &h.state().wb;
    let ids = labels
        .iter()
        .map(|label| wb.construction().id(label).unwrap());
    let dialog = Dialog::open(wb, ids);
    h.state_mut().properties = dialog;
    h.run();
}

/// Chooses a pattern from the list.
fn fill(h: &mut Harness<'_, App>, pattern: &str) {
    click_label(h, FillType.label());
    h.get_by_role_and_label(Role::Button, pattern)
        .scroll_to_me();
    settle(h);
    h.get_by_role_and_label(Role::Button, pattern).click();
    settle(h);
}

fn value(wb: &Workbench, field: Field, part: usize) -> String {
    let id = wb.construction().id("chart").unwrap();
    wb.chart_part_value(id, field, part)
}

#[test]
fn a_chart_has_a_button_for_each_of_its_parts() {
    let bars = ["Zaznaczona kolumna", ALL_BARS, "Kolumna"];
    let slices = ["Zaznaczony wycinek", "Wszystkie wycinki", "Wycinek"];
    for (command, [title, all, one]) in [
        ("BarChart({1, 2, 3}, {4, 5, 6})", bars),
        ("StickGraph({1, 2, 3}, {4, 5, 6})", bars),
        ("StepGraph({1, 2, 3}, {4, 5, 6})", bars),
        ("PieChart({1, 2, 3}, (4, 0), 2)", slices),
    ] {
        let mut h = harness(&format!("chart = {command}"));
        let c = h.state().wb.construction();
        let count = c.chart(c.id("chart").unwrap()).unwrap().parts();
        assert!(count > 1, "{command}");
        let mut expected = vec![(all.to_owned(), true)];
        expected.extend((1..=count).map(|part| (format!("{one} {part}"), false)));
        open(&mut h, "chart");
        assert_eq!(buttons(&h), [], "{command}");
        for tab in [Tab::Color, Tab::Style] {
            click_tab(&mut h, tab);
            assert!(h.query_by_label(title).is_some(), "{command} {tab:?}");
            assert_eq!(buttons(&h), expected, "{command} {tab:?}");
        }
    }
}

#[test]
fn other_objects_have_no_buttons_for_parts() {
    let mut h = harness(&format!(
        "{BARS}\nhistogram = Histogram({{0, 1, 2}}, {{3, 4}})\n\
         q = Polygon((0, 0), (1, 0), (0, 1))"
    ));
    for labels in [
        &["histogram"][..],
        &["q"],
        &["chart", "q"],
        &["chart", "histogram"],
    ] {
        open_all(&mut h, labels);
        for tab in [Tab::Color, Tab::Style] {
            click_tab(&mut h, tab);
            assert_eq!(buttons(&h), [], "{labels:?} {tab:?}");
        }
    }
}

#[test]
fn several_charts_offer_the_parts_that_each_of_them_has() {
    let mut h = harness(&format!("{BARS}\nother = BarChart({{1, 2}}, {{3, 4}})"));
    open_all(&mut h, &["chart", "other"]);
    click_tab(&mut h, Tab::Color);
    let labels: Vec<_> = buttons(&h).into_iter().map(|(label, _)| label).collect();
    assert_eq!(labels, [ALL_BARS, "Kolumna 1", "Kolumna 2"]);
    click_label(&mut h, "Kolumna 2");
    type_into(&mut h, FillOpacity.label(), "35");
    let wb = &h.state().wb;
    assert_eq!(wb.undo_depth().0, 1);
    for label in ["chart", "other"] {
        let id = wb.construction().id(label).unwrap();
        assert_eq!(wb.chart_part_value(id, FillOpacity, 2), "35", "{label}");
        assert_ne!(wb.chart_part_value(id, FillOpacity, 1), "35", "{label}");
    }
}

#[test]
fn the_color_and_the_style_tab_each_keep_a_part_of_their_own() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Color);
    click_label(&mut h, "Kolumna 2");
    assert_eq!(pressed(&h), ["Kolumna 2"]);
    click_tab(&mut h, Tab::Style);
    assert_eq!(pressed(&h), [ALL_BARS]);
    click_label(&mut h, "Kolumna 3");
    click_tab(&mut h, Tab::Color);
    assert_eq!(pressed(&h), ["Kolumna 2"]);
    click_tab(&mut h, Tab::Style);
    assert_eq!(pressed(&h), ["Kolumna 3"]);
}

#[test]
fn the_fields_show_the_pattern_of_the_chosen_part() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Style);
    let shown = |h: &Harness<'_, App>| {
        [HatchAngle, HatchDistance, FillSymbol].map(|field| offered(h, field))
    };
    click_label(&mut h, "Kolumna 2");
    assert_eq!(shown(&h), [false, false, false]);
    fill(&mut h, "Kreskowanie");
    assert_eq!(shown(&h), [true, true, false]);
    type_into(&mut h, HatchAngle.label(), "30");
    click_label(&mut h, "Kolumna 3");
    assert_eq!(shown(&h), [false, false, false]);
    fill(&mut h, "Symbole");
    assert_eq!(shown(&h), [false, true, true]);
    click_label(&mut h, ALL_BARS);
    assert_eq!(shown(&h), [false, false, false]);
    click_label(&mut h, "Kolumna 2");
    assert_eq!(shown(&h), [true, true, false]);
    let angle = h.get_by_label(HatchAngle.label());
    assert_eq!(angle.accesskit_node().value().as_deref(), Some("30"));
    // Undo takes back the symbols, the angle and the hatching.
    for left in [[true, true, false], [true, true, false], [false; 3]] {
        click_label(&mut h, "Cofnij zmianę");
        assert_eq!(shown(&h), left);
    }
}

#[test]
fn a_part_keeps_what_the_window_gave_it() {
    let mut h = harness(BARS);
    let before = [Color, FillOpacity, FillType].map(|field| value(&h.state().wb, field, 0));
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Color);
    click_label(&mut h, "Kolumna 2");
    type_into(&mut h, Color.label(), "#123456");
    type_into(&mut h, FillOpacity.label(), "40");
    click_tab(&mut h, Tab::Style);
    click_label(&mut h, "Kolumna 2");
    fill(&mut h, geo_app_core::properties::IMAGE_FILL);
    let picture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/ggb-harness/cases/editor_tools/fixture.png");
    type_into(&mut h, "Plik wypełnienia", picture.to_str().unwrap());
    assert_eq!(h.state().properties.as_ref().unwrap().error, None);
    assert_eq!(h.state().wb.undo_depth().0, 3);
    let [native, archive] = reopened(&h.state().wb);
    for wb in [&h.state().wb, &native, &archive] {
        let of = |part| [Color, FillOpacity, FillType].map(|field| value(wb, field, part));
        assert_eq!(of(2), ["#123456", "40", "9"]);
        for part in [0, 1, 3] {
            assert_eq!(of(part), before, "{part}");
        }
    }
}

#[test]
fn a_pattern_for_all_parts_takes_away_the_ones_of_single_parts() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Style);
    click_label(&mut h, "Kolumna 2");
    fill(&mut h, "Kreskowanie");
    assert_eq!(value(&h.state().wb, FillType, 2), "1");
    click_label(&mut h, ALL_BARS);
    // The chart itself is plain already.
    assert_eq!(value(&h.state().wb, FillType, 0), "0");
    fill(&mut h, "Standardowe");
    assert_eq!(value(&h.state().wb, FillType, 2), "0");
    assert_eq!(h.state().wb.undo_depth().0, 2);
}

#[test]
fn a_typed_value_goes_to_the_part_it_was_typed_for() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Style);
    for bar in ["Kolumna 2", "Kolumna 3"] {
        click_label(&mut h, bar);
        fill(&mut h, "Kreskowanie");
    }
    h.get_by_label(HatchAngle.label()).focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.input_mut().events.push(Event::Text("30".into()));
    h.run();
    click_label(&mut h, "Kolumna 2");
    assert_eq!(pressed(&h), ["Kolumna 2"]);
    let angles = [2, 3].map(|part| value(&h.state().wb, HatchAngle, part));
    assert_eq!(angles, ["45", "30"]);
    let angle = h.get_by_label(HatchAngle.label());
    assert_eq!(angle.accesskit_node().value().as_deref(), Some("45"));
}

#[test]
fn a_chart_that_loses_the_chosen_part_shows_all_parts() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Style);
    click_label(&mut h, "Kolumna 3");
    fill(&mut h, "Kreskowanie");
    click_tab(&mut h, Field::Definition.tab());
    type_into(
        &mut h,
        Field::Definition.label(),
        "BarChart({1, 2}, {4, 5})",
    );
    click_tab(&mut h, Tab::Style);
    assert_eq!(pressed(&h), [ALL_BARS]);
    assert!(!offered(&h, HatchAngle));
    fill(&mut h, "Kropki");
    assert_eq!(value(&h.state().wb, FillType, 0), "4");
}

/// `GridLayout(0, 3)` gives every button the width of the widest one.
#[test]
fn the_buttons_stand_in_three_equal_columns() {
    let mut h = harness(BARS);
    open(&mut h, "chart");
    // With the text sizes of the program the first button is the widest.
    crate::theme::apply(&h.ctx);
    settle(&mut h);
    for tab in [Tab::Color, Tab::Style] {
        click_tab(&mut h, tab);
        let rect = |label| h.get_by_role_and_label(Role::Button, label).rect();
        let first_row = [ALL_BARS, "Kolumna 1", "Kolumna 2"].map(rect);
        let below = rect("Kolumna 3");
        for button in first_row {
            assert_eq!(button.size(), below.size(), "{tab:?}");
            assert_eq!(button.top(), first_row[0].top(), "{tab:?}");
        }
        assert_eq!(below.left(), first_row[0].left(), "{tab:?}");
        assert!(below.top() >= first_row[0].bottom(), "{tab:?}");
    }
}

#[test]
fn a_chart_of_many_parts_builds_only_the_buttons_in_view() {
    let mut h = harness("chart = BarChart(Sequence(k, k, 1, 10000), Sequence(1, k, 1, 10000))");
    open(&mut h, "chart");
    click_tab(&mut h, Tab::Color);
    let built = buttons(&h);
    assert!((4..60).contains(&built.len()), "{}", built.len());
    // The keyboard gets to the rows below.
    let last = built.last().unwrap().0.clone();
    h.get_by_label(&last).focus();
    settle(&mut h);
    assert_ne!(buttons(&h).last().unwrap().0, last);
}
