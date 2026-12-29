#!/usr/bin/env python3
"""Write fixed inputs for the interaction parity recordings."""

import json
from pathlib import Path


def pointer(t, kind, x, y):
    return {"t": t, "type": "mouse_" + kind, "pos": [x, y]}


def event(t, kind, **fields):
    return {"t": t, "type": kind, **fields}


def case(name, mode, script, *events):
    return dict(name=name, tool_mode=mode, initial_script=script, events=list(events))


directory = Path(__file__).resolve().parent
fixture = directory.parents[2] / "crates/geo-mcp/tests/fixtures/pointer_scenarios.json"
legacy = {s["name"]: s for s in json.loads(fixture.read_text())["scenarios"]}

# Copy the input fields exactly, including their original event times.
cases = [
    {key: legacy[name][key] for key in ("name", "tool_mode", "initial_script", "events")}
    for name in (
        "free_equation_line_not_draggable",
        "area_tool_on_polygon",
        "enter_on_empty_input_row",
        "tool_text_places_literal",
        "tool_input_box_places_empty_widget",
        "press_on_polygon_edge_does_nothing",
        "segment_tool_twice_stays_selected",
        "delete_tool_stroke_erases_crossed_object",
        "drag_point_on_line_slides",
        "zoom_in_tool_rectangle_fills_canvas",
    )
]

# `CreateListToolTest` drags twice at the end before it releases.
cases.append(case("create_list_rectangle_two_moves", 71, ["A = (0, 0)", "B = (2, 2)", "C = (5, 1)"],
                  pointer(0, "down", -0.5, 2.49), pointer(150, "move", 2.5, -0.51),
                  pointer(180, "move", 2.5, -0.51), pointer(220, "up", 2.5, -0.51)))

cases += [
    case("controller_drag_time_gate", 0, ["A = (1, 1)"],
         pointer(0, "down", 1, 0.99),
         {**pointer(80, "move", 2, 0.99), "since_press_ms": 80},
         {**pointer(150, "move", 3, 0.99), "since_press_ms": 150},
         pointer(230, "up", 3, 0.99)),
    case("hit_radius_mouse_and_touch", 0, ["A = (1, 1)"],
         event(0, "hit_test", pos=[1.4, 0.99], source="mouse"),
         event(150, "hit_test", pos=[1.4, 0.99], source="touch")),
    case("dependent_line_snap", 0, ["A = (1, 1)", "B = (4, 2)", "f = Line(A, B)"],
         pointer(0, "down", 2.5, 1.49), pointer(150, "move", 3.44, 2.41),
         pointer(210, "up", 3.44, 2.41)),
    case("grid_steps_during_zoom", 0, [],
         event(0, "wheel", pos=[0, -0.01], deltaY=-100),
         event(130, "wheel", pos=[0, -0.01], deltaY=-100),
         event(260, "wheel", pos=[0, -0.01], deltaY=-100),
         event(390, "wheel", pos=[0, -0.01], deltaY=-100)),
    case("pan_off_axis", 0, [],
         pointer(0, "down", 2, 1.99), pointer(150, "move", 3, 2.01),
         pointer(200, "move", 4, 2.03), pointer(260, "up", 4, 2.03)),
    case("pan_near_axis_inside_lock_cone", 40, [],
         pointer(0, "down", 2, 1.99), pointer(150, "move", 2.24, 2.07),
         pointer(200, "move", 2.8, 2.13), pointer(260, "up", 2.8, 2.13)),
    case("segment_preview_endpoint", 15, [],
         pointer(0, "down", 1, 0.99), pointer(60, "up", 1, 0.99),
         pointer(150, "move", 3.04, 2.05),
         pointer(220, "down", 3.04, 2.05), pointer(280, "up", 3.04, 2.05)),
    case("zoom_rectangle_near_view_aspect", 41, [],
         pointer(0, "down", -4, 3.99), pointer(150, "move", 2, -0.81),
         pointer(220, "up", 2, -0.81)),
    case("segment_preview_hits_existing_point", 15, ["B = (3, 2)"],
         pointer(0, "down", 1, 0.99), pointer(60, "up", 1, 0.99),
         pointer(150, "move", 3.04, 2.05)),
    case("resize_after_view_reload", 0, ["A = (1, 1)"],
         event(0, "wheel", pos=[2, 0.99], deltaY=-100),
         event(150, "reload_view"),
         event(250, "resize_canvas", width=1092, height=847)),
    case("rapid_second_press_on_point", 0, ["A = (1, 1)"],
         pointer(0, "down", 1, 0.99), pointer(40, "up", 1, 0.99),
         {**pointer(100, "down", 1, 0.99), "since_release_ms": 60},
         pointer(140, "up", 1, 0.99),
         {**pointer(700, "down", 1, 0.99), "since_release_ms": 560},
         pointer(740, "up", 1, 0.99)),
    case("point_visibility_with_automatic_labeling", 1, [],
         event(0, "algebra_visibility", visible=True),
         pointer(150, "down", 2, 0.99), pointer(220, "up", 2, 0.99),
         event(300, "algebra_visibility", visible=False),
         pointer(450, "down", 4, 2.99), pointer(520, "up", 4, 2.99)),
    case("context_menu_routes_object_or_canvas", 0, ["A = (1, 1)"],
         {**pointer(0, "down", 4, 2.99), "right_click": True},
         {**pointer(60, "up", 4, 2.99), "right_click": True},
         {**pointer(200, "down", 1, 0.99), "right_click": True},
         {**pointer(260, "up", 1, 0.99), "right_click": True}),
    case("select_point_for_algebra_highlight", 0, ["A = (1, 1)"],
         pointer(0, "down", 1, 0.99), pointer(60, "up", 1, 0.99)),
    case("drag_release_outside_canvas", 0, ["A = (8, 1)"],
         pointer(0, "down", 8, 0.99), pointer(150, "move", 8.5, 1.19),
         event(200, "mouse_exit"), pointer(250, "move", 9.2, 1.39),
         pointer(310, "up", 9.2, 1.39)),
    case("circle_radius_dialog_cancel", 34, [],
         pointer(0, "down", 2, 0.99), pointer(60, "up", 2, 0.99),
         event(200, "key", key="Escape")),
    case("wheel_checkpoint_at_next_press", 0, [],
         event(0, "wheel", pos=[2, 0.99], deltaY=-100),
         pointer(200, "down", 4, 2.99), pointer(260, "up", 4, 2.99)),
    case("wheel_checkpoint_at_exit", 0, [],
         event(0, "wheel", pos=[2, 0.99], deltaY=-100),
         event(260, "mouse_exit")),
    case("zoom_tool_checkpoint_on_leave", 41, [],
         pointer(0, "down", 2, 0.99), pointer(60, "up", 2, 0.99),
         event(260, "select_tool", mode=0)),
    case("algebra_description_separators", 0,
         ["A = (1, 1)", "a = 3", "f: y = 1", "g(x) = x^2"],
         event(0, "algebra_descriptions")),
    case("pinch_sub_threshold_step", 0, [],
         event(0, "pinch_start", fingers=[[346, 373], [546, 373]]),
         event(120, "pinch_move", fingers=[[345, 373], [547, 373]]),
         event(160, "pinch_move", fingers=[[296, 373], [596, 373]]),
         event(220, "pinch_end")),
    case("two_fingers_scale_x_axis", 0, [],
         event(0, "touch_gesture_start", fingers=[[346, 374], [546, 374]]),
         event(120, "touch_gesture_move", fingers=[[296, 374], [596, 374]])),
    case("two_fingers_scale_circle", 0, ["A = (0, 1)", "B = (0, 3)", "c = Circle(A, B)"],
         event(0, "touch_gesture_start", fingers=[[346, 324], [546, 324]]),
         event(120, "touch_gesture_move", fingers=[[296, 324], [596, 324]])),
    case("two_fingers_move_line", 0, ["A = (-3, 2)", "B = (3, 2)", "f = Line(A, B)"],
         event(0, "touch_gesture_start", fingers=[[346, 274], [546, 274]]),
         event(120, "touch_gesture_move", fingers=[[346, 244], [546, 244]])),
]

