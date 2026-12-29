// Follows GeoGebra's EUPL 1.2 RelativeCopy, CmdFillCells, AlgebraProcessor
// (processEquation) and VariableReplacerAlgorithm.
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.

//! Cells that hold an equation: `A1: x^2 + y^2 = B1`, typed into the cell,
//! dragged, filled with `FillCells` and pasted.
//!
//! The kernel keeps the coefficients of an equation. The text that a copy
//! moves the references of is the line that made the cell.

use std::borrow::Cow;

use super::{
    names_cell, prepare, reads_name, reads_objects, split_cell_products, stored_input, typed_body,
    Address, CIRCULAR, LIMIT, MAX_SOURCE_BYTES,
};
use crate::{expr, script, Construction, Def, Id, Kind};

/// A fill has no equation to copy for the conic it was given.
const NO_CONIC_SOURCE: &str = "the conic has no equation that a fill can copy";
/// A fill has no equation to copy for the line it was given.
const NO_LINE_SOURCE: &str = "the line has no equation that a fill can copy";

impl Construction {
    /// Whether `id` is a conic that an equation in `x` and `y` defines, free
    /// (`GeoConic` of `processEquation`) or dependent
    /// (`AlgoDependentConic`). A conic a command made is none.
    pub fn is_equation_conic(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Equation(d) if d.is_conic())
    }

    /// Whether `id` is a line that an equation in `x` and `y` defines
    /// (`GeoLine` of `processEquation`, or `AlgoDependentLine`). A line a
    /// command made (`Line(A, B)`) is none: its copy is the command.
    pub fn is_equation_line(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Equation(d) if !d.is_conic())
    }

    /// Whether a copy of `id` is defined by an equation: `RelativeCopy
    /// .doCopyNoStoringUndoInfo0` takes `getDefinition` of the source
    /// whatever its class, and for a line, a conic, an implicit curve or a
    /// function that an equation made (`y = B1 x^3`) this is the equation.
    pub(crate) fn is_equation_copy(&self, id: Id) -> bool {
        matches!(self.def(id), Def::Equation(_)) || self.typed_equation(id).is_some()
    }

    /// The equation of the line `name: lhs = rhs`, or of the cell edit
    /// `A1 = $cell("lhs = rhs")`, that made the object.
    fn typed_equation(&self, id: Id) -> Option<Cow<'_, str>> {
        let line = script::split_comment(self.file_definition(id)?).0;
        let at = line.find([':', '='])?;
        let (head, rhs) = (line[..at].trim(), &line[at + 1..]);
        if head != self.label(id) {
            return None;
        }
        let equation = if line[at..].starts_with(':') {
            Cow::Borrowed(rhs.trim())
        } else if self.kind(id) != Kind::Text {
            Cow::Owned(without_name(typed_body(&stored_input(rhs)?)).to_owned())
        } else {
            // An input that did not evaluate left a text in the cell.
            return None;
        };
        (!equation.starts_with('=') && is_equation_formula(&equation)).then_some(equation)
    }

    /// The line that defines a cell as the equation typed into it did.
    pub fn edited_equation_line(&self, id: Id) -> Option<String> {
        match self.typed_equation(id)? {
            Cow::Owned(equation) => Some(definition_line(self.label(id), &equation, true)),
            Cow::Borrowed(_) => None,
        }
    }

    /// The equation a copy of the object `id` is defined by (`getDefinition`,
    /// or `toValueString` of a changeable object without a definition), with
    /// the `$` of its references as they were typed. `None` when the kernel
    /// kept no text for an equation that reads objects: its tree does not
    /// tell an absolute reference from a relative one.
    pub(crate) fn equation_copy_source(&self, id: Id) -> Option<String> {
        if !self.is_equation_copy(id) {
            return None;
        }
        // The copy moves the references of the parsed definition, in which
        // `B1x` already is the product of the cell and the variable.
        let split = |text: &str| split_cell_products(self, text.trim());
        // A turned or moved conic keeps the equation of its new place, and
        // an equation whose commands were lowered the typed one.
        let source = self
            .construction_source(id)
            .filter(|text| is_equation_formula(text))
            .map(Cow::Borrowed);
        if let Some(text) = source.or_else(|| self.typed_equation(id)) {
            return Some(split(&text));
        }
        // A free conic or line is its value.
        if self.is_independent_equation(id) {
            let values = self.equation_coefficient_values(id)?;
            return if self.is_equation_conic(id) {
                conic_equation(&values)
            } else {
                line_equation(&values)
            };
        }
        None
    }

    /// Why a fill cannot copy the equation object `id`.
    pub(super) fn no_equation_source(&self, id: Id) -> &'static str {
        if self.is_equation_line(id) {
            NO_LINE_SOURCE
        } else {
            NO_CONIC_SOURCE
        }
    }

    /// An equation typed into a cell, `x^2+y^2=B1` or `y=B1x`. `None` for
    /// every other input, which the callers read as before.
    ///
    /// `RelativeCopy.prepareNewValue` and `updateOldValue` hand the input,
    /// without its leading equals sign, to the algebra processor on its own,
    /// which reads it with `processEquation`; the cell name becomes the
    /// label afterwards (`LabelManager.setLabels`). The result is the object
    /// that the line `A1: x^2+y^2=B1` makes, so the cell is defined as that
    /// line defines it. After `A1 =` the equals sign of the input would be
    /// no equation for the parser (`spreadsheet-equationedit`).
    ///
    /// The kernel replaces a conic by a conic in place. Any other cell that
    /// exists keeps its object and the refusal of the replacement goes to
    /// the caller, which builds the construction again with the edit in the
    /// place of the old definition (`Construction.replace`).
    pub(super) fn edited_equation(
        &mut self,
        existing: Option<Id>,
        label: &str,
        body: &str,
    ) -> Option<Result<(), String>> {
        // The cell name takes the place of a name that is new.
        let body = match without_name(body) {
            unnamed if unnamed.len() < body.len() => {
                let name = body[..body.find(':')?].trim();
                if self.resolve_label(name).is_some() {
                    return None;
                }
                unnamed
            }
            _ => body,
        };
        // An assignment (`B1 = 4`), a comparison and a text are no equation.
        if !is_equation_formula(body)
            || !matches!(
                script::unlabelled_equation(self, &body.replace('$', "")),
                Some(script::Unlabelled::Equation(_))
            )
        {
            return None;
        }
        // `A1x` reads the cell `A1` once it exists.
        if reads_name(&split_cell_products(self, body), label) {
            return Some(Err(CIRCULAR.into()));
        }
        // The editor commits the equation the cell already has (Enter on an
        // unchanged cell): a dependent curve is the same object after
        // `Construction.replace`, so it stays as it is, with the objects
        // that read it.
        if existing.is_some_and(|id| {
            self.typed_equation(id).as_deref() == Some(body) && self.reads_through(id, body)
        }) {
            return Some(Ok(()));
        }
        // Nothing of the trial stays. An input that is no equation after
        // all, such as `y=B1x` with an empty `B1`, becomes a text.
        let before = self.checkpoint();
        let staged = prepare(self, body, Some(label)).and_then(|()| {
            let temp = format!("\0spreadsheet{}", self.len());
            script::define_equation(self, &temp, body)
        });
        self.discard_since(before);
        match staged {
            Ok(Some(_)) => {}
            Err(error) if error == LIMIT => return Some(Err(error)),
            Ok(None) | Err(_) => return None,
        }
        let old = existing.map(|id| {
            let hidden = self.is_hidden_cell(id)
                || (self.is_named_blank_cell(id) && !self.is_shown_cell(id));
            (id, self.kind(id), hidden)
        });
        // `lookupLabel` with `autoCreate` makes the empty cells the equation
        // reads. A refused edit leaves none of them.
        let before = self.checkpoint();
        let defined = prepare(self, body, Some(label))
            .and_then(|()| script::define_cell_equation(self, label, body));
        Some(match defined {
            Ok(_) => {
                if let Some((id, kind, hidden)) = old {
                    // As in `retyped_cell`.
                    let kept = hidden && self.kind(id) == kind && !reads_objects(self, body);
                    self.set_hidden_cell(id, kept);
                }
                Ok(())
            }
            Err(error) => {
                self.discard_since(before);
                Err(error)
            }
        })
    }

    /// What the editor shows for a cell with an equation that reads objects
    /// and was not typed into it. A free one shows its value.
    pub(super) fn equation_input(&self, id: Id) -> Option<String> {
        let equation = self.typed_equation(id)?;
        self.reads_through(id, &equation)
            .then(|| format!("={equation}"))
    }

    /// Whether the curve `id` depends on objects through its equation.
    fn reads_through(&self, id: Id, equation: &str) -> bool {
        match self.def(id) {
            Def::Equation(_) => !self.is_independent_equation(id),
            _ => reads_objects(self, &split_cell_products(self, equation)),
        }
    }

    /// Whether the equation of the curve `id` names the cell `label`.
    pub(crate) fn equation_names_cell(&self, id: Id, label: &str) -> bool {
        self.is_equation_copy(id)
            && self
                .equation_copy_source(id)
                .is_some_and(|equation| names_cell(&equation, label))
    }
}

