//! Outputs that get their label after their command ran: what the edits of
//! the document do with them.

use super::Workbench;
use crate::properties::Field;
use crate::views::ViewId;
use crate::{defaults, scriptlog::Log};
use geo_kernel::Value;

const TANGENT: &str = "A = (0, 0)\nP = (1, 0)\nc = Circle(A, 1)\nt = Tangent(P, c)";
pub(super) const HYPERBOLA: &str = "k = -1\nc: x^2 + k y^2 = 4\nV = Vertex(c)";

/// Makes a document of the lines of a script.
pub(super) type Document = fn(&str) -> Workbench;

pub(super) fn typed(script: &str) -> Workbench {
    Workbench::from_script(script).unwrap()
}

/// A file is opened and the lines are typed into it.
pub(super) fn opened(script: &str) -> Workbench {
    let empty = Workbench::default().export_ggb(None).unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&empty, "empty.ggb").unwrap();
    for line in script.lines() {
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    wb
}

pub(super) fn documents(script: &str) -> [Workbench; 2] {
    [typed(script), opened(script)]
}

/// Runs the tests in both kinds of document. (`name(` after the sign of a
/// macro variable would count as a form of the journal.)
macro_rules! in_both_documents {
    ($($test:ident)*) => {
        in_both_documents! { typed: $($test)* }
        in_both_documents! { opened: $($test)* }
    };
    ($document:ident: $($test:ident)*) => {
        mod $document {
            use super::super::late_tests::Document;
            const DOCUMENT: Document = super::super::late_tests::$document;
            $(
                #[test]
                fn $test () {
                    let test: fn(Document) = super::$test;
                    test(DOCUMENT)
                }
            )*
        }
    };
}
pub(super) use in_both_documents;

in_both_documents! {
    a_late_label_is_written_into_the_line_of_its_command
    late_labels_stand_in_the_order_of_the_algorithm
    an_object_that_makes_room_for_a_late_label_keeps_what_the_document_says_of_it
    lines_after_the_command_state_their_labels
    outputs_of_a_later_line_make_room_for_a_late_label
    an_undo_step_names_outputs_in_the_order_of_the_file
    a_late_output_looks_like_a_new_object
    a_late_output_is_in_the_view_of_its_command
    a_late_output_can_be_redefined_through_the_dialog
    a_label_from_an_animation_frame_can_be_deleted_and_renamed
    a_late_label_keeps_the_written_order_of_the_protocol
    a_label_from_a_change_of_the_view_can_be_deleted
}

pub(super) fn labels(wb: &Workbench) -> Vec<String> {
    let c = wb.construction();
    let mut labels: Vec<_> = wb.object_ids().map(|id| c.label(id).to_owned()).collect();
    labels.sort();
    labels
}

fn values(wb: &Workbench) -> Vec<(String, Value)> {
    let c = wb.construction();
    let value = |label: String| (c.value(c.id(&label).unwrap()), label);
    labels(wb)
        .into_iter()
        .map(value)
        .map(|(value, label)| (label, value))
        .collect()
}

pub(super) fn set(wb: &mut Workbench, label: &str, value: f64) {
    let id = wb.construction().id(label).unwrap();
    assert!(wb.set_number(id, value), "{label}");
}

fn place(wb: &mut Workbench, label: &str, x: f64, y: f64) {
    let id = wb.construction().id(label).unwrap();
    assert!(wb.move_point(id, x, y), "{label}");
}

/// The second tangent has no label while the point is on the circle. An undo
/// step names it `f` when the step has both.
fn tangent(document: Document, more: &str) -> Workbench {
    let mut wb = document(format!("{TANGENT}\n{more}").trim_end());
    place(&mut wb, "P", 2.0, 0.0);
    place(&mut wb, "P", 3.0, 0.0);
    assert!(wb.undo());
    wb
}

/// The journal as a text has it: without a command that is not listed.
fn written(wb: &Workbench) -> Log {
    let listed = wb.log.without_unseen(&wb.construction);
    listed.unwrap_or_else(|| wb.log.clone())
}

/// The journal makes the document again, by each of its readers.
pub(super) fn assert_replays(wb: &Workbench, what: &str) {
    assert_rebuilds(wb, what);
    let text = written(wb).to_script();
    let (c, _) = Log::load(&text).unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_same(wb, &c, &format!("{what}: the script"));
}

