// InputBoxProcessor.java at GeoGebra commit 112919f2d450ec7430a5cd3b65dba226fdc43b74.
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

use super::{Def, Id, Kind, Workbench};
use geo_kernel::algo::{path::PathDef, point::CoordMode};
use geo_kernel::script::{
    find_top_level, is_vector_label, saved::Property, split_list_literal, text::literal,
};

/// SymbolicEditor.addDegree inserts a second key (before dispatching the
/// original one) only for a digit typed into a simple numeric angle.
pub fn editor_add_degree(text: &mut String, key: &str) -> bool {
    if !matches!(key.as_bytes(), [b'0'..=b'9']) || text.trim().parse::<f64>().is_err() {
        return false;
    }
    text.push('°');
    true
}

fn direct_object(c: &geo_kernel::Construction, mut name: &str) -> Option<Id> {
    loop {
        if let Some(rest) = name.strip_prefix('+') {
            name = rest.trim_start();
        } else if let Some(inside) = name.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            name = inside.trim();
        } else {
            return c.resolve_label(name);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    Script,
    Typed,
    Formula,
}

impl Workbench {
    /// The two values of GeoInputBox.validate for a symbolic edit.
    /// Only the temporary expression is evaluated. The linked object,
    /// its dependents and the box retain the submitted value.
    pub fn validate_editor_input(
        &mut self,
        label: &str,
        draft: &str,
    ) -> Result<(String, bool), String> {
        let c = &mut self.construction;
        let field = c
            .id(label)
            .filter(|&id| c.kind(id) == Kind::InputBox && c.symbolic_mode(id))
            .ok_or("expected a symbolic input box")?;
        let link = c
            .editable_input_box_link(field)
            .ok_or("the input box has no editor")?;
        let kind = c.kind(link);
        let old_list = c.elements(link).filter(|list| !list.is_empty());
        let matrix = old_list.is_some_and(|list| list.is_matrix());
        let flat_list =
            kind == Kind::List && !matrix && (old_list.is_none() || c.has_list_editor(link));
        let edited = if kind == Kind::Text {
            draft.to_owned()
        } else {
            let serialize =
                |text: &str| geo_kernel::kernel::control::editor_state(text, kind == Kind::Vector);
            serialize(draft)
                .or_else(|| serialize(&c.input_box_edit_text(field)))
                .unwrap_or_else(|| "?".to_owned())
        };
        let draft = edited.as_str();
        let content = if kind == Kind::Line && draft != "?" {
            if let Some(rhs) = draft.strip_prefix("f(x)=") {
                format!("y={rhs}")
            } else if !draft.contains(['=', '[']) {
                format!("y={draft}")
            } else {
                draft.to_owned()
            }
        } else if kind == Kind::Point && c.coordinate_mode(link) == Some(CoordMode::Complex) {
            draft.replace('I', "i")
        } else {
            draft.to_owned()
        };
        let content = if flat_list {
            format!("{{{content}}}")
        } else {
            content
        };
        let parsed = plain_input(&content, !flat_list);
        if c.input_box_refuses(&parsed, true) || content.contains(['\n', '\r']) {
            return Ok((content, false));
        }
        // evaluateToGeoElement returns an existing object unchanged. Its
        // class must satisfy RuleCollectionSymbolic before any coercion
        // from an expression into a point, angle or constant function.
        if let Some(existing) = direct_object(c, &parsed) {
            let from = if kind == Kind::Circle {
                Kind::Conic
            } else {
                kind
            };
            let to = c.kind(existing);
            let accepted = from == to
                || (from == Kind::Conic && to == Kind::Circle)
                || (from == Kind::Number && to == Kind::Angle);
            return Ok((content, accepted));
        }
        let element_type = old_list.map(element_kind).unwrap_or(Some(Kind::Number));
        let old_condition = c.is_boolean_function(link);
        let prefix = if kind == Kind::Vector {
            "vEditor"
        } else {
            "Editor"
        };
        let name = (0..=c.len())
            .map(|n| format!("{prefix}{n}"))
            .find(|name| c.id(name).is_none())
            .expect("one free name");
        let line = match kind {
            Kind::Function | Kind::FunctionNVar => {
                let vars = c.function_variable(link).unwrap_or("x");
                format!("{name}({vars}) = {parsed}")
            }
            _ if is_equation(kind) => format!("{name}: {parsed}"),
            _ => format!("{name} = {parsed}"),
        };
        let before = c.checkpoint();
        let valid =
            geo_kernel::expr::with_evaluation_budget(geo_kernel::expr::MAX_EVALUATION_WORK, || {
                let Ok(Some(value)) = geo_kernel::script::exec(c, &line) else {
                    return false;
                };
                let actual = input_kind(c.kind(value));
                if kind == Kind::Point && actual == Kind::Number {
                    return true;
                }
                if input_kind(kind) != actual || c.is_boolean_function(value) != old_condition {
                    return false;
                }
                if kind != Kind::List {
                    return true;
                }
                if let Some(list) = c.elements(value) {
                    return list.is_empty() || element_kind(list) == element_type;
                }
                // A matrix containing only placeholders evaluates to an
                // undefined list. The editor still has typed rows, and
                // RuleCollectionSymbolic compares their type, not values.
                matrix && blank_matrix(&content)
            });
        c.rollback(before)
            .map_err(|_| "the editor could not discard the preview")?;
        Ok((content, valid))
    }

    /// Takes the text typed in an input box (`GeoInputBox.updateLinkedGeo`):
    /// it becomes the definition of the linked object, or stays in the box
    /// while the object is undefined.
    pub fn submit_input_box(&mut self, field: Id, source: &str) -> Result<(), String> {
        self.enter_in_input_box(field, source, true)
    }

    /// The symbolic editor has already handled the individual keys,
    /// including automatic insertion of a degree sign. Pasting an
    /// expression into that editor does not simulate typing its digits.
    pub fn submit_editor(&mut self, field: Id, source: &str) -> Result<(), String> {
        self.apply_input(field, source, Input::Formula)
    }

    /// `typed` text comes from an editor, other text from `SetValue`.
    pub(crate) fn enter_in_input_box(
        &mut self,
        field: Id,
        source: &str,
        typed: bool,
    ) -> Result<(), String> {
        self.apply_input(
            field,
            source,
            if typed { Input::Typed } else { Input::Script },
        )
    }

    fn apply_input(&mut self, field: Id, source: &str, input: Input) -> Result<(), String> {
        self.run_grouped(|w| {
            let c = w.construction();
            let link = c
                .editable_input_box_link(field)
                .ok_or("the input box has no editor")?;
            let label = c.label(field).to_owned();
            let linked = c.label(link).to_owned();
            let drafts: Vec<_> = c
                .input_box_drafts(link)
                .into_iter()
                .map(|id| {
                    let text = c.input_box_temporary_text(id).map(str::to_owned);
                    (c.label(id).to_owned(), text)
                })
                .collect();
            for (label, _) in &drafts {
                w.set_input_box_draft(label.clone(), None)?;
            }
            let c = w.construction();
            let Some(link) = c.id(&linked) else {
                return Err("the input box has no editor".into());
            };
            let independent = c.reads(link).is_empty();
            // A definition that reads what reads the object is refused with
            // no text (`CircularDefinitionException`).
            let circular = geo_kernel::expr::expression_names(source)
                .into_iter()
                .filter_map(|name| c.resolve_label(name))
                .any(|id| reads_through(c, id, link));
            let kind = c.kind(link);
            // the edit can number the objects anew
            let formula_editor = input != Input::Script && c.symbolic_mode(field);
            // An exception is an error of the text for the handler of the box,
            // and nobody else sees it.
            let result = w.reporting_exceptions(crate::errors::REPLACE_FAILED, |w| {
                w.edit_input_box(field, source, input)
            });
            // `InputBoxProcessor.makeGeoIndependent` rebuilds a dependent
            // object and with it the box, which saves its text with the
            // formula of the symbolic editor only.
            let keep = !circular && (independent || formula_editor);
            let mut input = (result.is_err() && keep).then_some(source);
            if result.is_err() {
                w.make_input_undefined(&linked);
                // an undefined Boolean is false
                let link = w.construction.id(&linked);
                input = input.filter(|_| {
                    link.is_some_and(|link| w.construction.kind(link) != Kind::Boolean)
                });
            }
            if let Some(input) = input {
                w.set_input_box_draft(label.clone(), Some(input.to_owned()))?;
            }
            // Another box of the still undefined object keeps its wrong text.
            if result.is_err() && kind != Kind::Boolean {
                for (other, text) in drafts {
                    if other != label && text.is_some() {
                        w.set_input_box_draft(other, text)?;
                    }
                }
            }
            result
        })
    }

    fn set_input_box_draft(&mut self, label: String, input: Option<String>) -> Result<(), String> {
        self.save_property(Property::InputBoxDraft { label, input })
    }

    /// `makeGeoIndependent` and `SetValue(linked, ?)` after a wrong text.
    fn make_input_undefined(&mut self, label: &str) {
        let c = self.construction();
        let Some(id) = c.id(label) else { return };
        let kind = c.kind(id);
        let boolean = c.is_boolean_function(id);
        let line = match kind {
            // an undefined object of the same kind: the box shows no text
            Kind::List => format!("{label} = If(false, {{}})"),
            Kind::Angle => format!("{label} = ?°"),
            Kind::Number => format!("{label} = ?"),
            Kind::Point if c.coordinate_mode(id) == Some(CoordMode::Complex) => {
                format!("{label} = $point(?, ?)")
            }
            // it stays a free one, which can be moved
            Kind::Point => format!("{label} = $point(0, 0)"),
            Kind::Vector => format!("{label} = $vector(0, 0)"),
            Kind::Boolean => format!("{label} = $checkBox(false, _)"),
            Kind::Function | Kind::FunctionNVar => {
                let variables = c.function_variable(id).unwrap_or("x");
                // it stays a Boolean function
                let compared = if boolean {
                    format!(" < {variables}")
                } else {
                    String::new()
                };
                format!("{label}({variables}) = ?{compared}")
            }
            _ => match equation_of_value(c, kind, id).filter(|_| !c.reads(id).is_empty()) {
                Some(equation) => format!("{label}: {equation}"),
                None => String::new(),
            },
        };
        let defined = boolean || line.is_empty() || is_equation(kind) || line.ends_with("(0, 0)");
        if !line.is_empty() {
            let _ = self.replace_definition(&line, kind, None);
        }
        if defined {
            let label = label.to_owned();
            let _ = self.save_property(Property::UndefinedValue { label });
        }
    }

    /// Reads the text of an input box as a new definition of the linked
    /// object (`InputBoxProcessor.updateLinkedGeoNoErrorHandling`).
    fn edit_input_box(&mut self, field: Id, source: &str, input: Input) -> Result<(), String> {
        let typed = input != Input::Script;
        let c = self.construction();
        let link = c
            .editable_input_box_link(field)
            .ok_or("the input box has no editor")?;
        let symbolic = c.symbolic_mode(field);
        let label = c.label(link).to_owned();
        let kind = c.kind(link);
        if kind == Kind::Text {
            let line = format!("{label} = {}", literal(&source.replace('\u{2212}', "-")));
            return self.replace_input(field, kind, line);
        }
        // shortcut: a list that a wrong text emptied is a matrix when the next
        // text is one; GeoGebra keeps the shape of the old list
        let elements = c.elements(link).filter(|list| !list.is_empty());
        let shapeless = elements.is_none() && source.trim_start().starts_with("{{");
        let matrix = kind == Kind::List && elements.map_or(shapeless, |list| list.is_matrix());
        // `GeoList.hasSpecialEditor`
        let flat_list = symbolic
            && kind == Kind::List
            && !matrix
            && (elements.is_none() || c.has_list_editor(link));
        let source = plain_input(source, !flat_list);
        let mut source = euler_products(c, own_name_removed(&source, &label, kind));
        if typed && symbolic && kind == Kind::Vector {
            source = vector_of_column(&source).unwrap_or(source);
        }
        if symbolic && (matrix || matches!(kind, Kind::Point | Kind::Vector)) {
            source = completed(&source);
        }
        if source.is_empty() {
            source.push('?');
        }
        if self
            .construction
            .input_box_refuses(&source, typed && symbolic)
        {
            return Err("an input box takes no command and no such name".into());
        }
        if matches!(
            self.construction.def(link),
            Def::Path(PathDef::On { .. } | PathDef::InRegion { .. })
        ) {
            let source = match self.construction.input_box_number(&source) {
                Some(value) if value.is_nan() => return Ok(()),
                Some(value) => format!("({value}, 0)"),
                None => source,
            };
            let (x, y) = self
                .probe_point(&source)
                .ok_or("expected point coordinates")?;
            // false when the point stays where it was
            self.move_point(link, x, y);
            return Ok(());
        }
        if kind == Kind::Angle
            && symbolic
            && direct_object(c, &source).is_some_and(|id| c.kind(id) == Kind::Number)
        {
            return Err("a numeric object cannot replace an angle".into());
        }
        if kind == Kind::Angle && input == Input::Typed && !source.contains('°') {
            // `InputFieldKeyListener.keyReleased`, `SymbolicEditor.addDegree`:
            // the first digit gets the sign, and the caret stays before it
            let number = if symbolic {
                source.trim_start_matches(['-', '+', '.'])
            } else {
                &source
            };
            if number.starts_with(|ch: char| ch.is_ascii_digit()) {
                source.push('°');
            }
        }
        let c = self.construction();
        if !symbolic && matches!(kind, Kind::Number | Kind::Angle) {
            if let Some((min, max)) = c.slider_interval(link) {
                // `maybeClampInputForNumeric`
                let rounding = c
                    .appearance(field)
                    .input_rounding
                    .unwrap_or(c.number_rounding());
                let value = self.read(&source)?.number(&self.construction);
                match value {
                    Some(value) if value < min => source = rounding.text(min),
                    Some(value) if value > max => source = rounding.text(max),
                    _ => {}
                }
            }
        }
        let c = self.construction();
        let reads_itself = geo_kernel::expr::expression_names(&source)
            .into_iter()
            .any(|name| c.resolve_label(name) == Some(link));
        if reads_itself
            && c.reads(link).is_empty()
            && matches!(
                kind,
                Kind::Number | Kind::Angle | Kind::Boolean | Kind::Point | Kind::Vector
            )
        {
            // `Construction.replace` of an independent object that the new
            // definition reads: it takes the value, and widens a slider
            // (`extendMinMax`).
            if kind == Kind::Number && c.slider_interval(link).is_some() {
                if let Some(value) = self.read(&source)?.number(&self.construction) {
                    return self.define(&format!("{label} = {value}"));
                }
            }
            return self.set_value(&label, &source);
        }
        let free = c.reads(link).is_empty();
        let complex = c.coordinate_mode(link) == Some(CoordMode::Complex);
        let number = c
            .input_box_number(&source)
            .filter(|_| free || kind == Kind::Point);
        // `GeoElement.set` of an independent object: it keeps its kind and its
        // slider, and takes the value with the typed definition.
        source = match (kind, number) {
            (Kind::Number, Some(value)) if value.is_nan() => "?".into(),
            (Kind::Angle, Some(value)) if value.is_nan() => "?°".into(),
            (Kind::Point, Some(value)) if value.is_nan() && complex => "$point(?, ?)".into(),
            (Kind::Point, Some(value)) if value.is_nan() => "?".into(),
            (Kind::Number, Some(value))
                if value.is_finite()
                    && (symbolic || c.number_rounding().for_editing().text(value) != source) =>
            {
                format!("$saved({value}, {source})")
            }
            (Kind::Angle, Some(value)) if !is_degrees(&source) => {
                format!("$saved({value} rad, {source})")
            }
            // a number becomes `(7, 0)`, and a free point keeps that text
            (Kind::Point, Some(value)) if complex || !free => {
                format!("$saved($point({value}, 0), {source})")
            }
            (Kind::Point, Some(value)) => format!("$saved($point({value}, 0), ({source}, 0))"),
            _ => source,
        };
        let c = self.construction();
        let coordinates = kind == Kind::Point && !complex;
        if source == "?" && (coordinates || is_equation(kind) || c.is_boolean_function(link)) {
            self.make_input_undefined(&label);
            return Ok(());
        }
        let line = match kind {
            Kind::Function | Kind::FunctionNVar => {
                let variables = c.function_variable(link).unwrap_or("x");
                format!("{label}({variables}) = {source}")
            }
            Kind::Line if find_top_level(&source, '=').is_none() => {
                format!("{label}: y = {source}")
            }
            kind if is_equation(kind) => format!("{label}: {source}"),
            Kind::List if flat_list => format!("{label} = {{{source}}}"),
            // a small letter names a vector
            Kind::Point if is_vector_label(&label) && !source.starts_with('$') => {
                format!("{label} = $point({source})")
            }
            Kind::Vector if source.starts_with('(') && !label.starts_with(char::is_lowercase) => {
                format!("{label} = Vector({source})")
            }
            _ => format!("{label} = {source}"),
        };
        if matrix && shapeless {
            return self.replace_definition(&line, kind, Some(field));
        }
        self.replace_input(field, kind, line)
    }

    /// Gives an object the definition `line`: in place, or in the place where
    /// it was made. A line tries that place first, because no later
    /// definition can go there after one made in place.
    fn replace_definition(
        &mut self,
        line: &str,
        kind: Kind,
        field: Option<Id>,
    ) -> Result<(), String> {
        let notice = self.notice.clone();
        let result = self.outside_tool_use(|w| {
            let refused = || "this definition cannot be replaced in place".to_owned();
            // a free equation takes the coefficients and stays where it is
            if is_equation(kind) && w.takes_equation_value(line) {
                let marker = geo_kernel::script::EQUATION_VALUE;
                if w.define(&format!("{line} {marker}")).is_ok() {
                    return Ok(());
                }
            }
            if kind == Kind::Line && w.redefine_by_replay(line, refused()).is_ok() {
                return Ok(());
            }
            w.exec_lines_for_control(&[line.to_owned()], false, field, false)
                .or_else(|error| w.redefine_by_replay(line, error))
        });
        if result.is_err() {
            // The box shows a wrong text itself.
            self.notice = notice;
        }
        result
    }

    /// Whether `line` gives a free equation another one without objects.
    fn takes_equation_value(&self, line: &str) -> bool {
        let c = &self.construction;
        line.split_once(':').is_some_and(|(label, equation)| {
            c.id(label).is_some_and(|id| c.reads(id).is_empty())
                && geo_kernel::expr::expression_names(equation)
                    .into_iter()
                    .all(|name| c.resolve_label(name).is_none())
        })
    }

    fn replace_input(&mut self, field: Id, kind: Kind, line: String) -> Result<(), String> {
        let before = self.copy(&self.log);
        let c = &self.construction;
        let label = c.label(field).to_owned();
        let symbolic = c.symbolic_mode(field);
        // `RuleCollectionSymbolic`: a list keeps the kind of its elements
        let form = |c: &geo_kernel::Construction, id: Id| {
            let elements = (symbolic && kind == Kind::List)
                .then(|| c.elements(id).filter(|list| !list.is_empty()))
                .flatten();
            (elements.map(element_kind), c.is_boolean_function(id))
        };
        let old = c.input_box_link(field).map(|id| form(c, id));
        self.replace_definition(&line, kind, Some(field))?;
        let c = &self.construction;
        let kept = c
            .id(&label)
            .and_then(|id| c.input_box_link(id))
            .is_some_and(|link| {
                let (elements, condition) = form(c, link);
                let (old_elements, old_condition) = old.unwrap_or_default();
                input_kind(c.kind(link)) == input_kind(kind)
                    // `0 = 1` is a wrong text too
                    && !(is_equation(kind) && !c.value(link).is_defined())
                    && condition == old_condition
                    && (elements.is_none()
                        || elements == Some(old_elements.unwrap_or(Some(Kind::Number))))
            });
        if !kept {
            self.restore(before)?;
            return Err("the input box must keep the linked object's kind".into());
        }
        // the algebra view shows the new definition
        self.rows_at = None;
        Ok(())
    }
}

/// The kinds that an equation defines.
fn is_equation(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Line | Kind::Conic | Kind::Circle | Kind::ImplicitCurve
    )
}

