// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/main/GlobalKeyDispatcher.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/main/GlobalKeyDispatcherD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/menubar/EditMenuD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/menubar/FileMenuD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/menubar/ViewMenuD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The keyboard shortcuts of the window, as a table: every shortcut of the
//! reference with what it does here, or why it does nothing.

use crate::app::{App, ViewRequest};
use crate::dock;
use crate::files::{Next, Request};
use crate::options::Opt;
use geo_kernel::{Id, Value};

/// A key of the keyboard, by what it produces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Char(char),
    F(u8),
    Escape,
    Enter,
    Space,
    Tab,
    Delete,
    Backspace,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    ContextMenu,
}

/// A key with its modifiers. `ctrl` is the command key of a Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Chord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Chord {
    pub const fn plain(key: Key) -> Chord {
        Chord {
            key,
            ctrl: false,
            shift: false,
            alt: false,
        }
    }

    pub const fn ctrl(key: char) -> Chord {
        Chord {
            key: Key::Char(key),
            ctrl: true,
            shift: false,
            alt: false,
        }
    }

    pub const fn shift(mut self) -> Chord {
        self.shift = true;
        self
    }

    pub const fn alt(mut self) -> Chord {
        self.alt = true;
        self
    }

    /// The keys as a menu shows them.
    pub fn text(self, mac: bool) -> String {
        let mut text = String::new();
        let names = if mac {
            ["Cmd+", "Shift+", "Option+"]
        } else {
            ["Ctrl+", "Shift+", "Alt+"]
        };
        for (held, name) in [
            (self.ctrl, names[0]),
            (self.shift, names[1]),
            (self.alt, names[2]),
        ] {
            if held {
                text.push_str(name);
            }
        }
        match self.key {
            Key::Char(c) => text.push(c),
            Key::F(n) => text.push_str(&format!("F{n}")),
            Key::Delete => text.push_str("Del"),
            key => text.push_str(&format!("{key:?}")),
        }
        text
    }
}

/// What a shortcut or a row of the Edit menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Properties,
    SelectAll,
    SelectCurrentLayer,
    SelectDescendants,
    SelectAncestors,
    InvertSelection,
    ToggleVisible,
    ToggleLabels,
    Delete,
    Leave,
    FocusInput,
    /// The next way the Algebra view describes objects.
    NextAlgebraStyle,
    /// Erases the traces; the window draws them.
    Refresh,
    SelectNext,
    SelectPrevious,
    /// Shift+F10: the context menu of the selected objects or of the view;
    /// the window places it.
    OpenContextMenu,
    /// Ctrl+Tab, Ctrl+Shift+Tab: the keyboard focus to the next or the
    /// previous view.
    FocusNextPanel,
    FocusPreviousPanel,
    InputDefinition,
    InputValue,
    InputLabel,
    EditDefinition,
    StandardView,
    ZoomIn,
    ZoomOut,
    /// Shows or hides a panel of the window (`crate::dock`).
    TogglePanel(i32),
    /// Saves the document; the window does it.
    Save,
    /// Puts the document as Base64 on the clipboard; the window does it
    /// (`App.copyBase64ToClipboard`).
    CopyBase64,
    /// Copies the active graphics view as a picture; the window draws it
    /// (`AppD.copyGraphicsViewToClipboard`).
    CopyView,
    /// Allows or forbids selecting every object at once.
    ToggleSelectionAllowed,
    NewWindow,
    OpenFile,
    /// The next file of the folder, in the only window.
    NextFile,
    /// Closes every window (`exitAll`).
    CloseAll,
    /// Closes this window.
    CloseWindow,
    /// Moves the view: fractions of its width and height.
    PanView,
    /// Stretches one axis.
    StretchView,
    /// New values of the random numbers (`Kernel.updateConstruction`).
    Recompute,
    /// Ctrl+1: the font of 12 points and the sizes of the objects with it
    /// (`changeFontsAndGeoElements`).
    DefaultSizes,
    /// Ctrl+2: a font four points larger and bold axes.
    LargerSizes,
    /// Ctrl+3: black objects without filling, and bold axes.
    BlackWhite,
}

