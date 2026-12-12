"""Write the pointer inputs for the kernel-ready toolbar tools."""

import json
from pathlib import Path


def case(name, mode, script, clicks, answer=None, observe=None):
    events = []
    for x, y in clicks:
        time = len(events) * 100
        events.append(dict(t=time, type="mouse_down", pos=[x, y]))
        events.append(dict(t=time + 60, type="mouse_up", pos=[x, y]))
    if answer is not None:
        time = len(events) * 100
        events.append(dict(t=time, type="text", text=answer))
        events.append(dict(t=time + 60, type="key", key="Enter"))
    scenario = dict(name=name, tool_mode=mode, initial_script=script, events=events)
    if observe is not None:
        scenario["observe"] = observe
    return scenario


def drag(name, mode, script, path):
    """A press at the first position, moves through the others, release at the last."""
    events = [dict(t=0, type="mouse_down", pos=path[0])]
    for i, pos in enumerate(path[1:-1], 1):
        events.append(dict(t=i * 50, type="mouse_move", pos=pos))
    events.append(dict(t=len(path) * 50, type="mouse_up", pos=path[-1]))
    return dict(name=name, tool_mode=mode, initial_script=script, events=events)


ELLIPSE = "e: (x - 3)^2 / 4 + (y - 1)^2 = 1"
TRIANGLE = "p = Polygon((1, 1), (3, 1), (2, 3))"
CIRCLE = "k = Circle((-4, 2), 1)"
VECTOR = ["P = (-7, -5)", "Q = (-5, -4)", "u = Vector(P, Q)"]
PARABOLA = "q(x) = 0.5x^2 - 4"

