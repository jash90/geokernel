//! Reading the arguments of a scripting command as GeoGebra's `resArgs`
//! resolves them: a label names an object, anything else is evaluated
//! against the construction for this call only.

use super::{Workbench, MAX_DEPTH};
use geo_kernel::expr::Element;
use geo_kernel::{Construction, Id, Kind, Value};

/// The longest text read as one argument.
pub(crate) const MAX_ARGUMENT_BYTES: usize = 4096;

/// An argument of a scripting command.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Arg {
    /// An object of the construction.
    Object(Id),
    /// A number written in the argument; `NaN` is an undefined number.
    Number(f64),
    Boolean(bool),
    Text(String),
    Point(f64, f64),
    Vector(f64, f64),
    /// A list written in the argument: the objects it names and its values.
    List(Vec<Arg>),
    /// An element of another kind that has no label of its own.
    Unnamed(Kind),
}

impl Arg {
    /// `evaluateDouble` of the argument: `None` for anything that is not a
    /// number, `NaN` for an undefined one.
    pub(crate) fn number(&self, c: &Construction) -> Option<f64> {
        match self {
            Self::Number(v) => Some(*v),
            Self::Object(id) if c.kind(*id).is_number() => Some(match c.value(*id) {
                Value::Number(v) => v,
                _ => f64::NAN,
            }),
            _ => None,
        }
    }

