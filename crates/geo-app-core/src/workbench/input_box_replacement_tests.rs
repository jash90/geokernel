//! What an input box does to the object it is linked to: its place, its
//! slider, its kind and what reads it.

use super::super::template_tests::reopened;
use super::*;
use geo_kernel::Value;

fn value(w: &Workbench, label: &str) -> Value {
    let c = w.construction();
    c.value(c.id(label).unwrap())
}

fn enter(w: &mut Workbench, text: &str) -> Result<(), String> {
    let id = w.construction().id("p").unwrap();
    w.submit_input_box(id, text)
}

/// The document `lines` with the plain and the symbolic box `p` of `link`.
fn both(lines: &str, link: &str) -> [(bool, Workbench); 2] {
    [false, true].map(|symbolic| {
        let mut script = format!("{lines}\np = $inputBox({link}, _)");
        if symbolic {
            script.push_str("\n$symbolic(p, true)");
        }
        (symbolic, Workbench::from_script(&script).unwrap())
    })
}

#[test]
fn a_command_with_unnamed_inputs_takes_the_text_of_its_box() {
    for (lines, link, text) in [
        ("a = Distance((0, 0), (b, 1))", "a", "7"),
        ("a = Line((0, 0), (b, 1))", "a", "y = x + 1"),
        ("a = Circle((0, 0), b + 1)", "a", "x^2 + y^2 = 7"),
        ("P = Midpoint((0, 0), (b, 1))", "P", "(3, 4)"),
    ] {
        for (symbolic, mut w) in both(&format!("b = 2\n{lines}"), link) {
            enter(&mut w, text).unwrap_or_else(|e| panic!("{lines} {symbolic}: {e}"));
            assert!(value(&w, link).is_defined(), "{lines} {symbolic}");
            assert!(reopened(&w).construction().id("p").is_some());
            assert!(w.undo() && value(&w, link).is_defined());
        }
    }
}
