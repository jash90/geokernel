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
            if same != [Some(Redefined::Values); 2] {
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
/// The name of a local variable is printed, so another one is another
/// definition (`saved-chart-parts-025`).
#[test]
fn local_variables_are_compared_by_their_names() {
    let mut wrong = Vec::new();
    for command in [
        "PieChart(Sequence(V^2, V, 1, 3))",
        "PieChart(Sequence(2, V, 1, 3))",
        "PieChart(Sequence(Sum(V, V, 1, n), n, 1, 3))",
        "PieChart(KeepIf(V > 1, V, L))",
        "PieChart({CountIf(V > 1, V, L), 2})",
        "PieChart(Zip(V + 1, V, L))",
        "PieChart(Zip(V + n, V, L, n, L))",
        "PieChart(Zip(Object(V), V, {\"a\", \"b\"}))",
        "PieChart({Sum(V^2, V, 1, 3), 2})",
        "PieChart({Product(V, V, 1, 3), 2})",
        "PieChart(IterationList(V + 1, V, {1}, 2))",
        "PieChart({Iteration(V + 1, V, {1}, 2), 2})",
        "PieChart(Solutions(V^2 - 5V + 6 = 0, V))",
        "BarChart({2, 3}, {2, 3}, $arg(Length(Curve(V, V^2, V, 0, 1), 0, 1)))",
        "PieChart({1, 2}, $arg(Element(Sequence((V, 1), V, 1, 3), 2)))",
    ] {
        let line = |name: &str| format!("chart = {}", command.replace('V', name));
        let script = "a = 1\nb = 2\nL = {1, 2, 3}";
        let mut c = match crate::script::load(&format!("{script}\n{}", line("t"))) {
            Ok(c) => c,
            Err(error) => {
                wrong.push(format!("{command}: {error}"));
                continue;
            }
        };
        let id = c.id("chart").unwrap();
        let mut change = |name: &str| {
            assert!(crate::script::exec(&mut c, &line(name)).is_err());
            c.redefined_parts(id)
        };
        // The solving commands of a Giac build take these names alone.
        let (same, renamed) = (change("t"), change("z"));
        if same != Some(Redefined::Values) || !matches!(renamed, Some(Redefined::Chart(..))) {
            wrong.push(format!("{command}: {same:?}, {renamed:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Most commands keep a number that is typed plainly in their definition, and
/// any other one is an input of it. A plus sign changes nothing
/// (`waitinggroups-redefined-044`, `-045`), and another number makes another
/// definition (`-046`, `-047`).
#[test]
fn numbers_in_written_inputs_are_compared_by_their_values() {
    let script = "A = (0, 0)\nB = (3, 0)\nC = (1, 2)\nf(x) = x^2\ng: y = x + 1\nn = 1";
    let commands = [
        "Center(Circle(A, N))",
        "Vertex(Polygon(A, B, C), N)",
        "TriangleCenter(A, B, C, N)",
        "Rotate(C, N, B)",
        "Intersect(Tangent(N, f), g)",
        "Corner(N)",
    ];
    let numbers = [
        ("3", true),
        ("+3", true),
        ("(3)", true),
        ("4", false),
        ("+4", false),
        ("2 + 1", false),
    ];
    let pie = |input: &str| format!("PieChart({{1, 2}}, $arg({input}))");
    let bar = |input: &str| format!("BarChart({{2, 3}}, {{4, 5}}, $arg({input}))");
    let mut cases = Vec::new();
    for command in commands {
        let typed = |(n, same)| (["3", n].map(|n| pie(&command.replace('N', n))), same);
        cases.extend(numbers.map(typed));
    }
    // The numbers have an order, also beside a label, and zero has no sign.
    for (inputs, same) in [
        (["Length(f, 1, 3)", "Length(f, 3, 1)"], false),
        (["Length(f, 1, +3)", "Length(f, 3, +1)"], false),
        (["Length(f, 1, +3)", "Length(f, +1, 3)"], true),
    ] {
        cases.push((inputs.map(bar), same));
    }
    for (inputs, same) in [
        (["Corner(1, n)", "Corner(n, 1)"], false),
        (
            [
                "Intersect(Tangent(0, f), g)",
                "Intersect(Tangent(-0, f), g)",
            ],
            true,
        ),
    ] {
        cases.push((inputs.map(pie), same));
    }
    let mut wrong = Vec::new();
    for ([old, new], same) in cases {
        let mut c = crate::script::load(&format!("{script}\nchart = {old}")).unwrap();
        let id = c.id("chart").unwrap();
        assert!(crate::script::exec(&mut c, &format!("chart = {new}")).is_err());
        let parts = c.redefined_parts(id);
        if same != (parts == Some(Redefined::Values)) {
            wrong.push(format!("{new} for {old}: {parts:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
