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

/// `2 c` and `2 * c` print one definition, whatever command `c` is.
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
            let journal = wb.snapshot_text();
            if !saved(&wb).contains_key("pie") {
                // The reader of a file skips a list with such an expression.
                let nested = ["Intersect(Line(", "Intersect(Circle("];
                let nested = nested.iter().any(|call| command.contains(call));
                assert!(from_file && nested, "{how}: {command}");
                continue;
            }
            wb.run_line(&line).unwrap();
            assert!(wb.snapshot_text() == journal, "{how}: {command}");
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

/// `e` is a number until an object takes the name. The old chart reads the
/// number and the new one the object, whose place is before it.
#[test]
fn a_name_that_got_an_object_is_another_input() {
    let (wb, lines) = cases::styled(26);
    let expected = definitions(&recorded(26));
    for (copy, mut wb) in cases::copies(wb).into_iter().enumerate() {
        for line in &lines {
            wb.run_line(line).unwrap();
        }
        let c = wb.construction();
        let (pie, e) = (c.id("pie").unwrap(), c.id("e").unwrap());
        assert!(
            c.reads(c.inputs(pie).next().unwrap()).contains(&e),
            "{copy}"
        );
        assert_eq!(definitions(&wb.export_ggb(None).unwrap()), expected);
        // The same line reads the same objects now.
        edit(&mut wb, "pie", |style| {
            style.parts = Some([(2, hatched())].into());
        });
        let journal = wb.snapshot_text();
        wb.run_line(&lines[1]).unwrap();
        assert_eq!(wb.snapshot_text(), journal, "{copy}");
    }
    let address = geo_kernel::spreadsheet::Address::parse("B1").unwrap();
    let mut wb = Workbench::default();
    wb.edit_spreadsheet_cell(address, "=PieChart({1, e, 3})")
        .unwrap();
    edit(&mut wb, "B1", |style| {
        style.parts = Some([(2, hatched())].into());
    });
    wb.run_line("e = 5").unwrap();
    wb.edit_spreadsheet_cell(address, "=PieChart({1, e, 3})")
        .unwrap();
    let c = wb.construction();
    let pie = c.id("B1").unwrap();
    let list = c.inputs(pie).next().unwrap();
    assert!(c.reads(list).contains(&c.id("e").unwrap()));
    assert_eq!(saved(&wb)["B1"].len(), 3, "colours alone");
}
