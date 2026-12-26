//! Hits of what the canvas draws: every branch of a curve, and no region that
//! the view never shows.

use super::*;
use crate::workbench::Workbench;
use geo_kernel::expr::work_done;
use geo_kernel::svg::View;

/// The square [-4, 4]^2 on 400 x 400 pixels.
fn view() -> ViewTransform {
    let view = View {
        xmin: -4.0,
        ymin: -4.0,
        xmax: 4.0,
        ymax: 4.0,
    };
    ViewTransform::new(view, 400.0, 400.0)
}

fn hits_at(wb: &Workbench, label: &str, (x, y): (f64, f64)) -> bool {
    let (c, t) = (wb.construction(), view());
    let id = c.id(label).unwrap();
    let p = t.world_to_screen(x, y);
    hit(c, id, &t, p, 3.0, &Reach::square(3.0)).is_some()
}

/// `then` runs on the workbench as it is, after a rename, after a deletion
/// that is undone, and on the opened file of it.
fn through_the_life_of(wb: &mut Workbench, label: &str, then: impl Fn(&Workbench, &str)) {
    wb.set_scripts_allowed(true);
    then(wb, label);
    wb.rename_object(label, "renamed").unwrap();
    then(wb, "renamed");
    assert!(wb.undo());
    then(wb, label);
    assert!(wb.delete(wb.construction().id(label).unwrap()));
    assert!(wb.construction().id(label).is_none());
    assert!(wb.undo());
    then(wb, label);
    let mut again = Workbench::default();
    let bytes = wb.export_ggb(None).unwrap();
    again.load_bytes(&bytes, "file.ggb").unwrap();
    then(&again, label);
}

#[test]
fn the_branches_of_a_curve_are_hit_and_not_its_pole() {
    let mut wb = Workbench::from_script("k = Curve(t, tan(t), t, -5, 5)").unwrap();
    through_the_life_of(&mut wb, "k", |wb, label| {
        let quarter = std::f64::consts::FRAC_PI_4;
        assert!(hits_at(wb, label, (quarter, 1.0)));
        assert!(hits_at(wb, label, (5.0 * quarter, 1.0)));
        assert!(!hits_at(wb, label, (2.0 * quarter, 0.5)));
    });
}

/// The plots of one query share an allowance; the curves after it are hit by
/// their samples.
#[test]
fn many_wild_curves_do_not_make_a_press_dear() {
    let mut script: Vec<String> = (1..200)
        .map(|i| format!("c{i} = Curve(t, sin({i} + 2000t) / 10 - 2, t, -3, 3)"))
        .collect();
    script.push("last = Curve(t, sin(2000t) / 10 + 2, t, -3, 3)".into());
    let wb = Workbench::from_script(&script.join("\n")).unwrap();
    let (c, t) = (wb.construction(), view());
    let press = |y| {
        let p = t.world_to_screen(1.0, y);
        let start = work_done();
        let found = pick(c, &t, p, &Reach::square(3.0), None, |_| true);
        (found, work_done() - start)
    };
    let (found, work) = press(2.0);
    assert_eq!(found, c.id("last"));
    // one plot of each would take more than ten million
    assert!((PLOT_HIT_WORK..2_000_000).contains(&work), "{work}");
    assert_eq!(press(0.0).0, None);
}

/// Regions the view never shows, though each holds at the point (1, 1).
const NEVER_SHOWN: [&str; 6] = [
    "sin(x y) > 0",
    "x^10 + y^10 < 9",
    "x == y",
    "x > 0 && x == y",
    "x > 0 && sin(x y) > 0",
    "x > 0 && true",
];

