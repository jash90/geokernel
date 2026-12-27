//! What the port writes for a document beside what GeoGebra wrote for it, and
//! what is left of it when the file is opened and saved again.

use super::reopen::{reopened, reopened_in, saved_case};
use super::*;
use geo_app_core::view::{Camera, ScaleLimits};
use geo_golden::model::expected_from_json_in;
use geo_import::xml::Item;

fn recorded_xml(name: &str) -> String {
    let path = format!("golden/ggb/saved/{name}.xml");
    fs::read_to_string(repo_root().join(path)).unwrap()
}

/// The definitions of a file: the output labels and the texts of each.
fn definitions(xml: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let items = geo_import::xml::parse(xml).unwrap().items.into_iter();
    let definition = |item| match item {
        Item::Expression { label, exp, .. } => Some((vec![label], vec![exp])),
        Item::Command {
            name,
            inputs,
            outputs,
            ..
        } => Some((outputs, [vec![name], inputs].concat())),
        Item::Element(_) => None,
    };
    items.filter_map(definition).collect()
}

fn definition(xml: &str, label: &str) -> Vec<String> {
    let mut found = definitions(xml).into_iter();
    let (_, texts) = found
        .find(|(outputs, _)| outputs.iter().any(|output| output == label))
        .unwrap_or_else(|| panic!("no definition of `{label}`"));
    texts
}

fn case(name: &str) -> Value {
    let path = repo_root().join("tools/ggb-harness/saved/saved.json");
    let cases: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut cases = cases["cases"].as_array().unwrap().iter();
    cases.find(|case| case["id"] == name).unwrap().clone()
}