/// What became of a shortcut of the reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Does(Action),
    /// `crate::workbench::keys` changes the selected objects.
    Selected,
    /// The feature the shortcut needs is not in this application.
    Missing(&'static str),
    /// The desktop reference takes the keys and does nothing: why.
    Nothing(&'static str),
}

/// A shortcut of the reference.
#[derive(Clone, Copy, Debug)]
pub struct Shortcut {
    pub chord: Chord,
    /// The chord needs selected objects, or none.
    pub selection: Selection,
    pub status: Status,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Any,
    Some,
    None,
}

const fn any(chord: Chord, status: Status) -> Shortcut {
    Shortcut {
        chord,
        selection: Selection::Any,
        status,
    }
}

const fn selected(key: Key, status: Status) -> Shortcut {
    Shortcut {
        chord: Chord::plain(key),
        selection: Selection::Some,
        status,
    }
}

const fn unselected(chord: Chord, status: Status) -> Shortcut {
    Shortcut {
        chord,
        selection: Selection::None,
        status,
    }
}

use Action::*;
use Key::*;
use Status::{Does, Missing, Nothing, Selected};

const EXPORT: &str = "export of the view";

/// Every shortcut of the reference, the general keys first. A shortcut
/// matches its exact modifiers.
pub const SHORTCUTS: &[Shortcut] = &[
    // GlobalKeyDispatcher.handleGeneralKeys
    any(Chord::plain(Escape), Does(Leave)),
    any(Chord::plain(Enter), Does(FocusInput)),
    selected(Space, Selected),
    any(Chord::plain(Tab), Does(SelectNext)),
    any(Chord::plain(Tab).shift(), Does(SelectPrevious)),
    any(
        Chord {
            key: Tab,
            ctrl: true,
            shift: false,
            alt: false,
        },
        Does(FocusNextPanel),
    ),
    any(
        Chord {
            key: Tab,
            ctrl: true,
            shift: true,
            alt: false,
        },
        Does(FocusPreviousPanel),
    ),
    any(Chord::plain(F(1)), Missing("tool help")),
    any(Chord::plain(F(9)), Does(Recompute)),
    any(Chord::plain(F(10)).shift(), Does(OpenContextMenu)),
    any(
        Chord {
            key: F(10),
            ctrl: true,
            shift: true,
            alt: false,
        },
        Nothing("`handleCtrlKeys` only logs the keys"),
    ),
    any(Chord::plain(ContextMenu), Does(OpenContextMenu)),
    // handleCtrlKeys, with the accelerators of the menus
    any(Chord::ctrl('1'), Does(DefaultSizes)),
    any(Chord::ctrl('1').shift(), Does(TogglePanel(dock::GRAPHICS))),
    any(Chord::ctrl('2'), Does(LargerSizes)),
    any(
        Chord::ctrl('2').shift(),
        Does(TogglePanel(dock::GRAPHICS_2)),
    ),
    any(Chord::ctrl('3'), Does(BlackWhite)),
    any(Chord::ctrl('3').shift(), Missing("3D graphics view")),
    any(Chord::ctrl('A'), Does(SelectAll)),
    any(Chord::ctrl('A').shift(), Does(TogglePanel(dock::ALGEBRA))),
    any(Chord::ctrl('B').shift(), Does(CopyBase64)),
    any(Chord::ctrl('C'), Does(Copy)),
    any(Chord::ctrl('C').shift(), Does(CopyView)),
    any(Chord::ctrl('D'), Does(NextAlgebraStyle)),
    any(Chord::ctrl('D').shift(), Does(ToggleSelectionAllowed)),
    any(Chord::ctrl('`'), Does(NextAlgebraStyle)),
    any(Chord::ctrl('E'), Does(Properties)),
    any(Chord::ctrl('F'), Does(Refresh)),
    any(Chord::ctrl('G'), Does(ToggleVisible)),
    any(Chord::ctrl('G').shift(), Does(ToggleLabels)),
    any(Chord::ctrl('H'), Does(ToggleVisible)),
    any(Chord::ctrl('H').shift(), Does(ToggleLabels)),
    any(Chord::ctrl('I'), Does(InvertSelection)),
    any(Chord::ctrl('J'), Does(SelectAncestors)),
    any(Chord::ctrl('J').shift(), Does(SelectDescendants)),
    any(Chord::ctrl('K').shift(), Does(TogglePanel(dock::CAS))),
    any(Chord::ctrl('L'), Does(SelectCurrentLayer)),
    any(Chord::ctrl('L').shift(), Does(TogglePanel(dock::PROTOCOL))),
    any(Chord::ctrl('M'), Does(StandardView)),
    any(Chord::ctrl('M').shift(), Missing(EXPORT)),
    any(Chord::ctrl('N'), Does(NewWindow)),
    any(Chord::ctrl('N').shift(), Does(NextFile)),
    any(Chord::ctrl('O'), Does(OpenFile)),
    any(Chord::ctrl('P'), Missing("printing")),
    any(Chord::ctrl('P').shift(), Missing("probability calculator")),
    any(Chord::ctrl('Q'), Does(SelectAncestors)),
    any(Chord::ctrl('Q').shift(), Does(SelectDescendants)),
    any(Chord::ctrl('R'), Does(Recompute)),
    any(Chord::ctrl('S'), Does(Save)),
    any(
        Chord::ctrl('S').shift(),
        Does(TogglePanel(dock::SPREADSHEET)),
    ),
    any(Chord::ctrl('T').shift(), Missing(EXPORT)),
    any(Chord::ctrl('U').shift(), Missing(EXPORT)),
    any(Chord::ctrl('V'), Does(Paste)),
    any(Chord::ctrl('W'), Does(CloseAll)),
    any(Chord::ctrl('W').shift(), Missing(EXPORT)),
    any(Chord::ctrl('X'), Does(Cut)),
    any(Chord::ctrl('Y'), Does(Redo)),
    any(Chord::ctrl('Z'), Does(Undo)),
    any(Chord::ctrl('Z').shift(), Does(Redo)),
    any(Chord::ctrl('+'), Does(ZoomIn)),
    any(Chord::ctrl('='), Does(ZoomIn)),
    any(Chord::ctrl('-'), Does(ZoomOut)),
    any(Chord::plain(F(4)).alt(), Does(CloseWindow)),
    any(
        Chord {
            key: F(4),
            ctrl: true,
            shift: false,
            alt: false,
        },
        Does(CloseAll),
    ),
    // handleSelectedGeosKeys
    selected(F(2), Does(EditDefinition)),
    selected(F(3), Does(InputDefinition)),
    selected(F(4), Does(InputValue)),
    selected(F(5), Does(InputLabel)),
    selected(Key::Delete, Does(Action::Delete)),
    selected(Backspace, Does(Action::Delete)),
    selected(Up, Selected),
    selected(Down, Selected),
    selected(Left, Selected),
    selected(Right, Selected),
    selected(Char('+'), Selected),
    selected(Char('='), Selected),
    selected(Char('-'), Selected),
    selected(PageUp, Selected),
    selected(PageDown, Selected),
    selected(Home, Selected),
    selected(End, Selected),
    // keyPressedOnGeo
    selected(Char('/'), Does(ToggleVisible)),
    selected(Char('.'), Nothing("`GuiManagerD.openMenuInAVFor` is empty")),
    // moveCoordSystem
    unselected(Chord::plain(Up), Does(PanView)),
    unselected(Chord::plain(Down), Does(PanView)),
    unselected(Chord::plain(Left), Does(PanView)),
    unselected(Chord::plain(Right), Does(PanView)),
    unselected(Chord::plain(PageUp), Does(PanView)),
    unselected(Chord::plain(PageDown), Does(PanView)),
    unselected(Chord::plain(Insert), Does(PanView)),
    unselected(Chord::plain(Home), Does(PanView)),
    unselected(Chord::plain(Up).shift(), Does(StretchView)),
    unselected(Chord::plain(Down).shift(), Does(StretchView)),
    unselected(Chord::plain(Left).shift(), Does(StretchView)),
    unselected(Chord::plain(Right).shift(), Does(StretchView)),
];

/// The rows of the Edit menu (`EditMenuD.initItems`) with their shortcuts;
/// `None` is a separator. Cut and Duplicate have no row there.
pub const EDIT_MENU: &[Option<(Action, Chord)>] = &[
    Some((Undo, Chord::ctrl('Z'))),
    Some((Redo, Chord::ctrl('Y'))),
    None,
    Some((Copy, Chord::ctrl('C'))),
    Some((Paste, Chord::ctrl('V'))),
    Some((CopyView, Chord::ctrl('C').shift())),
    None,
    Some((Properties, Chord::ctrl('E'))),
    None,
    Some((SelectAll, Chord::ctrl('A'))),
    Some((SelectCurrentLayer, Chord::ctrl('L'))),
    Some((SelectDescendants, Chord::ctrl('J').shift())),
    Some((SelectAncestors, Chord::ctrl('J'))),
    Some((InvertSelection, Chord::ctrl('I'))),
    None,
    Some((ToggleVisible, Chord::ctrl('G'))),
    Some((ToggleLabels, Chord::ctrl('G').shift())),
    None,
    Some((Action::Delete, Chord::plain(Key::Delete))),
];

/// The text of the row of the Edit menu.
pub fn caption(action: Action) -> Option<&'static str> {
    use crate::text::{label, Label};
    let caption = match action {
        Undo => Label::Undo,
        Redo => Label::Redo,
        Copy => Label::Copy,
        Cut => Label::Cut,
        Paste => Label::Paste,
        Duplicate => Label::Duplicate,
        Properties => Label::Properties,
        SelectAll => Label::SelectAll,
        SelectCurrentLayer => Label::SelectCurrentLayer,
        SelectDescendants => Label::SelectDescendants,
        SelectAncestors => Label::SelectAncestors,
        InvertSelection => Label::InvertSelection,
        ToggleVisible => Label::ShowHide,
        ToggleLabels => Label::ShowHideLabels,
        CopyView => Label::ViewToClipboard,
        Action::Delete => Label::Delete,
        _ => return None,
    };
    Some(label(caption))
}

