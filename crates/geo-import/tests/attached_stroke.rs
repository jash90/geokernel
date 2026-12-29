//! A pinned stroke saves the original control points as an anonymous input.
//! The displayed points may already have moved with the view.

use geo_import::export::{ggb, Definition, Presentation};
use geo_kernel::{script, Construction, Kind};

const STROKE: &str = "$penStroke(1,2,1, 2,3,4, 3,3,4, 4,2,3, NaN,NaN,0, -2,5,1, -3,4,0, NaN,NaN,0)";

fn check_stroke(c: &mut Construction) {
    let p = c.id("p").unwrap();
    assert_eq!(c.kind(p), Kind::PenStroke);
    assert_eq!(
        c.ids().filter(|&id| !c.label(id).starts_with('\0')).count(),
        1
    );
    let source = c.attached_stroke_source(p).unwrap();
    assert!(c.label(source).starts_with('\0'));
    let original = c.stroke(source).unwrap().path();
    assert_eq!(original.len(), 4);
    for left in [0., 2., -4.] {
        c.set_view(left, left + 10., 0., 10., 50., 50.);
        let points = c.stroke(p).unwrap();
        assert_eq!(points.path().len(), original.len());
        let mapped = points
            .defined_points()
            .zip(c.stroke(source).unwrap().defined_points());
        for (copy, input) in mapped {
            assert_eq!(copy.segment, input.segment);
            assert!((copy.x - input.x - left).abs() < 1e-9);
            assert!((copy.y - input.y).abs() < 1e-9);
        }
        assert_eq!(c.stroke(source).unwrap().path(), original);
    }
}

#[test]
fn the_anonymous_input_of_a_pinned_stroke_survives_two_archives() {
    let mut line = format!("p = AttachCopyToView({STROKE}, 1, (0,0), (10,10), (0,500), (500,0))");
    for _ in 0..2 {
        let mut c = script::load(&line).unwrap();
        check_stroke(&mut c);
        let outputs = ["p".to_owned()];
        let bytes = ggb(
            &c,
            [Definition {
                line: &line,
                outputs: &outputs,
            }],
            &Presentation::default(),
        )
        .unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        assert!(xml.contains(r#"<command name="AttachCopyToView">"#));
        assert!(xml.contains(r#"a0="PenStrokeBezier[1.0000E0,2.0000E0,1,"#));
        assert!(xml.contains("NaN,NaN,0,-2.0000E0,5.0000E0,1,"));
        assert!(xml.contains("a5="));
        assert!(!xml.contains("$penStroke"));
        let file = geo_import::import(&bytes).unwrap();
        assert!(file.skipped.is_empty(), "{:?}", file.skipped);
        assert!(file.mismatched.is_empty(), "{:?}", file.mismatched);
        line = file.script.join("\n");
        assert!(line.contains("AttachCopyToView("), "{line}");
    }
    check_stroke(&mut script::load(&line).unwrap());
}

/// Recorded: a stroke that is typed in the command is saved with the points it
/// was smoothed to, and the window that held the view then.
#[test]
fn a_typed_input_of_a_copy_is_saved_as_its_points_and_its_window() {
    let line = "s = AttachCopyToView(PenStroke((-3, 2), (-1, 2)), 1)";
    let mut c = Construction::new();
    c.set_view(-8., 8., -6., 6., 50., 50.);
    script::exec(&mut c, line).unwrap();
    let outputs = ["s".to_owned()];
    let definition = Definition {
        line,
        outputs: &outputs,
    };
    let bytes = ggb(&c, [definition], &Presentation::default()).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let input = "a0=\"PenStrokeBezier[-3.0000E0,2.0000E0,1,-1.0000E0,2.0000E0,0,NaN,NaN,0]\" \
                 a1=\"1\" a2=\"(-8, -6)\" a3=\"(8, 6)\" a4=\"(0, 600)\" a5=\"(800, 0)\"";
    assert!(xml.contains(input), "{xml}");
}

#[test]
fn a_failed_stroke_attachment_leaves_no_hidden_stroke() {
    let mut c = Construction::new();
    for line in [
        format!("p = AttachCopyToView({STROKE}, 1, (0,0), (10,10), (0,500), missing)"),
        "p = AttachCopyToView($penStroke(bad,0,1), 1)".to_owned(),
    ] {
        assert!(script::exec(&mut c, &line).is_err());
        assert!(c.is_empty());
    }
    script::exec(&mut c, "A = (1, 2)").unwrap();
    assert!(c.stroke(c.id("A").unwrap()).is_none());
}

#[test]
fn the_short_form_saves_the_window_from_before_the_pan() {
    let line = format!("p = AttachCopyToView({STROKE}, 1)");
    let mut c = Construction::new();
    c.set_view(0., 10., 0., 10., 50., 50.);
    script::exec(&mut c, &line).unwrap();
    check_stroke(&mut c);
    let bytes = ggb(
        &c,
        [Definition {
            line: &line,
            outputs: &["p".to_owned()],
        }],
        &Presentation::default(),
    )
    .unwrap();
    let file = geo_import::import(&bytes).unwrap();
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
    check_stroke(&mut script::load(&file.script.join("\n")).unwrap());
}
