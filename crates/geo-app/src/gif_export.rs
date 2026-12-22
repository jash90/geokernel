// Parts translated from GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
// source/desktop/desktop/src/main/java/org/geogebra/desktop/export/AnimationExportDialogD.java
// source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/app/GeoGebraFrame.java
// source/shared/common/src/main/java/org/geogebra/common/euclidian/EuclidianView.java
// Copyright (c) GeoGebra GmbH. Licensed under the EUPL 1.2.

//! The export of an animated GIF: the picture of the drawing, the job that
//! writes one frame a call, the dialog and the command line.

use crate::gif::{Encoder, Frame};
use crate::raster::{Canvas, Textures};
use crate::{canvas, theme};
use eframe::egui::{self, pos2, vec2, Rect};
use geo_app_core::animation_export::{self, Dialog, Frames, Job, Progress};
use geo_app_core::app::App;
use geo_app_core::text::{self, Label};
use geo_app_core::views::ViewId;
use geo_app_core::workbench::Workbench;
use geo_kernel::Value;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

/// The size of the drawing where a file gives none (the reference's view).
const DEFAULT_SIZE: (u32, u32) = (800, 600);

/// The part of the drawing a picture shows, in its whole pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Area {
    x: f64,
    y: f64,
    pub width: usize,
    pub height: usize,
}

/// `getExportWidth` and `getExportHeight`: the rectangle the points
/// `Export_1` and `Export_2` span, else the whole view.
pub(crate) fn area(app: &App, (w, h): (f32, f32)) -> Area {
    let whole = Area {
        x: 0.0,
        y: 0.0,
        width: w as usize,
        height: h as usize,
    };
    let c = app.wb.construction();
    let point = |names: [&str; 2]| {
        let id = names.into_iter().find_map(|name| c.id(name))?;
        match c.value(id) {
            Value::Point { x, y } if x.is_finite() && y.is_finite() => Some((x, y)),
            _ => None,
        }
    };
    let (Some(one), Some(two), Some(camera)) = (
        point(["Export_1", "Export_{1}"]),
        point(["Export_2", "Export_{2}"]),
        app.camera,
    ) else {
        return whole;
    };
    let t = camera.transform(f64::from(w), f64::from(h));
    let (x1, y1) = t.world_to_screen(one.0.min(two.0), one.1.max(two.1));
    let (x2, y2) = t.world_to_screen(one.0.max(two.0), one.1.min(two.1));
    Area {
        x: x1,
        y: y1,
        // a size out of range is refused by the caller
        width: (x2 - x1 + 2.0) as usize,
        height: (y2 - y1 + 2.0) as usize,
    }
}

/// The desktop exports the selection rectangle before considering the
/// two named crop points.
fn animation_area(app: &App, view: (f32, f32)) -> Area {
    if let Some((_, selection)) = app.kept_rectangle {
        let (x1, y1, x2, y2) = selection.bounds();
        return Area {
            x: x1.trunc(),
            y: y1.trunc(),
            width: (x2.trunc() - x1.trunc()) as usize,
            height: (y2.trunc() - y1.trunc()) as usize,
        };
    }
    area(app, view)
}

/// Draws the view with its own egui context, so that the window and its
/// caches stay as they are.
pub(crate) struct ViewRenderer {
    ctx: egui::Context,
    textures: Textures,
    canvas: Canvas,
    view: (f32, f32),
    area: Area,
    time: f64,
    /// Pixels of the picture a pixel of the view.
    scale: f32,
    /// Whether the view's background colour is painted.
    pub(crate) background: bool,
}

impl ViewRenderer {
    /// A renderer of a view of `view` pixels; the caller has checked the area.
    fn new(view: (f32, f32), area: Area) -> Self {
        Self::scaled(view, area, 1.0, (area.width, area.height))
    }

    /// A renderer of pictures of `size` pixels, `scale` of the view's.
    pub(crate) fn scaled(view: (f32, f32), area: Area, scale: f32, size: (usize, usize)) -> Self {
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        Self {
            ctx,
            textures: Textures::default(),
            canvas: Canvas::new(size.0, size.1),
            view,
            area,
            time: 0.0,
            scale,
            background: true,
        }
    }

