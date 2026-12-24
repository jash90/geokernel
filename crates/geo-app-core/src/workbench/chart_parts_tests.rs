//! The styles of single bars and slices across a snapshot, an edit of the
//! values and a save, against the files `saved-chart-parts-*` records.

use super::Workbench;
use crate::chart_parts::Parts;
use geo_kernel::kernel::appearance::{Appearance, SavedTag, SavedTags};
use geo_kernel::kernel::chart_parts::PartStyle;
use geo_kernel::script::saved::Property;
use std::collections::BTreeMap;

/// The file the reference saved for a case of the topic `chart-parts`.
pub(super) fn recorded(case: u32) -> Vec<u8> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let file = |extension| format!("{dir}/saved-chart-parts-{case:03}.{extension}");
    std::fs::read(file("xml"))
        .or_else(|_| std::fs::read(file("ggb")))
        .unwrap()
}

pub(super) fn opened(file: &[u8]) -> Workbench {
    let mut wb = Workbench::default();
    wb.load_bytes(file, "charts.ggb").unwrap();
    wb
}

pub(super) fn restored(wb: &Workbench) -> Workbench {
    let mut back = Workbench::default();
    let text = wb.snapshot_text();
    assert!(back.restore_text(&text).unwrap().is_empty());
    assert_eq!(back.snapshot_text(), text);
    back
}

/// The tags of the parts of every chart in a file, by its label. The archive
/// names its pictures anew, so their tags end before the name.
pub(super) fn tags_of(file: &[u8]) -> BTreeMap<String, Vec<String>> {
    let xml = geo_import::archive::extract_xml(file).unwrap();
    let elements = xml.split("<element ").skip(1).filter_map(|element| {
        let label = element.split_once("label=\"")?.1.split_once('"')?.0;
        let element = element.split_once("</element>")?.0;
        element.contains("<tags").then(|| {
            let tags = element.lines().map(str::trim);
            let tags = tags.filter(|line| line.starts_with("<tag "));
            let named = |tag: &str| match tag.split_once(" value=") {
                Some((key, _)) if key.contains("barImage") => key.to_owned(),
                _ => tag.to_owned(),
            };
            (label.to_owned(), tags.map(named).collect())
        })
    });
    elements.collect()
}

pub(super) fn saved(wb: &Workbench) -> BTreeMap<String, Vec<String>> {
    tags_of(&wb.export_ggb(None).unwrap())
}

/// The bytes of the picture of every part of `label`.
pub(super) fn pictures(wb: &Workbench, label: &str) -> Vec<(usize, Vec<u8>)> {
    let c = wb.construction();
    let id = c.id(label).unwrap();
    let parts = Parts::of(c, wb.saved_style(label), id);
    let picture = |part| Some((part, parts.get(part)?.image?.bytes().to_vec()));
    (1..=c.chart(id).unwrap().parts())
        .filter_map(picture)
        .collect()
}

/// Changes the record of `label` as an edit does, in one undo step.
pub(super) fn edit(wb: &mut Workbench, label: &str, change: impl FnOnce(&mut Appearance)) {
    let id = wb.construction.id(label).unwrap();
    let mut style = wb.construction.appearance(id).clone();
    change(&mut style);
    let property = Property::Appearance {
        label: label.to_owned(),
        style: Box::new(style),
    };
    wb.note_change();
    property.apply(&mut wb.construction).unwrap();
    wb.log.record_saved_property(property);
    wb.version += 1;
}

pub(super) fn colored(rgb: [u8; 3]) -> PartStyle {
    PartStyle {
        color: Some(rgb),
        ..Default::default()
    }
}

pub(super) fn set_number(wb: &mut Workbench, label: &str, value: f64) {
    let id = wb.construction.id(label).unwrap();
    assert!(wb.set_number(id, value));
}

/// The tags with every opacity as the reader keeps it, a float.
pub(super) fn read_again(mut tags: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
    for tag in tags.values_mut().flatten() {
        if let Some((start, value)) = tag.split_once("\" value=\"") {
            if start.contains("barAlpha") {
                let alpha: f32 = value.strip_suffix("\"/>").unwrap().parse().unwrap();
                *tag = format!("{start}\" value=\"{}\"/>", f64::from(alpha));
            }
        }
    }
    tags
}

