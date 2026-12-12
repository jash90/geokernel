//! The algebra list lays out only the rows in its viewport: the list must
//! look and scroll exactly as with every row laid out, and the harness
//! must name every row, laid out or not. A row with the keyboard focus
//! keeps it while scrolled out of view.

use crate::algebra::{self, ALL_ROWS};
use crate::geom::ToEgui;
use crate::headless::{Headless, Profile, Widget, WidgetKind};
use crate::workbench::Workbench;
use eframe::egui::{
    vec2, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase,
};

const DT: f64 = 1.0 / 60.0;

/// Free numbers, free points and segments mixed: rows of both heights,
/// and number rows among the rows scrolled past.
fn script(groups: usize) -> String {
    let mut s = String::new();
    for i in 0..groups {
        s += &format!(
            "a_{{{i}}} = {i}\nP_{{{i}}} = ({i}, 0)\nQ_{{{i}}} = ({i}, 1)\n\
             s_{{{i}}} = Segment(P_{{{i}}}, Q_{{{i}}})\n"
        );
    }
    s
}

fn window(script: &str) -> Headless {
    let wb = Workbench::from_script(script).unwrap();
    Headless::new(wb, None, Profile::Desktop, (1400.0, 900.0), 1.0)
}

/// One frame, with every row laid out or only the visible ones.
fn frame(h: &mut Headless, all: bool, events: Vec<Event>) {
    ALL_ROWS.with(|a| a.set(all));
    h.frame(DT, events);
    ALL_ROWS.with(|a| a.set(false));
}

fn list_middle(h: &Headless) -> Pos2 {
    h.app.regions.algebra.egui().center()
}

fn wheel(dy: f32) -> Event {
    Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, dy),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers: Modifiers::NONE,
    }
}

fn click(h: &mut Headless, all: bool, p: Pos2) {
    for e in [
        Event::PointerMoved(p),
        press(p, true),
        press(p, false),
        Event::PointerMoved(list_middle(h)),
    ] {
        frame(h, all, vec![e]);
    }
}

