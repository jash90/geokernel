// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/ToolManagerDialogModel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/Kernel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/MacroManager.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The custom tools of the document.

use super::Workbench;
use crate::toolbar::definition;
use geo_import::tools::draft::Draft;
use geo_kernel::kernel::tools::{Tool, Tools};
use geo_kernel::script::saved::Property;
use geo_kernel::Id;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The number the toolbar of the window has among those of the panels.
const GENERAL: i32 = -1;

/// The mode of the custom tool at a place of the list.
fn mode_of(at: usize) -> i32 {
    definition::FIRST_CUSTOM + i32::try_from(at).unwrap_or(0)
}

fn include_tool(
    tool: &Arc<Tool>,
    tools: &Tools,
    included: &mut BTreeSet<u32>,
    saved: &mut Vec<Arc<Tool>>,
) {
    if !included.insert(tool.uid) {
        return;
    }
    for (_, uid) in &tool.uses {
        if let Some(dependency) = tools.iter().find(|other| other.uid == *uid) {
            include_tool(dependency, tools, included, saved);
        }
    }
    saved.push(tool.clone());
}

impl Workbench {
    pub fn custom_tools(&self) -> &Tools {
        self.construction.tools()
    }

    pub fn custom_tool(&self, command: &str) -> Option<&Arc<Tool>> {
        geo_kernel::kernel::tools::find(self.custom_tools(), command)
    }

    pub fn custom_tool_by_uid(&self, uid: u32) -> Option<Arc<Tool>> {
        self.custom_tools().iter().find(|t| t.uid == uid).cloned()
    }

    /// Takes `tools` as the tools of the document, with calls of renamed
    /// tools renamed in every definition.
    fn replace_custom_tools(&mut self, tools: Vec<Arc<Tool>>) -> Result<(), String> {
        self.finish_style_edits();
        let tools = Tools::new(tools);
        let renamed = self.log.tools.iter().any(|old| {
            tools
                .iter()
                .any(|new| new.uid == old.uid && new.command != old.command)
        });
        if renamed {
            let log = self.copy(&self.log).with_tools(&tools);
            self.restore(log)?;
        }
        self.log.tools = tools.clone();
        self.construction.set_tools(tools);
        self.version += 1;
        Ok(())
    }

    /// Adds the tools of a `.ggt` or `.ggb` file (`MyXMLio` with the macros
    /// kept). Returns the notes of what was left out.
    pub fn open_custom_tools(&mut self, bytes: &[u8]) -> Result<Vec<String>, String> {
        let library =
            geo_import::tools::read(bytes, self.custom_tools()).map_err(|e| e.to_string())?;
        let mut tools = self.custom_tools().to_vec();
        tools.extend(library.tools);
        self.replace_custom_tools(tools)?;
        self.refresh_toolbar();
        Ok(library.notes)
    }

    /// A `.ggt` file with the tools of `commands` and the tools they run
    /// (`ToolManagerDialogModel.getAllTools`).
    pub fn save_custom_tools(&self, commands: &[String]) -> Result<Vec<u8>, String> {
        let tools = self.custom_tools();
        let mut included = BTreeSet::new();
        let mut saved = Vec::new();
        for tool in tools.iter().filter(|tool| commands.contains(&tool.command)) {
            include_tool(tool, tools, &mut included, &mut saved);
        }
        geo_import::export::tools::ggt(&saved).map_err(|e| e.to_string())
    }

    /// Adds one tool; its command must be free.
    pub fn add_custom_tool(&mut self, mut tool: Tool) -> Result<(), String> {
        tool.uid = geo_import::tools::free_uid(self.custom_tools());
        let shown = tool.show_in_toolbar;
        let mut construction = geo_kernel::Construction::new();
        construction.set_tools(self.custom_tools().clone());
        construction.add_tool(Arc::new(tool))?;
        self.replace_custom_tools(construction.tools().to_vec())?;
        if shown {
            let last = self.custom_tools().len() - 1;
            self.change_toolbar(|text| definition::add_mode(text, mode_of(last)));
        }
        Ok(())
    }

    /// Changes the definition of the window, if the document has one.
    fn change_toolbar(&mut self, change: impl FnOnce(&str) -> String) {
        let mut toolbars = self.toolbars().clone();
        if let Some(changed) = toolbars.general().map(change) {
            // one that is too long stays as it was
            if changed.len() <= geo_import::toolbar::MAX_DEFINITION {
                toolbars.set_general(Some(&changed));
                self.set_toolbars(toolbars);
            }
        }
    }

