use super::Workbench;

/// The length of everything the rows hold for one line with `n - 1` outputs.
fn size_of_rows(n: usize) -> usize {
    let mut wb = Workbench::from_script(&format!(
        "O = (0, 0)\nk = Circle(O, 1)\nvertices = Sequence((j/{}, 0), j, 1, {n})\n\
         p = PolyLine(vertices)\nq = IntersectPath(p, k)",
        n + 1
    ))
    .unwrap();
    assert_eq!(wb.rows().len(), n + 3);
    wb.rows().iter().map(|row| format!("{row:?}").len()).sum()
}

#[test]
fn rows_of_one_line_do_not_grow_with_the_square_of_its_outputs() {
    let (once, twice) = (size_of_rows(400), size_of_rows(800));
    assert!(twice < 3 * once, "{once} became {twice}");
}
