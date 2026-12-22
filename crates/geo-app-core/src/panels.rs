//! Showing, hiding and moving the panels of the window.

use crate::app::App;
use crate::dock::{self, Side};
use geo_import::layout::Layout;

impl App {
    /// The panel left of the drawing in the default window.
    fn left_panel(&self) -> i32 {
        if self.protocol_open() {
            dock::PROTOCOL
        } else if self.show_spreadsheet {
            dock::SPREADSHEET
        } else if self.show_cas {
            dock::CAS
        } else {
            dock::ALGEBRA
        }
    }

    /// The panel with the keyboard focus: the one Ctrl+Tab chose while it
    /// is shown, else the active graphics view.
    pub fn focused_panel(&self) -> i32 {
        self.focused_panel
            .filter(|&panel| self.shows_panel(panel))
            .unwrap_or_else(|| self.wb.active_view().panel())
    }

    /// Ctrl+Tab and Ctrl+Shift+Tab (`DockManagerD.moveFocus`): the focus
    /// goes to the next shown panel in the order the panels are registered,
    /// round to the first.
    pub fn move_panel_focus(&mut self, forward: bool) -> bool {
        const ORDER: [i32; 6] = [
            dock::GRAPHICS,
            dock::ALGEBRA,
            dock::SPREADSHEET,
            dock::CAS,
            dock::GRAPHICS_2,
            dock::PROTOCOL,
        ];
        let mut shown: Vec<i32> = ORDER
            .into_iter()
            .filter(|&panel| self.shows_panel(panel))
            .collect();
        if !forward {
            shown.reverse();
        }
        let focused = self.focused_panel();
        let Some(at) = shown.iter().position(|&panel| panel == focused) else {
            return false;
        };
        let next = shown[(at + 1) % shown.len()];
        if next == focused {
            return false;
        }
        self.focused_panel = Some(next);
        if let Some(view) = crate::views::ViewId::of_panel(next) {
            self.activate_view(view);
        }
        self.spreadsheet_focus = next == dock::SPREADSHEET;
        self.focus_input = next == dock::ALGEBRA;
        true
    }

    pub fn shows_panel(&self, panel: i32) -> bool {
        match self.wb.arranged() {
            Some(layout) => layout.is_visible(panel),
            None => panel == dock::GRAPHICS || panel == self.left_panel(),
        }
    }

    /// The panels of the window as they are now.
    fn current_layout(&self) -> Layout {
        if let Some(layout) = self.wb.arranged() {
            return layout.clone();
        }
        let area = self.wb.panels_area();
        let width = self.metrics.algebra_width;
        let initial = dock::initial(Some(self.left_panel()), width, area);
        match self.wb.layout() {
            Some(file) => dock::perspective::apply(Some(file), initial),
            None => initial,
        }
    }

    /// Shows or hides a panel; the last one stays.
    pub fn show_panel(&mut self, panel: i32, shown: bool) {
        if self.shows_panel(panel) == shown {
            return;
        }
        let mut layout = self.current_layout();
        let area = self.wb.panels_area();
        if shown {
            dock::show(&mut layout, panel, area);
        } else {
            dock::hide(&mut layout, panel, area);
        }
        self.wb.set_layout(Some(layout));
        self.sync_panels();
    }

    /// Shows the panel, or hides it.
    pub fn toggle_panel(&mut self, panel: i32) {
        let shown = self.shows_panel(panel);
        self.show_panel(panel, !shown);
        if panel == dock::CAS || panel == dock::SPREADSHEET {
            self.keyboard.open = false;
        }
    }

    /// Docks a panel at a side of another one.
    pub fn dock_panel(&mut self, panel: i32, target: i32, side: Side) {
        let area = self.wb.panels_area();
        self.wb
            .change_layout(|layout| dock::dock(layout, panel, target, side, area));
    }

    pub fn set_panel_in_frame(&mut self, panel: i32, in_frame: bool) {
        let area = self.wb.panels_area();
        let mut layout = self.current_layout();
        if dock::set_in_frame(&mut layout, panel, in_frame, area) {
            self.wb.set_layout(Some(layout));
            self.sync_panels();
        }
    }

    pub fn set_panel_window(&mut self, panel: i32, bounds: [Option<i32>; 4]) {
        self.wb.update_panel_window(panel, bounds);
    }

    /// Moves the divider of a pane to a distance from the start of its split.
    pub fn move_divider(&mut self, pane: usize, first: f32) {
        let area = self.wb.panels_area();
        self.wb
            .change_layout(|layout| dock::set_divider(layout, pane, first, area));
    }

    /// The panels that have a switch of their own follow the layout, and the
    /// layout follows a switch the window changed.
    pub fn sync_panels(&mut self) {
        let Some(layout) = self.wb.arranged() else {
            return;
        };
        let shown = [dock::CAS, dock::SPREADSHEET, dock::PROTOCOL].map(|id| layout.is_visible(id));
        let switches = [self.show_cas, self.show_spreadsheet, self.protocol_open()];
        if self.wb.layout_changes() != self.seen_layout {
            self.take_switches(shown);
        } else if switches != shown {
            let area = self.wb.panels_area();
            let mut layout = layout.clone();
            let panels = [dock::CAS, dock::SPREADSHEET, dock::PROTOCOL];
            for (panel, on) in panels.into_iter().zip(switches) {
                if on {
                    dock::show(&mut layout, panel, area);
                } else {
                    dock::hide(&mut layout, panel, area);
                }
            }
            let shown = panels.map(|id| layout.is_visible(id));
            self.wb.set_layout(Some(layout));
            self.take_switches(shown);
        }
        self.seen_layout = self.wb.layout_changes();
    }

    fn take_switches(&mut self, [cas, spreadsheet, protocol]: [bool; 3]) {
        if self.show_cas && !cas {
            self.cancel_cas_edit();
        }
        if self.show_spreadsheet && !spreadsheet {
            self.cancel_spreadsheet_range_extension();
            self.cancel_spreadsheet_edit();
        }
        self.show_cas = cas;
        self.show_spreadsheet = spreadsheet;
        self.show_protocol(protocol);
    }
}
