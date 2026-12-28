//! The rows of the construction protocol: one for every labelled object, in
//! the order of the construction, the outputs of one command next to each
//! other under one number. The rows hold no text: a window asks for the
//! texts of the rows it shows.

use crate::app::App;
use crate::describe;
use crate::dock;
use crate::tools::Tool;
use crate::workbench::{Row, Workbench};
use geo_kernel::algo::polygon::PolygonDef;
use geo_kernel::kernel::{Construction, Def, Id, Kind};

/// The columns of the table, in the order of the file format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Number,
    Name,
    ToolIcon,
    Description,
    Definition,
    Value,
    Caption,
    Breakpoint,
}

impl Column {
    pub const ALL: [Self; geo_import::protocol::COLUMNS] = [
        Self::Number,
        Self::Name,
        Self::ToolIcon,
        Self::Description,
        Self::Definition,
        Self::Value,
        Self::Caption,
        Self::Breakpoint,
    ];

    pub fn caption(self) -> &'static str {
        match self {
            Self::Number => "Nr",
            Self::Name => "Nazwa",
            Self::ToolIcon => "Narzędzie",
            Self::Description => "Opis",
            Self::Definition => "Definicja",
            Self::Value => "Wartość",
            Self::Caption => "Podpis",
            Self::Breakpoint => "Punkt zatrzymania",
        }
    }

    /// The number always stays.
    pub fn can_hide(self) -> bool {
        self != Self::Number
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtocolRow {
    pub id: Id,
    /// The position of the construction element the object belongs to.
    pub index: usize,
    /// The number shown; the outputs of one command share it.
    pub number: usize,
    /// The first row of its number, which carries the tool.
    pub first: bool,
}

/// The rows, kept until the document changes.
#[derive(Debug, Default)]
pub struct ProtocolRows {
    rows: Vec<ProtocolRow>,
    key: Option<(u64, u64, u64)>,
}

impl ProtocolRows {
    /// The rows of the document as it is now (`ConstructionTableData`).
    pub fn refresh(&mut self, wb: &Workbench) -> &[ProtocolRow] {
        let key = key(wb);
        if self.key != Some(key) {
            self.key = Some(key);
            self.collect(wb);
        }
        &self.rows
    }

    fn collect(&mut self, wb: &Workbench) {
        let c = wb.construction();
        let only = wb.only_breakpoints();
        self.rows.clear();
        for id in wb.object_ids() {
            if only && !wb.is_breakpoint(id) {
                continue;
            }
            if let Some(index) = c.protocol_index(id) {
                self.rows.push(ProtocolRow {
                    id,
                    index,
                    number: 0,
                    first: false,
                });
            }
        }
        // Objects of one element stay in the order they were made in.
        self.rows
            .sort_unstable_by_key(|row| (row.index, output_rank(c, row.id), row.id));
        let mut number = 0;
        let mut last = None;
        for row in &mut self.rows {
            row.first = last != Some(row.index);
            number += usize::from(row.first);
            row.number = number;
            last = Some(row.index);
        }
    }

    pub fn rows(&self) -> &[ProtocolRow] {
        &self.rows
    }

    /// The number of the last row (`getLastStepNumber`).
    pub fn last_number(&self) -> usize {
        self.rows.last().map_or(0, |row| row.number)
    }

    /// The number of the rows at the current step, 0 when no row is there
    /// (`getCurrentStepNumber`).
    pub fn current_number(&self, wb: &Workbench) -> usize {
        let step = wb.closest_step(wb.construction_step());
        usize::try_from(step)
            .ok()
            .and_then(|step| self.first_at(step))
            .map_or(0, |row| self.rows[row].number)
    }

    /// The first row of the element at `index`.
    pub fn first_at(&self, index: usize) -> Option<usize> {
        let row = self.rows.partition_point(|row| row.index < index);
        self.rows.get(row).filter(|r| r.index == index)?;
        Some(row)
    }
}

/// The graphics view among the views that show a navigation bar.
const GRAPHICS_VIEW: i32 = dock::GRAPHICS;

/// The views that can have a navigation bar, as the settings number them.
pub const NAVIGATION_VIEWS: [i32; 3] = [dock::GRAPHICS, dock::GRAPHICS_2, dock::SPREADSHEET];
/// The bounds and the step of the seconds between two steps while playing
/// (`ConstructionProtocolNavigationD`).
pub const PLAY_DELAYS: std::ops::RangeInclusive<f64> = 0.25..=10.0;
pub const PLAY_DELAY_STEP: f64 = 0.25;

/// The caption being edited in the table.
#[derive(Debug)]
pub struct CaptionEdit {
    pub label: String,
    pub draft: String,
    /// Give the field the keyboard focus.
    pub focus: bool,
}

/// The protocol window: its rows and what is going on in it.
#[derive(Debug, Default)]
pub struct Panel {
    pub rows: ProtocolRows,
    /// While the steps are played: when the next one is due, in the time of
    /// the window's frames.
    pub playing: Option<f64>,
    pub caption: Option<CaptionEdit>,
    /// The position of the element being dragged, and the document it was
    /// in.
    pub dragged: Option<(usize, (u64, u64, u64))>,
    /// Bring the row of the current step into view.
    pub reveal: bool,
    /// Give the table the keyboard focus.
    pub focus: bool,
    /// A menu of the window is open, so that Escape is for it.
    pub menu_open: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepMove {
    First,
    Previous,
    Next,
    Last,
    To(i32),
}

impl App {
    pub fn protocol_open(&self) -> bool {
        self.wb.protocol_settings().visible == Some(true)
    }

    /// Opens or closes the protocol window. Closing it shows the whole
    /// construction again unless a navigation bar stays.
    pub fn show_protocol(&mut self, on: bool) {
        if on == self.protocol_open() {
            return;
        }
        self.wb
            .edit_protocol_settings(|settings| settings.visible = Some(on));
        self.protocol.reveal = on;
        self.protocol.focus = on;
        self.protocol.menu_open = false;
        self.protocol.caption = None;
        self.leave_steps_without_controls();
    }

    /// Whether the drawing has a navigation bar.
    pub fn navigation_bar(&self) -> bool {
        self.navigation_bar_of(GRAPHICS_VIEW)
    }

    /// Whether the view has a navigation bar.
    pub fn navigation_bar_of(&self, view: i32) -> bool {
        self.wb
            .protocol_settings()
            .navigation
            .as_ref()
            .is_some_and(|bar| bar.views.contains(&view))
    }

    pub fn show_navigation_bar(&mut self, on: bool) {
        self.show_navigation_bar_of(GRAPHICS_VIEW, on);
    }

    pub fn show_navigation_bar_of(&mut self, view: i32, on: bool) {
        if on == self.navigation_bar_of(view) {
            return;
        }
        self.wb.edit_protocol_settings(|settings| {
            let views = &mut settings
                .navigation
                .get_or_insert_with(Default::default)
                .views;
            if on {
                views.push(view);
            } else {
                views.retain(|&other| other != view);
            }
        });
        // `App.toggleShowConstructionProtocolNavigation`
        self.wb.mark_unsaved();
        self.leave_steps_without_controls();
    }

    fn leave_steps_without_controls(&mut self) {
        let bars = NAVIGATION_VIEWS
            .iter()
            .any(|&view| self.navigation_bar_of(view));
        if !self.protocol_open() && !bars {
            self.protocol.playing = None;
            let last = self.wb.last_construction_step();
            if self.wb.construction_step() != last {
                self.go_to_step(StepMove::To(last));
            }
        }
    }

    /// Goes to a step. What is under way at the old one ends unfinished.
    pub fn go_to_step(&mut self, to: StepMove) -> bool {
        self.cancel_drag();
        self.reset_tool();
        let moved = match to {
            StepMove::First => self.wb.go_to_first_step(),
            StepMove::Previous => self.wb.go_to_previous_step(),
            StepMove::Next => self.wb.go_to_next_step(),
            StepMove::Last => self.wb.go_to_last_step(),
            StepMove::To(step) => self.wb.set_construction_step(step),
        };
        if moved {
            let wb = &self.wb;
            let c = wb.construction();
            self.property_selection
                .retain(|label| c.id(label).is_some_and(|id| wb.at_step(id)));
            self.hovered = None;
            self.input_box_edit = None;
            self.protocol.reveal = true;
        }
        moved
    }

    /// Seconds between two steps while playing.
    pub fn play_delay(&self) -> f64 {
        let bar = self.wb.protocol_settings().navigation.as_ref();
        bar.map_or(geo_import::protocol::DEFAULT_PLAY_DELAY, |bar| {
            bar.play_delay
        })
        .clamp(*PLAY_DELAYS.start(), *PLAY_DELAYS.end())
    }

    pub fn set_play_delay(&mut self, seconds: f64) {
        if !seconds.is_finite() || seconds == self.play_delay() {
            return;
        }
        self.wb.edit_protocol_settings(|settings| {
            settings
                .navigation
                .get_or_insert_with(Default::default)
                .play_delay = seconds.clamp(*PLAY_DELAYS.start(), *PLAY_DELAYS.end());
        });
    }

    /// Starts or stops playing the steps at `now`. The last step plays from
    /// the first one on.
    pub fn toggle_playing(&mut self, now: f64) {
        if self.protocol.playing.take().is_some() {
            return;
        }
        if self.wb.construction_step() == self.wb.last_construction_step() {
            self.go_to_step(StepMove::First);
        }
        self.protocol.playing = Some(now + self.play_delay());
    }

    /// Takes the step that is due and returns how long the next one is off,
    /// `None` when nothing plays.
    pub fn play_steps(&mut self, now: f64) -> Option<f64> {
        let due = self.protocol.playing?;
        if now < due {
            return Some(due - now);
        }
        let moved = self.go_to_step(StepMove::Next);
        if !moved || self.wb.construction_step() == self.wb.last_construction_step() {
            self.protocol.playing = None;
            return None;
        }
        let delay = self.play_delay();
        self.protocol.playing = Some(now + delay);
        Some(delay)
    }

    /// The state of the document a drag of a row belongs to.
    pub fn protocol_document(&self) -> (u64, u64, u64) {
        key(&self.wb)
    }
}

/// The text row of an object among the rows of the algebra list.
pub fn text_row(rows: &[Row], id: Id) -> Option<&Row> {
    let at = rows.binary_search_by_key(&id, |row| row.id).ok()?;
    rows.get(at)
}

fn key(wb: &Workbench) -> (u64, u64, u64) {
    (wb.document_generation, wb.rebuilds(), wb.version())
}

/// A regular polygon makes its first two sides before its vertices
/// (`AlgoPolygonRegularND`).
pub(crate) fn output_rank(c: &Construction, id: Id) -> u8 {
    match c.def(id) {
        Def::Polygon(PolygonDef::RegularSide { k, .. }) if k < 2 => 1,
        Def::Polygon(PolygonDef::RegularVertex { .. }) => 2,
        Def::Polygon(PolygonDef::RegularSide { .. }) => 3,
        _ => 0,
    }
}

/// `Punkt A`: the type of the object and its label.
pub fn name(c: &Construction, id: Id) -> String {
    format!("{} {}", kind_name(c, id), c.label(id))
}

fn kind_name(c: &Construction, id: Id) -> &'static str {
    match c.kind(id) {
        Kind::Point => "Punkt",
        Kind::Line => "Prosta",
        Kind::Segment => "Odcinek",
        Kind::Circle => "Okrąg",
        Kind::Number => "Liczba",
        Kind::Angle => "Kąt",
        Kind::Vector => "Wektor",
        Kind::Ray => "Półprosta",
        Kind::Boolean => "Wartość logiczna",
        Kind::Function | Kind::FunctionNVar => "Funkcja",
        Kind::Text => "Tekst",
        Kind::Polygon => "Wielokąt",
        Kind::PolyLine => "Łamana",
        Kind::List => "Lista",
        Kind::Conic => "Krzywa stożkowa",
        Kind::Arc => "Łuk",
        Kind::Sector => "Wycinek",
        Kind::Locus => "Miejsce geometryczne",
        Kind::Curve => "Krzywa",
        Kind::ImplicitCurve => "Krzywa uwikłana",
        Kind::Button => "Przycisk",
        Kind::InputBox => "Pole tekstowe",
        Kind::Image => "Obraz",
        Kind::PieChart => "Diagram kołowy",
        _ => "Obiekt",
    }
}

/// The definition of a dependent object; a free one has none.
pub fn definition<'a>(c: &Construction, row: Option<&'a Row>) -> &'a str {
    match row {
        Some(row) if !c.def(row.id).is_free() => split_head(&row.head).1,
        _ => "",
    }
}

