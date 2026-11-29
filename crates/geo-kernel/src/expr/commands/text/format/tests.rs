use crate::kernel::text::{TextFont, TextOverrides, TextPosition};
use crate::{script, Construction};

// AlgoRotateTextTest.serifPropertyShouldBePersistent
#[test]
fn rotated_text_preserves_its_initial_serif_style() {
    let mut c = script::load("source = \"sample\"\na = 1").unwrap();
    let source = c.id("source").unwrap();
    let paint = |c: &mut Construction, serif| {
        c.apply_text_properties(
            source,
            TextOverrides {
                font: Some(TextFont {
                    serif,
                    ..TextFont::default()
                }),
                ..TextOverrides::default()
            },
        )
        .unwrap();
    };
    paint(&mut c, true);
    let rotated = script::exec(&mut c, "rotated = RotateText(source, a)")
        .unwrap()
        .unwrap();
    assert!(c.text_presentation(rotated).unwrap().serif);
    paint(&mut c, false);
    c.set_number(c.id("a").unwrap(), 2.0).unwrap();
    assert!(c.text_presentation(rotated).unwrap().serif);
}

// AlgoTextTest.testZipCommandWithText checks these three alignments
// with Zip. Here a slider feeds the same argument of Text directly.
#[test]
fn text_alignment_follows_its_numeric_argument() {
    let mut c =
        script::load("A = (0,1)\na = -1\nt = Text(\"sample\", A, true, true, a, 0)").unwrap();
    let t = c.id("t").unwrap();
    let a = c.id("a").unwrap();
    let anchor = TextPosition::Point(c.id("A").unwrap());
    for alignment in [-1, 0, 1] {
        c.set_number(a, f64::from(alignment)).unwrap();
        let presentation = c.text_presentation(t).unwrap();
        assert_eq!(presentation.position, anchor);
        assert_eq!(presentation.horizontal, Some(alignment));
        assert_eq!(presentation.vertical, Some(0));
        assert!(presentation.latex);
    }
}

// The `functexts` recordings: the plain text and the LaTeX of a function
// call (`ExpressionSerializer`, `powerString`, `trigPowerString`).
#[test]
fn function_calls_print_as_the_reference_does() {
    let mut c = script::load("a = 3\nb = 5\nA = (3, 4)\n").unwrap();
    for (source, plain, latex) in [
        ("exp(b)", "ℯ^b", r"\mathit{e}^{b}"),
        ("exp(a + b)", "ℯ^(a + b)", r"\mathit{e}^{a + b}"),
        ("exp(a^b)", "ℯ^(a^b)", r"\mathit{e}^{\left(a^{b} \right)}"),
        ("ln(b)", "ln(b)", r"\ln\left(b \right)"),
        ("ln(abs(b))", "ln(abs(b))", r"\ln\left|b\right|"),
        ("abs(b)", "abs(b)", r"\left|b\right|"),
        (
            "atan(b)",
            "tan⁻¹(b)",
            r"\operatorname{tan⁻¹} \left( b \right)",
        ),
        (
            "sin(a)^2",
            "sin²(a)",
            r"\operatorname{sin} ^{2}\left( a \right)",
        ),
        (
            "sin(a)^b",
            "(sin(a))^b",
            r"\left(\operatorname{sin} \left( a \right) \right)^{b}",
        ),
        (
            "sin(a)^(-1)",
            "(sin(a))⁻¹",
            r"\left(\operatorname{sin} \left( a \right) \right)^{-1}",
        ),
        ("sqrt(a)^2", "(sqrt(a))²", r"\left(\sqrt{a} \right)^{2}"),
        ("cbrt(a)^2", "cbrt(a)²", r"\sqrt[3]{a}^{2}"),
        ("(a + b)!", "(a + b)!", r"\left(a + b \right)!"),
        (
            "sin(a)!",
            "sin(a)!",
            r"\operatorname{sin} \left( a \right)!",
        ),
        ("(a!)!", "(a!)!", r"\left(a! \right)!"),
        ("x(A)", "x(A)", r" x \left( A \right)"),
        ("y(A)", "y(A)", r" y \left( A\right)"),
        ("gamma(b)", "gamma(b)", r" \Gamma \left( b \right)"),
        ("lg(b)", "lg(b)", r"\log_{10} \left(b\right)"),
        ("log(a, b)", "log(a, b)", r"\log_{a}\left(b \right)"),
        ("nroot(a, b)", "nroot(a,b)", r"\sqrt[b]{a}"),
        ("a^exp(b)", "a^(ℯ^b)", r"a^{\mathit{e}^{b}}"),
        ("a^1", "a¹", "a"),
        (
            "b^atan2(a, b)",
            "b^atan2(a, b)",
            r"b^{\operatorname{atan2} \left( a, b \right)}",
        ),
        (
            "atan2(a, b)^2",
            "(atan2(a, b))²",
            r"\left(\operatorname{atan2} \left( a, b \right) \right)^{2}",
        ),
        ("Mod(a, b)^2", "Mod(a, b)²", r"Mod\left(a, b \right)^{2}"),
        ("2 log(a, b)", "2log(a, b)", r"2 \; \log_{a}\left(b \right)"),
    ] {
        let t = script::exec(&mut c, &format!("t = Text({source}, false)"))
            .unwrap()
            .unwrap();
        assert_eq!(c.text(t), Some(plain), "{source}");
        let l = script::exec(&mut c, &format!("l = LaTeX({source}, false)"))
            .unwrap()
            .unwrap();
        assert_eq!(c.text(l), Some(latex), "{source}");
    }
    // in value form `x(A)` is its coordinate
    script::exec(&mut c, "f(x) = x(A)^2 + x(A) x").unwrap();
    let l = script::exec(&mut c, "l = LaTeX(f, true)").unwrap().unwrap();
    assert_eq!(c.text(l), Some(r"\left(3 \right)^{2} + 3 \; x"));
}
