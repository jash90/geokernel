//! What the options of a document change, against the reference classes
//! named in each test.

use super::*;

fn saved(wb: &Workbench) -> String {
    let bytes = wb.export_ggb(None).unwrap();
    geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned()
}

fn number(wb: &Workbench, label: &str) -> f64 {
    let c = wb.construction();
    match c.value(c.id(label).unwrap()) {
        Value::Number(v) => v,
        other => panic!("`{label}` is {other:?}"),
    }
}

/// `MyXMLHandler.startScriptingElement` and `App.getScriptingXML`: the
/// flags of a file are kept, a disabled document runs no script and a
/// blocked one no update script until `RunUpdateScript` succeeds.
#[test]
fn the_scripting_flags_of_a_file_are_followed_and_written_back() {
    let mut wb = Workbench::default();
    wb.load_script("a = 1\nb = 0\nB = (0, 0)").unwrap();
    wb.set_scripts_allowed(true);
    wb.attach_script("B", "click", "SetValue(b, b + 1)")
        .unwrap();
    wb.attach_script("a", "update", "SetValue(b, 10)").unwrap();
    let xml = saved(&wb);
    assert!(xml.contains("<scripting blocked=\"false\" disabled=\"false\"/>"));
    for (blocked, disabled) in [(true, false), (false, true), (true, true)] {
        let flags = format!("<scripting blocked=\"{blocked}\" disabled=\"{disabled}\"/>");
        let file = xml.replace("<scripting blocked=\"false\" disabled=\"false\"/>", &flags);
        let mut wb = Workbench::default();
        wb.load_bytes(file.as_bytes(), "flags.ggb").unwrap();
        wb.set_scripts_allowed(true);
        assert!(saved(&wb).contains(&flags), "{flags}");
        wb.click("B", None).unwrap();
        assert_eq!(
            number(&wb, "b"),
            if disabled { 0.0 } else { 1.0 },
            "{flags}"
        );
        let a = wb.construction().id("a").unwrap();
        assert!(wb.set_number(a, 2.0));
        let updated = !blocked && !disabled;
        assert_eq!(number(&wb, "b") == 10.0, updated, "{flags}");
    }
}

/// `ViewMenuApplicationD.initItems`: the on-screen keyboard of a new window
/// is open when the program says so (`KeyboardSettings.showKeyboardOnStart`).
#[test]
fn the_keyboard_is_open_on_start_when_the_program_says_so() {
    use crate::app::App;
    use crate::options::Opt;
    assert!(!App::new(Workbench::default(), None).keyboard.open);
    let mut wb = Workbench::default();
    wb.set_option(Opt::KeyboardShow, "true").unwrap();
    let mut next = Workbench::default();
    next.set_preferences(wb.preferences());
    next.take_preferred_options();
    assert!(App::new(next, None).keyboard.open);
}

/// `EuclidianView.getXML` and `Kernel.getKernelXML`: point capturing and the
/// parameters of paths are written as the document has them.
#[test]
fn point_capturing_and_path_parameters_are_written_as_set() {
    use crate::options::Opt;
    let mut wb = Workbench::default();
    let xml = saved(&wb);
    assert!(xml.contains(r#"pointCapturing="3""#), "{xml}");
    assert!(xml.contains(r#"<usePathAndRegionParameters val="true"/>"#));
    wb.set_option(Opt::PointCapturing, "1").unwrap();
    wb.set_option(Opt::PathParameters, "false").unwrap();
    let xml = saved(&wb);
    assert!(xml.contains(r#"pointCapturing="1""#), "{xml}");
    assert!(xml.contains(r#"<usePathAndRegionParameters val="false"/>"#));
}

/// `EuclidianView.getXML` writes `deleteToolSize` to the preferences alone.
/// The size a document states goes with a pick, also after an undo.
#[test]
fn the_size_of_the_eraser_is_kept_by_the_program_and_by_no_document() {
    let mut wb = Workbench::default();
    assert_eq!(wb.eraser_size(), 20.0);
    wb.set_eraser_size(40);
    assert_eq!(wb.eraser_size(), 40.0);
    assert!(!wb.can_undo());
    assert!(!saved(&wb).contains("deleteToolSize"));
    let mut next = Workbench::default();
    next.set_preferences(wb.preferences());
    assert_eq!(next.eraser_size(), 40.0);

    let file = r#"<geogebra format="5.0"><euclidianView><eraserSize val="15"/></euclidianView>
        <construction/></geogebra>"#;
    next.load_bytes(file.as_bytes(), "notes.xml").unwrap();
    assert_eq!(next.eraser_size(), 15.0);
    next.run_line("A = (1, 1)").unwrap();
    next.set_eraser_size(80);
    assert!(next.undo());
    assert_eq!(next.eraser_size(), 80.0);
}