/// The label and the rest of `A = (1, 2)` or `f(x) = x`.
fn split_head(head: &str) -> (&str, &str) {
    head.split_once([':', '='])
        .map_or((head, ""), |(label, rest)| (label, rest.trim()))
}

/// What made the object, in words (`getDescriptionHTML`: the `toString`
/// of the parent algorithm, nothing for a free object).
pub fn description(c: &Construction, row: Option<&Row>) -> String {
    let definition = definition(c, row);
    if definition.is_empty() {
        return String::new();
    }
    point_sentence(c, definition).unwrap_or_else(|| crate::tooltip::made_by(c, definition))
}

/// The sentences of the algorithms that make points (`AlgoIntersectND`,
/// `AlgoIntersectSingle`, `AlgoMidpoint`, `AlgoPointOnPath`, ...), which a
/// tooltip never shows.
pub(crate) fn point_sentence(c: &Construction, definition: &str) -> Option<String> {
    let (name, arguments) = geo_kernel::script::split_call(definition)?;
    let arg = |at: usize| arguments.get(at).map(|a| a.trim());
    let point = |at: usize| {
        arg(at)
            .and_then(|a| c.id(a))
            .is_some_and(|id| c.kind(id) == Kind::Point)
    };
    Some(match (name, arguments.len()) {
        ("Intersect", 2) => format!("Punkt przecięcia {}, {}", arg(0)?, arg(1)?),
        ("Intersect", 3) if point(2) => format!(
            "Punkt przecięcia {}, {} w pobliżu punktu {}",
            arg(0)?,
            arg(1)?,
            arg(2)?
        ),
        ("Intersect", 3) => format!("Przecięcie {}, {}", arg(0)?, arg(1)?),
        ("Midpoint", 2) => format!("Środek {}, {}", arg(0)?, arg(1)?),
        ("Midpoint" | "Center", 1) => format!("Środek {}", arg(0)?),
        ("Point", 1) if !point(0) => format!("Punkt na {}", arg(0)?),
        ("PointIn", 1) => format!("Punkt w {}", arg(0)?),
        _ => return None,
    })
}

