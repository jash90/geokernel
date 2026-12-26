//! The algebra panel: one row per object, and the input row.

use crate::app::App;
use crate::geom::ToEgui;
use crate::icons::{self, Icon};
use crate::latex::{self, Formula, FormulaCache};
use crate::style;
use crate::theme;
use crate::workbench::Row;
use eframe::egui::{
    self, text::CCursor, text::CCursorRange, vec2, Align2, Color32, CursorIcon, FontId, Pos2, Rect,
    Sense, Stroke, Ui,
};
use geo_app_core::app::RedefineDialog;
use geo_app_core::text::{self, Label};
use geo_app_core::workbench::AlgebraGroup;
use geo_kernel::kernel::{Construction, Def, Id, Kind, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

mod indices;

use indices::paint_indexed;

/// Row heights: one line for a free object, two for a dependent one.
const ROW_FREE: f32 = 50.0;
/// The height of the input row across the window.
pub(crate) const ROW_BAR: f32 = 44.0;
const ROW_DEPENDENT: f32 = 102.0;
const FONT: f32 = 22.0;

/// How much the texts and rows of the list grow with the size of the texts
/// of the interface (`AlgebraViewD.updateFonts` takes the plain font).
pub(crate) fn scale(ctx: &egui::Context) -> f32 {
    theme::gui_font_size(ctx).map_or(1.0, |size| size / geo_app_core::metrics::GUI_FONT)
}

/// The height of the input row of the list, or of the input bar.
pub(crate) fn bar_height(ctx: &egui::Context) -> f32 {
    ROW_BAR * scale(ctx)
}
const TEXT_X: f32 = theme::MARKER_CELL + 13.0;

/// What the user did in the list this frame.
#[derive(Default)]
struct Actions {
    select: Option<(Id, bool)>,
    toggle_canvas_label: Option<Id>,
    toggle: Option<Id>,
    animate: Option<Id>,
    properties: Option<Id>,
    edit: Option<Id>,
    submit_edit: bool,
    cancel_edit: bool,
    delete: Option<Id>,
    set_number: Option<(Id, f64)>,
    set_boolean: Option<(Id, bool)>,
    number_drag: Option<bool>,
    toggle_group: Option<usize>,
}

pub fn show(app: &mut App, ui: &mut Ui) {
    crate::app::file_notices(app, ui);
    app.wb.refresh_rows();
    app.dismiss_stale_redefine();
    let mut editor = app.redefine.take_if(|dialog| dialog.inline);
    let mut actions = Actions::default();
    let kept: Option<String> = ui.data(|d| d.get_temp(kept_id()));
    let all = lay_out_all_rows();
    let measures = measures(ui.ctx());
    let output = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let origin = ui.cursor().min;
            let width = ui.available_width();
            // Only the rows in the visible part are laid out, and the row
            // that holds the keyboard focus or an open menu (egui forgets
            // both for a widget it does not see). The heights of the others
            // come from the measures of their last layout, so the list is
            // as tall and every row where it would be with all of them
            // laid out.
            let rows = app.wb.current_rows();
            let mut measures = measures.lock().unwrap_or_else(|e| e.into_inner());
            // The measures of rows long gone (a mass deletion) are dropped
            // at once; the next frame measures the rows again.
            if measures.map.len() > 4 * rows.len() + 64 {
                measures.map.clear();
            }
            let (mut top, mut skipped) = (0.0, 0.0);
            let mut keep = None;
            let mut formulas = None;
            // The groups of a sorted view have headings that collapse
            // (`AlgebraViewD`, the children of the root).
            let collapsed = app.wb.collapsed_groups();
            let heading_height = HEADING * scale(ui.ctx());
            let (mut group, mut next_index, mut hidden) = (None, 0, false);
            let rows = app.wb.shown_rows().filter(|row| app.wb.at_step(row.id));
            for row in rows.map(Some).chain(std::iter::once(None)) {
                let new_group = row.and_then(|row| app.wb.row_group(row));
                if new_group != group || row.is_none() {
                    let end = match new_group {
                        Some(AlgebraGroup::Dependency(index)) => index + 1,
                        Some(_) => next_index + 1,
                        None => app.wb.dependency_group_count(),
                    };
                    for index in next_index..end {
                        let heading = match new_group {
                            Some(heading @ (AlgebraGroup::Type(_) | AlgebraGroup::Layer(_))) => {
                                heading
                            }
                            _ => AlgebraGroup::Dependency(index),
                        };
                        hidden = collapsed.contains(&index);
                        let in_view = top + heading_height > viewport.min.y && top < viewport.max.y;
                        if all || in_view {
                            ui.add_space(skipped);
                            skipped = 0.0;
                            if group_heading(ui, &heading.title(), hidden, heading_height) {
                                actions.toggle_group = Some(index);
                            }
                        } else {
                            skipped += heading_height;
                        }
                        top += heading_height;
                    }
                    next_index = end;
                    group = new_group;
                }
                let Some(row) = row.filter(|_| !hidden) else {
                    continue;
                };
                let height = measured_height(
                    app.wb.construction(),
                    ui.painter(),
                    row,
                    &mut measures,
                    &mut formulas,
                );
                let in_view = top + height > viewport.min.y && top < viewport.max.y;
                let edit = editor.as_mut().filter(|edit| edit.object == row.id);
                if all || in_view || edit.is_some() || kept.as_deref() == Some(row.label.as_str()) {
                    ui.add_space(skipped);
                    skipped = 0.0;
                    let math = row_math(app.wb.construction(), ui.painter(), row, &mut formulas);
                    if paint_row(app, ui, row, math.as_ref(), height, edit, &mut actions) {
                        keep = Some(row.label.clone());
                    }
                } else {
                    skipped += height;
                }
                top += height;
            }
            ui.add_space(skipped);
            if crate::window::input_in_algebra(app) {
                input_row(app, ui, ROW_FREE * scale(ui.ctx()));
            }
            (origin, width, keep)
        });
    let (origin, width, keep) = output.inner;
    ui.data_mut(|d| {
        d.insert_temp(
            geometry_id(),
            ListGeometry {
                origin,
                width,
                viewport: output.inner_rect,
                content: output.content_size,
                offset: output.state.clamped_offset().y,
            },
        );
        if let Some(label) = keep {
            d.insert_temp(kept_id(), label);
        } else {
            d.remove::<String>(kept_id());
        }
    });
    if let Some(index) = actions.toggle_group {
        app.wb.toggle_group(index);
    }
    if let Some((id, extend)) = actions.select {
        app.select_algebra_object(id, extend);
    }
    if let Some(editor) = editor.filter(|_| !actions.cancel_edit) {
        app.redefine = Some(editor);
        if actions.submit_edit {
            app.submit_redefine();
            if let Some(editor) = &app.redefine {
                let field = row_id(app.wb.construction().label(editor.object)).with("edit");
                ui.memory_mut(|m| m.request_focus(field));
            } else {
                // A redefinition can rebuild the construction and change
                // the IDs of all the remaining row actions.
                return;
            }
        }
    }
    if let Some(id) = actions.edit {
        if matches!(
            app.wb.construction().kind(id),
            Kind::Image | Kind::PenStroke
        ) {
            crate::properties::open(app, id);
        } else {
            app.open_redefine(id);
            let c = app.wb.construction();
            if let Some(editor) = app.redefine.as_mut().filter(|edit| edit.object == id) {
                // Classic AlgebraViewD edits changeable points on paths
                // and regions in the tree, including dependent points.
                editor.inline = c.path_state(id).is_some();
                if editor.inline {
                    ui.memory_mut(|m| m.request_focus(row_id(c.label(id)).with("edit")));
                }
            }
        }
    }
    if let Some(id) = actions.properties {
        crate::properties::open(app, id);
    }
    if let Some(id) = actions.toggle {
        app.wb.toggle_visible(id);
    }
    if let Some(id) = actions.toggle_canvas_label {
        app.wb.toggle_label(id);
    }
    if let Some(id) = actions.animate {
        // an edit that is refused changes nothing
        let _ = app.wb.toggle_animation(id);
    }
    // A drag of a number field is one undo step.
    if actions.number_drag == Some(true) {
        app.wb.begin_drag(None);
    }
    if let Some((id, v)) = actions.set_number {
        app.wb.set_number(id, v);
    }
    if let Some((id, value)) = actions.set_boolean {
        app.wb.set_boolean(id, value);
    }
    if actions.number_drag == Some(false) {
        app.wb.end_gesture();
    }
    // Last: deleting rebuilds the construction and invalidates every id.
    if let Some(id) = actions.delete {
        app.delete_object(id);
    }
}

