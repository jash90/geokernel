// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/GuiManagerD.java (loadImage)
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Images from files and from the clipboard.

use super::Workbench;
use crate::labels::{next_label, next_numbered};
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, ImageStyle};
use geo_kernel::script::image;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Kind};
use std::sync::Arc;

impl Workbench {
    /// Places the images one over another between two new points each, as
    /// one undo step. Returns the last image and what could not be placed.
    pub(crate) fn insert_images(
        &mut self,
        images: Vec<Vec<u8>>,
        corners: [(f64, f64); 2],
    ) -> (Option<Id>, Option<String>) {
        self.cancel_tool_use();
        let mut last = None;
        let mut error = None;
        for bytes in images {
            match self.place_image(bytes, corners) {
                Ok(label) => last = Some(label),
                Err(why) => error = error.or(Some(why)),
            }
        }
        self.end_tool_use();
        let id = last.and_then(|label| self.construction.id(&label));
        (id, error)
    }

    fn place_image(&mut self, bytes: Vec<u8>, corners: [(f64, f64); 2]) -> Result<String, String> {
        let c = &self.construction;
        if c.image_asset_count() >= geo_import::export::MAX_INSERTED_IMAGE_ASSETS {
            return Err("too many image assets to save this construction".into());
        }
        let label = next_numbered("pic", |name| {
            c.id(name).is_some() || c.has_image_asset(name)
        });
        let name = Arc::<str>::from(label.as_str());
        let first = next_label(Kind::Point, |label| c.id(label).is_some());
        let second = next_label(Kind::Point, |label| label == first || c.id(label).is_some());
        self.construction.reserve_image_input(bytes.len() as u64)?;
        let asset = self
            .construction
            .decode_image_asset(name.clone(), bytes)?
            .ok_or("image asset name is already in use")?;

        self.begin_tool_use();
        self.log
            .record_saved_property(Property::ImageAsset { name, asset });
        if let Some(tool_use) = &mut self.tool_use {
            tool_use.changed = true;
        }
        let placement = ImagePlacement::World {
            centered: false,
            screen_coords: false,
            corners: [
                Some(ImageCorner::Point(first.as_str())),
                Some(ImageCorner::Point(second.as_str())),
                None,
            ],
        };
        let [(x1, y1), (x2, y2)] = corners;
        self.run_tool_lines(&[
            format!("{first} = ({x1}, {y1})"),
            format!("{second} = ({x2}, {y2})"),
            format!(
                "{label} = {}",
                image::definition(&label, placement, ImageStyle::default())
            ),
        ])?;
        for point in [first, second] {
            if let Some(id) = self.construction.id(&point) {
                let mut style = self.construction.drawing_style(id);
                style.show_label = false;
                style.label_edited = true;
                self.construction.set_drawing_style(id, style);
                self.log.record_saved_property(Property::DrawingStyle {
                    label: point,
                    style,
                });
            }
        }
        Ok(label)
    }
}
