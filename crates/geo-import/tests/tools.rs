//! Custom tools of hostile and of damaged files.

use geo_import::tools::{is_command, read, renamed_in};
use geo_kernel::kernel::image::{encode_png, RasterAsset};
use geo_kernel::kernel::tools::{Tool, Tools};
use std::sync::Arc;

fn midpoint(command: &str, inner: &str) -> String {
    let point = |label: &str, x: f64| {
        format!("<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"0\" z=\"1\"/></element>")
    };
    format!(
        "<macro cmdName=\"{command}\" toolName=\"\" toolHelp=\"\" iconFile=\"\" \
         showInToolBar=\"true\" copyCaptions=\"true\"><macroInput a0=\"A\" a1=\"B\"/>\
         <macroOutput a0=\"C\"/><construction>{}{}<command name=\"{inner}\">\
         <input a0=\"A\" a1=\"B\"/><output a0=\"C\"/></command>{}</construction></macro>",
        point("A", 0.0),
        point("B", 2.0),
        point("C", 1.0),
    )
}

fn file(tools: &[String]) -> Vec<u8> {
    format!("<geogebra format=\"5.0\">{}</geogebra>", tools.concat()).into_bytes()
}

fn commands(tools: &[std::sync::Arc<geo_kernel::kernel::tools::Tool>]) -> Vec<&str> {
    tools.iter().map(|tool| tool.command.as_str()).collect()
}

#[test]
fn a_tool_reads_and_is_written_as_it_was() {
    let text = file(&[midpoint("Mid", "Midpoint"), midpoint("Twice", "Mid")]);
    let library = read(&text, &Tools::default()).unwrap();
    assert!(library.notes.is_empty(), "{:?}", library.notes);
    assert_eq!(commands(&library.tools), ["Mid", "Twice"]);
    assert_eq!(library.tools[1].uses, [("mid".to_string(), 0)]);
    let saved = geo_import::export::tools::ggt(&library.tools).unwrap();
    let again = read(&saved, &Tools::default()).unwrap();
    assert_eq!(again, library);
    // read into a document that has them they take other names
    let more = read(&saved, &Tools::new(library.tools)).unwrap();
    assert_eq!(more.tools.len(), 2);
    assert!(more
        .tools
        .iter()
        .all(|t| !["Mid", "Twice"].contains(&t.command.as_str())));
}

#[test]
fn a_tool_that_runs_itself_is_left_out() {
    for tools in [
        vec![midpoint("Loop", "Loop")],
        vec![midpoint("One", "Two"), midpoint("Two", "One")],
    ] {
        let library = read(&file(&tools), &Tools::default()).unwrap();
        assert_eq!(library.tools.len(), 0, "{:?}", library.notes);
        assert_eq!(library.notes.len(), tools.len());
    }
}

#[test]
fn damaged_tools_are_notes_or_errors() {
    let good = midpoint("Mid", "Midpoint");
    for (bad, with) in [
        ("cmdName=\"Mid\"", "cmdName=\"\""),
        ("cmdName=\"Mid\"", "cmdName=\"a b\""),
        ("macroInput a0=\"A\"", "macroInput a0=\"Z\""),
        ("macroInput a0=\"A\"", "macroInput a0=\"B\""),
        ("macroOutput a0=\"C\"", "macroOutput a0=\"A\""),
        ("macroOutput a0=\"C\"", "macroOutput a0=\"Z\""),
        (
            "type=\"point\" label=\"A\"",
            "type=\"polyhedron\" label=\"A\"",
        ),
    ] {
        assert!(good.contains(bad));
        let text = file(&[good.replacen(bad, with, 1), midpoint("Fine", "Midpoint")]);
        let library = read(&text, &Tools::default()).unwrap();
        assert_eq!(commands(&library.tools), ["Fine"], "{with}");
        assert_eq!(library.notes.len(), 1, "{with}");
    }
    let text = file(&[good]);
    for end in (0..text.len()).step_by(7) {
        // no panic, whatever comes out
        let _ = read(&text[..end], &Tools::default());
    }
    assert!(read(b"PK\x03\x04", &Tools::default()).is_err());
}

