use super::{button, harness, moved, App};
use eframe::egui::{self, accesskit::Role};
use egui_kittest::{kittest::Queryable, Harness};
use geo_app_core::properties::Field;
use geo_app_core::text::{self, Label};
use geo_kernel::{Kind, Value};

const SAVED: &str = r#"<geogebra format="5.0"><construction>
<element type="numeric" label="a_{0}"><value val="3"/></element>
<element type="numeric" label="n"><value val="30"/></element>
<expression label="u_{1x}" exp="(a_{0} * cos(((n * pi)) / 180))"/>
<element type="numeric" label="u_{1x}"/>
<expression label="f" exp="f(x) = x^2" type="function"/>
<element type="function" label="f"/>
<command name="Point"><input a0="f"/><output a0="P"/></command>
<element type="point" label="P"><coords x="2" y="4" z="1"/><pathParameter t="2"/></element>
</construction></geogebra>"#;

fn load(h: &mut Harness<'_, App>, xml: &str) {
    h.state_mut()
        .wb
        .load_bytes(xml.as_bytes(), "test.ggb")
        .unwrap();
    h.run();
}

fn text_shape<'a>(h: &'a Harness<'_, App>, text: &str) -> &'a egui::epaint::TextShape {
    let list = crate::algebra::geometry(&h.ctx).unwrap().viewport;
    h.output()
        .shapes
        .iter()
        .find_map(|clipped| {
            let egui::Shape::Text(shape) = &clipped.shape else {
                return None;
            };
            (list.contains(shape.pos) && shape.galley.text() == text).then_some(shape)
        })
        .unwrap_or_else(|| panic!("Algebra text missing: {text}"))
}