/// Rows of the reference's Edit menu without a counterpart.
pub const MISSING_ROWS: &[(&str, &str)] = &[];

/// A change of the view the keyboard asked for; the drawing applies it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyView {
    /// Whole pixels: a fraction of the width and of the height.
    Pan {
        width: f64,
        height: f64,
        by_height: f64,
    },
    Stretch {
        x: f64,
        y: f64,
    },
}

impl KeyView {
    /// The view `cam` after the key, in an area of `w` by `h` pixels
    /// (`moveCoordSystem`). The origin keeps its place in a stretch.
    pub fn apply(
        self,
        cam: &mut crate::view::Camera,
        (w, h): (f64, f64),
        limits: crate::view::ScaleLimits,
    ) {
        match self {
            KeyView::Pan {
                width,
                height,
                by_height,
            } => {
                let dx = (w * width).trunc() + (h * by_height).trunc();
                cam.pan_pixels(dx, (h * height).trunc());
            }
            KeyView::Stretch { x, y } => {
                let (xscale, yscale) = (cam.xscale * x, cam.yscale * y);
                if limits.clamp(xscale) == xscale && limits.clamp(yscale) == yscale {
                    cam.cx = cam.cx * cam.xscale / xscale;
                    cam.cy = cam.cy * cam.yscale / yscale;
                    (cam.xscale, cam.yscale) = (xscale, yscale);
                }
            }
        }
    }