/// The height of a group heading.
const HEADING: f32 = 28.0;

/// The heading of a group, with the triangle that collapses it; answers
/// whether it was clicked.
fn group_heading(ui: &mut Ui, text: &str, collapsed: bool, height: f32) -> bool {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, !collapsed, text));
    let color = ui.visuals().strong_text_color();
    let left = rect.left_center() + vec2(6.0, 0.0);
    let offsets = if collapsed {
        [vec2(0.0, -4.0), vec2(7.0, 0.0), vec2(0.0, 4.0)]
    } else {
        [vec2(0.0, -3.0), vec2(8.0, -3.0), vec2(4.0, 4.0)]
    };
    ui.painter().add(egui::Shape::convex_polygon(
        offsets.map(|offset| left + offset).to_vec(),
        color,
        Stroke::NONE,
    ));
    ui.painter().text(
        left + vec2(14.0, 0.0),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(14.0),
        color,
    );
    response.clicked()
}

pub(crate) struct RowMath {
    formula: Arc<Formula>,
    show_definition: bool,
    show_label: bool,
}

pub(crate) fn row_math(
    c: &Construction,
    painter: &egui::Painter,
    row: &Row,
    cache: &mut Option<FormulaCache>,
) -> Option<RowMath> {
    let (source, face, show_definition, show_label) = if row.kind == Kind::Text {
        let presentation = c.text_presentation(row.id).filter(|style| style.latex)?;
        let source = c.text(row.id).filter(|text| !text.is_empty())?;
        (source, latex::face(presentation), !row.free, row.free)
    } else {
        let source = row.formula.as_deref()?;
        let function = matches!(row.kind, Kind::Function | Kind::FunctionNVar);
        (
            source,
            geo_latex::Face::default(),
            !function && !row.free,
            !function && row.free,
        )
    };
    let cache = cache.get_or_insert_with(|| FormulaCache::new(painter));
    Some(RowMath {
        formula: cache.get(
            painter,
            source,
            FONT * scale(painter.ctx()),
            geo_latex::Style::Text,
            face,
        ),
        show_definition,
        show_label,
    })
}

