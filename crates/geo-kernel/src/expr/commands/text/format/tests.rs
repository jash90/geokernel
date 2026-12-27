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

// The value strings of `toValueString` in other templates. Every expected
// string is a verified pair of the reference's tests (`file:line`).
mod value_templates {
    use crate::kernel::text::ValueTemplate;
    use crate::{script, Construction};

    fn shown(c: &Construction, label: &str, template: ValueTemplate) -> Option<String> {
        c.template_value_string(c.id(label).unwrap(), template)
    }

    fn xml(source: &str, label: &str) -> Option<String> {
        shown(&script::load(source).unwrap(), label, ValueTemplate::Xml)
    }

    // ArithmeticTest:505, CommandsTest:3739, ArithmeticTest:581
    #[test]
    fn xml_brackets_every_product_and_power() {
        assert_eq!(xml("g(x) = -x^3", "g").as_deref(), Some("(-x^(3))"));
        assert_eq!(
            xml("flat(x) = 2.00011sin(x/2) - x", "flat").as_deref(),
            Some("(2.00011 * sin(x / 2)) - x")
        );
        assert_eq!(
            xml("f(x) = If(x/abs(x) < 0, 1, 2)", "f").as_deref(),
            Some("If[x / abs(x) < 0, 1, 2]")
        );
    }

    // CommandsTest:96, 100, 101, 105, 128 (`AlgoPolynomialDivision`)
    #[test]
    fn xml_polynomial_division_prints_its_terms() {
        let c = script::load(
            "f = Div(x^4 - 3x^2 + x - 4, x + 1)\n\
             h = Div(x^4 - 3x^2 + x - 4, x^5)\n\
             p = Mod(x^4 - 3x^2 + x - 4, x^5)\n\
             r = Mod(x^4 - 3x^2 + x - 4, x^2 + x + 1)\n\
             q = Div(2x + 2, 0x + 2)",
        )
        .unwrap();
        for (label, expected) in [
            ("f", "x^(3) - x^(2) - (2 * x) + 3"),
            ("h", "0"),
            ("p", "x^(4) - (3 * x^(2)) + x - 4"),
            ("r", "(5 * x) - 1"),
            ("q", "x + 1"),
        ] {
            assert_eq!(
                shown(&c, label, ValueTemplate::Xml).as_deref(),
                Some(expected),
                "{label}"
            );
        }
    }

    // TranslateTest:27: the continuations of `If` print as one command
    #[test]
    fn xml_if_list_prints_flat() {
        assert_eq!(
            xml("k = 1\nf(x) = If(0 < x < k, 2 + x, 1 < x < 2, -1)", "f").as_deref(),
            Some("If[0 < x < 1, 2 + x, 1 < x < 2, -1]")
        );
    }

    // CommandsTest:2950, 2962: the numeric algorithms print their input
    #[test]
    fn xml_numeric_function_commands_print_their_definition() {
        assert_eq!(
            xml("f = NIntegral(x^2)", "f").as_deref(),
            Some("NIntegral[x^(2)]")
        );
        assert_eq!(
            xml("ni(x) = NInvert(sin(x))", "ni").as_deref(),
            Some("NInvert[sin(x)]")
        );
    }

    // CommandsTest:4356 (`FunctionFold`)
    #[test]
    fn xml_sum_of_a_function_adds_its_terms() {
        assert_eq!(
            xml("p = Sum(x^k, k, 1, 5)", "p").as_deref(),
            Some("x^(1) + x^(2) + x^(3) + x^(4) + x^(5)")
        );
    }

    // CommandsIn2DAppTest:44, FractionTest:39
    #[test]
    fn test_and_algebra_templates() {
        let c = script::load(concat!(
            "f = OrthogonalLine((0, 0), x = y)\n",
            "fracPower(x) = (3/2)^x\n",
            "wave(x) = If(x > 0, pi*x, 0)",
        ))
        .unwrap();
        assert_eq!(
            shown(&c, "f", ValueTemplate::Test).as_deref(),
            Some("x + y = 0")
        );
        assert_eq!(
            shown(&c, "fracPower", ValueTemplate::Algebra).as_deref(),
            Some("(3 / 2)^x")
        );
        assert_eq!(
            shown(&c, "fracPower", ValueTemplate::Test).as_deref(),
            Some("(3 / 2)^(x)")
        );
        assert_eq!(
            shown(&c, "wave", ValueTemplate::Test).as_deref(),
            Some("If(x > 0, π * x, 0)")
        );
        assert_eq!(shown(&c, "f", ValueTemplate::Algebra), None);
    }

