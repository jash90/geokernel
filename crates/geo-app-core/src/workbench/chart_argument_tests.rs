//! A chart whose line runs again, for every form an argument can take:
//! `Construction.replace` compares the printed definitions and leaves the
//! chart alone.

use super::chart_parts_tests::{edit, opened, recorded, restored, saved};
use super::chart_redefinition_tests::{self as cases, hatched};
use super::Workbench;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};

const OBJECTS: &str =
    "f(x) = x^2\nA = (0, 0)\nB = (3, 0)\nC = (0, 2)\nD = (3, 5)\nk = 2\nL = {2, 3, 4}\n\
    c = Circle(A, B)\ng = Line(A, B)\nh = Line(C, D)\ns = Segment(A, C)\nv = Vector(A, B)";

/// A tool that makes the number `n = Distance(P, Q) + r`.
const TOOL: &str = r#"<geogebra format="5.0"><macro cmdName="Apart" toolName="Apart" toolHelp=""
    iconFile="" showInToolBar="false" copyCaptions="true"><macroInput a0="P" a1="Q" a2="r"/>
    <macroOutput a0="n"/><construction>
    <element type="point" label="P"><coords x="0" y="0" z="1"/></element>
    <element type="point" label="Q"><coords x="2" y="0" z="1"/></element>
    <element type="numeric" label="r"><value val="1"/></element>
    <expression label="n" exp="Distance[P, Q] + r"/>
    <element type="numeric" label="n"><value val="3"/></element>
    </construction></macro></geogebra>"#;

/// The definitions of charts with one form of argument each.
const CHARTS: &[&str] = &[
    "PieChart({Distance(A, B), Area(c), 2})",
    "BarChart({1, 2}, {Integral(f, 0, 1), Integral(f, 1, 2)})",
    "BarChart({1, 2}, {2 Integral(f, 0, 1) + 1, Integral(f, 1, k)})",
    "BarChart({2, 3, 4}, {2, 3, 4}, Distance(A, B))",
    "BarChart({2, 3, 4}, {2, 3, 4}, Integral(f, 0, 1))",
    "BarChart({2, 3, 4}, {2, 3, 4}, k / 4)",
    "BarChart({2, 3, 4}, {2, 3, 4}, Slope(h))",
    "BarChart({2, 3, 4}, {2, 3, 4}, Length(s))",
    "BarChart(Distance(A, C), Distance(A, B) + 3, {2, 3, 4})",
    "PieChart({1, 2, 3}, Midpoint(A, B))",
    "PieChart({1, 2, 3}, Intersect(g, h))",
    "PieChart({1, 2, 3}, Center(c), Radius(c))",
    "PieChart({1, 2, 3}, A + v)",
    "PieChart({1, 2, 3}, (k, 1), 2)",
    "PieChart({1, 2, 3}, (1, 2), 2)",
    "PieChart({1, 2, 3}, (0.5, 1 / 2))",
    "BarChart({2, 3, 4}, {2, 3, 4}, 60°)",
    "PieChart({f(k), f(3), L(2), Element(L, 3)})",
    "PieChart({x(A) + 1, y(C), Length(v)})",
    "PieChart(Flatten({{Integral(f, 0, 1), 2}, {Distance(A, B)}}))",
    "PieChart(Join({1, Integral(f, 0, 1)}, L))",
    "PieChart(Sequence(f(i), i, 1, k + 1))",
    "PieChart(Zip(a^2, a, L))",
    "PieChart(Sort({4, 3, 2}))",
    "PieChart({Mean(L), Min(2, 5), If(k > 1, 2, 5)})",
    "PieChart({Apart(A, B, 1), 2})",
    "PieChart({Apart(A, Midpoint(B, C), k), Integral(f, 0, 1)})",
    "BarChart({2, 3, 4}, {2, 3, 4}, Apart(A, B, 1))",
    "StickGraph({1, 2}, {Integral(f, 0, 1), 2}, AreCollinear(A, B, C))",
    "StepGraph({1, 2}, {f(1), Distance(A, B)}, k > 1)",
    "PieChart(A1:A3)",
    "PieChart({A1, 2 A2})",
];

