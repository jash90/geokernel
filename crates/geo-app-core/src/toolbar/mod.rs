//! The toolbar: the menus its definition asks for, as far as the program has
//! their tools.

pub mod customize;
pub mod definition;

use crate::app::App;
use crate::dock;
use crate::spreadsheet::{AutoFunction, CreateKind};
use crate::tools::Tool;
use definition::FIRST_CUSTOM;
use geo_import::toolbar::Toolbars;
use geo_kernel::kernel::tools::Tools;

/// The most menus that are drawn, and the most entries of one.
const MAX_MENUS: usize = 64;
const MAX_ENTRIES: usize = 256;

/// What a button of the toolbar does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Tool(Tool),
    /// Makes an object of the selected cells.
    Create(CreateKind),
    /// Puts a function of the selected cells into a cell.
    Function(AutoFunction),
    /// Analyses the selected cells (`MODE_SPREADSHEET_ONEVARSTATS` and the
    /// two after it).
    Analysis(AnalysisMode),
}

/// The analysis modes of the spreadsheet's toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisMode {
    OneVariable,
    TwoVariable,
    MultipleVariable,
}

/// A menu of the toolbar, with at least one item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// The items in their order; `None` is a separator.
    pub entries: Vec<Option<Item>>,
    /// The item the button shows.
    pub shown: Item,
}

impl Group {
    fn new(entries: Vec<Option<Item>>) -> Option<Self> {
        let shown = *entries.iter().flatten().next()?;
        Some(Self { entries, shown })
    }

    pub fn items(&self) -> impl Iterator<Item = Item> + '_ {
        self.entries.iter().flatten().copied()
    }

    pub fn contains(&self, item: Item) -> bool {
        self.entries.contains(&Some(item))
    }
}

/// The toolbar the window draws.
pub struct Toolbar {
    pub groups: Vec<Group>,
    /// What the groups were made of.
    definition: Option<String>,
    tools: Tools,
}

impl Default for Toolbar {
    fn default() -> Self {
        Self {
            groups: program_groups(&Tools::default()),
            definition: None,
            tools: Tools::default(),
        }
    }
}

impl Toolbar {
    /// The group with the tool.
    pub fn group_of(&self, tool: Tool) -> Option<usize> {
        self.groups
            .iter()
            .position(|group| group.contains(Item::Tool(tool)))
    }

    /// The tool becomes the one its group shows.
    pub fn pick(&mut self, item: Item) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.contains(item)) {
            group.shown = item;
        }
    }
}

/// The groups of the reference's default definition, without the custom
/// tools (`getAllToolsNoMacros`).
fn own_groups() -> impl Iterator<Item = Group> {
    let menus = definition::menus(definition::GENERAL).unwrap_or_default();
    let tools = Tools::default();
    menus
        .into_iter()
        .filter_map(move |menu| menu_group(&menu, &tools))
}

/// The groups of a document without a definition: the default ones and one
/// of the custom tools that are to be shown (`getAllTools`).
fn program_groups(tools: &Tools) -> Vec<Group> {
    let customs = tools
        .iter()
        .filter(|tool| tool.show_in_toolbar)
        .map(|tool| Some(Item::Tool(Tool::Custom(tool.uid))));
    own_groups().chain(Group::new(customs.collect())).collect()
}

/// The group of a menu, without the modes the program does not have.
fn menu_group(menu: &[i32], tools: &Tools) -> Option<Group> {
    let mut entries: Vec<Option<Item>> = Vec::new();
    for &mode in menu.iter().take(MAX_ENTRIES) {
        match item(mode, tools) {
            Some(item) => entries.push(Some(item)),
            // `ModeToggleMenuD.addSeparator` for every separator, also
            // next to another one or at an end
            None if mode == definition::SEPARATOR => entries.push(None),
            None => {}
        }
    }
    Group::new(entries)
}

