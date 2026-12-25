//! Controls of the properties window for the kinds the reference offers
//! them to: each is changed in the window, saved, read back, and compared
//! with the file GeoGebra saved for the same change.

use super::*;
use geo_app_core::properties::{Field, Input};

pub(super) fn harness_of(wb: Workbench) -> Harness<'static, App> {
    let app = App::new(wb, None);
    let mut h = Harness::builder()
        .with_size(egui::vec2(SIZE.0 + 2.0 * MARGIN, SIZE.1 + 2.0 * MARGIN))
        .with_pixels_per_point(1.0)
        .with_context_setup(|ctx| ctx.set_fonts(crate::theme::fonts()))
        .build_ui_state(|ui, app: &mut App| crate::app::show(app, ui), app);
    h.run();
    h
}

/// The file the pinned harness saved for a case of `golden/ggb/saved`: its
/// XML, or the archive of a case with pictures.
pub(super) fn witness(case: &str) -> Workbench {
    let path = format!(
        "{}/../../golden/ggb/saved/{case}",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(format!("{path}.xml"))
        .or_else(|_| std::fs::read(format!("{path}.ggb")))
        .unwrap();
    let mut wb = Workbench::default();
    wb.load_bytes(&bytes, case).unwrap();
    wb
}

pub(super) fn open(h: &mut Harness<'_, App>, label: &str) {
    let id = h.state().wb.construction().id(label).unwrap();
    h.state_mut().open_properties(id);
    h.run();
    assert_eq!(h.state().properties.as_ref().unwrap().primary(), label);
}

/// The window centres itself again a frame after its content changes,
/// and a scroll bar may still be fading in.
pub(super) fn settle(h: &mut Harness<'_, App>) {
    for _ in 0..3 {
        h.run_ok();
    }
}

/// A long tab scrolls; a control out of sight takes no click.
pub(super) fn click_label(h: &mut Harness<'_, App>, label: &str) {
    settle(h);
    h.get_by_label(label).scroll_to_me();
    settle(h);
    h.get_by_label(label).click();
    settle(h);
}

pub(super) fn click_tab(h: &mut Harness<'_, App>, tab: geo_app_core::properties::Tab) {
    settle(h);
    h.get_by_role_and_label(
        egui::accesskit::Role::Tab,
        crate::properties::tab_label(tab),
    )
    .click_accesskit();
    settle(h);
    assert_eq!(h.state().properties.as_ref().unwrap().tab, tab);
}

pub(super) fn type_into(h: &mut Harness<'_, App>, label: &str, value: &str) {
    settle(h);
    h.get_by_label(label).scroll_to_me();
    settle(h);
    h.get_by_label(label).focus();
    h.run();
    assert!(h.get_by_label(label).is_focused(), "{label}");
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.input_mut().events.push(Event::Text(value.into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
}

pub(super) fn offered(h: &Harness<'_, App>, field: Field) -> bool {
    h.state()
        .properties
        .as_ref()
        .is_some_and(|dialog| dialog.fields.contains(&field))
}

/// Changes `field` of the object the window shows through its control,
/// as one undo step.
pub(super) fn set(h: &mut Harness<'_, App>, field: Field, value: &str) {
    assert!(offered(h, field), "{field:?} is not offered");
    let primary = h.state().properties.as_ref().unwrap().primary().to_owned();
    let id = h.state().wb.construction().id(&primary).unwrap();
    let c = h.state().wb.construction();
    let label = field.label_for(c, id);
    let input = field.input_for(c, id);
    let tab = field.tab_for(c, id);
    click_tab(h, tab);
    if field == Field::DynamicCaption
        && h.state().wb.property_value(id, Field::UseDynamicCaption) != "true"
    {
        click_label(h, Field::UseDynamicCaption.label());
    }
    let mut before = h.state().wb.undo_depth().0;
    match input {
        _ if field == Field::DynamicCaption => {
            click_label(h, label);
            let choice = if value.is_empty() {
                "Brak tekstu"
            } else {
                value
            };
            h.get_by_role_and_label(egui::accesskit::Role::Button, choice)
                .click();
            settle(h);
        }
        Input::Check => {
            // a value the object has already is switched off and on
            if h.state().wb.property_value(id, field) == value {
                click_label(h, label);
                before += 1;
            }
            click_label(h, label);
        }
        Input::Choice(choices) => {
            click_label(h, label);
            let choice = choices[value.parse::<usize>().unwrap()];
            // a long drop-down list scrolls too
            settle(h);
            h.get_by_role_and_label(egui::accesskit::Role::Button, choice)
                .scroll_to_me();
            settle(h);
            h.get_by_role_and_label(egui::accesskit::Role::Button, choice)
                .click();
            settle(h);
        }
        Input::Multiline => {
            settle(h);
            h.get_by_label(label).focus();
            h.run();
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
            h.run();
            h.input_mut().events.push(Event::Paste(value.to_owned()));
            h.run();
            h.key_press_modifiers(Modifiers::COMMAND, egui::Key::Enter);
            h.run();
        }
        _ => type_into(h, label, value),
    }
    let id = h.state().wb.construction().id(&primary).unwrap_or(id);
    assert_eq!(
        h.state().wb.property_value(id, field),
        value,
        "{primary} {field:?}: {:?}",
        h.state().properties.as_ref().and_then(|d| d.error)
    );
    assert_eq!(
        h.state().wb.undo_depth().0,
        before + 1,
        "{primary} {field:?}"
    );
}

/// Saves the document as a snapshot and as an archive, and reads both back.
pub(super) fn reopened(wb: &Workbench) -> [Workbench; 2] {
    let mut native = Workbench::default();
    assert!(native.restore_text(&wb.snapshot_text()).unwrap().is_empty());
    let mut archive = Workbench::default();
    archive
        .load_bytes(&wb.export_ggb(None).unwrap(), "edited properties")
        .unwrap();
    [native, archive]
}

/// Sets every edit in the window, then checks the value after saving and
/// reopening, and in the file the reference saved.
pub(super) fn round_trip(
    h: &mut Harness<'_, App>,
    reference: &Workbench,
    edits: &[(&str, Field, &str)],
) {
    for &(label, field, value) in edits {
        open(h, label);
        set(h, field, value);
        let id = reference.construction().id(label).unwrap();
        assert_eq!(
            reference.property_value(id, field),
            value,
            "reference {label} {field:?}"
        );
    }
    for restored in reopened(&h.state().wb) {
        for &(label, field, value) in edits {
            let id = restored.construction().id(label).unwrap();
            assert_eq!(
                restored.property_value(id, field),
                value,
                "{label} {field:?}"
            );
        }
    }
}

#[test]
fn a_stroke_and_a_locus_take_a_caption_a_label_and_a_trace() {
    use Field::*;
    let mut h = harness(
        "A = (0, 0)\nB = (3, 0)\nC = (4, 2)\np = PolyLine({A, B, C})\nP = Point(p)\n\
         Q = (x(P), y(P)^2)\npath = Locus(Q, P)\ns = PenStroke((0, 0), (1, 2), (3, 1), (4, 3))",
    );
    round_trip(
        &mut h,
        &witness("saved-styles-013"),
        &[
            ("s", Caption, "Caption 39"),
            ("s", ShowLabel, "false"),
            ("s", Trace, "true"),
        ],
    );
    round_trip(
        &mut h,
        &witness("saved-styles-004"),
        &[
            ("path", Caption, "Caption 24"),
            ("path", ShowLabel, "false"),
            ("path", Trace, "true"),
        ],
    );
}

#[test]
fn traces_of_points_and_lines_are_switched_in_the_basic_tab() {
    use Field::*;
    let mut h = harness(
        "A = (1, 2)\nB = (4, 1)\nC = (0, 4)\nl = Line(A, B)\nP = Point(l)\ns = Segment(A, C)\n\
         h = Ray(B, C)\nv = Vector(A, B)\nk = Circle(A, 2)\nQ = Intersect(l, k, 1)\nM = Midpoint(A, B)",
    );
    let traced = ["A", "P", "Q", "M", "l", "s", "h", "v"];
    let edits: Vec<_> = traced.iter().map(|&label| (label, Trace, "true")).collect();
    round_trip(&mut h, &witness("saved-styles-001"), &edits);
    let a = h.state().wb.construction().id("A").unwrap();
    assert!(h.state().wb.is_traced(a));
}

#[test]
fn fix_object_is_offered_where_the_reference_makes_the_object_fixable() {
    use Field::*;
    let mut h = harness(
        "n = 4\nlock = false\nbox1 = $checkBox(false, _)\na = Slider(0, 5)\nb = Button(\"Apply\")",
    );
    // a visible checkbox and a visible slider are not fixable
    for label in ["box1", "a"] {
        open(&mut h, label);
        assert!(!offered(&h, Fixed), "{label}");
        set(&mut h, Visible, "false");
        assert!(offered(&h, Fixed), "{label} hidden");
    }
    round_trip(
        &mut h,
        &witness("saved-styles-003"),
        &[("n", Fixed, "true"), ("lock", Fixed, "true")],
    );
    open(&mut h, "a");
    set(&mut h, Fixed, "true");
    open(&mut h, "b");
    set(&mut h, Fixed, "true");
    for restored in reopened(&h.state().wb) {
        for label in ["a", "b"] {
            let id = restored.construction().id(label).unwrap();
            assert_eq!(restored.property_value(id, Fixed), "true", "{label}");
        }
    }
    // a dependent boolean is never fixable
    let mut h = harness("A = (1, 2)\nm = 1\nbig = x(A) > m");
    open(&mut h, "big");
    assert!(!offered(&h, Fixed));
    // `GeoNumeric.isFixable`: a drawn number is not fixable, a box plot is.
    let mut h = harness("f(x) = x^2\narea = Integral(f, 0, 1)\nplot = BoxPlot(0, 1, {1, 2, 3})");
    open(&mut h, "area");
    assert!(!offered(&h, Fixed));
    open(&mut h, "plot");
    assert!(offered(&h, Fixed));
}

#[test]
fn buttons_and_input_boxes_take_a_fix_and_a_background() {
    use Field::*;
    let mut h = harness("a = Slider(0, 8, 0.5)\nrun = Button(\"Apply\")\nfield = $inputBox(a, _)");
    open(&mut h, "run");
    let c = h.state().wb.construction();
    let id = c.id("run").unwrap();
    assert_eq!(TextBackground.label_for(c, id), "Kolor tła");
    round_trip(
        &mut h,
        &witness("saved-styles-007"),
        &[
            ("run", Fixed, "true"),
            ("run", TextBackground, "#005AB4"),
            ("field", Fixed, "true"),
            ("field", TextBackground, "#E6FFE6"),
        ],
    );
}

#[test]
fn lists_charts_sectors_and_inequalities_take_point_and_line_styles() {
    use Field::*;
    let mut h = harness(
        "A = (0, 0)\nB = (4, 0)\nC = (1, 3)\npts = {A, B, (2, 2)}\nnums = {1, 2, 3}\n\
         chart = PieChart({1, 2, 3})",
    );
    open(&mut h, "nums");
    assert!(!offered(&h, PointSize) && !offered(&h, Thickness));
    round_trip(
        &mut h,
        &witness("saved-styles-005"),
        &[
            ("pts", PointSize, "7"),
            ("pts", PointStyle, "3"),
            ("chart", Thickness, "10"),
            ("chart", LineType, "3"),
            ("chart", LineOpacity, "59"),
        ],
    );
    let mut h = harness("j(x, y) = x + y");
    open(&mut h, "j");
    assert!(!offered(&h, LineOpacity));
    round_trip(
        &mut h,
        &witness("saved-styles-004"),
        &[("j", Thickness, "2"), ("j", LineType, "3")],
    );
    let mut h = harness("M = (0, 0)\nA = (4, 0)\nB = (0, 4)\nd = CircularSector(M, A, B)");
    round_trip(
        &mut h,
        &witness("saved-styles-002"),
        &[("d", LineType, "3"), ("d", LineOpacity, "31")],
    );
}

#[test]
fn a_list_of_angles_emphasizes_right_angles_like_an_angle() {
    use Field::*;
    let mut h = harness("L = {45°, 90°}\nN = {1, 2}\nM = {45°, 2}");
    for other in ["N", "M"] {
        open(&mut h, other);
        assert!(!offered(&h, AngleInterval));
        assert!(!offered(&h, RightAngle));
    }
    round_trip(
        &mut h,
        &witness("saved-property-review-001"),
        &[("L", AngleInterval, "2"), ("L", RightAngle, "false")],
    );
}

#[test]
fn an_angle_list_edit_replaces_a_saved_interval_and_survives_undo() {
    use Field::*;
    let mut h = harness_of(witness("saved-property-review-001"));
    open(&mut h, "L");
    set(&mut h, AngleInterval, "1");
    let wb = &mut h.state_mut().wb;
    let check = |wb: &Workbench, expected: &str| {
        let id = wb.construction().id("L").unwrap();
        assert_eq!(wb.property_value(id, AngleInterval), expected);
        assert_eq!(wb.property_value(id, RightAngle), "false");
    };
    assert!(wb.undo());
    check(wb, "2");
    assert!(wb.redo());
    check(wb, "1");
    let [native, archive] = reopened(wb);
    check(&native, "1");
    check(&archive, "1");
    check(&reopened(&native)[1], "1");
}

#[test]
fn only_an_undrawn_angle_list_offers_an_unbounded_interval() {
    use Field::*;
    let mut h = harness("A = (1, 0)\nB = (0, 0)\nC = (0, 1)\nL = {45°, 90°}\nS = {Angle(A, B, C)}");
    open(&mut h, "L");
    set(&mut h, AngleInterval, "3");
    for restored in reopened(&h.state().wb) {
        let id = restored.construction().id("L").unwrap();
        assert_eq!(restored.property_value(id, AngleInterval), "3");
    }
    open(&mut h, "S");
    assert!(offered(&h, AngleInterval));
    let wb = &mut h.state_mut().wb;
    assert!(wb
        .edit_property(&["S".into()], AngleInterval, "3", None)
        .is_err());
    wb.edit_property(&["L".into()], ListAsCombo, "true", None)
        .unwrap();
    let c = wb.construction();
    let Input::Choice(choices) = AngleInterval.input_for(c, c.id("L").unwrap()) else {
        panic!("missing angle choices");
    };
    assert_eq!(choices.len(), 3);
}

#[test]
fn an_angle_list_edit_follows_legacy_reflex_flags_in_file_order() {
    let source = r#"<geogebra format="5.0"><construction>
        <expression label="L" exp="{45°, 90°}"/>
        <element type="list" label="L">
            <angleStyle val="2"/><allowReflexAngle val="false"/>
            <emphasizeRightAngle val="false"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(source.as_bytes(), "list.xml").unwrap();
    let check = |wb: &Workbench, interval: &str, marker: &str| {
        let id = wb.construction().id("L").unwrap();
        assert_eq!(wb.property_value(id, Field::AngleInterval), interval);
        assert_eq!(wb.property_value(id, Field::RightAngle), marker);
    };
    for restored in reopened(&wb) {
        check(&restored, "1", "false");
    }
    let labels = ["L".to_owned()];
    wb.edit_property(&labels, Field::AngleInterval, "0", None)
        .unwrap();
    wb.edit_property(&labels, Field::RightAngle, "true", None)
        .unwrap();
    for restored in reopened(&wb) {
        check(&restored, "0", "true");
    }
}

#[test]
fn line_equations_offer_the_general_and_input_forms_and_rays_take_them() {
    use Field::*;
    let mut h =
        harness("a = 2\nA = (0, 1)\nB = (1, 3)\ne = Line(A, B)\ng = Line(A, B)\nr = Ray(A, B)");
    round_trip(
        &mut h,
        &witness("saved-text-equations-001"),
        &[("e", LineEquation, "1"), ("g", LineEquation, "3")],
    );
    open(&mut h, "r");
    set(&mut h, LineEquation, "1");
    set(&mut h, LineEquation, "4");
    for restored in reopened(&h.state().wb) {
        let id = restored.construction().id("r").unwrap();
        assert_eq!(restored.property_value(id, LineEquation), "4");
    }
}

#[test]
fn parabola_forms_are_offered_by_orientation_and_survive_reopening() {
    use geo_app_core::properties::{ConicForms, CONIC_EQUATIONS};
    use geo_kernel::kernel::EquationForm;
    let mut h = harness(
        "p: x^2 - 2x = y\nq: y^2 - 2y = x\nk = Circle((0, 0), 2)\n\
         a = CircularArc((0, 0), (2, 0), (0, 2))",
    );
    for (label, expected) in [
        ("p", &[1, 3, 4, 0, 5, 6, 2][..]),
        ("q", &[1, 4, 0, 6, 2]),
        ("k", &[1, 0, 2]),
        ("a", &[1, 0, 2]),
    ] {
        let c = h.state().wb.construction();
        let id = c.id(label).unwrap();
        let forms = ConicForms::for_selection(c, [id]);
        assert_eq!(
            forms.choices().collect::<Vec<_>>(),
            expected
                .iter()
                .map(|&i| (i, CONIC_EQUATIONS[i]))
                .collect::<Vec<_>>(),
            "{label}"
        );
    }

    open(&mut h, "p");
    for (choice, form) in [
        ("3", EquationForm::Explicit),
        ("5", EquationForm::Vertex),
        ("6", EquationForm::Conic),
        ("4", EquationForm::User),
    ] {
        set(&mut h, Field::ConicEquation, choice);
        for wb in reopened(&h.state().wb) {
            let c = wb.construction();
            let p = c.id("p").unwrap();
            assert_eq!(c.equation_form(p), Some(&form));
        }
    }
}

#[test]
fn intersection_points_show_trimmed_lines_and_slope_fields_draw_arrows() {
    use Field::*;
    let mut h = harness(
        "A = (1, 2)\nB = (4, 1)\nC = (0, 4)\nl = Line(A, B)\nP = Point(l)\ns = Segment(A, C)\n\
         h = Ray(B, C)\nv = Vector(A, B)\nk = Circle(A, 2)\nQ = Intersect(l, k, 1)\nM = Midpoint(A, B)",
    );
    for label in ["A", "P", "M"] {
        open(&mut h, label);
        assert!(!offered(&h, TrimmedLines), "{label}");
    }
    round_trip(
        &mut h,
        &witness("saved-styles-001"),
        &[("Q", TrimmedLines, "true")],
    );
    let mut h =
        harness("f(x) = 0\nfield = SlopeField(f)\nA = (0, 0)\nB = (2, 1)\nm = Slope(Line(A, B))");
    open(&mut h, "m");
    assert!(!offered(&h, DrawArrows));
    round_trip(
        &mut h,
        &witness("saved-slope-arrows-001"),
        &[("field", DrawArrows, "true")],
    );
}

#[test]
fn a_slope_takes_the_size_of_its_triangle() {
    use Field::*;
    let mut h = harness(
        "A = (1, 2)\nB = (4, 2)\nC = (3, 5)\nv = (2, 1)\ns = Segment(A, B)\n\
         p = Polygon(A, B, C)\nn = Slope(Line(A, C))",
    );
    open(&mut h, "s");
    assert!(!offered(&h, SlopeTriangleSize));
    round_trip(
        &mut h,
        &witness("saved-element-properties-003"),
        &[("n", SlopeTriangleSize, "4")],
    );
    // the size 1 is not written down
    open(&mut h, "n");
    set(&mut h, SlopeTriangleSize, "1");
    let style = h.state().wb.exported_style("n").unwrap();
    assert_eq!(
        style.preserved_attribute("numeric", "slopeTriangleSize", "val"),
        None
    );
}

#[test]
fn an_inequality_shows_on_the_axis_and_functions_keep_their_coefficients() {
    use Field::*;
    let mut h = harness("f(x) = x > 2\nt = Text(\"x^2\", (2, 3), true, true)\ng(x) = x^2");
    open(&mut h, "g");
    assert!(!offered(&h, ShowOnAxis) && offered(&h, SimplifyCoefficients));
    open(&mut h, "t");
    assert!(offered(&h, Symbolic) && !offered(&h, SimplifyCoefficients));
    round_trip(
        &mut h,
        &witness("saved-element-properties-004"),
        &[
            ("f", ShowOnAxis, "true"),
            ("f", SimplifyCoefficients, "false"),
            ("t", Symbolic, "true"),
            ("t", TextSerif, "true"),
            ("t", TextItalic, "true"),
            ("t", TextSize, "150"),
        ],
    );
}

#[test]
fn simplify_coefficients_changes_the_algebra_formula_and_keeps_the_xml_expression() {
    use geo_app_core::options::Opt;
    use geo_kernel::kernel::text::ValueTemplate;

    fn check(wb: &mut Workbench, latex: &str, algebra: &str) {
        let c = wb.construction();
        let f = c.id("f").unwrap();
        assert_eq!(
            c.template_value_string(f, ValueTemplate::Algebra)
                .as_deref(),
            Some(algebra)
        );
        let row = wb.rows().iter().find(|row| row.label == "f").unwrap();
        assert_eq!(row.formula.as_deref(), Some(latex));
    }

    let mut h = harness("a = 1\nf(x) = a*x + 2");
    let simple = r"f\left(x\right) = x + 2";
    let full = r"f\left(x\right) = 1 \; x + 2";
    let xml = |wb: &Workbench| {
        let c = wb.construction();
        c.template_value_string(c.id("f").unwrap(), ValueTemplate::Xml)
            .unwrap()
    };
    let original = xml(&h.state().wb);
    check(&mut h.state_mut().wb, simple, "x + 2");
    open(&mut h, "f");
    set(&mut h, Field::SimplifyCoefficients, "false");
    let wb = &mut h.state_mut().wb;
    check(wb, full, "1 x + 2");
    assert_eq!(xml(wb), original);
    for mut saved in reopened(wb) {
        check(&mut saved, full, "1 x + 2");
    }
    assert!(wb.undo());
    check(wb, simple, "x + 2");
    assert!(wb.redo());
    check(wb, full, "1 x + 2");
    let a = wb.construction().id("a").unwrap();
    assert!(wb.set_number(a, 3.0));
    check(wb, r"f\left(x\right) = 3 \; x + 2", "3 x + 2");
    wb.set_option(Opt::AlgebraStyle, "2").unwrap();
    check(wb, r"f\left(x\right) = a \; x + 2", "3 x + 2");
}

#[test]
fn input_boxes_and_buttons_take_alignment_fonts_and_sizes() {
    use Field::*;
    let mut h = harness("a = 3.5\nfield = $inputBox(a, _)\nb = Button(\"Apply\")");
    open(&mut h, "field");
    assert!(!offered(&h, TextBold) && !offered(&h, TextItalic) && !offered(&h, ButtonFixedSize));
    open(&mut h, "b");
    assert!(!offered(&h, ButtonWidth) && !offered(&h, TextAlign));
    round_trip(
        &mut h,
        &witness("saved-element-properties-001"),
        &[
            ("field", TextAlign, "2"),
            ("field", Symbolic, "true"),
            ("field", TextSize, "150"),
            ("field", TextSerif, "false"),
            ("b", ButtonFixedSize, "true"),
            ("b", ButtonWidth, "120"),
            ("b", ButtonHeight, "42"),
            ("b", TextSize, "125"),
            ("b", TextItalic, "true"),
            ("b", TextBold, "false"),
            ("b", TextSerif, "false"),
        ],
    );
    let style = h.state().wb.exported_style("b").unwrap();
    assert_eq!(
        style.preserved_attribute("button", "font", "size"),
        Some("3")
    );
    // a size that is not fixed leaves the dimensions out
    open(&mut h, "b");
    set(&mut h, ButtonFixedSize, "false");
    assert!(!offered(&h, ButtonWidth));
    let style = h.state().wb.exported_style("b").unwrap();
    assert_eq!(
        style.preserved_attribute("button", "dimensions", "width"),
        None
    );
}

#[test]
fn a_list_draws_as_a_drop_down_list_with_a_background_and_a_font() {
    use Field::*;
    let mut h = harness("L = {1.25, 2.5, 3.75}\nM = {}\nT = {Text(\"a\"), Text(\"b\")}");
    open(&mut h, "L");
    assert!(!offered(&h, TextBackground));
    // A list whose first element has a background is offered it too
    // (`GeoList.hasBackgroundColor`).
    open(&mut h, "T");
    assert!(offered(&h, TextBackground));
    open(&mut h, "L");
    round_trip(
        &mut h,
        &witness("saved-element-properties-002"),
        &[
            ("L", ListAsCombo, "true"),
            ("L", TextSerif, "true"),
            ("L", TextItalic, "true"),
            ("L", TextSize, "125"),
        ],
    );
    assert!(offered(&h, TextBackground));
    set(&mut h, TextBackground, "#CCE5FF");
    set(&mut h, ListAsCombo, "false");
    assert!(!offered(&h, TextBackground));
}

#[test]
fn enabling_a_drop_down_shows_it_and_reopens_with_its_default_colors() {
    use Field::*;
    let mut h = harness("L = {1, 2, 3}");
    open(&mut h, "L");
    set(&mut h, Visible, "false");
    set(&mut h, ListAsCombo, "true");
    let assert_shown = |wb: &Workbench| {
        let id = wb.construction().id("L").unwrap();
        for (field, value) in [
            (Visible, "true"),
            (ListAsCombo, "true"),
            (Color, "#1C1C1F"),
            (TextBackground, "#FFFFFF"),
        ] {
            assert_eq!(wb.property_value(id, field), value, "{field:?}");
        }
    };
    assert_shown(&h.state().wb);
    for wb in reopened(&h.state().wb) {
        assert_shown(&wb);
    }
    let wb = &mut h.state_mut().wb;
    assert!(wb.undo());
    let id = wb.construction().id("L").unwrap();
    assert_eq!(wb.property_value(id, Visible), "false");
    assert_eq!(wb.property_value(id, ListAsCombo), "false");
}

/// Chooses `event` in the scripting tab and saves `text` as its GGBScript.
fn write_script(h: &mut Harness<'_, App>, event: &str, text: &str) {
    click_label(
        h,
        crate::properties::tab_label(geo_app_core::properties::Tab::Scripting),
    );
    click_label(h, "Zdarzenie");
    h.get_by_role_and_label(egui::accesskit::Role::Button, event)
        .click();
    h.run();
    settle(h);
    h.get_by_label("Skrypt GeoGebry").focus();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.input_mut().events.push(Event::Text(text.into()));
    h.run();
    let before = h.state().wb.undo_depth().0;
    click_label(h, "Zapisz skrypt");
    assert_eq!(h.state().wb.undo_depth().0, before + 1, "{event}");
}

#[test]
fn scripts_of_an_object_are_written_in_the_scripting_tab() {
    use geo_app_core::workbench::ObjectScript;
    use geo_kernel::kernel::control::{CHANGE, CLICK, DRAG_END, UPDATE};
    let mut h = harness("A = (1, 2)\ncheck = false\na = 2\nfield = $inputBox(a, _)");
    open(&mut h, "A");
    write_script(&mut h, "Po kliknięciu", "SetValue(a, 7)");
    write_script(&mut h, "Po aktualizacji", "SetValue(a, 8)");
    open(&mut h, "field");
    write_script(&mut h, "Po zmianie", "SetValue(a, 5)");
    let reference = witness("saved-object-scripts-001");
    let expected = [
        ("A", CLICK, "SetValue(a, 7)"),
        ("A", UPDATE, "SetValue(a, 8)"),
        ("field", CHANGE, "SetValue(a, 5)"),
    ];
    for (label, event, text) in &expected[..2] {
        assert_eq!(
            reference.object_script(label, event),
            ObjectScript::Ggb(text)
        );
    }
    for restored in reopened(&h.state().wb) {
        for (label, event, text) in expected {
            assert_eq!(
                restored.object_script(label, event),
                ObjectScript::Ggb(text),
                "{event}"
            );
        }
    }
    // a JavaScript script is shown and edited, never run
    let mut h = harness_of(reference);
    open(&mut h, "A");
    click_tab(&mut h, geo_app_core::properties::Tab::Scripting);
    click_label(&mut h, "Zdarzenie");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Po przeciągnięciu")
        .click();
    h.run();
    settle(&mut h);
    h.get_by_label("Skrypt JavaScript nie jest uruchamiany.");
    assert!(matches!(
        h.state().wb.object_script("A", DRAG_END),
        ObjectScript::Other(text) if text.contains("setValue")
    ));
    let replace_text = |h: &mut Harness<'_, App>, field: &str, text: &str| {
        h.get_by_label(field).focus();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.input_mut().events.push(Event::Text(text.into()));
        h.run();
    };
    let js = "ggbApplet.setValue(\"a\", 3);";
    replace_text(&mut h, "Skrypt JavaScript", js);
    let before = h.state().wb.undo_depth().0;
    click_label(&mut h, "Zapisz skrypt");
    assert_eq!(h.state().wb.undo_depth().0, before + 1);
    assert_eq!(
        h.state().wb.object_script("A", DRAG_END),
        ObjectScript::Other(js)
    );
    for restored in reopened(&h.state().wb) {
        assert_eq!(
            restored.object_script("A", DRAG_END),
            ObjectScript::Other(js)
        );
    }
    // the language picker makes it the GGBScript of the event
    click_label(&mut h, "Język");
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Skrypt")
        .click();
    h.run();
    settle(&mut h);
    replace_text(&mut h, "Skrypt GeoGebry", "SetValue(a, 3)");
    click_label(&mut h, "Zapisz skrypt");
    assert_eq!(
        h.state().wb.object_script("A", DRAG_END),
        ObjectScript::Ggb("SetValue(a, 3)")
    );
    assert_eq!(
        h.state()
            .wb
            .construction()
            .object_scripts("A")
            .iter()
            .filter(|script| script.event == DRAG_END)
            .count(),
        1
    );
    assert!(h.state_mut().wb.undo());
    assert_eq!(
        h.state().wb.object_script("A", DRAG_END),
        ObjectScript::Other(js)
    );
}

#[test]
fn the_name_and_the_definition_of_one_object_are_edited_in_the_basic_tab() {
    use Field::*;
    let mut h = harness(
        "A = (1, 2)\nB = (4, 1)\nM = Midpoint(A, B)\nt = \"plain\"\nf: y = 2x\nk: x^2 + y^2 = 4\n\
         p(t) = t^2\ng(a, b) = a + b",
    );
    open(&mut h, "M");
    let c = h.state().wb.construction();
    let m = c.id("M").unwrap();
    assert_eq!(h.state().wb.property_value(m, Definition), "Midpoint(A, B)");
    set(&mut h, Name, "Mid");
    assert_eq!(h.state().properties.as_ref().unwrap().primary(), "Mid");
    open(&mut h, "A");
    set(&mut h, Definition, "(3, 5)");
    let a = h.state().wb.construction().id("A").unwrap();
    assert_eq!(
        h.state().wb.construction().value(a),
        Value::Point { x: 3.0, y: 5.0 }
    );
    // an object defined by an equation takes a new equation
    for (label, equation) in [("f", "y = 3x"), ("k", "x² + y² = 9")] {
        open(&mut h, label);
        set(&mut h, Definition, equation);
        let wb = &h.state().wb;
        let id = wb.construction().id(label).unwrap();
        assert_eq!(wb.property_value(id, Definition), equation, "{label}");
    }
    // a function keeps its variables, which the field does not show
    for (label, body, args, value) in [("p", "t^3", "2", 8.0), ("g", "a + 2b", "1, 2", 5.0)] {
        open(&mut h, label);
        set(&mut h, Definition, body);
        let wb = &h.state().wb;
        let id = wb.construction().id(label).unwrap();
        assert_eq!(wb.property_value(id, Definition), body, "{label}");
        let probe = format!("{label}Probe");
        let wb = &mut h.state_mut().wb;
        wb.run_line(&format!("{probe} = {label}({args})")).unwrap();
        let probe = wb.construction().id(&probe).unwrap();
        assert_eq!(
            wb.construction().value(probe),
            Value::Number(value),
            "{label}"
        );
    }
    // a name in use or not a name is refused, and nothing changes
    for name in ["B", "2x"] {
        let error = h
            .state_mut()
            .wb
            .edit_property(&["A".to_owned()], Name, name, None);
        assert!(error.is_err(), "{name}");
    }
    for restored in reopened(&h.state().wb) {
        let c = restored.construction();
        let mid = c.id("Mid").unwrap();
        assert!(c.id("M").is_none());
        assert_eq!(c.value(mid), Value::Point { x: 3.5, y: 3.0 });
        assert_eq!(
            restored.property_value(c.id("A").unwrap(), Definition),
            "(3, 5)"
        );
    }
    // a plain text has no definition, and several objects no name
    open(&mut h, "t");
    assert!(!offered(&h, Definition) && offered(&h, Name));
    let wb = &h.state().wb;
    let c = wb.construction();
    let both = geo_app_core::properties::Dialog::open(wb, [c.id("A").unwrap(), c.id("B").unwrap()]);
    let both = both.unwrap();
    assert!(!both.fields.contains(&Name) && !both.fields.contains(&Definition));
}

#[test]
fn an_image_takes_a_caption() {
    use Field::*;
    let path = format!(
        "{}/../../golden/ggb/saved/saved-styles-008.ggb",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut reference = Workbench::default();
    reference
        .load_bytes(&std::fs::read(path).unwrap(), "saved-styles-008")
        .unwrap();
    let art = reference.construction().id("art").unwrap();
    assert_eq!(reference.property_value(art, Caption), "Logo");
    let mut h = harness_of(reference);
    open(&mut h, "art");
    set(&mut h, UseDynamicCaption, "false");
    set(&mut h, Caption, "Banner");
    set(&mut h, Caption, "Logo");
    for restored in reopened(&h.state().wb) {
        let art = restored.construction().id("art").unwrap();
        assert_eq!(restored.property_value(art, Caption), "Logo");
    }
}

#[test]
fn a_vector_takes_its_head_from_the_style_menu() {
    // `VectorHeadStyleModel`: an icon menu of `VectorHeadStyle.DEFAULT`
    // (the closed head, `headStyle` 0) and `ARROW` (1)
    let mut h = harness("A = (0, 0)\nB = (2, 1)\nv = Vector(A, B)");
    let value = |wb: &Workbench| {
        let v = wb.construction().id("v").unwrap();
        wb.property_value(v, Field::VectorArrow)
    };
    assert_eq!(value(&h.state().wb), "0");
    open(&mut h, "v");
    set(&mut h, Field::VectorArrow, "1");
    assert_eq!(value(&h.state().wb), "1");
    for restored in reopened(&h.state().wb) {
        assert_eq!(value(&restored), "1");
    }
    set(&mut h, Field::VectorArrow, "0");
    for restored in reopened(&h.state().wb) {
        assert_eq!(value(&restored), "0");
    }
}

#[test]
fn rays_take_every_equation_form_and_segments_square_and_diamond_ends() {
    use Field::*;
    let mut h = harness(
        "A = (0, 1)\nB = (1, 3)\nC = (2, 0)\nr = Ray(A, B)\nq = Ray(B, C)\nl: 2x + 3y = 6\n\
         s = Segment(A, C)\nt = Segment(B, C)",
    );
    open(&mut h, "l");
    set(&mut h, LineEquation, "1");
    round_trip(
        &mut h,
        &witness("saved-property-window-001"),
        &[
            ("r", LineEquation, "3"),
            ("q", LineEquation, "1"),
            ("l", LineEquation, "4"),
            ("s", SegmentStart, "8"),
            ("s", SegmentEnd, "9"),
            ("t", SegmentStart, "10"),
            ("t", SegmentEnd, "11"),
        ],
    );
}

#[test]
fn a_list_of_segments_takes_a_line_style_and_an_input_box_a_change_script() {
    use geo_app_core::workbench::ObjectScript;
    use geo_kernel::kernel::control::CHANGE;
    use Field::*;
    let mut h = harness(
        "L = {Segment((0, 0), (1, 1)), Segment((1, 0), (2, 2))}\na = 2\nfield = $inputBox(a, _)\n\
         A = (1, 2)\nB = (3, 1)\nM = Midpoint(A, B)",
    );
    let edits = [(Thickness, "6"), (LineType, "3"), (LineOpacity, "39")];
    for (field, value) in edits {
        open(&mut h, "L");
        set(&mut h, field, value);
    }
    // The reference stores the stroke on the list. Its anonymous Segment
    // commands have no separate style tags in the archive.
    let path = format!(
        "{}/../../golden/ggb/saved/saved-property-window-002.xml",
        env!("CARGO_MANIFEST_DIR")
    );
    let xml = std::fs::read_to_string(path).unwrap();
    let element = &xml[xml.find(r#"<element type="list" label="L">"#).unwrap()..];
    let element = &element[..element.find("</element>").unwrap()];
    assert!(
        element.contains(r#"<lineStyle thickness="6" type="20" typeHidden="1" opacity="100"/>"#)
    );
    // the window shows whole percents: 39 % is 99 of 255, and the saved 100
    // shows as 39 %
    let line = h.state().wb.exported_style("L").unwrap().line.unwrap();
    assert_eq!(
        (line.thickness, line.kind, line.opacity),
        (Some(6), 20, Some(99))
    );
    assert_eq!((100.0_f64 * 100.0 / 255.0).round(), 39.0);
    for restored in reopened(&h.state().wb) {
        let l = restored.construction().id("L").unwrap();
        for (field, value) in edits {
            assert_eq!(restored.property_value(l, field), value, "{field:?}");
        }
    }
    let reference = witness("saved-property-window-002");
    open(&mut h, "field");
    write_script(&mut h, "Po zmianie", "SetValue(a, 5)");
    open(&mut h, "M");
    set(&mut h, Name, "Mid");
    assert_eq!(
        reference.object_script("field", CHANGE),
        ObjectScript::Ggb("SetValue(a, 5)")
    );
    assert!(reference.construction().id("Mid").is_some());
    for restored in reopened(&h.state().wb) {
        assert_eq!(
            restored.object_script("field", CHANGE),
            ObjectScript::Ggb("SetValue(a, 5)")
        );
        assert!(restored.construction().id("Mid").is_some());
    }
}

/// Members without a name that a command or a plain tuple makes keep the style
/// that the window gives their list.
#[test]
fn lists_of_inline_circles_and_points_keep_their_edited_style() {
    use Field::*;
    let mut h = harness(
        "A = (1, 0)\nB = (3, 4)\nC = {Circle(A, 1), Circle(A, B)}\n\
         P = {Midpoint(A, B), Midpoint(B, B)}\nQ = {(1, 1), (2, 3)}",
    );
    let edits = [
        ("C", Thickness, "7"),
        ("C", LineType, "2"),
        ("C", Color, "#C02040"),
        ("P", PointSize, "8"),
        ("P", PointStyle, "2"),
        ("P", Color, "#2040C0"),
        ("Q", PointSize, "7"),
        ("Q", PointStyle, "3"),
    ];
    for (label, field, value) in edits {
        open(&mut h, label);
        set(&mut h, field, value);
    }
    for restored in reopened(&h.state().wb) {
        for (label, field, value) in edits {
            let list = restored.construction().id(label).unwrap();
            assert_eq!(
                restored.property_value(list, field),
                value,
                "{label} {field:?}"
            );
        }
    }
}

/// The head of the Algebra view's row of `label`, and its editable number.
fn algebra_row(h: &mut Harness<'_, App>, label: &str) -> (String, Option<f64>) {
    let rows = h.state_mut().wb.rows();
    let row = rows.iter().find(|row| row.label == label).unwrap();
    (row.head.clone(), row.free_number)
}

#[test]
fn the_input_bar_shows_fractions_and_surds_and_the_window_switches_them() {
    use Field::*;
    let mut h = harness("");
    let input = h
        .ctx
        .read_response(egui::Id::unique("algebra_input"))
        .unwrap()
        .rect;
    click(&mut h, input.center());
    // `AlgebraInputD` evaluates with `EvalInfo.withSymbolic(true)`
    for line in ["a = sqrt(8)", "b = 1/2 + 1/3", "c = 9/4"] {
        h.event(Event::Text(line.to_owned()));
        h.run();
        h.key_press(egui::Key::Enter);
        h.run();
    }
    assert_eq!(algebra_row(&mut h, "a"), ("a = 2sqrt(2)".to_owned(), None));
    assert_eq!(algebra_row(&mut h, "b"), ("b = 5 / 6".to_owned(), None));
    // a quotient of two whole numbers stays a number to drag
    assert_eq!(algebra_row(&mut h, "c").1, Some(2.25));

    open(&mut h, "b");
    let b = h.state().wb.construction().id("b").unwrap();
    assert_eq!(h.state().wb.property_value(b, Symbolic), "true");
    set(&mut h, Symbolic, "false");
    assert_eq!(algebra_row(&mut h, "b").1, Some(5.0 / 6.0));
    assert!(h.state_mut().wb.undo());
    h.run();
    assert_eq!(algebra_row(&mut h, "b"), ("b = 5 / 6".to_owned(), None));

    // the file keeps the mode; a reopened surd has no cached form, as in
    // the reference, while a fraction shows again
    for mut wb in reopened(&h.state().wb) {
        let c = wb.construction();
        assert!(c.symbolic_mode(c.id("a").unwrap()));
        assert!(!c.symbolic_mode(c.id("c").unwrap()));
        let rows = wb.rows();
        let row = |label: &str| rows.iter().find(|row| row.label == label).unwrap();
        assert_eq!(row("b").head, "b = 5 / 6");
        assert_eq!(row("a").free_number, Some(8f64.sqrt()));
    }
}