/// The same with arguments that only the reader of a file defines, which
/// writes them as `$arg(...)`.
const FILE_CHARTS: &[&str] = &[
    "BarChart({2, 3, 4}, {2, 3, 4}, $arg(Distance(Midpoint(A, B), C)))",
    "PieChart($arg(Sequence(Integral(f, 0, i), i, 1, 3)))",
];

fn label(index: usize) -> String {
    format!("chart_{{{index}}}")
}

fn charts() -> impl Iterator<Item = &'static str> {
    CHARTS.iter().chain(FILE_CHARTS).copied()
}

fn prepared() -> Workbench {
    let mut wb = Workbench::from_script(OBJECTS).unwrap();
    let mut tools = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    tools.start_file("geogebra_macro.xml", options).unwrap();
    tools.write_all(TOOL.as_bytes()).unwrap();
    let tools = tools.finish().unwrap().into_inner();
    assert!(wb.open_custom_tools(&tools).unwrap().is_empty());
    for (cell, value) in [("A1", "2"), ("A2", "3"), ("A3", "4")] {
        let address = geo_kernel::spreadsheet::Address::parse(cell).unwrap();
        wb.edit_spreadsheet_cell(address, value).unwrap();
    }
    wb
}

/// A document with all of `CHARTS`, whose second part has a style.
fn styled() -> Workbench {
    let mut wb = prepared();
    for (index, chart) in charts().enumerate() {
        let label = label(index);
        wb.run_line(&format!("{label} = {chart}"))
            .unwrap_or_else(|error| panic!("{chart}: {error}"));
        edit(&mut wb, &label, |style| {
            style.parts = Some([(2, hatched())].into());
        });
    }
    wb
}