    // CommandsTest:2988, 2991, ArithmeticTest:175, 176 (`Kernel.format(BigDecimal)`)
    /// The supplementary pairs `golden/t-pairs/xmlnumbers.jsonl`: a whole
    /// literal prints its exact value, a power of ten or a wrapped fraction
    /// (`250.0`) and a compound definition print the number.
    #[test]
    fn xml_whole_literals_print_their_exact_value() {
        let c = script::load(
            "a = 250\nb = 20\nc = -250\nd = 100\ne = 250.0\nf = 125 * 2\ng = a\nh = a + 0\nk = 1000",
        )
        .unwrap();
        for (label, expected) in [
            ("a", Some("2.5E+2")),
            ("b", Some("2E+1")),
            ("c", Some("-2.5E+2")),
            ("d", Some("100")),
            ("k", Some("1000")),
            ("e", None),
            ("f", None),
            ("g", Some("2.5E+2")),
            ("h", None),
        ] {
            assert_eq!(
                shown(&c, label, ValueTemplate::Xml).as_deref(),
                expected,
                "{label}"
            );
        }
    }

    #[test]
    fn xml_exact_decimals_print_fifteen_digits() {
        let c = script::load(
            "frac = 10/6\nfrac2 = -10/6\nb = round(6.740340335894E12, 5)\n\
             c = round(6.740340335894E10, 6)\nj = round(6.740340335894E10, -1)",
        )
        .unwrap();
        assert_eq!(
            shown(&c, "frac", ValueTemplate::Xml).as_deref(),
            Some("1.66666666666667")
        );
        assert_eq!(
            shown(&c, "frac2", ValueTemplate::Xml).as_deref(),
            Some("-1.66666666666667")
        );
        assert_eq!(
            shown(&c, "c", ValueTemplate::Xml).as_deref(),
            Some("67403403358.94")
        );
        // whole numbers print as their definition (ArithmeticTest:183)
        assert_eq!(shown(&c, "b", ValueTemplate::Xml), None);
        assert_eq!(shown(&c, "j", ValueTemplate::Xml), None);
    }

    #[test]
    fn equation_text_distinguishes_xml_from_the_algebra_view() {
        let c = script::load(
            "l = {1, 2, 3}\nn = 3\nd: x^n + Length(l) y = 1\nf: x + Length(l) y = 2\nh: x^2 + Length(l) y^2 = 9",
        ).unwrap();
        for (label, plain, file) in [
            ("d", "x^n + Length(l) y = 1", "x^(n) + (Length[l] * y) = 1"),
            ("f", "x + 3y = 2", "x + (3 * y) = 2"),
            ("h", "x² + 3y² = 9", "x^(2) + (3 * y^(2)) = 9"),
        ] {
            assert_eq!(
                c.formatted_equation(c.id(label).unwrap()).as_deref(),
                Some(plain)
            );
            assert_eq!(shown(&c, label, ValueTemplate::Xml).as_deref(), Some(file));
        }
    }

    // ArithmeticTest:516, 517, CommandsTest:516, 3568, 526, 896
    #[test]
    fn xml_equations_of_lines_and_conics() {
        let c = script::load(
            "ff: y = 3x + 2\ngg: y = 1\nl: y = 2x\ng = Ray((3, 1/3), Vector((1, 1)))\n\
             c: y = 2x^2\nk = Circle((1, 1), 42)",
        )
        .unwrap();
        for (label, expected) in [
            ("ff", "y = (3 * x) + 2"),
            ("gg", "y = 1"),
            ("l", "y = (2 * x)"),
            ("g", "-x + y = -2.6666666666666665"),
            ("c", "y = (2 * x^(2))"),
            ("k", "(x - 1)² + (y - 1)² = 1764"),
        ] {
            assert_eq!(
                shown(&c, label, ValueTemplate::Xml).as_deref(),
                Some(expected),
                "{label}"
            );
        }
        // the test template prints lines only
        assert_eq!(shown(&c, "k", ValueTemplate::Test), None);
    }

