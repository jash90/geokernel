//! Pictures and tool icons of an inserted file after a save.

use super::*;

/// The document of an archive with these elements and one tool; the file is
/// read in full, or only in part when an element is unreadable.
fn with_tool(elements: &str, command: &str, icon: &str, entries: &[(&str, &[u8])]) -> Workbench {
    let tools = tool(command, icon);
    let entries: Vec<_> = entries
        .iter()
        .copied()
        .chain([("geogebra_macro.xml", tools.as_bytes())])
        .collect();
    let mut w = Workbench::default();
    w.load_bytes(&archive(elements, &entries), "tool.ggb")
        .unwrap();
    w
}

/// The archive a save writes over the file the document came from.
fn saved(w: &Workbench, thumbnail: Option<&[u8]>) -> (Vec<u8>, Workbench) {
    let edited = w
        .export_ggb_with_spreadsheet(None, false, false, None, [0, 0], thumbnail)
        .unwrap();
    let saved = w.preserve_native_save(edited).unwrap();
    let mut again = Workbench::default();
    again.load_bytes(&saved, "saved.ggb").unwrap();
    (saved, again)
}

/// An icon we cannot read is still the icon of its tool.
#[test]
fn an_inserted_tool_does_not_give_its_icon_to_another() {
    const NAME: &str = "icon.png";
    let (one, damaged) = (png(1), b"no picture".repeat(300_000));
    let partly = UNREADABLE.to_owned() + POINT;
    for elements in [POINT, &partly] {
        for own in [&damaged, &one] {
            let mut w = with_tool(elements, "Mid", NAME, &[(NAME, own.as_slice())]);
            let other = if own == &one { &damaged } else { &one };
            let source = with_tool(POINT, "Half", NAME, &[(NAME, other.as_slice())]);
            let icons = tool_icons(&w);
            assert_eq!(icons["Mid"].1.is_empty(), own == &damaged);
            insert(&source, false)(&mut w);
            let (bytes, again) = saved(&w, None);
            let icons = tool_icons(&again);
            let read = |own: &Vec<u8>| if own == &one { one.clone() } else { Vec::new() };
            assert_eq!(icons["Mid"], (NAME.into(), read(own)), "{elements}");
            assert_eq!(
                icons["Half"],
                ("icon1.png".into(), read(other)),
                "{elements}"
            );
            if elements == partly {
                assert_eq!(entry(&bytes, NAME), **own);
                let tools = String::from_utf8(entry(&bytes, "geogebra_macro.xml")).unwrap();
                assert!(tools.contains(r#"native="Mid""#), "{tools}");
            }
        }
    }
}

/// `writeImageToZip` ignores an entry whose name an earlier one has, and the
/// thumbnail comes after the pictures.
#[test]
fn a_thumbnail_does_not_replace_a_picture_of_its_name() {
    const NAME: &str = "geogebra_thumbnail.png";
    let (one, two) = (png(1), png(2));
    for elements in [image("p", NAME), circle("p", NAME)] {
        let mut w = Workbench::default();
        let own = archive(
            &(UNREADABLE.to_owned() + &elements),
            &[(NAME, one.as_slice())],
        );
        w.load_bytes(&own, "partly.ggb").unwrap();
        assert_eq!(w.file_import_losses(), (1, 0));
        let (bytes, again) = saved(&w, Some(&two));
        assert_eq!(shown(&again), expected(&[("p", &one)]));
        assert_eq!(entry(&bytes, NAME), one);
        assert_eq!(again.file_import_losses(), (1, 0));
        // Without the picture the name is the one of the thumbnail.
        let id = w.construction().id("p").unwrap();
        assert!(w.delete(id));
        let (bytes, _) = saved(&w, Some(&two));
        assert_eq!(entry(&bytes, NAME), two);
    }
}

/// A save can give the icon of a tool another name.
#[test]
fn a_tool_is_known_again_by_its_icon_after_a_save() {
    let (one, two) = (png(1), png(2));
    let mut w = with_tool(POINT, "Mid", "icon.png", &[("icon.png", &one)]);
    let source = with_tool(POINT, "Half", "icon.png", &[("icon.png", &two)]);
    insert(&source, false)(&mut w);
    let (_, mut again) = saved(&w, None);
    assert_eq!(
        tool_icons(&again)["Half"],
        ("icon1.png".into(), two.clone())
    );
    insert(&source, false)(&mut again);
    assert_eq!(tool_icons(&again), tool_icons(&saved(&w, None).1));
    // The same tool with another icon is another tool.
    let other = with_tool(POINT, "Half", "icon.png", &[("icon.png", &one)]);
    insert(&other, false)(&mut again);
    let icons = tool_icons(&again);
    assert_eq!(icons.len(), 3, "{icons:?}");
    assert_eq!(icons["Half1"], ("icon.png".into(), one));
}