    fn of(chord: Chord) -> Option<KeyView> {
        let pan = |width, height, by_height| {
            Some(KeyView::Pan {
                width,
                height,
                by_height,
            })
        };
        // The multiplier of the modifiers (`handleSelectedGeosKeys`).
        let base = match (chord.alt, chord.shift) {
            (true, _) => 10.0,
            (false, true) => 0.1,
            (false, false) => 1.0,
        };
        let step = base / 100.0;
        if chord.shift {
            let stretch = match chord.key {
                Down => Some((1.0, 0.9)),
                Up => Some((1.0, 1.0 / 0.9)),
                Left => Some((0.9, 1.0)),
                Right => Some((1.0 / 0.9, 1.0)),
                _ => None,
            };
            if let Some((x, y)) = stretch {
                return Some(KeyView::Stretch { x, y });
            }
        }
        match chord.key {
            PageUp => pan(0.0, base, 0.0),
            PageDown => pan(0.0, -base, 0.0),
            Insert => pan(0.0, 0.0, base),
            Home => pan(0.0, 0.0, -base),
            Down => pan(0.0, step, 0.0),
            Up => pan(0.0, -step, 0.0),
            Left => pan(-step, 0.0, 0.0),
            Right => pan(step, 0.0, 0.0),
            _ => None,
        }
    }
}