fn press(p: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Scrolls the list by `dy` points (negative: down) and lets the scroll
/// animation finish.
fn scroll(h: &mut Headless, all: bool, dy: f32) {
    let at = list_middle(h);
    frame(h, all, vec![Event::PointerMoved(at), wheel(dy)]);
    for _ in 0..40 {
        frame(h, all, vec![]);
    }
}

/// The rows' click areas and the value fields, as the harness names them.
fn rows(h: &Headless) -> Vec<Widget> {
    h.widgets()
        .into_iter()
        .filter(|w| {
            matches!(
                w.kind,
                WidgetKind::Row | WidgetKind::RowMarker | WidgetKind::RowMenu
            )
        })
        .collect()
}

/// The value fields in the list's viewport.
fn fields(h: &Headless) -> Vec<Widget> {
    let view = algebra::geometry(h.ctx()).unwrap().viewport;
    h.widgets()
        .into_iter()
        .filter(|w| w.kind == WidgetKind::RowValue && w.rect.intersects(view))
        .collect()
}

#[test]
fn the_visible_rows_are_laid_out_as_with_all_rows() {
    let s = script(30);
    let mut fast = window(&s);
    let mut full = window(&s);
    for _ in 0..4 {
        frame(&mut fast, false, vec![]);
        frame(&mut full, true, vec![]);
    }
    let n = fast.app.wb.construction().len();
    let mut offsets = Vec::new();
    for dy in [0.0, -700.0, -1530.0, -2600.0, -100_000.0, 1900.0, -333.0] {
        scroll(&mut fast, false, dy);
        scroll(&mut full, true, dy);
        let (g, gf) = (
            algebra::geometry(fast.ctx()).unwrap(),
            algebra::geometry(full.ctx()).unwrap(),
        );
        // The content (so the scroll bar), the viewport and the offset.
        assert_eq!(g, gf, "after scrolling by {dy}");
        offsets.push(g.offset);
        // Every row where it is with all rows laid out, whether laid out
        // here or placed from the model, and in view the same.
        let (r, rf) = (rows(&fast), rows(&full));
        assert_eq!(r.len(), 3 * n, "after scrolling by {dy}: rows named");
        assert_eq!(r, rf, "after scrolling by {dy}");
        assert!(r
            .iter()
            .all(|w| w.object.as_deref() == Some(w.label.as_str())));
        assert_eq!(fields(&fast), fields(&full), "after scrolling by {dy}");
        // Only the rows in view (and none left out) are laid out.
        let shown = r.iter().filter(|w| w.visible).count();
        assert!(shown > 0 && shown < 3 * n / 2, "{shown} widgets in view");
    }
    // The offsets were different, and reached the end of the list.
    let max = offsets.iter().copied().fold(0.0, f32::max);
    assert!(offsets.windows(2).all(|w| w[0] != w[1]), "{offsets:?}");
    let g = algebra::geometry(fast.ctx()).unwrap();
    assert!(
        (max - (g.content.y - g.viewport.height())).abs() < 1.0,
        "{offsets:?}"
    );
}

/// The rows of a list taller than its panel, from the model: every object
/// once, in order, each a row height below the previous one.
#[test]
fn rows_outside_the_viewport_are_named_and_placed() {
    let mut h = window(&script(12));
    for _ in 0..4 {
        frame(&mut h, false, vec![]);
    }
    scroll(&mut h, false, -900.0);
    let c = h.app.wb.construction();
    let labels: Vec<String> = c.ids().map(|id| c.label(id).to_owned()).collect();
    let bodies: Vec<Widget> = rows(&h)
        .into_iter()
        .filter(|w| w.kind == WidgetKind::Row)
        .collect();
    let names: Vec<&str> = bodies.iter().map(|w| w.label.as_str()).collect();
    assert_eq!(names, labels);
    for pair in bodies.windows(2) {
        assert!(pair[1].rect.top() >= pair[0].rect.bottom() - 0.5);
        assert!(pair[1].rect.top() <= pair[0].rect.bottom() + 0.5);
    }
    let hidden = bodies.iter().filter(|w| !w.visible).count();
    assert!(
        hidden > 0 && hidden < bodies.len(),
        "{hidden} of {} hidden",
        bodies.len()
    );
}

/// Types into the value field of `n`, scrolls the list by `away` and back
/// if asked, and presses Enter: the value `n` then has.
fn type_into_number(away: Option<f32>) -> f64 {
    let mut s = "n = 5\n".to_owned();
    s += &script(15);
    let mut h = window(&s);
    for _ in 0..4 {
        frame(&mut h, false, vec![]);
    }
    let field = h
        .widgets()
        .into_iter()
        .find(|w| w.kind == WidgetKind::RowValue && w.object.as_deref() == Some("n"))
        .expect("the value field of n");
    click(&mut h, false, field.rect.center());
    let focused = h.ctx().memory(|m| m.focused());
    assert!(focused.is_some(), "the field has no focus");
    // The field selected its text when it took the focus: typing
    // replaces it.
    frame(&mut h, false, vec![]);
    frame(&mut h, false, vec![Event::Text("12.25".into())]);
    if let Some(dy) = away {
        scroll(&mut h, false, dy);
        let n_row = rows(&h)
            .into_iter()
            .find(|w| w.kind == WidgetKind::Row && w.label == "n")
            .unwrap();
        assert!(!n_row.visible, "the row of n is still in view");
        assert_eq!(h.ctx().memory(|m| m.focused()), focused, "focus lost");
        scroll(&mut h, false, -dy);
        assert_eq!(h.ctx().memory(|m| m.focused()), focused, "focus lost");
    }
    frame(
        &mut h,
        false,
        vec![key(Key::Enter, true), key(Key::Enter, false)],
    );
    frame(&mut h, false, vec![]);
    let c = h.app.wb.construction();
    match c.value(c.id("n").unwrap()) {
        geo_kernel::kernel::Value::Number(v) => v,
        v => panic!("n is {v:?}"),
    }
}

fn key(k: Key, pressed: bool) -> Event {
    crate::headless::key(k, pressed, Modifiers::NONE)
}

#[test]
fn a_number_being_typed_keeps_its_text_and_focus_while_scrolled_out() {
    let typed = type_into_number(None);
    assert_eq!(typed, 12.25, "typing into the field");
    assert_eq!(type_into_number(Some(-2500.0)), typed);
}

/// A settled frame lays out only the rows in its viewport: the heights of
/// the others were measured when their content last changed, so they ask
/// for no layout (their anchors sit past the canvas's right edge, so the
/// drawing asks for none either).
#[test]
fn off_screen_rows_ask_for_no_layout() {
    use geo_kernel::script::text::literal;
    use std::fmt::Write;

    let mut s = String::new();
    for i in 0..60 {
        let formula = literal(&format!(r"\frac{{{i}}}{{x^2}}"));
        writeln!(s, "t_{{{i}}} = {formula}").unwrap();
        writeln!(
            s,
            "$textProperties(t_{{{i}}}, true, -, -, -, -, screen, 30000, 50)"
        )
        .unwrap();
    }
    let mut h = window(&s);
    for _ in 0..4 {
        frame(&mut h, false, vec![]);
    }
    scroll(&mut h, false, -4000.0);
    let before = crate::latex::cache_lookups();
    frame(&mut h, false, vec![]);
    let asked = crate::latex::cache_lookups() - before;
    let shown = rows(&h)
        .iter()
        .filter(|w| w.kind == WidgetKind::Row && w.visible)
        .count();
    assert!(shown > 0 && shown < 30, "{shown} rows in view");
    assert!(
        asked < shown as u64 + 2,
        "{asked} layouts asked for {shown} rows in view"
    );
}

/// A saved `<algebra labelVisible="false"/>` hides the row's label but
/// keeps its value and the value field, as the reference's
/// `getLaTeXDescriptionRHS` does (`GeoElement.java:4150`).
#[test]
fn a_saved_hidden_algebra_label_hides_the_label_and_keeps_the_value() {
    use eframe::egui::Shape;
    use geo_kernel::kernel::Value;

    let xml = br#"<geogebra format="5.0"><construction>
        <expression label="A" exp="(1, 2)" type="point"/>
        <element type="point" label="A">
            <coords x="1" y="2" z="1"/><algebra labelVisible="false"/>
        </element>
        <expression label="B" exp="(3, 4)" type="point"/>
        <element type="point" label="B">
            <coords x="3" y="4" z="1"/>
        </element>
        <expression label="s" exp="Segment(A, B)" type="segment"/>
        <element type="segment" label="s">
            <algebra labelVisible="false"/>
        </element>
        <expression label="n" exp="5" type="numeric"/>
        <element type="numeric" label="n">
            <value val="5"/><algebra labelVisible="false"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml, "hidden-labels.ggb").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1400.0, 900.0), 1.0);
    for _ in 0..4 {
        frame(&mut h, false, vec![]);
    }
    let painted: Vec<String> = h
        .last_output()
        .unwrap()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(text) => Some(text.galley.text().to_owned()),
            _ => None,
        })
        .collect();
    assert!(!painted.iter().any(|t| t == "A = (1, 2)"), "{painted:?}");
    assert!(painted.iter().any(|t| t == "(1, 2)"), "{painted:?}");
    assert!(painted.iter().any(|t| t == "B = (3, 4)"), "{painted:?}");
    // A dependent row keeps its definition on the right of the hidden
    // label, and its value line.
    assert!(
        !painted.iter().any(|t| t == "s = Segment(A, B)"),
        "{painted:?}"
    );
    assert!(painted.iter().any(|t| t == "Segment(A, B)"), "{painted:?}");
    // The hidden number keeps its editable field, and typing into it
    // still sets the value.
    let field = h
        .widgets()
        .into_iter()
        .find(|w| w.kind == WidgetKind::RowValue && w.object.as_deref() == Some("n"))
        .expect("the value field of n");
    click(&mut h, false, field.rect.center());
    frame(&mut h, false, vec![]);
    frame(&mut h, false, vec![Event::Text("7".into())]);
    frame(
        &mut h,
        false,
        vec![key(Key::Enter, true), key(Key::Enter, false)],
    );
    frame(&mut h, false, vec![]);
    let c = h.app.wb.construction();
    match c.value(c.id("n").unwrap()) {
        Value::Number(v) => assert_eq!(v, 7.0),
        v => panic!("n is {v:?}"),
    }
}

