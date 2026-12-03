// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLine.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoCurveCartesian.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoLocusND.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

use super::Format;
use crate::algo::calculus::CalculusDef;
use crate::algo::conic_nd::ConicData;
use crate::algo::measure::MeasureDef;
use crate::equation;
use crate::expr::eval::{Ctx, Env, Lists};
use crate::expr::{self, Entry, Node};
use crate::kernel::locus::LocusDef;
use crate::kernel::{Construction, Def, EquationForm, Id, Kind, Value};
use crate::tol::STANDARD_PRECISION;

impl Construction {
    /// A line, ray or conic equation in the object's current display form.
    pub fn formatted_equation(&self, id: Id) -> Option<String> {
        Format::new(false).equation::<false>(self, id, None)
    }

    /// The value string of a function, or of an object with an equation.
    pub(crate) fn object_text(&self, id: Id) -> Option<String> {
        let format = Format::new(false);
        let entry = match self.def(id) {
            Def::Expr(def) if matches!(def.kind(), Kind::Function | Kind::FunctionNVar) => {
                expr::entry(self, def)
            }
            Def::Calculus(d) if d.has_record() => expr::function_object_entry(self, id)?,
            _ => return format.equation::<false>(self, id, None),
        };
        let meter = Lists::new(Vec::new());
        let ctx = Ctx {
            meter: Some(&meter),
            ..Ctx::<true>::new(self, entry, &Env::None)
        };
        format.object_value(&ctx, id)
    }

    /// The value string of a Cartesian curve, `(x(t), y(t))`, as `Text`
    /// writes it (`GeoCurveCartesian.toValueString`); `None` for any other
    /// object.
    pub fn curve_text(&self, id: Id) -> Option<String> {
        let format = Format::new(false);
        let meter = Lists::new(Vec::new());
        let Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) = self.def(id) else {
            // the image of a curve shows its transformed coordinate trees
            let [x, y] = super::curve_image::image_coordinates(self, id)?;
            let [x, y] = [x, y].map(|e| format.entry_value::<false>(self, &e, Some(&meter), true));
            return Some(format!("({}, {})", x?, y?));
        };
        let mut values = coordinates.into_iter().map(|coordinate| {
            let Def::Expr(def) = self.def(Id(coordinate as usize)) else {
                return None;
            };
            format.entry_value::<false>(self, expr::entry(self, def), Some(&meter), true)
        });
        Some(format!("({}, {})", values.next()??, values.next()??))
    }

    /// The parameter the Cartesian curve `id` is written in
    /// (`VarString.getVarString` of a curve).
    pub fn curve_parameter(&self, id: Id) -> Option<&str> {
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
        match (self.kind(id), self.def(id)) {
            (Kind::Function, _) => {
                Some(expr::function_object_entry(self, id).map_or("x", |e| e.variable(self)))
            }
            (Kind::FunctionNVar, Def::Expr(def)) => match expr::entry(self, def).variable(self) {
                "x" => Some("x, y"),
                names => Some(names),
            },
            _ => None,
        }
    }

    /// The body of a function's tree in LaTeX, without its variables.
    fn function_body(&self, entry: &Entry) -> Option<String> {
        let meter = Lists::new(Vec::new());
        Format::new(true).entry_value::<true>(self, entry, Some(&meter), false)
    }
}