    /// The input of a frame of the area, and the rectangle of the view in
    /// it.
    fn input(&mut self) -> (egui::RawInput, Rect) {
        self.time += 1.0;
        let size = vec2(self.area.width as f32, self.area.height as f32);
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
            time: Some(self.time),
            ..Default::default()
        };
        if self.scale != 1.0 {
            input
                .viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(self.scale);
        }
        let rect = Rect::from_min_size(
            pos2(-self.area.x as f32, -self.area.y as f32),
            vec2(self.view.0, self.view.1),
        );
        (input, rect)
    }

    /// The shapes `paint` paints in the view's rectangle, in the points of
    /// the area, before they become triangles; the pictures they show stay
    /// in `texture` until the next frame.
    pub(crate) fn shapes(
        &mut self,
        app: &mut App,
        mut paint: impl FnMut(&mut App, &mut egui::Ui, Rect),
    ) -> Vec<egui::epaint::ClippedShape> {
        let (input, rect) = self.input();
        let overlays = std::mem::take(&mut app.button_overlays);
        let sampled = app.locus_sample_time.take();
        let mut out = self.ctx.run_ui(input, |ui| paint(app, ui, rect));
        app.button_overlays = overlays;
        app.locus_sample_time = sampled;
        self.textures.set(&mut out.textures_delta);
        out.shapes
    }

    /// The pixels of a texture the last frame drew.
    pub(crate) fn texture(&self, id: egui::TextureId) -> Option<(&egui::ColorImage, bool)> {
        let (image, wrap) = self.textures.get(id)?;
        Some((image, wrap == egui::TextureWrapMode::Repeat))
    }

    /// The picture over `fill` where nothing is painted.
    pub(crate) fn render_on(&mut self, app: &mut App, fill: [u8; 3]) -> &Frame {
        let (input, rect) = self.input();
        let overlays = std::mem::take(&mut app.button_overlays);
        let sampled = app.locus_sample_time.take();
        let background = self.background;
        let mut out = self
            .ctx
            .run_ui(input, |ui| canvas::paint_picture(app, ui, rect, background));
        app.button_overlays = overlays;
        app.locus_sample_time = sampled;
        self.textures.set(&mut out.textures_delta);
        let primitives = self.ctx.tessellate(out.shapes, self.scale);
        self.canvas
            .draw_scaled(&primitives, &self.textures, self.scale, fill);
        self.textures.free(&mut out.textures_delta);
        self.canvas.frame()
    }

    /// The picture of the drawing as it is: what the window paints without
    /// the selection, the pointer and the widgets over it.
    pub(crate) fn render(&mut self, app: &mut App) -> &Frame {
        let _detail = crate::draw::raster_detail(true);
        self.render_on(app, [255; 3])
    }
}

/// An export that writes into a file beside the target, which takes its
/// place when it is complete.
struct GifJob {
    label: String,
    frames: Frames,
    total: usize,
    /// The view the pictures are of.
    of: ViewId,
    renderer: ViewRenderer,
    encoder: Option<Encoder<BufWriter<File>>>,
    part: PathBuf,
    target: PathBuf,
    replace: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExistingFile {
    Keep,
    ReplaceConfirmed,
    ReplaceFromCommandLine,
}

impl GifJob {
    /// Starts the export of the slider `label` into `target`. The timer
    /// stops; nothing else changes yet.
    fn start(
        app: &mut App,
        label: &str,
        view: (f32, f32),
        delay: u32,
        repeat: bool,
        target: &Path,
        existing: ExistingFile,
    ) -> Result<GifJob, String> {
        let id = app
            .wb
            .construction()
            .id(label)
            .filter(|&id| animation_export::is_slider(app.wb.construction(), id))
            .ok_or_else(|| format!("„{label}” nie jest suwakiem."))?;
        let frames = app
            .wb
            .export_frames(id)
            .map_err(|e| e.message().to_owned())?;
        let area = animation_area(app, view);
        frames
            .check_size(area.width, area.height)
            .map_err(|e| e.message().to_owned())?;
        let replace = existing != ExistingFile::Keep;
        if !replace && target.exists() {
            return Err(format!("Plik już istnieje: {}", target.display()));
        }
        let mut part = target.as_os_str().to_owned();
        part.push(".part");
        let part = PathBuf::from(part);
        // The command line can take over a partial file left by an interrupted
        // run. Confirmation in the window concerns the destination alone.
        let file = if existing == ExistingFile::ReplaceFromCommandLine {
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&part)
        } else {
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&part)
        }
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => format!(
                "Plik tymczasowy już istnieje, być może po przerwanym eksporcie: {}",
                part.display()
            ),
            _ => format!("{}: {e}", part.display()),
        })?;
        let mut job = GifJob {
            label: label.to_owned(),
            total: frames.len(),
            of: app.view_at(),
            frames,
            renderer: ViewRenderer::new(view, area),
            encoder: None,
            part,
            target: target.to_owned(),
            replace,
        };
        let out = BufWriter::new(file);
        let encoder = Encoder::new(out, area.width, area.height, delay, repeat);
        job.encoder = Some(encoder.map_err(|e| e.to_string())?);
        Ok(job)
    }

    fn finish(&mut self) -> Result<(), String> {
        let Some(mut encoder) = self.encoder.take() else {
            return Ok(());
        };
        let done = encoder.finish().and_then(|()| {
            drop(encoder);
            if !self.replace && self.target.exists() {
                return Err(std::io::ErrorKind::AlreadyExists.into());
            }
            std::fs::rename(&self.part, &self.target)
        });
        done.map_err(|e| {
            let _ = std::fs::remove_file(&self.part);
            format!("{}: {e}", self.target.display())
        })
    }
}

