//! The tooltips of the objects in the graphics views, and when the tooltips
//! of the window go away.

use crate::app::App;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Color32, Order, Response};
use geo_app_core::options::{Opt, TIMEOUTS};
use geo_app_core::tools::Tool;
use geo_app_core::{dock, protocol, tooltip};
use geo_kernel::kernel::{Construction, Id};
use geo_kernel::Kind;
use std::time::Duration;

/// The choices of `Opt::Tooltips`.
const ON: &str = "0";
const OFF: &str = "2";

/// When to look again whether the pointer rests.
const REST: Duration = Duration::from_millis(120);

/// The tooltip of the objects under the pointer, one line each
/// (`GeoElement.getToolTipDescriptionHTML` of the top hits): `id` is the
/// object the pointer picks, `hits` finds all it is over. With "automatic"
/// an object that leaves it open has a line while the algebra view is shown
/// (`GeoElement.showToolTipText`).
pub(crate) fn object(
    app: &mut App,
    response: &Response,
    id: Id,
    hits: impl FnOnce(&App) -> Vec<Id>,
) {
    let setting = app.wb.option_value(Opt::Tooltips);
    if setting == OFF || app.tool.tool() != Tool::Move {
        return;
    }
    let (still, down) = response
        .ctx
        .input(|i| (i.pointer.is_still(), i.pointer.any_down()));
    if down {
        return;
    }
    if !still {
        // not a frame at once, as a tooltip that waits asks for
        response.ctx.request_repaint_after(REST);
        return;
    }
    app.wb.refresh_rows();
    let mut found = hits(app);
    if !found.contains(&id) {
        found.push(id);
    }
    let app = &*app;
    let c = app.wb.construction();
    let always = setting == ON;
    let algebra = app.shows_panel(dock::ALGEBRA);
    let axes = app.first_view_decor().axes;
    let lines: Vec<Line> = top_hits(c, found)
        .into_iter()
        .filter_map(|id| line(app, id, always, algebra, axes))
        .collect();
    if lines.is_empty() {
        return;
    }
    let font = egui::TextStyle::Body.resolve(&response.ctx.global_style());
    let plain = response.ctx.global_style().visuals.text_color();
    let (job, names) = jobs(&lines, &font, plain);
    response.clone().on_hover_ui_at_pointer(|ui| {
        let galley = ui.painter().layout_job(job);
        let bold = ui.painter().layout_job(names);
        let (rect, shown) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
        let text = galley.text().to_owned();
        shown.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
        ui.painter().galley(rect.min, galley, plain);
        // the label bold, as the canvas draws a bold text: a second pass
        ui.painter()
            .galley(rect.min + egui::vec2(0.7, 0.0), bold, plain);
    });
}

/// The text of the tooltip, and the same layout with only the labels
/// visible, which goes over it once more to make them bold.
fn jobs(lines: &[Line], font: &egui::FontId, plain: Color32) -> (LayoutJob, LayoutJob) {
    let (mut job, mut names) = (LayoutJob::default(), LayoutJob::default());
    let mut add = |text: &str, color: Color32, name: bool| {
        job.append(text, 0.0, TextFormat::simple(font.clone(), color));
        let over = if name { color } else { Color32::TRANSPARENT };
        names.append(text, 0.0, TextFormat::simple(font.clone(), over));
    };
    for (n, line) in lines.iter().enumerate() {
        if n > 0 {
            add("\n", plain, false);
        }
        match line {
            Line::Plain(text) => add(text, plain, false),
            Line::Words(words, [r, g, b]) => {
                add(&format!("{} ", words.kind), plain, false);
                add(&words.name, Color32::from_rgb(*r, *g, *b), true);
                add(&words.rest, plain, false);
            }
        }
    }
    (job, names)
}

/// A line of a tooltip: the words of an object with the colour of its
/// label, or a caption or a value.
enum Line {
    Words(tooltip::Words, [u8; 3]),
    Plain(String),
}

/// `Hits.getTopHits`: the points among the hits, else the input boxes, the
/// texts or the numbers, else all.
fn top_hits(c: &Construction, hits: Vec<Id>) -> Vec<Id> {
    for kinds in [
        &[Kind::Point][..],
        &[Kind::InputBox],
        &[Kind::Text],
        &[Kind::Number, Kind::Angle],
    ] {
        let top: Vec<Id> = hits
            .iter()
            .copied()
            .filter(|&id| kinds.contains(&c.kind(id)))
            .collect();
        if !top.is_empty() {
            return top;
        }
    }
    hits
}

/// The line of `id` (`GeoElement.getTooltipText`), or none when the object
/// shows no tooltip or an empty one.
fn line(app: &App, id: Id, always: bool, algebra: bool, axes: bool) -> Option<Line> {
    let c = app.wb.construction();
    let words = || {
        let row = protocol::text_row(app.wb.current_rows(), id);
        let words = tooltip::words(c, id, protocol::definition(c, row), axes);
        let color = app.wb.palette().color(id);
        Line::Words(words, tooltip::algebra_color([color.r, color.g, color.b]))
    };
    let plain = |text: String| (!text.is_empty()).then_some(Line::Plain(text));
    match c.appearance(id).tooltip {
        Some(1) => Some(words()),
        Some(2) => None,
        Some(3) => plain(c.object_caption(id).into_owned()),
        Some(4) => plain(
            c.next_cell_tooltip(id)
                .map(|v| v.to_string())
                .unwrap_or_default(),
        ),
        _ if always || algebra => Some(words()),
        _ => None,
    }
}

