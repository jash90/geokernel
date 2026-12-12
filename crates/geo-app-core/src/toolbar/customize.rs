// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/toolbar/ToolbarConfigDialog.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/toolbar/ToolbarConfigPanel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Changing a toolbar: its menus as a tree, and the tools it does not use.

use super::definition::{self, SEPARATOR};
use super::item;
use crate::app::App;
use crate::dock;
use crate::tools::Tool;
use crate::workbench::Workbench;
use geo_import::toolbar::MAX_DEFINITION;
use std::collections::BTreeSet;

/// The panels whose toolbars can be changed; `None` is the window.
pub const VIEWS: [Option<i32>; 5] = [
    None,
    Some(dock::SPREADSHEET),
    Some(dock::CAS),
    Some(definition::PROBABILITY_PANEL),
    Some(definition::ANALYSIS_PANEL),
];

/// A row of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Root,
    Menu(usize),
    Entry(usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub modes: Vec<i32>,
    pub expanded: bool,
}

/// The state of the dialog.
#[derive(Clone, Debug)]
pub struct Customize {
    view: Option<i32>,
    menus: Vec<Menu>,
    selected: Node,
    /// The separator and the modes that are not in the tree.
    unused: Vec<i32>,
    /// The places of the list that are selected.
    chosen: BTreeSet<usize>,
    pub error: Option<String>,
}

impl Customize {
    /// Begins with the toolbar that is shown.
    pub fn new(app: &App) -> Self {
        let mut customize = Self {
            view: None,
            menus: Vec::new(),
            selected: Node::Menu(0),
            unused: Vec::new(),
            chosen: BTreeSet::new(),
            error: None,
        };
        customize.show(&app.wb, super::active_panel(app));
        customize.chosen.insert(0);
        customize
    }

    pub fn view(&self) -> Option<i32> {
        self.view
    }

    pub fn menus(&self) -> &[Menu] {
        &self.menus
    }

    pub fn unused(&self) -> &[i32] {
        &self.unused
    }

    pub fn selected(&self) -> Node {
        self.selected
    }

    pub fn is_chosen(&self, at: usize) -> bool {
        self.chosen.contains(&at)
    }

    /// Shows the toolbar of another view, without the changes of this one.
    pub fn show(&mut self, wb: &Workbench, view: Option<i32>) {
        let own = match view {
            None => wb.toolbars().general(),
            Some(panel) => wb.toolbars().panel(panel),
        };
        // a definition that can not be read is drawn as the default one
        let own = own.filter(|own| definition::menus(own).is_some());
        let definition = own.map_or_else(|| default_of(wb, view), str::to_owned);
        self.set(wb, view, &definition);
    }

    /// `resetDefaultToolbar`; it counts when it is applied.
    pub fn reset(&mut self, wb: &Workbench) {
        let definition = default_of(wb, self.view);
        self.set(wb, self.view, &definition);
    }

    fn set(&mut self, wb: &Workbench, view: Option<i32>, definition: &str) {
        let menus = definition::menus(definition).unwrap_or_default();
        let used: BTreeSet<i32> = menus.iter().flatten().copied().collect();
        let mut all = definition::modes(&definition::all_tools(&wb.toolbar_customs()));
        // the freehand function is in no default toolbar of the reference
        all.push(74);
        let mut unused = vec![SEPARATOR];
        unused.extend(all.into_iter().filter(|mode| {
            *mode != SEPARATOR && !used.contains(mode) && item(*mode, wb.custom_tools()).is_some()
        }));
        self.view = view;
        self.menus = menus
            .into_iter()
            .map(|modes| Menu {
                modes,
                expanded: false,
            })
            .collect();
        self.unused = unused;
        self.chosen.clear();
        self.error = None;
        self.selected = Node::Root;
        self.select_row(1);
    }

    /// The rows that are shown, from the top.
    pub fn rows(&self) -> Vec<Node> {
        let mut rows = vec![Node::Root];
        for (at, menu) in self.menus.iter().enumerate() {
            rows.push(Node::Menu(at));
            if menu.expanded {
                rows.extend((0..menu.modes.len()).map(|entry| Node::Entry(at, entry)));
            }
        }
        rows
    }

    fn row(&self, node: Node) -> usize {
        self.rows().iter().position(|row| *row == node).unwrap_or(0)
    }

    /// Selects the row, or the last one.
    fn select_row(&mut self, row: usize) {
        let rows = self.rows();
        self.selected = rows[row.min(rows.len() - 1)];
    }

    pub fn select(&mut self, node: Node) {
        if self.rows().contains(&node) {
            self.selected = node;
        }
    }

