// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoFunction.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::{Format, MAX_TEXT_BYTES};
use crate::algo::analysis::AnalysisDef;
use crate::algo::calculus::{self, CalculusDef};
use crate::algo::conic_nd::ConicData;
use crate::algo::discrete::{DiscreteDef, PointGraph};
use crate::algo::measure::MeasureDef;
use crate::algo::path::PathDef;
use crate::equation;
use crate::expr::eval::{Ctx, Env, Lists};
use crate::expr::{self, Entry, Node, Slot};
use crate::kernel::control::NumberRounding;
use crate::kernel::locus::{LocusDef, NumericLocus};
use crate::kernel::text::{TextRounding, ValueTemplate};
use crate::kernel::{Construction, Def, EquationForm, Id, Kind, Value};
use crate::tol::STANDARD_PRECISION;

pub(in crate::expr) fn conic_index_equation(c: &Construction, slot: &Slot) -> Option<String> {
    let format = Format::new(false).rounded(Some(TextRounding {
        rounding: NumberRounding::SignificantFigures(15),
        own: true,
    }));
    if let Some(id) = slot.object_id() {
        return format.standalone_equation(c, id);
    }
    if let Value::Circle { cx, cy, r } = slot.value {
        if r.abs() >= STANDARD_PRECISION {
            return Some(format.circle(cx, cy, r));
        }
    }
    slot.conic(c).map(|conic| format.conic_equation(&conic))
}

impl expr::List<'_> {
    /// The value text of a function in a list, within the row's work limit.
    pub fn copied_function_text(
        &self,
        c: &Construction,
        index: usize,
        remaining: &mut usize,
    ) -> Option<String> {
        let object = self.object(index);
        let entry = match object {
            Some(id) if matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) => {
                expr::function_object_entry(c, id)?
            }
            Some(_) => return None,
            None => self.function_tree_at(index)?,
        };
        *remaining = remaining.checked_sub(entry.nodes.len())?;
        let meter = Lists::new(Vec::new());
        let format = Format::new(false).rounded(c.document_text_rounding());
        match object {
            Some(id) => format.object_value(
                &Ctx::<true> {
                    meter: Some(&meter),
                    ..Ctx::new(c, entry, &Env::None)
                },
                id,
            ),
            None => Format {
                keep_zero_terms: matches!(
                    self.get(index),
                    Some(expr::Element::Value(Kind::FunctionNVar, _))
                ),
                ..format
            }
            .entry_value::<true>(c, entry, Some(&meter), true),
        }
    }
}

fn xml_angle(value: f64) -> String {
    let degrees = value.to_degrees();
    let rounded = (degrees * 1e8).round() / 1e8;
    let degrees = if (degrees - rounded).abs() < 1e-12 {
        rounded
    } else {
        degrees
    };
    format!("{}*°", super::xml_number(degrees))
}

impl Construction {
    /// Print a dependent arithmetic definition with the Algebra template.
    /// Keep labels and operation order, and leave command definitions to
    /// their own formatter.
    pub fn algebra_scalar_definition(&self, source: &str) -> Option<String> {
        self.scalar_definition(
            source,
            Format::new(false).rounded(self.document_text_rounding()),
        )
    }

    /// The definition in GeoElement.getRedefineString keeps typed
    /// decimals even where the value in the editor would round.
    pub fn edit_scalar_definition(&self, source: &str) -> Option<String> {
        self.scalar_definition(
            source,
            Format {
                slider_step: true,
                edit_definition: true,
                ..Format::new(false).rounded(Some(TextRounding {
                    rounding: self.number_rounding().for_editing(),
                    own: true,
                }))
            },
        )
    }

    /// The label in the slider's increment field uses eight decimal
    /// places even when the Algebra panel uses fewer.
    pub fn slider_step_label(&self, source: &str) -> Option<String> {
        self.scalar_definition(
            source,
            Format {
                slider_step: true,
                ..Format::new(false).rounded(Some(TextRounding {
                    rounding: NumberRounding::Decimals(8),
                    own: true,
                }))
            },
        )
    }

    fn scalar_definition(&self, source: &str, format: Format) -> Option<String> {
        if source.len() > MAX_TEXT_BYTES {
            return None;
        }
        let parsed = expr::parse::parse_argument(self, source).ok()?;
        if !parsed.nodes.iter().all(|node| {
            if let Node::Obj(id) = node {
                return !self.label(*id).starts_with('\0');
            }
            matches!(
                node,
                Node::Num(_)
                    | Node::MinusOne
                    | Node::Degree
                    | Node::AngleLiteral(_)
                    | Node::Un(..)
                    | Node::Bin(
                        expr::Bin::Add
                            | expr::Bin::Sub
                            | expr::Bin::Mul
                            | expr::Bin::Div
                            | expr::Bin::Pow,
                        ..
                    )
            )
        }) {
            return None;
        }
        let entry = Entry::new(self, parsed, false);
        let meter = Lists::new(Vec::new());
        let ctx = Ctx {
            meter: Some(&meter),
            ..Ctx::<true>::new(self, &entry, &Env::None)
        };
        let text = format.expression(&ctx, entry.root, false, 0)?;
        (!meter.over() && text.len() <= MAX_TEXT_BYTES).then_some(text)
    }

    /// Formats a style expression like the XML label of an anonymous object.
    pub fn presentation_expression_xml(&self, source: &str) -> Option<String> {
        self.expression_label_xml(source, false)
    }

    /// The numeric parts of a slider keep their literal tokens on disk.
    pub fn slider_expression_xml(&self, source: &str) -> Option<String> {
        // An anonymous AlgoDistancePoints writes the command with
        // square brackets. A point supplied directly in that command
        // keeps its coordinate expressions, including named inputs.
        if let Some(("Distance", args)) = crate::script::split_call(source) {
            let [a, b] = args.as_slice() else {
                return None;
            };
            let point = |input: &str| {
                if self.id(input).is_some() {
                    return Some(input.to_owned());
                }
                let coords =
                    crate::script::split_arguments(input.strip_prefix('(')?.strip_suffix(')')?)?;
                let [x, y] = coords.as_slice() else {
                    return None;
                };
                Some(format!(
                    "({}, {})",
                    self.expression_label_xml(x, true)?,
                    self.expression_label_xml(y, true)?
                ))
            };
            return Some(format!("Distance[{}, {}]", point(a)?, point(b)?));
        }
        self.expression_label_xml(source, true)
    }