/// An angle is a number and a circle a conic to an input box.
fn input_kind(kind: Kind) -> Kind {
    match kind {
        Kind::Angle => Kind::Number,
        Kind::Circle => Kind::Conic,
        kind => kind,
    }
}

/// `GeoList.getElementType`: the one kind of all elements.
fn element_kind(list: geo_kernel::expr::List<'_>) -> Option<Kind> {
    use geo_kernel::expr::Element;
    let mut kinds = list.iter().map(|item| match item {
        Element::Value(kind, _) => input_kind(kind),
        Element::Text(_) => Kind::Text,
        Element::List(_) => Kind::List,
    });
    let first = kinds.next()?;
    kinds.all(|kind| kind == first).then_some(first)
}

/// Whether `id` reads `target`, directly or through other objects.
fn reads_through(c: &geo_kernel::Construction, id: Id, target: Id) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = c.reads(id);
    while let Some(id) = pending.pop() {
        if id == target {
            return true;
        }
        if seen.insert(id) {
            pending.extend(c.reads(id));
        }
    }
    false
}

fn is_degrees(source: &str) -> bool {
    source
        .strip_suffix('°')
        .is_some_and(|number| number.trim().parse::<f64>().is_ok())
}

/// The typed text as the parser of an input box reads it: no comma outside
/// of brackets (`ParserPreprocessor.handleComma`) and no single space
/// between two digits.
fn plain_input(source: &str, commas: bool) -> String {
    let source = source.trim();
    let mut out = String::with_capacity(source.len());
    let mut depth = 0i32;
    let mut chars = source.chars().peekable();
    let mut last = ' ';
    while let Some(ch) = chars.next() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if commas && depth == 0 => {
                last = ch;
                continue;
            }
            ' ' if last.is_ascii_digit() && chars.peek().is_some_and(char::is_ascii_digit) => {
                last = ch;
                continue;
            }
            _ => {}
        }
        last = ch;
        out.push(ch);
    }
    out
}