area = next(c for c in cases if c["name"] == "area_tool_on_polygon")
cases += [
    case("area_polygon_occupied_anchor_label", area["tool_mode"],
         [*area["initial_script"], "Pointp = (0, 0)"], *area["events"]),
    case("area_polygon_inline_vertices", area["tool_mode"],
         ["p = Polygon((1,1),(5,1),(1,4))"], *area["events"]),
    case("area_polygon_mixed_vertices", area["tool_mode"],
         ["A = (1,1)", "p = Polygon(A,(5,1),(1,4))"], *area["events"]),
    dict(case("area_polygon_grows_after_placement", area["tool_mode"],
              ["n = 3", "p = Polygon(Sequence((k, k^2), k, 1, n))"],
              pointer(0, "down", 2, 4.51), pointer(60, "up", 2, 4.51),
              event(200, "command", input="SetValue(n, 4097)")),
         observe=["n", "Pointp", "Textp"]),
]

cases += [
    case("area_polygon_reopen_while_collapsed", area["tool_mode"], area["initial_script"],
         *area["events"],
         event(200, "command", input="SetCoords(C, 1, 1)"),
         event(210, "snapshot", name="collapsed"),
         event(300, "reload_view"),
         event(310, "snapshot", name="reopened"),
         event(400, "command", input="SetCoords(C, 1, 4)")),
    case("point_redefine_after_drag", 0, ["A = (1, 1)"],
         pointer(0, "down", 1, 0.99), pointer(150, "move", 3, 1.99),
         pointer(210, "up", 3, 1.99),
         pointer(900, "down", 3, 1.99), pointer(940, "up", 3, 1.99),
         {**pointer(1000, "down", 3, 1.99), "since_release_ms": 60},
         pointer(1040, "up", 3, 1.99), event(1100, "key", key="Enter")),
    case("outside_point_release_after_creation", 0, ["A = (8, 1)"],
         event(0, "select_tool", mode=1),
         pointer(200, "down", 2, 2.99), pointer(260, "up", 2, 2.99),
         event(350, "select_tool", mode=0),
         pointer(500, "down", 8, 0.99), pointer(650, "move", 8.5, 1.19),
         event(700, "mouse_exit"), pointer(750, "move", 9.2, 1.39),
         pointer(810, "up", 9.2, 1.39)),
    case("two_fingers_return_line_to_start", 0,
         ["A = (-3, 2)", "B = (3, 2)", "f = Line(A, B)"],
         event(0, "touch_gesture_start", fingers=[[346, 274], [546, 274]]),
         event(120, "touch_gesture_move", fingers=[[346, 244], [546, 244]]),
         event(160, "snapshot", name="displaced"),
         event(220, "touch_gesture_move", fingers=[[346, 274], [546, 274]])),
]


def rotation(name, script, path, center=(0, -0.01)):
    """Move Rotate: a click on the centre, then a drag along `path`."""
    events = [pointer(0, "down", *center), pointer(60, "up", *center),
              pointer(300, "down", *path[0])]
    for i, pos in enumerate(path[1:-1], 1):
        events.append(pointer(300 + 150 * i, "move", *pos))
    events.append(pointer(300 + 150 * len(path), "up", *path[-1]))
    return case(name, 39, script, *events)


# Move Rotate turns an object that is independent, unlocked and `Rotatable`
# by its own definition (`rotateElement`); an equation typed by the user is
# locked (`setEquationLabelAndVisualStyle`), a function is not `Rotatable`,
# and a press on a polygon turns its free vertices.
QUARTER = [[2, 0.99], [1.42, 1.41], [0, 2.01], [-1, 2.01]]
cases += [
    rotation("rotate_free_vector", ["A = (0, 0)", "u = (2, 1)"],
             [[1.6, 0.81], [0.8, 1.61], [-0.8, 1.61]]),
    rotation("rotate_locked_equation_line", ["A = (0, 0)", "f: y = 1"],
             [[2, 0.99], [0, 2.25], [-1, 2.01]]),
    rotation("rotate_unlocked_line", ["A = (0, 0)", "f: y = 1", "SetFixed(f, false)"],
             [[2, 0.99], [1.42, 1.83], [0, 2.25], [-1, 2.01]]),
    rotation("rotate_unlocked_explicit_line",
             ["A = (0, 0)", "g: y = 0.5x + 1", "SetFixed(g, false)"],
             [[2, 1.99], [0, 2.83], [-2, 2.01]]),
    rotation("rotate_unlocked_conic",
             ["A = (0, 0)", "c: x^2 / 4 + y^2 = 1", "SetFixed(c, false)"],
             [[2, 0.01], [1.42, 1.41], [0, 2.01], [-1, 2.01]]),
    rotation("rotate_unlocked_circle",
             ["A = (0, 0)", "k: (x - 3)^2 + y^2 = 1", "SetFixed(k, false)"],
             [[4, 0.01], [2.83, 2.83], [0, 4.01]]),
    rotation("rotate_unlocked_implicit",
             ["A = (0, 0)", "i: x^3 + y^3 = 8", "SetFixed(i, false)"], QUARTER),
    rotation("rotate_function_refused", ["A = (0, 0)", "f(x) = x^2 / 4 + 1", "SetFixed(f, false)"],
             [[2, 1.99], [0, 2.83], [-2, 2.01]]),
    rotation("rotate_pen_stroke_refused", ["A = (0, 0)", "s = PenStroke((1, 1), (3, 1))"],
             [[2, 0.99], [1, 2.01], [-1, 2.01]]),
    rotation("rotate_polygon_interior_turns_polygon",
             ["A = (0, 0)", "B = (1, 1)", "C = (3, 1)", "D = (2, 3)", "p = Polygon(B, C, D)"],
             [[2, 1.61], [1, 2.01], [-1, 2.01]]),
    rotation("rotate_polygon_edge_turns_side",
             ["A = (0, 0)", "B = (1, 1)", "C = (3, 1)", "D = (2, 3)", "p = Polygon(B, C, D)"],
             [[2, 0.99], [1.42, 1.83], [-1, 2.01]]),
]

# Presses and drags on the controls of a drawing, at places of the screen: the
# press switches to the Move tool, the secondary button and the tool of a
# control move it whatever its lock.
CONTROLS = {
    "slider": ("a", ["a = Slider(0, 5, 0.1)", "SetCoords(a, 100, 100)"], (160, 100)),
    "check_box": ("b", ["b = Checkbox()", "SetCoords(b, 100, 200)"], (105, 205)),
    "button": ("k", ['k = Button("Go")', "SetCoords(k, 100, 300)"], (105, 305)),
    "input_box": ("n", ["c = 1", "n = InputBox(c)", "ShowLabel(n, true)", "SetCoords(n, 200, 400)"],
                  (203, 410)),
}