#[test]
fn a_document_keeps_its_tools() {
    let text = file(&[midpoint("Mid", "Midpoint")]);
    let library = read(&text, &Tools::default()).unwrap();
    let mut c = geo_kernel::Construction::new();
    c.set_tools(Tools::new(library.tools.clone()));
    for line in ["P = (0, 0)", "Q = (4, 2)", "M = Mid(P, Q)"] {
        geo_kernel::script::exec(&mut c, line).unwrap();
    }
    let lines = ["P = (0, 0)", "Q = (4, 2)", "M = Mid(P, Q)"];
    let labels: Vec<[String; 1]> = lines.iter().map(|l| [l[..1].to_owned()]).collect();
    let definitions = lines
        .iter()
        .zip(&labels)
        .map(|(line, outputs)| geo_import::export::Definition { line, outputs });
    let bytes = geo_import::export::ggb(&c, definitions, &Default::default()).unwrap();
    let imported = geo_import::import(&bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert_eq!(commands(&imported.tools), ["Mid"]);
    let again = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert_eq!(
        again.value(again.id("M").unwrap()),
        c.value(c.id("M").unwrap())
    );
}

#[test]
fn a_rename_follows_the_calls_only() {
    let xml = "<command name=\"Mid\"/><e exp=\"x(Mid(A, B)) + Mid[A, B] + Middle(A) + aMid(B)\" l=\"Mid\"/>";
    assert_eq!(
        renamed_in(xml, "Mid", "M2"),
        "<command name=\"M2\"/><e exp=\"x(M2(A, B)) + M2[A, B] + Middle(A) + aMid(B)\" l=\"Mid\"/>"
    );
    assert!(is_command("Mid_1") && !is_command("1Mid") && !is_command("Mid B"));
}

/// Tools `T0`, `T1`, ... with these icons.
fn tools_with_icons(icons: &[(&str, &[u8])]) -> Vec<Arc<Tool>> {
    let text: Vec<_> = (0..icons.len())
        .map(|i| midpoint(&format!("T{i}"), "Midpoint"))
        .collect();
    let library = read(&file(&text), &Tools::default()).unwrap();
    let mut tools = library.tools;
    assert_eq!(tools.len(), icons.len());
    for (tool, (name, data)) in tools.iter_mut().zip(icons) {
        let tool = Arc::make_mut(tool);
        tool.icon = (*name).into();
        tool.icon_data = (*data).into();
    }
    tools
}

/// The icon every tool names and the bytes it has.
fn icons(tools: &[Arc<Tool>]) -> Vec<(&str, &[u8])> {
    let icons = tools.iter();
    icons
        .map(|tool| (tool.icon.as_str(), &*tool.icon_data))
        .collect()
}

fn entry(archive: &[u8], name: &str) -> Vec<u8> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut bytes).unwrap();
    bytes
}

fn entry_count(archive: &[u8]) -> usize {
    zip::ZipArchive::new(std::io::Cursor::new(archive))
        .unwrap()
        .len()
}

/// An archive with `tools`, one filled circle and maybe a thumbnail.
fn document(
    tools: Vec<Arc<Tool>>,
    picture: Option<(&str, &[u8])>,
    thumbnail: Option<&[u8]>,
) -> Vec<u8> {
    use geo_import::export::{ggb, Definition, Fill, FillImage, ObjectStyle, Presentation};
    let line = "k = Circle((0, 0), 1)";
    let mut c = geo_kernel::script::load(line).unwrap();
    c.set_tools(Tools::new(tools));
    let fill = picture.map(|(name, bytes)| Fill {
        pattern: Fill::IMAGE_PATTERN,
        image: Some(FillImage::Raster(
            RasterAsset::decode(bytes.to_vec()).unwrap().into(),
        )),
        image_name: Some(name.into()),
        ..Default::default()
    });
    let style = ObjectStyle {
        color: Some([0, 0, 0]),
        alpha: Some(1.0),
        fill: fill.map(Box::new),
        ..Default::default()
    };
    let mut presentation = Presentation {
        thumbnail,
        ..Default::default()
    };
    presentation.object_styles.insert("k", &style);
    let outputs = ["k".to_string()];
    let definition = Definition {
        line,
        outputs: &outputs,
    };
    ggb(&c, [definition], &presentation).unwrap()
}