/// What `chord` does with or without selected objects.
pub fn action(chord: Chord, any_selected: bool) -> Option<Action> {
    let fits = |selection| match selection {
        Selection::Any => true,
        Selection::Some => any_selected,
        Selection::None => !any_selected,
    };
    // Alt only multiplies what moves the view.
    let moving = KeyView::of(chord).is_some() && !chord.ctrl;
    let wanted = if moving {
        Chord {
            alt: false,
            ..chord
        }
    } else {
        chord
    };
    let shift_moves = moving && matches!(chord.key, PageUp | PageDown | Insert | Home);
    let wanted = if shift_moves {
        Chord {
            shift: false,
            ..wanted
        }
    } else {
        wanted
    };
    SHORTCUTS
        .iter()
        .find(|row| row.chord == wanted && fits(row.selection))
        .and_then(|row| match row.status {
            Does(action) => Some(action),
            Selected | Missing(_) | Nothing(_) => None,
        })
}

impl App {
    /// Whether the row of the Edit menu can be used (`EditMenuD.updateSelection`).
    pub fn action_enabled(&self, action: Action) -> bool {
        use crate::selection::SelectedLayer::*;
        let layer = self.selected_layer();
        match action {
            Undo => self.can_undo(),
            Redo => self.wb.can_redo(),
            Copy | Cut | Duplicate | InvertSelection | SelectAncestors | SelectDescendants
            | ToggleVisible | ToggleLabels => layer != NothingSelected,
            // with an axis selected it ends the selection
            Action::Delete => layer != NothingSelected || self.wb.selected.is_some(),
            SelectCurrentLayer => matches!(layer, Layer(_)),
            Paste => self.can_paste(),
            Properties | SelectAll => self.wb.object_ids().next().is_some(),
            _ => true,
        }
    }

    /// Runs the shortcut `chord`; whether it did something.
    pub fn press_shortcut(&mut self, chord: Chord) -> bool {
        let any_selected = self.has_selection();
        let Some(action) = action(chord, any_selected) else {
            return false;
        };
        match action {
            PanView | StretchView => {
                self.key_view = KeyView::of(chord);
                true
            }
            action => self.run_action(action),
        }
    }

