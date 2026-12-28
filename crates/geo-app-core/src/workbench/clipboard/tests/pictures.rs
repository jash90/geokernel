//! Copies that bring pictures: every object must show the bytes it showed.

use super::*;
use crate::fill::FillImage;
use geo_kernel::kernel::image::encode_png;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

mod missing;
mod saved;

type Pictures = BTreeMap<String, Vec<u8>>;

fn png(shade: u8) -> Vec<u8> {
    encode_png(2, 1, &[shade; 6]).unwrap()
}

fn archive(elements: &str, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let xml =
        format!(r#"<geogebra format="5.0"><construction>{elements}</construction></geogebra>"#);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, bytes) in entries
        .iter()
        .copied()
        .chain([("geogebra.xml", xml.as_bytes())])
    {
        zip.start_file(name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The document of a file with these elements and pictures.
fn file(elements: &str, pictures: &[(&str, &[u8])]) -> Workbench {
    let mut w = Workbench::default();
    w.load_bytes(&archive(elements, pictures), "pictures.ggb")
        .unwrap();
    assert_eq!(w.file_import_losses(), (0, 0), "{:?}", w.notice);
    w
}

fn circle(label: &str, picture: &str) -> String {
    format!(
        r#"<command name="Circle"><input a0="(0, 0)" a1="2"/><output a0="{label}"/></command>
        <element type="conic" label="{label}"><show object="true" label="false"/>
        <objColor r="0" g="0" b="0" alpha="1" fillType="9" image="{picture}"/>
        <matrix A0="1" A1="1" A2="-4" A3="0" A4="0" A5="0"/></element>"#
    )
}

fn button(label: &str, picture: &str) -> String {
    format!(
        r#"<element type="button" label="{label}"><show object="true" label="true"/>
        <file name="{picture}"/></element>"#
    )
}

fn image(label: &str, picture: &str) -> String {
    format!(
        r#"<element type="image" label="{label}"><file name="{picture}"/>
        <show object="true" label="false"/><absoluteScreenLocation x="20" y="40"/></element>"#
    )
}

/// The picture every object shows, by its label.
fn shown(w: &Workbench) -> Pictures {
    let c = w.construction();
    let bytes = |id| match c.image(id) {
        Some(image) => Some(image.asset.bytes().to_vec()),
        None => crate::fill::image(c, w.saved_style(c.label(id)), id).map(|image| match image {
            FillImage::Raster(asset) => asset.bytes().to_vec(),
            FillImage::Internal(path) => path.into_bytes(),
        }),
    };
    c.ids()
        .filter_map(|id| Some((c.label(id).to_owned(), bytes(id)?)))
        .collect()
}

fn expected(pictures: &[(&str, &[u8])]) -> Pictures {
    let owned = pictures.iter();
    owned
        .map(|(label, bytes)| ((*label).to_owned(), bytes.to_vec()))
        .collect()
}

fn restored(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    assert!(again.restore_text(&w.snapshot_text()).unwrap().is_empty());
    again
}

/// Runs an edit that is one undo step; the pictures must be the expected
/// ones after it, after undo and redo, in a snapshot and in a saved file.
fn check(w: &mut Workbench, edit: impl FnOnce(&mut Workbench), pictures: &[(&str, &[u8])]) {
    let before = shown(w);
    let pictures = expected(pictures);
    edit(w);
    assert_eq!(shown(w), pictures);
    assert!(w.undo());
    assert_eq!(shown(w), before);
    assert!(w.redo());
    assert_eq!(shown(w), pictures);
    let snapshot = restored(w);
    assert_eq!(shown(&snapshot), pictures);
    for doc in [&*w, &snapshot] {
        let archive = reopened(doc);
        assert_eq!(shown(&archive), pictures);
        assert_eq!(shown(&restored(&archive)), pictures);
    }
}

fn insert(source: &Workbench, overwrite: bool) -> impl FnOnce(&mut Workbench) + '_ {
    move |w| {
        let mut file = source.copy_for_insert().unwrap().unwrap();
        w.insert_objects(&mut file, overwrite).unwrap();
    }
}

/// The names of the pictures in the journal, in the order of the objects.
fn fill_names(w: &Workbench) -> Vec<String> {
    let c = w.construction();
    c.ids()
        .filter_map(|id| c.appearance(id).fill.as_ref()?.image.clone())
        .collect()
}

/// Circles with a picture each, chosen in the dialog in this order.
fn circles(pictures: &[(&str, &[u8])]) -> Workbench {
    let lines: Vec<_> = pictures
        .iter()
        .map(|(label, _)| format!("{label} = Circle((0, 0), 1)"))
        .collect();
    let mut w = wb(&lines.join("\n"));
    for (label, bytes) in pictures {
        w.set_fill_image(&[(*label).to_owned()], 0, bytes.to_vec())
            .unwrap();
    }
    w
}

#[test]
fn inserting_a_file_keeps_the_pictures_of_both() {
    let (one, two, three) = (png(1), png(2), png(3));
    let source = file(
        &(circle("d", "bb/two.png") + &button("run", "bb/three.png")),
        &[("bb/two.png", &two), ("bb/three.png", &three)],
    );
    let mut target = file(&circle("c", "aa/one.png"), &[("aa/one.png", &one)]);
    assert!(fill_names(&source).contains(&"fill1".to_owned()));
    assert_eq!(fill_names(&target), ["fill1"]);
    check(
        &mut target,
        insert(&source, false),
        &[("c", &one), ("d", &two), ("run", &three)],
    );
    // The same file again brings no new picture.
    assert_eq!(target.construction().image_asset_count(), 3);
    check(
        &mut target,
        insert(&source, false),
        &[
            ("c", &one),
            ("d", &two),
            ("d_{1}", &two),
            ("run", &three),
            ("run_{1}", &three),
        ],
    );
    assert_eq!(target.construction().image_asset_count(), 3);
}

/// A file GeoGebra saved, with two pictures in a polygon, a conic, a list, a
/// button, a turtle and a sector.
#[test]
fn inserting_a_recorded_file_keeps_every_picture() {
    const FILE: &[u8] =
        include_bytes!("../../../../../../golden/ggb/saved/saved-fill-image-001.ggb");
    let mut source = Workbench::default();
    source.load_bytes(FILE, "recorded.ggb").unwrap();
    let recorded = shown(&source);
    assert_eq!(recorded.len(), 6);
    let (one, two) = (png(1), png(2));
    let mut target = circles(&[("m", &one), ("n", &two)]);
    let pictures: Vec<_> = [("m", one.as_slice()), ("n", &two)]
        .into_iter()
        .chain(recorded.iter().map(|(l, b)| (l.as_str(), b.as_slice())))
        .collect();
    check(&mut target, insert(&source, false), &pictures);
    assert_eq!(target.construction().image_asset_count(), 4);
}

/// Pictures the application named itself, whatever put them there.
#[test]
fn numbered_pictures_of_two_documents_stay_apart() {
    let (one, two) = (png(1), png(2));
    let document = |shown: &[&str], bytes: &[u8]| {
        let mut w = wb("k = Circle((0, 0), 1)\nT = Turtle()\nb = Button(\"\")");
        if shown.contains(&"pic1") {
            let (id, error) = w.insert_images(vec![bytes.to_vec()], [(0., 0.), (2., 0.)]);
            assert!(id.is_some(), "{error:?}");
        }
        w.set_scripts_allowed(true);
        match shown[0] {
            "T" => w.run_command("SetImage(T, pic1)").unwrap(),
            "k" | "b" => w
                .set_fill_image(&[shown[0].to_owned()], 0, bytes.to_vec())
                .unwrap(),
            _ => {}
        }
        w
    };
    for labels in [&["pic1"][..], &["T", "pic1"], &["k"], &["b"]] {
        let copies: Vec<_> = labels
            .iter()
            .map(|label| format!("{label}_{{1}}"))
            .collect();
        let mut pictures: Vec<(&str, &[u8])> = Vec::new();
        for (label, copy) in labels.iter().zip(&copies) {
            pictures.push((label, &one));
            pictures.push((copy, &two));
        }
        let mut target = document(labels, &one);
        check(
            &mut target,
            insert(&document(labels, &two), false),
            &pictures,
        );
    }
}

#[test]
fn a_paste_into_another_document_keeps_the_pictures_of_both() {
    let (one, two) = (png(1), png(2));
    let source = file(&circle("d", "bb/two.png"), &[("bb/two.png", &two)]);
    let target = || file(&circle("c", "aa/one.png"), &[("aa/one.png", &one)]);
    let pictures: [(&str, &[u8]); 2] = [("c", &one), ("d", &two)];
    let mut copied = copy(&source, &["d"]);
    let mut w = target();
    check(
        &mut w,
        |w| drop(w.paste_objects(&mut copied).unwrap()),
        &pictures,
    );
    let mut w = target();
    w.paste_without_checkpoint(&mut copied).unwrap();
    assert_eq!(shown(&w), expected(&pictures));
    assert_eq!(shown(&reopened(&w)), expected(&pictures));
    // The copy of the copy shows the same picture.
    let mut copied = copy(&w, &["d"]);
    w.paste_objects(&mut copied).unwrap();
    assert_eq!(shown(&w)["d_{1}"], two);
    assert_eq!(w.construction().image_asset_count(), 2);
}

#[test]
fn overwriting_an_object_replaces_its_picture() {
    let (one, two) = (png(1), png(2));
    let source = file(&circle("c", "bb/two.png"), &[("bb/two.png", &two)]);
    let mut target = file(&circle("c", "aa/one.png"), &[("aa/one.png", &one)]);
    check(&mut target, insert(&source, true), &[("c", &two)]);
    assert_eq!(target.construction().image_asset_count(), 1);
}

#[test]
fn a_copied_picture_takes_a_name_neither_document_has() {
    let shades: Vec<_> = (1..=5).map(png).collect();
    let mut target = circles(&[("b", &shades[0]), ("c", &shades[1])]);
    let source = circles(&[("d", &shades[2]), ("e", &shades[3]), ("f", &shades[4])]);
    assert_eq!(fill_names(&source), ["fill1", "fill2", "fill3"]);
    check(
        &mut target,
        insert(&source, false),
        &[
            ("b", &shades[0]),
            ("c", &shades[1]),
            ("d", &shades[2]),
            ("e", &shades[3]),
            ("f", &shades[4]),
        ],
    );
    assert_eq!(
        fill_names(&target),
        ["fill1", "fill2", "fill4", "fill5", "fill3"]
    );
}

#[test]
fn a_copied_picture_the_document_has_is_shared() {
    let (one, two) = (png(1), png(2));
    let mut target = Workbench::default();
    // The second and the third are one picture under two names.
    let images = vec![one.clone(), two.clone(), two.clone()];
    target.insert_images(images, [(0., 0.), (2., 0.)]);
    assert_eq!(target.construction().image_asset_count(), 3);
    let source = file(&circle("d", "bb/two.png"), &[("bb/two.png", &two)]);
    check(
        &mut target,
        insert(&source, false),
        &[("pic1", &one), ("pic2", &two), ("pic3", &two), ("d", &two)],
    );
    assert_eq!(target.construction().image_asset_count(), 3);
    assert_eq!(fill_names(&target), ["pic2"]);
}

#[test]
fn a_built_in_picture_keeps_its_path() {
    const ICON: &str = "/org/geogebra/common/icons/svg/common/play.svg";
    let (one, two) = (png(1), png(2));
    let source = file(
        &(button("play", ICON) + &circle("d", "bb/two.png")),
        &[("bb/two.png", &two)],
    );
    let mut target = file(&circle("c", "aa/one.png"), &[("aa/one.png", &one)]);
    check(
        &mut target,
        insert(&source, false),
        &[("c", &one), ("d", &two), ("play", ICON.as_bytes())],
    );
}

/// Pictures a file named: the reference has one table for them.
#[test]
fn two_pictures_of_one_archive_name_are_a_conflict() {
    let (one, two) = (png(1), png(2));
    let mut target = file(&image("p", "x/a.png"), &[("x/a.png", &one)]);
    let before = target.snapshot_text();
    let source = file(&image("q", "x/a.png"), &[("x/a.png", &two)]);
    let mut other = source.copy_for_insert().unwrap().unwrap();
    let error = target.insert_objects(&mut other, false).unwrap_err();
    assert_eq!(error, "another image is named `x/a.png`");
    assert_eq!(target.snapshot_text(), before);
    // One picture under one name is no conflict.
    let same = file(&image("q", "x/a.png"), &[("x/a.png", &one)]);
    check(
        &mut target,
        insert(&same, false),
        &[("p", &one), ("q", &one)],
    );
    assert_eq!(target.construction().image_asset_count(), 1);
}

/// The journal keeps one picture of an image object and a fill under the name
/// of the object, so the fill brings that name along.
#[test]
fn a_fill_with_the_picture_of_an_image_object_conflicts_like_it() {
    const NAME: &str = "x/a.png";
    let (one, two) = (png(1), png(2));
    let source = file(&(image("p", NAME) + &circle("d", NAME)), &[(NAME, &one)]);
    let mut target = file(&image("q", NAME), &[(NAME, &two)]);
    let error = target
        .paste_objects(&mut copy(&source, &["d"]))
        .unwrap_err();
    assert_eq!(error, "another image is named `x/a.png`");
    // A fill on its own has a name of the journal.
    let source = file(&circle("d", NAME), &[(NAME, &one)]);
    target.paste_objects(&mut copy(&source, &["d"])).unwrap();
    assert_eq!(shown(&target), expected(&[("d", &one), ("q", &two)]));
}

/// The journal does not say where a name comes from.
#[test]
fn a_file_name_without_extension_can_pass_for_a_numbered_one() {
    let (one, two) = (png(1), png(2));
    let mut target = file(&image("p", "pic1"), &[("pic1", &one)]);
    let source = file(&image("q", "pic1"), &[("pic1", &two)]);
    insert(&source, false)(&mut target);
    assert_eq!(shown(&target), expected(&[("p", &one), ("q", &two)]));
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The lines of the image object `label` with the picture `name`.
fn image_lines(label: &str, name: &str, bytes: &[u8]) -> String {
    let (name, bytes) = (hex(name.as_bytes()), hex(bytes));
    format!(
        "$imageAsset(_{name}, _{bytes})\n\
         {label} = $image(_{name}, 1, false, true, _, screen(0, 0))\n"
    )
}

#[test]
fn only_the_numbered_names_of_the_application_change() {
    let (one, two) = (png(1), png(2));
    for (name, numbered) in [
        ("fill1", true),
        ("pic1", true),
        ("icon1", true),
        ("export1", true),
        ("pic", false),
        ("photo1", false),
        ("pic1.png", false),
        ("images/image1.png", false),
    ] {
        let mut target = wb(&image_lines("p", name, &one));
        let source = wb(&image_lines("q", name, &two));
        let mut file = source.copy_for_insert().unwrap().unwrap();
        let inserted = target.insert_objects(&mut file, false);
        let bytes = [("p", one.as_slice()), ("q", &two)];
        if numbered {
            assert!(inserted.is_ok(), "{name}: {inserted:?}");
            assert_eq!(shown(&target), expected(&bytes), "{name}");
        } else {
            assert_eq!(
                inserted.unwrap_err(),
                format!("another image is named `{name}`")
            );
            assert_eq!(shown(&target), expected(&bytes[..1]), "{name}");
        }
    }
}

/// Images with pictures of their own; `shade` keeps those of two documents
/// apart.
fn gallery(label: &str, count: usize, shade: u8) -> Workbench {
    let mut w = Workbench::default();
    let lines = (1..=count).map(|i| {
        let [low, high] = (i as u16).to_le_bytes();
        let bytes = encode_png(1, 1, &[shade, high, low]).unwrap();
        image_lines(&format!("{label}{i}"), &format!("pic{i}"), &bytes)
    });
    w.load_script(&lines.collect::<String>()).unwrap();
    assert_eq!(w.construction().image_asset_count(), count);
    w
}

#[test]
fn a_copy_that_brings_too_many_pictures_is_refused() {
    use geo_import::export::MAX_INSERTED_IMAGE_ASSETS as MAX;
    let mut target = gallery("p", MAX / 2, 1);
    insert(&gallery("q", MAX - MAX / 2, 2), false)(&mut target);
    assert_eq!(target.construction().image_asset_count(), MAX);
    let more = gallery("p", 1, 3);
    let depth = target.undo_depth();
    let error = target
        .insert_objects(&mut more.copy_for_insert().unwrap().unwrap(), false)
        .unwrap_err();
    assert_eq!(error, "too many image assets to save this construction");
    assert_eq!(target.construction().image_asset_count(), MAX);
    assert_eq!(target.undo_depth(), depth);
    // A copy without a new picture, and one in place of an old one, fit.
    let mut copied = copy(&target, &["p1"]);
    target.paste_objects(&mut copied).unwrap();
    assert!(target.undo());
    insert(&more, true)(&mut target);
    assert_eq!(target.construction().image_asset_count(), MAX);
    assert_eq!(shown(&target)["p1"], shown(&more)["p1"]);
}

/// `geogebra_macro.xml` with one tool, which has an attribute we do not know.
fn tool(command: &str, icon: &str) -> String {
    format!(
        r#"<geogebra format="5.0"><macro cmdName="{command}" toolName="{command}" toolHelp=""
        iconFile="{icon}" showInToolBar="true" copyCaptions="true" native="{command}">
        <macroInput a0="A" a1="B"/><macroOutput a0="C"/><construction>
        <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
        <element type="point" label="B"><coords x="2" y="0" z="1"/></element>
        <command name="Midpoint"><input a0="A" a1="B"/><output a0="C"/></command>
        <element type="point" label="C"><coords x="1" y="0" z="1"/></element>
        </construction></macro></geogebra>"#
    )
}

const UNREADABLE: &str = r#"<element type="audio" label="sound"/>"#;
const POINT: &str = r#"<element type="point" label="P"><coords x="3" y="4" z="1"/></element>"#;

/// The icon every tool names and the bytes it has.
fn tool_icons(w: &Workbench) -> BTreeMap<String, (String, Vec<u8>)> {
    w.custom_tools()
        .iter()
        .map(|tool| {
            let icon = (tool.icon.clone(), tool.icon_data.to_vec());
            (tool.command.clone(), icon)
        })
        .collect()
}

fn entry(archive: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut bytes).unwrap();
    bytes
}

#[test]
fn a_partly_read_file_takes_the_pictures_of_an_inserted_one() {
    let (one, two) = (png(1), png(2));
    let own = archive(
        &(UNREADABLE.to_owned() + &circle("c", "aa/one.png")),
        &[("aa/one.png", &one)],
    );
    let source = file(&circle("c", "bb/two.png"), &[("bb/two.png", &two)]);
    for (overwrite, pictures) in [
        (false, vec![("c", one.as_slice()), ("c_{1}", &two)]),
        (true, vec![("c", two.as_slice())]),
    ] {
        let mut w = Workbench::default();
        w.load_bytes(&own, "partly.ggb").unwrap();
        assert_eq!(w.file_import_losses(), (1, 0));
        insert(&source, overwrite)(&mut w);
        let saved = w.preserve_native_save(w.export_ggb(None).unwrap()).unwrap();
        assert_eq!(entry(&saved, "aa/one.png"), one);
        let mut again = Workbench::default();
        again.load_bytes(&saved, "saved.ggb").unwrap();
        assert_eq!(again.file_import_losses(), (1, 0));
        assert_eq!(shown(&again), expected(&pictures), "overwrite {overwrite}");
    }
}

#[test]
fn an_inserted_tool_leaves_the_icons_of_the_file_as_they_were() {
    let (one, two) = (png(1), png(2));
    let own = tool("Mid", "icon.png");
    let mut w = Workbench::default();
    w.load_bytes(
        &archive(
            &(UNREADABLE.to_owned() + POINT),
            &[("geogebra_macro.xml", own.as_bytes()), ("icon.png", &one)],
        ),
        "partly.ggb",
    )
    .unwrap();
    assert_eq!(w.file_import_losses(), (1, 0));
    let other = tool("Half", "icon.png");
    let source = file(
        POINT,
        &[("geogebra_macro.xml", other.as_bytes()), ("icon.png", &two)],
    );
    insert(&source, false)(&mut w);
    // The document knows the tool by now.
    insert(&source, false)(&mut w);
    assert_eq!(w.custom_tools().len(), 2);
    for moved in [false, true] {
        if moved {
            w.move_custom_tools(&["Half".into()], true).unwrap();
            assert_eq!(w.custom_tools()[0].command, "Half");
        }
        let saved = w.preserve_native_save(w.export_ggb(None).unwrap()).unwrap();
        let mut again = Workbench::default();
        again.load_bytes(&saved, "saved.ggb").unwrap();
        assert_eq!(again.file_import_losses(), (1, 0));
        let icons = tool_icons(&again);
        assert_eq!(icons.len(), 2);
        assert_eq!(icons["Mid"], ("icon.png".into(), one.clone()));
        assert_eq!(icons["Half"], ("icon1.png".into(), two.clone()));
        let tools = String::from_utf8(entry(&saved, "geogebra_macro.xml")).unwrap();
        assert!(tools.contains(r#"native="Mid""#), "{tools}");
    }
}

#[test]
fn a_thumbnail_does_not_replace_the_icon_of_its_name() {
    const NAME: &str = "geogebra_thumbnail.png";
    let (one, two) = (png(1), png(2));
    let tools = tool("Mid", NAME);
    let entries: [(&str, &[u8]); 2] = [("geogebra_macro.xml", tools.as_bytes()), (NAME, &one)];
    for elements in [POINT.to_owned(), UNREADABLE.to_owned() + POINT] {
        let mut w = Workbench::default();
        w.load_bytes(&archive(&elements, &entries), "tool.ggb")
            .unwrap();
        let edited = w
            .export_ggb_with_spreadsheet(None, false, false, None, [0, 0], Some(&two))
            .unwrap();
        let saved = w.preserve_native_save(edited).unwrap();
        assert_eq!(entry(&saved, NAME), two);
        let mut again = Workbench::default();
        again.load_bytes(&saved, "saved.ggb").unwrap();
        assert_eq!(tool_icons(&again)["Mid"].1, one);
        // Nothing takes the name when no thumbnail is written.
        let saved = w.preserve_native_save(w.export_ggb(None).unwrap()).unwrap();
        again.load_bytes(&saved, "saved.ggb").unwrap();
        assert_eq!(tool_icons(&again)["Mid"], (NAME.into(), one.clone()));
    }
}

#[test]
fn copied_buttons_and_bars_keep_the_preset_when_a_neighbour_is_cleared() {
    use crate::chart_parts::Parts;
    use crate::fill::PRESET_IMAGES;
    let preset = &PRESET_IMAGES[1];
    let (btn, chart) = (["btn".to_owned()], ["bars".to_owned()]);
    let mut source = wb("btn = Button(\"Pause\")\nbars = BarChart({1, 2}, {3, 4})");
    source.set_fill_preset(&btn, 0, Some(preset)).unwrap();
    source.set_fill_preset(&chart, 1, Some(preset)).unwrap();
    source.set_fill_preset(&chart, 2, Some(preset)).unwrap();
    let source = reopened(&source);
    let tile = png(7);
    let mut target = file(&circle("c", "a.png"), &[("a.png", &tile)]);
    target
        .paste_objects(&mut copy(&source, &["btn", "bars"]))
        .unwrap();
    let check = |doc: &Workbench, show_button: bool, first: bool| {
        let c = doc.construction();
        let pictures = shown(doc);
        assert_eq!(pictures["c"], tile);
        assert_eq!(
            pictures.get("btn").map(Vec::as_slice),
            show_button.then_some(preset.path.as_bytes())
        );
        let parts = Parts::of(c, doc.saved_style("bars"), c.id("bars").unwrap());
        let shown = |number| parts.get(number).and_then(|part| part.image.cloned());
        assert_eq!(shown(1), if first { preset.asset() } else { None });
        assert_eq!(shown(2), preset.asset());
        assert_eq!(c.image_asset_count(), 1);
    };
    check(&target, true, true);
    check(&reopened(&target), true, true);
    // CopyPasteD retains both bar images but the temporary numeric
    // element is not fillable. FillingModel offers the edit again
    // when the journal has rebuilt the chart and its drawing.
    assert_eq!(
        target.set_fill_preset(&chart, 1, None),
        Err(crate::properties::EditError::InvalidValue)
    );
    check(&target, true, true);
    assert!(target.undo());
    assert!(target.redo());
    check(&target, true, true);
    target.set_fill_preset(&btn, 0, None).unwrap();
    target.set_fill_preset(&chart, 1, None).unwrap();
    check(&target, false, false);
    check(&reopened(&target), false, false);
    assert!(target.undo());
    check(&target, false, true);
    assert!(target.undo());
    check(&target, true, true);
    assert!(target.delete_label("btn"));
    check(&reopened(&target), false, true);
    assert!(target.undo());
    check(&reopened(&target), true, true);
}

#[test]
fn the_last_widget_picture_does_not_replace_another_objects_archive_entry() {
    let (a, b) = (png(50), png(180));
    let color = r#"<objColor r="0" g="0" b="0" alpha="0" image="a.png"/>"#;
    let tag = r#"<file name="b.png"/>"#;
    for (first, last, active) in [(color, tag, &b), (tag, color, &a)] {
        let elements = format!(
            r#"{}{}
            <element type="button" label="run">{first}{last}</element>
            <element type="textfield" label="field">{first}{last}</element>"#,
            image("im1", "a.png"),
            image("im2", "b.png")
        );
        let w = file(&elements, &[("a.png", &a), ("b.png", &b)]);
        let pictures = expected(&[("im1", &a), ("im2", &b), ("run", active), ("field", active)]);
        assert_eq!(shown(&w), pictures);
        for doc in [&w, &restored(&w)] {
            assert_eq!(shown(doc), pictures);
            let archive = reopened(doc);
            assert_eq!(shown(&archive), pictures);
            assert_eq!(shown(&restored(&archive)), pictures);
        }
    }
}