fn png(shade: u8) -> Vec<u8> {
    encode_png(2, 1, &[shade; 6]).unwrap()
}

#[test]
fn different_icons_of_one_name_are_saved_apart() {
    let (one, two, three) = (png(1), png(2), png(3));
    let tools = tools_with_icons(&[
        ("a/icon.png", &one),
        ("a/icon.png", &two),
        ("a/icon.png", &one),
        ("a/icon.png", &two),
        // This one has the name the second would take.
        ("a/icon1.png", &three),
        // An icon whose file is missing keeps its name to itself.
        ("a/icon2.png", &[]),
        ("", &[]),
    ]);
    let expected: Vec<(&str, &[u8])> = vec![
        ("a/icon.png", &one),
        ("a/icon3.png", &two),
        ("a/icon.png", &one),
        ("a/icon3.png", &two),
        ("a/icon1.png", &three),
        ("a/icon2.png", &[]),
        ("", &[]),
    ];
    let alone = geo_import::export::tools::ggt(&tools).unwrap();
    assert_eq!(entry_count(&alone), 4);
    let again = read(&alone, &Tools::default()).unwrap();
    assert_eq!(icons(&again.tools), expected);
    let saved = document(tools, None, None);
    assert_eq!(icons(&geo_import::import(&saved).unwrap().tools), expected);
    // What was read is written as it is.
    let twice = geo_import::export::tools::ggt(&again.tools).unwrap();
    assert_eq!(read(&twice, &Tools::default()).unwrap(), again);
}

/// The older tool keeps its name wherever the manager moves it, so that a
/// save over the source file does not take it for a changed one.
#[test]
fn the_older_of_two_tools_keeps_the_name_of_its_icon() {
    let (one, two) = (png(1), png(2));
    let mut tools = tools_with_icons(&[("icon.png", &one), ("icon.png", &two)]);
    tools.swap(0, 1);
    assert!(tools[0].uid > tools[1].uid);
    let saved = geo_import::export::tools::ggt(&tools).unwrap();
    let again = read(&saved, &Tools::default()).unwrap();
    assert_eq!(
        icons(&again.tools),
        [("icon1.png", &*two), ("icon.png", &*one)]
    );
}

/// An icon we could not read is no other tool's icon, and a tool whose icon we
/// have does not lend it.
#[test]
fn a_tool_without_its_icon_does_not_get_the_one_of_another() {
    let one = png(1);
    for data in [[&[][..], &one], [&one, &[]]] {
        let tools = tools_with_icons(&data.map(|data| ("icon.png", data)));
        let expected = [("icon.png", data[0]), ("icon1.png", data[1])];
        for picture in [None, Some(("tile.png", one.as_slice()))] {
            let saved = document(tools.clone(), picture, None);
            assert_eq!(icons(&geo_import::import(&saved).unwrap().tools), expected);
        }
    }
    // It can still be a picture of the document.
    let tools = tools_with_icons(&[("tile.png", &[])]);
    let saved = document(tools, Some(("tile.png", &one)), None);
    let imported = geo_import::import(&saved).unwrap();
    assert_eq!(icons(&imported.tools), [("tile.png", one.as_slice())]);
}

