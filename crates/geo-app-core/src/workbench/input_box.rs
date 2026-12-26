// InputBoxProcessor.java at GeoGebra commit 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

use super::{Def, Id, Kind, Workbench};
use geo_kernel::algo::path::PathDef;
use geo_kernel::script::{find_top_level, text::literal};

impl Workbench {
    /// Commits the symbolic editor's input, keeping a failed submission for re-editing.
    pub fn submit_symbolic_input_box(&mut self, field: Id, source: &str) -> Result<(), String> {
        use geo_kernel::script::saved::Property;
        self.run_grouped(|w| {
            let c = w.construction();
            let link = c
                .editable_input_box_link(field)
                .filter(|_| c.symbolic_mode(field))
                .ok_or("the input box has no symbolic editor")?;
            let label = c.label(field).to_owned();
            let linked = c.label(link).to_owned();
            let had_draft = c.input_box_temporary_text(field).is_some();
            let detach = matches!(
                c.kind(link),
                Kind::Number | Kind::Angle | Kind::Function | Kind::List
            );
            let result = w.edit_symbolic_input_box(field, source);
            if result.is_err() && detach {
                let _ = w.run_command(&format!("SetValue({linked}, ?)"));
            }
            if result.is_err() || had_draft {
                let property = Property::InputBoxDraft {
                    label,
                    input: result.is_err().then(|| source.to_owned()),
                };
                w.note_change();
                property.apply(&mut w.construction)?;
                w.log.record_saved_property(property);
                w.version += 1;
            }
            result
        })
    }

    /// Interprets plain editor input as a new definition of the linked object.
    pub fn edit_symbolic_input_box(&mut self, field: Id, source: &str) -> Result<(), String> {
        let c = self.construction();
        let link = c
            .editable_input_box_link(field)
            .filter(|_| c.symbolic_mode(field))
            .ok_or("the input box has no symbolic editor")?;
        let label = c.label(link);
        let source = if c.kind(link) == Kind::Text {
            source
        } else {
            source.trim()
        };
        if c.input_box_temporary_text(field).is_none() && source == c.input_box_value_text(field) {
            return Ok(());
        }
        if matches!(
            c.def(link),
            Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
        ) {
            let (x, y) = self
                .probe_point(source)
                .ok_or("expected point coordinates")?;
            return self
                .move_point(link, x, y)
                .then_some(())
                .ok_or_else(|| "could not move the point".into());
        }
        let source = if source.is_empty() && c.kind(link) != Kind::Text {
            "?"
        } else {
            source
        };
        let line = match c.kind(link) {
            Kind::Text => format!("{label} = {}", literal(source)),
            Kind::Function | Kind::FunctionNVar => {
                let variables = c.function_variable(link).unwrap_or("x");
                format!("{label}({variables}) = {source}")
            }
            Kind::Line
                if find_top_level(source, '=').is_none()
                    && !source.starts_with("Line(")
                    && !source.starts_with("Line[") =>
            {
                format!("{label}: y = {source}")
            }
            Kind::Line | Kind::Conic | Kind::Circle if find_top_level(source, '=').is_some() => {
                format!("{label}: {source}")
            }
            Kind::List if !source.starts_with('{') => format!("{label} = {{{source}}}"),
            Kind::Vector if source.starts_with('(') => format!("{label} = Vector({source})"),
            Kind::Angle if source.parse::<f64>().is_ok() => format!("{label} = ({source})°"),
            _ => format!("{label} = {source}"),
        };
        self.outside_tool_use(|w| w.exec_lines_for_control(&[line], false, Some(field), false))
    }
}

#[cfg(test)]
#[test]
fn symbolic_input_box_edits_the_definition_and_preserves_its_kind() {
    let mut w = Workbench::from_script(
        "f(t) = t + 1\na = 1\nfield = $inputBox(f, _)\n$symbolic(field, true)\n\
         number = $inputBox(a, _)\n$symbolic(number, true)\nb = f(3)",
    )
    .unwrap();
    let c = w.construction();
    let id = c.id("field").unwrap();
    let number = c.id("number").unwrap();
    assert_eq!(c.input_box_value_text(id), "t + 1");
    w.edit_symbolic_input_box(id, "t^2 - 1").unwrap();
    let c = w.construction();
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Number(8.0));
    assert_eq!(c.input_box_value_text(id), "t² - 1");
    assert!(w.edit_symbolic_input_box(number, "(3, 5)").is_err());
    let c = w.construction();
    assert_eq!(c.value(c.id("a").unwrap()), geo_kernel::Value::Number(1.0));
    assert!(w.undo());
    let c = w.construction();
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Number(4.0));
}

#[test]
fn an_invalid_symbolic_submission_is_reopened_and_undone() {
    let source = "a = 2\nb = 3 a\nfield = $inputBox(a, _)\n$symbolic(field, true)";
    let mut w = Workbench::from_script(source).unwrap();
    let field = w.construction().id("field").unwrap();
    assert!(w.submit_symbolic_input_box(field, "2 +").is_err());
    let c = w.construction();
    assert_eq!(c.input_box_temporary_text(field), Some("2 +"));
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Undefined);
    let mut restored = Workbench::default();
    assert!(restored
        .restore_text(&w.snapshot_text())
        .unwrap()
        .is_empty());
    let c = restored.construction();
    assert_eq!(
        c.input_box_temporary_text(c.id("field").unwrap()),
        Some("2 +")
    );
    let mut archived = Workbench::default();
    archived
        .load_bytes(&w.export_ggb(None).unwrap(), "input-box.ggb")
        .unwrap();
    let c = archived.construction();
    assert_eq!(
        c.input_box_temporary_text(c.id("field").unwrap()),
        Some("2 +")
    );
    w.submit_symbolic_input_box(field, "4").unwrap();
    assert_eq!(w.construction().input_box_value_text(field), "4");
    assert!(w.undo());
    assert_eq!(w.construction().input_box_value_text(field), "2 +");
    assert!(w.undo());
    assert_eq!(w.construction().input_box_value_text(field), "2");
}
