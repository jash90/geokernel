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
