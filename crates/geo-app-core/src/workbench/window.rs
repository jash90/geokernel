//! The bars of the window, as the document and the preferences hold them.

use super::*;
use crate::options::Opt;
use crate::properties::EditError;
use crate::window::{store, Bar, Bars};
use geo_import::layout::Layout;
use geo_import::options::Window;

impl Workbench {
    /// The bars of the window.
    pub fn bars(&self) -> Bars {
        let mut bars = self
            .layout()
            .map(|layout| Bars::read(layout, Bars::NONE))
            .unwrap_or_default();
        bars.commands = self.window.commands.unwrap_or(true);
        bars
    }

    /// Changes one of the bars. As in the reference this is no undo step.
    pub fn set_bar(&mut self, bar: Bar, raw: &str) -> Result<(), EditError> {
        let mut bars = self.bars();
        let before = bars;
        if !bar.set(&mut bars, raw.trim()) {
            return Err(EditError::InvalidValue);
        }
        if bars != before {
            if bar == Bar::Commands {
                self.window.commands = Some(bars.commands);
            }
            self.set_layout_bars(|layout| store(layout, bar, &bars));
            self.version += 1;
        }
        Ok(())
    }

    /// Whether a file comes into the window as it is.
    pub fn ignores_layout(&self) -> bool {
        Opt::IgnoreDocument.is_on(self.options_for(Opt::IgnoreDocument))
    }

    /// The frame size of the file, with space for a larger graphics view
    /// (`MyXMLHandler.handleWindowSize` and `handleEvSize`).
    pub fn document_window_size(&self) -> Option<[f32; 2]> {
        if self.ignores_layout() {
            return None;
        }
        let mut size = crate::preferences::size_in(&self.options)?;
        for view in crate::views::ViewId::ALL {
            if let Some(graphics) = self.saved_view(view) {
                let [width, height] = graphics.size.map(|n| n as f32);
                if width >= size[0] && height >= size[1] {
                    size = [width, height];
                }
            }
        }
        Some(size)
    }

    /// The title bars of the panels.
    pub fn shows_title_bars(&self) -> bool {
        Opt::TitleBar.is_on(self.options_for(Opt::TitleBar))
    }

    /// The style bars of the panels.
    pub fn allows_style_bars(&self) -> bool {
        Opt::StyleBar.is_on(self.options_for(Opt::StyleBar))
    }

    /// The window "Save settings" keeps.
    pub(super) fn preferred_window(&self) -> Window {
        let mut protocol = self.protocol_settings().clone();
        protocol.visible = None;
        if let Some(bar) = &mut protocol.navigation {
            (bar.step, bar.through_step) = (None, Vec::new());
        }
        // the panels of an arranged window, as they are measured now
        let layout = self
            .layout()
            .map(|layout| {
                if self.arranged().is_some() || layout.panels.iter().any(|panel| panel.style_bar) {
                    return crate::dock::measured(layout, self.panels_area());
                }
                let mut layout = layout.clone();
                layout.panels.clear();
                layout.panes.clear();
                layout
            })
            .filter(|layout| !layout.bars.is_empty() || !layout.panels.is_empty());
        Window {
            layout,
            protocol,
            toolbars: self.toolbars().clone(),
            graphics: crate::views::ViewId::ALL.map(|view| self.saved_view(view)),
        }
    }

    pub(super) fn take_preferred_graphics(&mut self) {
        for (view, settings) in crate::views::ViewId::ALL
            .into_iter()
            .zip(self.window.preferred.graphics)
        {
            self.with_view(view, |wb| wb.file_view = settings);
        }
    }

    /// The bars and the protocol of a new document.
    pub(super) fn take_preferred_window(&mut self) {
        let Window {
            layout, protocol, ..
        } = self.window.preferred.clone();
        self.protocol_settings = protocol;
        let had_layout = self.layout().is_some();
        self.set_layout_bars(|now| match layout {
            Some(Layout { bars, .. }) => now.bars = bars,
            None => {
                // The program's bars; a layout of the window keeps every
                // tag, as a missing one would hide its bar.
                now.bars.clear();
                if had_layout {
                    for bar in [Bar::Input, Bar::Toolbar, Bar::Sidebar] {
                        store(now, bar, &Bars::default());
                    }
                }
            }
        });
    }

    /// The panels of a new window: `loadXMLPreferences` sets the saved
    /// perspective. A window kept no panels of its own when it showed those
    /// of the program.
    pub(super) fn take_preferred_panels(&mut self) {
        let layout = self.window.preferred.layout.clone();
        if let Some(layout) = layout.filter(|layout| !layout.panels.is_empty()) {
            self.set_layout(Some(layout));
        }
    }