#[test]
fn part_styles_survive_a_snapshot_as_the_reference_saves_them_again() {
    // The Style tab keeps a double. The case 4 is the case 3 saved again.
    assert_ne!(tags_of(&recorded(3)), tags_of(&recorded(4)));
    assert_eq!(read_again(tags_of(&recorded(3))), tags_of(&recorded(4)));
    for case in 1..=12 {
        let file = recorded(case);
        let wb = opened(&file);
        // A chart that is undefined when it is read has not seen its rows:
        // the case 10 is the case 9 saved again.
        let again = tags_of(&if case == 9 { recorded(10) } else { file });
        assert_eq!(saved(&wb), again, "{case} is written as it was read");
        let expected = read_again(again);
        let written = saved(&restored(&wb));
        for (label, tags) in &expected {
            let written = written.get(label).map_or(&[][..], Vec::as_slice);
            assert_eq!(written, tags, "{case}: {label}");
        }
    }
}

#[test]
fn the_pictures_of_bars_and_slices_survive_a_snapshot_an_undo_and_a_copy() {
    let mut wb = opened(&recorded(2));
    let charts = ["bars", "pie"];
    let all = |wb: &Workbench| charts.map(|label| pictures(wb, label));
    let before = all(&wb);
    assert_eq!(
        before[0].iter().map(|(part, _)| *part).collect::<Vec<_>>(),
        [1, 3]
    );
    assert_eq!(
        before[1].iter().map(|(part, _)| *part).collect::<Vec<_>>(),
        [3]
    );
    assert_eq!(before[0][1].1, before[1][0].1, "one picture for two charts");
    assert_eq!(all(&restored(&wb)), before);
    assert_eq!(
        all(&opened(&restored(&wb).export_ggb(None).unwrap())),
        before
    );

    edit(&mut wb, "bars", |style| {
        style.parts.as_mut().unwrap().remove(&3);
    });
    assert_eq!(pictures(&wb, "bars"), before[0][..1]);
    assert_eq!(
        pictures(&opened(&wb.export_ggb(None).unwrap()), "bars"),
        before[0][..1]
    );
    assert!(wb.undo());
    assert_eq!(all(&wb), before);
    assert!(wb.redo());
    assert_eq!(pictures(&restored(&wb), "bars"), before[0][..1]);
    assert_eq!(pictures(&wb, "pie"), before[1]);

    let mut copied = wb.copy_objects(&["pie".to_owned()]).unwrap().unwrap();
    let pasted = wb.paste_objects(&mut copied).unwrap();
    let copy = pasted.iter().find(|label| {
        let c = wb.construction();
        c.has_chart_parts(c.id(label).unwrap())
    });
    let copy = copy.unwrap().clone();
    assert_eq!(pictures(&wb, &copy), before[1]);
    assert_eq!(pictures(&restored(&wb), &copy), before[1]);
}

/// The charts of the cases 8 to 11, with the styles they give their parts.
fn styled_charts() -> Workbench {
    let mut wb = Workbench::from_script(
        "k = 1\npie = PieChart({k, 2, 3})\nbars = BarChart({1, 2, 3}, {2, 3, 4}, k)\n\
         stick = StickGraph(Sequence(i, i, 1, 3 - k), Sequence(i, i, 1, 2))\n\
         nan = BarChart(Sequence(i, i, 1, 3 - k), Sequence(sqrt(k) * i, i, 1, 3 - k), 1)\n\
         other = 5",
    )
    .unwrap();
    let styled: [(&str, &[u32]); 4] = [
        ("pie", &[2]),
        ("bars", &[1, 3]),
        ("stick", &[1, 4]),
        ("nan", &[1, 2, 4]),
    ];
    for (label, parts) in styled {
        let parts = parts.iter().map(|&part| (part, colored([200, 10, 20])));
        edit(&mut wb, label, |style| style.parts = Some(parts.collect()));
    }
    wb
}