    fn expression_label_xml(&self, source: &str, slider_step: bool) -> Option<String> {
        if self.id(source).is_some() {
            return Some(source.to_owned());
        }
        let parsed = expr::parse::parse_argument(self, source).ok()?;
        // Write the definition only for the nodes that have an expression
        // form. Some of the value printer's other branches evaluate objects.
        if !parsed
            .nodes
            .iter()
            .zip(&parsed.lits)
            .all(|(node, literal)| {
                if let (Node::Num(value), expr::Lit::Special(exact, spelling)) = (node, literal) {
                    // A decimal can round to a letter constant or
                    // carry more digits than a shortest round trip.
                    // Slider XML preserves the original token itself.
                    if slider_step
                        && value.is_finite()
                        && spelling
                            .as_deref()
                            .is_some_and(|s| s.parse::<f64>() == Ok(value.abs()))
                    {
                        return true;
                    }
                    if *value == std::f64::consts::PI {
                        return spelling.as_deref().is_none_or(|s| matches!(s, "pi" | "π"));
                    }
                    if *value == std::f64::consts::E {
                        // A bare e or ℯ writes the Euler constant. A
                        // decimal that rounds to it stays a decimal.
                        return slider_step && spelling.is_none();
                    }
                    return exact.as_ref().is_some_and(|exact| {
                        expr::Dec::parse(&super::xml_number(*value)).as_ref() == Some(exact)
                    });
                }
                matches!(
                    node,
                    Node::Num(_)
                        | Node::MinusOne
                        | Node::Degree
                        | Node::AngleLiteral(_)
                        | Node::Obj(_)
                        | Node::Bool(_)
                        | Node::Text
                        | Node::ObjectDefined(_)
                        | Node::Defined(..)
                        | Node::Un(..)
                        | Node::If(..)
                ) || matches!(node, Node::Bin(op, ..) if *op != expr::Bin::FoldCount)
            })
        {
            return None;
        }
        let entry = Entry::new(self, parsed, false);
        let meter = Lists::new(Vec::new());
        let ctx = Ctx {
            meter: Some(&meter),
            ..Ctx::<true>::new(self, &entry, &Env::None)
        };
        Format {
            style_xml: true,
            slider_step,
            ..Format::xml()
        }
        .expression(&ctx, entry.root, false, 0)
    }

    /// A line, ray or conic equation in the object's current display form.
    pub fn formatted_equation(&self, id: Id) -> Option<String> {
        Format::new(false).standalone_equation(self, id)
    }

    /// `formatted_equation` in the rounding of the document, as the algebra
    /// view prints it (`StringTemplate.defaultTemplate` takes the kernel's
    /// `nf` and `sf`).
    pub fn displayed_equation(&self, id: Id) -> Option<String> {
        Format::new(false)
            .rounded(self.document_text_rounding())
            .standalone_equation(self, id)
    }

    /// The default equation of a ray generated inside a list.
    pub fn displayed_ray_equation(&self, a: f64, b: f64, c: f64) -> String {
        Format::new(false)
            .rounded(self.document_text_rounding())
            .line(a, b, c, None)
    }

    /// The LaTeX value of a function (`GeoFunction.toLaTeXString(false)`).
    pub(crate) fn function_latex(&self, id: Id) -> Option<String> {
        Format::new(true).function_text(self, id)
    }

    /// The value string of a function, or of an object with an equation.
    pub(crate) fn object_text(&self, id: Id) -> Option<String> {
        let format = Format::new(false);
        let entry = match self.def(id) {
            Def::Expr(def) if matches!(def.kind(), Kind::Function | Kind::FunctionNVar) => {
                expr::entry(self, def)
            }
            Def::Calculus(d) if d.has_record() => expr::function_object_entry(self, id)?,
            _ => return format.standalone_equation(self, id),
        };
        let meter = Lists::new(Vec::new());
        let ctx = Ctx {
            meter: Some(&meter),
            ..Ctx::<true>::new(self, entry, &Env::None)
        };
        format.object_value(&ctx, id)
    }

    /// The default-template value of a compound spreadsheet cell for %c.
    pub(crate) fn caption_object_value(&self, id: Id) -> Option<String> {
        let format = Format::new(false).rounded(self.document_text_rounding());
        if matches!(self.kind(id), Kind::Function | Kind::FunctionNVar) {
            return format.function_text(self, id);
        }
        let meter = Lists::new(Vec::new());
        let entry = Entry::new(self, expr::parse::parse(self, "0").ok()?, false);
        let ctx = Ctx::<true> {
            meter: Some(&meter),
            lists: Some(&meter),
            ..Ctx::new(self, &entry, &Env::None)
        };
        let text = if let Value::List { len } = self.value(id) {
            format.list(&ctx, Some((meter.object(id)?, len)), 0)?
        } else {
            format.object_value(&ctx, id)?
        };
        (!meter.over()).then_some(text)
    }

