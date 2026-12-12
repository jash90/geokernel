// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/euclidian/modes/ModeMacro.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Picking the inputs of a custom tool of the document.

use super::{CustomTool, NumberRequest, Outcome, Pick, Tool, ToolState};
use crate::describe::exact;
use geo_kernel::kernel::tools::InputTest;
use geo_kernel::kernel::Kind;
use std::sync::Arc;

impl ToolState {
    /// Makes `tool` the active tool (`ModeMacro.setMode`).
    pub fn set_custom(&mut self, tool: Arc<CustomTool>) {
        self.set_tool(Tool::Custom(tool.uid));
        self.custom = Some(tool);
    }

    /// The active custom tool.
    pub fn custom(&self) -> Option<&Arc<CustomTool>> {
        self.custom
            .as_ref()
            .filter(|tool| self.tool == Tool::Custom(tool.uid))
    }

    /// The name of the active tool.
    pub fn caption(&self) -> &str {
        let custom = self.custom().map(|tool| tool.name.as_str());
        custom.unwrap_or_else(|| self.tool.caption())
    }

    /// The help of the active tool: that of a custom tool is its own.
    pub fn help(&self) -> &str {
        let custom = self.custom().map(|tool| tool.help.as_str());
        custom
            .filter(|help| !help.is_empty())
            .unwrap_or_else(|| self.hint())
    }

    /// What the next input has to be.
    pub fn custom_input(&self) -> Option<InputTest> {
        Some(self.custom()?.inputs.get(self.picks.len())?.test)
    }

    pub(super) fn custom_accepts(&self, kind: Kind) -> bool {
        self.custom_input().is_some_and(|test| test.accepts(kind))
    }

    /// Asks for the next input when it is a number
    /// (`ModeMacro.readNumberOrAngleIfNeeded`).
    pub(super) fn custom_number(&mut self) -> Option<Outcome> {
        let degrees = match self.custom_input()? {
            InputTest::Number => false,
            InputTest::Angle => true,
            _ => return None,
        };
        let request = NumberRequest {
            title: crate::text::tool_caption(self.tool),
            prompt: crate::text::label(if degrees {
                crate::text::Label::AngleInDegrees
            } else {
                crate::text::Label::Numeric
            }),
            default: if degrees { 45.0 } else { 1.0 },
            degrees,
        };
        self.asking = Some(request);
        Some(Outcome::AskNumber(request))
    }

    /// What follows a pick; `None` when no custom tool is active.
    pub(super) fn custom_next(&mut self) -> Option<Outcome> {
        let tool = self.custom()?;
        if self.picks.len() < tool.inputs.len() {
            return Some(self.custom_number().unwrap_or(Outcome::Pending));
        }
        let command = tool.command.clone();
        let picks = std::mem::take(&mut self.picks);
        let labels: Vec<&str> = picks.iter().map(Pick::label).collect();
        let call = format!("{command}({})", labels.join(", "));
        Some(Outcome::Run(vec![call]))
    }

    /// Takes the expression typed for an input, with a literal fallback.
    pub(super) fn custom_value(&mut self, value: f64, angle: bool, text: Option<&str>) -> Outcome {
        let kind = if angle { Kind::Angle } else { Kind::Number };
        let label = if let Some(text) = text {
            text.to_owned()
        } else if angle {
            format!("{}°", exact(value))
        } else {
            exact(value)
        };
        self.picks.push(Pick::Object { label, kind });
        self.custom_next().unwrap_or(Outcome::Ignored)
    }
}

#[cfg(test)]
mod tests;