#[test]
fn a_chart_saves_the_styles_of_the_parts_it_has() {
    let mut wb = styled_charts();
    let [defined, undefined] = [8, 9].map(|case| tags_of(&recorded(case)));
    assert_eq!(saved(&wb), defined);
    assert_eq!(saved(&restored(&wb)), defined);
    set_number(&mut wb, "k", -1.0);
    assert_eq!(saved(&wb), undefined);
    // A deletion builds the construction again, but opens no file.
    assert!(wb.delete(wb.construction.id("other").unwrap()));
    assert_eq!(saved(&wb), undefined);
    wb.rename_object("bars", "columns").unwrap();
    assert_eq!(saved(&wb)["columns"], undefined["bars"]);
    wb.rename_object("columns", "bars").unwrap();
    set_number(&mut wb, "k", 1.0);
    assert_eq!(saved(&wb), defined);

    // The journal has forgotten that the bars were ever defined.
    let mut wb =
        Workbench::from_script("k = -1\nbars = BarChart({1, 2, 3}, {2, 3, 4}, k)\nother = 5")
            .unwrap();
    edit(&mut wb, "bars", |style| {
        style.parts = Some([1, 3].map(|part| (part, colored([200, 10, 20]))).into());
    });
    assert!(saved(&wb)["bars"].is_empty());
    set_number(&mut wb, "k", 1.0);
    set_number(&mut wb, "k", -1.0);
    assert_eq!(saved(&wb)["bars"], undefined["bars"]);
    wb.rename_object("bars", "columns").unwrap();
    assert_eq!(saved(&wb)["columns"], undefined["bars"]);
    assert!(wb.delete(wb.construction.id("other").unwrap()));
    assert_eq!(saved(&wb)["columns"], undefined["bars"]);

    // The same with charts of a file, whose tags stay while nothing changed.
    let mut wb = opened(&recorded(8));
    set_number(&mut wb, "k", -1.0);
    for label in ["pie", "bars"] {
        assert_eq!(saved(&wb)[label], undefined[label]);
    }
    assert!(wb.undo());
    assert_eq!(saved(&wb), defined);
    let mut wb = opened(&recorded(9));
    set_number(&mut wb, "k", 1.0);
    assert_eq!(saved(&wb), tags_of(&recorded(11)));
}

/// A chart no value of which can be computed here keeps the styles its file
/// has, unless the file itself calls it undefined.
#[test]
fn only_a_chart_undefined_in_its_file_loses_the_styles_there() {
    let tags = color_tags([1, 3].into_iter());
    let file = bar_chart(3, &tags).replace("a0=\"0\"", "a0=\"0/0\"");
    let undefined = file.replace("<value val=\"6\"/>", "<value val=\"NaN\"/>");
    assert_ne!(undefined, file);
    for (file, count) in [(file, 2), (undefined, 0)] {
        let wb = opened(file.as_bytes());
        let c = wb.construction();
        let id = c.id("bars").unwrap();
        assert!(!c.value(id).is_defined());
        assert_eq!(c.chart(id).unwrap().parts(), 0);
        assert_eq!(saved(&wb)["bars"].len(), count);
    }
}

/// A bar chart in a file, whose bars have the `<tag>`s `tags`.
pub(super) fn bar_chart(bars: usize, tags: &str) -> String {
    let list = vec!["2"; bars].join(", ");
    format!(
        r#"<geogebra format="5.0"><construction>
<command name="BarChart"><input a0="0" a1="{bars}" a2="{{{list}}}"/><output a0="bars"/></command>
<element type="numeric" label="bars"><value val="{area}"/>
  <show object="true" label="false"/><objColor r="153" g="51" b="0" alpha="0.1"/>
  <trace val="true"/><tableview column="2" points="false"/>
  <tags>
{tags}</tags>
</element>
</construction></geogebra>"#,
        area = 2 * bars,
    )
}

pub(super) fn color_tags(parts: impl Iterator<Item = usize>) -> String {
    parts
        .map(|part| {
            format!(
                "<tag key=\"barColor\" barNumber=\"{part}\" value=\"rgba({},{},7,1.0)\"/>\n",
                part % 256,
                part / 256
            )
        })
        .collect()
}