pub(crate) fn row_height(row: &Row, math: Option<&RowMath>, k: f32) -> f32 {
    if let Some(math) = math {
        let block = math.formula.size.y + 20.0 * k;
        if math.show_definition {
            (ROW_DEPENDENT * k).max(48.0 * k + block)
        } else {
            (ROW_FREE * k).max(block)
        }
    } else if row.free {
        ROW_FREE * k
    } else {
        ROW_DEPENDENT * k
    }
}

/// One row's height, with what it was measured against: the workbench's
/// counters move with content edits and rebuilds, and the stored source
/// and text-style bits move with a saved presentation override (a
/// `$textProperties` line changes no row). Until one of these changes, an
/// off-screen row needs no layout at all.
struct RowMeasure {
    kind: Kind,
    free: bool,
    /// The latex / bold / italic bits of a text's presentation; `None` for
    /// every row whose math does not come from one.
    style: Option<(bool, bool, bool)>,
    source: Option<Box<str>>,
    /// The scale of the list it was measured at.
    scale: f32,
    height: f32,
}

/// The measured heights of the list's rows, shared by every placement of
/// them (the list, the harness's row model, the benchmark's scroll).
#[derive(Default)]
pub(crate) struct RowMeasures {
    map: HashMap<Box<str>, RowMeasure>,
}

/// What a row's math is made of this frame: the presentation bits of a
/// LaTeX text, and the source its formula comes from.
fn row_fingerprint<'a>(
    c: &'a Construction,
    row: &'a Row,
) -> (Option<(bool, bool, bool)>, Option<&'a str>) {
    if row.kind == Kind::Text {
        match (
            c.text_presentation(row.id).filter(|style| style.latex),
            c.text(row.id).filter(|text| !text.is_empty()),
        ) {
            (Some(style), Some(source)) => {
                (Some((style.latex, style.bold, style.italic)), Some(source))
            }
            _ => (None, None),
        }
    } else {
        (None, row.formula.as_deref())
    }
}

/// The shared row measures of a context, as the list's last frames left
/// them.
pub(crate) fn measures(ctx: &egui::Context) -> Arc<Mutex<RowMeasures>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<RowMeasures>>>(row_measures_id())
            .clone()
    })
}

fn row_measures_id() -> egui::Id {
    egui::Id::unique("algebra_row_measures")
}

/// A row's height, measured on the frame its content or text style
/// changed and kept until one of them changes again.
pub(crate) fn measured_height(
    c: &Construction,
    painter: &egui::Painter,
    row: &Row,
    measures: &mut RowMeasures,
    formulas: &mut Option<FormulaCache>,
) -> f32 {
    let (style, source) = row_fingerprint(c, row);
    let k = scale(painter.ctx());
    if let Some(measure) = measures.map.get(row.label.as_str()) {
        if measure.kind == row.kind
            && measure.free == row.free
            && measure.style == style
            && measure.source.as_deref() == source
            && measure.scale == k
        {
            return measure.height;
        }
    }
    let math = row_math(c, painter, row, formulas);
    let height = row_height(row, math.as_ref(), k);
    measures.map.insert(
        row.label.clone().into_boxed_str(),
        RowMeasure {
            kind: row.kind,
            free: row.free,
            style,
            source: source.map(Box::from),
            scale: k,
            height,
        },
    );
    height
}

