use super::glued::{move_formula, split_cell_products};
use super::Address;
use crate::script::load;
use crate::Construction;

fn sheet() -> Construction {
    load("B1 = 2\nC1 = 3\nk = 4\nk_1 = 5\nf(x) = x^2\nkB = 1").unwrap()
}

fn split(cases: &[(&str, &str)]) {
    let c = sheet();
    for (formula, split) in cases {
        assert_eq!(split_cell_products(&c, formula), *split, "{formula}");
    }
}

#[test]
fn a_copied_formula_names_every_cell_of_a_glued_product() {
    split(&[
        ("x^2+B1C1y^2=25", "x^2+B1 C1 y^2=25"),
        ("x^2+$B$1$C$1y^2=25", "x^2+B1 C1 y^2=25"),
        ("x^2+$B1C$1y^2=25", "x^2+B1 C1 y^2=25"),
        ("x^2+k$B$1y^2=25", "x^2+k B1 y^2=25"),
        ("y=k_1B1x", "y=k_1 B1 x"),
        ("B1k2x", "B1 k 2 x"),
        ("fB1", "f B1"),
        // A reference on its own keeps its anchors.
        ("k*$B$1*x^2+y^2=25", "k*$B$1*x^2+y^2=25"),
        ("y^2=k $B$1 x+$C$1", "y^2=k $B$1 x+$C$1"),
        // Other names, calls, cells that are none and texts.
        ("x^2+kky^2=25", "x^2+kky^2=25"),
        ("kB+B1", "kB+B1"),
        ("B1D1x", "B1D1x"),
        ("B1(x)^2", "B1(x)^2"),
        ("cosB1sin(C1)", "cosB1sin(C1)"),
        ("\"B1C1\" + B1C1", "\"B1C1\" + B1 C1"),
    ]);
}

/// The shapes are those that the definitions of `spreadsheet-splitcells` and
/// `spreadsheet-splitfunctions` print.
#[test]
fn a_glued_product_keeps_its_place_as_one_operand() {
    split(&[
        // a divisor and an exponent, also behind a sign
        ("60/B1C1", "60/(B1 C1)"),
        ("x^2+B1/C1y^2=25", "x^2+B1/(C1 y^2)=25"),
        ("60/B1C1^-2!+1", "60/(B1 C1^-2!)+1"),
        ("60/B1C1^(k+1) x", "60/(B1 C1^(k+1)) x"),
        ("60/-B1C1", "60/-(B1 C1)"),
        ("60/--B1C1^2", "60/--(B1 C1^2)"),
        ("60 / + B1C1 C1", "60 / + (B1 C1) C1"),
        ("2^B1C1", "2^(B1 C1)"),
        ("2^B1C1^2", "2^(B1 C1^2)"),
        ("e^-kB1", "e^-(k B1)"),
        ("2^-B1C1^2", "2^-(B1 C1)^2"),
        ("2^-B1C1!", "2^-(B1 C1!)"),
        ("60/B1C1^kB1", "60/(B1 C1^(k B1))"),
        ("2^B1C1^-B1C1^2", "2^(B1 C1^-(B1 C1)^2)"),
        // a sum and a product need no brackets
        ("k-B1C1", "k-B1 C1"),
        ("k*B1C1", "k*B1 C1"),
        ("-B1C1^2", "-B1 C1^2"),
        ("B1C1/2", "(B1 C1)/2"),
        ("k B1C1^2/C1", "k (B1 C1^2)/C1"),
        ("k²B1C1/2", "k² (B1 C1)/2"),
        ("B1C1!^2", "(B1 C1!)^2"),
        // the operand of a function without brackets
        ("sin B1C1", "sin (B1 C1)"),
        ("sin B1C1^2/k C1", "sin (B1 C1^2)/k C1"),
        ("k sin^2 B1C1", "k sin^2 (B1 C1)"),
        ("sin²B1C1", "sin² (B1 C1)"),
        ("sinh^-1 B1C1!^2", "sinh^-1 ((B1 C1!)^2)"),
        ("sin 2B1C1", "sin 2B1 C1"),
        ("log_{2} B1C1^2", "log_{2} (B1 C1^2)"),
        ("sin k B1C1", "sin k B1 C1"),
        // a root takes all but the last factor
        ("√B1C1", "√B1 C1"),
        ("√kB1C1", "√(k B1) C1"),
        ("√B1C1!", "(√B1 C1)!"),
        ("60/√B1C1^2", "60/(√B1 C1)^2"),
        ("sin √B1C1", "sin (√B1 C1)"),
    ]);
}

