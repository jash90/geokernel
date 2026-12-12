//! The grid remains scrollable when the spreadsheet hides either scrollbar.

use crate::theme;
use eframe::egui::scroll_area::{ScrollAreaOutput, ScrollBarVisibility};
use eframe::egui::{Id, Rect, Role, ScrollArea, Sense, Ui, Vec2, WidgetInfo};
use geo_app_core::spreadsheet::SheetLayout;

const BAR_WIDTH: f32 = 12.0;

pub(super) struct SheetScrollArea(SheetLayout);

impl SheetScrollArea {
    pub(super) fn new(layout: SheetLayout) -> Self {
        Self(layout)
    }

    /// Shows the sheet; `initial` is the saved scroll position of the file,
    /// put in once. Returns the offset the grid ends at.
    pub(super) fn show_viewport(
        self,
        ui: &mut Ui,
        initial: Option<Vec2>,
        contents: impl FnOnce(&mut Ui, Rect),
    ) -> Vec2 {
        let Self(layout) = self;
        let visibility = if layout.horizontal_bar && layout.vertical_bar {
            ScrollBarVisibility::VisibleWhenNeeded
        } else {
            ScrollBarVisibility::AlwaysHidden
        };
        let mut area = ScrollArea::both()
            .id_salt("spreadsheet_grid")
            .scroll_bar_visibility(visibility)
            .auto_shrink([false, false])
            .min_scrolled_height(0.0)
            .animated(false);
        if let Some(initial) = initial {
            area = area
                .horizontal_scroll_offset(initial.x)
                .vertical_scroll_offset(initial.y);
        }
        if layout.horizontal_bar == layout.vertical_bar {
            let output = area.show_viewport(ui, contents);
            return output.state.clamped_offset();
        }

        // egui ties its two scrollbars to a single visibility flag. Draw the
        // requested bar and leave its scroll area in charge of wheel and touch.
        let axis = usize::from(layout.vertical_bar);
        let id = ui.make_persistent_id(("spreadsheet_scrollbar", axis));
        let offset = ui.data_mut(|data| data.remove_temp::<f32>(id));
        let area = if layout.vertical_bar {
            let area = area.max_width((ui.available_width() - BAR_WIDTH).max(0.0));
            match offset {
                Some(offset) => area.vertical_scroll_offset(offset),
                None => area,
            }
        } else {
            let area = area.max_height((ui.available_height() - BAR_WIDTH).max(0.0));
            match offset {
                Some(offset) => area.horizontal_scroll_offset(offset),
                None => area,
            }
        };
        let output = area.show_viewport(ui, contents);
        let cross = 1 - axis;
        let mut track = output.inner_rect;
        track.min[cross] = track.max[cross];
        track.max[cross] += BAR_WIDTH;
        scrollbar(ui, id, axis, track, &output);
        output.state.clamped_offset()
    }
}

fn scrollbar(ui: &Ui, id: Id, axis: usize, track: Rect, output: &ScrollAreaOutput<()>) {
    let length = track.size()[axis];
    let content = output.content_size[axis];
    let maximum = content - length;
    if length <= BAR_WIDTH || maximum <= 0.0 {
        return;
    }
    let size = (length * length / content).max(BAR_WIDTH);
    let travel = length - size;
    let offset = output.state.clamped_offset()[axis];
    let mut thumb = track.shrink(2.0);
    thumb.min[axis] = track.min[axis] + offset / maximum * travel;
    thumb.max[axis] = thumb.min[axis] + size;
    let response = ui.interact(track, id, Sense::click_and_drag());
    let caption = if axis == 1 {
        "Pionowe przewijanie arkusza"
    } else {
        "Poziome przewijanie arkusza"
    };
    response.widget_info(|| WidgetInfo::labeled(Role::ScrollBar, true, caption));
    let next = if response.dragged() {
        Some(offset + response.drag_delta()[axis] * maximum / travel)
    } else if response.clicked() {
        response
            .interact_pointer_pos()
            .map(|pos| (pos[axis] - track.min[axis] - size / 2.0) * maximum / travel)
    } else {
        None
    };
    if let Some(next) = next {
        ui.data_mut(|data| data.insert_temp(id, next.clamp(0.0, maximum)));
        ui.ctx().request_repaint();
    }
    let painter = ui.painter();
    painter.rect_filled(track, 0.0, theme::TOOLBAR_BG);
    painter.rect_filled(thumb, 3.0, theme::BORDER);
}