impl Job for GifJob {
    fn advance(&mut self, app: &mut App) -> Result<Progress, String> {
        let Some(value) = self.frames.next() else {
            self.finish()?;
            return Ok(Progress::Done);
        };
        // a script may have rebuilt the construction
        let id = app
            .wb
            .construction()
            .id(&self.label)
            .ok_or_else(|| format!("„{}” już nie istnieje.", self.label))?;
        app.wb.set_export_frame(id, value);
        app.turn_to(self.of);
        if let Some(camera) = app.take_script_view() {
            app.camera = Some(camera);
        }
        let frame = self.renderer.render(app);
        app.follow_active_view();
        if let Some(encoder) = &mut self.encoder {
            encoder.add(frame).map_err(|e| e.to_string())?;
        }
        let written = self.total - self.frames.len();
        Ok(Progress::Written(written as f32 / self.total as f32))
    }
}

/// An export that did not end leaves no file.
impl Drop for GifJob {
    fn drop(&mut self) {
        if self.encoder.take().is_some() {
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

/// The path with the extension of a GIF file.
fn gif_path(path: &Path) -> PathBuf {
    let is_gif = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
    if is_gif {
        return path.to_owned();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".gif");
    PathBuf::from(name)
}

/// Opens the dialog (`AnimationExportDialogD`).
pub(crate) fn open(app: &mut App) {
    let path = match app.source_path.as_deref() {
        Some(path) => path.with_extension("gif"),
        None => PathBuf::from("animacja.gif"),
    };
    if app.wb.is_animating() {
        app.wb.set_animation_running(false);
    }
    let dialog = Dialog::open(&app.wb, path.display().to_string());
    app.animation_export = Some(dialog);
}

/// Shows the dialog and writes one frame while an export runs.
pub(crate) fn dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut dialog) = app.animation_export.take() else {
        return;
    };
    let running = dialog.job.is_some();
    let confirming = dialog.overwrite.is_some();
    let response = egui::Modal::new(egui::Id::unique("export-gif")).show(ctx, |ui| {
        ui.set_min_width(360.0);
        ui.heading("Eksport animowanego GIF-a");
        let ready = !dialog.sliders.is_empty() && !running && !confirming;
        if dialog.sliders.is_empty() {
            ui.label("Konstrukcja nie ma suwaka z przedziałem.");
        }
        ui.add_enabled_ui(ready, |ui| {
            let Dialog {
                sliders, selected, ..
            } = &mut dialog;
            let shown = sliders.get(*selected).map_or("", String::as_str);
            egui::ComboBox::from_label("Suwak")
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for (i, label) in sliders.iter().enumerate() {
                        ui.selectable_value(selected, i, label);
                    }
                });
            ui.horizontal(|ui| {
                let caption = ui.label("Czas między klatkami (ms)");
                ui.add(egui::TextEdit::singleline(&mut dialog.delay).desired_width(70.0))
                    .labelled_by(caption.id);
            });
            ui.checkbox(&mut dialog.repeat, "W pętli");
            let caption = ui.label(text::label(Label::SavePath));
            ui.add(egui::TextEdit::singleline(&mut dialog.path).desired_width(340.0))
                .labelled_by(caption.id);
        });
        if running {
            ui.add(egui::ProgressBar::new(dialog.progress).show_percentage());
        }
        if let Some(error) = &dialog.error {
            ui.colored_label(egui::Color32::DARK_RED, error);
        }
        ui.horizontal(|ui| {
            let enabled = ready && !dialog.path.trim().is_empty();
            (
                ui.add_enabled(enabled, egui::Button::new("Eksportuj"))
                    .clicked(),
                ui.button(text::label(Label::Cancel)).clicked(),
            )
        })
        .inner
    });
    let (export, cancel) = response.inner;
    if !confirming && (cancel || response.should_close()) {
        // the job goes with the dialog, and its unfinished file
        return;
    }
    let start = if confirming {
        let path = dialog.overwrite.take().expect("pending overwrite");
        match crate::files::confirm_overwrite(ctx, &path, "overwrite-gif") {
            Some(true) => Some((path, ExistingFile::ReplaceConfirmed)),
            Some(false) => None,
            None => {
                dialog.overwrite = Some(path);
                None
            }
        }
    } else if export {
        let path = gif_path(Path::new(dialog.path.trim()));
        if path.exists() {
            dialog.overwrite = Some(path);
            ctx.request_repaint();
            None
        } else {
            Some((path, ExistingFile::Keep))
        }
    } else {
        None
    };
    if let Some((path, existing)) = start {
        dialog.progress = 0.0;
        dialog.error = None;
        match start_dialog_job(app, &dialog, &path, existing) {
            Ok(job) => dialog.job = Some(Box::new(job)),
            Err(error) => dialog.error = Some(error),
        }
        ctx.request_repaint();
    } else if let Some(mut job) = dialog.job.take() {
        match job.advance(app) {
            Ok(Progress::Written(part)) => {
                dialog.progress = part;
                dialog.job = Some(job);
                ctx.request_repaint();
            }
            Ok(Progress::Done) => return,
            Err(error) => dialog.error = Some(error),
        }
    }
    app.animation_export = Some(dialog);
}

