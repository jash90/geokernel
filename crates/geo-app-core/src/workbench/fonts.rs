// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/main/GlobalKeyDispatcher.java (changeFontsAndGeoElements)
//   source/shared/common/src/main/java/org/geogebra/common/kernel/ConstructionDefaults.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! Ctrl+1, Ctrl+2 and Ctrl+3: the font size of the window with the sizes of
//! the objects and of the default styles, bold axes and black-white drawing.

use super::*;
use crate::defaults;
use crate::options::Opt;
use crate::properties::{Field, MAX_EDIT_TARGETS};
use geo_import::options::Section;

/// The sizes `ConstructionDefaults` keeps besides its styles: line
/// thickness, point size, size of a dependent point, arc size of an angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DefaultSizes {
    line: i32,
    point: i32,
    dependent_point: i32,
    angle: i32,
}

impl Default for DefaultSizes {
    fn default() -> Self {
        // `EuclidianStyleConstants`
        DefaultSizes {
            line: 5,
            point: 5,
            dependent_point: 4,
            angle: 30,
        }
    }
}

/// `getPointSizeInc`: two for every border of 16, 22 and 28 points crossed.
fn point_size_increment(old: i32, new: i32) -> i32 {
    let (left, right) = (old.min(new), old.max(new));
    let step = if new > old { 1 } else { -1 };
    let crossed = [16, 22, 28]
        .into_iter()
        .filter(|&border| left < border && border <= right)
        .count() as i32;
    crossed * step * 2
}

/// `AXES_BOLD` of the `lineStyle` of the axes.
const AXES_BOLD: i32 = 2;

impl Workbench {
    /// The font size of the window (`App.getFontSize`).
    pub fn font_size(&self) -> i32 {
        i32::from(Opt::FontSize.size(self.options()))
    }

    /// Whether new objects are black and not filled
    /// (`ConstructionDefaults.setBlackWhiteMode`).
    pub fn black_white(&self) -> bool {
        self.black_white
    }

    /// `GlobalKeyDispatcher.changeFontsAndGeoElements`: the axes of both
    /// views bold or not, the sizes of the default styles and of the
    /// objects `labels` (every object when empty) grown with the font, and
    /// with `black_white` every one of them black and not filled. One undo
    /// step.
    pub fn change_fonts_and_objects(
        &mut self,
        font_size: i32,
        black_white: bool,
        axes_bold: bool,
        labels: &[String],
    ) -> Result<(), String> {
        let group = self.begin_group();
        let result = self.change_fonts_in_group(font_size, black_white, axes_bold, labels);
        self.end_group(group);
        result
    }