/// Plain text in the selected box and the menu uses the scaled plain
/// face, even when the list stores a different face for formatted items.
#[test]
fn drop_down_box_and_options_use_the_scaled_plain_face() {
    use eframe::egui::{FontFamily, Shape};
    use geo_app_core::properties::Field;
    let mut h = window("L = {1.25, 2.5, 3.75}");
    for (field, value) in [
        (Field::ListAsCombo, "true"),
        (Field::TextSerif, "true"),
        (Field::TextBold, "true"),
        (Field::TextItalic, "true"),
        (Field::TextSize, "125"),
    ] {
        h.app
            .wb
            .edit_property(&["L".to_owned()], field, value, None)
            .unwrap();
    }
    frame(&mut h, false, vec![]);
    let list = h.app.wb.construction().id("L").unwrap();
    let look = geo_app_core::widget::Look::of(
        h.app.wb.construction(),
        h.app.wb.palette().imported_style(list),
        list,
    );
    assert!(look.serif && look.bold && look.italic, "{look:?}");
    let size = (geo_app_core::describe::font_size() * look.multiplier as f32).trunc();
    let bounds = h
        .app
        .input_box_rects
        .iter()
        .find(|(id, _)| *id == list)
        .map(|&(_, rect)| rect.egui())
        .expect("the box is painted");
    let check_text = |h: &Headless, item: &str, in_box: bool| {
        let mut matches = h.last_output().unwrap().shapes.iter().filter_map(|s| {
            let Shape::Text(text) = &s.shape else {
                return None;
            };
            let at = text.pos;
            let inside = if in_box {
                bounds.contains(at)
            } else {
                at.y > bounds.bottom() && at.x >= bounds.left()
            };
            (inside && text.galley.text() == item).then_some(text)
        });
        let text = matches
            .next()
            .unwrap_or_else(|| panic!("missing {item}, in_box={in_box}"));
        assert!(matches.next().is_none(), "extra bold pass for {item}");
        let format = &text.galley.job.sections[0].format;
        assert_eq!(format.font_id.family, FontFamily::Proportional, "{item}");
        assert_eq!(format.font_id.size, size, "{item}");
        assert!(!format.italics, "{item}");
    };
    check_text(&h, "1.25", true);
    click(&mut h, false, bounds.center());
    assert_eq!(h.app.open_drop_down, Some(list));
    for item in ["1.25", "2.5", "3.75"] {
        check_text(&h, item, false);
    }
}

