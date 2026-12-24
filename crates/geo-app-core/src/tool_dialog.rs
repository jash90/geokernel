// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/ToolCreationDialogModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/ToolManagerDialogModel.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/ToolNameIconPanelD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The state of the dialogs that make and manage custom tools.

use crate::app::App;
use crate::protocol;
use crate::selection::compare_labels;
use crate::tools::Tool;
use geo_import::tools::draft::{Draft, DraftError, Texts};
use geo_import::tools::is_command;
use geo_kernel::kernel::tools::{find, Tool as CustomTool};
use geo_kernel::Construction;
use std::collections::BTreeSet;

/// The longest `.ggt` file.
pub use geo_import::tools::MAX_BYTES;

pub enum Dialog {
    Create(Box<Creation>),
    Manage(Box<Manager>),
    Toolbar(Box<crate::toolbar::customize::Customize>),
}

/// Making a tool of the objects of the document.
pub struct Creation {
    draft: Draft,
    /// Labels with the text that names them, in the order of the texts.
    objects: Vec<(String, String)>,
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub texts: Texts,
    /// The command was typed, so it does not follow the name.
    pub own_command: bool,
    pub icon_path: String,
    /// The tool of this command is to be replaced.
    pub replaces: Option<Box<CustomTool>>,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct Manager {
    /// The commands of the selected tools.
    pub selected: BTreeSet<String>,
    /// The texts being edited, with the command they belong to.
    pub edited: Option<(String, Texts)>,
    pub path: String,
    pub error: Option<String>,
    /// The selected tools are to be deleted.
    pub deletes: bool,
}

/// What making a tool came to.
#[derive(Debug, PartialEq)]
pub enum Made {
    Done,
    /// A tool has the command: see [`Creation::replaces`].
    Asks,
    Failed,
}

impl Creation {
    /// Fails, with the reason, when the document has no file to read a tool from.
    pub fn new(app: &App) -> Result<Self, String> {
        let draft = app.wb.tool_draft()?;
        let c = app.wb.construction();
        let mut objects: Vec<(String, String)> = draft
            .labels()
            .map(|label| (label.to_owned(), described(c, label)))
            .collect();
        objects.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| compare_labels(&a.0, &b.0)));
        let name = format!("Narzędzie{}", app.wb.custom_tools().len() + 1);
        let mut creation = Self {
            draft,
            objects,
            inputs: Vec::new(),
            outputs: Vec::new(),
            texts: Texts {
                command: name.clone(),
                name,
                show_in_toolbar: true,
                ..Texts::default()
            },
            own_command: false,
            icon_path: String::new(),
            replaces: None,
            error: None,
        };
        for label in app.selected_labels() {
            creation.add_output(&label);
        }
        creation.propose_inputs();
        Ok(creation)
    }

    /// The objects that can be inputs and are not.
    pub fn offered_inputs(&self) -> impl Iterator<Item = &(String, String)> {
        self.objects
            .iter()
            .filter(|(label, _)| self.draft.has_children(label) && !self.inputs.contains(label))
    }

    /// The objects that can be outputs and are not.
    pub fn offered_outputs(&self) -> impl Iterator<Item = &(String, String)> {
        self.objects
            .iter()
            .filter(|(label, _)| self.draft.is_dependent(label) && !self.outputs.contains(label))
    }

    /// The text that names an object.
    pub fn described(&self, label: &str) -> &str {
        let object = self.objects.iter().find(|(known, _)| known == label);
        object.map_or("", |(_, text)| text)
    }

    pub fn add_output(&mut self, label: &str) {
        if self.draft.is_dependent(label) && !self.outputs.iter().any(|l| l == label) {
            self.outputs.push(label.to_owned());
        }
    }

    pub fn add_input(&mut self, label: &str) {
        if self.draft.has_children(label) && !self.inputs.iter().any(|l| l == label) {
            self.inputs.push(label.to_owned());
        }
    }

    /// `updateInputList`: proposes inputs while there are none.
    pub fn propose_inputs(&mut self) {
        if self.inputs.is_empty() {
            self.inputs = self.draft.default_inputs(&self.outputs);
        }
    }

    /// The command follows the name until it is typed itself
    /// (`ToolNameIconPanelD.updateCmdName`).
    pub fn name_changed(&mut self) {
        if !self.own_command {
            let name: String = self.texts.name.split_whitespace().collect();
            if is_command(&name) {
                self.texts.command = name;
            }
        }
    }

    /// Makes the tool and puts it into the document
    /// (`ToolCreationDialogModel.createTool` and `finish`).
    pub fn finish(&mut self, app: &mut App) -> Made {
        self.error = None;
        self.texts.command = self.texts.command.split_whitespace().collect();
        if self.texts.name.trim().is_empty() {
            self.texts.name.clone_from(&self.texts.command);
        }
        let tools = app.wb.custom_tools();
        let tool = match self
            .draft
            .create(&self.inputs, &self.outputs, &self.texts, tools)
        {
            Ok(tool) => tool,
            Err(why) => {
                self.error = Some(match why {
                    DraftError::NotDependent(label) => format!(
                        "Nie można utworzyć narzędzia: obiekt wyjściowy nie zależy od obiektów wejściowych: {}",
                        self.described(&label)
                    ),
                    DraftError::Failed(why) => format!(
                        "Nie można utworzyć narzędzia: {}",
                        crate::errors::polish(&why)
                    ),
                });
                return Made::Failed;
            }
        };
        if find(tools, &tool.command).is_some() {
            self.replaces = Some(Box::new(tool));
            return Made::Asks;
        }
        let shown = tool.show_in_toolbar;
        if let Err(why) = app.wb.add_custom_tool(tool) {
            self.error = Some(crate::errors::polish(&why));
            return Made::Failed;
        }
        if let Some(tool) = app.wb.custom_tools().last().filter(|_| shown) {
            let uid = tool.uid;
            app.select_tool(Tool::Custom(uid));
        }
        Made::Done
    }

    /// Replaces the tool the document has under the command.
    pub fn replace(&mut self, app: &mut App) -> Made {
        let Some(tool) = self.replaces.take() else {
            return Made::Failed;
        };
        match app.wb.overwrite_custom_tool(*tool) {
            Ok(true) => return Made::Done,
            Ok(false) => {
                self.error = Some("Nowe narzędzie nie pasuje do dotychczasowego.".into());
            }
            Err(why) => self.error = Some(crate::errors::polish(&why)),
        }
        Made::Failed
    }
}