    /// "Restore defaults": the bars and the protocol as the program has
    /// them; the panels stay.
    pub(super) fn restore_window(&mut self) {
        self.window = Default::default();
        let visible = self.protocol_settings.visible;
        self.take_preferred_window();
        self.protocol_settings.visible = visible;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock;
    use crate::window::{Edge, InputPlace};

    fn reloaded(wb: &Workbench) -> Workbench {
        let mut out = Workbench::default();
        let file = wb.export_ggb(None).unwrap();
        out.load_bytes(&file, "a.ggb").unwrap();
        out
    }

    #[test]
    fn the_bars_are_saved_without_an_undo_step() {
        let mut wb = Workbench::default();
        assert_eq!(wb.bars(), Bars::default());
        for (bar, value) in [
            (Bar::Input, "false"),
            (Bar::InputPlace, "2"),
            (Bar::Toolbar, "false"),
            (Bar::ToolbarSide, "3"),
            (Bar::ToolbarHelp, "true"),
            (Bar::Sidebar, "false"),
            (Bar::SidebarSide, "1"),
        ] {
            let before = wb.bars();
            wb.set_bar(bar, value).unwrap();
            assert_ne!(wb.bars(), before, "{bar:?}");
            assert_eq!(bar.value(&wb.bars()), value);
            assert_eq!(reloaded(&wb).bars(), wb.bars(), "{bar:?}");
        }
        assert!(!wb.can_undo());
        assert!(wb.arranged().is_none());
        assert_eq!(wb.bars().input_place, InputPlace::Bottom);
        assert_eq!(Edge::of(wb.bars().toolbar_position), Edge::Left);
        for (bar, value) in [
            (Bar::Input, ""),
            (Bar::InputPlace, "3"),
            (Bar::ToolbarSide, "4"),
            (Bar::ToolbarSide, "-1"),
            (Bar::SidebarSide, "true"),
        ] {
            assert_eq!(wb.set_bar(bar, value), Err(EditError::InvalidValue));
        }
    }

    #[test]
    fn the_bars_stay_with_a_panel_that_is_shown_after_them() {
        let mut wb = Workbench::default();
        wb.set_bar(Bar::ToolbarSide, "2").unwrap();
        let save = |wb: &Workbench, cas| wb.saved_layout(Some(cas), Some(false)).unwrap();
        assert!(save(&wb, false).is_visible(dock::ALGEBRA));
        let layout = save(&wb, true);
        assert!(layout.is_visible(dock::CAS) && !layout.is_visible(dock::ALGEBRA));
        assert_eq!(layout.bar("toolbar", "position"), Some("5"));
        wb.set_perspective("GD").unwrap();
        assert_eq!(wb.bars().toolbar_position, 5);
        assert!(wb.arranged().is_some());
    }

    /// `LayoutD.applyPerspective` does not take it from the file.
    #[test]
    fn only_the_dialog_switches_the_list_of_commands() {
        let mut wb = Workbench::default();
        wb.set_bar(Bar::Commands, "false").unwrap();
        assert_eq!(wb.layout().unwrap().bar("input", "cmd"), Some("false"));
        let mut other = reloaded(&wb);
        assert!(other.bars().commands);
        other.load_bytes(b"A = (1, 1)\n", "a.txt").unwrap();
        assert!(other.bars().commands);
        wb.load_bytes(b"A = (1, 1)\n", "a.txt").unwrap();
        assert!(!wb.bars().commands);
    }

    #[test]
    fn a_new_document_starts_with_the_preferred_bars_and_protocol() {
        let mut wb = Workbench::default();
        wb.set_bar(Bar::ToolbarSide, "1").unwrap();
        wb.edit_protocol_settings(|settings| {
            settings.columns = Some([true; 8]);
            settings.navigation.get_or_insert_default().views = vec![1];
        });
        let preferences = wb.preferences();
        let mut wb = Workbench::default();
        wb.set_preferences(preferences);
        wb.load_script("A = (1, 1)\n").unwrap();
        assert_eq!(wb.bars().toolbar_position, 3);
        assert_eq!(wb.protocol_settings().columns, Some([true; 8]));
        // a file has bars of its own
        let file = Workbench::default().export_ggb(None).unwrap();
        wb.load_bytes(&file, "a.ggb").unwrap();
        assert_eq!(wb.bars(), Bars::default());
        assert_eq!(wb.protocol_settings().columns, None);
        // and the program has its own
        wb.set_bar(Bar::Toolbar, "false").unwrap();
        wb.restore_options_to_factory();
        assert_eq!(wb.bars(), Bars::default());
        wb.load_script("A = (1, 1)\n").unwrap();
        assert_eq!(wb.bars(), Bars::default());
    }

    /// A new window has the sidebar on the east (`Perspective` sets
    /// `setShowDockBar(true)`), and a perspective without the tag of a bar
    /// hides the bar (`MyXMLHandler` starts from no bars).
    #[test]
    fn a_perspective_without_the_tag_of_a_bar_hides_it() {
        let wb = Workbench::default();
        assert!(wb.bars().sidebar && wb.bars().sidebar_east);
        let mut layout = Layout::default();
        layout.set_bar("toolbar", "show", "true");
        let mut preferences = wb.preferences();
        preferences.window.layout = Some(layout);
        let mut wb = Workbench::default();
        wb.set_preferences(preferences);
        wb.load_script("A = (1, 1)\n").unwrap();
        let bars = wb.bars();
        assert!(bars.toolbar);
        assert!(!bars.sidebar && !bars.input, "{bars:?}");
    }

    /// `GuiManagerD.updateGUIafterLoadFile`.
    #[test]
    fn a_window_can_ignore_the_panels_of_files() {
        let mut file = Workbench::default();
        file.set_perspective("GD").unwrap();
        file.set_bar(Bar::Toolbar, "false").unwrap();
        let file = file.export_ggb(None).unwrap();
        let mut wb = Workbench::default();
        wb.set_perspective("AS").unwrap();
        wb.set_option(Opt::IgnoreDocument, "true").unwrap();
        for _ in 0..2 {
            wb.load_bytes(&file, "a.ggb").unwrap();
            let layout = wb.arranged().unwrap();
            assert!(layout.is_visible(dock::SPREADSHEET));
            assert!(!layout.is_visible(dock::GRAPHICS_2));
            assert!(wb.bars().toolbar);
        }
        wb.set_option(Opt::IgnoreDocument, "false").unwrap();
        wb.load_bytes(&file, "a.ggb").unwrap();
        assert!(wb.arranged().unwrap().is_visible(dock::GRAPHICS_2));
        assert!(!wb.bars().toolbar);
    }

    /// `GuiManagerD.updateGUIafterLoadFile` runs for every new document.
    #[test]
    fn a_window_that_ignores_files_keeps_its_panels_for_a_script() {
        let mut wb = Workbench::default();
        wb.set_perspective("AS").unwrap();
        wb.set_bar(Bar::Toolbar, "false").unwrap();
        wb.set_option(Opt::IgnoreDocument, "true").unwrap();
        for src in ["A = (1, 1)\n", ""] {
            wb.load_script(src).unwrap();
            assert!(wb.arranged().unwrap().is_visible(dock::SPREADSHEET));
            assert!(!wb.bars().toolbar);
        }
        wb.set_option(Opt::IgnoreDocument, "false").unwrap();
        wb.load_script("").unwrap();
        assert!(wb
            .arranged()
            .is_none_or(|l| !l.is_visible(dock::SPREADSHEET)));
        assert!(wb.bars().toolbar);
    }

    /// A file whose own settings ignore document layouts keeps the window.
    #[test]
    fn a_file_that_ignores_layouts_keeps_the_window() {
        let file = concat!(
            r#"<geogebra format="5.0" version="5.0.507.0" app="classic" platform="d">"#,
            r#"<gui><perspectives><perspective id="tmp"><panes><pane location="" divider="0.25" orientation="1"/></panes>"#,
            r#"<views><view id="1" visible="true" inframe="false" stylebar="false" location="1" size="500" window="100,100,600,400"/>"#,
            r#"<view id="2" visible="true" inframe="false" stylebar="false" location="3" size="200" window="100,100,600,400"/></views>"#,
            r#"<toolbar show="true" items="0 1 | 2" position="1" help="true"/><input show="true" cmd="true" top="algebra"/>"#,
            r#"<dockBar show="true" east="true"/></perspective></perspectives><settings ignoreDocument="true"/></gui>"#,
            "<construction/></geogebra>"
        );
        let mut wb = Workbench::default();
        wb.set_perspective("AS").unwrap();
        wb.set_bar(Bar::Toolbar, "false").unwrap();
        assert!(!wb.ignores_layout());
        wb.load_bytes(file.as_bytes(), "a.xml").unwrap();
        assert!(wb.ignores_layout());
        assert!(wb.arranged().unwrap().is_visible(dock::SPREADSHEET));
        assert!(!wb.bars().toolbar);
    }

    #[test]
    fn the_options_of_the_layout_belong_to_the_program() {
        let mut wb = Workbench::default();
        assert!(wb.shows_title_bars() && wb.allows_style_bars());
        wb.set_option(Opt::StyleBar, "false").unwrap();
        wb.set_option(Opt::TitleBar, "false").unwrap();
        assert!(!wb.shows_title_bars() && !wb.allows_style_bars());
        assert!(!wb.can_undo() && !wb.ignores_layout());
        wb.load_script("A = (1, 1)\n").unwrap();
        assert!(!wb.shows_title_bars());
        wb.restore_options_to_factory();
        assert!(wb.shows_title_bars() && wb.allows_style_bars());
    }
}