impl Construction {
    /// Mathematical definitions and rectangular numeric list values for the algebra panel.
    pub fn algebra_formula(&self, id: Id) -> Option<String> {
        let format = Format::new(true);
        match self.def(id) {
            Def::Expr(def) if matches!(def.kind(), Kind::Function | Kind::FunctionNVar) => {
                let entry = match def.kind() {
                    Kind::Function => expr::function_object_entry(self, id)?,
                    _ => expr::entry(self, def),
                };
                let body = self.function_body(entry)?;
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
                let body = self.function_body(entry)?;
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
    pub(super) fn object_value<const M: bool>(self, ctx: &Ctx<'_, M>, id: Id) -> Option<String> {
        let value = ctx.c.value(id);
        // a point in the style `COORD_COMPLEX` or `COORD_POLAR` prints in it
        let style = ctx.c.coordinate_mode(id);
        if !value.is_defined() {
            return Some(self.shown(ctx.c.kind(id), value));
        }
        if let Some(eq) = self.equation::<M>(ctx.c, id, ctx.meter) {
            return Some(eq);
        }
        // a copy of a list element shows what it copies
        if let Some(source) = expr::copied_object(ctx.c, id) {
            return self.object_value(ctx, source);
        }
        match ctx.c.def(id) {
            Def::Expr(def) if def.kind() == Kind::Function => {
                let entry = expr::entry(ctx.c, def);
                // a function that calls other functions shows them expanded
                let expanded = super::expand::calls_functions(ctx.c, entry)
                    .then(|| super::expand::expanded(ctx.c, entry))
                    .flatten();
                let format = Self {
                    simplify_coefficients: true,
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
            Def::Calculus(d) if d.has_record() => {
                let format = Self {
                    simplify_coefficients: true,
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
                Some("?".into())
            }
            Def::Measure(MeasureDef::CartesianCurve { coordinates, .. }) => {
                let mut values = coordinates.into_iter().map(|id| {
                    let Def::Expr(def) = ctx.c.def(Id(id as usize)) else {
                        return None;
                    };
                    self.entry_value::<M>(ctx.c, expr::entry(ctx.c, def), ctx.meter, true)
                });
                Some(format!("({}, {})", values.next()??, values.next()??))
            }
            Def::Locus(locus) => {
                let (command, objects) = match locus {
                    LocusDef::Path { point, mover } => ("Locus", [Some(point), Some(mover)]),
                    LocusDef::Slider { point, slider } => ("Locus", [Some(point), Some(slider)]),
                    LocusDef::Ode { point, source } => ("Locus", [Some(source), Some(point)]),
                    LocusDef::Numeric(_) => {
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

    /// An argument of a command in a definition: the label, or the value of
    /// an unlabelled literal argument.
    fn argument_label(self, c: &Construction, id: Id) -> String {
        let label = c.label(id);
        if label.starts_with('\0') {
            self.shown(c.kind(id), c.value(id))
        } else {
            Self::label(label, self.latex)
        }
    }

    /// What a secret calculus function shows in place of its expression:
    /// the command with its arguments (`AlgoDerivative.getDefinition`),
    /// and the integral of `AlgoIntegral.toString` in LaTeX.
    pub(super) fn secret_definition(self, c: &Construction, d: &CalculusDef) -> String {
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
            let format = Self {
                simplify_coefficients: false,
                ..self
            };
            format.entry_value::<M>(
                c,
                expr::equation::side_entry(c, id, left)?,
                meter,
                substitute,
            )
        };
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

    fn entry_value<const M: bool>(
        self,
        c: &Construction,
        entry: &Entry,
        meter: Option<&Lists>,
        substitute: bool,
    ) -> Option<String> {
        let ctx = Ctx {
            meter,
            ..Ctx::new(c, entry, &Env::None)
        };
        self.expression::<M>(&ctx, entry.root, substitute, 0)
    }

    fn equation<const M: bool>(
        self,
        c: &Construction,
        id: Id,
        meter: Option<&Lists>,
    ) -> Option<String> {
        let kind = c.kind(id);
        if kind == Kind::ImplicitCurve {
            if !c.value(id).is_defined() {
                return Some("?".into());
            }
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
                if let Some(text) = self.user_equation::<M>(c, id, meter, false) {
                    return Some(text);
                }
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
            let center = self.number(center);
            let base = match center.as_str() {
                "0" => var.to_owned(),
                s if s.starts_with('-') => format!("({var} + {})", &s[1..]),
                s => format!("({var} - {s})"),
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