fn described(c: &Construction, label: &str) -> String {
    c.id(label)
        .map_or_else(|| label.to_owned(), |id| protocol::name(c, id))
}

impl Manager {
    pub fn commands(&self) -> Vec<String> {
        self.selected.iter().cloned().collect()
    }

    /// Selects one tool and edits its texts.
    pub fn select(&mut self, tool: &CustomTool, also: bool) {
        if !also {
            self.selected.clear();
        }
        if also && self.selected.remove(&tool.command) {
            return;
        }
        self.selected.insert(tool.command.clone());
        let texts = Texts {
            command: tool.command.clone(),
            name: tool.name.clone(),
            help: tool.help.clone(),
            icon: tool.icon.clone(),
            icon_data: tool.icon_data.clone(),
            show_in_toolbar: tool.show_in_toolbar,
        };
        self.edited = Some((tool.command.clone(), texts));
    }

    /// Takes over the edited texts.
    pub fn apply(&mut self, app: &mut App) {
        let Some((command, texts)) = self.edited.clone() else {
            return;
        };
        let result = app.wb.edit_custom_tool(&command, |tool| {
            tool.command = texts.command.split_whitespace().collect();
            tool.name.clone_from(&texts.name);
            tool.help.clone_from(&texts.help);
            tool.show_in_toolbar = texts.show_in_toolbar;
            tool.icon.clone_from(&texts.icon);
            tool.icon_data = texts.icon_data.clone();
        });
        match result {
            Ok(()) => {
                self.error = None;
                let new: String = texts.command.split_whitespace().collect();
                if self.selected.remove(&command) {
                    self.selected.insert(new.clone());
                }
                self.edited = Some((new, texts));
            }
            Err(why) => self.error = Some(crate::errors::polish(&why)),
        }
    }