/// The editor of a vector is the column `{{x}, {y}}`
/// (`EditorContent.buildVectorText`).
fn vector_of_column(source: &str) -> Option<String> {
    let cells: Option<Vec<_>> = split_list_literal(source)?
        .into_iter()
        .map(|cell| cell.strip_prefix('{')?.strip_suffix('}'))
        .collect();
    Some(format!("({})", cells?.join(", ")))
}

fn blank_matrix(source: &str) -> bool {
    split_list_literal(source).is_some_and(|rows| {
        !rows.is_empty()
            && rows.into_iter().all(|row| {
                split_list_literal(row).is_some_and(|cells| {
                    !cells.is_empty() && cells.iter().all(|&entry| entry == "?")
                })
            })
    })
}

/// `UserInputConverter`: the empty entries of a point or a matrix are
/// undefined.
fn completed(source: &str) -> String {
    if !(source.starts_with(['(', '{']) && source.contains(',')) {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    let mut last = ' ';
    for ch in source.chars() {
        if matches!(ch, ',' | ')' | '}') && matches!(last, ',' | '(' | '{') {
            out.push('?');
        }
        if !ch.is_whitespace() {
            last = ch;
        }
        out.push(ch);
    }
    out
}

/// `1e3` is a product with Euler's number: no name starts after a digit, and
/// only a capital `E` writes an exponent.
fn euler_products(c: &geo_kernel::Construction, source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find('e') {
        let digits = rest[at + 1..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let end = at + 1 + digits;
        let product = digits > 0
            && rest[..at].ends_with(|ch: char| ch.is_ascii_digit())
            && !rest[end..].starts_with(|ch: char| ch.is_alphanumeric() || ch == '_')
            && c.resolve_label(&rest[at..end]).is_none();
        out.push_str(&rest[..at]);
        if product {
            out.push_str("ℯ * ");
            out.push_str(&rest[at + 1..end]);
        } else {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out + rest
}

/// `a = 6` in the box of `a` is the definition `6`. A function has its
/// name before the text already.
fn own_name_removed<'a>(source: &'a str, label: &str, kind: Kind) -> &'a str {
    if matches!(kind, Kind::Function | Kind::FunctionNVar) {
        return source;
    }
    let Some(rest) = source.strip_prefix(label).map(str::trim_start) else {
        return source;
    };
    let rest = rest
        .strip_prefix(":=")
        .or_else(|| rest.strip_prefix(':'))
        .or_else(|| rest.strip_prefix('=').filter(|rest| !rest.starts_with('=')));
    rest.map_or(source, str::trim_start)
}

/// The equation with the values a line or conic has now: a copy of it reads
/// no object.
pub(super) fn equation_of_value(
    c: &geo_kernel::Construction,
    kind: Kind,
    source: Id,
) -> Option<String> {
    match (kind, c.value(source)) {
        (Kind::Line, geo_kernel::Value::Line { a, b, c }) => {
            Some(format!("({a}) x + ({b}) y = {}", -c))
        }
        (Kind::Conic | Kind::Circle, value)
            if value.is_defined() && matches!(c.kind(source), Kind::Conic | Kind::Circle) =>
        {
            let [a, b, d, h, u, v] = c.conic(source)?.matrix;
            Some(format!(
                "({a}) x^2 + ({b}) y^2 + ({}) x y + ({}) x + ({}) y = {}",
                2.0 * h,
                2.0 * u,
                2.0 * v,
                -d
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "input_box_tests.rs"]
mod entry_tests;

#[cfg(test)]
#[path = "input_box_replacement_tests.rs"]
mod replacement_tests;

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
    w.submit_input_box(id, "t^2 - 1").unwrap();
    let c = w.construction();
    assert_eq!(c.value(c.id("b").unwrap()), geo_kernel::Value::Number(8.0));
    assert_eq!(c.input_box_value_text(id), "t² - 1");
    assert!(w.submit_input_box(number, "(3, 5)").is_err());
    let c = w.construction();
    assert_eq!(c.value(c.id("a").unwrap()), geo_kernel::Value::Undefined);
    assert!(w.undo());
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
    assert!(w.submit_input_box(field, "2 +").is_err());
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
    w.submit_input_box(field, "4").unwrap();
    assert_eq!(w.construction().input_box_value_text(field), "4");
    assert!(w.undo());
    assert_eq!(w.construction().input_box_value_text(field), "2 +");
    assert!(w.undo());
    assert_eq!(w.construction().input_box_value_text(field), "2");
}