    /// The value of an object in GeoGebra's algebra, XML or test template.
    pub fn template_value_string(&self, id: Id, template: ValueTemplate) -> Option<String> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.template_value_string(output, template);
        }
        let format = match template {
            ValueTemplate::Algebra => Format::new(false),
            ValueTemplate::Xml | ValueTemplate::Test => Format::xml(),
        };
        if let Some(symbolic) = self.symbolic_value_string(id, template) {
            return Some(symbolic);
        }
        match self.kind(id) {
            // `GeoNumeric.toValueString` with an exact value. A whole one
            // whose definition is compound or a wrapped fraction (`250.0`)
            // prints its `toFractionString`, the number itself; any other
            // prints the exact value (`a = 250` gives `2.5E+2`)
            Kind::Number if template == ValueTemplate::Xml => match self.value(id) {
                Value::Number(v)
                    if crate::expr::math::is_integer(v)
                        && crate::expr::free_fraction(self, id).is_some() =>
                {
                    None
                }
                Value::Number(_) => crate::expr::exact_decimal(self, id).map(super::xml_decimal),
                _ => None,
            },
            Kind::Point | Kind::Vector if template == ValueTemplate::Xml => {
                let mode = self.coordinate_mode(id);
                match self.value(id) {
                    Value::Point { x, y } | Value::Vector { x, y }
                        if mode == Some(crate::algo::point::CoordMode::Polar) =>
                    {
                        let angle = xml_angle(y.atan2(x));
                        Some(format!(
                            "({}; {angle})",
                            super::xml_number(crate::expr::eval::length(x, y))
                        ))
                    }
                    value @ (Value::Point { .. } | Value::Vector { .. }) => {
                        Some(format.shown_complex(self.kind(id), value, mode))
                    }
                    _ if mode == Some(crate::algo::point::CoordMode::Complex) => Some("?".into()),
                    _ => Some("(NaN, NaN)".into()),
                }
            }
            Kind::Angle if template == ValueTemplate::Xml => {
                Some(self.number(id).map_or_else(|| "?".into(), xml_angle))
            }
            Kind::Boolean if template == ValueTemplate::Xml => Some(match self.value(id) {
                Value::Bool(value) => value.to_string(),
                _ => "?".into(),
            }),
            Kind::Segment | Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector
                if template == ValueTemplate::Xml =>
            {
                let value = match self.value(id) {
                    Value::Segment { x1, y1, x2, y2 } => {
                        crate::algo::measure::segment_length(x1, y1, x2, y2)
                    }
                    Value::Polygon { area } | Value::Sector { area } => area.abs(),
                    Value::PolyLine { length } | Value::Arc { length } => length,
                    _ => f64::NAN,
                };
                Some(super::xml_number(value))
            }
            Kind::List if template == ValueTemplate::Xml => {
                let Value::List { len } = self.value(id) else {
                    return Some("?".into());
                };
                let meter = Lists::new(Vec::new());
                let start = meter.object(id)?;
                let entry = Entry::new(self, expr::parse::parse(self, "0").ok()?, false);
                let ctx = Ctx::<true> {
                    meter: Some(&meter),
                    lists: Some(&meter),
                    ..Ctx::new(self, &entry, &Env::None)
                };
                format.list(&ctx, Some((start, len)), 0)
            }
            Kind::Text if template == ValueTemplate::Xml => {
                Some(self.text(id).unwrap_or_default().into())
            }
            Kind::Button if template == ValueTemplate::Xml => Some(String::new()),
            Kind::InputBox if template == ValueTemplate::Xml => {
                Some(self.input_box_value_text(id).into_owned())
            }
            Kind::Image if template == ValueTemplate::Xml => Some(self.label(id).to_owned()),
            Kind::Function | Kind::FunctionNVar if template == ValueTemplate::Test => {
                Format::test().function_text(self, id)
            }
            Kind::Function | Kind::FunctionNVar => format.function_text(self, id),
            Kind::Line | Kind::Ray | Kind::Circle | Kind::Conic | Kind::ImplicitCurve
                if template == ValueTemplate::Xml =>
            {
                format.standalone_equation(self, id)
            }
            Kind::Curve if template == ValueTemplate::Xml => {
                let meter = Lists::new(Vec::new());
                self.curve_text_in::<false>(format, id, Some(&meter))
            }
            Kind::Locus if template == ValueTemplate::Xml => {
                let mut remaining = crate::expr::MAX_DEPTH;
                format.locus_definition(self, id, &mut remaining)
            }
            // `testTemplate` prints a line as the XML template does
            Kind::Line if template == ValueTemplate::Test => format.standalone_equation(self, id),
            _ => None,
        }
    }

    /// What an input box shows of its linked object: the definition that
    /// `Text(object, false)` prints (`getRedefineString(true, true)`).
    pub(crate) fn input_box_definition(
        &self,
        id: Id,
        symbolic: bool,
        rounding: NumberRounding,
    ) -> Option<String> {
        let format = Format::new(false).rounded(Some(TextRounding {
            rounding,
            own: true,
        }));
        let meter = Lists::new(Vec::new());
        if matches!(self.kind(id), Kind::Function | Kind::FunctionNVar) {
            let entry = expr::function_object_entry(self, id)?;
            let text = format.entry_value::<true>(self, entry, Some(&meter), false)?;
            return Some(text.replace('\0', ""));
        }
        let parse = |text: &str| {
            Some(Entry::new(
                self,
                expr::parse::parse(self, text).ok()?,
                false,
            ))
        };
        let entry = parse(self.label(id))?;
        let ctx = Ctx::<true> {
            meter: Some(&meter),
            lists: Some(&meter),
            ..Ctx::new(self, &entry, &Env::None)
        };
        let mut text = format.object(&ctx, entry.root, id, false)?;
        if symbolic && self.kind(id) == Kind::List {
            // `getStringForFlatList`: the elements alone, objects as values
            let items = self
                .list_editor_items(id, &text)
                .filter(|_| !self.elements(id).is_some_and(|list| list.is_matrix()));
            if let Some(items) = items {
                let value = |item: &&str| match self.id(item) {
                    Some(item) => format.object(&ctx, entry.root, item, true),
                    None => Some((*item).to_owned()),
                };
                text = items
                    .iter()
                    .map(value)
                    .collect::<Option<Vec<_>>>()?
                    .join(", ");
            }
        } else if symbolic && self.kind(id) == Kind::Vector {
            // the editor of a vector is a column
            let tuple = parse(&text).is_some_and(|e| {
                matches!(e.nodes[e.root as usize], Node::Tuple(..) | Node::Vector(_))
            });
            let inner = text
                .strip_prefix('(')
                .and_then(|text| text.strip_suffix(')'));
            if let Some((inner, at)) = inner
                .filter(|_| tuple)
                .and_then(|inner| Some((inner, crate::script::find_top_level(inner, ',')?)))
            {
                text = format!(
                    "{{{{{}}}, {{{}}}}}",
                    &inner[..at],
                    inner[at + 1..].trim_start()
                );
            }
        }
        // a derivative is a hidden object with its name
        (!meter.over()).then(|| text.replace('\0', ""))
    }

    /// The definition of `id` as the formula of a symbolic input box, its
    /// value with `value`.
    pub(crate) fn input_box_formula(
        &self,
        id: Id,
        value: bool,
        rounding: NumberRounding,
    ) -> Option<String> {
        let format = Format {
            input_box: true,
            ..Format::new(true).rounded(Some(TextRounding {
                rounding,
                own: true,
            }))
        };
        let meter = Lists::new(Vec::new());
        let text = if matches!(self.kind(id), Kind::Function | Kind::FunctionNVar) {
            let entry = expr::function_object_entry(self, id)?;
            format.entry_value::<true>(self, entry, Some(&meter), false)?
        } else {
            let entry = Entry::new(self, expr::parse::parse(self, self.label(id)).ok()?, false);
            let ctx = Ctx::<true> {
                meter: Some(&meter),
                lists: Some(&meter),
                ..Ctx::new(self, &entry, &Env::None)
            };
            format.object(&ctx, entry.root, id, value)?
        };
        // an angle typed in degrees keeps its definition
        (!meter.over()).then(|| text.replace('\0', "").replace('°', r"^{\circ}"))
    }

    /// Whether the text an input box edits is a pair of coordinates, which
    /// has an editor of its own (`GeoPoint.hasSpecialEditor`).
    pub(crate) fn is_coordinate_text(&self, kind: Kind, text: &str) -> bool {
        if kind == Kind::Vector {
            return text.starts_with("{{");
        }
        text.starts_with('(')
            && expr::parse::parse(self, text).is_ok_and(|e| {
                matches!(e.nodes[e.root as usize], Node::Tuple(..) | Node::Polar(..))
            })
    }

    /// The elements of a list with an editor of its own, whose definition is
    /// `text`: each is independent or a list itself
    /// (`GeoList.hasSpecialEditor`).
    fn list_editor_items<'a>(&self, id: Id, text: &'a str) -> Option<Vec<&'a str>> {
        let literal = |id: Id| {
            matches!(self.def(id), Def::Expr(def) if {
                let entry = expr::entry(self, def);
                matches!(entry.nodes[entry.root as usize], Node::List(..))
            })
        };
        let mut rest = text.strip_prefix('{')?.strip_suffix('}')?;
        if !literal(id) {
            return None;
        }
        let mut items = Vec::new();
        loop {
            let end = crate::script::find_top_level(rest, ',');
            let item = rest[..end.unwrap_or(rest.len())].trim();
            let editable = item.is_empty()
                || item.starts_with('{')
                || match self.id(item) {
                    Some(item) => self.reads(item).is_empty() || literal(item),
                    None => expr::parse::parse(self, item).is_ok_and(|e| e.parents.is_empty()),
                };
            if !editable {
                return None;
            }
            items.push(item);
            match end {
                Some(end) => rest = &rest[end + 1..],
                None => return Some(items),
            }
        }
    }

    pub fn has_list_editor(&self, id: Id) -> bool {
        self.input_box_definition(id, false, NumberRounding::Decimals(15))
            .is_some_and(|text| self.list_editor_items(id, &text).is_some())
    }

    /// The value string of a Cartesian curve, `(x(t), y(t))`, as `Text`
    /// writes it (`GeoCurveCartesian.toValueString`); `None` for any other
    /// object.
    pub fn curve_text(&self, id: Id) -> Option<String> {
        let meter = Lists::new(Vec::new());
        self.curve_text_in::<false>(Format::new(false), id, Some(&meter))
    }

    fn curve_text_in<const M: bool>(
        &self,
        format: Format,
        id: Id,
        meter: Option<&Lists>,
    ) -> Option<String> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.curve_text_in::<M>(format, output, meter);
        }
        let Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) = self.def(id) else {
            let [x, y] = match self.def(id) {
                Def::Analysis(AnalysisDef::ParametricDerivative(_)) => {
                    let parameter = calculus::curve_parameter(self, id)?;
                    calculus::parametric_derivative_coordinates(self, id)?.map(|mut entry| {
                        entry.curve_parameter = Some(parameter.into());
                        entry
                    })
                }
                _ => super::curve_image::image_coordinates(self, id)?,
            };
            let [x, y] = [x, y].map(|e| format.entry_value::<M>(self, &e, meter, true));
            return Some(format!("({}, {})", x?, y?));
        };
        let [x, y] = format.cartesian_curve_coordinates::<M>(self, coordinates, meter, true)?;
        Some(format!("({x}, {y})"))
    }

    /// The parameter the Cartesian curve `id` is written in
    /// (`VarString.getVarString` of a curve).
    pub fn curve_parameter(&self, id: Id) -> Option<&str> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.curve_parameter(output);
        }
        let Def::Measure(MeasureDef::CartesianCurve {
            coordinates: [x, _],
            ..
        }) = self.def(id)
        else {
            return None;
        };
        let Def::Expr(def) = self.def(Id(x as usize)) else {
            return None;
        };
        expr::curve_parameter(expr::source_entry(self, def))
    }

    /// The name the variable of the function `id` prints as; the names of
    /// several are `u, v`.
    pub fn function_variable(&self, id: Id) -> Option<&str> {
        if let Some((local, output)) = self.tool_source(id) {
            return local.function_variable(output);
        }
        match (self.kind(id), self.def(id)) {
            (Kind::Function, _) => {
                Some(expr::function_object_entry(self, id).map_or("x", |e| e.variable(self)))
            }
            (Kind::FunctionNVar, Def::Expr(def)) => match expr::entry(self, def).variable(self) {
                "x" => Some("x, y"),
                names => Some(names),
            },
            // the tree a command keeps (`ParseToFunction(text, list)`)
            (Kind::FunctionNVar, Def::Calculus(_)) => {
                match expr::function_object_entry(self, id).map(|e| e.variable(self)) {
                    Some("x") | None => Some("x, y"),
                    names => names,
                }
            }
            _ => None,
        }
    }

    /// GeoFunction enables coefficient simplification by default. A dialog
    /// edit overrides the tag kept from the file or a native snapshot.
    pub fn simplifies_coefficients(&self, id: Id) -> bool {
        let style = self.appearance(id);
        const TAG: &str = "simplifyCoefficients";
        if let Some(attrs) = style.file_tags.get(TAG) {
            return !attrs
                .iter()
                .any(|(key, value)| key == "val" && value == "false");
        }
        !style
            .saved_tags
            .as_ref()
            .filter(|tags| tags.class == "function")
            .and_then(|tags| tags.tags.iter().rev().find(|tag| tag.name == TAG))
            .is_some_and(|tag| {
                tag.attributes
                    .iter()
                    .any(|[key, value]| key == "val" && value == "false")
            })
    }

    /// The dependencies of a typed function whose values enter its formula.
    /// A command's computed function tree can also change independently.
    pub fn function_formula_inputs(&self, id: Id) -> Option<&[Id]> {
        match self.def(id) {
            Def::Expr(def) if def.kind() == Kind::Function => Some(&expr::entry(self, def).inputs),
            _ => None,
        }
    }

    /// The objects whose values can change the text of a function's formula
    /// while its definition stays, also of one that names them (the terms of
    /// `Sum(x^j, j, 1, n)`). `None` when they do not decide it alone: a
    /// command or an assigned value makes the tree.
    pub fn function_text_inputs(&self, id: Id) -> Option<&[Id]> {
        match self.def(id) {
            Def::Expr(def)
                if matches!(def.kind(), Kind::Function | Kind::FunctionNVar)
                    && self.assigned_function(id).is_none() =>
            {
                Some(&expr::entry(self, def).inputs)
            }
            _ => None,
        }
    }

    /// FunctionNVar keys its symbolic results by the ordinary expression
    /// string with variables and labelled inputs, before value substitution.
    pub(crate) fn symbolic_cas_expression(&self, entry: &Entry) -> Option<String> {
        let meter = Lists::new(Vec::new());
        let body = Format::new(false).entry_value::<true>(self, entry, Some(&meter), false)?;
        (!meter.over() && body.len() <= MAX_TEXT_BYTES).then_some(body)
    }

    fn function_body(&self, id: Id, entry: &Entry, substitute: bool) -> Option<String> {
        let meter = Lists::new(Vec::new());
        // GeoFunction.getFormulaString always prints the value of an
        // independent function. A dependent definition keeps its symbols.
        let substitute = self.kind(id) == Kind::Function && (substitute || entry.inputs.is_empty());
        let simplify = self.simplifies_coefficients(id);
        let format = Format {
            simplify_coefficients: substitute && simplify,
            keep_zero_terms: !simplify,
            ..Format::new(true).rounded(self.document_text_rounding())
        };
        format.entry_value::<true>(self, entry, Some(&meter), substitute)
    }
}

