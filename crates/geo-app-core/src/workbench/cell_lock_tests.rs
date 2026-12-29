//! The locks of cells (`spreadsheet-equationlock`, `spreadsheet-filelock`)
//! and the formulas that follow the cells they read to new places
//! (`spreadsheet-gluedmove`).

use super::*;
use crate::spreadsheet::{copy_cells, Insert, Selection};
use geo_kernel::spreadsheet::Address;

fn at(cell: &str) -> Address {
    Address::parse(cell).unwrap()
}

fn cells(first: &str, last: &str) -> Selection {
    Selection::cells(at(first), at(last))
}

fn edited(edits: &[(&str, &str)]) -> Workbench {
    let mut wb = Workbench::default();
    for (cell, input) in edits {
        wb.edit_spreadsheet_cell(at(cell), input).unwrap();
    }
    wb
}

fn locked(wb: &Workbench, cell: &str) -> bool {
    wb.cell_lock(at(cell))
        .unwrap_or_else(|| panic!("no {cell}"))
}

/// Whether the cell is still there after Delete.
fn survives_delete(wb: &mut Workbench, cell: &str) -> bool {
    wb.delete_selected_cells(cells(cell, cell)).unwrap();
    wb.construction().id(cell).is_some()
}

/// A file with the number `B1 = 4` and the cell `A1`, whose element holds
/// `tag`.
fn opened(expression: &str, kind: &str, tag: &str) -> Workbench {
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <expression label="B1" exp="4"/>
        <element type="numeric" label="B1"><value val="4"/></element>
        <expression label="A1" exp="{expression}"/>
        <element type="{kind}" label="A1"><show object="true" label="false"/>{tag}</element>
        </construction></geogebra>"#
    );
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "sheet").unwrap();
    wb
}

const CURVES: [(&str, &str); 4] = [
    ("x² + y² = B1", "conic"),
    ("y = B1 x", "line"),
    ("A1(x) = B1 x³", "function"),
    ("x³ + y³ = B1", "implicitpoly"),
];