/// The groups of a definition. The default one is drawn as the program's own
/// groups; menus of custom tools may follow it.
fn groups(definition: &str, tools: &Tools) -> Vec<Group> {
    let Some(menus) = definition::menus(definition) else {
        // `ToolbarD.buildGui` takes the default definition then
        return program_groups(tools);
    };
    let own = |menu: &Vec<i32>| menu.iter().all(|&mode| mode < FIRST_CUSTOM);
    let known = menus.iter().take_while(|menu| own(menu)).count();
    let is_default = menus[known..]
        .iter()
        .all(|menu| menu.iter().all(|&mode| mode >= FIRST_CUSTOM))
        && definition::is_default(&text(&menus[..known]));
    if is_default && known == menus.len() {
        return program_groups(tools);
    }
    let (mut groups, rest): (Vec<Group>, _) = match is_default {
        true => (own_groups().collect(), &menus[known..]),
        false => (Vec::new(), &menus[..]),
    };
    let more = rest
        .iter()
        .take(MAX_MENUS)
        .filter_map(|menu| menu_group(menu, tools));
    groups.extend(more);
    groups
}

/// The definition of menus.
fn text(menus: &[Vec<i32>]) -> String {
    let menus: Vec<String> = menus
        .iter()
        .map(|menu| {
            let modes: Vec<String> = menu
                .iter()
                .map(|&mode| match mode {
                    definition::SEPARATOR => ",".to_owned(),
                    mode => mode.to_string(),
                })
                .collect();
            modes.join(" ")
        })
        .collect();
    menus.join(" | ")
}

/// What a mode of a definition is here.
pub fn item(mode: i32, tools: &Tools) -> Option<Item> {
    if let Ok(at) = usize::try_from(mode.checked_sub(FIRST_CUSTOM)?) {
        return tools.get(at).map(|t| Item::Tool(Tool::Custom(t.uid)));
    }
    let create = [
        (2001, CreateKind::List),
        (2002, CreateKind::Matrix),
        (2003, CreateKind::ListOfPoints),
        (2004, CreateKind::TableText),
        (2005, CreateKind::PolyLine),
    ];
    let functions = [
        (2040, AutoFunction::Sum),
        (2041, AutoFunction::Mean),
        (2042, AutoFunction::Count),
        (2043, AutoFunction::Min),
        (2044, AutoFunction::Max),
    ];
    TOOLS
        .iter()
        .find(|(number, _)| *number == mode)
        .map(|&(_, tool)| Item::Tool(tool))
        .or_else(|| {
            let kind = create.iter().find(|(number, _)| *number == mode)?.1;
            Some(Item::Create(kind))
        })
        .or_else(|| {
            let function = functions.iter().find(|(number, _)| *number == mode)?.1;
            Some(Item::Function(function))
        })
        .or(match mode {
            2020 => Some(Item::Analysis(AnalysisMode::OneVariable)),
            2021 => Some(Item::Analysis(AnalysisMode::TwoVariable)),
            2022 => Some(Item::Analysis(AnalysisMode::MultipleVariable)),
            _ => None,
        })
}