fn assert_same(wb: &Workbench, c: &geo_kernel::Construction, what: &str) {
    let live = values(wb);
    for (label, value) in &live {
        let id = c.id(label);
        let id = id.unwrap_or_else(|| panic!("{what} has no {label}"));
        let made = c.value(id);
        assert_eq!(format!("{made:?}"), format!("{value:?}"), "{what}: {label}");
    }
    // Only the journal has a command that is not listed.
    let listed = |&id: &geo_kernel::Id| !c.awaits_first_label(id);
    let made = crate::scriptlog::object_ids(c).filter(listed).count();
    assert_eq!(made, live.len(), "{what}");
}

fn assert_rebuilds(wb: &Workbench, what: &str) {
    let (c, kept) = wb.log.rebuild().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert_same(wb, &c, &format!("{what}: the rebuild"));
    assert_eq!(kept, wb.log, "{what}");
    let text = written(wb).to_labelled_script();
    let (c, _, rejected) = Log::load_tolerant(&text, true).unwrap();
    assert!(rejected.is_empty(), "{what}: {rejected:?}\n{text}");
    assert_same(wb, &c, &format!("{what}: the snapshot"));
}

fn a_late_label_is_written_into_the_line_of_its_command(document: Document) {
    let mut wb = tangent(document, "");
    assert_eq!(labels(&wb), ["A", "P", "c", "f", "t"]);
    assert_eq!(wb.definition("f"), Some("Tangent(P, c)"));
    assert!(wb.snapshot_text().contains("{t, f} = Tangent(P, c)\n"));
    assert_replays(&wb, "tangent");
    wb.rename_object("f", "g").unwrap();
    assert!(wb.snapshot_text().contains("{t, g} = Tangent(P, c)\n"));
    assert!(wb.undo());
    let f = wb.construction().id("f").unwrap();
    assert!(wb.delete(f));
    assert_eq!(labels(&wb), ["A", "P", "c"]);
    assert!(wb.undo());
    assert_eq!(labels(&wb), ["A", "P", "c", "f", "t"]);
}

/// The first of the outputs gets its label last here.
fn late_labels_stand_in_the_order_of_the_algorithm(document: Document) {
    let script = "A = (0, 0)\nB = (2, 0)\nn = -1\nm = -1\nC = (2, sqrt(n))\n\
                  D = (sqrt(m) - 1, 1)\np = Polygon(A, B, C, D)";
    let mut wb = document(script);
    set(&mut wb, "n", 4.0);
    let line = "{p, a, b, , } = Polygon(A, B, C, D)";
    assert!(wb.snapshot_text().contains(line), "{}", wb.snapshot_text());
    assert_replays(&wb, "one side");
    // The other sides wait for the names that a replay chooses again from
    // the vertices.
    wb.rename_object("b", "side").unwrap();
    set(&mut wb, "m", 1.0);
    let line = "{p, a, side, c, d} = Polygon(A, B, C, D)";
    assert!(wb.snapshot_text().contains(line), "{}", wb.snapshot_text());
    assert_replays(&wb, "every side");
    let script = "A = (0, 0)\nB = (2, 0)\nn = -1\np = Polygon(A, B, (0, sqrt(n)))";
    let mut wb = document(script);
    let before = labels(&wb).len();
    set(&mut wb, "n", 4.0);
    assert_eq!(labels(&wb).len(), before + 2);
    assert_replays(&wb, "a vertex without a name");
    wb.rename_object("A", "A_9").unwrap();
    assert_replays(&wb, "a renamed vertex");
}

fn an_object_that_makes_room_for_a_late_label_keeps_what_the_document_says_of_it(
    document: Document,
) {
    let mut wb = document(HYPERBOLA);
    for line in ["V_{3} = (5, 5)", "M = Midpoint(V_{3}, (0, 0))"] {
        wb.run_line(line).unwrap();
    }
    let number = wb.construction().id("V_{3}").unwrap();
    wb.toggle_visible(number);
    assert!(!wb.is_visible(number));
    set(&mut wb, "k", 1.0);
    let c = wb.construction();
    let moved = c.id("V_{4}").unwrap();
    assert_eq!(c.value(moved), Value::Point { x: 5.0, y: 5.0 });
    assert!(!wb.is_visible(moved));
    for label in ["V_{1}", "V_{2}", "V_{3}", "V_{5}"] {
        let vertex = wb.construction().id(label).unwrap();
        assert!(wb.is_visible(vertex), "{label}");
    }
    assert_eq!(wb.definition("M"), Some("Midpoint(V_{4}, (0, 0))"));
    assert_replays(&wb, "displaced point");
    // The replay is no update that moves the labels again.
    let vertex = wb.construction().id("V_{3}").unwrap();
    wb.set_label_offset(vertex, (30.0, 40.0));
    wb.run_line("P = (1, 2)").unwrap();
    assert!(wb.undo() && wb.redo());
    set(&mut wb, "k", 1.5);
    let vertex = wb.construction().id("V_{3}").unwrap();
    assert_eq!(wb.label_offset(vertex), Some((30.0, 40.0)));
    let c = wb.construction();
    let moved = c.id("V_{4}").unwrap();
    assert_eq!(c.value(moved), Value::Point { x: 5.0, y: 5.0 });
    assert!(!wb.is_visible(moved));
}

