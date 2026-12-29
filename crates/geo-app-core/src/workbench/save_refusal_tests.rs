use super::*;
use std::io::Write;

/// Point A, the object `second` and a command that the import skips.
fn partly_read(second: &str, between: &str) -> String {
    format!(
        r#"<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/></element>{between}
{second}
<command name="NoSuchCommand"><input a0="A"/><output a0="Native"/></command>
<element type="point" label="Native"><coords x="1" y="1" z="1"/></element>
</construction></geogebra>"#
    )
}

const B: &str = r#"<element type="point" label="B"><coords x="3" y="4" z="1"/></element>"#;

fn opened(bytes: &[u8]) -> Workbench {
    let mut w = Workbench::default();
    w.load_bytes(bytes, "partly.ggb").unwrap();
    assert_eq!(w.file_import_losses(), (1, 0));
    w
}

/// An archive with two pictures; the second one gets the name `second`.
fn archive(xml: &str, second: &[u8; 7]) -> Vec<u8> {
    archive_with(xml, second, ("more.xml", TWICE))
}

const TWICE: &str = r#"<geogebra format="5.0" format="5.0"></geogebra>"#;

/// The same with one more entry.
fn archive_with(xml: &str, second: &[u8; 7], more: (&str, &str)) -> Vec<u8> {
    let mut output = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let entries = [
        ("geogebra.xml", xml),
        more,
        ("one.png", "1"),
        ("two.png", "2"),
    ];
    for (name, data) in entries {
        output.start_file(name, options).unwrap();
        output.write_all(data.as_bytes()).unwrap();
    }
    let mut bytes = output.finish().unwrap().into_inner();
    for at in 0..bytes.len() - 7 {
        if &bytes[at..at + 7] == b"two.png" {
            bytes[at..at + 7].copy_from_slice(second);
        }
    }
    bytes
}

#[test]
fn the_error_of_the_first_export_is_the_reason_not_to_save_over() {
    let caption = B.replace("/></element>", "/><caption val=\"a\0b\"/></element>");
    let w = opened(partly_read(&caption, "").as_bytes());
    let error = w.export_ggb(None).unwrap_err().to_string();
    assert!(!w.can_save_native());
    assert_eq!(w.preserve_native_save(Vec::new()), Err(error));
}

#[test]
fn a_lost_root_is_the_reason_not_to_save_over() {
    let roots = r#"<element type="numeric" label="b"><value val="10"/></element>
<expression label="f" exp="f(x) = sin(x)" type="function"/><element type="function" label="f"/>
<command name="Roots"><input a0="f" a1="1" a2="b"/><output a0="C" a1="D" a2="E"/></command>
<element type="point" label="C"/><element type="point" label="D"/><element type="point" label="E"/>"#;
    let mut w = opened(partly_read(roots, "").as_bytes());
    assert!(w.can_save_native());
    let b = w.construction().id("b").unwrap();
    assert!(w.set_number(b, 4.0));
    let reason = w.preserve_native_save(Vec::new()).unwrap_err();
    assert!(reason.contains("miejsca zerowego"), "{reason}");
}

/// The text of the entry `name` of an archive, if it has one.
fn entry_text(archive: &[u8], name: &str) -> Option<String> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
    let mut text = String::new();
    zip.by_name(name).ok()?.read_to_string(&mut text).unwrap();
    Some(text)
}

