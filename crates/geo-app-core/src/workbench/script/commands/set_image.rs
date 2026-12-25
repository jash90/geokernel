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

/// `ImageManagerD.fillImages`: the pictures a text can name.
const PICTURES: [(&str, &str); 25] = [
    ("pause", "svg/common/pause.svg"),
    ("play", "svg/common/play.svg"),
    ("stop", "svg/common/stop.svg"),
    ("replay", "svg/common/replay.svg"),
    ("skip_next", "svg/common/skip_next.svg"),
    ("skip_previous", "svg/common/skip_previous.svg"),
    ("loop", "svg/common/loop.svg"),
    ("zoom_in", "svg/common/zoom_in.svg"),
    ("zoom_out", "svg/common/zoom_out.svg"),
    ("close", "svg/common/close.svg"),
    ("arrow_up", "svg/common/arrow_upward.svg"),
    ("arrow_down", "svg/common/arrow_downward.svg"),
    ("arrow_back", "svg/common/arrow_backward.svg"),
    ("arrow_forward", "svg/common/arrow_forward.svg"),
    ("fast_forward", "svg/common/fast_forward.svg"),
    ("fast_rewind", "svg/common/fast_rewind.svg"),
    ("zoom_to_fit", "svg/common/zoom_to_fit.svg"),
    ("center_view", "svg/common/center_view.svg"),
    ("help", "svg/common/help.svg"),
    ("settings", "svg/common/settings.svg"),
    ("undo", "svg/common/undo.svg"),
    ("redo", "svg/common/redo.svg"),
    ("remove", "svg/common/remove.svg"),
    ("add", "svg/web/matDesignIcons/av/plusMenu/add.svg"),
    ("check_mark", "svg/common/check_mark.svg"),
];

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
    let Some((_, path)) = PICTURES.iter().find(|(name, _)| *name == text) else {
        return Ok(());
    };
    w.fill_with(id, format!("/org/geogebra/common/icons/{path}"), false)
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
