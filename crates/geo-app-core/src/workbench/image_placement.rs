// The placement fields follow GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/AbsoluteScreenLocationModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/ImageCornerModel.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/dialog/options/model/CenterImageModel.java
//   source/shared/common/src/main/java/org/geogebra/common/kernel/geos/GeoImage.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The position tab of an image: its place on the screen, its corners and
//! its centre. A change redefines the image, so it is one undo step of the
//! kernel's journal.

use super::*;
use crate::properties::{EditError, Field};
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};

/// The fields that place an image.
pub(crate) fn is_image_field(field: Field) -> bool {
    use Field::*;
    matches!(
        field,
        Absolute
            | PositionX
            | PositionY
            | ImageCorner1
            | ImageCorner2
            | ImageCorner4
            | ImageCenter
            | CenterImage
    )
}

/// The corner a corner field sets: 1, 2 and 4 are the first three
/// (`ImageCornerModel`), the centre takes the first one.
fn corner_index(field: Field) -> usize {
    match field {
        Field::ImageCorner2 => 1,
        Field::ImageCorner4 => 2,
        _ => 0,
    }
}

impl Workbench {
    /// Moves an image's first anchor in the coordinate system of its placement.
    pub(super) fn set_image_coords(&mut self, id: Id, x: f64, y: f64) -> Result<(), String> {
        let c = &self.construction;
        let image = c.image(id).ok_or("the image cannot be moved")?;
        let mut placement = image.placement;
        match &mut placement {
            ImagePlacement::Screen(xy) => *xy = [f64::from(x as i32), f64::from(y as i32)],
            ImagePlacement::World { corners, .. } => {
                if let Some(ImageCorner::Point(point)) = corners[0] {
                    self.move_point(point, x, y);
                    return Ok(());
                }
                corners[0] = Some(ImageCorner::Coordinates([x, y]));
            }
        }
        let line = self.image_placement_definition(id, placement);
        self.define(&line)
    }

    /// The value of a placement field of the image `id`.
    pub(super) fn image_property_value(&self, id: Id, field: Field) -> String {
        let c = &self.construction;
        let Some(image) = c.image(id) else {
            return String::new();
        };
        match (field, image.placement) {
            (Field::Absolute, placement) => {
                matches!(placement, ImagePlacement::Screen(_)).to_string()
            }
            (Field::PositionX | Field::PositionY, ImagePlacement::Screen([x, y])) => {
                if field == Field::PositionX { x } else { y }.to_string()
            }
            (Field::CenterImage, ImagePlacement::World { centered, .. }) => centered.to_string(),
            (_, ImagePlacement::World { corners, .. }) => match corners[corner_index(field)] {
                Some(ImageCorner::Point(point)) => c.label(point).to_owned(),
                Some(ImageCorner::Coordinates([x, y])) => format!("({x}, {y})"),
                None => String::new(),
            },
            _ => String::new(),
        }
    }

    /// The definition of the image `label` with the placement field set to
    /// `raw`, which `view` converts between the screen and the world.
    pub(super) fn image_definition(
        &self,
        label: &str,
        field: Field,
        raw: &str,
        view: Option<&crate::interact::ViewTransform>,
    ) -> Result<String, EditError> {
        use Field::*;
        let invalid = EditError::InvalidValue;
        let c = &self.construction;
        let id = c.id(label).ok_or(EditError::MissingTarget)?;
        let image = c.image(id).ok_or(invalid)?;
        let mut placement = image.placement;
        // the first corner in the world, which a screen place starts from
        let first = || match placement {
            ImagePlacement::World {
                corners: [corner, ..],
                ..
            } => match corner {
                Some(ImageCorner::Point(point)) => match c.value(point) {
                    Value::Point { x, y } => Some([x, y]),
                    _ => None,
                },
                Some(ImageCorner::Coordinates(xy)) => Some(xy),
                None => Some([0.0, 0.0]),
            },
            ImagePlacement::Screen(_) => None,
        };
        let number = || {
            raw.replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 1e9)
                .ok_or(invalid)
        };
        let checked = || raw.parse::<bool>().map_err(|_| invalid);
        match field {
            // `AbsoluteScreenLocationModel.setAbsolute`: the first corner
            // goes to the screen, the other two are dropped
            Absolute if checked()? => {
                let [x, y] = first().ok_or(invalid)?;
                let (x, y) = view.map_or((x, y), |view| view.world_to_screen(x, y));
                placement = ImagePlacement::Screen([x.round(), y.round()]);
            }
            Absolute => {
                let ImagePlacement::Screen([x, y]) = placement else {
                    return Err(invalid);
                };
                let (x, y) = view.map_or((x, y), |view| view.screen_to_world(x, y));
                placement = ImagePlacement::World {
                    corners: [Some(ImageCorner::Coordinates([x, y])), None, None],
                    centered: false,
                    screen_coords: false,
                };
            }
            PositionX | PositionY => {
                let ImagePlacement::Screen(ref mut xy) = placement else {
                    return Err(invalid);
                };
                xy[usize::from(field == PositionY)] = number()?;
            }
            // `GeoImage.center` and `uncenter`: the first corner is the
            // centre, and the others are dropped
            CenterImage => {
                let centered = checked()?;
                let ImagePlacement::World {
                    corners: [first, ..],
                    ..
                } = placement
                else {
                    return Err(invalid);
                };
                placement = ImagePlacement::World {
                    corners: [first, None, None],
                    centered,
                    screen_coords: false,
                };
            }
            _ => {
                let ImagePlacement::World {
                    ref mut corners, ..
                } = placement
                else {
                    return Err(invalid);
                };
                let i = corner_index(field);
                corners[i] = if raw.is_empty() {
                    // the first corner places the image
                    (i != 0).then_some(()).ok_or(invalid)?;
                    None
                } else if let Some(point) = c.id(raw).filter(|&p| c.kind(p) == Kind::Point) {
                    Some(ImageCorner::Point(point))
                } else {
                    let inner = raw
                        .strip_prefix('(')
                        .and_then(|raw| raw.strip_suffix(')'))
                        .ok_or(invalid)?;
                    let (x, y) = inner.split_once(',').ok_or(invalid)?;
                    let coordinate = |v: &str| {
                        v.trim()
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .ok_or(invalid)
                    };
                    Some(ImageCorner::Coordinates([coordinate(x)?, coordinate(y)?]))
                };
            }
        }
        Ok(self.image_placement_definition(id, placement))
    }

    fn image_placement_definition(&self, id: Id, placement: ImagePlacement) -> String {
        let c = &self.construction;
        let image = c.image(id).expect("image placement");
        let label = c.label(id);
        let labels = match placement {
            ImagePlacement::Screen(xy) => ImagePlacement::Screen(xy),
            ImagePlacement::World {
                corners,
                centered,
                screen_coords,
            } => ImagePlacement::World {
                corners: corners.map(|corner| {
                    corner.map(|corner| match corner {
                        ImageCorner::Point(point) => ImageCorner::Point(c.label(point)),
                        ImageCorner::Coordinates(xy) => ImageCorner::Coordinates(xy),
                    })
                }),
                centered,
                screen_coords,
            },
        };
        let definition = geo_kernel::script::image::definition(&image.name, labels, image.style);
        format!("{label} = {definition}")
    }
}