/// The value as the algebra list shows it. A function shows its rule: the
/// symbolic one, else the one its definition gives.
pub fn value(c: &Construction, id: Id, row: Option<&Row>) -> String {
    match c.kind(id) {
        Kind::Text => format!("\"{}\"", describe::object_text(c, id)),
        Kind::Function | Kind::FunctionNVar => {
            let defined = || row.map(|row| split_head(&row.head).1.to_owned());
            let rule = c.symbolic_value(id).or_else(defined).unwrap_or_default();
            if rule.is_empty() {
                return c.label(id).to_owned();
            }
            let variables = c.function_variable(id).unwrap_or("x");
            format!("{}({variables}) = {rule}", c.label(id))
        }
        _ => format!("{} = {}", c.label(id), describe::object_text(c, id)),
    }
}

/// The caption that was set, as the properties window shows it.
pub fn caption(wb: &Workbench, id: Id) -> String {
    wb.property_value(id, crate::properties::Field::Caption)
}

/// The tool whose icon the first row of an element shows
/// (`ConstructionProtocolView.RowData`: the `getRelatedModeID` of the
/// parent algorithm, else of the object itself).
pub fn tool(c: &Construction, id: Id, row: Option<&Row>) -> Option<Tool> {
    if c.def(id).is_free() {
        return match c.kind(id) {
            // `GeoPoint`, `GeoNumeric` (an angle too), `GeoBoolean`,
            // `GeoText` and `GeoImage` name their tool themselves
            Kind::Point => Some(Tool::Point),
            Kind::Number | Kind::Angle => Some(Tool::Slider),
            Kind::Boolean => Some(Tool::Checkbox),
            Kind::Text => Some(Tool::Text),
            Kind::Image => Some(Tool::Image),
            // a stroke is made by `AlgoLocusStroke`
            Kind::PenStroke => Some(Tool::Polyline),
            _ => None,
        };
    }
    match c.def(id) {
        Def::InputBox(_) => Some(Tool::InputBox),
        Def::Button => Some(Tool::Button),
        _ => {
            let definition = definition(c, row);
            tool_of_definition(c, definition).or_else(|| match c.kind(id) {
                // `AlgoDependentText`, `AlgoDependentList`
                Kind::Text => Some(Tool::Text),
                Kind::List if definition.trim_start().starts_with('{') => Some(Tool::CreateList),
                _ => None,
            })
        }
    }
}