#[test]
fn a_function_in_a_glued_name_gets_its_brackets() {
    split(&[
        ("sinB1", "sin(B1)"),
        ("60/sinB1C1", "60/sin(B1 C1)"),
        ("sinB1^2", "sin(B1^2)"),
        ("sinB1!^2", "sin(B1!)^2"),
        ("2^-sinB1^2", "2^-sin(B1)^2"),
        ("√sinB1!", "√sin(B1)!"),
        ("sincosB1^2", "sin(cos(B1)^2)"),
        ("2sinB1°", "2sin(B1°)"),
        ("60/sinB1°", "60/sin(B1)°"),
        ("cosB1sinC1", "cos(B1 sin(C1))"),
        ("B1sinC1^2", "B1 sin(C1)^2"),
        ("√B1C1sinC1", "√(B1 C1) sin(C1)"),
        ("asinB1", "asin(B1)"),
        // calls that end with a function
        ("B1sin(C1)", "B1 sin(C1)"),
        ("60/B1sin(C1)^2", "60/(B1 sin(C1)^2)"),
        ("√B1sin(C1)^2", "(√B1 sin(C1))^2"),
        ("$B$1sin(C1)", "B1 sin(C1)"),
        ("B1sin C1B1", "B1 sin (C1 B1)"),
        ("B1sin^2 C1B1", "B1 sin^2 (C1 B1)"),
        ("60/B1sinC1(k)", "60/(B1 sin(C1 (k)))"),
        // `makeSplitCommand`: the operand behind belongs to the argument
        ("B1sinC1 k", "B1 sin(C1 k)"),
        ("B1sinC1 kC1/B1C1 k", "B1 sin(C1 (k C1)/(B1 C1)) k"),
        ("ksincosB1 k", "k sin(cos(B1 k))"),
        ("-B1sinC1^2 k", "-B1 sin^2 (C1 k)"),
        ("B1sinC1°", "B1 sin(C1°)"),
        ("60/B1sinC1 k", "60/(B1 sin(C1)) k"),
        ("√B1sinC1 k", "√B1 sin(C1) k"),
        ("sinB1 k", "sin(B1) k"),
    ]);
}

#[test]
fn a_copied_inverse_function_gives_a_number() {
    split(&[
        ("sin^-1(B1)", "asin (B1)"),
        ("sin^-1 (B1)", "asin (B1)"),
        ("cos⁻¹(B1)/2", "acos(B1)/2"),
        ("tan^-1 B1C1", "atan (B1 C1)"),
        ("2atand(B1)", "2atan(B1)"),
        ("atanB1", "atan(B1)"),
        ("sin^-2(B1)+cosh^-1(B1)", "sin^-2(B1)+cosh^-1(B1)"),
    ]);
}

#[test]
fn a_glued_name_reads_the_variables_of_its_command() {
    split(&[
        ("Sequence(jB1, j, 1, 3)", "Sequence(j B1, j, 1, 3)"),
        ("Sequence(jB1) + jB1", "Sequence(jB1) + jB1"),
        (
            "Zip(abB1, a, {1, 2}, b, {3, 4})",
            "Zip(a b B1, a, {1, 2}, b, {3, 4})",
        ),
        (
            "Sequence(Sequence(jnB1, j, 1, 2), n, 1, C1B1)",
            "Sequence(Sequence(j n B1, j, 1, 2), n, 1, C1 B1)",
        ),
        ("g(u, v) = uB1+vC1", "g(u, v) = u B1+v C1"),
    ]);
}

#[test]
fn a_formula_follows_the_cells_it_reads_to_their_new_places() {
    let c = sheet();
    let down = |cell: Address| {
        Some(Address {
            row: cell.row + 1,
            ..cell
        })
    };
    for (formula, moved) in [
        ("x^2+B1C1y^2=25", "x^2+B2 C2 y^2=25"),
        ("y=$B$1x", "y=B2 x"),
        ("e^-kB1", "e^-(k B2)"),
        // A move keeps the object, and its degrees with it.
        ("asinB1", "asind(B2)"),
        ("B1atan(C1)", "B2 atand(C2)"),
        // Nothing here moves.
        ("kkx + asink", "kkx + asink"),
    ] {
        assert_eq!(move_formula(&c, formula, &down).unwrap(), moved);
    }
    let still = |_: Address| None;
    assert_eq!(move_formula(&c, "60/-B1C1", &still).unwrap(), "60/-B1C1");
}

/// The text of a copy has the value of the formula it is made of.
#[test]
fn the_separate_factors_read_as_the_name_did() {
    let mut c = sheet();
    for formula in [
        "e^-kB1",
        "2^-B1C1^2",
        "2^B1C1^2",
        "60/--B1C1^2",
        "60/√B1C1",
        "√kB1C1",
        "√B1C1!",
        "sin B1C1/2",
        "sin^2 B1C1!^2",
        "sin²B1C1/2",
        "sin √B1C1^2",
        "k-B1C1/C1",
        "B1C1!^2",
        "60/B1C1^kB1 k",
        "sinB1C1^2",
        "sinB1!^2",
        "2^-sinB1^2",
        "sincosB1^2",
        "2sinB1°",
        "60/sinB1°",
        "cosB1sinC1",
        "B1sinC1^2",
        "√B1C1sinC1",
        "B1sin(C1)^2",
        "60/B1sin(C1)",
        "√B1sin(C1)^2",
        "B1sin C1B1",
        "60/B1sinC1(k)",
        "B1sinC1 k",
        "ksincosB1 k",
        "B1sinC1 kC1/B1C1 k",
        "-B1sinC1^2 k",
        "B1sinC1°",
        "60/B1sinC1 k",
        "√B1sinC1 k",
        "Sum(jB1^2, j, 1, 3)",
        "B1C1^-1",
        "log_{2} B1C1^2/k",
        "3B1C1^2/k",
        "ln B1C1^2/B1C1",
        "B1C1/C1B1",
        "k²B1C1/2",
        "2^√B1C1^2",
    ] {
        let split = split_cell_products(&c, formula);
        assert_ne!(split, formula);
        let [name, copy] = [formula, &split].map(|source| {
            let id = crate::script::exec(&mut c, &format!("v = {source}"));
            let id = id.unwrap_or_else(|e| panic!("{source}: {e}")).unwrap();
            c.number(id).unwrap()
        });
        let agree = (name - copy).abs() <= 1e-12 * name.abs().max(1.0);
        assert!(
            agree && name.is_finite(),
            "{formula} {name}, {split} {copy}"
        );
    }
}
