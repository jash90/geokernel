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

// The `functexts` recordings of the other spellings and of the special
// functions: an alias prints as the name of its operation.
#[test]
fn function_spellings_print_as_the_reference_does() {
    let mut c = script::load("a = 0.5\nb = 2\n").unwrap();
    for (source, plain, latex) in [
        (
            "asind(a)",
            "sin⁻¹(a)",
            r"\operatorname{sin⁻¹} \left( a \right)",
        ),
        (
            "arccosd(a)",
            "cos⁻¹(a)",
            r"\operatorname{cos⁻¹} \left( a \right)",
        ),
        (
            "arctand(2)",
            "tan⁻¹(2)",
            r"\operatorname{tan⁻¹} \left( 2 \right)",
        ),
        (
            "atan2d(a, b)",
            "atan2d(a, b)",
            r"\operatorname{atan2d} \left( a, b \right)",
        ),
        (
            "arctan2d(a, b)",
            "atan2d(a, b)",
            r"\operatorname{atan2d} \left( a, b \right)",
        ),
        ("NRoot(a, 2)", "nroot(a,2)", r"\sqrt[2]{a}"),
        (
            "ncr(b, a)",
            "nCr(b, a)",
            r"\operatorname{nCr} \left( b, a \right)",
        ),
        (
            "NCR(b, a)",
            "nCr(b, a)",
            r"\operatorname{nCr} \left( b, a \right)",
        ),
        (
            "npr(b, a)",
            "nPr(b, a)",
            r"\operatorname{nPr} \left( b, a \right)",
        ),
        ("mod(7, 2)", "Mod(7, 2)", r"Mod\left(7, 2 \right)"),
        ("dIV(7, 2)", "Div(7, 2)", r"Div\left(7, 2 \right)"),
        ("GcD(8, 6)", "GCD(8, 6)", r"GCD\left(8, 6 \right)"),
        ("lCm(4, 6)", "LCM(4, 6)", r"LCM\left(4, 6 \right)"),
        ("mAx(7, 2)", "Max(7, 2)", r"Max\left(7, 2 \right)"),
        ("mIn(7, 2)", "Min(7, 2)", r"Min\left(7, 2 \right)"),
        ("erf(a)", "erf(a)", r"\operatorname{erf}\left(a \right)"),
        ("psi(a)", "psi(a)", r"\psi\left(a \right)"),
        (
            "polygamma(1, b)",
            "polygamma(1, b)",
            r"\psi_{1}\left(b \right)",
        ),
        ("beta(a, b)", "beta(a, b)", r"\Beta \left( a, b \right)"),
        (
            "beta(a, b, a)",
            "beta(a, b, a)",
            r"\Beta \left( a, b, a \right)",
        ),
        (
            "ibeta(a, b, a)",
            "betaRegularized(a, b, a)",
            r"\operatorname{I} \left( a, b, a \right)",
        ),
        (
            "betaRegularized(a, b, a)",
            "betaRegularized(a, b, a)",
            r"\operatorname{I} \left( a, b, a \right)",
        ),
        ("gamma(a, b)", "gamma(a, b)", r" \gamma \left( a, b \right)"),
        (
            "gammaRegularized(a, b)",
            "gammaRegularized(a, b)",
            r"\operatorname{P} \left( a, b \right)",
        ),
        ("Dirac(a)", "Dirac(a)", r" Dirac \left( a \right)"),
        // `Dirac(x, t)` does not read its second argument
        ("Dirac(a, b)", "Dirac(a)", r" Dirac \left( a \right)"),
        (
            "Heaviside(a)",
            "Heaviside(a)",
            r" Heaviside \left( a \right)",
        ),
        (
            "sinIntegral(a)",
            "sinIntegral(a)",
            r"\operatorname{Si} \left( a \right)",
        ),
        (
            "cosIntegral(a)",
            "cosIntegral(a)",
            r"\operatorname{Ci} \left( a \right)",
        ),
        (
            "expIntegral(a)",
            "expIntegral(a)",
            r"\operatorname{Ei} \left( a \right)",
        ),
        (
            "erf(a)^2",
            "(erf(a))²",
            r"\left(\operatorname{erf}\left(a \right) \right)^{2}",
        ),
        (
            "2 erf(a)",
            "2erf(a)",
            r"2 \; \operatorname{erf}\left(a \right)",
        ),
        (
            "polygamma(1, a)^2",
            "(polygamma(1, a))²",
            r"\left(\psi_{1}\left(a \right) \right)^{2}",
        ),
        (
            "ncr(b, a)^2",
            "(nCr(b, a))²",
            r"\left(\operatorname{nCr} \left( b, a \right) \right)^{2}",
        ),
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
    // the value forms: an angle in degrees, and the delta
    for (source, value) in [
        ("asind(a)", "30°"),
        ("atan2d(a, a)", "45°"),
        ("Dirac(0)", "∞"),
    ] {
        let t = script::exec(&mut c, &format!("t = Text({source}, true)"))
            .unwrap()
            .unwrap();
        assert_eq!(c.text(t), Some(value), "{source}");
    }
}

// A name shadowed by an object or a user function: the object of exactly
// that name wins, a user function takes its first argument, and the same
// command in another case is the command.
#[test]
fn shadowed_command_names_print_as_the_reference_does() {
    let mut c = script::load("a = 0.5\nb = 2\nmod = 3\nncr = 7\nNCR = 2\n").unwrap();
    for (source, plain, latex) in [
        ("mod(5)", "mod * 5", r"mod \cdot 5"),
        ("mod(a)", "mod a", r"mod \; a"),
        ("ncr(a, b)", "ncr (a, b)", r"ncr \; \left(a,\;b \right)"),
        ("NCR(a, b)", "NCR (a, b)", r"NCR \; \left(a,\;b \right)"),
        // no object of that name: the command
        (
            "Ncr(a, b)",
            "nCr(a, b)",
            r"\operatorname{nCr} \left( a, b \right)",
        ),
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
    script::exec(&mut c, "Mod(x) = x^2").unwrap();
    for (source, plain) in [
        ("Mod(b)", "Mod(b)"),
        ("Mod(b, a)", "Mod(b)"),
        ("mod(b, a)", "mod (b, a)"),
        ("MAX(b, a)", "Max(b, a)"),
    ] {
        let t = script::exec(&mut c, &format!("t = Text({source}, false)"))
            .unwrap()
            .unwrap();
        assert_eq!(c.text(t), Some(plain), "{source}");
    }
}