scenarios = [
    case("tool_relation_compares_points", 14, ["A = (1, 1)", "B = (2, 1)"],
         [[1, 0.99], [4, 3.99], [2, 0.99]]),
    case("tool_rigid_polygon_closes", 64, [],
         [[1, 0.99], [4, 0.99], [1, 3.99], [1, 0.99]]),
    case("tool_segment_fixed_creates_endpoint", 45, [], [[1, 0.99]], "4"),
    case("tool_angle_fixed_on_segment", 46,
         ["A = (2, 0)", "B = (0, 0)", "f = Segment(A, B)"], [[1, -0.01]], "90"),
    case("tool_extremum_picks_function", 75, ["f(x) = (x - 1)^2 + 1"],
         [[4, 3.99], [1, 0.99]]),
    case("tool_roots_picks_function", 76, ["f(x) = x^2 - 1"],
         [[4, 3.99], [0, -1.01]]),
    case("tool_point_on_object_places_in_polygon", 501,
         ["A = (0, 0)", "B = (4, 0)", "C = (0, 4)", "p = Polygon(A, B, C)"],
         [[0, -0.01], [1, 0.99]]),
    case("tool_complex_number_places_points", 72,
         ["A = (0, 0)", "B = (4, 0)", "f = Segment(A, B)", "g = Line((1, 3), (3, 1))",
          "h = Line((1, 1), (3, 3))"],
         [[-2, 1.99], [1, -0.01], [2, 1.99]]),
    case("tool_attach_detach_redefines_point", 67,
         ["A = (0, 0)", "B = (4, 0)", "f = Segment(A, B)",
          "P = (2, 2)", "M = Midpoint(A, P)"],
         [[2, 1.99], [3, -0.01], [3, -0.01]]),
    case("tool_attach_detach_frees_path_point", 67,
         ["A = (0, 0)", "B = (4, 0)", "f = Segment(A, B)",
          "P = Point(f, 0.75)", "M = Midpoint(A, P)"],
         [[3, -0.01]]),
    case("tool_point_on_x_axis", 501, [], [[2, -0.01]]),
    case("tool_point_on_y_axis", 501,
         ["A = (-6, -3)", "B = (-2, -3)", "C = (-4, 1)", "f = Line(A, B)",
          "D = (4, -2)", "E = (6, -2)", "k = Circle(D, E)", "G = (-7, 3)",
          "H = (-3, 4)", "u = Vector(G, H)"], [[0, 1.99]]),
    case("tool_point_on_vector", 501,
         ["A = (0, 0)", "B = (4, 2)", "u = Vector(A, B)"], [[2, 0.99]]),
    case("tool_segment_fixed_starts_on_function", 45, ["f(x) = x^2"], [[1, 0.99]], "4"),
    case("tool_angle_fixed_segment_after_point", 46,
         ["A = (2, 0)", "B = (0, 0)", "C = (1, 2)", "f = Segment(A, B)"],
         [[1, 1.99], [1, -0.01]], "90"),
    case("tool_angle_fixed_negative", 46,
         ["A = (2, 0)", "B = (0, 0)", "f = Segment(A, B)"], [[1, -0.01]], "-90°"),
    case("tool_segment_fixed_expression", 45, [], [[1, 0.99]], "1+2"),
    case("tool_attach_detach_frees_fixed_endpoint", 67,
         ["A = (0, 0)", "s = Segment(A, 3)", "M = Midpoint(A, B)"], [[3, -0.01]]),
    case("tool_relation_compares_text_and_point", 14,
         ['T = Text("hello", (1, 1))', "A = (2, 2)"], [[1.2, 1.15], [2, 1.99]]),
    case("tool_roots_picks_circle", 76, ["O = (0, 0)", "k = Circle(O, 2)"], [[0, 1.99]]),
    case("tool_extremum_picks_circle", 75, ["O = (0, 0)", "k = Circle(O, 2)"], [[0, 1.99]]),
    case("tool_roots_tangent_circle", 76, ["O = (0, 2)", "k = Circle(O, 2)"], [[0, 3.99]]),
    case("tool_roots_disjoint_circle", 76, ["O = (0, 3)", "k = Circle(O, 2)"], [[0, 4.99]]),
    case("tool_extremum_hyperbola", 75, ["h: x^2/4 - y^2/9 = 1"], [[2.1, 0.99]]),
    case("tool_point_on_large_polygon", 501,
         ["L = Sequence((k, k^2), k, 1, 4097)", "p = Polygon(L)"], [[1, 0.99]], observe=["A", "B"]),
    case("tool_point_on_large_polyline", 501,
         ["L = Sequence((k, k^2), k, 1, 4097)", "p = Polyline(L)"], [[1, 0.99]], observe=["A", "B"]),
    case("tool_rigid_copy_large_polygon", 64,
         ["L = Sequence((k, k^2), k, 1, 4097)", "p = Polygon(L)"], [[1, 0.99]], observe=["A", "B"]),
    case("tool_relation_compares_large_polygon", 14,
         ["L = Sequence((k, k^2), k, 1, 4097)", "p = Polygon(L)", "A = (2, 4)"],
         [[1, 0.99], [2, 3.99]], observe=["A"]),

    # The kinds the transform and construction modes take besides points.
    case("tool_tangents_point_conic", 13, ["K = (-1, 3)", ELLIPSE], [[-1, 2.99], [5, 0.99]]),
    case("tool_tangents_line_conic", 13, [ELLIPSE, "a: y = -2"], [[5, 0.99], [6, -2.01]]),
    case("tool_tangents_circle_conic", 13, ["k = Circle((-4, 2), 1)", ELLIPSE],
         [[-3, 1.99], [5, 0.99]]),
    case("tool_tangents_function_point", 13, ["q(x) = 0.1x^2 - 5", "A = (-6, 4)"],
         [[2, -4.61], [-6, 3.99]]),
    case("tool_midpoint_center_of_conic", 19, [ELLIPSE], [[5, 0.99]]),
    case("tool_midpoint_centroid_of_polygon", 19, [TRIANGLE], [[2, 1.59]]),
    case("tool_midpoint_of_segment", 19, ["A = (0, 0)", "B = (4, 0)", "s = Segment(A, B)"],
         [[1, -0.01]]),
    case("tool_polar_point_conic", 44, ["K = (-1, 3)", ELLIPSE], [[-1, 2.99], [5, 0.99]]),
    case("tool_polar_conic_line", 44, [ELLIPSE, "b: y = -3"], [[5, 0.99], [6, -3.01]]),
    case("tool_polar_vector_circle", 44, VECTOR + [CIRCLE], [[-6, -4.51], [-3, 1.99]]),
    case("tool_parallel_point_vector", 3, ["A = (-6, 4)"] + VECTOR, [[-6, 3.99], [-6, -4.51]]),
    case("tool_perpendicular_vector_point", 4, ["A = (-6, 4)"] + VECTOR,
         [[-6, -4.51], [-6, 3.99]]),
    case("tool_reflect_point_polygon", 29, [TRIANGLE, "K = (-1, 3)"], [[2, 1.59], [-1, 2.99]]),
    case("tool_reflect_point_new_point", 29, ["K = (-1, 3)"], [[-6, 3.99], [-1, 2.99]]),
    case("tool_reflect_line_mirror_first", 30, [ELLIPSE, "b: y = -3"], [[6, -3.01], [5, 0.99]]),
    case("tool_reflect_line_point_first", 30, ["A = (-6, 4)", "a: y = -2"],
         [[-6, 3.99], [6, -2.01]]),
    case("tool_translate_circle_by_vector", 31, [CIRCLE] + VECTOR, [[-3, 1.99], [-6, -4.51]]),
    case("tool_translate_polygon_by_two_points", 31, [TRIANGLE, "A = (-6, 4)", "K = (-1, 3)"],
         [[2, 1.59], [-6, 3.99], [-1, 2.99]]),
    case("tool_invert_line_in_circle", 54, ["a: y = -2", CIRCLE], [[6, -2.01], [-3, 1.99]]),
    case("tool_invert_new_point_in_circle", 54, [CIRCLE], [[-6, 3.99], [-3, 1.99]]),
    case("tool_distance_two_lines", 38, ["a: y = -2", "b: y = -3"], [[6, -2.01], [6, -3.01]]),
    # Intersect: every kind pair the mode takes, and one click on a crossing.
    case("tool_intersect_conic_line", 5, [ELLIPSE, "a: y = 1.5"], [[5, 0.99], [8, 1.49]]),
    case("tool_intersect_click_on_crossing", 5, [ELLIPSE, "a: y = 1.5"], [[4.74, 1.49]]),
    case("tool_intersect_polynomial_line", 5, [PARABOLA, "a: y = -2"],
         [[-4, 3.99], [6, -2.01]]),
    case("tool_intersect_polynomial_line_crossing", 5, [PARABOLA, "a: y = -2"], [[2, -2.01]]),
    case("tool_intersect_two_polynomials", 5, [PARABOLA, "r(x) = -0.5x^2 + 4"],
         [[-4, 3.99], [4, -4.01]]),
    case("tool_intersect_function_line", 5, ["g(x) = 4 / (x^2 + 1)", "a: y = 1"],
         [[1, 1.99], [2.5, 0.99]]),
    case("tool_intersect_polygon_line", 5, [TRIANGLE, "a: y = 2"], [[2, 1.59], [6, 1.99]]),
    case("tool_intersect_segment_circle", 5, ["s = Segment((-6, 2), (-2, 2))", CIRCLE],
         [[-5.5, 1.99], [-4, 2.99]]),
    case("tool_intersect_polyline_line", 5,
         ["l = PolyLine((-6, -5), (-4, -3), (-2, -5))", "b: y = -4"],
         [[-5.5, -4.51], [4, -4.01]]),
    case("tool_intersect_two_polygons", 5, [TRIANGLE, "r = Polygon((1, 2), (3, 2), (2, 0))"],
         [[2, 2.59], [2, 0.39]]),
    case("tool_intersect_function_conic", 5, ["h(x) = x - 2", ELLIPSE], [[7, 4.99], [5, 0.99]]),
    case("tool_intersect_curve_line", 5, ["c = Curve(t, 0.25t^2 - 5, t, -6, 6)", "b: y = -4"],
         [[4, -1.01], [7, -4.01]]),
    case("tool_intersect_implicit_line", 5, ["i: x^4 + y^4 = 16", "a: y = 1"],
         [[1.68, 1.67], [6, 0.99]]),
    # Measurement texts (TextDispatcher): distance, circumference, perimeter, area, slope.
    case("tool_distance_two_points_text", 38, ["A = (1, 1)", "B = (4, 5)"],
         [[1, 0.99], [4, 4.99]]),
    case("tool_distance_point_line_text", 38, ["A = (1, 3)", "a: y = -2"],
         [[1, 2.99], [6, -2.01]]),
    case("tool_distance_circle_text", 38, [CIRCLE], [[-4, 2.99]]),
    case("tool_distance_segment_value_label", 38, ["A = (1, 1)", "B = (4, 1)", "s = Segment(A, B)"],
         [[2.5, 1.01]]),
    case("tool_distance_arc_text", 38, ["d = CircularArc((0, 0), (2, 0), (0, 2))"],
         [[1.42, 1.41]]),
    case("tool_distance_polygon_text", 38, ["A = (1, 1)", "B = (3, 1)", "C = (2, 3)",
                                            "p = Polygon(A, B, C)"], [[2, 1.59]]),
    case("tool_distance_inline_polygon_text", 38, [TRIANGLE], [[2, 1.59]]),
    case("tool_distance_polyline_text", 38, ["l = PolyLine((-6, -5), (-4, -3), (-2, -5))"],
         [[-5.5, -4.51]]),
    case("tool_area_circle_text", 49, [CIRCLE], [[-4, 2.99]]),
    case("tool_area_ellipse_text", 49, [ELLIPSE], [[5, 0.99]]),
    case("tool_area_sector_text", 49, ["s = CircularSector((0, 0), (2, 0), (0, 2))"],
         [[1.42, 1.41]]),
    case("tool_slope_line_value_label", 50, ["a: y = 0.5x + 1"], [[2, 1.99]]),
    case("tool_slope_function_value_label", 50, ["f(x) = x^2", "m = 3"], [[1, 0.99]]),
    # Inversion: a ray through named points and implicit curves.
    case("tool_invert_ray_named_points", 54,
         ["A = (1, 0)", "B = (2, 1)", "r = Ray(A, B)", "k = Circle((0, 0), 2)"],
         [[3, 1.99], [0, 1.99]]),
    case("tool_invert_implicit_quartic", 54, ["i: x^4 + y^4 = 16", "k = Circle((0, 0), 1)"],
         [[1.68, 1.67], [0, 0.99]]),
    case("tool_invert_implicit_cubic_off_centre", 54,
         ["i: x^3 - 3x + 1 = y^2", "k = Circle((5, 5), 2)"], [[0, 0.99], [5, 6.99]]),
    # Circle with radius: a drag from a point takes the radius from the release.
    drag("tool_circle_radius_by_drag", 34, ["A = (1, 1)"],
         [[1, 0.99], [2, 1.99], [3, 3.99], [4, 4.99]]),
]

(Path(__file__).parent / "pointer" / "tool_pointer.json").write_text(
    json.dumps({"scenarios": scenarios}, indent=2) + "\n", encoding="utf-8"
)