#[test]
fn drop_down_box_and_options_follow_document_rounding() {
    use eframe::egui::Shape;
    use geo_app_core::options::Opt;
    let xml = br#"<geogebra format="5.0">
        <kernel><decimals val="2"/></kernel>
        <construction>
            <expression label="L" exp="{12.34567, 0.123456}"/>
            <element type="list" label="L">
                <show object="true" label="false"/>
                <labelOffset x="100" y="100"/>
                <comboBox val="true"/><decimals val="4"/>
            </element>
        </construction>
    </geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml, "rounding.ggb").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (1400.0, 900.0), 1.0);
    let list = h.app.wb.construction().id("L").unwrap();
    let count = |h: &Headless, value: &str| {
        h.last_output()
            .unwrap()
            .shapes
            .iter()
            .filter(|s| matches!(&s.shape, Shape::Text(text) if text.galley.text() == value))
            .count()
    };
    for _ in 0..3 {
        frame(&mut h, false, vec![]);
    }
    assert_eq!(count(&h, "12.35"), 1);
    h.app.wb.set_option(Opt::Rounding, "10").unwrap();
    frame(&mut h, false, vec![]);
    assert_eq!(count(&h, "12.346"), 1);
    let bounds = h
        .app
        .input_box_rects
        .iter()
        .find(|(id, _)| *id == list)
        .map(|&(_, rect)| rect.egui())
        .expect("the box is painted");
    click(&mut h, false, bounds.center());
    assert_eq!(h.app.open_drop_down, Some(list));
    assert_eq!(count(&h, "12.346"), 2);
    assert_eq!(count(&h, "0.12346"), 1);
}