    /// The custom tools as the toolbar sees them.
    pub fn toolbar_customs(&self) -> Vec<definition::Custom> {
        let tools = self.custom_tools().iter().enumerate();
        tools
            .map(|(at, tool)| definition::Custom {
                mode: mode_of(at),
                shown: tool.show_in_toolbar,
                view: tool.view,
            })
            .collect()
    }

    /// Puts the custom tools into the definition that it misses. The window
    /// itself is no view they can be of.
    fn refresh_toolbar(&mut self) {
        let customs = self.toolbar_customs();
        self.change_toolbar(|text| definition::refresh(text, &customs, GENERAL));
    }

    /// The objects a new tool can be made of.
    pub fn tool_draft(&self) -> Result<Draft, String> {
        // A lost root stops a save, not a tool.
        let bytes = self.export_ggb(None).or_else(|error| error.file())?;
        Draft::read(&bytes).map_err(|e| e.to_string())
    }

    /// `ToolCreationDialogModel.overwriteMacro`: puts `tool` in the place of
    /// the tool that has its command. Returns whether the two take the same
    /// inputs and make the same outputs; objects made with the tool follow.
    pub fn overwrite_custom_tool(&mut self, mut tool: Tool) -> Result<bool, String> {
        let mut tools = self.custom_tools().to_vec();
        let lower = tool.command.to_lowercase();
        let at = tools
            .iter()
            .position(|other| other.command.to_lowercase() == lower)
            .ok_or_else(|| format!("unknown tool `{}`", tool.command))?;
        let old = &tools[at];
        let compatible = old.inputs.len() == tool.inputs.len()
            && old.outputs.len() == tool.outputs.len()
            && old
                .inputs
                .iter()
                .zip(&tool.inputs)
                .all(|(a, b)| a.test == b.test)
            && old
                .outputs
                .iter()
                .zip(&tool.outputs)
                .all(|(a, b)| a.type_name == b.type_name);
        if !compatible {
            return Ok(false);
        }
        tool.uid = old.uid;
        tool.command.clone_from(&old.command);
        if tool.uses.iter().any(|(_, uid)| *uid >= tool.uid) {
            return Err(format!("`{}` would run itself", tool.command));
        }
        tools[at] = Arc::new(tool);
        let shared = Tools::new(tools.clone());
        let log = self.copy(&self.log).with_tools(&shared);
        self.restore(log)?;
        self.replace_custom_tools(tools)?;
        Ok(true)
    }

    /// Gives a new object made by a tool the style it has in the tool.
    /// Returns whether a tool made it, so it takes no default style.
    pub(super) fn style_tool_output(&mut self, id: Id, layer: i32) -> bool {
        let c = &self.construction;
        let Some(at) = c
            .tool_outputs(id)
            .and_then(|ids| ids.iter().position(|&output| output == id))
        else {
            return false;
        };
        let source = c.construction_source(id).unwrap_or_default();
        let command = source.split('(').next().unwrap_or_default();
        let Some(tool) = self.custom_tool(command) else {
            return false;
        };
        let style = geo_import::tools::output_styles(tool)
            .into_iter()
            .nth(at)
            .flatten();
        if let Some(mut style) = style {
            let label = self.construction.label(id).to_owned();
            let mut drawn = self.construction.drawing_style(id);
            style.layer = Some(drawn.layer);
            drawn.show_label = style.show_label.unwrap_or(drawn.show_label);
            if let Some(thickness) = style.line.as_ref().and_then(|line| line.thickness) {
                drawn.line_thickness = thickness.clamp(0, 13);
            }
            if drawn != self.construction.drawing_style(id) {
                self.construction.set_drawing_style(id, drawn);
                let label = label.clone();
                self.log.record_saved_property(Property::DrawingStyle {
                    label,
                    style: drawn,
                });
            }
            Arc::make_mut(&mut self.file_object_styles).insert(label.into(), Arc::new(style));
        }
        if layer > 0 {
            self.style_property(id, crate::properties::Field::Layer, &layer.to_string());
        }
        true
    }

    /// The objects `tool` made (`Macro.getDependentGeos`).
    pub fn custom_tool_objects(&self, tool: &Tool) -> Vec<Id> {
        self.log
            .entries()
            .filter(|entry| {
                geo_kernel::script::tools::calls_tool(entry.rhs(), &tool.command)
                    || entry.labels.is_empty()
                        && geo_kernel::script::tools::calls_tool(&entry.line, &tool.command)
            })
            .flat_map(|entry| &entry.labels)
            .filter_map(|label| self.construction.id(label))
            .collect()
    }

