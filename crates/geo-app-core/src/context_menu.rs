//! The context menus of the graphics view: the one of the selected objects
//! (`ContextMenuGeoElementD`) and the one of the view
//! (`ContextMenuGraphicsWindowD`). A secondary click opens them, and so do
//! Shift+F10 and the context menu key (`GlobalKeyDispatcher`, `F10`).

use crate::app::{App, ViewRequest};
use crate::properties::Field;
use geo_kernel::kernel::Construction;
use geo_kernel::{Id, Kind};

/// What a context menu is for.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuTarget {
    /// The objects, the first one names the menu.
    Objects(Vec<String>),
    View,
}

/// An open context menu.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenu {
    pub target: MenuTarget,
    /// Where it opens, in points of the window.
    pub at: (f32, f32),
}

/// A row of a context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    ShowObject,
    ShowLabel,
    Trace,
    Animating,
    Auxiliary,
    Fixed,
    CheckboxFixed,
    Rename,
    Delete,
    Properties,
    Axes,
    Grid,
    NavigationBar,
    ShowAllObjects,
    StandardView,
    ViewProperties,
}

impl MenuItem {
    pub fn caption(self) -> &'static str {
        match self {
            Self::ShowObject => "Pokaż obiekt",
            Self::ShowLabel => "Pokaż etykietę",
            Self::Trace => "Pokaż ślad",
            Self::Animating => "Animacja włączona",
            Self::Auxiliary => "Obiekt pomocniczy",
            Self::Fixed => "Zablokuj obiekt",
            Self::CheckboxFixed => Field::CheckboxFixed.label(),
            Self::Rename => "Zmień nazwę",
            Self::Delete => "Usuń",
            Self::Properties => "Właściwości ...",
            Self::Axes => "Osie",
            Self::Grid => "Siatka",
            Self::NavigationBar => "Pasek nawigacji",
            Self::ShowAllObjects => "Pokaż wszystkie obiekty",
            Self::StandardView => "Widok standardowy",
            Self::ViewProperties => "Grafika ...",
        }
    }

    /// The property a checkbox row switches.
    fn field(self) -> Option<Field> {
        Some(match self {
            Self::ShowLabel => Field::ShowLabel,
            Self::Trace => Field::Trace,
            Self::Animating => Field::Animating,
            Self::Auxiliary => Field::Auxiliary,
            _ => return None,
        })
    }
}

/// What the menu locks of `id` (`ContextMenuGeoElementD.addForAllItems`):
/// the place of a slider or a check box, a text, a picture or a control.
/// Other objects have no such row, nor has a hidden slider
/// (`Workbench::lock_field`).
///
/// The reference asks only `isGeoBoolean` for the row of a check box, so a
/// Boolean value with a definition (`r = a > 3`) has it too, though the
/// properties window offers the field to a free one alone
/// (`FixCheckboxModel.isValidAt`, `Field::supports`).
pub fn lock_field(c: &Construction, id: Id) -> Option<Field> {
    if !c.exists(id) {
        return None;
    }
    let field = match c.kind(id) {
        Kind::Text | Kind::Image | Kind::Button | Kind::InputBox => Field::Fixed,
        Kind::Boolean => return Some(Field::CheckboxFixed),
        _ => Field::SliderFixed,
    };
    field.supports(c, id).then_some(field)
}

/// The rename dialog (`RenameInputHandler`).
#[derive(Clone, Debug, PartialEq)]
pub struct RenameDialog {
    pub label: String,
    pub text: String,
    pub error: Option<String>,
}

impl App {
    /// Shift+F10 and the context menu key: the menu of the selected
    /// objects at the first of them, else the menu of the view in its
    /// corner (`GlobalKeyDispatcher.showContextMenu`).
    pub fn open_context_menu_by_key(&mut self, corner: (f32, f32), at_object: Option<(f32, f32)>) {
        let labels = self.selected_labels_in_selection_order();
        self.context_menu = Some(if labels.is_empty() {
            ContextMenu {
                target: MenuTarget::View,
                at: corner,
            }
        } else {
            ContextMenu {
                target: MenuTarget::Objects(labels),
                at: at_object.unwrap_or(corner),
            }
        });
    }

    /// A secondary click (`processRightReleased`): on an object its menu,
    /// with the object selected unless it already is; elsewhere the menu of
    /// the selected objects, or of the view when nothing is selected.
    pub fn open_context_menu_at(&mut self, hit: Option<Id>, at: (f32, f32)) {
        let Some(id) = hit else {
            let labels = self.selected_labels_in_selection_order();
            if !labels.is_empty() {
                self.context_menu = Some(ContextMenu {
                    target: MenuTarget::Objects(labels),
                    at,
                });
                return;
            }
            self.context_menu = Some(ContextMenu {
                target: MenuTarget::View,
                at,
            });
            return;
        };
        if !self.selected_ids().contains(&id) {
            self.select_only(Some(id));
        }
        let labels = self.selected_labels_in_selection_order();
        self.context_menu = Some(ContextMenu {
            target: MenuTarget::Objects(labels),
            at,
        });
    }

    fn selected_labels_in_selection_order(&self) -> Vec<String> {
        let c = self.wb.construction();
        self.selected_ids()
            .into_iter()
            .map(|id| c.label(id).to_owned())
            .collect()
    }

