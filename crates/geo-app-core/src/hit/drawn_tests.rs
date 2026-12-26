//! Hits of what the canvas draws: every branch of a curve.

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