/// The id of an object's row. Its widgets' ids derive from it (`body`,
/// `marker`, `kebab`, `value`), so they stay the same when other rows
/// scroll in or out, and the headless window names rows by them.
pub(crate) fn row_id(label: &str) -> egui::Id {
    egui::Id::unique(("algebra_row", label))
}

/// The click areas of a row laid out at `rect`: its text (`body`), its
/// visibility marker and its menu button, with the salt of each one's id.
pub(crate) fn row_parts(row: &Row, rect: Rect, k: f32) -> [(&'static str, Rect); 3] {
    let body = Rect::from_min_max(rect.min + vec2(theme::MARKER_CELL, 0.0), rect.max);
    let marker = Rect::from_min_size(rect.min, vec2(theme::MARKER_CELL, rect.height()));
    let kebab = Rect::from_center_size(
        Pos2::new(rect.right() - 28.0, head_y(row, rect, k)),
        vec2(30.0, 30.0),
    );
    [("body", body), ("marker", marker), ("kebab", kebab)]
}

/// The middle of a row's first line.
fn head_y(row: &Row, rect: Rect, k: f32) -> f32 {
    if row.free {
        rect.center().y
    } else {
        rect.top() + 30.0 * k
    }
}

/// Where the list was laid out in the last frame, in window points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ListGeometry {
    /// The top left corner of the first row, scrolled.
    pub origin: Pos2,
    pub width: f32,
    /// The visible part of the list.
    pub viewport: Rect,
    /// The size of everything in the list (rows and the input row).
    pub content: egui::Vec2,
    /// How far the list is scrolled.
    pub offset: f32,
}

fn geometry_id() -> egui::Id {
    egui::Id::unique("algebra_list_geometry")
}

fn kept_id() -> egui::Id {
    egui::Id::unique("algebra_kept_row")
}

/// The list as the last frame laid it out.
#[cfg(any(test, feature = "headless"))]
pub(crate) fn geometry(ctx: &egui::Context) -> Option<ListGeometry> {
    ctx.data(|d| d.get_temp(geometry_id()))
}