impl Construction {
    /// Mathematical values for the algebra panel.
    pub fn algebra_formula(&self, id: Id) -> Option<String> {
        self.algebra_formula_with_substitution(id, true)
    }

    /// In definition mode dependent functions keep their symbolic inputs.
    pub fn algebra_formula_with_substitution(&self, id: Id, substitute: bool) -> Option<String> {
        let format = Format::new(true);
        match self.def(id) {
            Def::Expr(def) if matches!(def.kind(), Kind::Function | Kind::FunctionNVar) => {
                let entry = match def.kind() {
                    Kind::Function => expr::function_object_entry(self, id)?,
                    _ => expr::entry(self, def),
                };
                let body = self.function_body(id, entry, substitute)?;
                let variables = match self.function_variable(id) {
                    Some("x, y") | None => "x,y".into(),
                    Some(names) => names.replace(", ", ","),
                };
                Some(format!(
                    r"{}\left({variables}\right) = {body}",
                    Format::label(self.label(id), true)
                ))
            }
            // a function a calculus command made shows the tree of its
            // record, unless the command keeps it secret
            Def::Calculus(d) if d.has_record() && !d.keeps_tree_secret() => {
                let entry = expr::function_object_entry(self, id)?;
                let body = self.function_body(id, entry, substitute)?;
                Some(format!(
                    r"{}\left({} \right) = {body}",
                    Format::label(self.label(id), true),
                    entry.variable(self)
                ))
            }
            _ if self.kind(id) == Kind::List => {
                let rows = self.elements(id)?;
                let expr::Element::List(first) = rows.get(0)? else {
                    return None;
                };
                let columns = first.len();
                if columns == 0 || columns > 128 || rows.len().saturating_mul(columns) > 512 {
                    return None;
                }
                let mut out = String::from(r"\begin{pmatrix}");
                for (i, row) in rows.iter().enumerate() {
                    let expr::Element::List(row) = row else {
                        return None;
                    };
                    if row.len() != columns {
                        return None;
                    }
                    if i != 0 {
                        out.push_str(r"\\");
                    }
                    for (i, item) in row.iter().enumerate() {
                        let expr::Element::Value(kind @ (Kind::Number | Kind::Angle), value) = item
                        else {
                            return None;
                        };
                        if i != 0 {
                            out.push('&');
                        }
                        out.push_str(&format.shown(kind, value));
                    }
                }
                out.push_str(r"\end{pmatrix}");
                Some(out)
            }
            _ => None,
        }
    }
}