    /// Runs an action of the Edit menu or of a shortcut.
    pub fn run_action(&mut self, action: Action) -> bool {
        if !self.action_enabled(action) {
            return false;
        }
        match action {
            Undo => return self.undo(),
            Redo => return self.redo(),
            Copy => return self.copy_selection(),
            Cut => return self.cut_selection(),
            Paste => return self.paste(),
            Duplicate => return self.duplicate_selection(),
            Properties => self.open_selected_properties(),
            SelectAll => self.select_all(None),
            SelectCurrentLayer => self.select_current_layer(),
            SelectDescendants => self.select_descendants(),
            SelectAncestors => self.select_ancestors(),
            InvertSelection => self.invert_selection(),
            ToggleVisible => self.toggle_selection_visible(),
            ToggleLabels => self.toggle_selection_labels(),
            Action::Delete => return self.delete_selection(),
            // The Move tool is on already while an object is dragged or
            // pressed, so Escape changes nothing and the drag goes on.
            Leave if self.drags_object() || self.holds_object() => {}
            Leave => {
                // Abandon a turn and put the object back.
                if self.drag.is_some() {
                    self.cancel_drag();
                } else {
                    self.leave_tool();
                }
            }
            FocusInput => self.focus_input = true,
            NextAlgebraStyle => return self.next_algebra_style(),
            Refresh => self.trace_erasures += 1,
            Recompute => {
                self.wb.recompute_construction();
            }
            DefaultSizes | LargerSizes | BlackWhite => {
                let font = self.wb.font_size();
                let (font, black_white, bold) = match action {
                    DefaultSizes => (12, false, false),
                    LargerSizes => ((font + 4).min(32), false, true),
                    _ => (font, true, true),
                };
                let labels = self.selected_labels();
                if self
                    .wb
                    .change_fonts_and_objects(font, black_white, bold, &labels)
                    .is_err()
                {
                    return false;
                }
            }
            OpenContextMenu => self.context_menu_request = true,
            FocusNextPanel => return self.move_panel_focus(true),
            FocusPreviousPanel => return self.move_panel_focus(false),
            SelectNext => return self.select_next(false),
            SelectPrevious => return self.select_next(true),
            InputDefinition => self.input_definitions(),
            InputValue => return self.input_value(),
            InputLabel => return self.input_label(),
            EditDefinition => {
                let Some(id) = self.first_selected() else {
                    return false;
                };
                return self.start_editing(id);
            }
            StandardView => self.view_request = Some(ViewRequest::Standard),
            ZoomIn => self.key_zoom = Some(crate::camera::KEY_ZOOM_FACTOR),
            ZoomOut => self.key_zoom = Some(1.0 / crate::camera::KEY_ZOOM_FACTOR),
            TogglePanel(panel) => self.toggle_panel(panel),
            NewWindow => self.files.requests.push(Request::NewWindow),
            OpenFile => self.ask_to_save(Next::AskForFiles),
            // GlobalKeyDispatcherD.handleCtrlShiftN leaves the shortcut
            // unhandled when there is more than one document window.
            NextFile if self.files.other_windows > 0 => return false,
            NextFile => self.ask_to_save(Next::NextInFolder),
            CloseAll => self.files.requests.push(Request::CloseAll),
            CloseWindow => self.ask_to_save(Next::Close),
            ToggleSelectionAllowed => self.wb.toggle_selection_allowed(),
            CopyView => {
                // the selection is not drawn into the picture
                self.select_only(None);
                self.copy_view = true;
            }
            // The window knows the path a document is saved to.
            Save | CopyBase64 | PanView | StretchView => return false,
        }
        true
    }

    /// The Algebra view or the CAS view.
    pub fn toggle_cas_view(&mut self) {
        self.show_cas = !self.show_cas || self.protocol_open();
        self.show_protocol(false);
        self.show_spreadsheet = false;
        self.cancel_spreadsheet_range_extension();
        self.cancel_cas_edit();
        self.keyboard.open = false;
    }