const INPUTS: &str = "B = (4, 0)\nC = (4, 3)\nD = (1, 5)\nd = Circle((6, 6), 2)\n\
                  e: x^2 / 9 + y^2 / 4 = 1\nh: x^2 / 9 - y^2 / 4 = 1\ng = Line(B, D)\n\
                  l = Line(A, C)\nq(x) = x^3 - x\nz1(x) = x\nT = Polygon(B, C, D)\n\
                  M = (2, 0)\nN = (6, 0)\nO = (4, 4)\nU = Polygon(M, N, O)\nL = {(1, 7), (2, 7)}";

/// Every command with several outputs.
const COMMANDS: [&str; 31] = [
    "Tangent(D, e)",
    "Tangent(c, d)",
    "Tangent(g, e)",
    "AngularBisector(g, l)",
    "Focus(e)",
    "Vertex(e)",
    "Vertex(h)",
    "Directrix(e)",
    "Asymptote(h)",
    "Axes(e)",
    "Intersect(l, e)",
    "Intersect(e, h)",
    "Intersect(q, z1, -2, 2)",
    "Root(q)",
    "Extremum(q)",
    "Point(L)",
    "Segment(B, 3)",
    "Rotate(T, 1)",
    "Mirror(U, B)",
    "Polygon(B, C, 5)",
    "Polygon(B, C, 2)",
    "Polygon((7, 0), (8, 0), (8, 1))",
    "RigidPolygon((7, 0), (8, 0), (8, 1))",
    "Union(T, U)",
    "IntersectPath(T, U)",
    "IntersectPath(g, T)",
    "PolyLine(B, C, D)",
    "Vertex(T)",
    "InteriorAngles(T)",
    "Angle(T)",
    "Vertex(x + y < 4 && x > 0 && y > 0)",
];

/// Every command with several outputs between the command and the update
/// that labels its output.
fn lines_after_the_command_state_their_labels(document: Document) {
    for command in COMMANDS {
        let line = &format!("X = {command}");
        // The label `f` is free again when the tangent gets its own.
        let mut wb = document(&format!("{TANGENT}\n{INPUTS}"));
        place(&mut wb, "P", 2.0, 0.0);
        place(&mut wb, "P", 1.0, 0.0);
        assert!(wb.undo() && wb.undo(), "{line}");
        wb.run_line("f = Line(A, B)").unwrap();
        wb.run_line("X_{1} = 3").unwrap();
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        wb.run_line("S = (9, 9)").unwrap();
        let before = labels(&wb);
        for label in ["f", "X_{1}"] {
            let id = wb.construction().id(label).unwrap();
            assert!(wb.delete(id), "{line}: {label}: {:?}", wb.notice);
        }
        place(&mut wb, "P", 2.0, 0.0);
        let after = labels(&wb);
        assert!(after.contains(&"f".to_owned()), "{line}: {after:?}");
        assert_eq!(after.len() + 1, before.len(), "{line}: {after:?}");
        assert_rebuilds(&wb, line);
        // The snapshot has the labels beside a line that can make more
        // outputs later: a list of them would fix their number.
        if !wb.snapshot_text().contains(&format!("\n{line} # labels")) {
            assert_replays(&wb, line);
        }
        wb.rename_object("S", "S_9").unwrap();
        assert!(wb.undo() && wb.undo() && wb.redo(), "{line}");
        assert_eq!(labels(&wb), after, "{line}");
    }
}