    /// The value of the argument as a boolean.
    pub(crate) fn boolean(&self, c: &Construction) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            Self::Object(id) if c.kind(*id) == Kind::Boolean => {
                Some(matches!(c.value(*id), Value::Bool(true)))
            }
            _ => None,
        }
    }

    /// `getTextString` of the argument: `None` for anything that is not a text.
    pub(crate) fn text(&self, c: &Construction) -> Option<String> {
        match self {
            Self::Text(s) => Some(s.clone()),
            Self::Object(id) if c.kind(*id) == Kind::Text => {
                Some(c.text(*id).unwrap_or_default().into())
            }
            _ => None,
        }
    }

    /// The coordinates of a point or a vector argument.
    pub(crate) fn coordinates(&self, c: &Construction) -> Option<(f64, f64)> {
        match self {
            Self::Point(x, y) | Self::Vector(x, y) => Some((*x, *y)),
            Self::Object(id) if matches!(c.kind(*id), Kind::Point | Kind::Vector) => {
                match c.value(*id) {
                    Value::Point { x, y } | Value::Vector { x, y } => Some((x, y)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The element written again in a definition: the label of an object
    /// that has one, else its value.
    pub(crate) fn definition_text(&self, c: &Construction) -> Result<String, String> {
        Ok(match self {
            Self::Number(v) if v.is_finite() => v.to_string(),
            Self::Number(_) => "?".to_owned(),
            Self::Boolean(b) => b.to_string(),
            Self::Text(s) => geo_kernel::script::text::literal(s),
            Self::Point(x, y) => format!("({x}, {y})"),
            Self::Vector(x, y) => format!("Vector({x}, {y})"),
            Self::Object(id) => match c.label(*id) {
                label if !label.starts_with('\0') => label.to_owned(),
                // A list copies an element that has no label of its own.
                _ => Self::Object(*id).copied(c)?.definition_text(c)?,
            },
            Self::List(items) => format!(
                "{{{}}}",
                items
                    .iter()
                    .map(|item| item.definition_text(c))
                    .collect::<Result<Vec<_>, _>>()?
                    .join(", ")
            ),
            Self::Unnamed(kind) => {
                return Err(format!(
                    "an element of the list is a {kind} without a label"
                ))
            }
        })
    }

    /// A list element of another kind, as it is stored: its value.
    pub(crate) fn copied(&self, c: &Construction) -> Result<Arg, String> {
        match self {
            Self::Object(id) => Ok(match c.value(*id) {
                Value::Number(v) => Arg::Number(v),
                Value::Bool(b) => Arg::Boolean(b),
                Value::Point { x, y } => Arg::Point(x, y),
                Value::Vector { x, y } => Arg::Vector(x, y),
                _ if c.kind(*id) == Kind::Text => Arg::Text(c.text(*id).unwrap_or_default().into()),
                _ => return Err("an element of the list has no label of its own".into()),
            }),
            other => Ok(other.clone()),
        }
    }

    /// The elements of a list argument.
    pub(crate) fn list(&self, c: &Construction) -> Option<Vec<Arg>> {
        match self {
            Self::List(items) => Some(items.clone()),
            Self::Object(id) if c.kind(*id) == Kind::List => {
                let list = c.elements(*id)?;
                Some((0..list.len()).map(|k| element(&list, k, 0)).collect())
            }
            _ => None,
        }
    }
}

/// The element `k` of the list object: the object itself, else its value.
pub(super) fn element(list: &geo_kernel::expr::List<'_>, k: usize, depth: usize) -> Arg {
    match list.get(k) {
        Some(Element::Text(s)) => Arg::Text(s.into()),
        Some(Element::Value(kind, value)) => match (kind, value) {
            (Kind::Number | Kind::Angle, Value::Number(v)) => Arg::Number(v),
            (Kind::Number | Kind::Angle, Value::Undefined) => Arg::Number(f64::NAN),
            (Kind::Boolean, Value::Bool(b)) => Arg::Boolean(b),
            (Kind::Point, Value::Point { x, y }) => Arg::Point(x, y),
            (Kind::Vector, Value::Vector { x, y }) => Arg::Vector(x, y),
            _ => list.object(k).map_or(Arg::Unnamed(kind), Arg::Object),
        },
        Some(Element::List(nested)) if depth < MAX_DEPTH && list.object(k).is_none() => Arg::List(
            (0..nested.len())
                .map(|k| element(&nested, k, depth + 1))
                .collect(),
        ),
        _ => list.object(k).map_or(Arg::Unnamed(Kind::List), Arg::Object),
    }
}

/// The number an object holds, `NaN` when it is undefined.
pub(crate) fn number_of(c: &Construction, id: Id) -> f64 {
    match c.value(id) {
        Value::Number(v) => v,
        _ => f64::NAN,
    }
}

impl Workbench {
    /// Reads the text of an argument (`resArgs`). A label names its object;
    /// a number, a list, a text, a point or a vector written in the argument
    /// is evaluated, within the work left for the event.
    pub(crate) fn read(&mut self, text: &str) -> Result<Arg, String> {
        self.read_nested(text, 0, false)
    }

    /// Keep a temporary list as a source expression. The copy writer visits
    /// its elements under a checkpoint with the parent's remaining budget.
    pub(super) fn read_for_copy(&mut self, text: &str) -> Result<Arg, String> {
        self.read_nested(text, 0, true)
    }

    fn read_nested(&mut self, text: &str, depth: usize, copying: bool) -> Result<Arg, String> {
        if depth > MAX_DEPTH {
            return Err("the argument is nested too deep".into());
        }
        // The script may spell c_{1} as c_1. Resolve the object before
        // evaluating its number, so SetValue also gets its writable target.
        if text.len() > MAX_ARGUMENT_BYTES {
            return self
                .construction
                .id(text)
                .map(Arg::Object)
                .ok_or_else(|| "the argument is too long".to_owned());
        }
        if let Some(id) = self.construction.resolve_label(text) {
            return Ok(Arg::Object(id));
        }
        if let Some(value) = self.construction.numeric_value(text) {
            // a list with texts in it is read by the definition alone
            if value.is_nan() && text.contains('"') {
                return Ok(self.evaluate(text, copying).unwrap_or(Arg::Number(value)));
            }
            return Ok(Arg::Number(value));
        }
        if let Some(inner) = text
            .strip_prefix('{')
            .and_then(|t| t.strip_suffix('}'))
            .and_then(split_elements)
        {
            let mut items = Vec::with_capacity(inner.len());
            for part in inner {
                items.push(self.read_nested(part, depth + 1, copying)?);
            }
            return Ok(Arg::List(items));
        }
        self.evaluate(text, copying)
    }

    /// The argument as a number (`getDouble`).
    pub(crate) fn number(&mut self, text: &str) -> Result<f64, String> {
        self.read(text)?
            .number(&self.construction)
            .ok_or_else(|| format!("`{text}` is not a number"))
    }

    /// The argument as an object (`resArg` of an object that must exist).
    pub(crate) fn object(&mut self, text: &str) -> Result<Id, String> {
        match self.read(text)? {
            Arg::Object(id) => Ok(id),
            _ => Err(format!("undefined variable `{text}`")),
        }
    }

    /// Evaluates an argument the construction has no object for: it is
    /// defined with a temporary label, read, and taken away again.
    fn evaluate(&mut self, text: &str, copying: bool) -> Result<Arg, String> {
        self.with_temporary(text, |c, id, before| match (c.kind(id), c.value(id)) {
            (kind, _) if kind.is_number() => Ok(Arg::Number(number_of(c, id))),
            (Kind::Boolean, value) => Ok(Arg::Boolean(value == Value::Bool(true))),
            (Kind::Point, Value::Point { x, y }) => Ok(Arg::Point(x, y)),
            (Kind::Vector, Value::Vector { x, y }) => Ok(Arg::Vector(x, y)),
            (Kind::Text, _) => Ok(Arg::Text(c.text(id).unwrap_or_default().into())),
            (Kind::List, _) if copying => Ok(Arg::Unnamed(Kind::List)),
            (Kind::List, _) => Arg::Object(id)
                .list(c)
                // what the definition made goes away with it
                .filter(|items| {
                    items
                        .iter()
                        .all(|item| !matches!(item, Arg::Object(id) if id.index() >= before))
                })
                .map_or(Ok(Arg::Unnamed(Kind::List)), |items| Ok(Arg::List(items))),
            // An object without a label (`resArgs` of `Polygon(...)`):
            // a command changes it and nothing else.
            (kind, _) => Ok(Arg::Unnamed(kind)),
        })?
    }

    /// Defines `text` with a temporary label, reads the object it made with
    /// `read` (also given the length of the construction before), and takes
    /// it away again.
    pub(crate) fn with_temporary<T>(
        &mut self,
        text: &str,
        read: impl FnOnce(&Construction, Id, usize) -> T,
    ) -> Result<T, String> {
        let budget = self.work_left().ok_or("no script is running")?;
        let before = self.construction.len();
        let label = format!("Zscript{before}");
        if self.construction.id(&label).is_some() {
            return Err("no free label for the argument".into());
        }
        let at = self.construction.checkpoint();
        let defined = geo_kernel::expr::with_evaluation_budget(budget, || {
            // an equation takes its label with a colon (`x + y = 17`)
            let sign = if is_equation(text) { ':' } else { '=' };
            geo_kernel::script::exec(&mut self.construction, &format!("{label} {sign} {text}"))
        });
        let argument = match defined {
            Ok(Some(id)) => Ok(read(&self.construction, id, before)),
            Ok(None) => Err(format!("`{text}` made no object")),
            Err(error) => Err(error),
        };
        // The checkpoint was taken just above: the rollback cannot be refused.
        let _ = self.construction.rollback(at);
        self.construction.take_hidden_requests();
        debug_assert_eq!(self.construction.len(), before);
        argument
    }

    /// The texts of a list argument as `Execute` reads them. `None` for a
    /// list that is undefined, which does nothing.
    pub(crate) fn list_texts(&mut self, text: &str) -> Result<Option<Vec<String>>, String> {
        let list = self.read(text)?;
        let undefined = matches!(list, Arg::Object(id) if self.construction.kind(id) == Kind::List
            && self.construction.elements(id).is_none());
        if undefined {
            return Ok(None);
        }
        let items = list
            .list(&self.construction)
            .ok_or_else(|| format!("`{text}` is not a list"))?;
        let mut texts = Vec::with_capacity(items.len());
        for item in items {
            texts.push(
                item.text(&self.construction)
                    .ok_or_else(|| "every element of the list must be a text".to_owned())?,
            );
        }
        Ok(Some(texts))
    }

    /// The label a parameter of `Execute` writes for `%n`: the label of the
    /// object it names, else the text itself.
    pub(crate) fn argument_label(&mut self, text: &str) -> Result<String, String> {
        Ok(match self.read(text)? {
            Arg::Object(id) => self.construction.label(id).to_owned(),
            _ => text.to_owned(),
        })
    }
}

/// The elements of a list written in an argument.
fn split_elements(inner: &str) -> Option<Vec<&str>> {
    super::split_arguments(inner)
}

/// Whether `text` is an equation: an `=` outside brackets and strings that
/// is not part of `==`, `!=`, `<=`, `>=` or `:=`.
fn is_equation(text: &str) -> bool {
    let chars: Vec<(usize, char)> = geo_kernel::script::unquoted(text).collect();
    let mut depth = 0usize;
    chars.iter().enumerate().any(|(k, &(_, ch))| {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let before = k.checked_sub(1).map(|j| chars[j].1);
        let after = chars.get(k + 1).map(|&(_, c)| c);
        ch == '='
            && depth == 0
            && !matches!(before, Some('=' | '!' | '<' | '>' | ':'))
            && after != Some('=')
    })
}