    /// The Algebra view or the spreadsheet.
    pub fn toggle_spreadsheet_view(&mut self) {
        self.show_spreadsheet = !self.show_spreadsheet || self.protocol_open();
        self.show_protocol(false);
        self.show_cas = false;
        self.cancel_cas_edit();
        self.cancel_spreadsheet_edit();
        self.keyboard.open = false;
    }

    /// The construction protocol or the Algebra view.
    pub fn toggle_protocol_view(&mut self) {
        let open = self.protocol_open();
        self.show_protocol(!open);
        if open {
            self.show_cas = false;
            self.show_spreadsheet = false;
        }
        self.cancel_cas_edit();
        self.cancel_spreadsheet_edit();
        self.keyboard.open = false;
    }

    /// `GlobalKeyDispatcher.toggleAlgebraStyle`: value, description,
    /// definition, definition and value.
    fn next_algebra_style(&mut self) -> bool {
        let style = Opt::AlgebraStyle;
        let next = (style.code(self.wb.options()) + 1) % 4;
        let changed = self.wb.set_option(style, &next.to_string()).is_ok();
        if changed {
            // the cells follow; they have no definition and value
            let cells = if next == 3 { 0 } else { next };
            self.wb
                .follow_option(Opt::SpreadsheetStyle, &cells.to_string());
        }
        changed
    }

    /// The properties of the selected objects, or of the whole construction
    /// when nothing is selected.
    fn open_selected_properties(&mut self) {
        let mut ids = self.selected_ids();
        if ids.is_empty() {
            ids.extend(self.wb.object_ids().next());
        }
        self.properties = crate::properties::Dialog::open(&self.wb, ids);
    }

    /// F2 (`AlgebraViewD.startEditItem`): the properties of an object the
    /// Algebra view cannot edit, the input row for a free object, the
    /// redefine dialog for the others.
    fn start_editing(&mut self, id: Id) -> bool {
        use geo_kernel::Kind;
        let c = self.wb.construction();
        if matches!(
            c.kind(id),
            Kind::Image | Kind::PenStroke | Kind::Button | Kind::InputBox
        ) {
            self.open_properties(id);
            return self.properties.is_some();
        }
        if c.def(id).is_free() {
            self.edit_point_definition(id);
            if self
                .point_definition_draft
                .as_ref()
                .is_some_and(|draft| draft.point == id)
            {
                return true;
            }
        }
        self.open_redefine(id);
        self.redefine.is_some()
    }

    /// The selected object the keys of one object take.
    fn first_selected(&self) -> Option<Id> {
        self.selected_ids().first().copied()
    }

    /// The axis that is selected alone; it is no object of the construction.
    fn selected_axis(&self) -> Option<Id> {
        let axis = self.wb.selected?;
        self.selected_ids().is_empty().then_some(axis)
    }

    /// What the input row takes for the object
    /// (`getDefinitionForInputBar`): a free object's value, else its
    /// definition as the Algebra view shows it; a form of the journal the
    /// row cannot read (`$point(1, 2)`) gives the value instead.
    fn definition_for_input(&self, id: Id) -> Option<String> {
        let c = self.wb.construction();
        if c.def(id).is_free() {
            if let Some(value) = input_value(c.value(id)) {
                return Some(value);
            }
        }
        let definition = self
            .wb
            .shown_definition(c.label(id))
            .filter(|definition| !definition.contains('$'))
            .or_else(|| self.value_for_input(id))?;
        (definition.len() <= crate::tools::MAX_PLACED_TEXT_CHARS).then_some(definition)
    }