/// The modes of the tools (`EuclidianConstants`).
pub const TOOLS: &[(i32, Tool)] = &[
    (0, Tool::Move),
    (1, Tool::Point),
    (2, Tool::Line),
    (3, Tool::Parallel),
    (4, Tool::Perpendicular),
    (5, Tool::Intersect),
    (6, Tool::Delete),
    (7, Tool::Vector),
    (8, Tool::Bisector),
    (9, Tool::AngleBisector),
    (10, Tool::Circle),
    (11, Tool::Circle3),
    (12, Tool::Conic5),
    (13, Tool::Tangents),
    (14, Tool::Relation),
    (15, Tool::Segment),
    (16, Tool::Polygon),
    (17, Tool::Text),
    (18, Tool::Ray),
    (19, Tool::Midpoint),
    (20, Tool::CircularArc),
    (21, Tool::CircularSector),
    (22, Tool::CircumcircularArc),
    (23, Tool::CircumcircularSector),
    (24, Tool::Semicircle),
    (25, Tool::Slider),
    (26, Tool::Image),
    (27, Tool::ShowHide),
    (28, Tool::ShowHideLabel),
    (29, Tool::ReflectPoint),
    (30, Tool::ReflectLine),
    (31, Tool::Translate),
    (32, Tool::Rotate),
    (33, Tool::Dilate),
    (34, Tool::CircleRadius),
    (35, Tool::CopyVisualStyle),
    (36, Tool::Angle),
    (37, Tool::VectorFromPoint),
    (38, Tool::Distance),
    (39, Tool::MoveRotate),
    (40, Tool::MoveView),
    (41, Tool::ZoomIn),
    (42, Tool::ZoomOut),
    (44, Tool::Polar),
    (45, Tool::SegmentFixed),
    (46, Tool::AngleFixed),
    (47, Tool::Locus),
    (49, Tool::Area),
    (50, Tool::Slope),
    (51, Tool::RegularPolygon),
    (52, Tool::Checkbox),
    (53, Tool::Compasses),
    (54, Tool::ReflectCircle),
    (55, Tool::Ellipse),
    (56, Tool::Hyperbola),
    (57, Tool::Parabola),
    (58, Tool::FitLine),
    (60, Tool::Button),
    (61, Tool::InputBox),
    (62, Tool::PenStroke),
    (64, Tool::RigidPolygon),
    (65, Tool::Polyline),
    (67, Tool::AttachDetach),
    (68, Tool::FunctionInspector),
    (70, Tool::VectorPolygon),
    (71, Tool::CreateList),
    (72, Tool::ComplexNumber),
    (73, Tool::FreehandShape),
    (74, Tool::FreehandFunction),
    (75, Tool::Extremum),
    (76, Tool::Roots),
    (501, Tool::PointOnObject),
];

/// The panel whose toolbar is shown: one that has a toolbar of its own and
/// the focus (`ToolbarContainer.setActiveToolbar`).
fn active_panel(app: &App) -> Option<i32> {
    if app.show_spreadsheet && app.spreadsheet_focus {
        Some(dock::SPREADSHEET)
    } else if app.show_cas && app.focused_panel() == dock::CAS {
        Some(dock::CAS)
    } else {
        None
    }
}

/// The definition the toolbar is drawn of: the panel's own one, else its
/// default one, else that of the window (`ToolbarContainer.setActiveToolbar`).
fn definition(toolbars: &Toolbars, panel: Option<i32>) -> Option<&str> {
    let own = panel.and_then(|panel| {
        let default = definition::default_of(panel)?;
        Some(toolbars.panel(panel).unwrap_or(default))
    });
    own.or_else(|| toolbars.general())
}

impl App {
    /// Chooses an analysis mode: the selected cells are analysed, the tool
    /// returns to Move and the selection is kept
    /// (`GuiManager.setMode` with `showDataSourceDialog`).
    pub fn choose_analysis_mode(&mut self, mode: AnalysisMode) {
        match mode {
            AnalysisMode::OneVariable => self.launch_spreadsheet_analysis(),
            AnalysisMode::TwoVariable => self.launch_paired_spreadsheet_analysis(),
            AnalysisMode::MultipleVariable => self.launch_multiple_spreadsheet_analysis(),
        }
        self.select_tool(Tool::Move);
    }

