// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/ScriptInputModel.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The scripts of an object as its properties show and edit them.

use super::{Workbench, CHANGE, CLICK, DRAG_END, UPDATE};
use geo_kernel::kernel::control::GGBSCRIPT;
use geo_kernel::{Id, Kind};

/// The events of an object that may have a script, in the order the
/// properties list them.
pub const EVENTS: [&str; 4] = [CLICK, UPDATE, DRAG_END, CHANGE];

/// The XML name of JavaScript (`ScriptType.JAVASCRIPT`).
pub const JAVASCRIPT: &str = "javascript";

/// The script of an object for an event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectScript<'a> {
    /// GGBScript, the empty text when there is none.
    Ggb(&'a str),
    /// A script in another language, which never runs and is only shown.
    Other(&'a str),
}

impl Workbench {
    /// Whether the properties of `id` offer a script for `event`
    /// (`ScriptInputModel.checkGeos`).
    pub fn offers_script(&self, id: Id, event: &str) -> bool {
        let c = &self.construction;
        if id.index() >= c.len() {
            return false;
        }
        let kind = c.kind(id);
        match event {
            CLICK => self.takes_click_script(id),
            UPDATE => true,
            DRAG_END => {
                kind != Kind::Boolean
                    && (crate::interact::movable(c, id) || c.slider_interval(id).is_some())
            }
            CHANGE => kind == Kind::InputBox,
            _ => false,
        }
    }

    /// `canHaveClickScript`.
    pub(super) fn takes_click_script(&self, id: Id) -> bool {
        !matches!(self.construction.kind(id), Kind::Number | Kind::Boolean)
    }

    /// The script of `label` for `event`.
    pub fn object_script(&self, label: &str, event: &str) -> ObjectScript<'_> {
        let scripts = self.construction.object_scripts(label);
        let of_event = |ggb: bool| {
            scripts
                .iter()
                .find(|script| script.event == event && (script.language == GGBSCRIPT) == ggb)
        };
        match (of_event(true), of_event(false)) {
            (None, Some(other)) => ObjectScript::Other(&other.text),
            (own, _) => ObjectScript::Ggb(own.map_or("", |script| &script.text)),
        }
    }

    /// Makes `text` the script of `label` for `event` in the language the
    /// properties show for it. One undo step; the same text is none.
    pub fn edit_script(&mut self, label: &str, event: &str, text: &str) -> Result<(), String> {
        let javascript = matches!(self.object_script(label, event), ObjectScript::Other(_));
        self.edit_script_as(label, event, text, javascript)
    }

    /// Makes `text` the one script of `label` for `event`, in GGBScript or
    /// JavaScript, as the dialog does (`ScriptInputModel.processInput`): a
    /// new script may have fixed what had blocked the scripts. One undo
    /// step; the same script is none.
    pub fn edit_script_as(
        &mut self,
        label: &str,
        event: &str,
        text: &str,
        javascript: bool,
    ) -> Result<(), String> {
        let unchanged = match self.object_script(label, event) {
            ObjectScript::Other(own) => javascript && own == text,
            ObjectScript::Ggb(own) => own == text && (!javascript || text.is_empty()),
        };
        if unchanged {
            return Ok(());
        }
        self.finish_style_edits();
        self.cancel_tool_use();
        let language = if javascript { JAVASCRIPT } else { GGBSCRIPT };
        self.set_script(label, event, text, language, true)?;
        if event != CLICK {
            self.scripting.block_updates = false;
        }
        Ok(())
    }
}