    fn menu_ids(&self) -> Vec<Id> {
        let c = self.wb.construction();
        match self.context_menu.as_ref().map(|menu| &menu.target) {
            Some(MenuTarget::Objects(labels)) => labels.iter().filter_map(|l| c.id(l)).collect(),
            _ => Vec::new(),
        }
    }

    /// The title of the open menu: the type and the name of one object,
    /// "Selection" for several, the name of the view.
    pub fn context_menu_title(&self) -> String {
        let c = self.wb.construction();
        match self.context_menu.as_ref().map(|menu| &menu.target) {
            Some(MenuTarget::View) | None => "Grafika".into(),
            Some(MenuTarget::Objects(_)) => match self.menu_ids()[..] {
                [id] => format!("{} {}", crate::tooltip::type_name(c, id), c.label(id)),
                _ => "Zaznaczenie".into(),
            },
        }
    }

    /// The rows of the open menu, with the state of a checkbox row.
    pub fn context_menu_items(&self) -> Vec<(MenuItem, Option<bool>)> {
        use MenuItem::*;
        let Some(menu) = &self.context_menu else {
            return Vec::new();
        };
        if menu.target == MenuTarget::View {
            return vec![
                (Axes, Some(self.decor.axes)),
                (Grid, Some(self.decor.grid)),
                (NavigationBar, Some(self.navigation_bar())),
                (ShowAllObjects, None),
                (StandardView, None),
                (ViewProperties, None),
            ];
        }
        let ids = self.menu_ids();
        let Some(&first) = ids.first() else {
            return Vec::new();
        };
        let c = self.wb.construction();
        let mut items = Vec::new();
        if let Some(shown) = self.wb.menu_show_flag(first) {
            items.push((ShowObject, Some(shown)));
        }
        for item in [ShowLabel, Trace, Animating, Auxiliary] {
            let field = item.field().expect("a checkbox row");
            // `addForAllItems`: a row when every object has the property
            if ids.iter().all(|&id| field.supports(c, id)) {
                let on = self.wb.property_value(first, field) == "true";
                items.push((item, Some(on)));
            }
        }
        if let Some(field) = self.wb.lock_field(first) {
            let on = self.wb.property_value(first, field) == "true";
            let item = match field {
                Field::CheckboxFixed => CheckboxFixed,
                _ => Fixed,
            };
            items.push((item, Some(on)));
        }
        if ids.len() == 1 {
            items.push((Rename, None));
        }
        items.push((Delete, None));
        items.push((Properties, None));
        items
    }

    /// Runs a row of the open menu and closes it.
    pub fn run_context_item(&mut self, item: MenuItem) {
        use MenuItem::*;
        let ids = self.menu_ids();
        let c = self.wb.construction();
        let labels: Vec<String> = ids.iter().map(|&id| c.label(id).to_owned()).collect();
        if let Some(field) = item.field() {
            if let Some(&first) = ids.first() {
                let on = self.wb.property_value(first, field) == "true";
                let value = if on { "false" } else { "true" };
                // a refused change leaves the objects as they are
                let _ = self.wb.edit_property(&labels, field, value, None);
            }
        }
        match item {
            ShowObject => {
                if let Some(shown) = ids.first().and_then(|&id| self.wb.menu_show_flag(id)) {
                    self.wb.set_menu_visibility(&labels, !shown);
                }
            }
            Fixed | CheckboxFixed => {
                // a refused change leaves the objects as they are
                let _ = self.wb.lock(&ids);
            }
            Rename => {
                if let [label] = &labels[..] {
                    self.rename = Some(RenameDialog {
                        label: label.clone(),
                        text: label.clone(),
                        error: None,
                    });
                }
            }
            Delete => {
                let ids = ids.clone();
                self.select_objects(&ids);
                self.delete_selection();
            }
            Properties => {
                if let Some(&first) = ids.first() {
                    self.select_objects(&ids);
                    self.open_properties(first);
                }
            }
            Axes => self.decor.axes = !self.decor.axes,
            Grid => self.decor.grid = !self.decor.grid,
            NavigationBar => {
                let on = self.navigation_bar();
                self.show_navigation_bar(!on);
            }
            ShowAllObjects => self.view_request = Some(ViewRequest::Fit),
            StandardView => self.view_request = Some(ViewRequest::Standard),
            ViewProperties => {
                self.options = Some(crate::options::Dialog {
                    page: crate::options::Page::Graphics,
                    ..Default::default()
                })
            }
            _ => {}
        }
        self.context_menu = None;
    }

    /// OK of the rename dialog: a refused name keeps it open with the
    /// reason.
    pub fn submit_rename(&mut self) {
        let Some(dialog) = self.rename.as_mut() else {
            return;
        };
        let name = dialog.text.trim().to_owned();
        if name == dialog.label {
            self.rename = None;
            return;
        }
        let label = dialog.label.clone();
        match self.wb.rename_object(&label, &name) {
            Ok(()) => {
                self.rename = None;
                self.prune_property_selection();
            }
            Err(error) => {
                if let Some(dialog) = self.rename.as_mut() {
                    dialog.error = Some(error);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