/// `ChartStyle.barXML` writes the name a bar keeps for a picture its file
/// lacked. Pasted into a file that retains an entry of exactly that name, the
/// bar would show that entry after a save over the file: the save is refused,
/// and known to be before it is tried.
#[test]
fn a_pasted_missing_bar_picture_named_as_a_retained_entry_is_not_saved_over() {
    use super::chart_parts_tests::{bar_chart, color_tags};
    use crate::chart_parts::Parts;
    const NAME: &str = "missing.png";
    let tags = format!(
        "{}<tag key=\"barFillType\" barNumber=\"2\" value=\"9\"/>\n\
         <tag key=\"barImage\" barNumber=\"2\" value=\"{NAME}\"/>\n",
        color_tags([1, 3].into_iter())
    );
    let mut from = Workbench::default();
    from.load_bytes(bar_chart(3, &tags).as_bytes(), "bars.ggb")
        .unwrap();
    let whole = partly_read(B, "");
    // The partly read file with the entry `entry`, and the chart pasted.
    let pasted = |entry: &str| {
        let mut w = opened(&archive_with(&whole, b"two.png", (entry, "opaque")));
        assert!(w.can_save_native(), "{entry}");
        let mut copied = from.copy_objects(&["bars".to_owned()]).unwrap().unwrap();
        let labels = w.paste_objects(&mut copied).unwrap();
        {
            let c = w.construction();
            let chart = labels.iter().find(|label| {
                let id = c.id(label).unwrap();
                c.has_chart_parts(id)
            });
            let chart = chart.unwrap();
            let parts = Parts::of(c, w.saved_style(chart), c.id(chart).unwrap());
            assert_eq!(parts.missing_image(2), Some(NAME), "{entry}");
        }
        w
    };
    let saved = |w: &Workbench| w.preserve_native_save(w.export_ggb(None).unwrap());
    let named = format!(r#"value="{NAME}""#);

    let mut w = pasted(NAME);
    assert!(!w.can_save_native());
    let reason = w.native_save_refusal().unwrap().to_owned();
    assert!(reason.contains("brakujący obraz"), "{reason}");
    assert_eq!(saved(&w), Err(format!("{reason}: „{NAME}”")));
    // Without the pasted chart the file takes changes again.
    assert!(w.undo());
    assert!(w.can_save_native());
    assert_eq!(w.native_save_refusal(), None);
    let bytes = saved(&w).unwrap();
    assert_eq!(entry_text(&bytes, NAME).as_deref(), Some("opaque"));
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(!xml.contains(&named), "{xml}");
    assert!(w.redo());
    assert!(!w.can_save_native());
    assert!(saved(&w).is_err());
    // A copy saved apart is a whole file of its own, as after any refusal.
    w.saved_native_copy();
    assert!(w.can_save_native());
    assert_eq!(w.file_import_losses(), (0, 0));
    let edited = w.export_ggb(None).unwrap();
    assert_eq!(w.preserve_native_save(edited.clone()), Ok(edited));

    // An entry of another name, spelling or directory is not the one a
    // reader finds: the chart keeps its name and the entry its data.
    for entry in ["other.png", "Missing.png", "images/missing.png"] {
        let w = pasted(entry);
        assert!(w.can_save_native(), "{entry}");
        assert_eq!(w.native_save_refusal(), None, "{entry}");
        let bytes = saved(&w).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert_eq!(xml.matches(&named).count(), 1, "{entry}: {xml}");
        assert!(xml.contains("NoSuchCommand"), "{entry}: {xml}");
        assert_eq!(entry_text(&bytes, entry).as_deref(), Some("opaque"));
        assert_eq!(entry_text(&bytes, NAME), None, "{entry}");
    }
}

/// Each file opens, but a change cannot be written into it: the merge refuses
/// it, or leaves the old state of a section that is not the first one right
/// under the root.
#[test]
fn a_file_that_takes_no_changes_is_not_saved_over() {
    let whole = partly_read(B, "");
    let twice = partly_read(&B.replace(r#"label="B""#, r#"label="B" label="B""#), "");
    let files = [
        ("one attribute twice", twice.into_bytes()),
        ("two roots", format!("{whole}<geogebra/>").into_bytes()),
        (
            "two sections",
            partly_read(B, "</construction><construction>").into_bytes(),
        ),
        ("a name that is not UTF-8", archive(&whole, b"tw\xf3.png")),
        (
            "a root of another name",
            archive(&whole.replace("geogebra", "document"), b"two.png"),
        ),
        (
            "a nested section",
            whole
                .replace("<construction>", "<part><construction>")
                .replace("</construction>", "</construction></part>")
                .into_bytes(),
        ),
        (
            "a nested section after the first",
            partly_read("", "")
                .replace(
                    "</construction>",
                    &format!("</construction><part><construction>{B}</construction></part>"),
                )
                .into_bytes(),
        ),
        (
            "default styles with one attribute twice",
            archive_with(&whole, b"two.png", ("geogebra_defaults2d.xml", TWICE)),
        ),
        (
            "default styles with a root of another name",
            archive_with(
                &whole,
                b"two.png",
                ("geogebra_defaults2d.xml", "<defaults/>"),
            ),
        ),
        (
            "tools with one attribute twice",
            archive_with(&whole, b"two.png", ("geogebra_macro.xml", TWICE)),
        ),
        (
            "a spreadsheet view with one attribute twice",
            archive_with(&whole, b"two.png", ("geokernel_spreadsheet.xml", TWICE)),
        ),
    ];
    assert!(opened(&archive(&whole, b"two.png")).can_save_native());
    for (name, bytes) in files {
        let mut w = opened(&bytes);
        assert!(!w.can_save_native(), "{name}");
        assert!(w.preserve_native_save(Vec::new()).is_err(), "{name}");
        let b = w.construction().id("B").unwrap();
        assert!(w.move_point(b, 5.0, 6.0));
        let mut copy = Workbench::default();
        copy.load_bytes(&w.export_ggb(None).unwrap(), "copy.ggb")
            .unwrap();
        let c = copy.construction();
        assert_eq!(c.point(c.id("B").unwrap()), Some((5.0, 6.0)), "{name}");
    }
}
