//! Which inputs of a chart print the definition its own inputs have.

use super::Redefined;

/// A command keeps the chart it is an argument of while its inputs print
/// what they did, however deep the commands among them lie.
#[test]
fn commands_of_commands_are_compared_by_their_inputs() {
    let script = "k = 2\nA = (0, 0)\nB = (3, 0)\nC = (1, 2)\nD = (3, 5)\nE = (4, 1)\n\
        f(x) = x^2 - 2\nL = {1, 2, 3}";
    let wide = |width: &str| format!("BarChart({{2, 3, 4}}, {{2, 3, 4}}, $arg({width}))");
    let centred = |center: &str| format!("PieChart({{1, 2}}, $arg({center}))");
    let mut wrong = Vec::new();
    // In each command `M` stands for a midpoint, which has no label.
    for command in [
        "Distance(M, C)",
        "Distance(M, Line(C, D))",
        "Distance(Line(A, M), Line(C, D))",
        "Length(Segment(A, M))",
        "Length(Vector(A, M))",
        "Length(M)",
        "Area(A, B, M)",
        "Area(Polygon(A, B, M))",
        "Area(Circle(A, M))",
        "Area(CircularSector(A, B, M))",
        "Length(CircularArc(A, B, M))",
        "Perimeter(Polygon(A, B, M))",
        "Circumference(Circle(A, M))",
        "Radius(Circle(A, M))",
        "Slope(Line(A, M))",
        "AffineRatio(A, B, M)",
        "CrossRatio(A, B, M, C)",
        "Angle(A, B, M)",
        "Angle(Line(A, B), Line(C, M))",
        "x(M)",
        "x(Intersect(Line(A, M), Line(C, D)))",
        "Integral(f, 0, x(M))",
        "LeftSum(f, 0, Distance(A, M), 4)",
        "If(k > 1, Distance(A, M), 5)",
        "FirstAxisLength(Ellipse(A, B, M))",
        "Eccentricity(Ellipse(A, B, M))",
        "Curvature(M, Circle(A, B))",
        "Dot(Vector(A, M), Vector(A, C))",
        "Midpoint(M, C)",
        "Intersect(Line(A, M), Line(C, D))",
        "Intersect(Line(C, M), Circle(A, 9), 1)",
        "Intersect(Circle(A, 3), Circle(M, 3), 1)",
        "Intersect(Ellipse(A, B, D), Circle(M, 3), 1)",
        "Intersect(Polygon(A, B, D), Line(C, M))",
        "ClosestPoint(Line(A, B), M)",
        "ClosestPoint(Circle(A, B), M)",
        "Center(Circle(A, B, M))",
        "Center(Ellipse(A, B, M))",
        "Centroid(Polygon(A, B, M))",
        "Vertex(Polygon(A, B, M), 3)",
        "Vertex(Polygon(M, B, C), 1)",
        "Center(Hyperbola(A, M, C))",
        "Translate(A, Vector(B, M))",
        "Translate(M, Vector(B, C))",
        "Rotate(A, 1, M)",
        "Rotate(M, 1)",
        "Reflect(A, M)",
        "Reflect(M, Line(C, D))",
        "Reflect(M, Circle(A, B))",
        "Dilate(A, k, M)",
        "Dilate(M, k)",
        "TriangleCenter(A, B, M, 1)",
        "Barycenter({A, B, M}, {1, 2, 3})",
        "Trilinear(A, B, M, k, k, k)",
        "Element({A, M}, 2)",
        "If(k > 1, M, A)",
        "M + (1, 1)",
        "Intersect(PerpendicularLine(M, Line(C, D)), Line(A, B))",
        "Intersect(PerpendicularBisector(C, M), Line(A, B))",
        "Intersect(AngleBisector(A, M, C), Line(A, B))",
        "Intersect(Line(M, Line(C, D)), Line(A, B))",
        "Intersect(Ray(M, C), Line(A, B))",
        "Intersect(Polar(M, Circle(A, B)), Line(C, D))",
        "Intersect(Rotate(Line(A, B), 1, M), Line(A, B))",
    ] {
        let other = |inner: &str| {
            let argument = command.replace('M', "\0").replace("\0idpoint", "Midpoint");
            argument.replace('\0', inner)
        };
        let define = |inner: &str| [wide(&other(inner)), centred(&other(inner))];
        let mut made = 0;
        for ((old, spaced), new) in define("Midpoint(B, D)")
            .into_iter()
            .zip(define("Midpoint(B,D)"))
            .zip(define("Midpoint(E, D)"))
        {
            let Ok(mut c) = crate::script::load(&format!("{script}\nchart = {old}")) else {
                continue;
            };
            made += 1;
            let id = c.id("chart").unwrap();
            let mut change = |line: &str| {
                assert!(crate::script::exec(&mut c, &format!("chart = {line}")).is_err());
                c.redefined_parts(id)
            };
            let same = [change(&old), change(&spaced)];
            if same != [Some(Redefined::Same); 2] {
                wrong.push(format!("{command}: {same:?}"));
            }
            let changed = change(&new);
            if !matches!(changed, Some(Redefined::Chart(..))) {
                wrong.push(format!("{command} of another point: {changed:?}"));
            }
        }
        if made == 0 {
            wrong.push(format!("{command}: no chart"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
