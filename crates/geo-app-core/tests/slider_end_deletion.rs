//! A slider of the reference only listens to the objects at its ends
//! (`GeoNumeric.minMaxListeners`): when one is deleted, the slider stays with
//! the interval and the value it had, and so does all that reads it.

use geo_app_core::workbench::Workbench;
use geo_kernel::spreadsheet::Address;
use geo_kernel::Value;

/// The least end as typed: a number slider and an angle slider.
const ZEROS: [&str; 2] = ["0", "0°"];

fn document(lines: &[&str]) -> Workbench {
    let mut w = Workbench::default();
    w.set_scripts_allowed(true);
    run(&mut w, lines);
    w
}

fn run(w: &mut Workbench, lines: &[&str]) {
    for line in lines {
        w.run_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}

fn delete(w: &mut Workbench, label: &str) {
    let id = w.construction().id(label).expect(label);
    assert!(w.delete(id), "`{label}` was not deleted");
}

fn reopened(w: &Workbench) -> Workbench {
    let mut again = Workbench::default();
    let bytes = w.export_ggb(None).unwrap();
    assert_eq!(again.load_bytes(&bytes, "slider.ggb"), Ok(()));
    assert_eq!(again.file_import_losses(), (0, 0));
    again.set_scripts_allowed(true);
    again
}

fn value(w: &Workbench, label: &str) -> Option<f64> {
    let c = w.construction();
    match c.value(c.id(label)?) {
        Value::Number(value) => Some(value),
        _ => None,
    }
}

/// The slider, its interval and the number that reads it.
fn slider(w: &Workbench) -> (Option<f64>, [Option<f64>; 2], Option<f64>) {
    let c = w.construction();
    let ends = c
        .id("w")
        .map_or([None; 2], |id| c.slider_bounds(id))
        .map(|end| end.filter(|v| !v.is_nan()))
        .map(|end| end.map(|v| (v * 1e12).round() / 1e12));
    (value(w, "w"), ends, value(w, "d"))
}

fn stays(max: f64) -> (Option<f64>, [Option<f64>; 2], Option<f64>) {
    (Some(1.0), [Some(0.0), Some(max)], Some(2.0))
}

/// `Slider(least, greatest)` at 1 with a number that reads it.
fn at_one(before: &[&str], least: &str, greatest: &str) -> Workbench {
    let mut w = document(before);
    let line = format!("w = Slider({least}, {greatest})");
    run(&mut w, &[&line, "SetValue(w, 1)", "d = 2 w"]);
    w
}

/// What the deletion left stays through undo and redo, in a file and in the
/// moves after it, and a new object with the old name does not bind it.
fn check(mut w: Workbench, max: f64, case: &str) {
    assert_eq!(slider(&w), stays(max), "{case}");
    assert!(w.undo(), "{case}");
    assert!(w.construction().id("w").is_some(), "{case}");
    assert!(w.redo(), "{case}");
    assert_eq!(slider(&w), stays(max), "{case}: redo");
    let mut again = reopened(&w);
    assert_eq!(slider(&again), stays(max), "{case}: reopened");
    for w in [&mut w, &mut again] {
        run(w, &["k = 5", "SetValue(w, 50)"]);
        assert_eq!(value(w, "w"), Some(max), "{case}: the greatest end");
        run(w, &["SetValue(w, -50)"]);
        assert_eq!(value(w, "w"), Some(0.0), "{case}: the least end");
    }
}

#[test]
fn deleting_an_end_keeps_the_slider_and_its_readers() {
    for zero in ZEROS {
        let mut w = at_one(&["k = 2"], zero, "k");
        run(&mut w, &["A = (k, 1)"]);
        delete(&mut w, "k");
        assert!(w.construction().id("A").is_none());
        check(w, 2.0, zero);
        let mut w = at_one(&["k = 2"], zero, "k");
        run(&mut w, &["Delete(k)"]);
        check(w, 2.0, "Delete(k)");
    }
}

#[test]
fn the_other_end_of_the_slider_stays_live() {
    for zero in ZEROS {
        let least = format!("l = {zero}");
        let mut w = at_one(&[&least, "k = 2"], "l", "k");
        delete(&mut w, "k");
        run(&mut w, &["l = 0.5"]);
        assert_eq!(slider(&w).1, [Some(0.5), Some(2.0)]);
        run(&mut w, &["l = 0"]);
        let mut again = reopened(&w);
        for w in [&mut w, &mut again] {
            delete(w, "l");
            assert_eq!(slider(w), stays(2.0));
        }
        check(w, 2.0, zero);
        check(again, 2.0, zero);

        let mut w = at_one(&[&least, "k = 2"], "l", "k");
        assert!(w.delete_objects(&["l".into(), "k".into()], false));
        check(w, 2.0, "both ends at once");
    }
}

#[test]
fn an_end_that_goes_with_an_object_it_reads_keeps_its_value() {
    for zero in ZEROS {
        for (before, end, deleted, max) in [
            (&["k = 2"][..], "2 k", "k", 4.0),
            (&["B = (2, 0)", "k = x(B)"], "k", "B", 2.0),
            (&["B = (2, 0)"], "x(B)", "B", 2.0),
            (&["k = 2", "s = k + 1"], "s", "k", 3.0),
            (&["L = {1, 2, 3}"], "Length(L)", "L", 3.0),
            (&["k = Slider(0, 5)", "SetValue(k, 2)"], "k", "k", 2.0),
        ] {
            let mut w = at_one(before, zero, end);
            let mut again = reopened(&w);
            delete(&mut w, deleted);
            check(w, max, &format!("{zero} {end} {deleted}"));
            delete(&mut again, deleted);
            check(again, max, &format!("{zero} {end} {deleted}: reopened"));
        }
    }
}

#[test]
fn an_angle_at_an_end_stays_an_angle() {
    let mut w = document(&["a = 40°", "b = 90.123°", "w = Slider(a, b)", "d = w"]);
    let c = w.construction();
    let ends = c.slider_bounds(c.id("w").unwrap());
    assert!(w.delete_objects(&["a".into(), "b".into()], false));
    for w in [&w, &reopened(&w)] {
        let c = w.construction();
        let id = c.id("w").unwrap();
        assert_eq!(c.kind(id), geo_kernel::Kind::Angle);
        assert_eq!(c.slider_bounds(id), ends);
        assert_eq!(
            c.slider_bound_sources(id),
            [Some("40°".into()), Some("90.123°".into())]
        );
    }
}

#[test]
fn the_value_does_not_follow_the_history_of_the_end() {
    for zero in ZEROS {
        // The end cut the slider and moved on.
        let mut w = document(&["k = 2"]);
        run(&mut w, &[&format!("w = Slider({zero}, k)"), "d = 2 w"]);
        run(
            &mut w,
            &[&format!("v = Slider({zero}, w)"), "SetValue(w, 2)"],
        );
        run(&mut w, &["SetValue(v, 2)", "k = 1", "k = 3"]);
        assert_eq!((slider(&w), value(&w, "v")), (stays(3.0), Some(1.0)));
        delete(&mut w, "k");
        assert_eq!((slider(&w), value(&w, "v")), (stays(3.0), Some(1.0)));
        check(w, 3.0, zero);
    }
}

#[test]
fn a_number_typed_over_the_slider_leaves_it_a_slider() {
    for zero in ZEROS {
        let mut w = at_one(&["k = 2"], zero, "k");
        // The end is an object, so the slider is cut and its interval stays.
        run(&mut w, &["w = 7"]);
        assert_eq!(value(&w, "w"), Some(2.0));
        run(&mut w, &["w = 1"]);
        delete(&mut w, "k");
        check(w, 2.0, zero);
    }
    // The end is a number now: a greater one widens the interval.
    let mut w = at_one(&["k = 2"], "0", "k");
    delete(&mut w, "k");
    run(&mut w, &["w = 7"]);
    assert_eq!(slider(&w), (Some(7.0), [Some(0.0), Some(10.0)], Some(14.0)));
}

#[test]
fn a_slider_typed_again_keeps_its_end() {
    // The end reads the slider.
    let mut w = document(&["w = 1", "b = w + 1", "d = 2 w", "w = Slider(0, b)"]);
    assert_eq!(slider(&w), stays(2.0));
    delete(&mut w, "b");
    assert_eq!(slider(&w), stays(2.0));
    run(&mut w, &["SetValue(w, 50)"]);
    assert_eq!(value(&w, "w"), Some(2.0));
    for zero in ZEROS {
        // The end of the line before goes, or the one of the last line.
        for (deleted, max) in [("k", 3.0), ("m", 3.0)] {
            let mut w = at_one(&["k = 2", "m = 3"], zero, "k");
            run(&mut w, &[&format!("w = Slider({zero}, m)")]);
            run(&mut w, &["SetValue(w, 1)"]);
            delete(&mut w, deleted);
            check(w, max, &format!("{zero} without {deleted}"));
        }
    }
}

#[test]
fn a_line_keeps_the_outputs_it_made_with_an_earlier_end() {
    let mut w = document(&["A = (0, 0)", "B = (1, 0)", "k = 5"]);
    run(&mut w, &["n = Slider(3, k, 1)", "SetValue(n, 5)"]);
    run(&mut w, &["p = Polygon(A, B, n)", "k = 4"]);
    let labels = |w: &Workbench| {
        let c = w.construction();
        let labels = c.ids().map(|id| c.label(id).to_owned());
        labels.filter(|label| label != "k").collect::<Vec<_>>()
    };
    let made = labels(&w);
    delete(&mut w, "k");
    assert_eq!(labels(&w), made);
    for w in [&mut reopened(&w), &mut w] {
        run(w, &["SetValue(n, 9)"]);
        assert_eq!(value(w, "n"), Some(4.0));
    }
}

#[test]
fn an_undefined_end_leaves_the_slider_open() {
    let mut w = at_one(&["k = 2"], "0", "k");
    run(&mut w, &["k = ?"]);
    delete(&mut w, "k");
    for w in [&mut reopened(&w), &mut w] {
        run(w, &["SetValue(w, 5)"]);
        assert_eq!(value(w, "w"), Some(5.0));
    }
}

/// A command that reads geometry written in place is an end as any other: a
/// file keeps it, and it follows the point until the point goes.
#[test]
fn a_command_on_geometry_in_place_stays_an_end() {
    for zero in ZEROS {
        for end in ["Distance(A, (0, 0))", "Length(Segment((0, 0), A))"] {
            let mut w = at_one(&["A = (3, 4)"], zero, end);
            assert_eq!(slider(&w), stays(5.0), "{zero} {end}");
            let kind = w.construction().kind(w.construction().id("w").unwrap());
            let mut again = reopened(&w);
            for w in [&mut w, &mut again] {
                assert_eq!(slider(w), stays(5.0), "{zero} {end}: reopened");
                assert_eq!(
                    w.construction().kind(w.construction().id("w").unwrap()),
                    kind
                );
                run(w, &["SetCoords(A, 6, 8)"]);
                assert_eq!(slider(w), stays(10.0), "{zero} {end}: moved");
                delete(w, "A");
            }
            check(w, 10.0, end);
            check(again, 10.0, end);
        }
    }
}

/// `w12` is `w1 * 2` where the slider `w` is typed. A file sets the ends when
/// `w` is there as well.
#[test]
fn an_end_that_starts_with_the_name_of_the_slider_survives_a_file() {
    for zero in ZEROS {
        let mut w = at_one(&["w1 = 8"], zero, "w12");
        let mut again = reopened(&w);
        for w in [&mut reopened(&again), &mut again, &mut w] {
            assert_eq!(slider(w), stays(16.0), "{zero}");
            run(w, &["w1 = 3"]);
            assert_eq!(slider(w), stays(6.0), "{zero}");
        }
    }
}

/// A slider without a value stays without one when an undefined end goes, and
/// the next number is cut at the end that is left.
#[test]
fn a_slider_without_a_value_stays_without_one() {
    let check = |mut w: Workbench, deleted: &str, pushed: [f64; 2]| {
        let before = slider(&w);
        assert_eq!((before.0, before.2), (None, None), "{deleted}");
        delete(&mut w, deleted);
        assert_eq!(slider(&w), before, "{deleted}");
        assert!(w.undo() && slider(&w) == before, "{deleted}: undo");
        assert!(
            w.redo() && slider(&w) == before,
            "{deleted}: redo {:?} != {before:?}",
            slider(&w)
        );
        for mut w in [reopened(&w), w] {
            assert_eq!(slider(&w), before, "{deleted}: reopened");
            for (typed, value) in ["SetValue(w, 9)", "SetValue(w, -9)"].iter().zip(pushed) {
                run(&mut w, &[typed]);
                let after = (Some(value), before.1, Some(2.0 * value));
                assert_eq!(slider(&w), after, "{deleted}: {typed}");
                // A reversed pair (25..11) is undefined again when
                // Desktop reads the redo file, even after SetValue.
                let restored = match before.1 {
                    [Some(lo), Some(hi)] if lo > hi => before,
                    _ => after,
                };
                assert!(w.undo() && w.redo(), "{typed}");
                assert_eq!(slider(&w), restored, "{typed}");
            }
        }
    };
    for zero in ZEROS {
        for lost in [["k = -1", "k = ?"], ["w = ?", "k = ?"]] {
            let mut w = at_one(&["k = 2"], zero, "k");
            run(&mut w, &lost);
            check(w, "k", [9.0, 0.0]);
        }
    }
    // An end is a slider that is reversed itself.
    let ends = ["w = Slider(2 k + k^2, s)", "d = 2 w", "SetValue(k, 5)"];
    let mut w = document(&["k = Slider(3, 9)", "s = Slider(3 k, 10)"]);
    run(&mut w, &ends);
    check(w, "s", [35.0, 35.0]);
    let ends = ["d = 2 w", "v = Slider(3 w, w)", "SetValue(s, 5)"];
    let mut w = document(&["s = Slider(3, 12)", "w = Slider(s^2, 11)"]);
    run(&mut w, &ends);
    check(w, "s", [25.0, 25.0]);
}

/// A number typed over a slider sets the slider, also while an end has no
/// value: the interval comes back with the end, and the deletion of the end
/// leaves the number.
#[test]
fn a_number_typed_beside_an_undefined_end_sets_the_slider() {
    for zero in ZEROS {
        for (typed, set, cut) in [
            ("w = 9", Some(9.0), 4.0),
            ("w = 1", Some(1.0), 1.0),
            ("w = ?", None, 1.0),
        ] {
            let mut w = at_one(&["k = 2"], zero, "k");
            run(&mut w, &["k = ?", typed]);
            let state = (set, [Some(0.0), None], set.map(|v| 2.0 * v));
            assert_eq!(slider(&w), state, "{zero} {typed}");
            let mut again = document(&[]);
            let rejected = again.restore_text(&w.snapshot_text());
            assert!(rejected.is_ok_and(|lines| lines.is_empty()));
            run(&mut again, &["k = 4"]);
            let interval = [Some(0.0), Some(4.0)];
            assert_eq!(slider(&again), (Some(cut), interval, Some(2.0 * cut)));
            delete(&mut w, "k");
            assert_eq!(slider(&w), state, "{zero} {typed}: without k");
        }
        let mut w = at_one(&["k = 2"], zero, "k");
        run(&mut w, &["w = 1", "k = ?"]);
        delete(&mut w, "k");
        assert_eq!(slider(&w), (Some(1.0), [Some(0.0), None], Some(2.0)));
    }
}

/// The deletion of a slider takes the numbers typed over it: they set the
/// slider and made no object of their own.
#[test]
fn a_slider_goes_with_the_numbers_typed_over_it() {
    for zero in ZEROS {
        for typed in [
            &["w = 1"][..],
            &["w = 9", "w = 0.5"],
            &["w = ?"],
            &["k = ?", "w = 9"],
            &["k = ?", "w = ?"],
        ] {
            let mut w = at_one(&["k = 2"], zero, "k");
            run(&mut w, typed);
            let before = slider(&w);
            let gone = (None, [None; 2], None);
            delete(&mut w, "w");
            assert_eq!(slider(&w), gone, "{zero} {typed:?}");
            assert!(w.construction().id("k").is_some(), "{zero} {typed:?}");
            assert!(w.undo());
            // Desktop 112919f. With a defined live end, the reader
            // sets the undefined slider to one when it restores it.
            let restored = if typed == ["w = ?"] {
                (Some(1.0), [Some(0.0), Some(2.0)], Some(2.0))
            } else {
                before
            };
            assert_eq!(slider(&w), restored, "{zero} {typed:?}: undone");
            assert!(w.redo());
            assert_eq!(slider(&w), gone, "{zero} {typed:?}: redone");
            run(&mut w, &["w = 7"]);
            assert_eq!(slider(&w), (Some(7.0), [None; 2], None));
        }
    }
}

/// A number typed between reversed ends is cut at one of them and stays there
/// when an end is deleted.
#[test]
fn a_number_between_reversed_ends_stays_until_the_next_xml_read() {
    for zero in ZEROS {
        for (least, greatest, typed, cut) in
            [(zero, "k", "w = 3", -1.0), ("2 k + 6", zero, "w = -2", 4.0)]
        {
            let mut w = at_one(&["k = 2"], least, greatest);
            run(&mut w, &["k = -1", typed]);
            let before = slider(&w);
            assert_eq!(before.0, Some(cut), "{least} {greatest}");
            delete(&mut w, "k");
            assert_eq!(slider(&w), before, "{least} {greatest}");
            // Desktop 112919f. Both history actions read the construction
            // again. The reversed interval undefines w and its reader.
            let reread = (None, before.1, None);
            assert!(w.undo() && slider(&w) == reread, "{least} {greatest}");
            assert!(w.redo() && slider(&w) == reread, "{least} {greatest}");
            assert_eq!(slider(&reopened(&w)), reread);
        }
    }
}

/// Desktop 112919f. GeoNumeric.resolveMinMax needs two active ends.
/// Undo reads min while the maximum from <show> is still active, then
/// max. In the opposite order the first undefined end prevents any cut.
#[test]
fn the_only_active_end_does_not_cut_a_slider_on_deletion() {
    for (first, second, before, read, next) in [
        ("m = ?", "k = 4", [Some(4.0), None], Some(4.0), 4.0),
        ("m = ?", "k = 7", [Some(7.0), None], None, 7.0),
        ("k = ?", "m = 2", [None, Some(2.0)], Some(3.0), 2.0),
        ("k = ?", "m = -7", [None, Some(-7.0)], Some(3.0), -7.0),
    ] {
        for deleted in ["k", "m"] {
            let mut w = document(&[
                "k=2",
                "m=3",
                "w=Slider(k,m,0.1)",
                "SetValue(w,3)",
                "d=2w",
                first,
                second,
            ]);
            let live = (Some(3.0), before, Some(6.0));
            assert_eq!(slider(&w), live);
            delete(&mut w, deleted);
            assert_eq!(slider(&w), live, "{second}, delete {deleted}");
            let reread = (read, before, read.map(|v| 2.0 * v));
            let bytes = w.export_ggb(None).unwrap();
            let mut from_file = Workbench::default();
            from_file.load_bytes(&bytes, "slider.ggb").unwrap();
            assert_eq!(
                slider(&from_file),
                reread,
                "{second}, file after delete {deleted}"
            );
            assert!(w.undo());
            assert_eq!(slider(&w), reread, "{second}, undo {deleted}");
            assert!(w.redo());
            assert_eq!(slider(&w), reread, "{second}, redo {deleted}");
            let mut w = reopened(&w);
            assert_eq!(slider(&w), reread);
            run(&mut w, &["SetValue(w,3)"]);
            assert_eq!(slider(&w), (Some(next), before, Some(2.0 * next)));
        }
    }
}

#[test]
fn undoing_an_unrelated_change_rereads_reversed_ends() {
    let mut w = document(&["k=2", "w=Slider(5,k,0.1)", "w=9", "d=2w"]);
    let ends = [Some(5.0), Some(2.0)];
    // GeoNumeric.set copies the typed decimal after clamping the double.
    // The expression reads that decimal until the next XML read.
    assert_eq!(slider(&w), (Some(2.0), ends, Some(18.0)));
    run(&mut w, &["u=1"]);
    assert!(w.undo());
    assert_eq!(slider(&w), (None, ends, None));
    assert!(w.redo());
    assert_eq!(slider(&w), (None, ends, None));
    run(&mut w, &["SetValue(w,9)"]);
    assert_eq!(slider(&w), (Some(2.0), ends, Some(4.0)));
}

/// A slider whose ends are reversed has no value, and a file keeps it so.
#[test]
fn a_reversed_slider_stays_in_a_file() {
    for zero in ZEROS {
        for greatest in ["q", zero] {
            let case = format!("{zero} at {greatest}");
            let typed = format!("w = Slider(3, {greatest}, 0.1)");
            let w = document(&[&format!("q = {zero}"), &typed, "d = 2 w"]);
            let kind = |w: &Workbench| w.construction().kind(w.construction().id("w").unwrap());
            let mut again = reopened(&reopened(&w));
            let ends = [Some(3.0), Some(0.0)];
            assert_eq!(slider(&again), (None, ends, None), "{case}");
            assert_eq!(kind(&again), kind(&w), "{case}");
            run(&mut again, &["SetValue(w, 1)"]);
            assert_eq!(slider(&again), (Some(3.0), ends, Some(6.0)), "{case}");
        }
    }
}

/// A value set between reversed ends is lost in a file, as in GeoGebra; the
/// port tells which values differ.
#[test]
fn a_value_between_reversed_ends_is_lost_in_a_file() {
    let mut w = document(&["k = 2", "w = Slider(7, 4, 0.1)", "d = 2 w"]);
    run(&mut w, &["SetValue(w, 1)"]);
    let ends = [Some(7.0), Some(4.0)];
    assert_eq!(slider(&w), (Some(7.0), ends, Some(14.0)));
    let bytes = w.export_ggb(None).unwrap();
    assert_eq!(w.load_bytes(&bytes, "slider.ggb"), Ok(()));
    assert_eq!(slider(&w), (None, ends, None));
    assert_eq!(w.file_import_losses(), (0, 2));
}

#[test]
fn a_cell_at_an_end_goes_alone() {
    let cell = |label: &str| Address::parse(label).unwrap();
    for zero in ZEROS {
        for (last, columns) in [("A1", false), ("B2", false), ("A9", true)] {
            let mut w = at_one(&["A1 = 2", "B1 = A1"], zero, "A1");
            assert_eq!(w.delete_cells(cell("A1"), cell(last), columns), Ok(()));
            assert!(w
                .construction()
                .id("B1")
                .is_none_or(|id| w.construction().is_blank_cell(id)));
            check(w, 2.0, &format!("{zero} A1:{last}"));
        }
        let mut w = at_one(&["A1 = 2"], zero, "A1");
        delete(&mut w, "A1");
        check(w, 2.0, zero);
        // The slider stands in a cell itself.
        let mut w = document(&["A1 = 2", &format!("B1 = Slider({zero}, A1)")]);
        run(&mut w, &["SetValue(B1, 1)"]);
        delete(&mut w, "A1");
        assert_eq!(value(&w, "B1"), Some(1.0));
        run(&mut w, &["SetValue(B1, 5)"]);
        assert_eq!(value(&w, "B1"), Some(2.0));
    }
}

#[test]
fn the_objects_of_the_step_and_the_speed_leave_their_values() {
    for zero in ZEROS {
        let line = format!("w = Slider({zero}, 5, s, 6 s)");
        let mut w = document(&["s = 0.5", &line, "SetValue(w, 1)", "d = 2 w"]);
        delete(&mut w, "s");
        for w in [&reopened(&w), &w] {
            assert_eq!(slider(w), stays(5.0), "{zero}");
            let file = w.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&file).unwrap();
            // The deleted free number prints as a literal in the
            // anonymous product, also after reopening the file.
            assert!(xml.contains(r#"step="0.5" speed="(6 * 0.5)""#), "{zero}");
            let c = w.construction();
            assert_eq!(c.slider_speed_value(c.id("w").unwrap()), 3.);
        }
    }
}

fn area(w: &Workbench, label: &str) -> f64 {
    let c = w.construction();
    let Value::Polygon { area } = c.value(c.id(label).unwrap()) else {
        panic!("{label}")
    };
    area
}

// CmdSlider, AlgoPolygonRegularND and SetRandomValue on Desktop 112919f.
// The count when each polygon was created can differ from both the
// slider's first assignment and its value at deletion.
#[test]
fn a_polygon_remembers_the_slider_count_after_an_earlier_clamp() {
    for (cut, widen, label) in [
        ("SetValue(k,4)", "SetValue(k,6)", "k"),
        ("k=4", "k=6", "k"),
        ("SetValue(k,4)", "SetValue(q,6)", "q"),
    ] {
        let mut w = document(&[
            "A=(0,0)",
            "B=(1,0)",
            "k=5",
            "n=Slider(3,k,1)",
            "SetValue(n,5)",
            cut,
            "poly=Polygon(A,B,n)",
            "r=RandomBetween(1000*n,1000*n+999)",
        ]);
        if label == "q" {
            run(&mut w, &[r#"Rename(k,"q")"#]);
        }
        run(&mut w, &[widen]);
        let drawn = value(&w, "r");
        let square = |w: &Workbench| {
            assert_eq!(value(w, "n"), Some(4.0));
            assert!((area(w, "poly") - 1.0).abs() < 1e-9);
            let c = w.construction();
            assert_eq!(c.slider_bounds(c.id("n").unwrap()), [Some(3.), Some(6.)]);
        };
        square(&w);
        delete(&mut w, label);
        square(&w);
        assert_eq!(value(&w, "r"), drawn);
        assert!(w.undo());
        square(&w);
        assert_eq!(value(&w, "r"), drawn);
        assert!(w.redo());
        square(&w);
        assert_eq!(value(&w, "r"), drawn);
        let mut again = reopened(&w);
        square(&again);
        run(&mut again, &["SetValue(n,7)"]);
        assert_eq!(value(&again, "n"), Some(6.));
        assert!((area(&again, "poly") - 3.0_f64.sqrt() * 1.5).abs() < 1e-9);
    }
}

#[test]
fn two_polygons_count_the_same_slider_at_different_times() {
    let mut w = document(&[
        "A=(0,0)",
        "B=(1,0)",
        "k=5",
        "n=Slider(3,k,1)",
        "SetValue(n,5)",
        "SetValue(k,4)",
        "poly=Polygon(A,B,n)",
        "SetValue(k,6)",
        "SetValue(n,6)",
        "p=Polygon(A,B,n)",
        "SetValue(k,3)",
        "SetValue(k,6)",
    ]);
    delete(&mut w, "k");
    for w in [&w, &reopened(&w)] {
        assert_eq!(value(w, "n"), Some(3.));
        for label in ["poly", "p"] {
            assert!((area(w, label) - 3.0_f64.sqrt() / 4.).abs() < 1e-9);
        }
    }
}

#[test]
fn deleting_an_end_does_not_draw_a_random_reader_again() {
    for after in [true, false] {
        let mut w = document(&["k=5", "n=Slider(3,k,1)", "SetValue(n,5)"]);
        w.set_random_seed(17);
        let random = "r=RandomBetween(1000*n,1000*n+999)";
        let lines = if after {
            ["SetValue(k,4)", random]
        } else {
            [random, "SetValue(k,4)"]
        };
        run(&mut w, &lines);
        run(&mut w, &["SetValue(k,6)"]);
        let drawn = value(&w, "r").unwrap();
        assert!((4000.0..5000.0).contains(&drawn));
        delete(&mut w, "k");
        assert_eq!(value(&w, "r"), Some(drawn), "{after}");
        assert!(w.undo());
        assert_eq!(value(&w, "r"), Some(drawn), "{after}");
        assert!(w.redo());
        assert_eq!(value(&w, "r"), Some(drawn), "{after}");
    }
}

#[test]
fn a_random_bound_and_a_second_draw_stay_in_order_around_the_slider() {
    for seed in 0..16 {
        let mut w = Workbench::default();
        w.set_scripts_allowed(true);
        w.set_random_seed(seed);
        run(
            &mut w,
            &[
                "k=Slider(1,10,1)",
                "r=RandomBetween(1,k)",
                "X=(2,2)",
                "Y=(2,3)",
                "w=Slider(0,r,1)",
                "SetValue(k,10)",
                "SetValue(r,8)",
                "SetValue(w,7)",
                "p=RandomBetween(1,w)",
                "SetValue(p,6)",
                "SetValue(k,4)",
                "SetValue(k,10)",
                "SetValue(r,8)",
                "SetValue(w,7)",
                "SetValue(p,6)",
            ],
        );
        let check = |w: &Workbench| {
            assert_eq!(
                ["r", "w", "p"].map(|s| value(w, s)),
                [Some(8.), Some(7.), Some(6.)],
                "seed {seed}"
            );
        };
        check(&w);
        delete(&mut w, "X");
        check(&w);
        assert!(w.undo());
        check(&w);
        assert!(w.redo());
        check(&w);
        delete(&mut w, "Y");
        check(&w);
    }
}
