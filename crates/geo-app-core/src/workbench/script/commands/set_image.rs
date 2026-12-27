// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/kernel/scripting/CmdSetImage.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/util/ImageManagerD.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! `SetImage`: the picture that fills an object. No address is ever loaded:
//! a text names one of the pictures of the application, as it does in the
//! desktop application (`ImageManagerD.setImageForFillable`).

use super::{argument_error, count_error, Command};
use crate::workbench::properties::fill_record;
use crate::workbench::script::args::Arg;
use crate::workbench::Workbench;
use geo_kernel::kernel::appearance::{Appearance, FillStyle};
use geo_kernel::Id;

pub(crate) const COMMAND: Command = Command {
    name: "SetImage",
    run: set_image,
};

/// The longest name of a picture a fill keeps.
const MAX_NAME: usize = 4096;

fn set_image(w: &mut Workbench, args: &[&str]) -> Result<(), String> {
    let [target, picture] = args else {
        return Err(count_error("SetImage", "2"));
    };
    let object = w.read(target)?;
    let value = w.read(picture)?;
    let Arg::Object(id) = object else {
        return Err(argument_error(target));
    };
    if !w.takes_fill(id) {
        return Err(argument_error(target));
    }
    if let Arg::Object(source) = value {
        if let Some(image) = w.construction.image(source) {
            let shown = w.construction.appearance(source).fill.as_ref();
            let name = shown
                .and_then(|fill| fill.image.clone())
                .unwrap_or_else(|| image.name.to_string());
            // `CmdSetImage.perform` acts only on a file name that is not empty
            if name.is_empty() {
                return Ok(());
            }
            if name.len() > MAX_NAME {
                return Err("the name of the image is too long".into());
            }
            return w.fill_with(id, name, true);
        }
    }
    let text = value
        .text(&w.construction)
        .ok_or_else(|| argument_error(picture))?;
    let Some(icon) = crate::fill::PRESET_IMAGES
        .iter()
        .find(|icon| icon.name == text)
    else {
        return Ok(());
    };
    w.fill_with(id, icon.path.to_owned(), false)
}

impl Workbench {
    /// Whether a command can fill `id` (`GeoElement.isFillable`).
    pub fn takes_fill(&self, id: Id) -> bool {
        let definition = self.definition(self.construction.label(id));
        crate::fill::takes_fill(&self.construction, id, definition.unwrap_or_default())
    }

    /// `setFillImage` of a picture of the document, which makes it the fill,
    /// or `setImageFileName` of one of the application, which makes the
    /// object opaque and leaves its fill type.
    fn fill_with(&mut self, id: Id, name: String, fills: bool) -> Result<(), String> {
        let saved = self.saved_style(self.construction.label(id));
        let mut record = match crate::fill::fill(&self.construction, saved, id) {
            Some(fill) => fill_record(&fill),
            None => self
                .construction
                .appearance(id)
                .fill
                .clone()
                .unwrap_or_default(),
        };
        record.image = Some(name);
        if fills {
            record.pattern = FillStyle::IMAGE;
        }
        self.edit_appearance(id, |appearance: &mut Appearance| {
            appearance.fill = Some(record);
            if !fills {
                appearance.fill_opacity = Some(1.0);
            }
        })
    }
}