    pub fn toggle(&mut self, menu: usize) {
        let Some(shown) = self.menus.get_mut(menu) else {
            return;
        };
        shown.expanded = !shown.expanded;
        if matches!(self.selected, Node::Entry(at, _) if at == menu) {
            self.selected = Node::Menu(menu);
        }
    }

    /// Selects a tool of the list, alone or also.
    pub fn choose(&mut self, at: usize, also: bool) {
        if at >= self.unused.len() {
            return;
        }
        if !also {
            self.chosen.clear();
            self.chosen.insert(at);
        } else if !self.chosen.remove(&at) {
            self.chosen.insert(at);
        }
    }

    /// Puts the chosen tools after the selected row: into its menu, or as
    /// menus of their own.
    pub fn insert(&mut self) {
        let chosen: Vec<i32> = self.chosen.iter().map(|&at| self.unused[at]).collect();
        let first = match self.selected {
            Node::Root => Node::Menu(0),
            Node::Menu(menu) => Node::Menu(menu + 1),
            Node::Entry(menu, entry) => Node::Entry(menu, entry + 1),
        };
        let mut next = first;
        for mode in chosen {
            match &mut next {
                Node::Entry(menu, entry) => {
                    self.menus[*menu].modes.insert(*entry, mode);
                    *entry += 1;
                }
                // no separator outside a menu
                _ if mode == SEPARATOR => continue,
                Node::Menu(menu) => {
                    let modes = vec![mode];
                    self.menus.insert(
                        *menu,
                        Menu {
                            modes,
                            expanded: false,
                        },
                    );
                    *menu += 1;
                }
                Node::Root => return,
            }
            if mode != SEPARATOR {
                self.unused.retain(|unused| *unused != mode);
            }
        }
        if next != first {
            self.selected = first;
            self.chosen.clear();
        }
    }

    /// Takes the selected row away; its tools are in the list again.
    pub fn remove(&mut self) {
        let mut row = self.row(self.selected);
        let removed = match self.selected {
            Node::Root => return,
            Node::Menu(menu) => self.menus.remove(menu).modes,
            Node::Entry(menu, entry) => {
                let mode = self.menus[menu].modes.remove(entry);
                if self.menus[menu].modes.is_empty() {
                    self.menus.remove(menu);
                    row -= 1;
                }
                vec![mode]
            }
        };
        for mode in removed {
            if mode != SEPARATOR && !self.unused.contains(&mode) && !self.contains(mode) {
                self.unused.push(mode);
            }
        }
        self.select_row(row);
    }

    /// A definition can have a tool more than once.
    fn contains(&self, mode: i32) -> bool {
        self.menus.iter().any(|menu| menu.modes.contains(&mode))
    }

    /// Moves the selected row among those of its parent.
    pub fn shift(&mut self, up: bool) {
        let to = |at: usize, count: usize| match up {
            true => at.checked_sub(1),
            false => Some(at + 1).filter(|&at| at < count),
        };
        match self.selected {
            Node::Root => {}
            Node::Menu(menu) => {
                if let Some(to) = to(menu, self.menus.len()) {
                    self.menus.swap(menu, to);
                    self.selected = Node::Menu(to);
                }
            }
            Node::Entry(menu, entry) => {
                let modes = &mut self.menus[menu].modes;
                if let Some(to) = to(entry, modes.len()) {
                    modes.swap(entry, to);
                    self.selected = Node::Entry(menu, to);
                }
            }
        }
    }

    /// `getToolBarString`.
    pub fn definition(&self) -> String {
        let mut text = String::new();
        for (at, menu) in self.menus.iter().enumerate() {
            if at > 0 {
                text.push_str("| ");
            }
            for mode in &menu.modes {
                match mode {
                    ..0 => text.push_str(", "),
                    mode => text.push_str(&format!("{mode} ")),
                }
            }
        }
        text.truncate(text.trim_end().len());
        text
    }

    /// Gives the toolbar to the document. The default one is none.
    pub fn apply(&mut self, app: &mut App) {
        let definition = self.definition();
        if definition.len() > MAX_DEFINITION {
            self.error = Some("Pasek narzędzi jest za długi.".into());
            return;
        }
        let default = definition::menus(&default_of(&app.wb, self.view));
        let own = (definition::menus(&definition) != default).then_some(definition.as_str());
        let mut toolbars = app.wb.toolbars().clone();
        match self.view {
            None => toolbars.set_general(own),
            Some(panel) => toolbars.set_panel(panel, own),
        }
        app.wb.set_toolbars(toolbars);
        app.update_toolbar();
        // `AppD.updateToolBar`
        app.select_tool(Tool::Move);
        self.error = None;
    }
}