#[test]
fn an_icon_and_a_picture_of_one_name_are_saved_apart() {
    let (one, two) = (png(1), png(2));
    let picture = |saved: &[u8]| {
        let imported = geo_import::import(saved).unwrap();
        let fill = imported.object_styles["k"].fill.clone().unwrap();
        let Some(geo_import::export::FillImage::Raster(asset)) = fill.image else {
            panic!("no picture")
        };
        (fill.image_name.unwrap(), asset.bytes().to_vec())
    };
    let plain = entry_count(&document(
        tools_with_icons(&[("", &[])]),
        Some(("tile.png", &one)),
        None,
    ));
    for (icon, name, entries) in [(&two, "tile1.png", plain + 1), (&one, "tile.png", plain)] {
        let tools = tools_with_icons(&[("tile.png", icon)]);
        let saved = document(tools, Some(("tile.png", &one)), None);
        assert_eq!(picture(&saved), ("tile.png".to_string(), one.clone()));
        let imported = geo_import::import(&saved).unwrap();
        assert_eq!(icons(&imported.tools), [(name, &**icon)]);
        assert_eq!(entry_count(&saved), entries);
    }
}

#[test]
fn an_icon_named_like_a_file_of_the_format_is_saved_beside_it() {
    let (one, two) = (png(1), png(2));
    let thumbnail = "geogebra_thumbnail.png";
    let saved = document(
        tools_with_icons(&[(thumbnail, &one), ("geogebra_macro.xml", &one)]),
        None,
        Some(&two),
    );
    assert_eq!(entry(&saved, thumbnail), two);
    let imported = geo_import::import(&saved).unwrap();
    assert_eq!(
        icons(&imported.tools),
        [
            ("geogebra_thumbnail1.png", &*one),
            ("geogebra_thumbnail1.png", &*one)
        ]
    );
    // Without a thumbnail, or with the same one, the name is free.
    for picture in [None, Some(one.as_slice())] {
        let saved = document(tools_with_icons(&[(thumbnail, &one)]), None, picture);
        let imported = geo_import::import(&saved).unwrap();
        assert_eq!(icons(&imported.tools), [(thumbnail, &*one)]);
    }
}

/// Files without a platform list the parts of a clipped line backwards.
#[test]
fn the_parts_of_a_clipped_line_in_an_old_tool_keep_their_names() {
    let points = [
        ("A", 0, 0),
        ("B", 6, 0),
        ("C", 6, 5),
        ("D", 3, 1),
        ("E", 0, 5),
        ("F", 0, 2),
        ("G", 1, 2),
    ];
    let inputs: String = points
        .iter()
        .enumerate()
        .map(|(i, (label, ..))| format!(" a{i}=\"{label}\""))
        .collect();
    let points: String = points
        .iter()
        .map(|(label, x, y)| {
            format!("<element type=\"point\" label=\"{label}\"><coords x=\"{x}\" y=\"{y}\" z=\"1\"/></element>")
        })
        .collect();
    let file = |platform: &str, parts: &str| {
        format!(
            "<geogebra format=\"5.0\"{platform}><macro cmdName=\"Parts\" toolName=\"\" toolHelp=\"\" \
             iconFile=\"\"><macroInput{inputs}/><macroOutput a0=\"s\" a1=\"t\"/><construction>{points}\
             <command name=\"Polygon\"><input a0=\"A\" a1=\"B\" a2=\"C\" a3=\"D\" a4=\"E\"/>\
             <output a0=\"q\" a1=\"a\" a2=\"b\" a3=\"c\" a4=\"d\" a5=\"e\"/></command>\
             <command name=\"Line\"><input a0=\"F\" a1=\"G\"/><output a0=\"g\"/></command>\
             <element type=\"line\" label=\"g\"></element>\
             <command name=\"IntersectPath\"><input a0=\"g\" a1=\"q\"/><output {parts}/></command>\
             <element type=\"segment\" label=\"s\"></element>\
             <element type=\"segment\" label=\"t\"></element></construction></macro></geogebra>"
        )
    };
    let read = |file: String| read(file.as_bytes(), &Tools::default()).unwrap();
    let now = read(file(" platform=\"d\"", "a0=\"t\" a1=\"s\""));
    assert!(now.notes.is_empty(), "{:?}", now.notes);
    assert_eq!(commands(&now.tools), ["Parts"]);
    assert_eq!(read(file("", "a0=\"s\" a1=\"t\"")), now);
}