#[cfg(test)]
thread_local! {
    /// Tests lay out every row, to compare the visible-only list with it.
    pub(crate) static ALL_ROWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn lay_out_all_rows() -> bool {
    #[cfg(test)]
    return ALL_ROWS.with(std::cell::Cell::get);
    #[cfg(not(test))]
    false
}

/// Lays out one row; returns whether it holds the keyboard focus or an
/// open menu.
fn paint_row(
    app: &App,
    ui: &mut Ui,
    row: &Row,
    math: Option<&RowMath>,
    height: f32,
    edit: Option<&mut RedefineDialog>,
    actions: &mut Actions,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = row_id(&row.label);
    let [(_, body), (_, cell), (_, kebab_rect)] = row_parts(row, rect, scale(ui.ctx()));
    let mut keep = false;
    let selected = app.wb.selected == Some(row.id) || app.property_selection.contains(&row.label);
    let hovered = app.hovered == Some(row.id);
    let painter = ui.painter_at(rect);
    if selected {
        painter.rect_filled(rect, 0.0, theme::SELECTED_ROW);
    } else if hovered {
        painter.rect_filled(rect, 0.0, theme::HOVER_ROW);
    }
    painter.hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, theme::SEPARATOR),
    );
    painter.vline(
        rect.left() + theme::MARKER_CELL,
        rect.y_range(),
        Stroke::new(1.0, theme::SEPARATOR),
    );

    // The body selects the object.
    let body_response = ui.interact(body, id.with("body"), Sense::click());
    if body_response.clicked() {
        actions.select = Some((
            row.id,
            ui.input(|i| i.modifiers.command || i.modifiers.shift),
        ));
    }

    if body_response.double_clicked() {
        actions.edit = Some(row.id);
    }

    // The marker toggles visibility.
    let marker = ui.interact(cell, id.with("marker"), Sense::click());
    let center = cell.center();
    let visible = app.wb.is_visible(row.id);
    let base = app.wb.palette().color(row.id);
    let (fill, ring) = style::marker_of(base);
    let (fill, ring) = (fill.egui(), ring.egui());
    let ring = if app.wb.auxiliary_object(row.id) {
        ring.gamma_multiply(0.45)
    } else {
        ring
    };
    marker.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            true,
            visible,
            format!("Widoczność: {}", row.label),
        )
    });
    if visible {
        painter.circle(center, 10.0, fill, Stroke::new(1.5, ring));
    } else {
        painter.circle(center, 10.0, theme::WHITE, Stroke::new(1.5, ring));
    }
    if marker.clicked() {
        actions.toggle = Some(row.id);
    }
    marker
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if visible {
            text::label(Label::Hide)
        } else {
            text::label(Label::Show)
        });

    // A file may save that the algebra view hides this object's label
    // (`<algebra labelVisible="false"/>`). The value and everything the
    // row does stay.
    let label_visible = app
        .wb
        .construction()
        .appearance(row.id)
        .algebra_label
        .unwrap_or(true);
    let animation = app.wb.animation_item(row.id).filter(|_| {
        kebab_rect.left() - rect.left() > TEXT_X + crate::play_button::ROW_WIDTH + 12.0
    });
    let text_left = rect.left() + TEXT_X;
    let text_right = kebab_rect.left()
        - if animation.is_some() {
            crate::play_button::ROW_WIDTH + 8.0
        } else {
            4.0
        };
    if text_right > text_left {
        let contents = Rect::from_min_max(
            Pos2::new(text_left, rect.top()),
            Pos2::new(text_right, rect.bottom()),
        );
        let text_painter = painter.with_clip_rect(contents);
        if let Some(edit) = edit {
            paint_edit(ui, &text_painter, row, contents, edit, actions);
            keep = true;
        } else if app.wb.construction().control(row.id).is_some() {
            keep |= paint_control(app, ui, row, id, contents.shrink2(vec2(0.0, 8.0)), actions);
        } else if let Some(math) = math {
            paint_math(&text_painter, row, math, rect, text_right, label_visible);
        } else {
            keep |= paint_value(ui, &text_painter, row, id, rect, actions, label_visible);
        }
    }

    // Keep the entire hit area to the left of the menu.
    if let Some(playing) = animation {
        let center = Pos2::new(
            kebab_rect.left() - crate::play_button::ROW_WIDTH / 2.0 - 4.0,
            kebab_rect.center().y,
        );
        if crate::play_button::in_row(ui, id, center, &row.label, playing) {
            actions.animate = Some(row.id);
        }
    }

    // The menu button.
    let kebab_center = kebab_rect.center();
    let kebab = ui.interact(kebab_rect, id.with("kebab"), Sense::click());
    if kebab.hovered() {
        painter.circle_filled(kebab_center, 15.0, Color32::from_rgb(0xec, 0xec, 0xec));
    }
    icons::paint(
        &painter,
        Icon::Kebab,
        kebab_center,
        9.0,
        Color32::from_rgb(0x55, 0x55, 0x55),
    );
    let menu = egui::Popup::menu(&kebab).show(|ui| {
        ui.set_min_width(120.0);
        let siblings = app.wb.siblings(row.id);
        let text = if siblings.is_empty() {
            text::label(Label::Delete).to_owned()
        } else {
            format!("Usuń razem z {}", siblings.join(", "))
        };
        if ui.button(text).clicked() {
            actions.delete = Some(row.id);
            ui.close();
        }
        let toggle = if visible {
            text::label(Label::HideObject)
        } else {
            text::label(Label::ShowObject)
        };
        if ui.button(crate::properties::TITLE).clicked() {
            actions.properties = Some(row.id);
            ui.close();
        }
        if ui.button(toggle).clicked() {
            actions.toggle = Some(row.id);
            ui.close();
        }
        // Classic desktop's Show Label acts on the drawing, independently of
        // the saved visibility of the label in the Algebra description.
        let c = app.wb.construction();
        let field = geo_app_core::properties::Field::ShowLabel;
        if field.supports(c, row.id) && !matches!(c.kind(row.id), Kind::Locus | Kind::PenStroke) {
            let mut shown = c.drawing_style(row.id).show_label;
            if ui.checkbox(&mut shown, field.label()).clicked() {
                actions.toggle_canvas_label = Some(row.id);
                ui.close();
            }
        }
        if let Some(mut playing) = app.wb.animation_item(row.id) {
            if ui.checkbox(&mut playing, "Animacja").clicked() {
                actions.animate = Some(row.id);
                ui.close();
            }
        }
    });
    keep || menu.is_some()
}