/// Takes the tooltips away when the pointer rested as long as the program's
/// timeout says (`ToolTipManager.setDismissDelay`).
pub(crate) fn dismiss(app: &App, ctx: &egui::Context) {
    let timeout = Opt::TooltipTimeout.code(app.wb.options_for(Opt::TooltipTimeout));
    let Some(seconds) = TIMEOUTS
        .get(timeout)
        .and_then(|seconds| seconds.parse::<f32>().ok())
        .filter(|&seconds| seconds > 0.0)
    else {
        return;
    };
    let shown: Vec<_> = ctx
        .memory(|memory| memory.areas().visible_layer_ids())
        .into_iter()
        .filter(|layer| layer.order == Order::Tooltip)
        .collect();
    if shown.is_empty() {
        return;
    }
    let delay = ctx.global_style().interaction.tooltip_delay;
    let left = delay + seconds - ctx.input(|i| i.pointer.time_since_last_movement());
    if left > 0.0 {
        ctx.request_repaint_after(Duration::from_secs_f32(left));
        return;
    }
    ctx.graphics_mut(|graphics| {
        for layer in shown {
            *graphics.entry(layer) = Default::default();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_points_among_the_hits_are_the_top_hits() {
        let c = geo_kernel::script::load(
            "A = (0, 0)\nB = (4, 0)\ng = Line(A, B)\nh = Line(A, (0, 3))\n",
        )
        .unwrap();
        let id = |label| c.id(label).unwrap();
        // `Hits.getTopHits`: a point wins over the lines through it
        assert_eq!(top_hits(&c, vec![id("A"), id("g"), id("h")]), vec![id("A")]);
        // two lines that cross have a line each
        assert_eq!(top_hits(&c, vec![id("g"), id("h")]), vec![id("g"), id("h")]);
    }

    #[test]
    fn the_label_of_a_tooltip_is_drawn_twice() {
        let words = tooltip::Words {
            kind: "Punkt",
            name: "A".into(),
            rest: " = (1, 2)".into(),
        };
        let lines = [Line::Plain("tekst".into()), Line::Words(words, [0, 0, 255])];
        let font = egui::FontId::proportional(14.0);
        let (job, names) = jobs(&lines, &font, Color32::BLACK);
        assert_eq!(job.text, names.text);
        let shown: Vec<&str> = names
            .sections
            .iter()
            .filter(|section| section.format.color != Color32::TRANSPARENT)
            .map(|section| &names.text[section.byte_range.start.0..section.byte_range.end.0])
            .collect();
        assert_eq!(shown, ["A"]);
    }

    /// A button and an input box are objects of the construction, so the
    /// tooltip modes reach them like any other object (`GeoElement
    /// .getTooltipText`).
    #[test]
    fn the_tooltip_modes_reach_a_button_and_an_input_box() {
        use geo_app_core::properties::Field;

        let mut app = App::new(
            crate::workbench::Workbench::from_script(
                "a = 1\nb = Button(\"go\")\nf = $inputBox(a, _)",
            )
            .unwrap(),
            None,
        );
        let (b, f) = {
            let c = app.wb.construction();
            (c.id("b").unwrap(), c.id("f").unwrap())
        };
        let mode = |app: &mut App, label: &str, mode: &str| {
            app.wb
                .edit_property(&[label.to_owned()], Field::Tooltip, mode, None)
                .unwrap();
        };
        let kind = |app: &App, id, always, algebra| match line(app, id, always, algebra, false) {
            Some(Line::Words(words, _)) => Some(words.kind),
            _ => None,
        };
        // automatic: only while the algebra view is shown
        assert!(line(&app, b, false, false, false).is_none());
        assert!(line(&app, f, false, false, false).is_none());
        assert_eq!(kind(&app, b, false, true), Some("Przycisk"));
        assert_eq!(kind(&app, f, false, true), Some("Pole tekstowe"));
        // on
        assert_eq!(kind(&app, b, true, false), Some("Przycisk"));
        // off wins over on
        mode(&mut app, "b", "2");
        assert!(line(&app, b, true, true, false).is_none());
        // caption, falling back to the label
        mode(&mut app, "b", "3");
        assert!(
            matches!(line(&app, b, false, false, false), Some(Line::Plain(text)) if text == "go")
        );
        mode(&mut app, "f", "3");
        assert!(
            matches!(line(&app, f, false, false, false), Some(Line::Plain(text)) if text == "f")
        );
        // next cell: there is no object to the right
        mode(&mut app, "f", "4");
        assert!(line(&app, f, true, true, false).is_none());
    }
}