    /// Brings the toolbar up to what the document asks for.
    pub fn update_toolbar(&mut self) {
        let wanted = definition(self.wb.toolbars(), active_panel(self));
        let tools = self.wb.custom_tools();
        if wanted == self.toolbar.definition.as_deref()
            && std::sync::Arc::ptr_eq(tools, &self.toolbar.tools)
        {
            return;
        }
        let mut groups = match wanted {
            Some(definition) => groups(definition, tools),
            None => program_groups(tools),
        };
        let old: Vec<Item> = self
            .toolbar
            .groups
            .iter()
            .map(|group| group.shown)
            .collect();
        for group in &mut groups {
            if let Some(&shown) = old.iter().find(|&&item| group.contains(item)) {
                group.shown = shown;
            }
        }
        self.toolbar = Toolbar {
            groups,
            definition: wanted.map(str::to_owned),
            tools: tools.clone(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn shown(definition: &str) -> Vec<Vec<Option<Item>>> {
        let groups = groups(definition, &Tools::default());
        groups.into_iter().map(|group| group.entries).collect()
    }

    fn tool(tool: Tool) -> Option<Item> {
        Some(Item::Tool(tool))
    }

    #[test]
    fn every_tool_has_one_mode() {
        let mut modes: Vec<i32> = TOOLS.iter().map(|&(mode, _)| mode).collect();
        modes.sort_unstable();
        modes.dedup();
        assert_eq!(modes.len(), TOOLS.len());
        for tool in Tool::all() {
            let of = TOOLS.iter().filter(|(_, known)| *known == tool);
            assert_eq!(of.count(), 1, "{tool:?}");
        }
    }

    #[test]
    fn a_definition_is_drawn_without_what_is_missing_and_with_every_separator() {
        assert_eq!(
            shown("0 | 2 , 15 , 9999 , 18 | 4711 || 1 , | , , 5"),
            [
                vec![tool(Tool::Move)],
                vec![
                    tool(Tool::Line),
                    None,
                    tool(Tool::Segment),
                    None,
                    None,
                    tool(Tool::Ray)
                ],
                vec![tool(Tool::Point), None],
                vec![None, None, tool(Tool::Intersect)],
            ]
        );
        assert!(shown("").is_empty());
        assert!(shown("tools").is_empty());
        let program: Vec<_> = program_groups(&Tools::default())
            .into_iter()
            .map(|group| group.entries)
            .collect();
        assert_eq!(shown("0 | 99999999999"), program);
        assert_eq!(shown(definition::GENERAL), program);
        assert!(shown(definition::CAS).len() < 4);
        assert_eq!(shown(definition::SPREADSHEET).len(), 4);
        // the reference's menus and separators (`getAllToolsNoMacros`)
        let points = &program[1];
        assert_eq!(
            points,
            &[
                tool(Tool::Point),
                tool(Tool::PointOnObject),
                tool(Tool::AttachDetach),
                None,
                tool(Tool::Intersect),
                tool(Tool::Midpoint),
                None,
                tool(Tool::ComplexNumber),
                tool(Tool::Extremum),
                tool(Tool::Roots),
            ]
        );
        assert_eq!(
            program[0],
            [
                tool(Tool::Move),
                tool(Tool::MoveRotate),
                tool(Tool::FreehandShape),
                tool(Tool::PenStroke)
            ]
        );
        assert_eq!(program.len(), 11);
        assert!(program
            .iter()
            .flatten()
            .all(|item| *item != tool(Tool::FreehandFunction)));
    }

    #[test]
    fn long_definitions_are_bounded() {
        let long = "1 | ".repeat(definition::MAX_MODES);
        assert_eq!(shown(&long).len(), MAX_MENUS);
        let long = "1 , ".repeat(definition::MAX_MODES / 2);
        assert_eq!(shown(&long).len(), 1);
        assert_eq!(shown(&long)[0].len(), MAX_ENTRIES);
        assert_eq!(
            definition::menus(&"1 ".repeat(definition::MAX_MODES + 1)),
            None
        );
        let bars = "|".repeat(1 << 16);
        assert_eq!(definition::menus(&bars), Some(Vec::new()));
        assert!(!definition::is_default(&bars));
    }

    fn app(lines: &[&str]) -> App {
        let mut app = App::new(crate::workbench::Workbench::default(), None);
        for line in lines {
            app.wb.run_line(line).unwrap();
        }
        app.update_toolbar();
        app
    }

    fn set_general(app: &mut App, definition: &str) {
        let mut toolbars = app.wb.toolbars().clone();
        toolbars.set_general(Some(definition));
        app.wb.set_toolbars(toolbars);
        app.update_toolbar();
    }

    #[test]
    fn the_spreadsheet_has_its_own_definition() {
        let mut app = app(&[]);
        let program = app.toolbar.groups.clone();
        let mut toolbars = Toolbars::default();
        toolbars.set_panel(dock::SPREADSHEET, Some("0 || 2001 , 2040 || 2020"));
        app.wb.set_toolbars(toolbars);
        app.update_toolbar();
        assert_eq!(app.toolbar.groups, program);
        (app.show_spreadsheet, app.spreadsheet_focus) = (true, true);
        app.update_toolbar();
        assert_eq!(app.toolbar.groups.len(), 3);
        assert_eq!(
            app.toolbar.groups[1].entries,
            [
                Some(Item::Create(CreateKind::List)),
                None,
                Some(Item::Function(AutoFunction::Sum))
            ]
        );
        assert_eq!(
            app.toolbar.groups[2].entries,
            [Some(Item::Analysis(AnalysisMode::OneVariable))]
        );
        app.spreadsheet_focus = false;
        app.update_toolbar();
        assert_eq!(app.toolbar.groups, program);
        // the default one is drawn too
        app.spreadsheet_focus = true;
        app.wb.set_toolbars(Toolbars::default());
        app.update_toolbar();
        assert_eq!(app.toolbar.groups.len(), 4);
        assert_eq!(
            app.toolbar.groups[1].entries,
            [
                Some(Item::Analysis(AnalysisMode::OneVariable)),
                None,
                Some(Item::Analysis(AnalysisMode::TwoVariable)),
                None,
                Some(Item::Analysis(AnalysisMode::MultipleVariable)),
                None,
            ]
        );
    }

    #[test]
    fn an_analysis_mode_analyses_the_cells_and_returns_to_move() {
        let mut app = app(&["A1 = 2", "A2 = 3", "B1 = 5", "B2 = 7"]);
        let cell = |column, row| geo_kernel::spreadsheet::Address { column, row };
        app.select_tool(Tool::Line);
        app.select_spreadsheet_range(crate::spreadsheet::Selection::cells(cell(1, 1), cell(1, 2)));
        app.choose_analysis_mode(AnalysisMode::OneVariable);
        assert_eq!(app.tool.tool(), Tool::Move);
        let analysis = app.spreadsheet_analysis.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(analysis.summary().unwrap().values, [2.0, 3.0]);
        assert_eq!(
            app.spreadsheet_selection().map(|s| s.bounds()),
            Some((cell(1, 1), cell(1, 2)))
        );
        app.select_spreadsheet_range(crate::spreadsheet::Selection::cells(cell(1, 1), cell(2, 2)));
        app.choose_analysis_mode(AnalysisMode::TwoVariable);
        assert!(matches!(app.spreadsheet_analysis, Ok(Some(_))));
        app.choose_analysis_mode(AnalysisMode::MultipleVariable);
        assert!(matches!(app.spreadsheet_analysis, Ok(Some(_))));
    }

    #[test]
    fn a_group_keeps_the_tool_that_was_picked() {
        let mut app = app(&[]);
        app.select_tool(Tool::Ray);
        set_general(&mut app, "0 | 2 15 18 | 1");
        assert_eq!(app.toolbar.groups[1].shown, Item::Tool(Tool::Ray));
        app.select_tool(Tool::Segment);
        assert_eq!(app.toolbar.groups[1].shown, Item::Tool(Tool::Segment));
        // a tool the toolbar does not have can still be selected
        app.select_tool(Tool::Circle);
        assert_eq!(app.tool.tool(), Tool::Circle);
        assert_eq!(app.toolbar.group_of(Tool::Circle), None);
    }

    #[test]
    fn custom_tools_follow_the_definition() {
        let mut app = app(&["A = (0, 0)", "B = (1, 1)", "M = Midpoint(A, B)"]);
        let made = |app: &mut App, name: &str| {
            let mut draft = crate::tool_dialog::Creation::new(app).unwrap();
            draft.add_output("M");
            draft.propose_inputs();
            draft.texts.name = name.into();
            draft.name_changed();
            assert_eq!(draft.finish(app), crate::tool_dialog::Made::Done);
            app.update_toolbar();
        };
        made(&mut app, "First");
        assert_eq!(app.toolbar.groups.len(), own_groups().count() + 1);
        assert_eq!(app.wb.toolbars().general(), None);
        set_general(&mut app, "0 | 1");
        assert_eq!(app.toolbar.groups.len(), 2);
        made(&mut app, "Second");
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1 | 100002"));
        made(&mut app, "Third");
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1 | 100003 100002"));
        assert_eq!(app.toolbar.groups.len(), 3);
        let uids: Vec<u32> = app.wb.custom_tools().iter().map(|tool| tool.uid).collect();
        assert_eq!(
            app.toolbar.groups[2].entries,
            [tool(Tool::Custom(uids[2])), tool(Tool::Custom(uids[1])),]
        );
        let command = app.wb.custom_tools()[1].command.clone();
        let change = |tool: &mut geo_kernel::kernel::tools::Tool| tool.show_in_toolbar ^= true;
        app.wb.edit_custom_tool(&command, change).unwrap();
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1 | 100003 "));
        // no panel has the number of the window
        app.wb.edit_custom_tool(&command, change).unwrap();
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1 | 100003"));
        let command = app.wb.custom_tools()[2].command.clone();
        assert!(app.wb.delete_custom_tools(&[command]).is_empty());
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1 |"));
        app.update_toolbar();
        assert_eq!(app.toolbar.groups.len(), 2);
        assert!(Arc::ptr_eq(app.wb.custom_tools(), &app.toolbar.tools));
    }

    #[test]
    fn definitions_are_saved_and_start_new_documents() {
        let mut app = app(&["A = (1, 1)"]);
        let plain = app.wb.export_ggb(None).unwrap();
        let mut toolbars = Toolbars::default();
        toolbars.set_general(Some("0 | 1 , 9999 <&> | 100001"));
        toolbars.set_panel(dock::SPREADSHEET, Some("0 || 2001"));
        toolbars.set_panel(70, Some("0"));
        app.wb.set_toolbars(toolbars.clone());
        let saved = app.wb.export_ggb(None).unwrap();
        let mut wb = crate::workbench::Workbench::default();
        wb.load_bytes(&saved, "a.ggb").unwrap();
        assert_eq!(wb.toolbars(), &toolbars);
        // a file without definitions has none
        wb.load_bytes(&plain, "a.ggb").unwrap();
        assert!(wb.toolbars().is_empty());
        wb.set_toolbars(toolbars.clone());
        // preferences
        let directory =
            std::env::temp_dir().join(format!("geokernel-toolbars-{}", std::process::id()));
        let store = crate::preferences::Store::new(&directory);
        store.save(&wb.preferences()).unwrap();
        let mut other = crate::workbench::Workbench::default();
        other.set_preferences(store.load());
        std::fs::remove_dir_all(directory).unwrap();
        other.take_preferred_options();
        assert_eq!(other.toolbars(), &toolbars);
        other.load_bytes(&plain, "a.ggb").unwrap();
        assert!(other.toolbars().is_empty());
        other.load_script("A = (1, 1)").unwrap();
        assert_eq!(other.toolbars(), &toolbars);
        // a perspective of the program has the default ones
        other.set_perspective("AG").unwrap();
        assert_eq!(other.toolbars().general(), None);
        other.set_toolbars(toolbars);
        other.restore_options_to_factory();
        assert!(other.toolbars().is_empty());
    }
}
