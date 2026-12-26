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
    let (inside, outside) = (world(1.0, 0.0), world(4.0, 0.0));
    let both = ["A", "c", "P", "f", "g"];
    for (from, to) in [(inside, outside), (outside, inside)] {
        drag(&mut h, from, to);
        assert_eq!(labels(&h), both);
    }
    // The undo of a drag only puts the point back.
    for _ in 0..2 {
        undo(&mut h);
        assert_eq!(labels(&h), both);
    }
    // That of a new point reads a stored document, without the command.
    h.state_mut().tool.set_tool(Tool::Point);
    click(&mut h, world(-3.0, 1.0));
    assert_eq!(labels(&h), ["A", "c", "P", "f", "g", "B"]);
    undo(&mut h);
    assert_eq!(labels(&h), inputs);
    h.state_mut().tool.set_tool(Tool::Move);
    drag(&mut h, inside, outside);
    assert_eq!(labels(&h), inputs);
}