/// `Construction.lookupLabel` with `autoCreate`: the equation of the line
/// `name: rhs` makes the empty cells it reads, as a formula after `=` does.
/// The copy `A3: x^2 + y^2 = B2` of a fill is then read again by the journal
/// and a saved document while `B2` is still missing: the conic is undefined
/// until the cell gets a value.
pub(crate) fn prepare_equation(c: &mut Construction, name: &str, rhs: &str) -> Result<(), String> {
    if !is_equation_formula(rhs) {
        return Ok(());
    }
    prepare(c, rhs, Some(name))
}

/// Keeps the line of the equation that made a cell, for the fills that copy
/// it.
pub(crate) fn retain_cell_equation(c: &mut Construction, id: Option<Id>, rhs: &str) {
    // An internal name in the text is no input that a line can read again.
    let Some(id) = id.filter(|_| is_equation_formula(rhs) && !rhs.contains('\0')) else {
        return;
    };
    let label = c.label(id).to_owned();
    if Address::parse(&label).is_some_and(|address| address.label() == label) {
        c.retain_file_definition(id, &format!("{label}: {}", rhs.trim()));
    }
}

/// `c: x^2 + y^2 = 4` without the name. A colon between two cells is a range.
fn without_name(body: &str) -> &str {
    let named = script::find_top_level(body, ':')
        .filter(|&at| script::is_variable(body[..at].trim()))
        .filter(|_| script::typed_cell_range_start(body).is_none());
    named.map_or(body, |at| body[at + 1..].trim())
}