def control(name, mode, objects, *gestures, lock=None):
    """Gestures are (x, y) for a click or (x, y, dx, dy) for a drag, with True at the end for the
    secondary button."""
    events, t = [], 0
    if lock:
        events.append({"t": 0, "type": "lock", "label": lock})
    for gesture in gestures:
        right = gesture[-1] is True
        x, y, *by = gesture[:-1] if right else gesture
        steps = [(x, y)] if not by else [(x + by[0] * i // 6, y + by[1] * i // 6) for i in range(7)]
        kinds = ["mouse_down"] + ["mouse_move"] * (len(steps) - 1) + ["mouse_up"]
        for kind, (px, py) in zip(kinds, steps + steps[-1:]):
            event = {"t": t, "type": kind,
                     "pos": [round((px - 446) / 50, 4), round((373.5 - py) / 50, 4)]}
            events.append(event | ({"right_click": True} if right else {}))
            t += 60
        t += 1000
    return {"name": f"control_{name}", "tool_mode": mode, "initial_script": objects,
            "controls": True, "events": events}


def press(name, mode, kind, right=False, **more):
    _, objects, at = CONTROLS[kind]
    return control(name, mode, objects, (*at, True) if right else at, **more)


def pull(name, mode, kind, right=False, **more):
    _, objects, at = CONTROLS[kind]
    return control(name, mode, objects, (*at, 30, -24, True) if right else (*at, 30, -24), **more)


FREE_BOX = {"lock": "b"}  # a new check box is locked
POLYGON = "q = Polygon((-8, 7), (0, 7), (0, -2), (-8, -2))"
cases += [
    press("click_locked_check_box", 0, "check_box"),
    press("right_click_locked_check_box", 0, "check_box", right=True),
    press("point_tool_on_slider", 1, "slider"),
    press("point_tool_on_check_box", 1, "check_box"),
    press("point_tool_on_button", 1, "button"),
    press("point_tool_on_input_box", 1, "input_box"),
    press("right_point_tool_on_slider", 1, "slider", right=True),
    press("slider_tool_on_slider", 25, "slider"),
    press("locus_tool_on_slider", 47, "slider"),
    press("pen_on_slider", 62, "slider"),
    press("move_view_on_check_box", 40, "check_box"),
    press("check_box_tool_on_check_box", 52, "check_box"),
    press("delete_tool_on_slider", 6, "slider"),
    press("delete_tool_on_check_box", 6, "check_box"),
    control("half_made_segment", 15, ["A = (6, 3)", *CONTROLS["slider"][1]],
            (746, 223.5), (160, 100), (546, 323.5)),
    control("point_tool_on_polygon_over_button", 1, [*CONTROLS["button"][1], POLYGON], (105, 305)),
    control("point_tool_on_polygon_over_slider", 1, [*CONTROLS["slider"][1], POLYGON], (160, 100)),
    control("point_tool_on_line_over_slider", 1,
            [*CONTROLS["slider"][1], "g = Line((-5.72, 5.47), (20, 20))"], (160, 100)),
    pull("right_drag_locked_slider", 0, "slider", right=True, lock="a"),
    pull("right_drag_locked_check_box", 0, "check_box", right=True),
    pull("right_drag_locked_button", 0, "button", right=True, lock="k"),
    pull("right_drag_locked_input_box", 0, "input_box", right=True, lock="n"),
    pull("drag_locked_slider", 0, "slider", lock="a"),
    pull("drag_locked_check_box", 0, "check_box"),
    pull("drag_free_check_box", 0, "check_box", **FREE_BOX),
    pull("drag_locked_button", 0, "button", lock="k"),
    pull("drag_locked_input_box", 0, "input_box", lock="n"),
    pull("drag_free_input_box", 0, "input_box"),
    pull("slider_tool_drags_locked_slider", 25, "slider", lock="a"),
    pull("check_box_tool_drags_locked_check_box", 52, "check_box"),
    pull("button_tool_drags_locked_button", 60, "button", lock="k"),
    pull("input_box_tool_drags_locked_input_box", 61, "input_box", lock="n"),
    pull("point_tool_drags_slider", 1, "slider"),
    control("slider_tool_on_check_box", 25, CONTROLS["check_box"][1], (105, 205, 30, -24)),
]

# Keys on the selected objects, what asks for saving, the lock row of the menu
# and a drag that leaves the drawing.


def step(kind, **fields):
    return {"type": kind, **fields}


def keys(names, **more):
    """A press of each key named in `names`; undo, redo and save stand for themselves."""
    return [step(name) if name in ("undo", "redo", "save") else step("canvas_key", key=name, **more)
            for name in names.split()]


def chosen(*labels):
    return step("select", labels=list(labels))


def drag(*places, exit_after=None):
    """A drag through these places of the plane; the pointer leaves after `exit_after` of them."""
    kinds = ["mouse_down"] + ["mouse_move"] * (len(places) - 1)
    out = [step(kind, pos=list(place)) for kind, place in zip(kinds, places)]
    if exit_after:
        out.insert(exit_after, step("mouse_exit"))
    return [*out, step("mouse_up", pos=list(places[-1]))]


def steps(name, mode, objects, *events, **more):
    flat = [e for item in events for e in (item if isinstance(item, list) else [item])]
    return {"name": name, "tool_mode": mode, "initial_script": objects, "controls": True, **more,
            "events": [{"t": 300 * i, **e} for i, e in enumerate(flat)]}


PICTURES = {"document": "golden/ggb/saved/saved-images-001.ggb"}
DROP_DOWN = ('<expression label="L" exp="{4, 5, 6}"/><element type="list" label="L"><show object="true" '
             'label="true"/><comboBox val="true"/><absoluteScreenLocation x="100" y="200"/></element>')
TWO_POINTS = ["A = (1, 1)", "B = (3, 2)"]
INPUT_BOX = ["c = 1", "n = InputBox(c)", "SetCoords(n, 200, 400)"]

cases += [
    steps("keys_arrows_on_point", 0, ["A = (1, 2)"], chosen("A"), keys("RIGHT UP undo redo")),
    steps("keys_arrow_after_a_step", 0, ["A = (1, 2)"], step("command", input="B = (3, 3)"), step("save"),
          chosen("A"), keys("RIGHT RIGHT undo redo")),
    steps("keys_arrow_before_a_step", 0, ["A = (1, 2)"], chosen("A"), keys("RIGHT"),
          step("command", input="B = (3, 3)"), keys("undo redo")),
    steps("keys_on_slider", 0, ["a = Slider(0, 5, 0.1)", "SetValue(a, 2)"], chosen("a"),
          keys("PLUS HOME UP END undo")),
    steps("keys_plus_on_path", 0, ["g = Line((0, 0), (1, 0))", "A = Point(g)"], chosen("A"), keys("PLUS")),
    steps("keys_space_on_check_box", 0, ["b = Checkbox()"], chosen("b"), keys("SPACE SPACE SPACE undo")),
    steps("keys_space_on_boolean", 0, ["b = true"], step("algebra_visibility", visible=True), chosen("b"),
          keys("SPACE undo")),
    steps("keys_space_after_undo", 0, ["b = Checkbox()"], step("command", input="B = (3, 3)"), keys("undo save"),
          chosen("b"), keys("SPACE redo")),
    steps("keys_arrow_on_check_box", 0, ["b = Checkbox()"], step("lock", label="b"), step("save"), chosen("b"),
          keys("RIGHT undo")),
    steps("keys_space_on_slider", 0, ["a = Slider(0, 5, 0.1)"], chosen("a"), keys("SPACE undo")),
    steps("keys_on_input_box", 0, INPUT_BOX, chosen("n"), keys("SPACE ENTER")),
    steps("keys_on_drop_down", 0, [], step("element", xml=DROP_DOWN), step("save"), chosen("L"),
          [e for i, key in enumerate("DOWN DOWN DOWN DOWN ENTER SPACE UP SPACE RIGHT LEFT RIGHT ENTER".split())
           for e in (step("canvas_key", key=key), step("state", name=f"{i:02} {key}"))]),
    steps("keys_enter_on_closed_drop_down", 0, [], step("element", xml=DROP_DOWN), step("save"), chosen("L"),
          keys("ENTER SPACE ENTER")),
    steps("keys_arrow_on_new_text", 0, ['t = "hello"'], chosen("t"), keys("RIGHT")),
    steps("keys_arrow_on_dependent_text", 0, ["a = 3", 't = "hello" + a'], chosen("t"), keys("RIGHT")),
    steps("keys_arrow_on_picture_in_background", 0, [], chosen("backImage"), keys("RIGHT"), **PICTURES),
    steps("keys_arrow_on_picture_on_the_screen", 0, [], chosen("fixedImage"), keys("RIGHT"), **PICTURES),
    steps("saved_short_drag", 0, ["A = (1, 1)"], drag((1, 1), (1.04, 1.02), (1.08, 1.04))),
    steps("saved_drag", 0, ["A = (1, 1)"], drag((1, 1), (1.4, 1), (2, 1.4))),
    steps("saved_turn", 39, ["O = (0, 0)", "A = (2, 0)"], drag((0, 0)), drag((2, 0), (2, 1), (1, 2))),
    steps("saved_point_click_with_movement", 1, [], drag((1, 1), (1.04, 1.02))),
    steps("saved_point_click", 1, [], drag((1, 1))),
    steps("saved_click_on_point", 0, ["A = (1, 1)"], drag((1, 1))),
    steps("lock_picture", 0, [], step("lock", label="worldImage"), keys("undo redo"), **PICTURES),
    steps("lock_input_box", 0, INPUT_BOX, step("lock", label="n"), keys("undo redo")),
    steps("lock_button", 0, CONTROLS["button"][1], step("lock", label="k"), keys("undo redo")),
    steps("lock_slider", 0, CONTROLS["slider"][1], step("lock", label="a"), keys("undo redo")),
    # not with redo: the document it reads again keeps no free check box
    steps("lock_check_box", 0, CONTROLS["check_box"][1], step("lock", label="b"), keys("undo"),
          step("lock", label="b")),
    steps("lock_text", 0, ['t = "hello"'], step("lock", label="t"), keys("undo redo")),
    steps("leave_one_in_one_out", 0, ["B = (8, 1)"], drag((8, 1), (8.5, 1.4), (9.2, 2), exit_after=2)),
    steps("leave_one_in_two_out", 0, ["B = (8, 1)"], drag((8, 1), (8.5, 1.4), (9.2, 2), (9.4, 2), exit_after=2)),
    steps("leave_two_in_one_out", 0, ["B = (8, 1)"], drag((8, 1), (8.5, 1.4), (8.6, 1.4), (9.2, 2), exit_after=3)),
    steps("leave_and_return", 0, ["B = (8, 1)"], drag((8, 1), (8.5, 1.4), (9.2, 2), (8, 2), exit_after=2)),
    steps("leave_at_once", 0, ["B = (8, 1)"], drag((8, 1), (9.2, 2), exit_after=1)),
    steps("leave_with_the_view", 0, ["C = (-5, 3)"], drag((8, 1), (8.4, 1.4), (9.2, 2), (9.4, 2), exit_after=2)),
    steps("focus_with_the_point_tool", 1, INPUT_BOX, step("command", input="SelectObjects(n)")),
]

# The drag of a vector with the Move tool: by its start point, which the press
# gives it when it has none, or by itself. A step of such a drag holds the look
# of the vector, so the history keeps every state, as in the desktop.
U = ["u = (4, 0)"]
BY_START = [(0.5, 0.01), (0.8, 0.51), (1.2, 1.21), (1.5, 1.51)]
BY_HEAD = [(3.5, 0.01), (3.3, 0.51), (3.2, 1.21), (2.5, 1.51)]
HALVES = {"start": BY_START, "head": BY_HEAD}
BACK = ["undo", "redo"]
TYPED = ["T = (7, 5)", "undo", "undo", "redo", "redo"]


def vector(name, objects, *events, mode=0):
    """Observes the objects after every event; a line that is no key is typed."""
    flat = []
    for item in events:
        for e in item if isinstance(item, list) else [item]:
            if isinstance(e, str):
                e = step(e) if e in ("undo", "redo") else step("command", input=e)
            flat += [e, step("state", name=f"{len(flat) // 2:02} {e['type']}")]
    return steps(f"vector_{name}", mode, objects, *flat)


ON_IT = ('<command name="Point"><input a0="u"/><output a0="P"/></command><element type="point" label="P">'
         '<show object="true" label="true"/><coords x="3" y="1" z="1"/></element>')


def from_file(start, x=1, y=1, more=""):
    """`u` with a start point, and the point `A`, as a file has them."""
    return [step("element", xml=(
        f'<element type="point" label="A"><show object="true" label="true"/><coords x="{x}" y="{y}" z="1"/></element>'
        '<expression label="u" exp="(4, 0)" type="vector"/><element type="vector" label="u">'
        f'<show object="true" label="false"/><coords x="4" y="0" z="0"/>{start}</element>{more}')), step("save")]


def right(events):
    return [e | {"right_click": True} for e in events]


def beside(places, x, y):
    return [(px + x, py + y) for px, py in places]


ABSOLUTE = from_file('<startPoint x="1" y="1" z="1"/>')
NAMED = from_file('<startPoint exp="A"/>')
UP_RIGHT = [(1.5, 1.01), (1.8, 1.51), (2.1, 2.01), (2.1, 2.51)]
COUNT = step("set_script", label="u", script="SetValue(n, n + 1)")
for half, places in HALVES.items():
    cases += [
        vector(f"{half}_drag", U, drag(*places), BACK, TYPED),
        vector(f"{half}_one_move", U, drag(places[0], places[-1]), BACK, TYPED),
        vector(f"{half}_two_moves", U, drag(places[0], places[2], places[-1]), BACK),
        vector(f"{half}_click", U, drag(places[0]), TYPED),
        vector(f"{half}_short", U, drag(places[0], beside(places, 0.06, 0.04)[0], beside(places, 0.12, 0.08)[0]),
               TYPED),
        vector(f"{half}_escape", U, drag(*places)[:3], keys("ESCAPE"), drag(*places, places[-1])[3:], BACK, TYPED),
        vector(f"{half}_leaves_view", U, drag(places[0], (6, 1.01), (9.2, 2), (9.4, 2.5)), BACK),
        vector(f"{half}_right", U, right(drag(*places)), BACK, TYPED),
        vector(f"{half}_right_one_move", U, right(drag(places[0], places[-1])), BACK),
        vector(f"{half}_right_click", U, right(drag(places[0]))),
        vector(f"{half}_right_point_tool", U, right(drag(*places)), BACK, mode=1),
        vector(f"{half}_locked", [*U, "SetFixed(u, true, true)"], drag(*places)),
        vector(f"{half}_script", ["n = 0", *U], COUNT, drag(*places), BACK, TYPED),
        vector(f"{half}_drag_end_script", ["n = 0", *U], COUNT | {"on": "DRAG_END"}, drag(*places), BACK),
        vector(f"{half}_readers", ["A = (1, 1)", *U, "B = A + u"], drag(*places), BACK, TYPED),
        vector(f"{half}_sum", ["v = (1, 0) + (3, 0)"], drag(*places), BACK, TYPED),
        vector(f"{half}_polar", ["v = (4; 0)"], drag(*places), BACK),
        vector(f"{half}_expression", ["u = (2, 0)", "v = 2u"], drag(*places)[:-1]),
        vector(f"{half}_of_point", ["A = (4, 0)", "v = Vector(A)"], drag(*places), BACK, TYPED),
        vector(f"{half}_of_locked_point", ["A = (4, 0)", "SetFixed(A, true, true)", "v = Vector(A)"], drag(*places)),
        vector(f"{half}_between", ["A = (0, 0)", "B = (4, 0)", "v = Vector(A, B)"], drag(*places), BACK),
        vector(f"{half}_between_script", ["n = 0", "A = (0, 0)", "B = (4, 0)", "u = Vector(A, B)"], COUNT,
               drag(*places), BACK),
        vector(f"{half}_dependent_end", ["A = (0, 0)", "B = (4, 0)", "C = B + (0, 0)", "v = Vector(A, C)"],
               drag(*places), BACK),
        vector(f"{half}_selected_with_point", ["A = (-2, 1)", *U], chosen("A", "u"), drag(*places), BACK, TYPED),
        vector(f"{half}_selected_with_locked_point", ["A = (-2, 1)", "SetFixed(A, true, true)", *U],
               chosen("A", "u"), drag(*places)),
        vector(f"{half}_selected_script", ["n = 0", "A = (-2, 1)", *U], COUNT, chosen("A", "u"), drag(*places),
               BACK),
    ]
cases += [
    vector("start_click_twice", U, drag((0.5, 0.01)), drag((1, 0.51)), drag((0.6, 0.01)), drag((3.5, 0.01))),
    vector("start_click_then_view", U, drag((0.5, 0.01)), drag((-3, -2.99), (-2.5, -2.49), (-2, -1.99)),
           drag((2.5, 1.51))),
    vector("start_far_from_press", ["u = (3, -3)"], drag((1.4, -1.41), (1.6, -1.01), (2.4, 0.51), (2.6, 1.51)), BACK),
    vector("start_captured", U, drag((0.88, 0.05), (1, 0.91), (1.1, 1.91), (2.05, 2.03)), BACK),
    vector("head_captured", U, drag((3.88, 0.05), (4, 0.91), (4.1, 1.91), (3.05, 2.03)), BACK),
    vector("middle", U, drag((2, 0.01), (2.2, 0.51), (2.4, 1.31), (2.6, 1.51)), BACK),
    vector("near_middle", U, drag((1.94, 0.01), (2.2, 0.51), (2.4, 1.31), (2.6, 1.51)), BACK),
    vector("before_middle", U, drag((1.82, 0.01), (2.2, 0.51), (2.4, 1.31), (2.6, 1.51)), BACK),
    vector("start_then_head", U, drag(*BY_START), drag((5, 1.51), (5.1, 1.81), (5.3, 2.41), (4.9, 2.71)), BACK,
           ["undo", "undo", "redo", "redo"], TYPED),
    vector("head_then_click", U, drag((3.5, 0.01), (3.9, 0.31), (4.5, 0.51), (5, 0.01)), drag((0.7, 0.01)), BACK,
           TYPED),
    vector("zero", ["u = (0, 0)"], drag((0, 0.01), (1, 1.01), (1.5, 1.51)), BACK),
    vector("same_place", ["v = (1, 0) + (3, 0)"], drag((3.98, 0.01), (4.02, 0.01), (4.02, 0.03), (3.97, 0.01))),
    vector("start_twice", U, drag(*BY_START), drag((2, 1.51), (2.3, 2.01), (2.6, 2.41)), BACK),
    vector("absolute_start", [], ABSOLUTE, drag(*UP_RIGHT), BACK, TYPED),
    vector("absolute_head", [], ABSOLUTE, drag(*beside(UP_RIGHT, 3, 0)), BACK, TYPED),
    vector("homogeneous_start", [], from_file('<startPoint x="2" y="2" z="2"/>'), drag(*UP_RIGHT), BACK),
    vector("infinite_start", [], from_file('<startPoint x="1" y="0" z="0"/>'),
           drag((0.5, 0.01), (0.8, 1.51), (1.1, 2.01), (1.1, 2.51)), BACK, TYPED),
    vector("infinite_head", [], from_file('<startPoint x="1" y="0" z="0"/>'),
           drag((3.5, 0.01), (3.8, 1.51), (4.1, 2.01), (4.1, 2.51)), BACK, TYPED),
    vector("constant_start", [], from_file('<startPoint exp="(1, 1)"/>'), drag(*UP_RIGHT), BACK),
    vector("named_start", [], NAMED, drag(*UP_RIGHT), BACK, drag((1, 1.01), (0.5, 0.51), (0.3, 0.51)), BACK),
    vector("named_head", [], NAMED, drag(*beside(UP_RIGHT, 3, 0)), BACK),
    vector("dependent_start", [], from_file('<startPoint exp="A + (0, 1)"/>'), drag(*beside(UP_RIGHT, 0, 1)), BACK),
    vector("deleted_start", [], NAMED, "Delete(A)", drag((0.5, 0.01), (1, 1.01), (1.5, 1.51), (1.5, 1.71)), BACK),
    vector("two_vectors", [*U, "v = (0, 4)"], chosen("u", "v"), drag(*BY_START), BACK),
    vector("selected_with_start", [], from_file('<startPoint x="1" y="1" z="1"/>', -2, 1), chosen("A", "u"),
           drag(*UP_RIGHT), BACK),
    vector("selected_with_pair", ["A = (0, -1)", "B = (4, -1)", "w = Vector(A, B)", *U], chosen("u", "w"),
           drag(*BY_HEAD), BACK),
    vector("selected_of_point", ["Q = (-2, 1)", "A = (4, 0)", "v = Vector(A)"], chosen("Q", "v"), drag(*BY_HEAD),
           BACK),
    vector("selected_dependent_end", ["Q = (-2, 1)", "A = (0, 0)", "B = (4, 0)", "C = B + (0, 0)", "v = Vector(A, C)"],
           chosen("Q", "v"), drag(*BY_HEAD), BACK),
    vector("selected_point_dragged", ["A = (-2, 1)", *U], chosen("u", "A"),
           drag((-2, 1.01), (-1.5, 1.51), (-1.2, 2.01), (-1, 2.51)), BACK),
    vector("keys", ["A = (-2, 1)", *U], chosen("u"), keys("RIGHT UP"), chosen("A", "u"), keys("RIGHT"),
           chosen("u", "A"), keys("UP"), BACK, TYPED),
    vector("keys_absolute", [], ABSOLUTE, chosen("u"), keys("RIGHT UP"), "undo", TYPED),
    vector("keys_of_point", ["A = (4, 0)", "v = Vector(A)"], chosen("v"), keys("RIGHT UP")),
    vector("keys_dependent_end", ["A = (0, 0)", "B = (4, 0)", "C = B + (0, 0)", "v = Vector(A, C)"], chosen("v"),
           keys("RIGHT UP")),
    vector("keys_expression", [*U, "v = 2u"], chosen("v"), keys("RIGHT"), chosen("u", "v"), keys("RIGHT")),
    vector("point_on_it", [*U, "P = Point(u, 0.75)"], drag(*BY_START), BACK, TYPED),
    vector("point_on_it_click", [*U, "P = Point(u, 0.75)"], drag((0.5, 0.01)), TYPED, "SetValue(u, (3, 1))"),
    vector("point_on_it_saved", [], from_file('<startPoint x="1" y="1" z="1"/>', more=ON_IT), drag(*UP_RIGHT), BACK,
           drag((4.1, 2.51), (3.1, 2.71), (2.4, 2.61)), BACK, "SetValue(u, (3, 1))", BACK),
    vector("point_on_it_dragged", [], from_file('<startPoint x="1" y="1" z="1"/>', more=ON_IT), drag(*UP_RIGHT),
           drag((4.1, 2.51), (3.1, 2.71), (2.4, 2.61)), BACK),
    vector("point_on_it_undone", [], from_file('<startPoint x="1" y="1" z="1"/>', more=ON_IT), drag(*UP_RIGHT), "undo",
           TYPED),
    vector("point_on_it_after_click", [*U, "P = Point(u)", "SetValue(P, (3, 0))"], drag((0.5, 0.01)),
           drag((3, 0.01), (2.5, 0.51), (2.2, 0.81), (2, 0.81)), BACK, TYPED),
    vector("escape_point", ["A = (1, 1)"], drag((1, 1.01), (1.3, 1.51), (1.6, 2.01))[:3], keys("ESCAPE"),
           drag((1, 1.01), (2.5, 2.51), (2.5, 2.51))[1:], BACK),
    steps("escape_with_the_point_tool", 1, [], drag((1, 1.01), (1.5, 1.51), (2, 2.01))[:3], keys("ESCAPE"),
          drag((1, 1.01), (3, 2.51), (3, 2.51))[1:]),
    vector("escape_line", ["A = (1, 1)", "B = (3, 2)", "f = Line(A, B)"], drag((2, 1.51), (2.3, 2.01), (2.6, 2.31))[:3],
           keys("ESCAPE"), drag((2, 1.51), (2.6, 2.61), (2.6, 2.61))[1:], BACK),
]

# What a script in the drag makes of the look, the modifier that selects
# several objects, a key before the first move, typed points and new
# definitions.
RESTYLE = step("set_script", label="u", script="\n".join((
    'SetColor(u, "Red")', "SetLineThickness(u, 9)", "SetLineStyle(u, 2)", "SetLayer(u, 3)", "ShowLabel(u, true)",
    "SetLabelMode(u, 1)")))
ADD = step("set_script", label="u", script="\n".join((
    'SetCaption(u, "w")', "SetFixed(u, true)", "SetTooltipMode(u, 3)", "SetTrace(u, true)")))
HIDE = step("set_script", label="u", script="SetVisibleInView(u, 1, false)")
KEPT = step("set_script", label="u", script="\n".join((
    "SetConditionToShowObject(u, true)", "SetDynamicColor(u, 1, 0, 0)", "SetDecoration(u, 1)")))
PAIR = ["A = (1, 1)", "B = (3, 2)"]


def held(events, **more):
    return [e | more if e["type"].startswith("mouse_") else e for e in events]


def dressed(name, objects, *events):
    return vector(name, objects, *events) | {"look": True}


for half, places in HALVES.items():
    cases += [
        dressed(f"{half}_restyled", U, RESTYLE, drag(*places), BACK, TYPED),
        dressed(f"{half}_additions", U, ADD, drag(*places), BACK),
        dressed(f"{half}_caption", U, 'SetCaption(u, "w")', step("set_script", label="u", script='SetCaption(u, "z")'),
                drag(*places), BACK),
        dressed(f"{half}_hidden", U, HIDE, drag(*places), BACK),
        dressed(f"{half}_kept", U, KEPT, drag(*places), BACK),
        vector(f"{half}_control", U, held(drag(*places), control=True), TYPED),
        vector(f"{half}_control_click", U, held(drag(places[0]), control=True), "SetValue(u, (3, 1))"),
        vector(f"{half}_escape_at_press", U, drag(*places)[:1], keys("ESCAPE"), drag(*places)[1:], BACK),
        vector(f"{half}_typed_point", ["v = Vector((4, 0))"], drag(*places), BACK, TYPED),
        vector(f"{half}_typed_point_script", ["n = 0", "u = Vector((4, 0))"], COUNT, drag(*places), BACK),
        vector(f"{half}_typed_points", ["v = Vector((0, 0), (4, 0))"], drag(*places), BACK, TYPED),
        vector(f"{half}_typed_start", ["B = (4, 0)", "C = B + (0, 0)", "v = Vector((0, 0), C)"], drag(*places), BACK),
        vector(f"{half}_typed_point_selected", ["A = (-2, 1)", "v = Vector((4, 0))"], chosen("A", "v"), drag(*places),
               BACK),
    ]


def shown_element(kind, label, coords, more=""):
    values = "".join(f' {name}="{value}"' for name, value in zip("xyz", coords))
    return (f'<element type="{kind}" label="{label}"><show object="true" label="true"/>'
            f"<coords{values}/>{more}</element>")


def made(name, inputs, output, element):
    given = "".join(f' a{n}="{source}"' for n, source in enumerate(inputs))
    return f'<command name="{name}"><input{given}/><output a0="{output}"/></command>{element}'


def document(*parts):
    return [step("element", xml="".join(parts)), step("save")]


ONE = '<element type="numeric" label="a"><value val="1"/><show object="false" label="false"/></element>'
A, B, C = (shown_element("point", label, at) for label, at in (("A", (1, 1, 1)), ("B", (3, 2, 1)), ("C", (-1, 2, 1))))
FREE = '<expression label="u" exp="(4, 0)" type="vector"/>'


def on(path, x, y):
    return made("Point", [path], "P", shown_element("point", "P", (x, y, 1)))


def from_named(source):
    return FREE + shown_element("vector", "u", (4, 0, 0), f'<startPoint exp="{source}"/>')


BETWEEN = [(2, 1.51), (2.3, 2.01), (2.4, 2.21), (2.4, 2.51)]
cases += [
    vector("point_escape_at_press", ["A = (1, 1)"], drag((1, 1.01))[:1], keys("ESCAPE"),
           drag((1, 1.01), (1.5, 1.51), (2.5, 2.51))[1:], BACK),
    vector("empty_escape_at_press", ["A = (1, 1)"], chosen("A"), drag((-3, -2.99))[:1], keys("ESCAPE"),
           drag((-3, -2.99), (-2.5, -2.49), (-2, -1.99))[1:]),
    vector("point_control", ["A = (1, 1)", "B = (-2, 2)"], chosen("B"),
           held(drag((1, 1.01), (1.5, 1.51), (2.5, 2.51)), control=True), held(drag((1, 1.01)), control=True),
           held(drag((-2, 2.01)), control=True), held(drag((-3, -2.99)), control=True)),
    # a new definition is a new vector, a typed value is not
    vector("redefined_after_click", [*PAIR, *U], drag((0.5, 0.01)), "u = Vector(A, B)", BACK),
    vector("redefined_after_drag", [*PAIR, *U], drag(*BY_START), "u = Vector(A, B)", BACK, "SetValue(A, (0, 1))"),
    vector("redefined_read", [*PAIR, *U, "D = A + u"], drag(*BY_START), "u = Vector(A, B)", BACK),
    vector("redefined_point_on_it", [*PAIR, *U, "P = Point(u, 0.75)"], drag(*BY_START), "u = Vector(A, B)", BACK),
    vector("typed_after_click", U, drag((0.5, 0.01)), "u = (2, 2)", BACK),
    vector("typed_after_click_read", ["A = (1, 1)", *U, "D = A + u"], drag((0.5, 0.01)), "u = (2, 2)", BACK),
    vector("typed_sum_after_drag", U, drag(*BY_START), "u = (1, 0) + (1, 2)", BACK),
    vector("typed_reader_after_drag", ["w = (1, 1)", *U], drag(*BY_START), "u = 2w", BACK),
    vector("freed", [], document(A, B, made("Vector", "AB", "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint exp="A"/>'))), "u = (2, 2)", BACK),
    vector("freed_read", [], document(A, B, made("Vector", "AB", "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint exp="A"/>'))), "D = A + u", "u = (2, 2)", BACK),
    vector("the_same_again", [], document(A, B, C, made("Vector", "AB", "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint exp="C"/>'))), "u = Vector(A, B)", "D = A + u", "u = Vector(A, B)", BACK),
    vector("named_typed", [], document(A, from_named("A")), "u = (2, 2)", "u = 2(1, 1)", BACK),
    # the start point of a vector that a command makes
    vector("between_typed_points", [], document(ONE, made("Vector", ["(a, 1)", "(3, 2)"], "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint x="1" y="1" z="1"/>')), on("u", 2, 1.5)),
        "SetValue(a, 2)", "SetValue(P, (3, 2))", BACK),
    vector("between_constant_points", [], document(made("Vector", ["(1, 1)", "(3, 2)"], "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint x="1" y="1" z="1"/>')), on("u", 2, 1.5)), drag(*BETWEEN), BACK),
    vector("between_other_start", [], document(A, B, made("Vector", "AB", "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint x="-1" y="2" z="1"/>')), on("u", 0, 2.5)),
        "SetValue(P, (1, 3))", "SetValue(B, (4, 2))", BACK),
    vector("between_named_start", [], document(A, B, C, made("Vector", "AB", "u", shown_element(
        "vector", "u", (2, 1, 0), '<startPoint exp="C"/>')), on("u", 0, 2.5)),
        "SetValue(C, (-1, 0))", "SetValue(B, (4, 2))", "SetValue(P, (0, 0))", BACK),
    vector("translated_to_typed_point", [], document(ONE, FREE + shown_element("vector", "u", (4, 0, 0)),
        made("Translate", ["u", "(1, 1)"], "w", shown_element("vector", "w", (4, 0, 0),
            '<startPoint x="1" y="1" z="1"/>')), on("w", 3, 1)), "SetValue(u, (3, 1))", BACK),
    vector("translated_other_start", [], document(FREE + shown_element("vector", "u", (4, 0, 0)),
        made("Translate", ["u", "(1, 1)"], "w", shown_element("vector", "w", (4, 0, 0),
            '<startPoint x="-1" y="2" z="1"/>')), on("w", 1, 2)), "SetValue(u, (3, 1))", BACK),
    vector("translated_to_expression", [], document(ONE, FREE + shown_element("vector", "u", (4, 0, 0)),
        made("Translate", ["u", "(a, 1)"], "w", shown_element("vector", "w", (4, 0, 0),
            '<startPoint exp="(a, 1)"/>')), on("w", 3, 1)), "SetValue(a, 2)", "SetValue(u, (3, 1))", BACK),
    # a point on a vector that starts at a point of the construction
    vector("point_on_named", [], document(A, from_named("A"), on("u", 3, 1)), "SetValue(A, (0, 2))",
           "SetValue(P, (3, 3))", "SetValue(u, (3, 1))", BACK),
    vector("point_on_named_head", [], document(A, from_named("A"), on("u", 3, 1)),
           drag((4.5, 1.01), (4.6, 1.51), (4.7, 2.01), (4.7, 2.51)), BACK),
    vector("point_on_named_point_dragged", [], document(A, from_named("A"), on("u", 3, 1)),
           drag((1, 1.01), (0.7, 1.51), (0.5, 2.01), (0.5, 2.51)), BACK),
    vector("point_on_named_dragged", [], document(A, from_named("A"), on("u", 3, 1)),
           drag((3, 1.01), (2.7, 1.51), (2.5, 2.01), (2.5, 2.51)), BACK),
    vector("point_on_named_read", [], document(A, from_named("A"), on("u", 3, 1)), "D = P + (0, 1)",
           "SetValue(A, (0, 2))", "D = A + u", "SetValue(A, (1, 0))", BACK),
    vector("point_on_named_later", [], document(from_named("A"), on("u", 3, 1), A), "SetValue(A, (0, 2))",
           "SetValue(P, (3, 3))", BACK),
    vector("point_on_named_deleted", [], document(A, from_named("A"), on("u", 3, 1)), "Delete(A)", BACK),
    vector("point_on_named_undefined", [], document(A, from_named("A"), on("u", 3, 1)), "SetValue(A, (?, ?))",
           "SetValue(A, (0, 2))", BACK),
    vector("point_on_expression", [], document(A, from_named("A + (0, 1)"), on("u", 3, 2)), "SetValue(A, (0, 2))",
           "SetValue(P, (3, 4))", drag((3.5, 3.01), (3.6, 3.51), (3.7, 4.01), (3.7, 4.51)), BACK),
    # the starting point in the properties window
    vector("start_point_named", ["A = (1, 1)", *U, "P = Point(u, 0.75)"], step("start_point", label="u", input="A"),
           "SetValue(A, (0, 2))", BACK),
    vector("start_point_typed", ["A = (1, 1)", *U, "P = Point(u)", "SetValue(P, (3, 0))"],
           step("start_point", label="u", input="(1, 1)"), "SetValue(P, (2, 2))", "SetValue(u, (3, 1))", BACK),
    # the undo reads a start point at the same place again
    vector("point_on_it_head_undone", [], from_file('<startPoint x="1" y="1" z="1"/>', more=ON_IT),
           drag(*beside(UP_RIGHT, 3, 0)), "undo", "SetValue(P, (4, 2))", "SetValue(u, (3, 1))"),
    vector("point_on_named_head_undone", [], document(A, from_named("A"), on("u", 3, 1)),
           drag(*beside(UP_RIGHT, 3, 0)), "undo", "SetValue(P, (4, 2))", "SetValue(u, (3, 1))"),
    vector("point_on_dependent", [], document(A, B, made("Midpoint", "AB", "M", shown_element("point", "M", (2, 1.5, 1))),
        from_named("M"), on("u", 4, 1.5)), "SetValue(A, (0, 2))", BACK),
]

# Controls that may not be selected, the drop-down list under other tools and
# keys, scripts of a button at the press, a text over other objects.
PLACED = DROP_DOWN.replace("<absoluteScreenLocation", '<labelOffset x="100" y="200"/><absoluteScreenLocation')
UNSELECTABLE = PLACED.replace("<comboBox", '<selectionAllowed val="false"/><comboBox')
ON_LIST = (-6.22, 3.2)


def on_list(name, mode, xml, right=False):
    click = [e | ({"right_click": True} if right else {}) for e in drag(ON_LIST)]
    return steps(f"drop_down_{name}", mode, [], step("element", xml=xml), step("save"), click)


def text(name, *objects, at="(1, 1)", start=(1.04, 1.04), events=6):
    # a release over a text that stayed opens the dialog of the text: not recorded
    x, y = start
    return steps(f"text_tool_{name}", 17, ['t = "hello"', f"SetCoords(t, {at[1:-1]})", *objects],
                 drag(start, *((x + 0.2 * i, y + 0.1 * i) for i in range(1, 6)))[:events])


cases += [
    steps("unselectable_input_box", 1, [*CONTROLS["input_box"][1], "SetFixed(n, true, false)"],
          drag((-4.86, -0.73))),
    *(on_list(name, mode, PLACED) for name, mode in
      [("move_tool", 0), ("point_tool", 1), ("segment_tool", 15), ("delete_tool", 6)]),
    on_list("right_point_tool", 1, PLACED, right=True),
    on_list("unselectable", 0, UNSELECTABLE),
    on_list("unselectable_point_tool", 1, UNSELECTABLE),
    steps("keys_right_on_drop_down", 0, [], step("element", xml=DROP_DOWN), step("save"), chosen("L"),
          [e for i, key in enumerate("RIGHT ENTER RIGHT RIGHT ENTER LEFT ENTER DOWN ESCAPE".split())
           for e in (step("canvas_key", key=key), step("state", name=f"{i:02} {key}"))]),
    text("alone", events=7),
    text("on_axis", at="(1, 0)", start=(1.04, 0.04)),
    text("over_polygon", "q = Polygon((0, 0), (5, 0), (5, 5), (0, 5))"),
    steps("script_move_tool", 0, ["a = 0", *CONTROLS["button"][1]],
          step("set_script", label="k", script="SetValue(a, a + 1)", on="CLICK"), drag((-6.82, 1.37))),
    steps("lock_two_check_boxes", 0, ["b = Checkbox()", "c = Checkbox()"], step("lock", label="c"),
          step("lock", label="b", also="c"), step("state", name="both"), step("lock", label="b"),
          step("command", input="A = (1, 1)")),
]

# A click script runs at the press, before the active tool handles
# the button. Observe that intermediate state as well as the release.
for name, mode, action, right, movement in [
        ("move", 0, "SetValue(a, a + 1)", False, []),
        ("button", 60, "SetValue(a, a + 1)", False, []),
        ("delete", 6, "SetValue(a, a + 1)", False, []),
        ("point", 1, "SetValue(a, a + 1)", False, []),
        ("slider", 25, "SetValue(a, a + 1)", False, []),
        ("right", 0, "SetValue(a, a + 1)", True, []),
        ("drag", 60, "SetValue(a, a + 1)", False, [(-6.5, 1.17), (-6.22, 0.97)]),
        ("drag_long", 60, "SetValue(a, a + 1)", False, [(-6.7, 1.2), (-6.4, 1.1), (-5, 1), (-4, 1), (-3, 1)]),
        ("drag_move", 0, "SetValue(a, a + 1)", False, [(-6.5, 1.17), (-6.22, 0.97)]),
        ("drag_right", 0, "SetValue(a, a + 1)", True, [(-6.5, 1.17), (-6.22, 0.97)]),
        ("first_motion", 60, "SetValue(a, a + 1)", False, [(-6.3, 1.07)]),
        ("back", 60, "SetValue(a, a + 1)", False, [(-6.3, 1.07), (-6.82, 1.37), (-6, 1)]),
        ("three", 60, "SetValue(a, a + 1)", False, [(-6.3, 1.07), (-6, 1), (-5, 1)]),
        ("drag_same", 60, "SetValue(a, 0)", False, [(-6.5, 1.17), (-6.22, 0.97)]),
        ("remove", 0, "SetValue(a, a + 1)\nDelete(k)", False, []),
        ("rename", 60, 'SetValue(a, a + 1)\nRename(k, "u")', False, []),
]:
    presses = drag((-6.82, 1.37), *movement)
    if right:
        presses = [e | {"right_click": True} for e in presses]
    cases.append(steps(f"press_script_{name}", mode, ["a = 0", *CONTROLS["button"][1]],
                       step("set_script", label="k", script=action, on="CLICK"),
                       presses[0], step("state", name="pressed"), presses[1:]))

# A drag of a circle by its curve moves both of its points in one update. `g`
# gets its name after `g_{1}`, so it is the second tangent.
def tangents(name, radius, point, *events):
    script = ["O = (0, 0)", f"A = ({radius}, 0)", "c = Circle(O, A)", f"P = {point}", "g = Tangent(P, c)"]
    return case(name, 0, script, *events)


cases += [
    tangents("tangents_circle_of_points_dragged", 0.5, "(0.4, 0)",
             pointer(0, "down", 0, 0.51), pointer(200, "move", 1, 0.51), pointer(260, "move", 2, 0.51),
             pointer(300, "up", 2, 0.51)),
    tangents("tangents_circle_dragged_with_the_order_open", 1, "(0.5, 0.01)",
             pointer(0, "down", 0.5, 0.01), pointer(100, "move", 0, 3.01), pointer(150, "up", 0, 3.01),
             pointer(200, "down", 0, -0.99), pointer(400, "move", 2, -0.99),
             pointer(450, "up", 2, -0.99)),
]

# The two tangents in the copy that a locus samples can change places with each
# recalculation of the locus.
def locus(name, *events, extra=()):
    script = ["a = Slider(-5, 5, 0.1)", "O = (0, 0)", "c = Circle(O, 1)", "P = (a + 2, 0.5)",
              "g = Tangent(P, c)", "Q = (2, 1)", "R = Reflect(Q, g_1)", "L = Locus(R, a)", *extra]
    flat = [e for part in events for e in (part if isinstance(part, list) else [part])]
    return dict(case("tangent_locus_" + name, 0, script, *({**e, "t": 100 * i} for i, e in enumerate(flat))),
                observe=["Q", "L"])


def typed(line):
    return event(0, "command", input=line)


def dragged(first, *moves):
    return [pointer(0, "down", *first), *(pointer(0, "move", *at) for at in moves), pointer(0, "up", *moves[-1])]


wheel_in, wheel_out = (event(0, "wheel", pos=[0, 0.01], deltaY=d) for d in (-100, 100))
resized = [event(0, "resize_canvas", width=w, height=h) for w, h in ((900, 760), (880, 740))]
two_moves = dragged((2, 1.01), (2.5, 1.51), (3, 2.01))
one_pan = dragged((-4, -3.01), (-3, -2.51))
set_q = typed("SetValue(Q, (3, 2))")
step = typed("Z = (5, 5)")
cases += [
    locus("zoom_in", typed("ZoomIn(2)")),
    locus("zoom_out", typed("ZoomOut(2)")),
    locus("pan_command", typed("Pan(40, 30)")),
    locus("center_view", typed("CenterView((1, 1))")),
    locus("zoom_in_corners", typed("ZoomIn(-6, -5, 6, 5)")),
    locus("set_slider", typed("SetValue(a, 1)")),
    locus("update_construction", typed("UpdateConstruction()")),
    locus("set_color", typed('SetColor(R, "red")')),
    locus("set_caption", typed('SetCaption(R, "r")')),
    locus("rename", typed('Rename(R, "T")')),
    locus("wheel_three_times", wheel_in, wheel_in, wheel_out),
    locus("resize_twice", resized),
    locus("drag", two_moves),
    locus("drag_then_step", two_moves, step),
    locus("drag_center", dragged((0, 0.01), (0, 0.31), (0, 0.61))),
    locus("step", step),
    locus("two_steps", step, typed("Y = (6, 5)")),
    locus("wheel_in", wheel_in),
    locus("wheel_in_twice", wheel_in, wheel_in),
    locus("wheel_out", wheel_out),
    locus("resize", resized[0]),
    locus("pan_one_move", one_pan),
    locus("pan_two_moves", dragged((-4, -3.01), (-3, -2.51), (-2.5, -2.01))),
    locus("set_point", set_q),
    locus("pan_then_set_point", one_pan, set_q),
    locus("drag_one_move", dragged((2, 1.01), (3, 2.01))),
    locus("drag_three_moves", dragged((2, 1.01), (2.3, 1.21), (2.6, 1.61), (3, 2.01))),
    locus("step_then_drag", step, two_moves),
    locus("drag_then_set_point", two_moves, typed("SetValue(Q, (4, 1))")),
    locus("delete_other", typed("Delete(Z)"), extra=["Z = (5, 5)"]),
    locus("set_point_then_delete_other", set_q, typed("Delete(Z)"), extra=["Z = (5, 5)"]),
    locus("move_other", typed("Z = (6, 6)"), extra=["Z = (5, 5)"]),
    locus("redefine_other", typed("Z = Midpoint(O, Q)"), extra=["Z = (5, 5)"]),
    locus("hide_other", typed("SetVisibleInView(Z, 1, false)"), extra=["Z = (5, 5)"]),
]

nested = ["a = Slider(-5, 5, 0.1)", "O = (0, 0)", "Q = (2, 1)", "P = (a + 2, 0.5)", "c = Circle(O, 1)",
          "g = Tangent(P, c)", "S = Reflect(Q, g_1)", "k = Circle(Q, 0.5)", "h = Tangent(S, k)",
          "R = Reflect(O, h_1)", "L = Locus(R, a)"]
for name, lines in {
    "axes_ratio": ["SetAxesRatio(1, 2)"],
    "axes_ratio_same": ["SetAxesRatio(1, 1)"],
    "standard_view": ["ZoomIn()"],
    "standard_view_after_pan": ["Pan(40, 30)", "ZoomIn()", "ZoomIn()"],
    "standard_view_after_ratio": ["SetAxesRatio(1, 2)", "ZoomIn()"],
    "axes": ["ShowAxes(false)"],
    "rename_center": ['Rename(O, "N")'],
    "trace": ["SetTrace(O, true)"],
    "point_style": ["SetPointStyle(O, 1)"],
    "tooltip": ["SetTooltipMode(O, 1)"],
    "visible": ["SetVisibleInView(O, 1, false)"],
    "condition": ["SetConditionToShowObject(O, true)"],
    "trace_image": ["SetTrace(R, true)"],
    "looks": ['SetColor(O, "red")', "SetFixed(O, true)", "SetPointSize(O, 7)"],
    "bound": ["j = 6", "ZoomIn(-j, -5, 6, 5)", "SetValue(j, 7)"],
    "bounds": ["j = 6", "ZoomIn(-j, -5, j, 5)", "SetValue(j, 7)"],
    "retype_center": ["O = (0, 0.5)"],
    "retype_circle": ["c = Circle(O, 1.5)"],
    "retype_image": ["R = Reflect(Q, g_2)"],
    "retype_image_deep": ["R = Midpoint(Q, Reflect(Q, g_1))"],
}.items():
    cases.append(locus(name, *map(typed, lines), set_q))
bound = [typed("j = 6"), typed("ZoomIn(-j, -5, 6, 5)")]
move_view, zoom_in = (event(0, "select_tool", mode=mode) for mode in (40, 41))
tap = [pointer(0, kind, -4, -3.01) for kind in ("down", "up")]
cases += [
    locus("bound_resize", bound, resized[0], set_q),
    locus("retype_point_dependent", typed("Q = Midpoint(O, (6, 4))"), typed("SetValue(O, (0, 0.5))")),
    locus("drag_axis", move_view, dragged((3, 0.01), (4, 0.01)), set_q),
    locus("drag_axis_two_moves", move_view, dragged((3, 0.01), (4, 0.01), (5, 0.01)), set_q),
    locus("zoom_tool_click", zoom_in, tap, set_q),
    locus("zoom_tool_rectangle", zoom_in, dragged((-4, 3.99), (2, -0.81)), set_q),
    *(dict(locus("nested_" + name, *events), initial_script=nested) for name, events in {
        "set_point": [set_q],
        "set_center": [typed("SetValue(O, (0.3, 0.2))"), typed("SetValue(O, (0.6, 0.4))")],
        "pan": [typed("Pan(40, 30)"), set_q],
    }.items()),
]

# Making a locus projects its moving point onto the path again.
far = {
    "hyperbola": ["B = (4, 2)", "f = Hyperbola(A, B, 1)", "P = Point(f, 0.0004)"],
    "locus": ["B = (4, 2)", "c = Circle(A, 2)", "E = Point(c)", "F = Midpoint(E, B)", "f = Locus(F, E)",
              "P = Point(f, 0.0004)"],
}
made = typed("L = Locus(X, P)")
for path, lines in far.items():
    for name, events in {
        "made": [made],
        "then_step": [made, step],
        "then_delete": [made, typed("Delete(L)")],
        "then_retype": [made, typed("L = Locus(Y, P)")],
        "then_move": [made, typed("SetValue(A, (1.5, 1.25))")],
    }.items():
        for kind, point, before in [("", lines[-1], []),
                                    ("free_", "P = Point(f)", [typed("SetValue(A, (1.3, 0.4))")])]:
            cases.append(dict(case(f"locus_driver_{path}_{kind}{name}", 0,
                                   ["A = (1, 1)", *lines[:-1], point, "X = (x(P) + 1, y(P))",
                                    "Y = (x(P) + 2, y(P))"],
                                   *({**e, "t": 100 * i} for i, e in enumerate(before + events))),
                              observe=["P", "X"]))
# Dragging a segment moves both its ends at once. The number r stays the same.
cases.append(dict(case("locus_driver_segment_dragged", 0,
                       ["A = (1, 1)", "Q = (-3, -2)", "R = (-3, -4)", "s = Segment(Q, R)", "B = (4, 2)",
                        "r = floor(x(Q)) + 4", "f = Hyperbola(A, B, r)", "P = Point(f, 0.0004)",
                        "X = (x(P) + 1, y(P))"],
                       *({**e, "t": 100 * i} for i, e in enumerate([made, *dragged((-3, -2.99), (-2.5, -2.99))]))),
                  observe=["P", "X", "Q", "r"]))

# Desktop keeps an undo point with the XML of the one before it. The window
# does not store the one of a release that changed nothing: the click of the
# text tool, and a drag of the view that is a single move. These scenarios are
# recorded with the history of AppCommon, which drops it.
for one in cases:
    if one["name"] in {"tool_text_places_literal", "tangent_locus_pan_one_move",
                       "tangent_locus_pan_then_set_point", "tangent_locus_drag_axis"}:
        one["history"] = "common"

(directory / "pointer" / "parity-scenarios.json").write_text(
    json.dumps({"scenarios": cases}, indent=2) + "\n", encoding="utf-8"
)
