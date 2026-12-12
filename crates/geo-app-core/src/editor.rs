//! Editor actions shared between the window and the workbench.

use crate::app::App;
use crate::interact::ViewTransform;
use crate::tools::Tool;
use geo_kernel::{Id, Kind, Value};

pub use crate::inspector::{
    interval_rows, rounding_menu, Column, Inspector, IntervalReport, Mark, Overlay, Roots, Tab,
    MAX_GRAPH_SAMPLES, MAX_INSPECTOR_ROWS,
};

/// `TestGeo.getSpecificTest(source).test(target)`: the first test the
/// source passes, which objects of a wider class pass too.
fn takes_style_of(source: Kind, target: Kind) -> bool {
    use Kind::*;
    match source {
        Number => matches!(target, Number | Angle),
        Line => matches!(target, Line | Segment | Ray),
        Arc | Sector => matches!(target, Arc | Sector),
        Circle | Conic => matches!(target, Circle | Conic | Arc | Sector),
        Locus | PenStroke => matches!(target, Locus | PenStroke),
        _ => source == target,
    }
}

/// Where a chosen image goes (`ImageManager.setCornersFromSelection`).
#[derive(Clone, Debug)]
pub struct ImageRequest {
    /// The selected points that become the first corners, at most three.
    pub corners: Vec<String>,
    /// The first corner when no point is selected.
    pub at: (f64, f64),
    pub scale: f64,
    pub yscale: f64,
    pub xmax: f64,
    pub ymax: f64,
}

/// The most corners an image takes from the selection.
const IMAGE_CORNERS: usize = 3;

impl App {
    pub fn editor_click(&mut self, hit: Option<Id>, view: &ViewTransform, pos: (f64, f64)) -> bool {
        let c = self.wb.construction();
        let hit = hit.filter(|id| id.index() < c.len());
        match self.tool.tool() {
            Tool::ShowHideLabel => {
                if let Some(id) = hit {
                    self.wb.toggle_label_in_mode(id);
                }
            }
            Tool::CopyVisualStyle => {
                if let Some(id) = hit {
                    match self.style_source.as_deref().and_then(|label| c.id(label)) {
                        Some(source) if source == id => {
                            self.style_source = None;
                            self.select_only(None);
                            self.wb.finish_style_edits();
                        }
                        Some(source) => self.wb.copy_visual_style(source, id),
                        None => {
                            self.style_source = Some(c.label(id).to_owned());
                            // the objects selected before take the style
                            // when they pass `TestGeo.getSpecificTest`
                            let from = c.kind(id);
                            let targets: Vec<_> = self
                                .selected_ids()
                                .into_iter()
                                .filter(|&target| {
                                    target != id && takes_style_of(from, c.kind(target))
                                })
                                .collect();
                            if targets.is_empty() {
                                self.select_only(Some(id));
                            } else {
                                for target in targets {
                                    self.wb.copy_visual_style(id, target);
                                }
                                self.select_only(None);
                            }
                        }
                    }
                }
            }
            Tool::FunctionInspector => {
                if let Some(id) = hit.filter(|&id| c.kind(id) == Kind::Function) {
                    let center = view.screen_to_world(pos.0, pos.1).0;
                    let step =
                        crate::ticks::numbering_step(view.xscale(), self.metrics.numbering_px)
                            * 0.25;
                    let inspector = Inspector::new(
                        c.label(id).to_owned(),
                        [center - 4.0 * step, center + 4.0 * step, step],
                    );
                    self.select_tool(Tool::Move);
                    self.inspector = Some(inspector);
                }
            }
            Tool::Image => {
                // `image`: a hit point is selected, and the selection gives
                // the corners
                if self.image_request.is_none() {
                    let corners = hit
                        .filter(|&id| c.kind(id) == Kind::Point)
                        .map(|id| c.label(id).to_owned());
                    self.image_request = Some(image_request(view, corners.into_iter().collect()));
                    self.image_path.clear();
                }
            }
            _ => return false,
        }
        true
    }

    /// The Image tool chosen in the toolbar opens the file chooser at once
    /// and takes its corners from the selection of the tool before
    /// (`setMode` calls `image` before `initNewMode` clears it).
    pub fn open_image_chooser(&mut self) {
        if self.image_request.is_some() {
            return;
        }
        let Some(view) = self.view.as_ref().map(|(_, view)| *view) else {
            return;
        };
        let c = self.wb.construction();
        let selected = self.selected_ids();
        let corners = selected
            .iter()
            .take(IMAGE_CORNERS)
            .filter(|&&id| c.kind(id) == Kind::Point)
            .map(|&id| c.label(id).to_owned())
            .collect();
        let request = image_request(&view, corners);
        self.select_tool(Tool::Image);
        self.image_request = Some(request);
        self.image_path.clear();
    }

    pub fn finish_image(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let request = self.image_request.as_ref().ok_or("no image placement")?;
        // `GuiManagerD.loadImage` stores no checkpoint
        let id = self
            .wb
            .without_checkpoint(|w| w.insert_image(request, bytes))?;
        self.select_tool(Tool::Move);
        self.select_only(Some(id));
        Ok(())
    }

    pub fn rotation_press(
        &mut self,
        hit: Option<Id>,
        at: (f64, f64),
    ) -> Option<crate::interact::Drag> {
        let id = hit?;
        let c = self.wb.construction();
        let center = self
            .rotation_center
            .as_deref()
            .and_then(|label| c.id(label));
        match center {
            Some(center) if center == id => {
                self.rotation_center = None;
                self.select_only(None);
                None
            }
            Some(center) => {
                let Value::Point { x, y } = c.value(center) else {
                    return None;
                };
                crate::interact::Drag::rotation(c, id, center, (x, y), at)
            }
            None if c.kind(id) == Kind::Point => {
                self.rotation_center = Some(c.label(id).to_owned());
                self.select_only(Some(id));
                None
            }
            None => None,
        }
    }
}

/// The request of a view: without a selected point the first corner is a
/// fifth of the view in from its left and top (`ensure1stCornerOnScreen`).
fn image_request(view: &ViewTransform, corners: Vec<String>) -> ImageRequest {
    let v = view.view();
    let at = (
        v.xmin + (v.xmax - v.xmin) / 5.0,
        v.ymax - (v.ymax - v.ymin) / 5.0,
    );
    ImageRequest {
        corners,
        at,
        scale: view.xscale(),
        yscale: view.yscale(),
        xmax: v.xmax,
        ymax: v.ymax,
    }
}