fn paint_edit(
    ui: &mut Ui,
    painter: &egui::Painter,
    row: &Row,
    contents: Rect,
    edit: &mut RedefineDialog,
    actions: &mut Actions,
) {
    let k = scale(ui.ctx());
    let y = head_y(row, contents, k);
    let limit = contents.left() + contents.width() / 2.0;
    let prefix = Rect::from_min_max(contents.min, Pos2::new(limit, contents.bottom()));
    let left = paint_indexed(
        &painter.with_clip_rect(prefix),
        Pos2::new(contents.left(), y),
        &format!("{} =", row.label),
        FONT * k,
    ) + 4.0;
    let field = Rect::from_min_max(
        Pos2::new(left.min(limit), y - 16.0 * k),
        Pos2::new(contents.right(), y + 16.0 * k),
    );
    let mut editor = ui.new_child(egui::UiBuilder::new().max_rect(field));
    editor.set_clip_rect(painter.clip_rect());
    let response = editor.add(
        egui::TextEdit::singleline(&mut edit.text)
            .id(row_id(&row.label).with("edit"))
            .font(FontId::proportional(FONT * k))
            .desired_width(field.width()),
    );
    response.widget_info(|| {
        egui::WidgetInfo::text_edit(true, String::new(), edit.text.clone(), "Definicja")
    });
    let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
    let escape = ui.input(|input| input.key_pressed(egui::Key::Escape));
    actions.submit_edit = response.lost_focus() && enter;
    actions.cancel_edit = response.lost_focus() && !enter || response.has_focus() && escape;
    if let Some(error) = &edit.error {
        painter.text(
            Pos2::new(contents.left(), contents.bottom() - 24.0 * k),
            Align2::LEFT_CENTER,
            error,
            FontId::proportional(14.0 * k),
            theme::ERROR,
        );
    }
}

/// A row's first line without the object's label and the assignment
/// delimiter after it: the right side the reference shows when a file saved
/// `algebraLabelVisible="false"` (`GeoElement.getLaTeXDescriptionRHS`).
fn without_label<'a>(head: &'a str, label: &str) -> &'a str {
    let Some(rest) = head.strip_prefix(label) else {
        return head;
    };
    // Description style can include the function signature in the head.
    // Coordinate style A(1, 2) has no assignment after the parentheses.
    let rest = rest
        .strip_prefix('(')
        .and_then(|args| args.split_once(')'))
        .and_then(|(_, tail)| tail.trim_start().strip_prefix('='))
        .or_else(|| rest.trim_start().strip_prefix(['=', ':']))
        .unwrap_or(rest);
    rest.strip_prefix(' ').unwrap_or(rest)
}

#[test]
fn hiding_a_label_keeps_coordinates_and_the_entire_right_hand_side() {
    assert_eq!(without_label("A(1, 2)", "A"), "(1, 2)");
    assert_eq!(without_label("A: (1, 2)", "A"), "(1, 2)");
    assert_eq!(without_label("f(x, y) = x + y", "f"), "x + y");
    assert_eq!(without_label("g: y = 2x", "g"), "y = 2x");
    assert_eq!(without_label("n =", "n"), "");
}

fn paint_math(
    painter: &egui::Painter,
    row: &Row,
    math: &RowMath,
    rect: Rect,
    right: f32,
    label_visible: bool,
) {
    let k = scale(painter.ctx());
    let x = rect.left() + TEXT_X;
    let mut start = x;
    let y = if math.show_definition {
        let head = if label_visible {
            row.head.as_str()
        } else {
            without_label(&row.head, &row.label)
        };
        paint_indexed(painter, Pos2::new(x, rect.top() + 30.0 * k), head, FONT * k);
        rect.top() + 48.0 * k + (rect.height() - 48.0 * k) / 2.0
    } else {
        rect.center().y
    };
    let label = if math.show_label {
        label_visible.then(|| format!("{} =", row.label))
    } else if math.show_definition {
        Some("=".into())
    } else {
        None
    };
    if let Some(label) = label {
        start = paint_indexed(painter, Pos2::new(x, y), &label, FONT * k) + 7.0 * k;
    }
    if start < right {
        math.formula.paint(
            painter,
            Pos2::new(start, y - math.formula.size.y / 2.0),
            theme::TEXT,
        );
    }
}