/// The document as it was typed and as a snapshot and a file keep it, with
/// whether it was read from a file.
fn copies(wb: Workbench) -> [(&'static str, bool, Workbench); 5] {
    let file = opened(&wb.export_ggb(None).unwrap());
    let twice = opened(&file.export_ggb(None).unwrap());
    [
        ("restored", false, restored(&wb)),
        ("reopened twice", true, twice),
        ("restored from a file", true, restored(&file)),
        ("reopened", true, file),
        ("typed", false, wb),
    ]
}

#[test]
fn any_line_again_changes_nothing() {
    let mut wrong = Vec::new();
    for (how, from_file, mut wb) in copies(styled()) {
        let journal = wb.snapshot_text();
        let bytes = wb.export_ggb(None).unwrap();
        let kept = saved(&wb);
        let mut script = Vec::new();
        for (index, chart) in charts().enumerate() {
            let label = label(index);
            if !kept.contains_key(&label) {
                // The reader of a file skips a command with a call of a tool.
                assert!(from_file && chart.contains("Apart("), "{how}: {chart}");
                continue;
            }
            let line = format!("{label} = {chart}");
            let typed = match line.replace("$arg(", "") {
                typed if typed == line => line,
                typed => typed[..typed.len() - 1].to_owned(),
            };
            let head = wb.redefinition_head(&label).unwrap();
            let shown = format!("{head} {}", wb.shown_definition(&label).unwrap());
            for line in [typed.replace(", ", ","), typed.clone(), shown] {
                if let Err(error) = wb.run_line(&line) {
                    wrong.push(format!("{how}: {line}: {error}"));
                    continue;
                }
                let same = [
                    wb.snapshot_text() == journal,
                    wb.export_ggb(None).unwrap() == bytes,
                ];
                if same != [true; 2] {
                    wrong.push(format!("{how}: {line}: {same:?}"));
                }
                assert!(wb.undo());
                assert!(wb.snapshot_text() == journal, "{how}: {line}: undone");
            }
            script.push(typed);
        }
        wb.attach_script("A", "click", &script.join("\n")).unwrap();
        wb.set_scripts_allowed(true);
        let journal = wb.snapshot_text();
        wb.run_line("RunClickScript(A)").unwrap();
        if wb.snapshot_text() != journal {
            wrong.push(format!("{how}: a script"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_cell_keeps_its_chart_of_integrals() {
    let mut wb = prepared();
    let address = geo_kernel::spreadsheet::Address::parse("B1").unwrap();
    let input = "=PieChart({Integral(f, 0, 1), 2}, Midpoint(A, B))";
    wb.edit_spreadsheet_cell(address, input).unwrap();
    edit(&mut wb, "B1", |style| {
        style.parts = Some([(2, hatched())].into());
    });
    for (how, _, mut wb) in copies(wb) {
        let journal = wb.snapshot_text();
        for input in [input, &input.replace(", ", ",")] {
            wb.edit_spreadsheet_cell(address, input).unwrap();
            assert_eq!(wb.snapshot_text(), journal, "{how}: {input}");
        }
        let other = input.replace("0, 1", "0, 2");
        wb.edit_spreadsheet_cell(address, &other).unwrap();
        assert_eq!(saved(&wb)["B1"].len(), 2, "{how}: colours alone");
    }
}

/// `2 c` and `2 * c` print one definition, whatever command `c` is. The chart
/// takes the new line, but it is no other chart.
#[test]
fn the_operations_around_a_command_can_be_written_in_another_way() {
    let commands = [
        "Integral(f, 0, 1)",
        "Integral(f, 0, 1, true)",
        "NIntegral(f, 0, 1)",
        "Integral(f, 0, x(Midpoint(A, B)))",
        "IntegralBetween(q, f, 0, 0.5)",
        "Angle(A, B, C)",
        "Area(A, B, C)",
        "Area(c)",
        "Distance(A, h)",
        "Length(Vector(A, B))",
        "Mean(L)",
        "Radius(c)",
        "x(Center(c))",
        "x(ClosestPoint(h, A))",
        "x(Element({A, B}, 2))",
        "x(Intersect(g, h))",
        "x(Intersect(Line(A, B), Line(C, D)))",
        "x(Intersect(Line(A, Midpoint(C, D)), Circle(B, Distance(A, B)), 1))",
        "x(Intersect(Circle(A, B), Circle(B, A), 2))",
        "x(Midpoint(A, B))",
        "x(Translate(B, v))",
    ];
    for command in commands {
        let mut wb = prepared();
        wb.run_line("q(x) = (x - 1)^2 + 1").unwrap();
        wb.run_line(&format!("pie = PieChart({{2 {command} + 3, 2}})"))
            .unwrap();
        edit(&mut wb, "pie", |style| {
            style.parts = Some([(2, hatched())].into());
        });
        let line = format!("pie = PieChart({{2*({command}) + 3, 2}})");
        for (how, from_file, mut wb) in copies(wb) {
            if !saved(&wb).contains_key("pie") {
                // The reader of a file skips a list with such an expression.
                let nested = ["Intersect(Line(", "Intersect(Circle("];
                let nested = nested.iter().any(|call| command.contains(call));
                assert!(from_file && nested, "{how}: {command}");
                continue;
            }
            let styles = saved(&wb)["pie"].clone();
            wb.run_line(&line).unwrap();
            assert_eq!(saved(&wb)["pie"], styles, "{how}: {command}");
            assert!(wb.snapshot_text().contains(&line), "{how}: {command}");
        }
    }
}

/// The arguments of the command of every chart in a file, by its label, with
/// the brackets of the reference's file as the ones that are typed.
fn definitions(file: &[u8]) -> BTreeMap<String, String> {
    let xml = geo_import::archive::extract_xml(file).unwrap();
    let commands = xml.split("<command ").skip(1).filter_map(|command| {
        let command = command.split_once("</command>")?.0;
        let input = command.split_once("<input ")?.1.split_once("/>")?.0;
        let label = command.split_once("<output a0=\"")?.1.split_once('"')?.0;
        let input = input.replace('[', "(").replace(']', ")");
        let input = input.replace("^(2)", "^2").replace(" a1=\"(0, 0)\"", "");
        Some((label.to_owned(), input.trim().to_owned()))
    });
    commands.collect()
}

/// The reference prints the local variables of a command, so another name
/// makes another chart.
#[test]
fn another_name_of_a_local_variable_is_kept() {
    let (wb, lines) = cases::styled(25);
    let expected = definitions(&recorded(25));
    assert_eq!(expected.len(), 6);
    for (copy, mut wb) in cases::copies(wb).into_iter().enumerate() {
        for line in &lines {
            wb.run_line(line).unwrap();
            let (label, definition) = line.split_once(" = ").unwrap();
            let shown = wb.shown_definition(label).unwrap();
            assert_eq!(shown, definition, "{copy}: {label}");
            assert!(wb.snapshot_text().contains(line), "{copy}: {label}");
        }
        for (how, wb) in [("restored", restored(&wb)), ("saved", wb)] {
            let now = definitions(&wb.export_ggb(None).unwrap());
            assert_eq!(now, expected, "{copy}: {how}");
        }
    }
}

/// A definition is tried before the journal is replayed with it, and the
/// empty cells it made for that are gone by then.
#[test]
fn a_chart_can_read_a_cell_that_was_empty() {
    let cell = |name| geo_kernel::spreadsheet::Address::parse(name).unwrap();
    for (old, new) in [
        ("PieChart({1, 2, 3})", "PieChart({1, C5, 3})"),
        ("PieChart(A1:A3)", "PieChart(A1:A4)"),
        ("BarChart({1, 2}, {3, 4})", "BarChart({1, 2}, {3, C5})"),
    ] {
        let mut named = prepared();
        named.run_line(&format!("chart = {old}")).unwrap();
        let mut script = restored(&named);
        named.run_line(&format!("chart = {new}")).unwrap();
        script
            .attach_script("A", "click", &format!("chart = {new}"))
            .unwrap();
        script.set_scripts_allowed(true);
        script.run_line("RunClickScript(A)").unwrap();
        let mut in_cell = prepared();
        for definition in [old, new] {
            in_cell
                .edit_spreadsheet_cell(cell("B1"), &format!("={definition}"))
                .unwrap();
        }
        for (wb, label) in [(named, "chart"), (script, "chart"), (in_cell, "B1")] {
            let read = if new.contains("C5") { "C5" } else { "A4" };
            let c = wb.construction();
            let mut reads: Vec<_> = c.inputs(c.id(label).unwrap()).collect();
            reads.extend(reads.clone().into_iter().flat_map(|id| c.reads(id)));
            let empty = c.id(read).filter(|id| reads.contains(id));
            assert!(empty.is_some(), "{label}: {new}");
            restored(&wb);
        }
    }
}

/// Where the kernel cannot tell whether a line is another definition, the
/// chart takes the line and keeps its styles: neither gets lost.
#[test]
fn a_line_in_doubt_is_written_and_loses_no_style() {
    let mut wrong = Vec::new();
    for (old, new) in [
        // coordinates and an angle inside a command
        (
            "PieChart({2 x(Intersect(Line(A, (1, 2)), h)) + 1, 2})",
            "PieChart({2*x(Intersect(Line(A, (1, 2)), h)) + 1, 2})",
        ),
        (
            "PieChart({2 x(Intersect(Rotate(g, 30°), h)) + 1, 2})",
            "PieChart({2*x(Intersect(Rotate(g, 30°), h)) + 1, 2})",
        ),
        // the kernel has one form for both
        (
            "PieChart({1, 2}, Intersect(c, q))",
            "PieChart({1, 2}, Intersect(c, q, 1))",
        ),
        ("PieChart({Mean(2, 5), 2})", "PieChart({Mean({2, 5}), 2})"),
        (
            "PieChart({Length(1..3), 2})",
            "PieChart({Length(Sequence(1, 3)), 2})",
        ),
        (
            "BarChart({2, 3, 4}, {2, 3, 4}, Angle(1))",
            "BarChart({2, 3, 4}, {2, 3, 4}, Angle(2 - 1))",
        ),
    ] {
        let mut wb = prepared();
        wb.run_line("q = Circle(B, 2)").unwrap();
        if let Err(error) = wb.run_line(&format!("chart = {old}")) {
            wrong.push(format!("{old}: {error}"));
            continue;
        }
        edit(&mut wb, "chart", |style| {
            style.parts = Some([(2, hatched())].into());
        });
        for (how, mut wb) in [("restored", restored(&wb)), ("typed", wb)] {
            let styles = saved(&wb)["chart"].clone();
            let line = format!("chart = {new}");
            wb.run_line(&line).unwrap();
            assert_eq!(saved(&wb)["chart"], styles, "{how}: {new}");
            assert!(wb.snapshot_text().contains(&line), "{how}: {new}");
            assert!(wb.undo());
            assert!(wb.snapshot_text().contains(old), "{how}: {new}: undone");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The points of two circles or conics that are made after a chart change how
/// the kernel holds the point in its line, and in which order.
#[test]
fn points_made_after_a_chart_make_it_no_other_one() {
    let conics = "c = Circle((0, 0), 3)\nd = Circle((4, 0), 3)\n\
        e_1 = Ellipse((-1, 0), (1, 0), 3)\ne_2 = Ellipse((0, -1), (0, 1), 3)";
    for (first, second) in [("c", "d"), ("d", "c"), ("e_1", "e_2"), ("e_2", "e_1")] {
        for chart in [
            format!("PieChart({{2 k, 3}}, Intersect({first}, {second}, 1))"),
            format!("PieChart({{2 k + x(Intersect({first}, {second}, 1)) + 9, 3}})"),
        ] {
            let mut wb = Workbench::from_script(&format!("k = 2\n{conics}")).unwrap();
            wb.run_line(&format!("pie = {chart}")).unwrap();
            edit(&mut wb, "pie", |style| {
                style.parts = Some([(2, hatched())].into());
            });
            let (a, b) = if first < second {
                (first, second)
            } else {
                (second, first)
            };
            wb.run_line(&format!("I = Intersect({a}, {b})")).unwrap();
            for (how, _, mut wb) in copies(wb) {
                let styles = saved(&wb)["pie"].clone();
                let line = format!("pie = {}", chart.replace("2 k", "2*k"));
                wb.run_line(&line).unwrap();
                assert_eq!(saved(&wb)["pie"], styles, "{how}: {line}");
                // Another circle is certainly another definition.
                let other = line.replace(&format!("({first},"), "(Circle((0, 0), 3.5),");
                if wb.run_line(&other).is_ok() {
                    let kept = saved(&wb).remove("pie").unwrap_or_default();
                    let alpha = kept.iter().any(|tag| tag.contains("barAlpha"));
                    assert!(!alpha, "{how}: {other}");
                }
            }
        }
    }
}

/// An intersection keeps which of its points it is, and that is not printed.
#[test]
fn a_moved_intersection_is_no_other_definition() {
    let mut wb = Workbench::from_script(
        "A = (-5, 0)\nB = (0, 0)\nO = (0, 0)\nc = Circle(O, 2)\n\
         pie = PieChart({2 x(Intersect(Segment(A, B), c, 1)) + 9, 2})",
    )
    .unwrap();
    edit(&mut wb, "pie", |style| {
        style.parts = Some([(2, hatched())].into());
    });
    let styles = saved(&wb)["pie"].clone();
    for x in [4.0, 5.0, 0.0] {
        let b = wb.construction().id("B").unwrap();
        assert!(wb.move_point(b, x, 0.0));
    }
    let line = "pie = PieChart({2*x(Intersect(Segment(A, B), c, 1)) + 9, 2})";
    wb.run_line(line).unwrap();
    assert_eq!(saved(&wb)["pie"], styles);
}
