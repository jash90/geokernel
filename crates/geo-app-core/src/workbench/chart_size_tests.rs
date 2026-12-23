//! Charts of more parts than a saved file has room for.

use super::chart_parts_tests::{bar_chart, color_tags, opened, saved};
use super::Workbench;

/// More parts than the 200,000 items of a file.
const MANY: usize = 250_000;

fn numbers(count: usize) -> String {
    format!("Sequence(k, k, 1, {count})")
}

fn sticks(count: usize) -> String {
    format!("StickGraph({}, {})", numbers(count), numbers(count))
}

/// The random numbers of the document, `s` with an operation around it.
fn drawn(wb: &Workbench) -> [geo_kernel::Value; 2] {
    let c = wb.construction();
    ["r", "s"].map(|label| c.value(c.id(label).unwrap()))
}

fn pie(count: usize) -> Workbench {
    Workbench::from_script(&format!("L = {{1, 2}}\np = PieChart({})", numbers(count))).unwrap()
}

/// A pie has the colours of the palette without naming them.
#[test]
fn a_large_pie_that_takes_the_place_of_another_can_be_saved() {
    let mut wb = pie(MANY);
    let line = format!("p = PieChart({}, (1, 1), 2)", numbers(MANY));
    wb.run_line(&line).unwrap();
    assert_eq!(wb.saved_style("p"), None);
    let id = wb.construction.id("p").unwrap();
    let parts = wb.construction.appearance(id).parts.clone();
    assert!(parts.unwrap_or_default().is_empty());
    assert_eq!(
        opened(&wb.export_ggb(None).unwrap()).construction.len(),
        wb.construction.len()
    );
}

#[test]
fn a_chart_with_more_colors_than_a_file_can_hold_is_refused() {
    let mut wb = pie(MANY);
    wb.run_line("r = random()").unwrap();
    wb.run_line("s = 2 random()").unwrap();
    wb.run_line("M = {1, 2}").unwrap();
    assert!(wb.undo());
    let numbers = drawn(&wb);
    let rebuilds = wb.rebuilds();
    let state = |wb: &Workbench| {
        (
            wb.snapshot_text(),
            wb.export_ggb(None).unwrap(),
            wb.undo_depth(),
        )
    };
    let before = state(&wb);
    let refused = Err("object appearance is too large".to_owned());
    assert_eq!(wb.run_line(&format!("p = {}", sticks(MANY))), refused);
    assert_eq!(drawn(&wb), numbers);
    assert_eq!((wb.rebuilds(), &wb.notice), (rebuilds, &None));
    assert!(state(&wb) == before);
    assert_eq!(wb.saved_style("p"), None);
    assert!(wb.redo());
    // As many colours as a file has room for are kept.
    let mut wb = pie(100_000);
    wb.run_line(&format!("p = {}", sticks(100_000))).unwrap();
    assert_eq!(saved(&wb)["p"].len(), 100_000);
}

#[test]
fn a_cell_refuses_such_a_chart_too() {
    let address = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    let mut wb = Workbench::default();
    wb.edit_spreadsheet_cell(address, &format!("=PieChart({})", numbers(MANY)))
        .unwrap();
    wb.run_line("r = random()").unwrap();
    wb.run_line("s = 2 random()").unwrap();
    let numbers = drawn(&wb);
    let before = (wb.snapshot_text(), wb.export_ggb(None).unwrap());
    let sticks = format!("={}", sticks(MANY));
    let refused = Err("object appearance is too large".to_owned());
    assert_eq!(wb.edit_spreadsheet_cell(address, &sticks), refused);
    assert_eq!(drawn(&wb), numbers);
    assert!((wb.snapshot_text(), wb.export_ggb(None).unwrap()) == before);
}

/// The colours of the bars that a slice has anyway are not named either.
#[test]
fn a_pie_keeps_the_colors_that_are_not_its_own() {
    let slice = geo_kernel::algo::charts::Pie::slice_color;
    let mut wb = opened(bar_chart(3, &color_tags(1..=3)).as_bytes());
    wb.run_line("bars = PieChart({1, 2, 3})").unwrap();
    let id = wb.construction.id("bars").unwrap();
    let kept = wb.construction.appearance(id).parts.clone().unwrap();
    let colors: Vec<_> = kept
        .iter()
        .map(|(&part, style)| (part, style.color))
        .collect();
    let all = saved(&wb)["bars"].len();
    assert_eq!((colors.len(), all), (3, 3), "{colors:?}");
    // A bar chart made of a pie names the palette, and a pie of it does not.
    wb.run_line("q = PieChart({1, 2, 3})").unwrap();
    wb.run_line("q = BarChart({1, 2, 3}, {1, 2, 3})").unwrap();
    let id = wb.construction.id("q").unwrap();
    let named = wb.construction.appearance(id).parts.clone().unwrap();
    assert_eq!(named[&1].color, Some(slice(0)));
    wb.run_line("q = PieChart({1, 2, 3})").unwrap();
    let id = wb.construction.id("q").unwrap();
    let parts = wb.construction.appearance(id).parts.clone();
    assert!(parts.unwrap_or_default().is_empty());
}