fn start_dialog_job(
    app: &mut App,
    dialog: &Dialog,
    path: &Path,
    existing: ExistingFile,
) -> Result<GifJob, String> {
    let delay = animation_export::delay(&dialog.delay)
        .ok_or("Czas między klatkami musi być dodatnią liczbą całkowitą.")?;
    let label = dialog.slider().ok_or("Nie wybrano suwaka.")?.to_owned();
    let (rect, _) = app.view.ok_or("Widok nie jest gotowy.")?;
    let view = (rect.width(), rect.height());
    GifJob::start(app, &label, view, delay, dialog.repeat, path, existing)
}

/// What the command line asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLine {
    pub target: PathBuf,
    pub slider: String,
    pub delay: u32,
    pub repeat: bool,
}

/// `checkCommandLineExport`: writes the animation of a document without a
/// window. An existing file is replaced.
pub fn export(wb: Workbench, command: &CommandLine) -> Result<(), String> {
    let mut app = App::new(wb, None);
    app.wb
        .set_tool_picture_renderer(crate::tool_icons::picture, false);
    let size = app
        .wb
        .file_view()
        .map_or(DEFAULT_SIZE, |view| (view.size[0], view.size[1]));
    let limit = animation_export::MAX_SIDE as u32;
    if size.0 == 0 || size.1 == 0 || size.0.max(size.1) > limit {
        return Err(animation_export::FrameError::TooLarge.message().to_owned());
    }
    let view = (size.0 as f32, size.1 as f32);
    app.camera = Some(canvas::opening_camera(&mut app, view));
    let mut job = GifJob::start(
        &mut app,
        &command.slider,
        view,
        command.delay,
        command.repeat,
        &command.target,
        ExistingFile::ReplaceFromCommandLine,
    )?;
    while job.advance(&mut app)? != Progress::Done {}
    Ok(())
}

#[cfg(test)]
mod tests;