/// Whether a formula is an equation: one `=` outside brackets that is no
/// part of a comparison. A text is no equation.
pub(super) fn is_equation_formula(formula: &str) -> bool {
    formula.len() <= MAX_SOURCE_BYTES
        && !formula.contains('"')
        && expr::equation::split_equation(formula).is_ok()
}

/// `A x^2 + B x y + C y^2 + D x + E y + F = 0` with numbers that read back
/// exactly. `None` without a term of the second degree, which would read
/// back as a line.
fn conic_equation(values: &[f64]) -> Option<String> {
    let quadratic = values.get(..3)?.iter().any(|&v| v != 0.0);
    quadratic
        .then(|| coefficient_equation(values, &[" x^2", " x y", " y^2", " x", " y", ""]))
        .flatten()
}

/// `a x + b y + c = 0` with numbers that read back exactly: the value of a
/// free line. Every such equation is of degree one at most, a line again.
fn line_equation(values: &[f64]) -> Option<String> {
    coefficient_equation(values, &[" x", " y", ""])
}

fn coefficient_equation(values: &[f64], terms: &[&str]) -> Option<String> {
    if values.len() != terms.len() || values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let terms: Vec<String> = values
        .iter()
        .zip(terms)
        .map(|(&v, term)| {
            if v < 0.0 {
                format!("({v}){term}")
            } else {
                format!("{v}{term}")
            }
        })
        .collect();
    Some(format!("{} = 0", terms.join(" + ")))
}

/// The line that defines the cell `label` by `formula`. An equation takes
/// the colon of `A2: x^2 + y^2 = B2`: after `A2 =` its own `=` is no
/// equation for the parser.
pub(super) fn definition_line(label: &str, formula: &str, equation: bool) -> String {
    if equation {
        format!("{label}: {formula}")
    } else {
        format!("{label} = {formula}")
    }
}

/// The line that defines `label` by what was typed into a cell.
pub fn typed_line(label: &str, definition: &str) -> String {
    definition_line(label, definition, is_equation_formula(definition))
}

/// The line that makes the cell `to` a copy of the object `id`, which
/// `source` of [`Construction::relative_source`] defines.
pub fn copy_line(c: &Construction, id: Id, to: Address, source: &str) -> String {
    definition_line(&to.label(), source, c.is_equation_copy(id))
}
