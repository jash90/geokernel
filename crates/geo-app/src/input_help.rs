// The caret lookup follows AutoCompleteTextFieldD and TextFieldUtil in
// GeoGebra, commit 112919f2d450ec7430a5cd3b65dba226fdc43b74.

use crate::app::App;
use eframe::egui::{self, Key, Modifiers};

const FORMS: &str = include_str!("../../../tools/command-matrix/forms.csv");
const SCRIPT_FORMS: &str = include_str!("../../../docs/script-commands.csv");

#[derive(Clone)]
struct Help {
    syntax: Vec<String>,
}

fn id() -> egui::Id {
    egui::Id::unique("algebra_input_help")
}

pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<Help>(id()).is_some())
}

pub(crate) fn check_key(app: &App, ctx: &egui::Context, input: egui::Id) {
    if app.modal()
        || is_open(ctx)
        || !ctx.memory(|memory| memory.has_focus(input))
        || !ctx.input_mut(|events| events.consume_key(Modifiers::NONE, Key::F1))
    {
        return;
    }

    let word = word_at_caret(&app.input, app.input_cursor);
    let syntax = syntax(app, word);
    ctx.memory_mut(|memory| memory.surrender_focus(input));
    ctx.data_mut(|data| data.insert_temp(id(), Help { syntax }));
}

fn word_at_caret(text: &str, caret: usize) -> &str {
    let caret = text
        .char_indices()
        .nth(caret)
        .map_or(text.len(), |(i, _)| i);
    let before = text[..caret].trim_end_matches('[');
    let after = &text[before.len()..];
    let delimiter = |c: char| !c.is_alphanumeric() && c != '_';
    let prefix = before.rsplit(delimiter).next().unwrap_or_default();
    let suffix = after.split(delimiter).next().unwrap_or_default();
    &text[before.len() - prefix.len()..before.len() + suffix.len()]
}

fn syntax(app: &App, word: &str) -> Vec<String> {
    if word.is_empty() {
        return Vec::new();
    }
    let prefix = word.to_lowercase();
    let forms = FORMS.lines().skip(1).filter_map(|line| {
        let mut fields = line.splitn(4, ',');
        let name = fields.next()?;
        Some((name, fields.nth(2)?.trim_matches('"')))
    });
    let script_forms = SCRIPT_FORMS.lines().skip(1).filter_map(|line| {
        let mut fields = line.splitn(5, ',');
        let name = fields.next()?;
        Some((name, fields.nth(2)?))
    });
    let tools = app.wb.custom_tools();
    let Some(name) = forms
        .clone()
        .chain(script_forms.clone())
        .map(|(name, _)| name)
        .chain(tools.iter().map(|tool| tool.command.as_str()))
        .filter_map(|name| {
            let folded = name.to_lowercase();
            folded.starts_with(&prefix).then_some((folded, name))
        })
        .min()
        .map(|(_, name)| name)
    else {
        return Vec::new();
    };

    if let Some(tool) = tools.iter().find(|tool| tool.command == name) {
        let args = tool.inputs.iter().map(|input| input.type_name.as_str());
        return vec![signature(name, args)];
    }
    let mut syntax: Vec<_> = forms
        .filter(|(command, _)| *command == name)
        .flat_map(|(_, forms)| forms.split(" | "))
        .map(|form| signature(name, form.split(',').filter(|arg| *arg != "()")))
        .collect();
    for (_, args) in script_forms.filter(|(command, _)| *command == name) {
        let form = signature(name, args.split("; ").filter(|arg| *arg != "none"));
        if !syntax.contains(&form) {
            syntax.push(form);
        }
    }
    syntax
}

fn signature<'a>(name: &str, args: impl Iterator<Item = &'a str>) -> String {
    let args = args.map(|arg| format!("<{arg}>")).collect::<Vec<_>>();
    format!("{name}({})", args.join(", "))
}

pub(crate) fn show(app: &mut App, ctx: &egui::Context) {
    let Some(help) = ctx.data(|data| data.get_temp::<Help>(id())) else {
        return;
    };
    let modal = egui::Modal::new(id()).show(ctx, |ui| {
        ui.set_min_width(280.0);
        ui.heading("Pomoc wprowadzania");
        if help.syntax.is_empty() {
            ui.label("Wpisz wyrażenie lub polecenie i naciśnij Enter.");
            ui.label(
                "Aby zobaczyć składnię polecenia, ustaw kursor przy jego nazwie i naciśnij F1.",
            );
        } else {
            ui.label("Składnia");
            egui::ScrollArea::vertical()
                .max_height(280.0)
                .show(ui, |ui| {
                    for form in &help.syntax {
                        ui.monospace(form);
                    }
                });
            if let Some((name, _)) = help.syntax[0].split_once('(') {
                if FORMS.lines().skip(1).chain(SCRIPT_FORMS.lines().skip(1)).any(|line| {
                    line.split_once(',').is_some_and(|(command, _)| command == name)
                }) {
                    ui.hyperlink_to(
                        "Podręcznik GeoGebry",
                        format!("https://geogebra.github.io/docs/manual/en/commands/{name}/?redirect=pl"),
                    );
                }
            }
        }
        ui.button("OK").clicked()
    });
    let enter = ctx.input_mut(|events| events.consume_key(Modifiers::NONE, Key::Enter));
    if modal.inner || enter || modal.should_close() {
        ctx.data_mut(|data| data.remove::<Help>(id()));
        app.focus_input = true;
        app.cursor_request = Some(app.input_cursor);
    }
}