/// The kind of an argument of a definition: an object, a command that
/// makes one, or a number.
fn argument_kind(c: &Construction, argument: &str) -> Option<Kind> {
    let argument = argument.trim();
    if let Some(id) = c.id(argument) {
        return Some(c.kind(id));
    }
    if let Some((name, _)) = geo_kernel::script::split_call(argument) {
        return Some(match name {
            "Segment" => Kind::Segment,
            "Line" | "PerpendicularLine" | "PerpendicularBisector" => Kind::Line,
            "Circle" => Kind::Circle,
            "Point" | "Midpoint" | "Intersect" => Kind::Point,
            "Vector" => Kind::Vector,
            _ => return None,
        });
    }
    if argument.starts_with('(') {
        return Some(Kind::Point);
    }
    Some(Kind::Number)
}

/// The `getRelatedModeID` of the algorithm behind a definition.
fn tool_of_definition(c: &Construction, definition: &str) -> Option<Tool> {
    let (name, arguments) = geo_kernel::script::split_call(definition)?;
    let count = arguments.len();
    let kind = |at: usize| arguments.get(at).and_then(|a| argument_kind(c, a));
    let is = |at: usize, kinds: &[Kind]| kind(at).is_some_and(|k| kinds.contains(&k));
    let path = [
        Kind::Line,
        Kind::Segment,
        Kind::Ray,
        Kind::Circle,
        Kind::Conic,
        Kind::Arc,
        Kind::Function,
        Kind::Polygon,
        Kind::PolyLine,
        Kind::Locus,
        Kind::Curve,
        Kind::Sector,
    ];
    Some(match name {
        // `AlgoPointVectorND`, `AlgoPointOnPath`, `AlgoPointInRegion`
        "Point" if count == 2 && is(1, &[Kind::Vector]) => Tool::VectorFromPoint,
        "Point" if is(0, &path) => Tool::Point,
        "PointIn" => Tool::PointOnObject,
        "Intersect" => Tool::Intersect,
        "Midpoint" | "Center" => Tool::Midpoint,
        // `AlgoJoinPoints`, `AlgoLinePointLine`
        "Line" if count == 2 && is(1, &[Kind::Point]) => Tool::Line,
        "Line" if count == 2 && is(1, &[Kind::Line, Kind::Segment, Kind::Ray]) => Tool::Parallel,
        "Segment" if count == 2 && is(1, &[Kind::Point]) => Tool::Segment,
        "Ray" => Tool::Ray,
        // `AlgoVector`, `AlgoVectorPoint`
        "Vector" if count == 2 => Tool::Vector,
        "Vector" if count == 1 && is(0, &[Kind::Point]) => Tool::VectorFromPoint,
        "PerpendicularLine" | "OrthogonalLine" => Tool::Perpendicular,
        "PerpendicularBisector" | "LineBisector" => Tool::Bisector,
        "AngleBisector" | "AngularBisector" => Tool::AngleBisector,
        "Tangent" => Tool::Tangents,
        "Polar" | "Diameter" => Tool::Polar,
        "FitLine" | "FitLineY" => Tool::FitLine,
        "Circle" if count == 3 => Tool::Circle3,
        // `AlgoCircleTwoPoints`; `AlgoCirclePointRadius` with a number or
        // with a segment (the compasses)
        "Circle" if count == 2 && is(1, &[Kind::Point]) => Tool::Circle,
        "Circle" if count == 2 && is(1, &[Kind::Segment]) => Tool::Compasses,
        "Circle" if count == 2 && is(1, &[Kind::Number, Kind::Angle]) => Tool::CircleRadius,
        "Semicircle" => Tool::Semicircle,
        "CircularArc" => Tool::CircularArc,
        "CircumcircularArc" => Tool::CircumcircularArc,
        "CircularSector" => Tool::CircularSector,
        "CircumcircularSector" => Tool::CircumcircularSector,
        "Ellipse" => Tool::Ellipse,
        "Hyperbola" => Tool::Hyperbola,
        "Parabola" => Tool::Parabola,
        "Conic" if count == 5 => Tool::Conic5,
        // `AlgoPolygonRegularND`
        "Polygon" if count == 3 && is(2, &[Kind::Number]) => Tool::RegularPolygon,
        "RegularPolygon" => Tool::RegularPolygon,
        "Polygon" => Tool::Polygon,
        "Polyline" | "PolyLine" | "PenStroke" => Tool::Polyline,
        "Angle" => Tool::Angle,
        "Distance" => Tool::Distance,
        "Area" => Tool::Area,
        "Slope" => Tool::Slope,
        "Rotate" => Tool::Rotate,
        "Translate" => Tool::Translate,
        "Dilate" => Tool::Dilate,
        // `AlgoMirror`
        "Reflect" | "Mirror" if is(1, &[Kind::Line, Kind::Segment, Kind::Ray]) => Tool::ReflectLine,
        "Reflect" | "Mirror" if is(1, &[Kind::Point]) => Tool::ReflectPoint,
        "Reflect" | "Mirror" if is(1, &[Kind::Circle, Kind::Conic]) => Tool::ReflectCircle,
        "Locus" => Tool::Locus,
        "Text" => Tool::Text,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    /// The recording of the reference made by `harness.sh protocol`.
    fn recording() -> Json {
        serde_json::from_str(include_str!("../tests/fixtures/protocol.json")).unwrap()
    }

    fn id(wb: &Workbench, action: &Json) -> Id {
        let label = action["label"].as_str().unwrap();
        wb.construction().id(label).unwrap()
    }

    fn act(wb: &mut Workbench, rows: &mut ProtocolRows, action: &Json) -> bool {
        match action["do"].as_str().unwrap() {
            "exec" => return wb.run_line(action["line"].as_str().unwrap()).is_ok(),
            "first" => drop(wb.go_to_first_step()),
            "next" => drop(wb.go_to_next_step()),
            "previous" => drop(wb.go_to_previous_step()),
            "last" => drop(wb.go_to_last_step()),
            "step" => drop(wb.set_construction_step(action["to"].as_i64().unwrap() as i32)),
            "row" => {
                let row = usize::try_from(action["to"].as_i64().unwrap()).ok();
                let step = row.map_or(-1, |row| rows.refresh(wb)[row].index as i32);
                wb.set_construction_step(step);
            }
            "breakpoint" => wb.toggle_breakpoint(id(wb, action)),
            "only_breakpoints" => wb.set_only_breakpoints(action["on"].as_bool().unwrap()),
            "move" => {
                let from = wb.construction().protocol_index(id(wb, action)).unwrap();
                return wb.move_protocol_element(from, action["to"].as_u64().unwrap() as usize);
            }
            "delete" => return wb.delete(id(wb, action)),
            "open" => {
                let xml = action["xml"].as_str().unwrap();
                wb.load_bytes(xml.as_bytes(), "saved.xml").unwrap();
            }
            "undo" => return wb.undo(),
            "redo" => return wb.redo(),
            other => panic!("{other}"),
        }
        true
    }

    /// One line per row: number, label, position, allowed positions.
    fn seen(wb: &Workbench, rows: &mut ProtocolRows) -> String {
        rows.refresh(wb);
        let c = wb.construction();
        let mut out = format!(
            "{}/{} [{}/{}]",
            wb.construction_step(),
            wb.last_construction_step(),
            rows.current_number(wb),
            rows.last_number()
        );
        for row in rows.rows() {
            let label = c.label(row.id);
            out += &format!(" {}:{label}@{}", row.number, row.index);
            if row.first {
                let (min, max) = wb.protocol_range(row.index).unwrap();
                out += &format!("({min}-{})", max.max(row.index));
            }
            if wb.is_breakpoint(row.id) {
                out += "!";
            }
        }
        out
    }

    fn expected(after: &Json) -> String {
        let mut out = format!(
            "{}/{} [{}/{}]",
            after["step"], after["last"], after["current"], after["count"]
        );
        let mut last = Json::Null;
        for row in after["rows"].as_array().unwrap() {
            let label = row["label"].as_str().unwrap();
            out += &format!(" {}:{label}@{}", row["number"], row["index"]);
            if row["index"] != last {
                out += &format!("({}-{})", row["min"], row["max"]);
            }
            if row["breakpoint"] == true {
                out += "!";
            }
            last = row["index"].clone();
        }
        out
    }

    /// Where a case goes another way from some action on, and why.
    const DIFFERENT: [(&str, usize); 3] = [
        // A command of another kind is no new definition of the object here.
        ("redefine-childless", 6),
        ("redefine-parent", 6),
        ("redefine-later-input", 6),
    ];

    /// A construction with everything of the protocol that a file holds.
    fn saved_workbench() -> Workbench {
        use geo_import::protocol::{NavigationBar, ProtocolOptions};
        let mut wb = Workbench::from_script(
            "A = (0, 0)\nB = (4, 0)\nC = (0, 3)\ns = Segment(A, B)\nM = Midpoint(A, C)\n",
        )
        .unwrap();
        wb.set_construction_step(1);
        wb.run_line("D = (1, 1)").unwrap();
        wb.leave_construction_steps();
        assert!(wb.move_protocol_element(4, 2));
        for label in ["B", "s", "M"] {
            let id = wb.construction().id(label).unwrap();
            wb.toggle_breakpoint(id);
        }
        wb.edit_protocol_settings(|settings| {
            settings.visible = Some(true);
            settings.columns = Some([true, true, true, false, true, true, false, true]);
            settings.options = Some(ProtocolOptions {
                use_colors: true,
                only_breakpoints: true,
                ..Default::default()
            });
            settings.navigation = Some(NavigationBar {
                views: vec![1],
                play_delay: 0.75,
                ..Default::default()
            });
        });
        wb.set_construction_step(2);
        wb
    }

    fn saved_xml(wb: &Workbench) -> String {
        geo_import::archive::extract_xml(&wb.export_ggb(None).unwrap())
            .unwrap()
            .into()
    }

    /// The reference read a file this test writes; what it found in there
    /// is in the recording (`saved`).
    #[test]
    fn a_saved_file_is_the_one_the_reference_read() {
        let recorded = include_str!("../../../tools/ggb-harness/cases/protocol/saved.xml");
        let xml = saved_xml(&saved_workbench());
        let tags = |xml: &str| -> Vec<String> {
            let kept = [
                "<consProt",
                "<breakpoint",
                "<element ",
                "<command ",
                "<view id=\"32\"",
            ];
            xml.split_inclusive('>')
                .map(str::trim)
                .filter(|tag| kept.iter().any(|kept| tag.starts_with(kept)))
                .map(str::to_owned)
                .collect()
        };
        assert_eq!(tags(&xml), tags(recorded));
    }

    #[test]
    fn the_rows_and_steps_follow_the_recording() {
        let mut differences = Vec::new();
        for case in recording().as_array().unwrap() {
            let mut wb = Workbench::default();
            let mut rows = ProtocolRows::default();
            let different = DIFFERENT.iter().find(|(id, _)| case["id"] == *id);
            for (i, step) in case["steps"].as_array().unwrap().iter().enumerate() {
                let action = &step["action"];
                act(&mut wb, &mut rows, action);
                if action["do"] == "open" {
                    let columns: Vec<Json> =
                        wb.protocol_columns().into_iter().map(Json::from).collect();
                    assert_eq!(step["result"]["columns"], Json::from(columns));
                    assert_eq!(step["result"]["only_breakpoints"], wb.only_breakpoints());
                }
                let (seen, expected) = (seen(&wb, &mut rows), expected(&step["after"]));
                if different.is_some_and(|&(_, at)| at == i) {
                    assert_ne!(seen, expected, "{} {action} agrees now", case["id"]);
                    break;
                }
                if seen != expected {
                    differences.push(format!(
                        "{} {i} {action}\n   expected {expected}\n   seen     {seen}",
                        case["id"]
                    ));
                }
            }
        }
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }
    #[test]
    fn the_description_is_the_sentence_of_the_algorithm() {
        let mut wb = Workbench::from_script(
            "A = (1, 2)\nB = (3, 4)\ng = Line(A, B)\nh = Segment(A, B)\nk = Circle(A, B)\n\
             M = Midpoint(A, B)\nS = Intersect(g, k, 1)\nP = Point(k)\n",
        )
        .unwrap();
        wb.refresh_rows();
        let c = wb.construction();
        let said = |label: &str| {
            let id = c.id(label).unwrap_or_else(|| panic!("{label}"));
            description(c, text_row(wb.current_rows(), id))
        };
        assert_eq!(said("A"), "");
        assert_eq!(said("g"), "Prosta A, B");
        assert_eq!(said("h"), "Odcinek A, B");
        assert_eq!(said("M"), "Środek A, B");
        assert_eq!(said("S"), "Przecięcie g, k");
        assert_eq!(said("P"), "Punkt na k");
    }

    #[test]
    fn the_icon_is_the_tool_of_the_algorithm() {
        // `getRelatedModeID` of the parent algorithm, else of the object
        let mut wb = Workbench::from_script(
            "A = (1, 2)\nB = (3, 4)\nn = 3\ng = Line(A, B)\nh = Line(A, g)\ns = Segment(A, B)\n\
             c = Circle(A, 2)\nd = Circle(A, s)\ne = Circle(A, B)\nP = Point(g)\n\
             r = Reflect(B, g)\nR = Reflect(B, A)\nq = Polygon(A, B, 4)\nv = Vector(A)\n\
             w = Root(x^2 - 1, 0, 3)\nm = Length(s)\nL = {A, B}\n",
        )
        .unwrap();
        wb.refresh_rows();
        let c = wb.construction();
        let icon = |label: &str| {
            let id = c.id(label).unwrap_or_else(|| panic!("{label}"));
            tool(c, id, text_row(wb.current_rows(), id))
        };
        assert_eq!(icon("A"), Some(Tool::Point));
        assert_eq!(icon("n"), Some(Tool::Slider));
        assert_eq!(icon("g"), Some(Tool::Line));
        assert_eq!(icon("h"), Some(Tool::Parallel));
        assert_eq!(icon("s"), Some(Tool::Segment));
        assert_eq!(icon("c"), Some(Tool::CircleRadius));
        assert_eq!(icon("d"), Some(Tool::Compasses));
        assert_eq!(icon("e"), Some(Tool::Circle));
        assert_eq!(icon("P"), Some(Tool::Point));
        assert_eq!(icon("r"), Some(Tool::ReflectLine));
        assert_eq!(icon("R"), Some(Tool::ReflectPoint));
        assert_eq!(icon("q"), Some(Tool::RegularPolygon));
        assert_eq!(icon("v"), Some(Tool::VectorFromPoint));
        // `AlgoRoot` and `AlgoLengthSegment` name no tool
        assert_eq!(icon("w"), None);
        assert_eq!(icon("m"), None);
        assert_eq!(icon("L"), Some(Tool::CreateList));
    }

    #[test]
    fn a_function_shows_its_rule() {
        let mut wb = Workbench::from_script(
            "f(x) = x^2\nk(y) = y > 2\nh(x,y) = x + 2y\ne = Derivative(f)\nA = (1, 2)\n",
        )
        .unwrap();
        wb.refresh_rows();
        let c = wb.construction();
        let seen: Vec<String> = wb
            .object_ids()
            .map(|id| value(c, id, text_row(wb.current_rows(), id)))
            .collect();
        assert_eq!(
            seen,
            [
                "f(x) = x^2",
                "k(y) = y > 2",
                "h(x, y) = x + 2y",
                "e(x) = Derivative(f)",
                "A = (1, 2)"
            ]
        );
    }

    #[test]
    fn a_rename_keeps_the_breakpoint_the_order_and_the_step() {
        let mut wb = Workbench::from_script("A = (0, 0)\nB = (4, 0)\nC = (0, 3)\n").unwrap();
        assert!(wb.move_protocol_element(2, 0));
        wb.toggle_breakpoint(wb.construction().id("C").unwrap());
        wb.set_construction_step(0);
        wb.rename("C", "D").unwrap();
        assert_eq!(wb.construction_step(), 0);
        let c = wb.construction();
        let labels: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["D", "A", "B"]);
        assert!(wb.is_breakpoint(c.id("D").unwrap()));
        let mut again = Workbench::default();
        again.load_script(&wb.snapshot_text()).unwrap();
        let c = again.construction();
        let labels: Vec<&str> = c.protocol_elements().map(|id| c.label(id)).collect();
        assert_eq!(labels, ["D", "A", "B"]);
        assert!(again.is_breakpoint(c.id("D").unwrap()));
    }
}