#[test]
fn styles_too_many_for_the_journal_stay_in_the_file_and_on_the_canvas() {
    let file = bar_chart(2000, &color_tags(1..=2000));
    let mut wb = opened(file.as_bytes());
    let id = wb.construction.id("bars").unwrap();
    assert_eq!(wb.construction.appearance(id).parts, None);
    let color = |wb: &Workbench, part| {
        let parts = Parts::of(&wb.construction, wb.saved_style("bars"), id);
        parts.get(part).and_then(|part| part.style.color)
    };
    assert_eq!(color(&wb, 2000), Some([208, 7, 7]));
    assert_eq!(saved(&wb), tags_of(file.as_bytes()));
    // An edit has room when the file holds the styles.
    let record = |last: usize| (1..=last).map(|part| (part as u32, colored([part as u8, 0, 7])));
    let mut style = wb.construction.appearance(id).clone();
    style.parts = Some(record(255).chain([(256, colored([0, 1, 7]))]).collect());
    style.caption = Some("Many".to_owned());
    assert!(wb.fit_appearance("bars", &mut style.clone()), "it fits");
    let all = (256..=2000).map(|part| (part, colored([part as u8, (part / 256) as u8, 7])));
    style.parts.as_mut().unwrap().extend(all);
    assert!(wb.fit_appearance("bars", &mut style));
    assert_eq!(
        (style.parts.take(), style.caption.as_deref()),
        (None, Some("Many"))
    );
    edit(&mut wb, "bars", |now| *now = style);
    assert_eq!(saved(&wb), tags_of(file.as_bytes()));
    // The snapshot keeps everything but the styles of the bars.
    let back = restored(&wb);
    let kept = back.construction.appearance(id);
    assert_eq!(kept.trace, Some(true));
    assert_eq!(kept.caption.as_deref(), Some("Many"));
    assert_eq!(kept.saved_tags.as_ref().unwrap().tags[0].name, "tableview");
    assert_eq!(color(&back, 2000), None);
}

/// A record only the journal holds makes no room for another edit.
#[test]
fn an_edit_without_room_for_the_styles_of_the_bars_is_refused() {
    let mut wb = Workbench::from_script("bars = BarChart(0, 2, {1, 2})").unwrap();
    let id = wb.construction.id("bars").unwrap();
    let parts = (1..=460).map(|part| (part, colored([200, 200, 200])));
    edit(&mut wb, "bars", |style| style.parts = Some(parts.collect()));
    let mut style = wb.construction.appearance(id).clone();
    assert!(wb.fit_appearance("bars", &mut style));
    style.caption = Some("x".repeat(4000));
    assert!(!wb.fit_appearance("bars", &mut style));
    assert_eq!(style.parts, wb.construction.appearance(id).parts);
}

/// The line of a snapshot written before the parts had a record.
#[test]
fn an_older_snapshot_keeps_its_text_and_the_styles_in_its_tags() {
    let tag = |key: &str, value: &str| SavedTag {
        name: "tag".to_owned(),
        attributes: [["key", key], ["barNumber", "2"], ["value", value]]
            .map(|pair| pair.map(str::to_owned))
            .to_vec(),
        children: Vec::new(),
    };
    let mut wb = Workbench::from_script("bars = BarChart({1, 2, 3}, {2, 3, 4})").unwrap();
    edit(&mut wb, "bars", |style| {
        style.saved_tags = Some(SavedTags {
            class: "numeric".to_owned(),
            tags: vec![SavedTag {
                name: "tags".to_owned(),
                attributes: Vec::new(),
                children: vec![
                    tag("barColor", "rgba(255,0,0,1.0)"),
                    tag("barAlpha", "0.5"),
                    tag("barFillType", "1"),
                ],
            }],
        });
    });
    let back = restored(&wb);
    let id = back.construction.id("bars").unwrap();
    assert_eq!(back.construction.appearance(id).parts, None);
    let parts = Parts::of(&back.construction, None, id);
    let part = parts.get(2).unwrap().style;
    assert_eq!(
        (part.color, part.alpha, part.fill),
        (Some([255, 0, 0]), Some(0.5), Some(1))
    );
    assert!(parts.get(1).is_none());
    assert_eq!(
        saved(&back)["bars"],
        [
            r#"<tag key="barColor" barNumber="2" value="rgba(255,0,0,1.0)"/>"#,
            r#"<tag key="barAlpha" barNumber="2" value="0.5"/>"#,
            r#"<tag key="barFillType" barNumber="2" value="1"/>"#,
        ]
    );
}