fn paint_value(
    ui: &mut Ui,
    painter: &egui::Painter,
    row: &Row,
    id: egui::Id,
    rect: Rect,
    actions: &mut Actions,
    label_visible: bool,
) -> bool {
    let mut keep = false;
    let k = scale(ui.ctx());
    let font = FontId::proportional(FONT * k);
    let head_y = head_y(row, rect, k);
    let head_pos = Pos2::new(rect.left() + TEXT_X, head_y);
    let head = if label_visible {
        row.head.as_str()
    } else {
        without_label(&row.head, &row.label)
    };
    let head_right = if row.kind == Kind::Text && row.free && !row.label.contains('_') {
        painter
            .text(
                head_pos,
                Align2::LEFT_CENTER,
                head,
                font.clone(),
                theme::TEXT,
            )
            .right()
    } else {
        paint_indexed(painter, head_pos, head, FONT * k)
    };
    let field_left = if head.is_empty() {
        head_pos.x
    } else {
        head_right + 8.0 * k
    };
    let field_width = (painter.clip_rect().right() - field_left).min(84.0 * k);
    if let Some(n) = row.free_number.filter(|_| field_width > 8.0) {
        let mut v = n;
        let speed = (n.abs() * 0.01).max(0.01);
        let r = Rect::from_min_size(
            Pos2::new(field_left, head_y - 13.0 * k),
            vec2(field_width, 26.0 * k),
        );
        let drag = if row.angle {
            angle_drag(&mut v)
        } else {
            egui::DragValue::new(&mut v).speed(speed).max_decimals(2)
        };
        // In a child of the row that does not move the row's cursor: the
        // next row starts where this one ends, as the skipped rows are
        // counted. Its id is the object's, so the field keeps its focus and
        // text when the first drawn row changes.
        let mut field = ui.new_child(
            egui::UiBuilder::new()
                .scope_id(id.with("value"))
                .max_rect(r)
                .layout(egui::Layout::centered_and_justified(
                    egui::Direction::TopDown,
                )),
        );
        field.set_clip_rect(painter.clip_rect());
        let response = field.add(drag);
        keep |= response.has_focus();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::SpinButton,
                true,
                format!("Wartość {}", row.label),
            )
        });
        if response.drag_started() {
            actions.number_drag = Some(true);
        } else if response.drag_stopped() {
            actions.number_drag = Some(false);
        }
        if response.changed() {
            actions.set_number = Some((row.id, v));
        }
    }
    if let Some(value) = &row.value {
        let y = rect.top() + 72.0 * k;
        painter.text(
            Pos2::new(rect.left() + TEXT_X, y),
            Align2::LEFT_CENTER,
            "=",
            font.clone(),
            theme::TEXT,
        );
        if row.kind == Kind::Text {
            painter.text(
                Pos2::new(rect.left() + TEXT_X + 22.0 * k, y),
                Align2::LEFT_CENTER,
                value,
                font,
                theme::TEXT,
            );
        } else {
            paint_indexed(
                painter,
                Pos2::new(rect.left() + TEXT_X + 22.0 * k, y),
                value,
                FONT * k,
            );
        }
    }

    keep
}

/// The field of a free angle: the value in radians, written and typed in
/// the unit of the document (`Kernel.angleUnit`).
fn angle_drag(value: &mut f64) -> egui::DragValue<'_> {
    use geo_app_core::describe;
    let step = if describe::angle_unit() == 1 {
        (value.abs() * 0.01).max(0.01)
    } else {
        (value.to_degrees().abs() * 0.01).max(0.01).to_radians()
    };
    egui::DragValue::new(value)
        .speed(step)
        .custom_formatter(|v, _| describe::degrees(v))
        .custom_parser(describe::parse_angle)
}