#[test]
fn an_equation_of_a_file_is_locked_only_by_its_tag() {
    for (expression, kind) in CURVES {
        for (tag, lock) in [
            ("", false),
            (r#"<fixed val="false"/>"#, false),
            (r#"<fixed val="true"/>"#, true),
        ] {
            let context = format!("{expression} {tag}");
            let mut wb = opened(expression, kind, tag);
            assert_eq!(locked(&wb, "A1"), lock, "{context}");
            let bytes = wb.export_ggb(None).unwrap();
            assert_eq!(survives_delete(&mut wb, "A1"), lock, "{context}");
            // The file and the script that the document writes say the same.
            let mut again = Workbench::default();
            again.load_bytes(&bytes, "again").unwrap();
            assert_eq!(locked(&again, "A1"), lock, "{context}");
        }
        // Without the lock the curve goes with the number it reads.
        let mut wb = opened(expression, kind, "");
        assert!(!survives_delete(&mut wb, "B1"), "{expression}");
        assert!(wb.construction().id("A1").is_none(), "{expression}");
        let mut wb = opened(expression, kind, "");
        wb.edit_spreadsheet_cell(at("A1"), "").unwrap();
        assert!(wb.construction().id("A1").is_none(), "{expression}");
        // It keeps what it is in the place of another definition.
        let mut wb = opened(expression, kind, "");
        wb.edit_spreadsheet_cell(at("A1"), "x^2+y^2=9").unwrap();
        assert!(!locked(&wb, "A1"), "{expression}");
    }
}

#[test]
fn a_copy_takes_the_lock_of_its_source() {
    for (tag, lock) in [("", false), (r#"<fixed val="true"/>"#, true)] {
        let mut wb = opened("x² + y² = B1", "conic", tag);
        wb.fill_cells(cells("A1", "A1"), (at("A2"), at("A3")))
            .unwrap();
        let clip = copy_cells(&wb, cells("A1", "A1")).unwrap().unwrap();
        survives_delete(&mut wb, "A1");
        let text = clip.text.clone();
        wb.paste_cells(Some(&clip), &text, cells("C1", "C1"))
            .unwrap();
        for cell in ["A2", "A3", "C1"] {
            assert_eq!(locked(&wb, cell), lock, "{cell} {tag}");
        }
        let mut wb = opened("x² + y² = B1", "conic", tag);
        wb.run_line("FillCells(A2:A3, A1)").unwrap();
        assert_eq!([locked(&wb, "A2"), locked(&wb, "A3")], [lock; 2], "{tag}");
        assert!(wb.undo());
        assert!(wb.redo());
        assert_eq!([locked(&wb, "A2"), locked(&wb, "A3")], [lock; 2], "{tag}");
    }
}

#[test]
fn an_equation_typed_over_a_value_stays_unlocked() {
    for value in ["2", "abc", "=(1,2)", "=B1+1", "={1,2}", "=Circle((0,0),1)"] {
        for equation in ["x^2+y^2=B1", "y=B1x", "y=x^3", "=x^2"] {
            let context = format!("{value} {equation}");
            let mut wb = edited(&[("B1", "4"), ("A1", value), ("A1", equation)]);
            assert!(!locked(&wb, "A1"), "{context}");
            // The lock belongs to the edit.
            assert!(wb.undo(), "{context}");
            assert!(wb.redo(), "{context}");
            assert!(!locked(&wb, "A1"), "{context}");
            let mut again = Workbench::default();
            again
                .load_bytes(&wb.export_ggb(None).unwrap(), "again")
                .unwrap();
            assert!(!locked(&again, "A1"), "{context}");
            assert!(!survives_delete(&mut wb, "A1"), "{context}");
        }
    }
    // An equation in an empty cell or over another one is locked, and what
    // is typed over it as far as that can be.
    for (over, lock) in [
        ("y=x", true),
        ("=x^2", true),
        ("=(1,2)", true),
        ("={1,2}", true),
        ("=\"a\"+B1", true),
        ("=Circle((0,0),1)", true),
        ("abc", false),
        ("5", false),
        ("=B1+1", false),
        ("=true", false),
    ] {
        let mut wb = edited(&[("B1", "4"), ("A1", "x^2+y^2=B1"), ("A1", over)]);
        assert_eq!(locked(&wb, "A1"), lock, "{over}");
        assert_eq!(survives_delete(&mut wb, "A1"), lock, "{over}");
    }
}

fn number(wb: &Workbench, name: &str) -> Option<f64> {
    let c = wb.construction();
    match c.value(c.id(name)?) {
        Value::Number(value) => Some(value),
        _ => None,
    }
}

const NUMBERS: [(&str, &str); 6] = [
    ("B1", "2"),
    ("C1", "3"),
    ("B2", "1.5"),
    ("C2", "2.5"),
    ("B3", "0.5"),
    ("C3", "1.25"),
];

/// Every object whose definition holds a cell in a name written together
/// keeps the cell it reads, also when another number comes to the old place.
#[test]
fn glued_names_follow_the_cells_that_move() {
    let mut wb = edited(&NUMBERS);
    for line in [
        "k = 4",
        "n = B3C3^2",
        "m = 60/-B3C3",
        "s = Sum(jB3, j, 1, 3)",
        "h(x) = kB3x",
        "g: y = $B$3x",
        "w = asinB3",
        "q = B3sin(C3)",
    ] {
        wb.run_line(line).unwrap();
    }
    for (cell, input) in [
        ("A3", "=kB3"),
        ("D3", "x^2+B3C3y^2=25"),
        ("E3", "=sinB3"),
        ("F3", "=Sequence(jB3, j, 1, 3)"),
    ] {
        wb.edit_spreadsheet_cell(at(cell), input).unwrap();
    }
    let names = ["n", "m", "s", "w", "q"];
    let before = names.map(|name| number(&wb, name).unwrap());
    let cells_before = [number(&wb, "A3"), number(&wb, "E3")];
    wb.insert_cells(cells("A2", "A2"), Insert::Above).unwrap();
    assert_eq!(names.map(|name| number(&wb, name).unwrap()), before);
    assert_eq!([number(&wb, "A4"), number(&wb, "E4")], cells_before);
    let c = wb.construction();
    assert!(!c.is_independent_text(c.id("D4").unwrap()));
    assert_eq!(c.kind(c.id("F4").unwrap()), Kind::List);
    // The number at the old place is read by none of them.
    let b3 = c.id("B3").unwrap();
    assert!(wb.set_number(b3, 7.0));
    assert_eq!(names.map(|name| number(&wb, name).unwrap()), before);
    // The new place is.
    let b4 = wb.construction().id("B4").unwrap();
    assert!(wb.set_number(b4, 1.0));
    assert_eq!(number(&wb, "n"), Some(1.5625));
    assert_eq!(number(&wb, "m"), Some(-48.0));
    assert_eq!(number(&wb, "s"), Some(6.0));
    assert_eq!(number(&wb, "A4"), Some(4.0));
    let readers = wb.dependents(&[b4]);
    for name in ["h", "g", "D4", "F4", "w", "q"] {
        assert!(readers.iter().any(|label| **label == *name), "{name}");
    }
    // And back over the row that was inserted.
    wb.delete_rows(cells("A2", "A2")).unwrap();
    assert_eq!(number(&wb, "n"), Some(1.5625));
    assert_eq!(number(&wb, "A3"), Some(4.0));
}

/// The form of the equation is written for a curve of a command and for one
/// of a file. Another line keeps it, a conic in the place of a line does not
/// (`spreadsheet-equationform`), and a number has none.
#[test]
fn an_edit_drops_the_form_of_an_equation_with_the_equation() {
    let conic = r#"<eqnStyle style="implicit"/>"#;
    let line = r#"<eqnStyle style="explicit"/>"#;
    let sources: [&dyn Fn() -> Workbench; 3] = [
        &|| edited(&[("B1", "4"), ("A1", "=Circle((0,0),1)")]),
        &|| opened("x² + y² = B1", "conic", conic),
        &|| opened("y = B1 x", "line", line),
    ];
    for (at_source, source) in sources.iter().enumerate() {
        for (input, shown) in [
            ("7", "7"),
            ("abc", "abc"),
            ("=(1,2)", "(1, 2)"),
            ("=x^2", "x²"),
            ("y=3x", "y = 3x"),
            (
                "(x-1)^2+y^2=9",
                if at_source == 1 {
                    "x² + y² - 2x = 8"
                } else {
                    "(x - 1)² + y² = 9"
                },
            ),
        ] {
            let mut wb = source();
            wb.edit_spreadsheet_cell(at("A1"), input).unwrap();
            assert_eq!(
                wb.spreadsheet_display(at("A1")),
                shown,
                "{at_source} {input}"
            );
            assert!(wb.undo() && wb.redo());
            assert_eq!(
                wb.spreadsheet_display(at("A1")),
                shown,
                "{at_source} {input}"
            );
        }
    }
}

/// A copy over the used cell `B1` whose reader `D1` cannot follow: the cell
/// keeps its value, takes the look of the source all the same
/// (`setAllVisualProperties` runs before `processCollectedRedefineCalls`
/// fails), and its lock unless it is a number, an angle or a truth value that
/// the look of a shown source shows (`isFixable`). Recorded on 112919f.
#[test]
fn a_cell_that_a_refused_copy_leaves_takes_the_look_and_a_lock_that_fits() {
    let mut wrong = Vec::new();
    for (value, reader, scalar) in [
        ("4", "=B1+1", true),
        ("=1+3", "=B1+1", true),
        ("(1,2)", "=B1+1", false),
        ("true", "=!B1", true),
        ("30°", "=B1+1", true),
        ("={1,2}", "=Sum(B1)", false),
    ] {
        for shown in [true, false] {
            for paste in [false, true] {
                let mut wb = edited(&[
                    ("B1", value),
                    ("D1", reader),
                    ("A1", "x^2+y^2=9"),
                    ("A2", "y=x"),
                ]);
                let source = wb.construction().id("A1").unwrap();
                wb.run_line(r##"SetColor(A1, "#FF0000")"##).unwrap();
                // The reference shows a typed conic, here it starts hidden.
                if wb.show_flag(source) != shown {
                    wb.toggle_visible(source);
                }
                assert_eq!(wb.show_flag(source), shown);
                let before = wb.construction().value(wb.construction().id("B1").unwrap());
                let depth = wb.undo_depth();
                if paste {
                    let clip = copy_cells(&wb, cells("A1", "A2")).unwrap().unwrap();
                    let text = clip.text.clone();
                    wb.paste_cells(Some(&clip), &text, cells("B1", "B2"))
                        .unwrap();
                } else {
                    wb.fill_cells(cells("A1", "A2"), (at("B1"), at("B2")))
                        .unwrap();
                }
                let id = wb.construction().id("B1").unwrap();
                let seen = (
                    wb.construction().value(id) == before,
                    wb.construction().drawing_style(id).color,
                    locked(&wb, "B1"),
                    wb.construction().id("B2").is_some(),
                    wb.undo_depth() == depth,
                );
                let expected = (true, Some([255, 0, 0]), !(scalar && shown), true, true);
                if seen != expected {
                    wrong.push(format!("{value} shown={shown} paste={paste}: {seen:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