/// The outputs of every command make room for a late label.
fn outputs_of_a_later_line_make_room_for_a_late_label(document: Document) {
    for command in COMMANDS {
        let script = format!("{HYPERBOLA}\nA = (0, 0)\n{INPUTS}\nc_{{2}} = Circle(A, 1)");
        let command = command.replace("Tangent(c,", "Tangent(c_{2},");
        let mut wb = document(&script);
        wb.run_line(&format!("V_{{3}} = {command}"))
            .unwrap_or_else(|e| panic!("{command}: {e}"));
        let before = labels(&wb);
        set(&mut wb, "k", 1.0);
        let after = labels(&wb);
        assert_eq!(after.len(), before.len() + 2, "{command}: {after:?}");
        for label in &after {
            // The other vertices of the displaced hyperbola wait for a name
            // that its line would not give them again: the lines stay.
            let written = command != "Vertex(h)" || !["V_{3}", "V_{6}"].contains(&label.as_str());
            assert_eq!(
                wb.definition(label).is_some(),
                written,
                "{command}: {label}"
            );
        }
        assert_rebuilds(&wb, &command);
        wb.rename_object("O", "O_9").unwrap();
        assert!(wb.undo() && wb.redo() && wb.undo(), "{command}");
        assert_eq!(labels(&wb), after, "{command}");
    }
}

fn an_undo_step_names_outputs_in_the_order_of_the_file(document: Document) {
    // The step is read as a file: `f` is free when the tangent comes, and
    // the side that comes later moves the tangent on.
    let wb = tangent(document, "q = Polygon((3, 0), (4, 0), (4, 1))\nf_{1} = 3");
    let c = wb.construction();
    assert_eq!(c.kind(c.id("f_{2}").unwrap()), geo_kernel::Kind::Line);
    assert_eq!(c.kind(c.id("f").unwrap()), geo_kernel::Kind::Segment);
    assert_replays(&wb, "side");
}

fn a_late_output_looks_like_a_new_object(document: Document) {
    let mut wb = document(HYPERBOLA);
    wb.set_default(defaults::POINT_DEPENDENT, Field::Color, "#123456")
        .unwrap();
    set(&mut wb, "k", 1.0);
    let color = |wb: &Workbench, label: &str| {
        wb.property_value(wb.construction().id(label).unwrap(), Field::Color)
    };
    assert_eq!(color(&wb, "V_{3}"), "#123456");
    assert_ne!(color(&wb, "V_{1}"), "#123456");
    assert_replays(&wb, "styled");
    let mut wb = document(TANGENT);
    place(&mut wb, "P", 2.0, 0.0);
    place(&mut wb, "P", 3.0, 0.0);
    wb.set_default(defaults::LINE, Field::Color, "#123456")
        .unwrap();
    assert!(wb.undo());
    assert_eq!(color(&wb, "f"), "#123456");
    assert_ne!(color(&wb, "t"), "#123456");
}

fn a_late_output_is_in_the_view_of_its_command(document: Document) {
    let mut wb = document("k = -1\nc: x^2 + k y^2 = 4");
    wb.set_perspective("GD").unwrap();
    assert!(wb.set_active_view(ViewId::Second));
    wb.run_line("V = Vertex(c)").unwrap();
    assert!(wb.set_active_view(ViewId::First));
    set(&mut wb, "k", 1.0);
    for label in ["V_{1}", "V_{3}", "V_{4}"] {
        let id = wb.construction().id(label).unwrap();
        assert!(wb.in_view(id, ViewId::Second), "{label}");
        assert!(!wb.in_view(id, ViewId::First), "{label}");
    }
}

/// The line can write the index of its object in the other way.
#[test]
fn a_function_keeps_its_variable_in_the_dialog() {
    for (script, head) in [
        ("f_{1}(t) = t^2\nf_1(t) = t^3", "f_1(t) ="),
        ("f_1(t) = t^2\nf_{1}(t) = t^3", "f_{1}(t) ="),
        ("f_1(t) = t^2", "f_1(t) ="),
    ] {
        let wb = typed(script);
        let label = labels(&wb).remove(0);
        assert_eq!(wb.redefinition_head(&label).as_deref(), Some(head));
    }
}

fn a_late_output_can_be_redefined_through_the_dialog(document: Document) {
    let mut wb = tangent(document, "");
    assert_eq!(wb.redefinition_head("f").as_deref(), Some("f ="));
    assert_eq!(wb.redefinition_head("c").as_deref(), Some("c ="));
    wb.run_line("f = Line(A, (1, 5))").unwrap();
    assert_eq!(labels(&wb), ["A", "P", "c", "f"]);
    assert!(wb.undo());
    assert_eq!(labels(&wb), ["A", "P", "c", "f", "t"]);
}