fn paint_control(
    app: &App,
    ui: &mut Ui,
    row: &Row,
    id: egui::Id,
    rect: Rect,
    actions: &mut Actions,
) -> bool {
    let c = app.wb.construction();
    let Some(control) = c.control(row.id) else {
        return false;
    };
    let caption = if control.caption.is_empty() {
        &row.label
    } else {
        &control.caption
    };
    let mut field = ui.new_child(
        egui::UiBuilder::new()
            .scope_id(id.with("control"))
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    field.set_clip_rect(field.clip_rect().intersect(rect));
    let def = c.def(row.id);
    if !matches!(def, Def::Boolean(_)) && !app.wb.is_visible(row.id) {
        field.disable();
    }
    let response = match def {
        Def::Boolean(mut value) => {
            let response = field.checkbox(&mut value, caption);
            if response.changed() {
                actions.set_boolean = Some((row.id, value));
            }
            response
        }
        Def::Button => field.add_enabled(false, egui::Button::new(caption)),
        Def::InputBox(_) => {
            let target = c.input_box_link(row.id);
            let field_label = field.label(if caption.is_empty() {
                c.label(row.id)
            } else {
                caption
            });
            match target.map(|id| (id, c.value(id))) {
                Some((id, Value::Number(value))) if c.def(id).is_free() => {
                    let angle = c.kind(id) == Kind::Angle;
                    let mut number = value;
                    let drag = if angle {
                        angle_drag(&mut number)
                    } else {
                        egui::DragValue::new(&mut number)
                    };
                    let response = field.add(drag).labelled_by(field_label.id);
                    if response.drag_started() {
                        actions.number_drag = Some(true);
                    } else if response.drag_stopped() {
                        actions.number_drag = Some(false);
                    }
                    if response.changed() {
                        actions.set_number = Some((id, number));
                    }
                    response
                }
                Some((id, _)) => field.label(geo_app_core::describe::object_text(c, id)),
                None => field
                    .add_enabled(
                        false,
                        egui::TextEdit::singleline(&mut String::new()).desired_width(84.0),
                    )
                    .labelled_by(field_label.id),
            }
        }
        _ => return false,
    };
    response.has_focus()
}

pub(crate) fn input_row(app: &mut App, ui: &mut Ui, height: f32) {
    let error_height = if app.input_error.is_some() { 26.0 } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), height + error_height),
        Sense::hover(),
    );
    let painter = ui.painter_at(rect);
    let row = Rect::from_min_size(rect.min, vec2(rect.width(), height));
    painter.vline(
        rect.left() + theme::MARKER_CELL,
        row.y_range(),
        Stroke::new(1.0, theme::SEPARATOR),
    );
    painter.hline(
        rect.x_range(),
        row.bottom() - 0.5,
        Stroke::new(1.0, theme::SEPARATOR),
    );
    icons::paint(
        &painter,
        Icon::Plus,
        Pos2::new(rect.left() + theme::MARKER_CELL / 2.0, row.center().y),
        9.0,
        theme::MUTED,
    );

    let id = input_id();
    let completion_key = crate::completion::keys(ui, id, &app.input);
    let point_definition = std::mem::take(&mut app.focus_point_definition);
    if point_definition {
        // The canvas can open the editor after this row was drawn. Focus it
        // before processing the next frame's text or Enter.
        ui.memory_mut(|memory| memory.request_focus(id));
    }
    let mut recalled_by_history = false;
    if ui.memory(|m| m.has_focus(id)) {
        let (up, down) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            )
        });
        let recalled = if up {
            app.wb.history.up(&app.input)
        } else if down {
            app.wb.history.down()
        } else {
            None
        };
        if let Some(input) = recalled.map(str::to_owned) {
            app.set_input_draft(input);
            recalled_by_history = true;
        }
    }
    let field = Rect::from_min_max(
        Pos2::new(rect.left() + TEXT_X, row.top() + 8.0),
        Pos2::new(rect.right() - 8.0, row.bottom() - 8.0),
    );
    let response = ui.put(
        field,
        egui::TextEdit::singleline(&mut app.input)
            .id(id)
            .hint_text("Wprowadź…")
            .text_color(theme::TEXT)
            .frame(egui::Frame::NONE)
            .font(FontId::proportional(FONT * scale(ui.ctx())))
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(field.width()),
    );
    response.widget_info(|| {
        egui::WidgetInfo::text_edit(
            true,
            String::new(),
            app.input.clone(),
            text::label(Label::InputHint),
        )
    });
    let focus_input = std::mem::take(&mut app.focus_input);
    if focus_input {
        response.request_focus();
    }
    if response.gained_focus() && !point_definition {
        // As in the reference, the keyboard comes up with the input row.
        app.keyboard.open = true;
    }
    let jump = if recalled_by_history {
        Some(app.input.chars().count())
    } else if response.has_focus() {
        app.cursor_request.take()
    } else {
        None
    };
    if let Some(at) = jump {
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            let at = CCursor::new(at.min(app.input.chars().count()));
            state.cursor.set_char_range(Some(CCursorRange::one(at)));
            egui::TextEdit::store_state(ui.ctx(), id, state);
        }
        app.input_cursor = at;
    } else if response.changed() {
        app.wb.history.stop_browsing();
    }
    if response.has_focus() && jump.is_none() {
        if let Some(range) =
            egui::TextEdit::load_state(ui.ctx(), id).and_then(|s| s.cursor.char_range())
        {
            app.input_cursor = range.primary.index.into();
        }
    }
    if let Some(cursor) = crate::completion::show(
        &response,
        &mut app.input,
        app.wb.construction(),
        3,
        !recalled_by_history,
        completion_key,
    ) {
        app.input_cursor = cursor;
        app.wb.history.stop_browsing();
    }
    crate::input_help::check_key(app, ui.ctx(), id);
    if response.has_focus() {
        painter.hline(
            row.x_range(),
            row.bottom() - 1.0,
            Stroke::new(2.0, theme::TOOL_ACTIVE),
        );
    }
    if response.has_focus()
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
    {
        // Escape leaves the field and puts the keyboard away.
        app.set_input_draft(String::new());
        app.input_error = None;
        app.keyboard.open = false;
        response.surrender_focus();
        return;
    }
    // If this frame just focused the editor, egui has no previous focus to lose.
    if (response.lost_focus() || point_definition) && ui.input(|i| i.key_pressed(egui::Key::Enter))
    {
        app.submit_input();
    }
    if let Some(e) = &app.input_error {
        painter.text(
            Pos2::new(rect.left() + TEXT_X, row.bottom() + 13.0),
            Align2::LEFT_CENTER,
            e,
            FontId::proportional(13.0),
            theme::ERROR,
        );
    }
}

pub(crate) fn input_id() -> egui::Id {
    egui::Id::unique("algebra_input")
}