    /// The value of any object as the input row reads it
    /// (`getValueForInputBar`, `toValueString` in the edit template).
    fn value_for_input(&self, id: Id) -> Option<String> {
        use geo_kernel::kernel::text::ValueTemplate;
        let c = self.wb.construction();
        let label = c.label(id);
        let value = input_value(c.value(id))
            .or_else(|| c.template_value_string(id, ValueTemplate::Algebra))
            .or_else(|| {
                (c.kind(id) == geo_kernel::Kind::Text)
                    .then(|| c.text(id).map(str::to_owned))
                    .flatten()
            })
            .or_else(|| {
                self.wb
                    .current_rows()
                    .iter()
                    .find(|row| row.label == label)
                    .and_then(|row| row.value.clone())
            })
            .unwrap_or_else(|| crate::describe::value_text(&c.value(id)));
        (value.len() <= crate::tools::MAX_PLACED_TEXT_CHARS).then_some(value)
    }

    /// F3: the definition of the object goes to the input row, those of
    /// several objects as a list (`copyDefinitionsToInputBarAsList`).
    fn input_definitions(&mut self) {
        let ids = self.selected_ids();
        let input = if let Some(axis) = self.selected_axis() {
            // `getNameAndDefinition` of an object without a definition
            let label = self.wb.construction().label(axis);
            self.value_for_input(axis)
                .map(|value| format!("{label}: {value}"))
        } else if let [id] = ids[..] {
            self.definition_for_input(id)
                .map(|definition| format!("{} = {definition}", self.wb.construction().label(id)))
        } else {
            let mut list = String::from("{");
            for id in ids {
                let Some(definition) = self.definition_for_input(id) else {
                    return;
                };
                if list.len() > 1 {
                    list.push(',');
                }
                list.push_str(&definition);
                if list.len() > crate::tools::MAX_PLACED_TEXT_CHARS {
                    return;
                }
            }
            list.push('}');
            Some(list)
        };
        if let Some(input) = input {
            self.set_input_draft(input);
            self.cursor_request = Some(self.input.chars().count());
            self.input_error = None;
        }
    }

    /// F4: the value of the object goes to the cursor of the input row.
    fn input_value(&mut self) -> bool {
        let value = self
            .first_selected()
            .or_else(|| self.selected_axis())
            .and_then(|id| self.value_for_input(id));
        self.insert_input(value)
    }

    /// F5: the label of the object goes to the cursor of the input row.
    fn input_label(&mut self) -> bool {
        let label = self
            .first_selected()
            .or_else(|| self.selected_axis())
            .map(|id| self.wb.construction().label(id).to_owned());
        self.insert_input(label)
    }

    /// Puts a command at the cursor of the input row, the cursor inside its
    /// brackets.
    pub fn insert_command(&mut self, name: &str) {
        let cursor = self.input_cursor.min(self.input.chars().count());
        let at = self
            .input
            .char_indices()
            .nth(cursor)
            .map_or(self.input.len(), |(at, _)| at);
        let mut input = self.input.clone();
        input.insert_str(at, &format!("{name}[]"));
        self.set_input_draft(input);
        self.input_cursor = cursor + name.chars().count() + 1;
        self.cursor_request = Some(self.input_cursor);
        self.focus_input = true;
    }

    pub(crate) fn insert_input(&mut self, text: Option<String>) -> bool {
        let Some(text) = text else { return false };
        let cursor = self.input_cursor.min(self.input.chars().count());
        let at = self
            .input
            .char_indices()
            .nth(cursor)
            .map_or(self.input.len(), |(at, _)| at);
        let mut input = self.input.clone();
        input.insert_str(at, &format!(" {text} "));
        self.set_input_draft(input);
        self.input_cursor = cursor + text.chars().count() + 2;
        self.cursor_request = Some(self.input_cursor);
        true
    }
}

/// A value the input row reads back as it is.
fn input_value(value: Value) -> Option<String> {
    use crate::describe::exact;
    let finite = |x: f64, y: f64| x.is_finite() && y.is_finite();
    match value {
        Value::Number(n) if n.is_finite() => Some(exact(n)),
        Value::Point { x, y } | Value::Vector { x, y } if finite(x, y) => {
            Some(format!("({}, {})", exact(x), exact(y)))
        }
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