fn document(lines: &[&str]) -> Workbench {
    let mut wb = Workbench::default();
    for line in lines {
        wb.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    wb
}

/// Both programs read a power with and without brackets, and a command with
/// round and with square ones.
fn plain(text: &str) -> String {
    text.replace("^(2)", "^2")
        .replace('[', "(")
        .replace(']', ")")
}

/// `MyStringBuffer`: a file has the characters of a text as they are.
#[test]
fn texts_in_formulas_are_saved_without_escapes() {
    let recorded = recorded_xml("saved-reopen-001");
    let live = saved_case(&case("saved-reopen-001"));
    let mut file = Workbench::default();
    file.load_bytes(recorded.as_bytes(), "texts").unwrap();
    for wb in [reopened("live", &live), live, reopened("file", &file), file] {
        let xml = exported_xml(&wb);
        for label in ["t", "v", "L", "m", "b", "c", "w"] {
            assert_eq!(definition(&xml, label), definition(&recorded, label));
        }
        assert_eq!(definition(&xml, "u")[1], r#""\alpha""#);
    }
    let recorded = recorded_xml("saved-reopen-003");
    file = Workbench::default();
    file.load_bytes(recorded.as_bytes(), "two backslashes")
        .unwrap();
    for _ in 0..3 {
        assert_eq!(definitions(&exported_xml(&file)), definitions(&recorded));
        file = reopened("two backslashes", &file);
    }
}

/// A quote cannot stand in a text of a file: it is written as the letter of
/// its number, and a sum inside a larger expression keeps its brackets.
#[test]
fn quotes_and_last_backslashes_of_texts_survive_a_file() {
    let mut wb = document(&[
        "n = 2",
        r#"m = Length("c\"d")"#,
        r#"t = "c\"d" + n"#,
        r#"L = {"c\"d", "\"", "a\\"}"#,
        r#"u = If(n > 1, "c\"\\", "\\")"#,
        r#"v = "a\\" + "\"b" + n"#,
        r#"k = Length("a\u{a}\"") + 1"#,
    ]);
    let values = |wb: &Workbench| {
        let c = wb.construction();
        let show = |label| format!("{:?}", c.value(c.id(label).unwrap()));
        let texts = ["t", "u", "v"].map(|label| c.text(c.id(label).unwrap()).map(str::to_owned));
        let list = c.elements(c.id("L").unwrap()).unwrap().len();
        (["m", "k"].map(show), texts, list)
    };
    let before = values(&wb);
    assert_eq!(
        before.1,
        [r#"c"d2"#, r#"c"\"#, r#"a\"b2"#].map(|t| Some(t.to_owned()))
    );
    for _ in 0..2 {
        wb = reopened("quotes", &wb);
        assert_eq!(values(&wb), before);
    }
}

/// `AlgoElement.getCmdOutputXML` writes every point of an intersection.
#[test]
fn an_intersection_saves_its_points_without_a_name() {
    let intersections = |xml: &str| -> Vec<Vec<String>> {
        definitions(xml)
            .into_iter()
            .filter(|(_, texts)| texts[0] == "Intersect")
            .map(|(outputs, _)| outputs)
            .collect()
    };
    let recorded = intersections(&recorded_xml("saved-reopen-008"));
    assert_eq!(recorded.len(), 7);
    let mut wb = saved_case(&case("saved-reopen-008"));
    for _ in 0..3 {
        assert_eq!(intersections(&exported_xml(&wb)), recorded);
        wb = reopened("intersections", &wb);
    }
    for name in ["cc-006", "cc-012", "firstmove-021", "openfiles-007"] {
        let name = format!("saved-{name}");
        let recorded = recorded_xml(&name);
        let mut file = Workbench::default();
        file.load_bytes(recorded.as_bytes(), &name).unwrap();
        for wb in [reopened(&name, &file), saved_case(&case(&name)), file] {
            let written = intersections(&exported_xml(&wb));
            assert_eq!(written, intersections(&recorded), "{name}");
        }
    }
}

/// `AlgoIntersectLineConic.initElements`
#[test]
fn a_tangent_has_one_point_in_the_file() {
    let wb = document(&[
        "F = (-3, 0)",
        "G = (3, 0)",
        "P = (0, 4)",
        "k = Ellipse(F, G, P)",
        "Q = (7, 5)",
        "t = Tangent(Q, k)",
        "S = Intersect(t_{1}, k)",
        "r = Line(F, P)",
        "T = Intersect(r, k)",
    ]);
    for wb in [reopened("tangent", &wb), wb] {
        let xml = exported_xml(&wb);
        assert!(xml.contains(r#"<output a0="S"/>"#), "{xml}");
        assert!(xml.contains(r#"<output a0="T_{1}" a1="T_{2}"/>"#), "{xml}");
    }
}

/// `GeoFunction.initStringBuilder`: the text of a function that was typed as
/// an equation starts with its label.
#[test]
fn a_function_typed_as_an_equation_is_saved_with_its_label() {
    let wb = saved_case(&case("saved-openfiles-005"));
    let recorded = recorded_xml("saved-openfiles-005");
    for wb in [reopened("equations", &wb), wb] {
        let xml = exported_xml(&wb);
        for label in ["f_1", "f_3", "f_6"] {
            let spaces = |text: Vec<String>| text[0].replace(['(', ')', ' ', '*'], "");
            let (ours, theirs) = (definition(&xml, label), definition(&recorded, label));
            assert_eq!(spaces(ours), spaces(theirs));
        }
        // A line and a parabola have none.
        assert!(definition(&xml, "f_4")[0].starts_with("y = "));
    }
}

/// `CmdFunction` makes a condition of the interval; only a file still has the
/// command.
#[test]
fn a_function_on_an_interval_is_saved_as_a_condition() {
    let recorded = recorded_xml("saved-reopen-004");
    let mut wb = saved_case(&case("saved-reopen-004"));
    for _ in 0..3 {
        let xml = exported_xml(&wb);
        for label in ["f", "g", "h", "q", "r", "L"] {
            let (ours, theirs) = (definition(&xml, label), definition(&recorded, label));
            assert_eq!(plain(&ours[0]), plain(&theirs[0]));
        }
        wb = reopened("intervals", &wb);
    }
    let lines = [
        "p(x) = x^3",
        "i = Length(Function(x^2, 0, 3), 0, 1)",
        "n = Length(Function(p, t, 0, 3), 0, 1)",
        "L = {Function(t^2, t, 0, 3)}",
        "k = 1",
        "s = Sequence(Function(x^2, 0, j), j, 1, 3)",
    ];
    let xml = exported_xml(&document(&lines));
    assert_eq!(definition(&xml, "i")[1], "If(0 ≤ x ≤ 3, x^2)");
    // An argument with another variable cannot be read as a condition.
    assert_eq!(definition(&xml, "n")[1], "Function(p, t, 0, 3)");
    assert_eq!(definition(&xml, "L"), ["{Function(t^2, t, 0, 3)}"]);
    assert_eq!(definition(&xml, "s")[1], "Function(x^2, 0, j)");
}

/// `CmdSlowPlot` leaves a slider, two corners without a name and a function.
#[test]
fn a_slow_plot_is_saved_as_the_function_that_it_makes() {
    let recorded = recorded_xml("saved-slowplot-001");
    let live = saved_case(&case("saved-slowplot-001"));
    let written = |xml: &str| {
        let mut written = definitions(&plain(xml));
        written.retain(|(outputs, _)| !["f", "A", "B", "l"].contains(&outputs[0].as_str()));
        written
    };
    let xml = exported_xml(&live);
    assert_eq!(written(&xml), written(&recorded));
    let elements = |xml: &str| -> Vec<String> {
        let items = geo_import::xml::parse(xml).unwrap().items.into_iter();
        items
            .filter_map(|item| match item {
                Item::Element(element) => Some(element.label),
                _ => None,
            })
            .collect()
    };
    assert_eq!(elements(&xml), elements(&recorded));
    let mut wb = reopened("slow plots", &live);
    let at = |wb: &Workbench, label: &str, x: f64| {
        let c = wb.construction();
        c.function_value(c.id(label).unwrap(), x)
    };
    let slider = wb.construction().id("a").unwrap();
    assert!(wb.is_animating() && wb.construction().animation(slider).unwrap().playing);
    assert!(wb.set_number(slider, 1.0));
    assert_eq!(at(&wb, "g", 1.0), Some(1f64.sin()));
    wb.run_line("Delete(h)").unwrap();
    wb.undo();
    assert!(wb.construction().id("h").is_some());
    wb.rename_object("f", "p").unwrap();
    let again = reopened("slow plots again", &wb);
    assert_eq!(at(&again, "g", 1.0), Some(1f64.sin()));
    assert!(definition(&exported_xml(&again), "g")[0].ends_with(", p(x))"));
}

/// `RigidPolygon` gives the endpoint of the segment a circle of its own.
#[test]
fn a_rigid_polygon_on_a_fixed_segment_keeps_its_points() {
    let lines = ["A = (0, 0)", "B = (0, 3)", "s = Segment(A, 2)"];
    let mut wb = document(&[&lines[..], &["p = RigidPolygon(A, C, B)"]].concat());
    let mut again = reopened("rigid", &wb);
    let xml = plain(&exported_xml(&again));
    assert_eq!(definition(&xml, "C"), ["Point", "Circle(A, 2)"]);
    assert_eq!(definition(&xml, "s"), ["Segment", "A", "C"]);
    for wb in [&mut wb, &mut again] {
        let a = wb.construction().id("A").unwrap();
        wb.move_point(a, 1.0, 0.0);
    }
    for label in ["A", "C", "s"] {
        let value = |wb: &Workbench| {
            let c = wb.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&wb), value(&again), "{label}");
    }
}

/// `GeoElement.getExpressionXML`: an object without a definition has only
/// its element, and `Relation` leaves no object at all.
#[test]
fn objects_without_a_definition_are_saved_as_their_elements() {
    let mut file = Workbench::default();
    let recorded = recorded_xml("saved-openfiles-017");
    file.load_bytes(recorded.as_bytes(), "undefined").unwrap();
    for wb in [reopened("undefined", &file), file] {
        for xml in [&exported_xml(&wb), &recorded] {
            let named = |label: &str| {
                let mut all = definitions(xml).into_iter();
                all.any(|(outputs, _)| outputs == [label])
            };
            assert!(!named("L") && !named("c") && named("s"));
        }
        let c = wb.construction();
        for label in ["L", "c"] {
            assert!(!c.value(c.id(label).unwrap()).is_defined());
        }
    }
    let mut wb = document(&[
        "A = (0, 0)",
        "B = (1, 0)",
        "r = Relation(A, B)",
        "M = A + B",
    ]);
    let xml = exported_xml(&wb);
    assert!(!xml.contains("Relation") && !xml.contains(r#"label="r""#));
    assert!(reopened("relation", &wb).construction().id("M").is_some());
    // Its reader would be lost.
    wb.run_line("n = Length(r)").unwrap();
    let error = wb.export_ggb(None).unwrap_err().to_string();
    assert!(error.contains("relation report `r`"), "{error}");
}

/// The typed lines are definitions, however they are spaced.
#[test]
fn typed_objects_without_a_value_keep_their_definitions() {
    let mut wb = document(&[
        "L = If(false, {})",
        "K = If(false,{})",
        "c: ? x^2 + ? y^2 + ? x y + ? x + ? y + ? = 0",
    ]);
    for _ in 0..3 {
        let xml = exported_xml(&wb);
        for list in ["L", "K"] {
            assert_eq!(definition(&xml, list), ["If", "false", "{}"]);
        }
        definition(&xml, "c");
        wb = reopened("typed without a value", &wb);
    }
}

/// `AlgoIntersectPathLinePolygon` lists the parts of a line in their order.
#[test]
fn the_parts_of_a_clipped_line_are_saved_in_their_order() {
    for name in ["saved-reopen-017", "saved-reopen-018", "saved-reopen-020"] {
        let recorded = recorded_xml(name);
        let live = saved_case(&case(name));
        let mut file = Workbench::default();
        file.load_bytes(recorded.as_bytes(), name).unwrap();
        for wb in [reopened("live", &live), live, reopened("file", &file), file] {
            let parts = |xml: &str| -> Vec<Vec<String>> {
                let outputs = definitions(xml).into_iter().map(|(outputs, _)| outputs);
                outputs
                    .filter(|outputs| outputs[0].ends_with('}'))
                    .collect()
            };
            assert_eq!(parts(&exported_xml(&wb)), parts(&recorded), "{name}");
        }
    }
}

fn show(wb: &mut Workbench, view: FileView) {
    let camera = Camera::from_file(view, ScaleLimits::OURS).unwrap();
    wb.set_locus_view(camera.transform(800.0, 600.0));
}

fn names(wb: &Workbench) -> Vec<String> {
    let all = labelled(wb.construction());
    all.into_keys().map(str::to_owned).collect()
}

/// The document of a case that moves the graphics view, and the last view.
fn case_with_views(case: &Value) -> (Workbench, FileView) {
    let name = case["id"].as_str().unwrap();
    let mut wb = Workbench::default();
    let mut view = FileView::default();
    let lines = case["script"].as_array().unwrap().iter();
    lines.for_each(|line| wb.run_line(line.as_str().unwrap()).unwrap());
    for step in case["steps"].as_array().unwrap() {
        match step["action"].as_str().unwrap() {
            "view" => {
                let part = |i: usize| step["view"][i].as_f64().unwrap();
                view.origin = [part(0), part(1)];
                view.scale = [part(2), part(3)];
            }
            "run" => wb.run_line(step["input"].as_str().unwrap()).unwrap(),
            "reopen" => wb = reopened_in(name, &wb, Some(view)),
            "delete_and_undo" => {
                let id = wb.construction().id(step["label"].as_str().unwrap());
                wb.delete(id.unwrap());
                wb.undo();
            }
            other => panic!("{name}: unexpected step {other}"),
        }
        // The view on screen counts after every step.
        show(&mut wb, view);
    }
    (wb, view)
}

/// `AlgoRoots` finds the roots that the view of the file shows.
#[test]
fn roots_are_counted_in_the_view_of_the_file() {
    let mut failures = Vec::new();
    for n in 1..=10 {
        let name = format!("saved-rootsview-{n:03}");
        let snapshot = repo_root().join(format!("golden/ggb/saved/{name}.snapshot"));
        let snapshot: Value = serde_json::from_str(&fs::read_to_string(snapshot).unwrap()).unwrap();
        let schema = snapshot["schema"].as_u64().unwrap() as u32;
        let mut file = Workbench::default();
        file.load_bytes(recorded_xml(&name).as_bytes(), &name)
            .unwrap();
        let (live, view) = case_with_views(&case(&name));
        let states = [
            ("file saved again", reopened(&name, &file)),
            ("file", file),
            ("opened", reopened_in(&name, &live, Some(view))),
            ("live", live),
        ];
        for (state, wb) in &states {
            let c = wb.construction();
            let objects = snapshot["objects"].as_object().unwrap();
            let recorded: BTreeSet<&str> = objects.keys().map(String::as_str).collect();
            let found: BTreeSet<&str> = labelled(c).into_keys().collect();
            if found != recorded {
                failures.push(format!("{name} ({state}): {found:?}, not {recorded:?}"));
            }
            for (label, expected) in objects {
                let expected = expected_from_json_in(expected, schema).unwrap();
                let Some(id) = c.id(label) else { continue };
                if let Err(why) = compare_construction_object(&expected, c, id) {
                    failures.push(format!("{name} ({state}) {label}: {why}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    // The journal of the opened document is read again for a new name.
    let mut wb = Workbench::default();
    let recorded = recorded_xml("saved-rootsview-002");
    wb.load_bytes(recorded.as_bytes(), "roots").unwrap();
    wb.rename_object("f", "p").unwrap();
    wb.rename_object("P_{2}", "Q").unwrap();
    wb.undo();
    assert_eq!(names(&wb), ["M", "P_{1}", "P_{2}", "p"]);
    let bytes = wb.export_ggb(None).unwrap();
    assert!(bytes == reopened("roots", &wb).export_ggb(None).unwrap());
}

/// A line that names fewer roots than the view of its replay shows.
#[test]
fn named_roots_survive_another_view() {
    let wide = FileView {
        origin: [320.0, 315.0],
        scale: [30.0, 50.0],
        ..FileView::default()
    };
    let roots = |wb: &Workbench, of: &str| {
        let all = names(wb).into_iter();
        all.filter(|name| name.starts_with(of)).count()
    };
    let mut wb = document(&["k = 1"]);
    let mut file = Workbench::default();
    file.load_bytes(recorded_xml("saved-rootsview-001").as_bytes(), "roots")
        .unwrap();
    let mut objects = file.copy_for_insert().unwrap().unwrap();
    wb.insert_objects(&mut objects, false).unwrap();
    assert!(roots(&wb, "P") >= roots(&file, "P") && names(&wb).contains(&"f".to_owned()));

    let live = document(&["f(x) = sin(x)", "L = {Root(f)}", "n = Length({Root(f)})"]);
    let rows = |view| {
        let mut wb = Workbench::default();
        let bytes = live.export_ggb(Some(view)).unwrap();
        wb.load_bytes(&bytes, "roots in a list").unwrap();
        let id = wb.construction().id("L").unwrap();
        wb.construction().elements(id).unwrap().len()
    };
    assert!(rows(wide) > rows(FileView::default()));

    let live = document(&["f(x) = sin(x)", "P = Root(f)", "k = 1"]);
    let count = roots(&live, "P");
    let mut wb = Workbench::default();
    let bytes = live.export_ggb(Some(wide)).unwrap();
    wb.load_bytes(&bytes, "roots in a wide view").unwrap();
    assert!(count > 2 && roots(&wb, "P") >= count);
    show(&mut wb, FileView::default());
    wb.run_line("h(x) = sin(x)").unwrap();
    wb.run_line("Q = Root(h)").unwrap();
    let count = roots(&wb, "Q");
    wb.rename_object("k", "m").unwrap();
    assert_eq!(roots(&wb, "Q"), count);
    wb.run_line("Delete(m)").unwrap();
    wb.undo();
    assert!(roots(&wb, "Q") == count && names(&wb).contains(&"m".to_owned()));
}

/// The other part of the clip is made anew, with a name of its own.
#[test]
fn a_copy_of_the_reader_of_a_part_leaves_the_original_parts() {
    let mut live = document(&[
        "A = (0, 0)",
        "B = (6, 0)",
        "C = (6, 5)",
        "E = (3, 1)",
        "D = (0, 5)",
        "q = Polygon(A, B, C, E, D)",
        "g: y = 2",
        "{s, t} = IntersectPath(g, q)",
        "M = Midpoint(s)",
    ]);
    let mut opened = reopened("parts", &live);
    let mut copied = Vec::new();
    for wb in [&mut live, &mut opened] {
        let t = wb.construction().id("t");
        let mut clip = wb.copy_objects(&["M".to_owned()]).unwrap().unwrap();
        wb.paste_objects(&mut clip).unwrap();
        assert_eq!(wb.construction().id("t"), t);
        copied.push(names(wb));
    }
    assert_eq!(copied[0], copied[1]);
}

#[test]
fn texts_in_conditions_are_saved_without_escapes() {
    let mut wb = document(&[
        r#"t = "\a""#,
        "C = (3, 3)",
        r#"SetConditionToShowObject(C, {"\a"} == {t})"#,
        "D = (1, 3)",
        r#"SetConditionToShowObject(D, Length("\a" + t) == 4)"#,
    ]);
    let conditions = |wb: &Workbench| -> Vec<String> {
        let xml = exported_xml(wb);
        let lines = xml.lines().filter(|line| line.contains("showObject"));
        lines.map(str::to_owned).collect()
    };
    let first = conditions(&wb);
    assert!(first.len() == 2 && first.iter().all(|line| line.matches('\\').count() == 1));
    for _ in 0..2 {
        wb = reopened("conditions", &wb);
        assert_eq!(conditions(&wb), first);
    }
}

/// The slots of two conics stay as the opening of the file fixed them.
#[test]
fn an_undo_in_an_opened_file_keeps_the_slots_of_two_conics() {
    for moved_first in [false, true] {
        let mut wb = Workbench::default();
        wb.load_bytes(recorded_xml("saved-reopen-031").as_bytes(), "slots")
            .unwrap();
        let to = |wb: &mut Workbench, x, y| {
            let id = wb.construction().id("A").unwrap();
            wb.move_point(id, x, y);
        };
        to(&mut wb, 0.5, 0.3);
        let mut wb = reopened("slots", &wb);
        if moved_first {
            to(&mut wb, -0.7, 2.4);
        }
        wb.rename_object("g", "w").unwrap();
        wb.run_line("Delete(P_{1})").unwrap();
        wb.undo();
        to(&mut wb, -0.7, 2.4);
        let c = wb.construction();
        let point = c.value(c.id("P_{1}").unwrap());
        assert!(
            matches!(point, geo_kernel::Value::Point { x, .. } if x < 0.0),
            "{point:?}"
        );
    }
}
