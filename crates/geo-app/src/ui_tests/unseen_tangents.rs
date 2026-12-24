//! The tangent tool on a point inside a circle: no line is defined.

use super::*;

/// Nothing is listed until the point leaves the circle.
#[test]
fn the_tool_lists_no_tangents_before_one_is_defined() {
    let mut h = harness("A = (0, 0)\nc = Circle(A, 2)\nP = (1, 0)\n");
    h.state_mut().tool.set_tool(Tool::Tangents);
    click(&mut h, world(1.0, 0.0));
    click(&mut h, world(-2.0, 0.0));
    let inputs = ["A", "c", "P"];
    assert_eq!(labels(&h), inputs);
    assert!(!h.state().has_selection());
    h.state_mut().tool.set_tool(Tool::Move);
    drag(&mut h, world(1.0, 0.0), world(4.0, 0.0));
    let both = ["A", "c", "P", "f", "g"];
    assert_eq!(labels(&h), both);
    drag(&mut h, world(4.0, 0.0), world(1.0, 0.0));
    assert_eq!(labels(&h), both);
    undo(&mut h);
    assert_eq!(labels(&h), both);
    // The reference reads the step from a file, which has no such command.
    undo(&mut h);
    assert_eq!(labels(&h), inputs);
    drag(&mut h, world(1.0, 0.0), world(4.0, 0.0));
    assert_eq!(labels(&h), inputs);
}