#[test]
fn the_opened_point_shows_its_command_and_can_be_redefined_from_its_row() {
    let mut h = harness("");
    load(&mut h, SAVED);
    let wb = &h.state().wb;
    let c = wb.construction();
    let point = c.id("P").unwrap();
    assert!(wb.snapshot_text().contains("$pointOnPath(f,"));
    assert_eq!(wb.property_value(point, Field::Definition), "Point(f)");
    let row = wb
        .current_rows()
        .iter()
        .find(|row| row.id == point)
        .unwrap();
    assert_eq!(geo_app_core::protocol::definition(c, Some(row)), "Point(f)");

    let text = text_shape(&h, "P = Point(f)");
    let at = text.pos + egui::vec2(12.0, text.galley.size().y / 2.0);
    moved(&mut h, at);
    // The harness defaults to quarter-second frames, wider than the
    // double-click window. Deliver the two clicks at pointer cadence.
    let now = h.ctx.input(|input| input.time);
    for (frame, pressed) in [true, false, true, false].into_iter().enumerate() {
        h.input_mut().time = Some(now + (frame + 1) as f64 / 60.0);
        button(&mut h, at, pressed);
    }
    h.run();
    let dialog = h.state().redefine.as_ref().expect("row editor");
    assert!(dialog.inline);
    assert_eq!(dialog.text, "Point(f)");
    let field = crate::algebra::row_id("P").with("edit");
    assert!(h.ctx.memory(|memory| memory.has_focus(field)));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run();
    h.input_mut().events.push(egui::Event::Copy);
    h.step();
    assert!(h.output().platform_output.commands.iter().any(|command| {
        matches!(command, egui::OutputCommand::CopyText(text) if text == "Point(f)")
    }));
    h.input_mut()
        .events
        .push(egui::Event::Text("(3, 5)".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    assert!(h.state().redefine.is_none());
    let c = h.state().wb.construction();
    let p = c.id("P").unwrap();
    assert_eq!(c.kind(p), Kind::Point);
    assert_eq!(c.value(p), Value::Point { x: 3.0, y: 5.0 });
    assert!(h.state_mut().wb.undo());
    let c = h.state().wb.construction();
    assert_eq!(c.value(c.id("P").unwrap()), Value::Point { x: 2.0, y: 4.0 });
}

#[test]
fn the_opened_arithmetic_row_typesets_indices_and_prints_its_expression() {
    let mut h = harness("");
    load(&mut h, SAVED);
    let row = h
        .state()
        .wb
        .current_rows()
        .iter()
        .find(|row| row.label == "u_{1x}")
        .unwrap();
    // RealFiles.getDefinition(StringTemplate.defaultTemplate), from the
    // pinned reference with the construction above.
    assert_eq!(row.head, "u_{1x} = a_{0} cos((n π) / 180)");
    let shape = text_shape(&h, "u1x = a0 cos((n π) / 180)");
    let glyphs = &shape.galley.rows[0].glyphs;
    assert!(glyphs[1].pos.x > glyphs[0].pos.x && glyphs[1].pos.y > glyphs[0].pos.y);
    assert!(glyphs[1].line_height < glyphs[0].line_height);
}

#[test]
fn definitions_clip_before_the_controls_at_default_and_narrow_widths() {
    let name = "LongSegmentNameForCheckingTheAlgebraRow";
    let mut h = harness(&format!(
        "A = (0, 0)\nB = (1, 0)\n{name} = Segment(A, B)\nP = Point({name})"
    ));
    let expected = format!("P = Point({name})");
    for width in [None, Some(430.0)] {
        if let Some(width) = width {
            h.set_size(egui::vec2(width, 360.0));
            h.run();
            assert!(crate::algebra::geometry(&h.ctx).unwrap().width < 230.0);
        }
        let play = h
            .get_by_role_and_label(Role::CheckBox, "Animacja: P")
            .rect();
        let painted = h
            .output()
            .shapes
            .iter()
            .find_map(|clipped| {
                let egui::Shape::Text(shape) = &clipped.shape else {
                    return None;
                };
                (shape.galley.text() == expected).then_some((clipped.clip_rect, shape))
            })
            .expect("path definition");
        let (clip, text) = painted;
        assert!(text.pos.x + text.galley.size().x > play.left());
        assert!(clip.right() <= play.left());
        super::click(&mut h, play.center());
        assert!(h.state().wb.construction().animation_running());
        super::click(&mut h, play.center());
        assert!(!h.state().wb.construction().animation_running());
    }
}

#[test]
fn loading_reports_losses_in_polish_and_asks_once_about_scripts() {
    let mut h = harness("");
    let good = r#"<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/><fixed val="true"/><auxiliary val="true"/></element>
<element type="text" label="note"><value val="Hello"/><startPoint exp="A"/></element>
</construction></geogebra>"#;
    load(&mut h, good);
    assert!(h.state().wb.notice.is_none());

    let partial = good.replace("</construction>", r#"
<command name="UnsupportedCommand"><input a0="A"/><output a0="Missing"/></command>
<element type="numeric" label="a"><value val="3"/><condition showObject="A"/><ggbscript onUpdate="SetValue(a, 4)"/></element>
</construction>"#);
    load(&mut h, &partial);
    let notice = h.state().wb.notice.clone().expect("the import lost data");
    assert_eq!(
        notice,
        "Pominięte obiekty: 1 (jądro ich nie obsługuje). Nie udało się wczytać warunku widoczności obiektu „a”."
    );
    h.get_by_label(&notice);
    h.get_by_label(text::label(Label::ScriptsConsent));
    h.get_by_label(text::label(Label::ScriptsDontRun)).click();
    h.run();
    assert!(h
        .query_by_label(text::label(Label::ScriptsConsent))
        .is_none());

    let unreadable = partial.replace(
        "<value val=\"3\"/>",
        "<value val=\"3\"/><pointSize val=\"x\"/>",
    );
    let error = h
        .state_mut()
        .wb
        .load_bytes(unreadable.as_bytes(), "test.ggb")
        .unwrap_err();
    assert_eq!(
        error,
        "test.ggb: Nie można odczytać liczby w znaczniku <pointSize> obiektu „a”."
    );
}