/// A part the import could not read stays in the file it came from, and an
/// edit reaches the bar it was made for.
#[test]
fn saving_over_a_partly_read_file_edits_the_right_bar() {
    let unread = r#"<tag key="barImage" barNumber="1" value="missing.png"/>"#;
    let tags = format!("{unread}\n{}", color_tags([1, 2, 3].into_iter()));
    let native = r#"<element type="point3d" label="P"><coords x="1" y="2" z="3" w="1"/></element>
</construction>"#;
    let file = bar_chart(3, &tags).replace("</construction>", native);
    let mut wb = opened(file.as_bytes());
    assert_ne!(wb.file_import_losses(), (0, 0));
    let save = |wb: &Workbench| {
        let edited = wb.export_ggb(None).unwrap();
        let bytes = wb.preserve_native_save(edited).unwrap();
        geo_import::archive::extract_xml(&bytes)
            .unwrap()
            .into_owned()
    };
    assert_eq!(save(&wb), file);
    edit(&mut wb, "bars", |style| {
        let parts = style.parts.as_mut().unwrap();
        parts.insert(3, colored([255, 0, 0]));
        parts.remove(&2);
    });
    let xml = save(&wb);
    assert!(xml.contains(unread), "{xml}");
    assert!(
        xml.contains(r#"barNumber="1" value="rgba(1,0,7,1.0)""#),
        "{xml}"
    );
    assert!(!xml.contains(r#"barNumber="2""#), "{xml}");
    assert!(
        xml.contains(r#"barNumber="3" value="rgba(255,0,0,1.0)""#),
        "{xml}"
    );
    assert!(xml.contains("point3d"), "{xml}");
}

/// Bar numbers are any integers in a file.
#[test]
fn a_number_no_bar_can_have_styles_nothing() {
    let tags: String = ["0", "-1", "2147483647", "1048577", "99999999999", "2"]
        .map(|bar| format!("<tag key=\"barAlpha\" barNumber=\"{bar}\" value=\"0.5\"/>\n"))
        .concat();
    let file = bar_chart(3, &tags).replace("99999999999", "1048576");
    let wb = opened(file.as_bytes());
    let id = wb.construction.id("bars").unwrap();
    let parts = wb.construction.appearance(id).parts.as_ref().unwrap();
    assert_eq!(parts.keys().copied().collect::<Vec<_>>(), [2, 1 << 20]);
    assert_eq!(saved(&wb), tags_of(file.as_bytes()));
    assert_eq!(
        saved(&restored(&wb))["bars"],
        [r#"<tag key="barAlpha" barNumber="2" value="0.5"/>"#]
    );
}

#[test]
fn a_chart_that_replaces_another_takes_the_colors_of_its_parts_alone() {
    let hatched = |rgb, fill| PartStyle {
        alpha: Some(0.5),
        distance: Some(10),
        angle: Some(45),
        fill: Some(fill),
        ..colored(rgb)
    };
    let mut wb = Workbench::from_script(
        "bars = BarChart({2, 3, 4}, {2, 3, 4})\npie = PieChart({1, 2, 3})\n\
         gone = BarChart({2, 3, 4}, {2, 3, 4})\nplain = PieChart({1, 2})",
    )
    .unwrap();
    for (label, style) in [
        ("bars", hatched([200, 10, 20], 1)),
        ("pie", hatched([10, 20, 30], 6)),
        ("gone", hatched([1, 2, 3], 1)),
    ] {
        edit(&mut wb, label, |now| now.parts = Some([(2, style)].into()));
    }
    let before = saved(&wb);
    let reopened = opened(&wb.export_ggb(None).unwrap());
    let recorded = tags_of(&recorded(12));
    for mut wb in [wb, reopened] {
        wb.run_line("bars = StickGraph({1, 2, 3}, {2, 3, 4})")
            .unwrap();
        wb.run_line("pie = BarChart({1, 2, 3}, {2, 3, 4})").unwrap();
        wb.run_line("gone = 2 + 3").unwrap();
        let styled = wb.construction.appearances().count();
        wb.run_line("plain = 2 + 3").unwrap();
        assert_eq!(wb.construction.appearances().count(), styled);
        let [now, back] = [saved(&wb), saved(&restored(&wb))];
        for label in ["bars", "pie"] {
            assert_eq!(now[label], recorded[label], "{label}");
            assert_eq!(back[label], recorded[label], "{label}");
        }
        assert!(!now.contains_key("gone"));
        assert!(!wb.snapshot_text().contains(&hex("[1,2,3]")));
        for _ in 0..4 {
            assert!(wb.undo());
        }
        assert_eq!(saved(&wb), before);
    }
}

/// A piece of a style as a snapshot writes it.
pub(super) fn hex(text: &str) -> String {
    geo_kernel::kernel::control::encode_text(text)[1..].to_owned()
}