fn default_of(wb: &Workbench, view: Option<i32>) -> String {
    view.and_then(definition::default_of).map_or_else(
        || definition::all_tools(&wb.toolbar_customs()),
        str::to_owned,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolbar::{program_groups, Item};
    use geo_import::toolbar::Toolbars;

    fn app(general: &str) -> App {
        let mut app = App::new(Workbench::default(), None);
        let mut toolbars = Toolbars::default();
        toolbars.set_general(Some(general));
        app.wb.set_toolbars(toolbars);
        app.update_toolbar();
        app
    }

    fn choose(customize: &mut Customize, modes: &[i32]) {
        for (nth, mode) in modes.iter().enumerate() {
            let at = customize.unused().iter().position(|m| m == mode).unwrap();
            customize.choose(at, nth > 0);
        }
    }

    /// `ToolbarConfigPanel` lets separators follow each other; the
    /// toolbar draws each (`ModeToggleMenuD.addSeparator`).
    #[test]
    fn separators_may_follow_each_other() {
        let mut app = app("0 | 1 5 | 2");
        let mut customize = Customize::new(&app);
        customize.toggle(1);
        customize.select(Node::Entry(1, 0));
        for _ in 0..2 {
            choose(&mut customize, &[SEPARATOR]);
            customize.insert();
        }
        assert_eq!(customize.definition(), "0 | 1 , , 5 | 2");
        customize.apply(&mut app);
        let entries = &app.toolbar.groups[1].entries;
        assert_eq!(entries.iter().filter(|entry| entry.is_none()).count(), 2);
    }

    #[test]
    fn rows_are_inserted_removed_and_moved() {
        let app = app("0 | 1 5 , 19 | 2");
        let mut customize = Customize::new(&app);
        assert_eq!(customize.selected(), Node::Menu(0));
        assert!(customize
            .unused()
            .starts_with(&[SEPARATOR, 39, 73, 62, 501]));
        assert_eq!(customize.unused().last(), Some(&74));
        // after a menu: menus of their own, and no separator
        choose(&mut customize, &[SEPARATOR, 16, 15]);
        customize.insert();
        assert_eq!(customize.definition(), "0 | 15 | 16 | 1 5 , 19 | 2");
        assert_eq!(customize.selected(), Node::Menu(1));
        assert!(![15, 16]
            .iter()
            .any(|mode| customize.unused().contains(mode)));
        // into a menu
        customize.toggle(3);
        customize.select(Node::Entry(3, 0));
        choose(&mut customize, &[SEPARATOR, 18]);
        customize.insert();
        assert_eq!(customize.definition(), "0 | 15 | 16 | 1 , 18 5 , 19 | 2");
        assert_eq!(customize.selected(), Node::Entry(3, 1));
        customize.shift(true);
        customize.shift(true);
        assert_eq!(customize.definition(), "0 | 15 | 16 | , 1 18 5 , 19 | 2");
        assert_eq!(customize.selected(), Node::Entry(3, 0));
        customize.remove();
        assert_eq!(customize.unused().iter().filter(|m| **m < 0).count(), 1);
        customize.select(Node::Entry(3, 4));
        customize.shift(false);
        customize.remove();
        assert_eq!(customize.definition(), "0 | 15 | 16 | 1 18 5 , | 2");
        assert_eq!(customize.unused().last(), Some(&19));
        // the row below is selected
        assert_eq!(customize.selected(), Node::Menu(4));
        customize.shift(true);
        customize.shift(true);
        assert_eq!(customize.definition(), "0 | 15 | 2 | 16 | 1 18 5 ,");
        customize.select(Node::Menu(4));
        customize.remove();
        assert_eq!(customize.definition(), "0 | 15 | 2 | 16");
        assert_eq!(customize.selected(), Node::Menu(3));
        // the last entry takes its menu along
        customize.toggle(0);
        customize.select(Node::Entry(0, 0));
        customize.remove();
        assert_eq!(customize.definition(), "15 | 2 | 16");
        assert_eq!(customize.selected(), Node::Menu(0));
        // the root: in front
        customize.select(Node::Root);
        customize.remove();
        customize.shift(true);
        choose(&mut customize, &[0]);
        customize.insert();
        assert_eq!(customize.definition(), "0 | 15 | 2 | 16");
        for _ in 0..9 {
            customize.remove();
        }
        assert_eq!(customize.definition(), "");
        assert_eq!(customize.rows(), [Node::Root]);
    }

    #[test]
    fn changes_count_when_they_are_applied() {
        let mut app = app("0 | 9999 2 | 100001");
        let mut customize = Customize::new(&app);
        customize.select(Node::Menu(0));
        choose(&mut customize, &[16]);
        customize.insert();
        assert_eq!(app.wb.toolbars().general(), Some("0 | 9999 2 | 100001"));
        app.select_tool(Tool::Line);
        customize.apply(&mut app);
        // what is not drawn stays
        assert_eq!(
            app.wb.toolbars().general(),
            Some("0 | 16 | 9999 2 | 100001")
        );
        assert_eq!(app.toolbar.groups.len(), 3);
        assert_eq!(app.tool.tool(), Tool::Move);
        customize.reset(&app.wb);
        assert_eq!(app.toolbar.groups.len(), 3);
        customize.apply(&mut app);
        assert!(app.wb.toolbars().is_empty());
        assert_eq!(app.toolbar.groups, program_groups(app.wb.custom_tools()));
        customize.remove();
        customize.apply(&mut app);
        assert!(app.toolbar.groups.iter().all(|group| {
            !group.contains(Item::Tool(Tool::Move)) && !group.contains(Item::Tool(Tool::PenStroke))
        }));
    }

    #[test]
    fn calculator_and_analysis_toolbars_are_editable_and_survive_reopening() {
        let mut app = app("0 | 1");
        let mut customize = Customize::new(&app);
        for (panel, initial) in [(64, "0"), (70, "0 | 2020 | 2021 | 2022")] {
            assert!(VIEWS.contains(&Some(panel)));
            customize.show(&app.wb, Some(panel));
            assert_eq!(customize.definition(), initial);
            customize.select(Node::Root);
            choose(&mut customize, &[2]);
            customize.insert();
            customize.apply(&mut app);
            assert!(customize.error.is_none());
            assert_eq!(app.toolbar.groups.len(), 2);
        }
        let bytes = app.wb.export_ggb(None).unwrap();
        app.wb.load_bytes(&bytes, "toolbar.ggb").unwrap();
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1"));
        assert_eq!(app.wb.toolbars().panel(64), Some("2 | 0"));
        assert_eq!(
            app.wb.toolbars().panel(70),
            Some("2 | 0 | 2020 | 2021 | 2022")
        );
        customize.show(&app.wb, Some(64));
        customize.reset(&app.wb);
        customize.apply(&mut app);
        assert_eq!(app.wb.toolbars().panel(64), None);
        assert_eq!(
            app.wb.toolbars().panel(70),
            Some("2 | 0 | 2020 | 2021 | 2022")
        );
    }

    #[test]
    fn the_cas_toolbar_follows_keyboard_focus_and_retains_unknown_modes() {
        let mut app = app("0 | 1");
        app.toggle_cas_view();
        let mut bars = app.wb.toolbars().clone();
        bars.set_panel(dock::CAS, Some("1001 | 2 | 1002"));
        app.wb.set_toolbars(bars);
        assert!(app.move_panel_focus(true));
        app.update_toolbar();
        assert_eq!(app.toolbar.groups.len(), 1);
        assert_eq!(app.toolbar.groups[0].shown, Item::Tool(Tool::Line));
        let customize = Customize::new(&app);
        assert_eq!(customize.view(), Some(dock::CAS));
        assert_eq!(customize.definition(), "1001 | 2 | 1002");
        assert!(app.move_panel_focus(true));
        app.update_toolbar();
        assert_eq!(app.toolbar.groups.len(), 2);
        assert_eq!(Customize::new(&app).view(), None);
    }

    #[test]
    fn every_view_has_its_own_toolbar() {
        let mut app = app("0 | 1");
        (app.show_spreadsheet, app.spreadsheet_focus) = (true, true);
        let mut customize = Customize::new(&app);
        assert_eq!(customize.view(), Some(dock::SPREADSHEET));
        assert_eq!(customize.menus().len(), 4);
        customize.select(Node::Menu(1));
        customize.remove();
        customize.apply(&mut app);
        assert_eq!(app.wb.toolbars().general(), Some("0 | 1"));
        let own = app.wb.toolbars().panel(dock::SPREADSHEET).unwrap();
        assert_eq!(
            own,
            "0 | 2001 , 2003 , 2002 , 2004 , 2005 | 2040 , 2041 , 2042 , 2044 , 2043"
        );
        customize.show(&app.wb, Some(dock::CAS));
        assert_eq!(customize.definition().matches('|').count(), 10);
        customize.show(&app.wb, None);
        assert_eq!(customize.definition(), "0 | 1");
        customize.show(&app.wb, Some(dock::SPREADSHEET));
        customize.reset(&app.wb);
        customize.apply(&mut app);
        assert_eq!(app.wb.toolbars().panel(dock::SPREADSHEET), None);
    }
}