    /// `deleteTools`: deletes the selected tools nothing was made with. The
    /// objects made with the others are selected.
    pub fn delete(&mut self, app: &mut App) {
        self.deletes = false;
        let used = app.wb.delete_custom_tools(&self.commands());
        app.select_only(None);
        self.error = None;
        for tool in &used {
            let text = self
                .error
                .get_or_insert_with(|| "Nie można usunąć używanych narzędzi:".into());
            text.push_str(&format!("\n{}: {}", tool.name, tool.needed_types()));
            let ids = app.wb.custom_tool_objects(tool);
            let labels: Vec<String> = ids
                .iter()
                .map(|&id| app.wb.construction().label(id).to_owned())
                .collect();
            app.property_selection.extend(labels);
        }
        self.selected = used.iter().map(|tool| tool.command.clone()).collect();
        self.edited = None;
        if let Tool::Custom(uid) = app.tool.tool() {
            if app.wb.custom_tool_by_uid(uid).is_none() {
                app.select_tool(Tool::Move);
            }
        }
    }

    pub fn shift(&mut self, app: &mut App, up: bool) {
        if let Err(why) = app.wb.move_custom_tools(&self.commands(), up) {
            self.error = Some(crate::errors::polish(&why));
        }
    }

    /// The bytes of a `.ggt` file with the selected tools.
    pub fn save(&mut self, app: &App) -> Option<Vec<u8>> {
        match app.wb.save_custom_tools(&self.commands()) {
            Ok(bytes) => Some(bytes),
            Err(why) => {
                self.error = Some(why);
                None
            }
        }
    }

