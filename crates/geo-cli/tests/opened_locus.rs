use geo_app_core::workbench::Workbench;
use std::fs;
use std::process::Command;

/// The reference recalculates each locus three times when it opens a file.
/// Then the first tangent gives the curve that the second one gives in a new
/// document (`tangentlocus-slider-007`).
#[test]
fn run_draws_the_locus_through_a_tangent_as_an_opened_file() {
    let document = Workbench::from_script(
        "a = Slider(-5, 5, 0.1)\nO = (0, 0)\nc = Circle(O, 1)\nP = (a + 2, 0.5)\n\
         g = Tangent(P, c)\nQ = (2, 1)\nR = Reflect(Q, g_1)\nL = Locus(R, a)\n\
         F = Element(First(L, 1), 1)\n",
    )
    .unwrap();
    let dir = std::env::temp_dir().join(format!("geokernel-locus-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("locus.ggb");
    fs::write(&input, document.export_ggb(None).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
        .arg("run")
        .arg(input)
        .output()
        .unwrap();
    fs::remove_dir_all(dir).unwrap();
    let shown = String::from_utf8_lossy(&result.stdout);
    let first = shown.lines().find(|line| line.contains("F "));
    assert!(
        first.is_some_and(|line| line.contains("1.88")),
        "{shown}{}",
        String::from_utf8_lossy(&result.stderr)
    );
}