fn a_label_from_an_animation_frame_can_be_deleted_and_renamed(document: Document) {
    let mut wb = document(HYPERBOLA);
    let k = wb.construction().id("k").unwrap();
    assert!(wb.trace_test_frame(k, 1.0));
    let vertex = wb.construction().id("V_{3}").unwrap();
    assert!(wb.delete(vertex));
    assert_eq!(labels(&wb), ["c", "k"]);
    let mut wb = document(HYPERBOLA);
    assert!(wb.trace_test_frame(k, 1.0));
    wb.rename_object("V_{3}", "W").unwrap();
    assert_eq!(wb.definition("W"), Some("Vertex(c)"));
    assert_replays(&wb, "renamed");
}

/// The second bisector is made first when the lines have opposite directions,
/// a replay makes them in the order of the algorithm.
fn a_late_label_keeps_the_written_order_of_the_protocol(document: Document) {
    let script = "A = (0, 0)\nB = (1, 0)\nC = (0, 2)\nD = (1, 2)\ng = Line(A, B)\n\
                  h = Line(D, C)\nE = (7, 7)\nt = AngularBisector(g, h)";
    let mut wb = document(script);
    let last = wb.construction().protocol_elements().len() - 1;
    assert!(wb.move_protocol_element(last - 1, last));
    place(&mut wb, "D", 1.0, 3.0);
    place(&mut wb, "D", 1.0, 4.0);
    assert!(wb.undo());
    let line = "{f, t} = AngularBisector(g, h)";
    assert!(wb.snapshot_text().contains(line), "{}", wb.snapshot_text());
    let elements = |wb: &Workbench| -> Vec<String> {
        let c = wb.construction();
        let first = |id| c.output_slots(id).map_or(id, |slots| slots[0]);
        c.protocol_elements()
            .map(|id| c.label(first(id)).to_owned())
            .collect()
    };
    let order = ["A", "B", "C", "D", "g", "h", "f", "E"];
    assert_eq!(elements(&wb), order);
    wb.rename_object("A", "A_9").unwrap();
    assert_eq!(elements(&wb)[1..], order[1..]);
    assert_replays(&wb, "protocol");
}

#[test]
fn a_file_with_an_unnamed_output_opens_when_a_later_object_has_its_name() {
    // The saved tangent has no name, `f` is free when it is read.
    let script = format!("{TANGENT}\nq = Polygon((3, 0), (4, 0), (4, 1))\nf_{{1}} = 3");
    let mut wb = Workbench::from_script(&script).unwrap();
    place(&mut wb, "P", 2.0, 0.0);
    let bytes = wb.export_ggb(None).unwrap();
    let mut opened = Workbench::default();
    opened.load_for_export(&bytes, "unnamed.ggb").unwrap();
    let c = opened.construction();
    assert_eq!(c.kind(c.id("f_{2}").unwrap()), geo_kernel::Kind::Line);
    for (label, value) in values(&wb) {
        assert_eq!(c.value(c.id(&label).unwrap()), value, "{label}");
    }
    assert_replays(&opened, "opened");
}

#[test]
fn a_snapshot_keeps_that_the_file_has_no_name_for_an_output() {
    let bytes = Workbench::from_script(HYPERBOLA)
        .unwrap()
        .export_ggb(None)
        .unwrap();
    let mut opened = Workbench::default();
    opened.load_for_export(&bytes, "unnamed.ggb").unwrap();
    let mut restored = Workbench::default();
    let rejected = restored.restore_text(&opened.snapshot_text()).unwrap();
    assert!(rejected.is_empty(), "{rejected:?}");
    for wb in [&mut opened, &mut restored] {
        set(wb, "k", 1.0);
        assert_eq!(labels(wb), ["A", "B", "V_{1}", "V_{2}", "c", "k"]);
        assert_replays(wb, "unnamed");
    }
}

fn a_label_from_a_change_of_the_view_can_be_deleted(document: Document) {
    let script = "Q = Corner(1)\nc: x^2 + x(Q) y^2 = 4\nV = Vertex(c)";
    let mut wb = document(script);
    let view = |xmin: f64| {
        let view = geo_kernel::svg::View {
            xmin,
            xmax: xmin + 10.0,
            ymin: -5.0,
            ymax: 5.0,
        };
        crate::interact::ViewTransform::new(view, 400.0, 400.0)
    };
    wb.set_view(view(-2.0));
    assert_eq!(labels(&wb), ["Q", "V_{1}", "V_{2}", "c"]);
    wb.set_view(view(1.0));
    let vertex = wb.construction().id("V_{3}").unwrap();
    assert_eq!(wb.definition("V_{3}"), Some("Vertex(c)"));
    assert!(wb.delete(vertex));
    assert_eq!(labels(&wb), ["Q", "c"]);
}
