use super::*;

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn frozen_copies_keep_their_types_and_values_in_geogebra() {
    let source = "
A = (0, 0)
B = (4, 0)
C = (0, 3)
n = 2
a = CircularArc(A, B, C)
s = CircumcircularSector(C, B, A)
e = Ellipse((-3, 0), (3, 0), 5)
ea = Arc(e, 0.3, 1.2)
full = Arc(e, 0, 2 pi)
en = ApplyMatrix({{1, 0}, {0, -1}}, ea)
da = CircumcircularArc(A, (2, 0), B)
ua = CircularArc(A, A, C)
l = ConvexHull({A, B, C})
p = PieChart({n, 3}, B, 4)
f(x) = n x + 1
g(x, y) = n x + y
m = Segment(A, B)
r = Ray(A, B)
v = Vector(A, B)
curve = Curve(n cos(t), sin(t), t, 0, 2)
d = $frozenLocus(1, 0, 0, 0, 1, 0, 1, 2, 1, 0, 3, 1, 1)
L = {}
";
    let mut wb = Workbench::from_script(source).unwrap();
    let copies = [
        ("ac", "a"),
        ("sc", "s"),
        ("eac", "ea"),
        ("fullc", "full"),
        ("enc", "en"),
        ("dac", "da"),
        ("uac", "ua"),
        ("ec", "e"),
        ("lc", "l"),
        ("pc", "p"),
        ("fc", "f"),
        ("gc", "g"),
        ("mc", "m"),
        ("rc", "r"),
        ("vc", "v"),
        ("cc", "curve"),
    ];
    for (copy, original) in copies {
        let line = format!("{copy} = CopyFreeObject({original})");
        wb.run_line(&line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    for (index, original) in ["a", "s", "l", "e", "p", "f"].into_iter().enumerate() {
        let line = format!("SetValue(L, {}, {original})", index + 1);
        wb.run_line(&line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    let b = wb.construction().id("B").unwrap();
    assert!(wb.move_point(b, 5.0, 1.0));
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 6.0));

    let bytes = wb.export_ggb(None).unwrap();
    let mut reopened = Workbench::default();
    reopened.load_for_export(&bytes, "frozen copies").unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains("CopyFreeObject("));
    let scratch = Scratch::new("frozen-copies");
    fs::write(scratch.0.join("copies.ggb"), bytes).unwrap();
    let output = java_snapshots(&scratch.0);
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let snapshot: Value =
        serde_json::from_slice(&fs::read(scratch.0.join("copies.ggb.snapshot")).unwrap()).unwrap();

    for label in copies.map(|(copy, _)| copy).into_iter().chain(["L"]) {
        let value = &snapshot["objects"][label];
        let expected =
            expected_from_json(value).unwrap_or_else(|e| panic!("{label}: {e}: {value}"));
        for c in [wb.construction(), reopened.construction()] {
            compare_construction_object(&expected, c, c.id(label).unwrap())
                .unwrap_or_else(|e| panic!("{label}: {e}: {value}"));
        }
    }
    assert!(labelled(wb.construction())
        .keys()
        .eq(labelled(reopened.construction()).keys()));

    // GeoLocus has no native sample array. Check that the fallback for
    // several pieces keeps both runs and never draws across the gap.
    let disconnected = &snapshot["objects"]["d"];
    assert_eq!(disconnected["type"], "locus");
    assert_eq!(disconnected["defined"], true);
    let samples = disconnected["points"].as_array().unwrap();
    let mut length = [0.0; 2];
    for pair in samples.windows(2).filter(|pair| pair[1][2] == true) {
        let xy = |point: &Value| (point[0].as_f64().unwrap(), point[1].as_f64().unwrap());
        let ((ax, ay), (bx, by)) = (xy(&pair[0]), xy(&pair[1]));
        assert!(numbers_agree(ay, by), "{pair:?}");
        let index = usize::from(numbers_agree(ay, 1.0));
        assert!((ay - index as f64).abs() < 1e-8, "{pair:?}");
        length[index] += (bx - ax).abs();
    }
    assert!(length.into_iter().all(|length| length >= 0.9), "{length:?}");
}