    /// Whether an object or another tool was made with `tool`
    /// (`Macro.isUsed`).
    pub fn custom_tool_used(&self, tool: &Tool) -> bool {
        self.used_by_removed_tools.contains(&tool.uid)
            || self
                .custom_tools()
                .iter()
                .any(|other| other.uses.iter().any(|(_, uid)| *uid == tool.uid))
            || !self.custom_tool_objects(tool).is_empty()
    }

    /// `deleteTools`: deletes the tools no object was made with, and returns
    /// the others. A deletion ends the history, so undo can not go back to
    /// where a deleted tool was used.
    pub fn delete_custom_tools(&mut self, commands: &[String]) -> Vec<Arc<Tool>> {
        let mut tools = self.custom_tools().to_vec();
        let mut used_by_removed_tools = self.used_by_removed_tools.clone();
        let mut used = Vec::new();
        let mut deleted = Vec::new();
        for command in commands {
            let Some(at) = tools
                .iter()
                .position(|tool| tool.command.eq_ignore_ascii_case(command))
            else {
                continue;
            };
            let uid = tools[at].uid;
            let in_tools = used_by_removed_tools.contains(&uid)
                || tools
                    .iter()
                    .any(|other| other.uses.iter().any(|(_, used)| *used == uid));
            if in_tools || !self.custom_tool_objects(&tools[at]).is_empty() {
                used.push(tools[at].clone());
            } else {
                // MacroManager removes the tool from its list. Its
                // algorithms remain registered with the tools they use.
                let removed = tools.remove(at);
                used_by_removed_tools.extend(removed.uses.iter().map(|(_, uid)| *uid));
                // the place it had after the ones before it were gone
                deleted.push(at);
            }
        }
        if !deleted.is_empty() && self.replace_custom_tools(tools).is_ok() {
            self.used_by_removed_tools = used_by_removed_tools;
            self.undo.clear();
            self.step_decor = None;
            for at in deleted {
                self.change_toolbar(|text| definition::remove_mode(text, mode_of(at)));
            }
            self.refresh_toolbar();
        }
        used
    }

    /// Changes the texts of a tool; the command must stay free
    /// (`setMacroCommandName`).
    pub fn edit_custom_tool(
        &mut self,
        command: &str,
        edit: impl FnOnce(&mut Tool),
    ) -> Result<(), String> {
        let mut tools = self.custom_tools().to_vec();
        let at = tools
            .iter()
            .position(|tool| tool.command == command)
            .ok_or_else(|| format!("unknown tool `{command}`"))?;
        let mut tool = (*tools[at]).clone();
        edit(&mut tool);
        tool.uid = tools[at].uid;
        if !geo_import::tools::is_command(&tool.command) {
            return Err(format!("`{}` is not a command name", tool.command));
        }
        let lower = tool.command.to_lowercase();
        let taken = tools
            .iter()
            .enumerate()
            .any(|(i, other)| i != at && other.command.to_lowercase() == lower);
        if taken {
            return Err(format!("`{}` is the name of another tool", tool.command));
        }
        let (from, to) = (tools[at].command.clone(), tool.command.clone());
        if from != to {
            // the reference leaves the old name in the saved construction of
            // a tool that runs this one, which it can not read again
            let uid = tool.uid;
            for other in &mut tools {
                if other.uses.iter().any(|(_, used)| *used == uid) {
                    let mut changed = (**other).clone();
                    changed.xml = geo_import::tools::renamed_in(&other.xml, &from, &to).into();
                    *other = Arc::new(changed);
                }
            }
        }
        let (was, shown) = (tools[at].show_in_toolbar, tool.show_in_toolbar);
        tools[at] = Arc::new(tool);
        self.replace_custom_tools(tools)?;
        if was && !shown {
            self.change_toolbar(|text| definition::remove_mode(text, mode_of(at)));
        } else if shown && !was {
            self.refresh_toolbar();
        }
        Ok(())
    }

    /// Moves the tools `commands` one place up or down the list
    /// (`ToolManagerDialogD.moveMacros`).
    pub fn move_custom_tools(&mut self, commands: &[String], up: bool) -> Result<(), String> {
        let mut tools = self.custom_tools().to_vec();
        let selected = |tool: &Tool| commands.contains(&tool.command);
        let count = tools.len();
        let order: Vec<usize> = if up {
            (1..count).collect()
        } else {
            (0..count.saturating_sub(1)).rev().collect()
        };
        for at in order {
            let other = if up { at - 1 } else { at + 1 };
            if selected(&tools[at]) && !selected(&tools[other]) {
                tools.swap(at, other);
            }
        }
        self.replace_custom_tools(tools)
    }
}
