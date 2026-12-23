//! The styles of single bars and slices when a chart is defined again,
//! against the files `saved-chart-parts-013` to `-026` record.

use super::chart_parts_tests::{
    bar_chart, color_tags, colored, edit, opened, pictures, recorded, restored, saved, tags_of,
};
use super::Workbench;
use crate::chart_parts::Parts;
use geo_kernel::kernel::appearance::{SavedTag, SavedTags};
use geo_kernel::kernel::chart_parts::{ChartParts, PartStyle};

/// The style most of the cases give the second part of every chart.
pub(super) fn hatched() -> PartStyle {
    PartStyle {
        alpha: Some(0.5),
        distance: Some(10),
        angle: Some(45),
        fill: Some(1),
        ..colored([200, 10, 20])
    }
}

/// The document of a case with its styled charts, and the lines it runs then.
pub(super) fn styled(case: usize) -> (Workbench, Vec<String>) {
    let file = "/../../tools/ggb-harness/saved/saved.json";
    let json = std::fs::read(format!("{}{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&json).unwrap();
    let id = format!("saved-chart-parts-{case:03}");
    let cases = json["cases"].as_array().unwrap();
    let case = cases.iter().find(|case| case["id"] == id).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
    let script: Vec<_> = case["script"].as_array().unwrap().iter().collect();
    let script: Vec<_> = script.into_iter().map(text).collect();
    let mut wb = Workbench::from_script(&script.join("\n")).unwrap();
    let mut lines = Vec::new();
    for step in case["steps"].as_array().unwrap() {
        match step["action"].as_str().unwrap() {
            "style" => edit(&mut wb, &text(&step["label"]), |style| {
                let whole = step["bar_fill_type"] == "HATCH";
                let color = || colored([200, 10, 20]);
                let part = if whole { hatched() } else { color() };
                let bar = step["bar"].as_u64().unwrap() as u32;
                style.parts = Some([(bar, part)].into());
            }),
            // `copies` holds a document that was read again.
            "reopen" => {}
            "set_number" => lines.push(format!("{} = {}", text(&step["label"]), step["value"])),
            _ => lines.push(text(&step["input"])),
        }
    }
    (wb, lines)
}

/// The document as it is made, as a snapshot keeps it, as one did before the
/// parts had a record, and as a file does.
pub(super) fn copies(wb: Workbench) -> [Workbench; 4] {
    let back = restored(&wb);
    let mut older = restored(&wb);
    for label in saved(&wb).into_keys() {
        let c = older.construction();
        let class = geo_import::export::element_class(c.kind(c.id(&label).unwrap()));
        edit(&mut older, &label, |style| {
            let parts = style.parts.take().unwrap();
            style.saved_tags = Some(older_tags(class, &parts));
        });
    }
    let older = restored(&older);
    let file = opened(&wb.export_ggb(None).unwrap());
    [wb, back, older, file]
}

/// The tags an older snapshot kept for a chart whose parts have the styles
/// `parts`.
fn older_tags(class: &str, parts: &ChartParts) -> SavedTags {
    let tag = |name: &str, attributes: &[[&str; 2]], children| SavedTag {
        name: name.to_owned(),
        attributes: attributes
            .iter()
            .map(|pair| pair.map(str::to_owned))
            .collect(),
        children,
    };
    let part = |(bar, style): (&u32, &PartStyle)| {
        let color = style
            .color
            .map(|[r, g, b]| format!("rgba({r},{g},{b},1.0)"));
        let values = [
            ("barColor", color),
            ("barAlpha", style.alpha.map(|alpha| alpha.to_string())),
            ("barHatchDistance", style.distance.map(|n| n.to_string())),
            ("barHatchAngle", style.angle.map(|n| n.to_string())),
            ("barFillType", style.fill.map(|n| n.to_string())),
        ];
        let values = values
            .into_iter()
            .filter_map(|(key, value)| Some((key, value?)));
        let bar = bar.to_string();
        let tags = values.map(|(key, value)| {
            let attributes = [["key", key], ["barNumber", &bar], ["value", &value]];
            tag("tag", &attributes, Vec::new())
        });
        tags.collect::<Vec<_>>()
    };
    let column = [["column", "2"], ["points", "false"]];
    SavedTags {
        class: class.to_owned(),
        tags: vec![
            tag("tableview", &column, Vec::new()),
            tag("tags", &[], parts.iter().flat_map(part).collect()),
        ],
    }
}

#[test]
fn a_chart_defined_again_keeps_the_styles_the_reference_keeps() {
    let mut wrong = Vec::new();
    for case in (13..=23).chain(25..=26) {
        let expected = tags_of(&recorded(case as u32));
        let (wb, lines) = styled(case);
        let before = saved(&wb);
        for (copy, mut wb) in copies(wb).into_iter().enumerate() {
            for line in &lines {
                wb.run_line(line).unwrap();
            }
            // A chart that is undefined when it is read has not seen its rows.
            let back = (case != 18).then(|| ("restored", saved(&restored(&wb))));
            for (how, now) in [("saved", saved(&wb))].into_iter().chain(back) {
                for (label, tags) in &expected {
                    let now = now.get(label).map_or(&[][..], Vec::as_slice);
                    // A pie without a style of its own names no colours here.
                    let bare = case == 17 && label == "pie" && now.is_empty();
                    if now != tags && !bare {
                        let counts = (now.len(), tags.len());
                        wrong.push(format!("{case} {copy} {how} {label}: {counts:?}"));
                    }
                }
            }
            for _ in &lines {
                assert!(wb.undo());
            }
            if saved(&wb) != before {
                wrong.push(format!("{case} {copy} undone"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// `Construction.replace` leaves an object alone that gets the definition it
/// has.
#[test]
fn the_same_line_again_changes_nothing() {
    let (wb, lines) = styled(13);
    for (copy, mut wb) in copies(wb).into_iter().enumerate() {
        let journal = wb.snapshot_text();
        let file = wb.export_ggb(None).unwrap();
        for line in &lines {
            for line in [
                line.clone(),
                line.replace(", ", ","),
                line.replacen(" = ", ": ", 1),
            ] {
                wb.run_line(&line).unwrap();
                assert_eq!(wb.snapshot_text(), journal, "{copy}: {line}");
            }
        }
        assert_eq!(wb.export_ggb(None).unwrap(), file, "{copy}");
        wb.attach_script("A", "click", &lines.join("\n")).unwrap();
        wb.set_scripts_allowed(true);
        let (journal, steps) = (wb.snapshot_text(), wb.undo_depth().0);
        wb.run_line("RunClickScript(A)").unwrap();
        assert_eq!(wb.snapshot_text(), journal, "{copy}: a script");
        assert_eq!(wb.undo_depth().0, steps + 1);
        assert!(wb.undo());
        assert_eq!(wb.snapshot_text(), journal, "{copy}: undone");
    }
}

#[test]
fn other_values_keep_the_pictures_of_the_bars() {
    let mut wb = opened(&recorded(2));
    let before = ["bars", "pie"].map(|label| pictures(&wb, label));
    assert!(before.iter().all(|pictures| !pictures.is_empty()));
    wb.run_line("bars = BarChart({2, 3, 4}, {2, 3, 9})")
        .unwrap();
    wb.run_line("pie = PieChart({1, 2, 5})").unwrap();
    for wb in [&wb, &restored(&wb), &opened(&wb.export_ggb(None).unwrap())] {
        assert_eq!(["bars", "pie"].map(|label| pictures(wb, label)), before);
    }
    // Another chart takes no picture.
    wb.run_line("bars = StickGraph({2, 3, 4}, {2, 3, 9})")
        .unwrap();
    assert_eq!(pictures(&wb, "bars"), []);
}

#[test]
fn a_chart_in_a_cell_follows_the_same_rules() {
    let address = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
    let lines = |wb: &mut Workbench, input: &str| {
        wb.edit_spreadsheet_cell(address, input).unwrap();
        let [now, back] = [saved(wb), saved(&restored(wb))];
        assert_eq!(now.get("A1"), back.get("A1"), "{input}");
        now.get("A1").cloned().unwrap_or_default().len()
    };
    let mut wb = Workbench::from_script("L = {2, 3, 4}").unwrap();
    wb.edit_spreadsheet_cell(address, "=BarChart({2, 3, 4}, {2, 3, 4})")
        .unwrap();
    edit(&mut wb, "A1", |style| {
        style.parts = Some([(2, hatched())].into());
    });
    for mut wb in copies(wb) {
        let journal = wb.snapshot_text();
        assert_eq!(lines(&mut wb, "=BarChart({2, 3, 4}, {2, 3, 4})"), 5);
        assert_eq!(wb.snapshot_text(), journal);
        assert_eq!(lines(&mut wb, "=BarChart({2, 3, 4}, {2, 3, 9})"), 5);
        assert_eq!(lines(&mut wb, "=BarChart(L, {2, 3, 9})"), 1);
        assert_eq!(lines(&mut wb, "=2 + 3"), 0);
        assert_eq!(lines(&mut wb, "=BarChart({2, 3, 4}, {2, 3, 4})"), 0);
    }
}

fn colors(wb: &Workbench, label: &str) -> Vec<[u8; 3]> {
    let c = wb.construction();
    let id = c.id(label).unwrap();
    let parts = Parts::of(c, wb.saved_style(label), id);
    (1..=c.chart(id).unwrap().parts())
        .filter_map(|part| parts.get(part)?.style.color)
        .collect()
}

const BARS: usize = 800;

/// Defines a chart of `BARS` parts again as another one with `line`: its
/// `expected` colours have no room in a snapshot and stay with the styles of
/// the document's file, under the class of the new chart.
fn takes_colors_without_room(mut wb: Workbench, expected: &[[u8; 3]], line: &str) {
    let before = (saved(&wb), wb.snapshot_text());
    let kept = |wb: &Workbench| {
        let c = wb.construction();
        c.appearance(c.id("bars").unwrap()).saved_tags.clone()
    };
    let tags = kept(&wb);
    assert_eq!(expected.len(), BARS);
    wb.run_line(line).unwrap();
    assert!(colors(&wb, "bars") == expected, "the canvas");
    assert_eq!(kept(&wb), tags);
    let file = wb.export_ggb(None).unwrap();
    assert_eq!(tags_of(&file)["bars"].len(), BARS);
    assert!(colors(&opened(&file), "bars") == expected, "the file");
    // A failed line and an undo leave the styles as they were.
    assert!(wb.run_line("bars = BarChart(nothing, 3)").is_err());
    assert!(colors(&wb, "bars") == expected, "a failed line");
    assert!(wb.undo());
    assert!((saved(&wb), wb.snapshot_text()) == before, "undone");
    assert!(wb.redo());
    assert!(colors(&wb, "bars") == expected, "redone");
}

fn twos() -> String {
    vec!["2"; BARS].join(", ")
}

#[test]
fn bars_take_the_palette_of_many_slices() {
    let pie = format!("bars = PieChart({{{}}})", twos());
    let slice = geo_kernel::algo::charts::Pie::slice_color;
    let palette: Vec<_> = (0..BARS).map(slice).collect();
    let bars = format!("bars = BarChart(0, {BARS}, {{{}}})", twos());
    takes_colors_without_room(Workbench::from_script(&pie).unwrap(), &palette, &bars);
}

/// A chart whose colours are with the styles of the file looks like one that
/// has them in the journal.
#[test]
fn bars_with_their_colors_in_the_file_look_like_any_others() {
    let look = |count: usize| {
        let list = vec!["2"; count].join(", ");
        let mut wb = Workbench::from_script(&format!("bars = PieChart({{{list}}})")).unwrap();
        wb.run_line(&format!("bars = BarChart(0, {count}, {{{list}}})"))
            .unwrap();
        assert_eq!(wb.saved_style("bars").is_some(), count == BARS);
        let c = wb.construction();
        let id = c.id("bars").unwrap();
        let saved = wb.saved_style("bars");
        let canvas = (
            wb.palette().color(id),
            crate::fill::opacity(c, saved, id),
            wb.is_visible(id),
            crate::properties::Dialog::open(&wb, [id]).unwrap().fields,
        );
        let xml = |wb: &Workbench| {
            let file = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&file).unwrap();
            let element = xml.split("<element ").nth(1).unwrap();
            let element = element.split_once("</element>").unwrap().0;
            let lines = element.lines().map(str::trim);
            let lines = lines.filter(|l| !l.starts_with("<tag ") && !l.starts_with("<value "));
            lines.map(str::to_owned).collect::<Vec<_>>()
        };
        (
            canvas,
            xml(&wb),
            xml(&opened(&wb.export_ggb(None).unwrap())),
        )
    };
    let (few, many) = (look(3), look(BARS));
    assert_eq!(many, few);
    assert!(few.1.iter().any(|l| l.starts_with("<objColor ")), "{few:?}");
}

#[test]
fn sticks_take_the_colors_of_many_faded_bars() {
    let color = color_tags(1..=BARS);
    let alpha = |part| format!("<tag key=\"barAlpha\" barNumber=\"{part}\" value=\"0.5\"/>\n");
    let tags = (1..=BARS).fold(color, |tags, part| tags + &alpha(part));
    let faded = opened(bar_chart(BARS, &tags).as_bytes());
    let colors = colors(&faded, "bars");
    let rows: Vec<_> = (0..BARS).map(|x| x.to_string()).collect();
    let sticks = format!("bars = StickGraph({{{}}}, {{{}}})", rows.join(", "), twos());
    takes_colors_without_room(faded, &colors, &sticks);
}

#[test]
fn slices_take_the_colors_of_many_bars() {
    let bars = opened(bar_chart(BARS, &color_tags(1..=BARS)).as_bytes());
    let colors = colors(&bars, "bars");
    takes_colors_without_room(bars, &colors, &format!("bars = PieChart({{{}}})", twos()));
}

/// The other tags of a chart stay when its label is an object without parts.
#[test]
fn a_number_in_the_place_of_a_chart_loses_the_tags_of_its_bars_alone() {
    let (wb, _) = styled(17);
    let [_, _, mut older, _] = copies(wb);
    older.run_line("bars = 2 + 3").unwrap();
    let kept = |wb: &Workbench| {
        let c = wb.construction();
        let kept = c.appearance(c.id("bars").unwrap()).saved_tags.clone();
        let kept = kept.into_iter().flat_map(|saved| saved.tags);
        kept.map(|tag| tag.name).collect::<Vec<_>>()
    };
    assert_eq!(kept(&older), ["tableview"]);
    assert_eq!(kept(&restored(&older)), ["tableview"]);
    assert!(older.undo());
    assert_eq!(kept(&older), ["tableview", "tags"]);
}

#[test]
fn a_style_that_does_not_fit_keeps_its_tags() {
    let mut wb = Workbench::from_script("bars = BarChart(0, 2, {1, 2})").unwrap();
    let parts = (1..=460).map(|part| (part, colored([200, 200, 200])));
    edit(&mut wb, "bars", |style| style.parts = Some(parts.collect()));
    let id = wb.construction.id("bars").unwrap();
    let mut style = wb.construction.appearance(id).clone();
    style.saved_tags = Some(older_tags("numeric", &[(2, hatched())].into()));
    style.caption = Some("x".repeat(4000));
    let before = style.clone();
    assert!(!wb.fit_appearance("bars", &mut style));
    assert_eq!(style, before);
}
