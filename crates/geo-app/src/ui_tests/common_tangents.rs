//! The tangent tool on two circles that cross.

use super::*;

/// The tool lists the two tangents that are defined, the others take the
/// next names once the circles are apart.
#[test]
fn the_tool_names_only_the_defined_common_tangents() {
    let mut h = harness("A = (0, 0)\nB = (3, 0)\nc = Circle(A, 2)\nd = Circle(B, 2)\n");
    h.state_mut().tool.set_tool(Tool::Tangents);
    click(&mut h, world(-2.0, 0.0));
    click(&mut h, world(5.0, 0.0));
    let names = ["A", "B", "c", "d", "f", "g"];
    assert_eq!(labels(&h), names);
    let wb = &h.state().wb;
    let line = "{f, g, \"\", \"\"} = Tangent(c, d)";
    assert!(wb.snapshot_text().contains(line), "{}", wb.snapshot_text());
    undo(&mut h);
    assert_eq!(labels(&h), names[..4]);
    redo(&mut h);
    assert_eq!(labels(&h), names);
    let wb = &mut h.state_mut().wb;
    let b = wb.construction().id("B").unwrap();
    assert!(wb.move_point(b, 5.0, 0.0));
    let c = wb.construction();
    let slots = c.output_slots(c.id("f").unwrap()).unwrap();
    let slots: Vec<_> = slots.into_iter().map(|id| c.label(id)).collect();
    assert_eq!(slots, ["f", "g", "h", "i"]);
}