    // ArithmeticTest:716, RedefineTest:308; `exp`, `divideString` and
    // `formatRaw` as `ExpressionSerializer` and `Kernel` print them in the
    // XML string type
    #[test]
    fn xml_sums_quotients_and_special_numbers() {
        assert_eq!(xml("f(x) = x - 0", "f").as_deref(), Some("x - 0"));
        assert_eq!(
            xml("f(x) = If(x == 0, 1, ?)", "f").as_deref(),
            Some("If[x ≟ 0, 1, NaN]")
        );
        assert_eq!(xml("f(x) = exp(x)", "f").as_deref(), Some("exp(x)"));
        assert_eq!(
            xml("f(x) = x / (x + 1)", "f").as_deref(),
            Some("x / (x + 1)")
        );
        assert_eq!(
            xml("f(x) = (x + 1) / x", "f").as_deref(),
            Some("(x + 1) / x")
        );
        let number = super::super::xml_number;
        assert_eq!(number(f64::NAN), "NaN");
        assert_eq!(number(f64::INFINITY), "Infinity");
        assert_eq!(number(f64::NEG_INFINITY), "-Infinity");
        assert_eq!(number(3.0), "3");
        assert_eq!(number(0.1), "0.1");
    }

    #[test]
    fn xml_values_of_points_angles_and_measures() {
        let c = script::load(
            "A = (0, 0)\nB = (1, 1)\ns = Segment(A, B)\nα = 45°\nq = true\nr = {A, B, q}",
        )
        .unwrap();
        for (label, wanted) in [
            ("B", "(1, 1)"),
            ("s", "1.4142135623730951"),
            ("α", "45*°"),
            ("r", "{(0, 0), (1, 1), true}"),
        ] {
            assert_eq!(
                shown(&c, label, ValueTemplate::Xml).as_deref(),
                Some(wanted)
            );
        }
    }

    // `BigDecimal.toString` after `setScale` and `stripTrailingZeros`
    #[test]
    fn xml_decimal_follows_big_decimal_to_string() {
        let text =
            |s: &str| super::super::xml_decimal(&crate::expr::decimal::Dec::parse(s).unwrap());
        assert_eq!(text("0.000012345"), "0.000012345");
        assert_eq!(text("0.00000015"), "1.5E-7");
        assert_eq!(text("1234.5"), "1234.5");
        assert_eq!(text("-0.5"), "-0.5");
        assert_eq!(text("1000"), "1000");
        assert_eq!(text("1200"), "1.2E+3");
    }
}

#[test]
fn formula_text_of_a_single_condition_preserves_the_branch_and_domain() {
    let c = script::load(
        "P=(0,2)\ng(x)=x^2\nf(x)=If(x>=0,x(P)+g(x))\na=FormulaText(f)\nb=FormulaText(f,false)\nc=FormulaText(f,true,true)\nh(t)=If(t>2,t+3)\nd=FormulaText(h)\ne1=Text(h)\nu=FormulaText(If(x>0,x^2))",
    ).unwrap();
    let text = |name| c.text(c.id(name).unwrap()).unwrap();
    assert_eq!(text("a"), r"0 + x^{2}, \;\;\;\; \left(x \geq 0 \right)");
    assert_eq!(
        text("b"),
        r" x \left( P \right) + x^{2}, \;\;\;\; \left(x \geq 0 \right)"
    );
    assert_eq!(
        text("c"),
        r"f\left(x \right)\, = \,0 + x^{2}, \;\;\;\; \left(x \geq 0 \right)"
    );
    assert_eq!(text("d"), r"t + 3, \;\;\;\; \left(t > 2 \right)");
    assert_eq!(text("e1"), "If(t > 2, t + 3)");
    assert_eq!(text("u"), r"x^{2}, \;\;\;\; \left(x > 0 \right)");
}

#[test]
fn conditional_text_does_not_expand_only_the_defined_derivative() {
    let c = script::load(
        "f(t)=If(t>=0,t+3)\ng(t)=t^2\nu=Derivative(f)\nv=Derivative(g)\n\
         w(t)=If(t>=0,sqrt(u(t)^2+v(t)^2))\na=FormulaText(w)\nb=Text(w)",
    )
    .unwrap();
    assert_eq!(
        c.text(c.id("a").unwrap()),
        Some(
            r"\sqrt{\left(u\left(t \right) \right)^{2} + \left(v\left(t \right) \right)^{2}}, \;\;\;\; \left(t \geq 0 \right)"
        )
    );
    assert_eq!(
        c.text(c.id("b").unwrap()),
        Some("If(t ≥ 0, sqrt((u(t))² + (v(t))²))")
    );
}
