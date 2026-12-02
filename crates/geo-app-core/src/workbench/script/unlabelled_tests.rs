//! Scripting commands whose argument makes an object of its own
//! (`CommandsTest.java:3881` to `:4148`): the command changes that object,
//! which goes away with it, and the document stays as it was.

use super::*;

fn bench() -> Workbench {
    let mut wb = Workbench::default();
    wb.set_scripts_allowed(true);
    wb
}

#[test]
fn a_command_argument_without_a_label_is_accepted() {
    let mut wb = bench();
    for line in [
        "SetCaption(Polygon((1,1),(2,1/2),4), \"GeoGebra\")",
        "SetFilling(Polygon((1,1),(2,1/2),4), 42)",
        "ShowLabel(Polygon((1,1),(2,1/2),4), false)",
        "SetDecoration(Segment((0,1),(1,0)), 1, 2)",
        "SelectObjects(Polygon((1,1),(2,1/2),4), (1,1))",
    ] {
        wb.run_command(line)
            .unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    assert_eq!(wb.construction().len(), 0);
}

#[test]
fn an_equation_argument_is_read_as_an_equation() {
    let mut wb = bench();
    wb.run_command("SetLineStyle(x+y=17, 42)").unwrap();
    wb.run_command("SetLineOpacity(-2x+5y=10, 0.5)").unwrap();
    assert_eq!(wb.construction().len(), 0);
}

#[test]
fn set_value_of_an_unlabelled_object_changes_nothing() {
    let mut wb = bench();
    wb.run_command("SetValue(false, 0)").unwrap();
    wb.run_command("SetValue({1,2,3,4,5}, 4, Polygon((1,1),(2,1/2),4))")
        .unwrap();
    wb.run_command("SetValue({1,2,3}, 4, 7)").unwrap();
    // `setValue3` refuses an index past the end plus one.
    assert!(wb.run_command("SetValue({1,2,3}, 5, 7)").is_err());
    assert!(wb.run_command("SetValue(missing, 1)").is_err());
    assert_eq!(wb.construction().len(), 0);
}

#[test]
fn the_scripts_of_an_unlabelled_object_are_none() {
    let mut wb = bench();
    wb.run_command("RunClickScript((1,1))").unwrap();
    wb.run_command("RunUpdateScript((1,1))").unwrap();
    assert!(wb.run_command("RunClickScript(missing)").is_err());
}

#[test]
fn rename_gives_an_unlabelled_object_its_first_label() {
    let mut wb = bench();
    wb.run_command("Rename(6*7, \"a\")").unwrap();
    let a = wb.construction().id("a").expect("a");
    assert_eq!(wb.construction().numeric_value("a"), Some(42.0));
    wb.run_command("Rename(a, \"b\")").unwrap();
    assert!(wb.construction().id("a").is_none());
    assert!(wb.construction().id("b").is_some());
    assert!(wb.run_command("Rename(1, \"b\")").is_err());
    assert!(wb.run_command("Rename(1, \"42\")").is_err());
    let _ = a;
}

#[test]
fn tool_image_runs_from_the_input_bar() {
    let mut wb = bench();
    wb.tool_pictures = Some(|_| geo_kernel::kernel::image::encode_png(1, 1, &[1, 2, 3]));
    wb.run_line("ToolImage(42)").unwrap();
    assert_eq!(wb.construction().len(), 1);
    wb.run_line("pic = ToolImage(42, (1, 1))").unwrap();
    assert!(wb.construction().id("pic").is_some());
}

#[test]
fn a_comparison_argument_is_no_equation() {
    let mut wb = bench();
    wb.run_line("a = 1").unwrap();
    wb.run_line("b = false").unwrap();
    let b = wb.construction().id("b").unwrap();
    wb.run_command("SetValue(b, a == 1)").unwrap();
    assert_eq!(wb.construction().value(b), geo_kernel::Value::Bool(true));
    wb.run_command("SetValue(b, a <= 0)").unwrap();
    assert_eq!(wb.construction().value(b), geo_kernel::Value::Bool(false));
}
