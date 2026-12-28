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

const MISSING: &str = r#"<tag key="barImage" barNumber="2" value="missing.png"/>"#;

/// Three bars in a file; the second one has an image fill and the `barImage`
/// tags `pictures`, in their order.
fn pictured(pictures: &[&str]) -> String {
    let fill = r#"<tag key="barFillType" barNumber="2" value="9"/>"#;
    let colors = color_tags([1, 3].into_iter());
    bar_chart(3, &format!("{colors}{fill}\n{}\n", pictures.join("\n")))
}

/// The `barImage` tags a save of `wb` has, whole.
fn saved_pictures(wb: &Workbench) -> Vec<String> {
    let file = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&file).unwrap();
    let tags = xml.lines().map(str::trim);
    let tags = tags.filter(|line| line.contains(r#"key="barImage""#));
    tags.map(str::to_owned).collect()
}

/// The picture the second bar names, and the name of the one it misses.
fn named(wb: &Workbench, label: &str) -> (Option<String>, Option<String>) {
    let c = wb.construction();
    let parts = Parts::of(c, wb.saved_style(label), c.id(label).unwrap());
    let style = parts.get(2).unwrap().style;
    (style.image.clone(), style.missing_image.clone())
}

/// `ChartStyle.setBarImage` keeps the name of a picture the file lacks and
/// `ChartStyle.barXML` saves it again. No bar shows a picture for it.
#[test]
fn the_name_of_a_missing_picture_survives_an_edit_an_undo_a_copy_and_a_reload() {
    let mut wb = opened(pictured(&[MISSING]).as_bytes());
    let check = |wb: &Workbench, label: &str, count: usize| {
        assert_eq!(named(wb, label), (None, Some("missing.png".to_owned())));
        assert!(pictures(wb, label).is_empty());
        assert_eq!(saved_pictures(wb), vec![MISSING; count]);
    };
    check(&wb, "bars", 1);
    check(&restored(&wb), "bars", 1);
    // The saved archive has no entry of that name, so it is missing again.
    let again = opened(&wb.export_ggb(None).unwrap());
    check(&again, "bars", 1);
    check(
        &opened(&restored(&again).export_ggb(None).unwrap()),
        "bars",
        1,
    );

    edit(&mut wb, "bars", |style| {
        let parts = style.parts.as_mut().unwrap();
        parts.insert(3, colored([255, 0, 0]));
    });
    check(&wb, "bars", 1);
    check(&restored(&wb), "bars", 1);
    assert!(wb.undo());
    check(&wb, "bars", 1);
    assert!(wb.redo());
    check(&opened(&wb.export_ggb(None).unwrap()), "bars", 1);

    let mut copied = wb.copy_objects(&["bars".to_owned()]).unwrap().unwrap();
    let pasted = wb.paste_objects(&mut copied).unwrap();
    let copy = pasted.iter().find(|label| {
        let c = wb.construction();
        c.has_chart_parts(c.id(label).unwrap())
    });
    let copy = copy.unwrap().clone();
    check(&wb, &copy, 2);
    check(&restored(&wb), &copy, 2);
    check(&opened(&wb.export_ggb(None).unwrap()), &copy, 2);
}

/// The `barImage` tag of the bar `part` as a file has it.
fn picture_tag(part: usize, name: &str) -> String {
    format!(r#"<tag key="barImage" barNumber="{part}" value="{name}"/>"#)
}

/// A bar chart in a file whose first bar has a colour, with the names
/// `names` of pictures no archive holds for other bars.
fn named_file(names: &[(usize, String)]) -> String {
    let bars = names.iter().map(|(part, _)| *part).max().unwrap_or(1);
    let pictures: String = names
        .iter()
        .map(|(part, name)| format!("{}\n", picture_tag(*part, name)))
        .collect();
    let colors = color_tags([1].into_iter());
    bar_chart(bars.max(3), &format!("{colors}{pictures}"))
}

/// The names the bars of `label` keep for pictures their file lacked.
fn missing_names(wb: &Workbench, label: &str) -> Vec<(usize, String)> {
    let c = wb.construction();
    let id = c.id(label).unwrap();
    let parts = Parts::of(c, wb.saved_style(label), id);
    (1..=c.chart(id).unwrap().parts())
        .filter_map(|part| Some((part, parts.missing_image(part)?.to_owned())))
        .collect()
}

fn bar_color(wb: &Workbench, label: &str, part: usize) -> Option<[u8; 3]> {
    let c = wb.construction();
    let parts = Parts::of(c, wb.saved_style(label), c.id(label).unwrap());
    parts.get(part).and_then(|part| part.style.color)
}

/// `ChartStyle.setBarImage` keeps a name of any length and `barXML` writes
/// it back, while the record of an object in the journal has 32 KiB: one
/// name of 40,000 bytes, or 200 names of 260 bytes, have no room there. The
/// record refers to the names the file holds, so the styles of the other
/// bars stay in the journal and an edit of one of them is not refused.
#[test]
fn names_too_long_for_the_journal_survive_edits_an_undo_and_a_save_by_reference() {
    use crate::properties::Field;
    let one = vec![(2, format!("dir/{}.png", "a".repeat(40_000 - 8)))];
    let many: Vec<_> = (2..=201)
        .map(|part| (part, format!("{part:03}/{}.png", "b".repeat(252))))
        .collect();
    assert_eq!(one[0].1.len(), 40_000);
    assert!(many.iter().all(|(_, name)| name.len() == 260));
    let targets = ["bars".to_owned()];
    for names in [one, many] {
        let file = named_file(&names);
        let mut wb = opened(file.as_bytes());
        let tags: Vec<String> = names
            .iter()
            .map(|(part, name)| picture_tag(*part, name))
            .collect();
        let check = |wb: &Workbench, label: &str| {
            assert_eq!(missing_names(wb, label), names);
            assert!(pictures(wb, label).is_empty());
        };
        // The journal has the styles of the bars, each name as a reference.
        let id = wb.construction.id("bars").unwrap();
        let style = wb.construction.appearance(id).clone();
        let record = style.parts.clone().expect("the parts are journaled");
        assert_eq!(record[&1], colored([1, 0, 7]));
        for (part, _) in &names {
            let part = &record[&(*part as u32)];
            assert!(part.file_image && part.missing_image.is_none());
        }
        let line = Property::Appearance {
            label: "bars".to_owned(),
            style: Box::new(style),
        };
        assert!(line.to_string().len() <= super::file::APPEARANCE_LIMIT);
        check(&wb, "bars");
        assert_eq!(saved_pictures(&wb), tags);
        assert_eq!(saved(&wb), tags_of(file.as_bytes()));

        // The colour of another bar is edited; the names stay as they were.
        wb.edit_chart_part(&targets, Field::Color, "#FF0000", 1)
            .unwrap();
        assert_eq!(bar_color(&wb, "bars", 1), Some([255, 0, 0]));
        check(&wb, "bars");
        assert_eq!(saved_pictures(&wb), tags);
        let again = opened(&wb.export_ggb(None).unwrap());
        assert_eq!(bar_color(&again, "bars", 1), Some([255, 0, 0]));
        check(&again, "bars");
        assert_eq!(saved_pictures(&again), tags);

        assert!(wb.undo());
        assert_eq!(bar_color(&wb, "bars", 1), Some([1, 0, 7]));
        check(&wb, "bars");
        assert_eq!(saved(&wb), tags_of(file.as_bytes()));
        assert!(wb.redo());
        assert_eq!(bar_color(&wb, "bars", 1), Some([255, 0, 0]));
        check(&wb, "bars");
        assert_eq!(saved_pictures(&wb), tags);

        // `FillingModel` gives a bar one name (`setBarImage`): a clear takes
        // the place of the reference, and no name of the file comes back.
        let bar = names[0].0;
        wb.set_fill_preset(&targets, bar, None).unwrap();
        assert_eq!(missing_names(&wb, "bars"), names[1..]);
        assert_eq!(saved_pictures(&wb)[0], picture_tag(bar, ""));
        assert!(wb.undo());
        check(&wb, "bars");
        assert_eq!(saved_pictures(&wb), tags);

        // A copy takes the styles of the file with it.
        let mut copied = wb.copy_objects(&targets).unwrap().unwrap();
        let pasted = wb.paste_objects(&mut copied).unwrap();
        let copy = pasted.iter().find(|label| {
            let c = wb.construction();
            c.has_chart_parts(c.id(label).unwrap())
        });
        check(&wb, copy.unwrap());
        check(&wb, "bars");

        // A snapshot has no file to refer to: it keeps the styles of the
        // bars it has room for, shows no picture and can be saved.
        let back = restored(&wb);
        assert_eq!(bar_color(&back, "bars", 1), Some([255, 0, 0]));
        assert!(pictures(&back, "bars").is_empty());
        assert!(back.export_ggb(None).is_ok());
    }
}

/// A name with room in the record stays there, as before: it needs no file.
#[test]
fn a_name_with_room_in_the_journal_is_not_referred_to() {
    let wb = opened(pictured(&[MISSING]).as_bytes());
    let id = wb.construction.id("bars").unwrap();
    let record = wb.construction.appearance(id).parts.clone().unwrap();
    assert!(record.values().all(|part| !part.file_image));
    assert_eq!(record[&2].missing_image.as_deref(), Some("missing.png"));
    let name = vec![(2, "missing.png".to_owned())];
    assert_eq!(missing_names(&wb, "bars"), name);
    assert_eq!(missing_names(&restored(&wb), "bars"), name);
}

/// `ChartStyle` has one name for the picture of a bar: `FillingModel` puts a
/// hatch, a clear or a picture in its place (`setBarImage`) and leaves it
/// alone otherwise. A reference to the name of the file is that name. It
/// goes and stays with the same edits as a name with room in the record,
/// through a rename, a copy, a save and every undo step.
#[test]
fn a_reference_goes_and_stays_exactly_as_the_name_it_stands_for() {
    use crate::fill::PRESET_IMAGES;
    use crate::properties::Field;
    let bars = |name: fn(usize) -> String| -> Vec<(usize, String)> {
        (2..=6).map(|part| (part, name(part))).collect()
    };
    let short = bars(|part| format!("p{part}.png"));
    let long = bars(|part| format!("{part}/{}.png", "c".repeat(8_000)));
    let targets = ["bars".to_owned()];
    let preset = &PRESET_IMAGES[16];
    for (names, referred) in [(short, false), (long, true)] {
        let file = named_file(&names);
        let mut wb = opened(file.as_bytes());
        // The bars `lost` have no name. The others have theirs, by reference
        // where the names have no room in the record.
        let kept = |wb: &Workbench, label: &str, lost: &[usize]| {
            let has = |(part, _): &&(usize, String)| !lost.contains(part);
            let left: Vec<_> = names.iter().filter(has).cloned().collect();
            assert_eq!(missing_names(wb, label), left, "{label} {lost:?}");
            let id = wb.construction.id(label).unwrap();
            let record = wb.construction.appearance(id).parts.as_ref();
            let record = record.expect("the parts are journaled");
            for (part, _) in &names {
                let style = record.get(&(*part as u32));
                let refers = style.is_some_and(|style| style.file_image);
                assert_eq!(refers, referred && !lost.contains(part), "{label} {part}");
            }
        };
        kept(&wb, "bars", &[]);

        // A caption, a colour and an opacity leave every name alone.
        wb.edit_property(&targets, Field::Caption, "Sales", None)
            .unwrap();
        wb.edit_chart_part(&targets, Field::Color, "#00FF00", 2)
            .unwrap();
        wb.edit_chart_part(&targets, Field::FillOpacity, "40", 2)
            .unwrap();
        let id = wb.construction.id("bars").unwrap();
        assert_eq!(wb.property_value(id, Field::Caption), "Sales");
        assert_eq!(bar_color(&wb, "bars", 2), Some([0, 255, 0]));
        kept(&wb, "bars", &[]);

        // A hatch, a clear and a picture each take the name of their bar.
        wb.edit_chart_part(&targets, Field::FillType, "1", 3)
            .unwrap();
        kept(&wb, "bars", &[3]);
        wb.set_fill_preset(&targets, 4, None).unwrap();
        kept(&wb, "bars", &[3, 4]);
        wb.set_fill_preset(&targets, 5, Some(preset)).unwrap();
        let lost = [3, 4, 5];
        kept(&wb, "bars", &lost);
        // The colour of all bars takes the one of the second, not its name.
        wb.edit_chart_part(&targets, Field::Color, "#112233", 0)
            .unwrap();
        assert_eq!(bar_color(&wb, "bars", 2), None);
        kept(&wb, "bars", &lost);
        let written = [
            picture_tag(2, &names[0].1),
            picture_tag(4, ""),
            picture_tag(5, preset.path),
            picture_tag(6, &names[4].1),
        ];
        assert_eq!(saved_pictures(&wb), written);

        // The names of the file follow the label of the chart.
        wb.rename_object("bars", "columns").unwrap();
        kept(&wb, "columns", &lost);
        wb.rename_object("columns", "bars").unwrap();

        // A copy has the names its original has now, and a file those of both.
        let mut copied = wb.copy_objects(&targets).unwrap().unwrap();
        let pasted = wb.paste_objects(&mut copied).unwrap();
        let copy = pasted.iter().find(|label| {
            let c = wb.construction();
            c.has_chart_parts(c.id(label).unwrap())
        });
        let copy = copy.unwrap().clone();
        let again = opened(&wb.export_ggb(None).unwrap());
        for doc in [&wb, &again] {
            kept(doc, "bars", &lost);
            kept(doc, &copy, &lost);
        }
        assert_eq!(saved_pictures(&wb).len(), 2 * written.len());

        // Every step back and forth has the names of its time.
        while wb.undo() {}
        kept(&wb, "bars", &[]);
        let tags: Vec<String> = names
            .iter()
            .map(|(part, name)| picture_tag(*part, name))
            .collect();
        assert_eq!(saved_pictures(&wb), tags);
        while wb.redo() {}
        kept(&wb, "bars", &lost);
        kept(&wb, &copy, &lost);
    }
}

/// A bar has one picture name (`ChartStyle.setBarImage`): the last tag of a
/// file, a clear and a new picture each leave nothing of the name before.
#[test]
fn a_missing_picture_brings_no_other_picture_of_its_bar_back() {
    use crate::fill::PRESET_IMAGES;
    let (old, new) = (PRESET_IMAGES[0].path, PRESET_IMAGES[16].path);
    let preset = |path: &str| format!(r#"<tag key="barImage" barNumber="2" value="{path}"/>"#);
    let cleared = r#"<tag key="barImage" barNumber="2" value=""/>"#;
    let missing = (None, Some("missing.png".to_owned()));
    let targets = ["bars".to_owned()];

    // A picture named after the missing one takes its place.
    let later = opened(pictured(&[MISSING, &preset(old)]).as_bytes());
    assert_eq!(named(&later, "bars"), (Some(old.to_owned()), None));
    assert_eq!(saved_pictures(&later), [preset(old)]);
    assert_eq!(saved_pictures(&restored(&later)), [preset(old)]);

    // The picture named before the missing one is gone with its tag.
    let mut wb = opened(pictured(&[&preset(old), MISSING]).as_bytes());
    for doc in [&wb, &restored(&wb), &opened(&wb.export_ggb(None).unwrap())] {
        assert_eq!(named(doc, "bars"), missing);
        assert!(pictures(doc, "bars").is_empty());
        assert_eq!(saved_pictures(doc), [MISSING]);
    }

    // `FillingModel` clears the picture of the bar with an empty name.
    wb.set_fill_preset(&targets, 2, None).unwrap();
    for doc in [&wb, &restored(&wb)] {
        assert_eq!(named(doc, "bars"), (Some(String::new()), None));
        assert!(pictures(doc, "bars").is_empty());
        assert_eq!(saved_pictures(doc), [cleared]);
    }
    let reloaded = opened(&wb.export_ggb(None).unwrap());
    assert!(pictures(&reloaded, "bars").is_empty());
    assert!(saved_pictures(&reloaded).is_empty());
    assert!(wb.undo());
    assert_eq!(named(&wb, "bars"), missing);
    assert_eq!(saved_pictures(&wb), [MISSING]);

    // A picture the user sets replaces the name, and a clear after it too.
    wb.set_fill_preset(&targets, 2, Some(&PRESET_IMAGES[16]))
        .unwrap();
    for doc in [&wb, &restored(&wb), &opened(&wb.export_ggb(None).unwrap())] {
        assert_eq!(named(doc, "bars"), (Some(new.to_owned()), None));
        assert_eq!(saved_pictures(doc), [preset(new)]);
    }
    wb.set_fill_preset(&targets, 2, None).unwrap();
    assert_eq!(named(&wb, "bars"), (Some(String::new()), None));
    assert_eq!(saved_pictures(&wb), [cleared]);
    assert_eq!(saved_pictures(&restored(&wb)), [cleared]);
}

/// `ConsElementXMLHandler.handleExtraTag` (pin 112919f) skips a tag with an
/// empty value before `setBarImage`, so an empty `barImage` tag of a file
/// takes no name from its bar: the last nonempty one stays, as Desktop was
/// seen to save it. Only `FillingModel` clears a bar with an empty name.
#[test]
fn an_empty_picture_tag_of_a_file_shadows_no_name_of_its_bar() {
    let old = crate::fill::PRESET_IMAGES[0].path;
    let preset = format!(r#"<tag key="barImage" barNumber="2" value="{old}"/>"#);
    let preset = preset.as_str();
    let cleared = r#"<tag key="barImage" barNumber="2" value=""/>"#;
    let other = MISSING.replace("missing.png", "nonexistent");
    let missing = (None, Some("missing.png".to_owned()));
    let picture = (Some(old.to_owned()), None);
    let check = |tags: &[&str], name: &(Option<String>, Option<String>), kept: &str| {
        let wb = opened(pictured(tags).as_bytes());
        for doc in [&wb, &restored(&wb), &opened(&wb.export_ggb(None).unwrap())] {
            assert_eq!(&named(doc, "bars"), name, "{tags:?}");
            assert_eq!(saved_pictures(doc), [kept], "{tags:?}");
            assert!(name.0.is_some() || pictures(doc, "bars").is_empty());
        }
    };
    check(&[MISSING, cleared], &missing, MISSING);
    check(&[preset, cleared], &picture, preset);
    check(&[cleared, MISSING], &missing, MISSING);
    check(&[cleared, preset], &picture, preset);
    check(&[MISSING], &missing, MISSING);
    check(&[other.as_str(), MISSING], &missing, MISSING);
    check(&[preset, cleared, cleared], &picture, preset);
    check(&[preset, MISSING, cleared], &missing, MISSING);

    // An empty tag alone names nothing, and nothing is saved for it.
    let alone = opened(pictured(&[cleared]).as_bytes());
    for doc in [&alone, &restored(&alone)] {
        assert!(pictures(doc, "bars").is_empty());
        assert!(saved_pictures(doc).is_empty());
    }

    // The clear of the dialog still replaces the name the file kept.
    let mut wb = opened(pictured(&[MISSING, cleared]).as_bytes());
    wb.set_fill_preset(&["bars".to_owned()], 2, None).unwrap();
    for doc in [&wb, &restored(&wb)] {
        assert_eq!(named(doc, "bars"), (Some(String::new()), None));
        assert_eq!(saved_pictures(doc), [cleared]);
    }
    assert!(saved_pictures(&opened(&wb.export_ggb(None).unwrap())).is_empty());
    assert!(wb.undo());
    assert_eq!(named(&wb, "bars"), missing);
    assert_eq!(saved_pictures(&wb), [MISSING]);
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
