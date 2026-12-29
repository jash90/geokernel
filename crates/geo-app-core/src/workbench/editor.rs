use super::Workbench;
use crate::editor::ImageRequest;
use crate::labels::{next_label, next_numbered};
use geo_kernel::algo::stroke::{StrokeData, StrokePoint};
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, ImageStyle};
use geo_kernel::script::image;
use geo_kernel::script::saved::Property;
use geo_kernel::{Id, Kind, Value};
use std::sync::Arc;

impl Workbench {
    /// Adds the subpath a gesture of the pen drew, as it is: `path` holds the
    /// points `GeoLocusStroke.appendPointArray` makes of the pen's samples,
    /// which are not smoothed a second time. Records its own undo step and
    /// returns false when this gesture needs a fresh pen object.
    ///
    /// Nothing is put between the stroke and the path or after it. The
    /// reference (112919f) appends the points of the next gesture to the
    /// list of the same `GeoLocusStroke`: `addSegment` adds a move and a line
    /// for a short gesture and no break, so a second short gesture follows
    /// the line of the first at once, and a long one brings the break that
    /// ends it in `path`. Measured there with the mouse, short-short saves 4
    /// points, short-long 2 + 7 and long-short 7 + 2. The breaks before a
    /// move and at the end are those of the file reader, after a reopen.
    pub fn extend_pen_path(&mut self, id: Id, path: &[StrokePoint]) -> bool {
        // Every gesture writes another undo state, including the full outline.
        const MAX_GROUPED_POINTS: usize = 4096;
        if id.index() >= self.construction.len()
            || !self.construction.at_last_step()
            || path.is_empty()
            || !matches!(self.construction.def(id), geo_kernel::Def::PenStroke)
        {
            return false;
        }
        let Some(current) = self.construction.stroke(id).filter(|s| s.defined) else {
            return false;
        };
        if current.points.len() + path.len() + 2 > MAX_GROUPED_POINTS {
            return false;
        }
        let mut points = current.points.as_ref().clone();
        points.extend_from_slice(path);
        self.replace_pen_stroke(
            id,
            StrokeData {
                points: Arc::new(points),
                defined: true,
            },
        )
    }

    /// Makes `stroke` the outline of the pen object `id`, in the journal and
    /// in the construction, as one undo step.
    fn replace_pen_stroke(&mut self, id: Id, stroke: StrokeData) -> bool {
        let label = self.construction.label(id).to_owned();
        let definition = geo_kernel::algo::stroke::saved_definition(&stroke);
        self.finish_style_edits();
        let line = format!("{label} = {definition}");
        let Some(next) = self.log.repositioned([(label, line)].into()) else {
            return false;
        };
        let before = self.stroke_place(id);
        self.note_change();
        self.log = next;
        self.construction.set_pen_stroke(id, stroke);
        self.version += 1;
        if let Some(before) = before {
            self.store_stroke(id, before);
        }
        // `EuclidianPen.addPointsToPolyLine` ends with `updateRepaint`
        self.fire_update_in_last_step(id);
        true
    }

    pub fn recognize_stroke(
        &mut self,
        points: &[(f64, f64)],
        view: &crate::interact::ViewTransform,
        function_only: bool,
    ) -> Result<Option<Id>, String> {
        let Some((lines, hidden)) = crate::tools::freehand::recognize(
            &self.construction,
            points,
            view,
            function_only,
            &mut self.freehand_edges,
        ) else {
            return Ok(None);
        };
        self.run_tool_lines(&lines)?;
        for label in hidden {
            self.log.hidden.insert(label);
        }
        self.end_tool_use();
        Ok(self.construction().ids().last())
    }

    /// Drops the straight pieces kept from earlier freehand strokes.
    pub(crate) fn forget_freehand_edges(&mut self) {
        self.freehand_edges = Default::default();
    }

    pub(crate) fn insert_image(
        &mut self,
        request: &ImageRequest,
        bytes: Vec<u8>,
    ) -> Result<Id, String> {
        let c = self.construction();
        if c.image_asset_count() >= geo_import::export::MAX_INSERTED_IMAGE_ASSETS {
            return Err("too many image assets to save this construction".into());
        }
        let label = next_numbered("pic", |name| {
            c.id(name).is_some() || c.has_image_asset(name)
        });
        let name = Arc::<str>::from(label.as_str());
        let mut lines = Vec::new();
        let point = |label: &String| match c.id(label).map(|id| c.value(id)) {
            Some(Value::Point { x, y }) => Ok((x, y)),
            _ => Err("image corner is unavailable".to_owned()),
        };
        let corners: Vec<(String, (f64, f64))> = request
            .corners
            .iter()
            .map(|label| Ok((label.clone(), point(label)?)))
            .collect::<Result<_, String>>()?;
        let (first, (x, y)) = match corners.first() {
            Some(first) => first.clone(),
            None => {
                let (x, y) = request.at;
                let label = next_label(Kind::Point, |label| c.id(label).is_some());
                lines.push(format!("{label} = ({x}, {y})"));
                (label, (x, y))
            }
        };
        self.construction.reserve_image_input(bytes.len() as u64)?;
        let asset = self
            .construction
            .decode_image_asset(name.clone(), bytes)?
            .expect("asset name was unused");

        self.begin_tool_use();
        self.log.record_saved_property(Property::ImageAsset {
            name,
            asset: asset.clone(),
        });
        self.tool_use.as_mut().expect("tool use open").changed = true;
        let second = match corners.get(1) {
            Some((label, _)) => label.clone(),
            None => {
                // `calculateCornerPoint`, `ensure2ndCornerOnScreen` and
                // `ensureImageHeightFitsInScreen`
                let [width, height] = asset.size().map(f64::from);
                let mut right = x + width / request.scale;
                if right > request.xmax {
                    right = (x + 9.0 * request.xmax) / 10.0;
                }
                let factor = (height / request.yscale) / (width / request.scale);
                if y + (right - x) * factor > request.ymax {
                    right = x + (request.ymax - y) * 0.9 / factor;
                }
                let second = next_label(Kind::Point, |label| {
                    label == first || self.construction.id(label).is_some()
                });
                lines.push(format!("{second} = ({right}, {y})"));
                second
            }
        };
        let third = corners.get(2).map(|(label, _)| label.as_str());
        let definition = image::definition(
            &label,
            ImagePlacement::World {
                centered: false,
                screen_coords: false,
                corners: [
                    Some(ImageCorner::Point(first.as_str())),
                    Some(ImageCorner::Point(second.as_str())),
                    third.map(ImageCorner::Point),
                ],
            },
            ImageStyle::default(),
        );
        lines.push(format!("{label} = {definition}"));
        if let Err(error) = self.run_tool_lines(&lines) {
            self.cancel_tool_use();
            return Err(error);
        }
        self.end_tool_use();
        Ok(self.construction.id(&label).expect("image was placed"))
    }
}