impl Format {
    fn cartesian_curve_coordinates<const M: bool>(
        self,
        c: &Construction,
        coordinates: [u32; 2],
        meter: Option<&Lists>,
        substitute: bool,
    ) -> Option<[String; 2]> {
        let [x, y] = coordinates.map(|coordinate| {
            let Def::Expr(def) = c.def(Id(coordinate as usize)) else {
                return None;
            };
            self.entry_value::<M>(c, expr::entry(c, def), meter, substitute)
        });
        Some([x?, y?])
    }

    /// `GeoCurveCartesianND.toLaTeXString` for curves given by x(t), y(t).
    pub(super) fn cartesian_curve_formula<const M: bool>(
        self,
        ctx: &Ctx<'_, M>,
        id: Id,
        substitute: bool,
    ) -> Option<String> {
        let Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) = ctx.c.def(id) else {
            return None;
        };
        let Value::Curve { start, end } = ctx.c.value(id) else {
            return Some("?".into());
        };
        let [x, y] =
            self.cartesian_curve_coordinates::<M>(ctx.c, coordinates, ctx.meter, substitute)?;
        let parameter = ctx.c.curve_parameter(id).unwrap_or("t");
        Some(format!(
            r"\left.\begin{{array}}{{lll}}x = {x}\\ y = {y} \end{{array}}\right\}} \; {} \le {parameter} \le {}",
            self.number(start),
            self.number(end)
        ))
    }

    fn locus_definition(self, c: &Construction, id: Id, remaining: &mut u32) -> Option<String> {
        *remaining = remaining.checked_sub(1)?;
        let (command, first, second) = match c.def(id) {
            Def::Locus(LocusDef::Path { point, mover }) => ("Locus", point, Some(mover)),
            Def::Locus(LocusDef::Slider { point, slider }) => ("Locus", point, Some(slider)),
            Def::Locus(LocusDef::Ode { point, source }) => ("Locus", source, Some(point)),
            Def::Locus(LocusDef::SlopeField(source)) => ("SlopeField", source, None),
            Def::Locus(LocusDef::Hull(list)) => ("ConvexHull", list, None),
            Def::Locus(LocusDef::Numeric(def)) => {
                let command = match def {
                    NumericLocus::Slope { .. } => "SlopeField",
                    NumericLocus::System { .. } => "NSolveODE",
                    _ => "SolveODE",
                };
                return self.locus_command(c, command, def.inputs(), remaining);
            }
            Def::Discrete(DiscreteDef::Points { graph, list }) => {
                let command = match graph {
                    PointGraph::Hull => "ConvexHull",
                    PointGraph::Delaunay => "DelauneyTriangulation",
                    PointGraph::Voronoi => "Voronoi",
                    PointGraph::SpanningTree => "MinimumSpanningTree",
                    PointGraph::Tour => "TravelingSalesman",
                };
                (command, list, None)
            }
            Def::Path(PathDef::On { path }) => ("Point", path, None),
            Def::Path(PathDef::OnParam { path, param }) => ("Point", path, Some(param)),
            _ => return None,
        };
        let args = [Some(first), second].into_iter().flatten();
        self.locus_command(c, command, args, remaining)
    }

    fn locus_command(
        self,
        c: &Construction,
        command: &str,
        args: impl Iterator<Item = Id>,
        remaining: &mut u32,
    ) -> Option<String> {
        let args = args
            .map(|id| self.locus_argument(c, id, remaining))
            .collect::<Option<Vec<_>>>()?;
        Some(self.command(command, &args))
    }

    fn locus_argument(self, c: &Construction, id: Id, remaining: &mut u32) -> Option<String> {
        let label = c.label(id);
        if !label.starts_with('\0') {
            return Some(label.to_owned());
        }
        match c.kind(id) {
            Kind::Locus => self.locus_definition(c, id, remaining),
            Kind::Point
                if matches!(
                    c.def(id),
                    Def::Path(PathDef::On { .. } | PathDef::OnParam { .. })
                ) =>
            {
                self.locus_definition(c, id, remaining)
            }
            Kind::Function | Kind::FunctionNVar => self.function_text(c, id),
            Kind::List => {
                let Def::Expr(def) = c.def(id) else {
                    return None;
                };
                let meter = Lists::new(Vec::new());
                self.entry_value::<true>(c, expr::source_entry(c, def), Some(&meter), false)
            }
            kind @ (Kind::Point | Kind::Number | Kind::Angle | Kind::Boolean) => {
                Some(self.shown(kind, c.value(id)))
            }
            _ => self.standalone_equation(c, id),
        }
    }

    pub(super) fn object_value<const M: bool>(self, ctx: &Ctx<'_, M>, id: Id) -> Option<String> {
        let value = ctx.c.value(id);
        // a point in the style `COORD_COMPLEX` or `COORD_POLAR` prints in it
        let style = ctx.c.coordinate_mode(id);
        if !value.is_defined() {
            let kind = ctx.c.kind(id);
            return Some(if self.xml && !self.xml_test && kind.is_number() {
                self.number(f64::NAN)
            } else {
                self.shown(kind, value)
            });
        }
        match value {
            // `toValueString` of the three
            Value::Button => return Some(String::new()),
            Value::Image => return Some(ctx.c.label(id).to_owned()),
            Value::InputBox => {
                return Some(if self.latex && ctx.c.symbolic_mode(id) {
                    ctx.c.input_box_latex(id)
                } else {
                    ctx.c.input_box_edit_text(id).into_owned()
                });
            }
            _ => {}
        }
        if let Some(entry) = ctx.c.assigned_function(id) {
            return self.assigned_function_text(ctx, entry, true);
        }
        if let Some(eq) = self.equation::<M>(ctx.c, id, ctx.meter) {
            return Some(eq);
        }
        // a copy of a list element shows what it copies
        if let Some(source) = expr::copied_object(ctx.c, id) {
            return self.object_value(ctx, source);
        }
        if value == Value::Function {
            if let Some(entry) = expr::element_slot(ctx.c, id)
                .and_then(|slot| slot.image())
                .and_then(|image| super::translated_function::entry(ctx.c, image))
            {
                return self.entry_value::<M>(ctx.c, &entry, ctx.meter, false);
            }
        }
        match ctx.c.def(id) {
            Def::Expr(def) if def.kind() == Kind::Function => {
                let entry = expr::entry(ctx.c, def);
                // the tree a CAS command built (`Polynomial`)
                let entry = cas_tree(entry).unwrap_or(entry);
                // a function that calls other functions shows them expanded
                let expanded = super::expand::calls_functions(ctx.c, entry)
                    .then(|| super::expand::expanded(ctx.c, entry))
                    .flatten();
                let simplify = ctx.c.simplifies_coefficients(id);
                let format = Self {
                    simplify_coefficients: !self.xml && simplify,
                    keep_zero_terms: !self.xml && !simplify,
                    expanded: expanded.is_some(),
                    ..self
                };
                format.entry_value::<M>(ctx.c, expanded.as_ref().unwrap_or(entry), ctx.meter, true)
            }
            // the tree a calculus command keeps in its record; a secret
            // tree (`isSecret`) shows the command instead, and the freehand
            // function its operation
            Def::Calculus(d) if d.keeps_tree_secret() => Some(self.secret_definition(ctx.c, &d)),
            Def::Calculus(CalculusDef::Freehand { .. }) => Some("freehand(x)".to_owned()),
            Def::Calculus(CalculusDef::EmptyData | CalculusDef::Data { .. }) => {
                Some(Self::data_operation("x", self.latex))
            }
            Def::Calculus(d)
                if d.has_record() && matches!(value, Value::Function | Value::FunctionNVar) =>
            {
                let simplify = ctx.c.simplifies_coefficients(id);
                let format = Self {
                    simplify_coefficients: !self.xml && simplify,
                    keep_zero_terms: !self.xml && !simplify,
                    ..self
                };
                format.entry_value::<M>(
                    ctx.c,
                    expr::function_object_entry(ctx.c, id)?,
                    ctx.meter,
                    true,
                )
            }
            Def::Expr(def) if def.kind() == Kind::FunctionNVar => {
                let entry = expr::entry(ctx.c, def);
                if let Node::Side(equation, left) = entry.nodes[entry.root as usize] {
                    if let Some(entry) = expr::equation::side_entry(ctx.c, equation, left) {
                        return self.entry_value::<M>(ctx.c, entry, ctx.meter, true);
                    }
                    let display = self.equation::<M>(ctx.c, equation, ctx.meter)?;
                    let (lhs, rhs) = display.split_once(self.equals())?;
                    return Some(if left { lhs } else { rhs }.to_owned());
                }
                let entry = cas_tree(entry).unwrap_or(entry);
                // the calls of other functions show expanded
                let expanded = super::expand::calls_functions(ctx.c, entry)
                    .then(|| super::expand::expanded(ctx.c, entry))
                    .flatten();
                let format = Self {
                    expanded: expanded.is_some(),
                    ..self
                };
                format.entry_value::<M>(ctx.c, expanded.as_ref().unwrap_or(entry), ctx.meter, true)
            }
            _ if ctx.c.kind(id) == Kind::Curve => ctx
                .c
                .curve_text_in::<M>(self, id, ctx.meter)
                .or_else(|| Some(self.shown_complex(Kind::Curve, value, style))),
            Def::PenStroke => {
                let stroke = ctx.c.stroke(id)?;
                let coords = crate::algo::stroke::saved_coords(stroke);
                let (left, right) = if self.latex {
                    (r"\left[", r" \right]")
                } else {
                    ("[", "]")
                };
                let command = "PenStrokeBezier";
                ctx.bounded_text(command.len() + left.len() + coords.len() + right.len())?;
                Some(format!("{command}{left}{coords}{right}"))
            }
            Def::Locus(locus) => {
                let (command, objects) = match locus {
                    LocusDef::Path { point, mover } => ("Locus", [Some(point), Some(mover)]),
                    LocusDef::Slider { point, slider } => ("Locus", [Some(point), Some(slider)]),
                    LocusDef::Ode { point, source } => ("Locus", [Some(source), Some(point)]),
                    LocusDef::Frozen | LocusDef::Numeric(_) => {
                        return Some(self.shown_complex(ctx.c.kind(id), value, style))
                    }
                    LocusDef::SlopeField(source) => ("SlopeField", [Some(source), None]),
                    LocusDef::Hull(list) => ("Hull", [Some(list), None]),
                };
                let args = objects
                    .into_iter()
                    .flatten()
                    .map(|id| {
                        let label = ctx.c.label(id);
                        if label.starts_with('\0') {
                            self.object_value(ctx, id)
                        } else {
                            Some(Self::label(label, self.latex))
                        }
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(self.command(command, &args))
            }
            _ => Some(self.shown_complex(ctx.c.kind(id), value, style)),
        }
    }

    /// The value string of the function `id` (`GeoFunction.toValueString`).
    fn function_text(self, c: &Construction, id: Id) -> Option<String> {
        if !c.value(id).is_defined() {
            // `GeoFunctionNVar.toValueString` prints the tree of a function
            // it holds, which undefined numbers leave undefined (`NaN`)
            if let (true, Def::Expr(def)) = (self.xml, c.def(id)) {
                let entry = expr::entry(c, def);
                // a CAS command leaves no function behind
                // (`AlgoPolynomialFromFunctionNVar` sets it undefined)
                if def.kind() == Kind::FunctionNVar && entry.cas_root().is_none() {
                    let meter = Lists::new(Vec::new());
                    return self.entry_value::<true>(c, entry, Some(&meter), true);
                }
            }
            return Some("?".into());
        }
        let parsed;
        let entry = match expr::function_object_entry(c, id) {
            Some(entry) => entry,
            None => {
                // a function without a tree reads no context
                parsed = Entry::new(c, expr::parse::parse(c, "0").ok()?, false);
                &parsed
            }
        };
        let meter = Lists::new(Vec::new());
        let ctx = Ctx {
            meter: Some(&meter),
            ..Ctx::<true>::new(c, entry, &Env::None)
        };
        self.object_value(&ctx, id)
    }

    /// An argument of a command in a definition: the label, or the value of
    /// an unlabelled literal argument.
    pub(super) fn argument_label(self, c: &Construction, id: Id) -> String {
        let label = c.label(id);
        if label.starts_with('\0') {
            // an unlabelled function prints its value (`getLabel` gives
            // `toOutputValueString`)
            if matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) {
                if let Some(text) = self.function_text(c, id) {
                    return text;
                }
            }
            self.shown(c.kind(id), c.value(id))
        } else {
            Self::label(label, self.latex)
        }
    }

    /// What a secret calculus function shows in place of its expression:
    /// the command with its arguments (`AlgoDerivative.getDefinition`),
    /// and the integral of `AlgoIntegral.toString` in LaTeX.
    pub(super) fn secret_definition(self, c: &Construction, d: &CalculusDef) -> String {
        if let CalculusDef::PartialIntegral {
            function,
            parameter,
        } = *d
        {
            let id = Id(function as usize);
            let name = c
                .function_variable(id)
                .and_then(|names| names.split(", ").nth(parameter as usize))
                .unwrap_or("?");
            let body = self.argument_label(c, id);
            if self.latex {
                return format!(r"\int {body}\,\mathrm{{d}}{name}");
            }
            return self.command("NIntegral", &[body, name.to_owned()]);
        }
        if let CalculusDef::PartialDerivative {
            function,
            variable,
            order,
            ..
        } = *d
        {
            let mut args = vec![
                self.argument_label(c, Id(function as usize)),
                c.text(Id(variable as usize)).unwrap_or("?").to_owned(),
            ];
            args.extend(order.map(|id| self.argument_label(c, Id(id as usize))));
            return self.command("NDerivative", &args);
        }
        let args: Vec<String> = d
            .argument_labels()
            .into_iter()
            .map(|id| self.argument_label(c, id))
            .collect();
        let name = match d {
            CalculusDef::Derivative { .. } => "NDerivative",
            CalculusDef::IndefiniteIntegral { .. } | CalculusDef::NumericInterval { .. } => {
                "NIntegral"
            }
            _ => unreachable!("only a secret function reaches here"),
        };
        if self.latex && name == "NIntegral" {
            // `\int f\,dx` and `\int\limits_{a}^{b}f\,dx`
            let integral = match args.as_slice() {
                [f] => format!(r"\int {f}"),
                [f, a, b, _] => format!(r"\int\limits_{{{a}}}^{{{b}}}{f}"),
                _ => unreachable!("the integral names one or four objects"),
            };
            return format!("{integral}\\,\\mathrm{{d}}x");
        }
        self.command(name, &args)
    }

    pub(super) fn user_equation<const M: bool>(
        self,
        c: &Construction,
        id: Id,
        meter: Option<&Lists>,
        substitute: bool,
    ) -> Option<String> {
        let side = |left| {
            let entry = expr::equation::user_side_entry(c, id, left)?;
            let format = Self {
                simplify_coefficients: false,
                ..self
            };
            if substitute
                && c.is_expression_implicit(id)
                && super::expand::calls_functions(c, entry)
            {
                if let Some(expanded) = super::expand::expanded(c, entry) {
                    return format.entry_value::<M>(c, &expanded, meter, true);
                }
            }
            // ExpressionSerializer expands a multivariable call in value
            // form and brackets the substituted body in plain text.
            if substitute && matches!(entry.nodes[entry.root as usize], Node::Apply2(..)) {
                if let Some(expanded) = super::expand::expanded(c, entry) {
                    if !matches!(expanded.nodes[expanded.root as usize], Node::Apply2(..)) {
                        let text = format.entry_value::<M>(c, &expanded, meter, true)?;
                        return Some(if self.latex {
                            text
                        } else {
                            self.parenthesize(text)
                        });
                    }
                }
            }
            format.entry_value::<M>(c, entry, meter, substitute)
        };
        if c.is_vector_line(id) {
            return Some(format!("X{}{}", self.equals(), side(true)?));
        }
        if c.is_parametric_line(id) {
            let pair = self.pair(&side(true)?, &side(false)?);
            return Some(format!("X{}{pair}", self.equals()));
        }
        Some(format!("{}{}{}", side(true)?, self.equals(), side(false)?))
    }

    /// `Operation.DATA` of the argument.
    pub(super) fn data_operation(argument: &str, latex: bool) -> String {
        if latex {
            format!(r"DataFunction\left[{argument} \right]")
        } else {
            format!("DataFunction[{argument}]")
        }
    }

    pub(super) fn entry_value<const M: bool>(
        self,
        c: &Construction,
        entry: &Entry,
        meter: Option<&Lists>,
        substitute: bool,
    ) -> Option<String> {
        let ctx = Ctx {
            lists: meter,
            meter,
            ..Ctx::new(c, entry, &Env::None)
        };
        self.expression::<M>(&ctx, entry.root, substitute, 0)
    }

    /// The sides of a user equation may evaluate anonymous list commands.
    /// Use the same bounded scratch space as a text inside the construction.
    fn standalone_equation(self, c: &Construction, id: Id) -> Option<String> {
        let meter = Lists::new(Vec::new());
        self.equation::<true>(c, id, Some(&meter))
    }

    fn equation<const M: bool>(
        self,
        c: &Construction,
        id: Id,
        meter: Option<&Lists>,
    ) -> Option<String> {
        let kind = c.kind(id);
        if kind == Kind::ImplicitCurve {
            if c.is_expression_implicit(id) {
                return if c.value(id).is_defined() {
                    let user = c.equation_form(id) == Some(&EquationForm::User);
                    self.user_equation::<M>(c, id, meter, user)
                } else {
                    Some("?".into())
                };
            }
            // The typed equation shows even while the curve is undefined:
            // `GeoImplicitCurve.toOutputValueString` of a list element
            // prints its definition.
            if c.equation_form(id) == Some(&EquationForm::User) {
                // the image of a transformation has no definition to print
                if expr::equation::implicit::is_image(c, id) {
                    return Some(String::new());
                }
                if let Some(text) = expr::equation::implicit::inversion_equation(c, id) {
                    return Some(text);
                }
                #[cfg(feature = "giac")]
                if let Some(text) = expr::equation::implicit::giac_equation(c, id) {
                    return Some(text.to_owned());
                }
                let expanded = matches!(c.def(id), Def::ImplicitCurve(index)
                    if c.implicit_curves[index as usize].1.expanded_residual);
                if let Some(text) = self.user_equation::<M>(c, id, meter, expanded) {
                    return Some(text);
                }
            }
            if !c.value(id).is_defined() {
                return Some("?".into());
            }
            return Some(expr::equation::implicit::raw_equation(
                c.implicit_coefficients(id)?,
                |v| self.number(v),
            ));
        }
        if !matches!(kind, Kind::Line | Kind::Ray | Kind::Circle | Kind::Conic) {
            return None;
        }
        let value = c.value(id);
        if !value.is_defined() {
            return Some("?".into());
        }
        let form = c.equation_form(id);
        // AlgoIf copies the selected conic's definition and equation form.
        if !self.xml
            && matches!(
                form,
                None | Some(EquationForm::Implicit | EquationForm::User)
            )
            && matches!(kind, Kind::Circle | Kind::Conic)
            && matches!(c.def(id), Def::Conditional { .. })
        {
            if let Some(text) = c
                .conditional_source(id)
                .filter(|&source| c.equation_form(source) == Some(&EquationForm::User))
                .and_then(|source| self.user_equation::<M>(c, source, meter, true))
            {
                return Some(text);
            }
        }
        if let (None, Def::Expr(def)) = (form, c.def(id)) {
            let entry = expr::entry(c, def);
            if let (Node::ItemObject(_), Some(source)) =
                (entry.nodes[entry.root as usize], expr::copied_object(c, id))
            {
                return self.equation::<M>(c, source, meter);
            }
        }
        if form == Some(&EquationForm::User) {
            if let Some(text) = self.user_equation::<M>(c, id, meter, true) {
                return Some(text);
            }
        }
        match value {
            Value::Line { a, b, c: d } | Value::Ray { a, b, c: d, .. } => {
                if let Some(EquationForm::Parametric(parameter)) = form {
                    let start = match value {
                        Value::Ray { x, y, .. } => Some((x, y)),
                        _ => match c.def(id) {
                            Def::Line(point, _)
                            | Def::Parallel { through: point, .. }
                            | Def::Perpendicular { through: point, .. } => match c.value(point) {
                                Value::Point { x, y } => Some((x, y)),
                                _ => None,
                            },
                            _ => None,
                        },
                    };
                    let (x, y) = start.unwrap_or_else(|| {
                        if a.abs() > b.abs() {
                            (-d / a, 0.0)
                        } else {
                            (0.0, -d / b)
                        }
                    });
                    return Some(format!(
                        "X{}({}, {}) + {} ({}, {})",
                        self.equals(),
                        self.number(x),
                        self.number(y),
                        parameter,
                        self.number(b),
                        self.number(-a)
                    ));
                }
                Some(self.line(a, b, d, form))
            }
            // a zero radius makes the circle a single point
            // (`GeoQuadricND.setSphereNDMatrix`), shown by its implicit equation
            Value::Circle { r, .. } if r.abs() < crate::tol::STANDARD_PRECISION => {
                Some(self.conic_equation(&c.conic(id)?))
            }
            Value::Circle { cx, cy, r } if matches!(form, None | Some(EquationForm::Specific)) => {
                Some(self.circle(cx, cy, r))
            }
            Value::Circle { .. } | Value::Conic { .. } => {
                let conic = c.conic(id)?;
                if let Some(form) = form {
                    if let Some(text) =
                        equation::styled_conic_equation(&conic, form, self.latex, &|value| {
                            self.number(value)
                        })
                    {
                        return Some(text);
                    }
                }
                Some(self.conic_equation(&conic))
            }
            _ => None,
        }
    }

    pub(super) fn conic_equation(self, conic: &ConicData) -> String {
        let eq = equation::conic_equation(conic, &|value| self.number(value));
        if self.latex {
            eq.replace('²', "^{2}").replace(" = ", self.equals())
        } else {
            eq
        }
    }

    fn equals(self) -> &'static str {
        if self.latex {
            r"\, = \,"
        } else {
            " = "
        }
    }

    fn coefficient(self, value: f64) -> String {
        match value {
            1.0 => String::new(),
            -1.0 => "-".into(),
            _ => self.number(value),
        }
    }

    pub(super) fn line(self, a: f64, b: f64, c: f64, form: Option<&EquationForm>) -> String {
        let eq = self.equals();
        let general = form == Some(&EquationForm::General);
        if b.abs() < STANDARD_PRECISION {
            if general {
                let constant = self.number((c / a).abs());
                let mut lhs = String::from("x");
                if constant != "0" {
                    let sign = if c / a < 0.0 { '-' } else { '+' };
                    lhs.push_str(&format!(" {sign}  {constant}"));
                }
                return format!("{lhs}{eq}0");
            }
            return equation::explicit_line([a, b, c], self.latex, &|v| self.number(v));
        }
        if general && a.abs() < STANDARD_PRECISION {
            let constant = c / b;
            let sign = if constant < 0.0 { '-' } else { '+' };
            return format!("y {sign} {}{eq}0", self.number(constant.abs()));
        }
        if !general && (a.abs() < STANDARD_PRECISION || form == Some(&EquationForm::Explicit)) {
            return equation::explicit_line([a, b, c], self.latex, &|v| self.number(v));
        }
        let scale = if general {
            1.0
        } else {
            equation::equation_scale(&[a, b, c])
        };
        let mut lhs = format!("{}x", self.coefficient(a / scale));
        let b = b / scale;
        if b.abs() > 0.005 {
            let sign = if b < 0.0 { '-' } else { '+' };
            lhs.push_str(&format!(" {sign} {}y", self.coefficient(b.abs())));
        }
        if general && c.abs() > 0.005 {
            let sign = if c < 0.0 { '-' } else { '+' };
            lhs.push_str(&format!(" {sign} {}", self.number(c.abs())));
        }
        let rhs = if general { 0.0 } else { -c / scale };
        format!("{lhs}{eq}{}", self.number(rhs))
    }

    pub(super) fn circle(self, cx: f64, cy: f64, r: f64) -> String {
        let square = |var: &str, center: f64| {
            // `GeoQuadricND.buildSphereNDString` tests the raw coordinate.
            let base = if center.abs() < crate::tol::STANDARD_PRECISION {
                var.to_owned()
            } else {
                let sign = if center < 0.0 { '+' } else { '-' };
                format!("({var} {sign} {})", self.number(center.abs()))
            };
            format!("{base}{}", if self.latex { "^{2}" } else { "²" })
        };
        format!(
            "{} + {} = {}",
            square("x", cx),
            square("y", cy),
            self.number(r * r)
        )
    }
}

/// The tree a CAS command keeps for the function it computed
/// (`AlgoPolynomialFromFunctionNVar`), printed in place of the command.
fn cas_tree(entry: &Entry) -> Option<&Entry> {
    match &entry.extra {
        expr::StoredExtra::Cas(form) => form.tree(),
        _ => None,
    }
}