    /// Adds the tools of a file to the document.
    pub fn open(&mut self, app: &mut App, bytes: &[u8]) {
        match app.wb.open_custom_tools(bytes) {
            Ok(notes) if notes.is_empty() => self.error = None,
            Ok(notes) => self.error = Some(notes.join("\n")),
            Err(why) => self.error = Some(crate::errors::polish(&why)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workbench::Workbench;

    fn app(lines: &[&str], selected: &str) -> App {
        let mut wb = Workbench::default();
        for line in lines {
            wb.run_line(line).unwrap();
        }
        let mut app = App::new(wb, None);
        let id = app.wb.construction().id(selected);
        app.select_only(id);
        app
    }

    const LINES: [&str; 3] = ["A = (1, 2)", "B = (3, 4)", "M = Midpoint(A, B)"];

    fn make(app: &mut App, name: &str) {
        let mut creation = Creation::new(app).unwrap();
        creation.texts.name = name.into();
        creation.name_changed();
        assert_eq!(creation.finish(app), Made::Done, "{:?}", creation.error);
    }

    #[test]
    fn the_selection_and_its_free_parents_are_proposed() {
        let mut app = app(&LINES, "M");
        let mut creation = Creation::new(&app).unwrap();
        assert_eq!(creation.outputs, ["M"]);
        assert_eq!(creation.inputs, ["A", "B"]);
        assert_eq!(creation.offered_outputs().count(), 0);
        assert!(creation.described("M").contains('M'));
        creation.texts.name = "My middle".into();
        creation.name_changed();
        assert_eq!(creation.texts.command, "Mymiddle");
        assert_eq!(creation.finish(&mut app), Made::Done);
        let uid = app.wb.custom_tools()[0].uid;
        assert_eq!(app.tool.tool(), Tool::Custom(uid));
        app.wb.run_line("N = Mymiddle((0, 0), (2, 0))").unwrap();
    }

    #[test]
    fn the_proposed_name_makes_a_command() {
        let mut app = app(&LINES, "M");
        assert_eq!(Creation::new(&app).unwrap().finish(&mut app), Made::Done);
        let command = app.wb.custom_tools()[0].command.clone();
        app.wb.run_line(&format!("N = {command}(A, M)")).unwrap();
        let bytes = app.wb.export_ggb(None).unwrap();
        let mut again = Workbench::default();
        again.load_bytes(&bytes, "again.ggb").unwrap();
        assert_eq!(again.custom_tools()[0].command, command);
        let c = again.construction();
        let made = c.value(c.id("N").unwrap());
        // half way between (1, 2) and (2, 3)
        assert_eq!(made, geo_kernel::Value::Point { x: 1.5, y: 2.5 });
    }

    #[test]
    fn a_tool_is_replaced_after_the_question() {
        let mut app = app(&LINES, "M");
        make(&mut app, "Mid");
        let mut creation = Creation::new(&app).unwrap();
        creation.texts.name = "Other name".into();
        creation.texts.command = "Mid".into();
        assert_eq!(creation.finish(&mut app), Made::Asks);
        assert_eq!(app.wb.custom_tools()[0].name, "Mid");
        assert_eq!(creation.replace(&mut app), Made::Done);
        assert_eq!(app.wb.custom_tools().len(), 1);
        assert_eq!(app.wb.custom_tools()[0].name, "Other name");
    }

    #[test]
    fn an_output_without_the_inputs_is_refused() {
        let mut app = app(
            &[&LINES[..], &["C = (0, 0)", "d = Segment(B, C)"]].concat(),
            "M",
        );
        let mut creation = Creation::new(&app).unwrap();
        creation.inputs.clear();
        creation.add_input("C");
        assert_eq!(creation.finish(&mut app), Made::Failed);
        assert!(creation.error.as_ref().unwrap().contains('M'));
        assert!(app.wb.custom_tools().is_empty());
    }

    #[test]
    fn tools_are_renamed_moved_saved_and_deleted() {
        let mut app = app(&LINES, "M");
        make(&mut app, "First");
        make(&mut app, "Second");
        app.wb.run_line("N = First(A, M)").unwrap();

        let mut manager = Manager::default();
        let first = app.wb.custom_tools()[0].clone();
        manager.select(&first, false);
        manager.edited.as_mut().unwrap().1.command = "Renamed".into();
        manager.apply(&mut app);
        assert_eq!(manager.error, None);
        assert_eq!(app.wb.custom_tools()[0].command, "Renamed");
        assert_eq!(manager.commands(), ["Renamed"]);
        manager.edited.as_mut().unwrap().1.command = "Second".into();
        manager.apply(&mut app);
        assert!(manager.error.is_some());

        manager.shift(&mut app, false);
        assert_eq!(app.wb.custom_tools()[1].command, "Renamed");
        let bytes = manager.save(&app).unwrap();

        manager.delete(&mut app);
        assert!(manager.error.as_ref().unwrap().contains("First"));
        assert_eq!(app.wb.custom_tools().len(), 2);
        assert_eq!(app.selected_labels(), ["N"]);

        let mut other = App::new(Workbench::default(), None);
        Manager::default().open(&mut other, &bytes);
        assert_eq!(other.wb.custom_tools().len(), 1);
        assert_eq!(other.wb.custom_tools()[0].command, "Renamed");
    }

    #[test]
    fn a_document_without_tools_saves_as_before() {
        let mut app = app(&LINES, "M");
        let before = app.wb.export_ggb(None).unwrap();
        make(&mut app, "Mid");
        assert_ne!(app.wb.export_ggb(None).unwrap(), before);
        assert!(app.wb.delete_custom_tools(&["Mid".into()]).is_empty());
        assert_eq!(app.wb.export_ggb(None).unwrap(), before);
    }

    #[test]
    fn a_saved_tool_brings_the_tools_it_runs() {
        let mut app = app(&LINES, "M");
        make(&mut app, "Inner");
        app.wb.run_line("P = Inner(A, M)").unwrap();
        let id = app.wb.construction().id("P");
        app.select_only(id);
        make(&mut app, "Outer");
        let mut manager = Manager::default();
        let outer = app.wb.custom_tools()[1].clone();
        manager.select(&outer, false);
        // the tool it runs stays before it
        manager.shift(&mut app, true);
        let bytes = manager.save(&app).unwrap();
        let mut other = App::new(Workbench::default(), None);
        Manager::default().open(&mut other, &bytes);
        let commands: Vec<_> = other.wb.custom_tools().iter().map(|t| &t.command).collect();
        assert_eq!(commands, ["Inner", "Outer"]);
    }
}