    fn change_fonts_in_group(
        &mut self,
        font_size: i32,
        black_white: bool,
        axes_bold: bool,
        labels: &[String],
    ) -> Result<(), String> {
        let error = |e: crate::properties::EditError| format!("{e:?}");
        // axes bold or not, in the first and the second view
        let mut options = self.options().clone();
        for section in [Section::View, Section::SecondView] {
            if section == Section::SecondView && options.section(section).is_empty() {
                continue;
            }
            let bits = options
                .get(section, "lineStyle", None, "axes")
                .and_then(|bits| bits.parse::<i32>().ok())
                .unwrap_or(1);
            let bits = if axes_bold {
                bits | AXES_BOLD
            } else {
                bits & !AXES_BOLD
            };
            options.set(section, "lineStyle", None, "axes", Some(bits.to_string()));
        }
        if options != *self.options() {
            let before = self.state(self.copy(&self.log));
            self.take_options_at(options);
            self.record_undo(before);
            self.apply_options();
        }

        let old = self.font_size();
        let angle_increment = font_size - old;
        let increment = point_size_increment(old, font_size);

        // the construction defaults
        let mut sizes = self.default_sizes;
        sizes.line = (sizes.line + increment).max(1);
        sizes.point = (sizes.point + increment).max(1);
        sizes.dependent_point = (sizes.dependent_point + increment).max(1);
        sizes.angle = (sizes.angle + angle_increment).max(1);
        self.default_sizes = sizes;
        self.black_white = black_white;
        // the fields of the window bound the sizes
        let clamp = |field: Field, value: i32| match field.input() {
            crate::properties::Input::Integer(low, high) => value.clamp(low, high),
            _ => value,
        };
        let line = clamp(Field::Thickness, sizes.line).to_string();
        for &(kind, _) in defaults::KINDS {
            if !matches!(kind, defaults::TEXT | defaults::IMAGE) {
                let _ = self.set_default(kind, Field::Thickness, &line);
            }
        }
        for kind in [
            defaults::POINT_FREE,
            defaults::POINT_ON_PATH,
            defaults::POINT_IN_REGION,
            defaults::POINT_COMPLEX,
            defaults::LIST,
        ] {
            let point = clamp(Field::PointSize, sizes.point).to_string();
            let _ = self.set_default(kind, Field::PointSize, &point);
        }
        let dependent = clamp(Field::PointSize, sizes.dependent_point).to_string();
        let _ = self.set_default(defaults::POINT_DEPENDENT, Field::PointSize, &dependent);
        let angle = clamp(Field::AngleRadius, sizes.angle).to_string();
        let _ = self.set_default(defaults::ANGLE, Field::AngleRadius, &angle);

        // the font size of the window, the next one of the menu
        // (`Util.getValidFontSize`)
        let crate::properties::Input::Choice(sizes) = Opt::FontSize.input() else {
            return Err("no font sizes".to_owned());
        };
        let at = sizes
            .iter()
            .position(|size| size.parse::<i32>().is_ok_and(|size| size >= font_size))
            .unwrap_or(sizes.len() - 1);
        self.set_option(Opt::FontSize, &at.to_string())
            .map_err(error)?;

        // the selected objects, or all of them
        let c = &self.construction;
        let ids: Vec<Id> = if labels.is_empty() {
            self.object_ids().collect()
        } else {
            labels.iter().filter_map(|label| c.id(label)).collect()
        };
        let mut edits: BTreeMap<(usize, String), Vec<String>> = BTreeMap::new();
        let fields = [
            Field::Thickness,
            Field::PointSize,
            Field::AngleRadius,
            Field::FillOpacity,
            Field::Color,
        ];
        for id in ids {
            let c = &self.construction;
            let kind = c.kind(id);
            let label = c.label(id).to_owned();
            let supports = |field: Field| field.supports_with(c, None, id);
            let value = |field: Field| self.property_value(id, field).parse::<i32>().ok();
            let mut edit = |field: Field, raw: String| {
                let at = fields.iter().position(|&f| f == field).unwrap_or(0);
                edits.entry((at, raw)).or_default().push(label.clone());
            };
            // a text, an image and a polygon keep their box
            let boxed = matches!(kind, Kind::Text | Kind::Image | Kind::Polygon);
            if !boxed && supports(Field::Thickness) {
                if let Some(thickness) = value(Field::Thickness).filter(|&t| t != 0) {
                    let thickness = clamp(Field::Thickness, (thickness + increment).max(2));
                    edit(Field::Thickness, thickness.to_string());
                }
            }
            if supports(Field::PointSize) {
                if let Some(size) = value(Field::PointSize) {
                    let size = clamp(Field::PointSize, (size + increment).max(2));
                    edit(Field::PointSize, size.to_string());
                }
            }
            if kind == Kind::Angle && supports(Field::AngleRadius) {
                if let Some(size) = value(Field::AngleRadius) {
                    let size = clamp(Field::AngleRadius, (size + angle_increment).max(2));
                    edit(Field::AngleRadius, size.to_string());
                }
            }
            if black_white {
                if supports(Field::FillOpacity) {
                    edit(Field::FillOpacity, "0".to_owned());
                }
                if supports(Field::Color) {
                    edit(Field::Color, "#000000".to_owned());
                }
            }
        }
        for ((at, raw), labels) in edits {
            for chunk in labels.chunks(MAX_EDIT_TARGETS) {
                self.edit_property(chunk, fields[at], &raw, None)
                    .map_err(error)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_larger_font_grows_the_objects() {
        let mut w = Workbench::from_script("A = (1, 2)\nB = (3, 4)\ns = Segment(A, B)").unwrap();
        // a size the menu has not takes the next one (`Util.getValidFontSize`)
        w.change_fonts_and_objects(22, false, true, &[]).unwrap();
        assert_eq!(w.font_size(), 24);
        let c = w.construction();
        let a = c.id("A").unwrap();
        assert_eq!(w.property_value(a, Field::PointSize), "7");
    }

    #[test]
    fn the_point_size_grows_by_two_at_every_border() {
        assert_eq!(point_size_increment(12, 16), 2);
        assert_eq!(point_size_increment(12, 32), 6);
        assert_eq!(point_size_increment(16, 12), -2);
        assert_eq!(point_size_increment(16, 20), 0);
        assert_eq!(point_size_increment(12, 12), 0);
    }
}