fn is_painted(wb: &Workbench, label: &str) -> bool {
    let c = wb.construction();
    let id = c.id(label).unwrap();
    let frame = frame_of(&view());
    let drawing = geo_kernel::plot::inequality::draw(c, id, &frame);
    let borders = geo_kernel::plot::inequality::planar_borders(c, id, &frame);
    let svg = geo_kernel::svg::render(c, view().view(), 400, 400);
    let painted = svg.contains(r#"class="inequality""#);
    assert_eq!(painted, !drawing.fill.is_empty(), "{label}");
    assert!(painted || borders.is_empty(), "{label}");
    painted
}

#[test]
fn a_region_that_is_never_shown_is_not_hit_and_stays_so() {
    for region in NEVER_SHOWN {
        let mut wb = Workbench::from_script(&format!("r(x, y) = {region}")).unwrap();
        through_the_life_of(&mut wb, "r", |wb, label| {
            assert!(!hits_at(wb, label, (1.0, 1.0)), "{region}");
            assert!(!is_painted(wb, label), "{region}");
            let id = wb.construction().id(label).unwrap();
            assert!(!wb.is_euclidian_visible(id), "{region}");
        });
    }
    let mut wb = Workbench::from_script("r(x, y) = x + e^y > 1").unwrap();
    through_the_life_of(&mut wb, "r", |wb, label| {
        assert!(hits_at(wb, label, (1.0, 1.0)));
        assert!(is_painted(wb, label));
        let id = wb.construction().id(label).unwrap();
        assert!(wb.is_euclidian_visible(id));
    });
}

/// The reference reads these numbers, so it draws the regions.
#[test]
fn a_region_with_a_factor_from_elsewhere_stays_shown() {
    for number in [
        "random()",
        "RandomBetween(1, 2)",
        "f(1)",
        "g(1)",
        "p(1)",
        "x(A)",
        "L(1)",
        "Element(L, 1)",
        "Sum(L)",
        "Length(L)",
        "Distance(A, B)",
        "a b",
    ] {
        let wb = Workbench::from_script(&format!(
            "A = (1, 1)
B = (0, 0)
L = {{1, 2}}
a = 2
b = 3
f(x) = x
g(x) = sin(x) + random()
p = RandomPolynomial(1, 1, 9)
r(x, y) = y + 9 > sin(x) - 5 {number}"
        ))
        .unwrap();
        let c = wb.construction();
        assert!(c.draws_inequality(c.id("r").unwrap()), "{number}");
    }
}

/// The object itself is not hidden: its file says that it is shown.
#[test]
fn a_region_that_is_never_shown_is_saved_as_shown() {
    for condition in [None, Some("true"), Some("1 > 2")] {
        let mut wb = Workbench::from_script("r(x, y) = sin(x y) > 0").unwrap();
        wb.set_scripts_allowed(true);
        if let Some(condition) = condition {
            wb.run_command(&format!("SetConditionToShowObject(r, {condition})"))
                .unwrap();
        }
        let bytes = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        let element = &xml[xml.find(r#"label="r""#).unwrap()..];
        let element = &element[..element.find("</element>").unwrap()];
        assert!(element.contains(r#"<show object="true""#), "{element}");
    }
}

/// Which regions the reference shows, from recordings of it.
#[test]
fn the_view_shows_the_regions_that_the_reference_shows() {
    let given = "s(x, y) = sin(x y) > 0
t(x, y) = x^10 + y^10 < 1
u(x, y) = x^2 + y^2 < 4
v(x, y) = s(x, y) || x > 1
w(x, y) = y + sin(x)
i(x) = x
j(x) = sin(x) > 0
k(x) = x > 1
g(x) = x^3
a = 0
n = 4
o = 10";
    let shown = [
        // the bodies of the called functions take the place of the calls
        "u(x, y) && x > 0",
        "u(x - 1, 2y) || x < -3",
        "k(x)",
        "k(x y) && y > 0",
        "w(x, y) > 0",
        "w(y, x) + 1 > 0",
        "sin(y) > i(x)",
        "g'(x) < y^2",
        "a x^9 + y^4 < 1",
        "a x^4 + x^2 + y^2 < 1",
        "a x^10 + x + y < 1",
        "a y + x^10 < 1",
        "x^n + y^n < 5",
        "y > 2 random() sin(x) - 1",
        "random() y > sin(x)",
        "x^2 + y^4 < 5 random()",
        "x^12 < 1",
        "x^12 < y",
        "1 / x > y",
        "abs(x) < 2",
        "abs(x) < abs(y)",
        "(x > 0) != (y > 0)",
        "x > 0 && 2 > 1",
        "If(x > 0, y > 0)",
        "Sum(x^k, k, 1, 3) < y^2",
    ];
    let hidden = [
        "s(x, y)",
        "s(y, x)",
        "s(x, y) && x > 0",
        "x > 0 && !s(x, y)",
        "t(x, y) && x > 0",
        "v(x, y) && x > 0",
        "j(x) && y > 0",
        // a term counts for the degree while a slider makes it 0
        "a x^10 + y^4 < 1",
        "a x^10 + x^2 + y^2 < 1",
        "a y^10 + x^4 + y^2 < 1",
        "a y^3 + x^10 < 1",
        "a y > sin(x)",
        "x^o + y^o < 5",
        // no value of the number gives these a border
        "sin(x y) > 5 random()",
        "5 random() sin(x y) > 0",
        "sin(x y) / random() > 0",
        "random() x^10 + y^10 < 5",
        "x^12 < y^2",
        "y / x > 1",
        "sin(x) > 0",
        "abs(x) + abs(y) < 2",
        "(x > 0) == (sin(x y) > 0)",
        "If(x > 0, y > 0, y < 0)",
        "(x, y) ∈ {(1, 1), (0, 0)}",
        "IsDefined(sin(x y))",
    ];
    let shown = shown.iter().map(|region| (region, true));
    for (region, shown) in shown.chain(hidden.iter().map(|region| (region, false))) {
        let wb = Workbench::from_script(&format!("{given}\nr(x, y) = {region}")).unwrap();
        let c = wb.construction();
        assert_eq!(c.draws_inequality(c.id("r").unwrap()), shown, "{region}");
    }
}

/// The regions of one query share an allowance that hundreds of them fit in.
#[test]
fn no_hidden_region_of_many_is_hit() {
    let script: Vec<String> = (0..300)
        .map(|i| format!("r{i}(x, y) = sin(x y) > {i} / 1000"))
        .collect();
    let wb = Workbench::from_script(&script.join("\n")).unwrap();
    let t = view();
    let p = t.world_to_screen(1.0, 1.0);
    let found = pick(wb.construction(), &t, p, &Reach::square(3.0), None, |_| {
        true
    });
    assert_eq!(found, None);
}

/// `y^2 = 1` and the graphs, each on a border of the square.
#[test]
fn a_line_on_the_border_of_the_square_is_hit() {
    for (script, below) in [
        ("k: y^2 = 1", 150.0),
        ("k: x y = 0", 200.0),
        ("k: y = 1", 150.0),
        ("k(x) = 1", 150.0),
        ("k(x) = floor(x)", 150.0),
    ] {
        let wb = Workbench::from_script(script).unwrap();
        let k = wb.construction().id("k").unwrap();
        for x in 260..290 {
            let hit = |y| {
                let p = (f64::from(x), y);
                hit(wb.construction(), k, &view(), p, 3.0, &Reach::square(3.0)).is_some()
            };
            assert!(hit(below - 3.0) && hit(below + 3.0), "{script}");
            assert!(!hit(below - 3.01) && !hit(below + 3.01), "{script}");
        }
    }
}

/// The first member of the list gives the default opacity, here none.
#[test]
fn a_polygon_of_a_filled_list_is_hit_inside_after_its_file_is_opened() {
    let script = "L = Join(Sequence(Circle((-3, n), 1), n, 0, 0), \
        Sequence(Polygon((0, n - 3), (3, n - 3), (1, n - 1)), n, 0, 0))";
    let mut wb = Workbench::from_script(script).unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetFilling(L, 0.5)").unwrap();
    through_the_life_of(&mut wb, "L", |wb, label| {
        assert!(hits_at(wb, label, (1.2, -2.4)));
    });
    wb.run_command("SetFilling(L, 0)").unwrap();
    assert!(!hits_at(&wb, "L", (1.2, -2.4)));
    assert!(hits_at(&wb, "L", (1.2, -3.0)));
}

/// The stroke of a slanted segment, 3.25 pixels wide on each side.
#[test]
fn a_slanted_stroke_is_hit_as_far_as_it_is_drawn() {
    for shape in [
        "PolyLine((-2, -2), (2, 2))",
        "Curve(t, t, t, -2, 2)",
        "PenStroke((-2, -2), (0, 0), (2, 2))",
    ] {
        let mut wb = Workbench::from_script(&format!("k = {shape}")).unwrap();
        wb.set_scripts_allowed(true);
        wb.run_command("SetLineThickness(k, 13)").unwrap();
        let k = wb.construction().id("k").unwrap();
        let hit = |dx| {
            let p = (200.0 + dx, 200.0);
            hit(wb.construction(), k, &view(), p, 3.0, &Reach::square(3.0)).is_some()
        };
        assert!(hit(10.5) && hit(-10.5), "{shape}");
        assert!(!hit(10.7) && !hit(-10.7), "{shape}");
    }
}

/// `DrawLocus.hit` asks for the filling before the stroke, and tests a filled
/// locus without its stroke.
#[test]
fn a_filled_locus_is_hit_without_its_stroke() {
    let script = "o = Circle((0, 0), 2)\nP = Point(o)\nM = Midpoint(P, (0, 0))\nk = Locus(M, P)";
    for thickness in [0, 13] {
        let mut c = geo_kernel::script::load(script).unwrap();
        let k = c.id("k").unwrap();
        let mut look = c.appearance(k).clone();
        look.fill_opacity = Some(0.5);
        c.set_appearance(k, look).unwrap();
        let mut style = c.drawing_style(k);
        style.line_thickness = thickness;
        c.set_drawing_style(k, style);
        // the locus is the unit circle, 50 pixels around (200, 200)
        let hit = |x| hit(&c, k, &view(), (x, 200.0), 3.0, &Reach::square(3.0)).is_some();
        assert!(hit(252.9) && !hit(253.2), "{thickness}");
    }
}

/// The reference stamps a point where the path of a curve has no length.
#[test]
fn a_curve_that_is_one_point_is_hit() {
    for curve in [
        "n = 0\nk = Curve(1 + n t, 2, t, 0, 1)",
        "k = Curve(1 + t / 10^6, 2, t, 0, 1)",
        "g = Curve(0, 2, t, 0, 1)\nk = Translate({g}, Vector((1, 0)))",
    ] {
        let mut wb = Workbench::from_script(curve).unwrap();
        through_the_life_of(&mut wb, "k", |wb, label| {
            assert!(hits_at(wb, label, (1.0, 2.0)), "{curve}");
            assert!(hits_at(wb, label, (1.05, 2.05)), "{curve}");
            assert!(!hits_at(wb, label, (1.2, 2.0)), "{curve}");
        });
    }
}
