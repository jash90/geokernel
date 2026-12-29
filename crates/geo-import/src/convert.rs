//! Turns the items of a construction into lines of the script language.
//!
//! The items arrive in construction order. Free objects (a point, a vector,
//! a number) become `A = (x, y)` and `r = 3` with the exact value of the
//! element. An expression keeps its definition and a command becomes
//! `label = Name(args)` or `{label, label} = Name(args)`. Each line is
//! executed on a scratch [`Construction`] before it is accepted, so whatever
//! the kernel cannot do is skipped with the kernel's message.

use crate::archive::AssetArchive;
use crate::export::DynamicColor;
use crate::xml::{Document, Element, Item};
use crate::{ImportError, Imported, Mismatch, Skipped};
use geo_kernel::algo::conic_nd::{ConicData, ConicType};
use geo_kernel::algo::general_conic::GeneralConicDef;
use geo_kernel::algo::measure::{distance_between_lines, MeasureDef};
use geo_kernel::algo::polygon::PolygonDef;
use geo_kernel::kernel::angle::AngleStyle;
use geo_kernel::kernel::control::{
    encode_scripts, encode_text, visibility_boolean, NumberRounding, SliderLabel,
};
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, RasterAsset};
use geo_kernel::kernel::text::{TextFont, TextOverrides, TextPosition};
use geo_kernel::kernel::tools::{find, Tools};
use geo_kernel::kernel::{Def, DrawingStyle, EquationForm};
use geo_kernel::script::equation::Style as EquationStyle;
use geo_kernel::script::saved::Property;
use geo_kernel::script::text::{
    literal as text_literal, push_escaped_char, Properties as TextProperties,
};
use geo_kernel::script::{exec, initial_output_slots, is_vector_label, multi_output_count};
use geo_kernel::{Construction, Id, Kind, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod input_links;
mod vector_starts;

/// The longest text a reason may quote from the file, in characters.
const QUOTE_CHARS: usize = 60;

/// The longest reason kept for a skipped object, in characters.
const MAX_REASON_CHARS: usize = 300;

/// The longest plain label or number passed as an ordinary command argument.
const MAX_TOKEN_BYTES: usize = 256;

/// `text`, cut to [`QUOTE_CHARS`] characters (with `...`) so that a reason
/// never grows with the input it talks about.
pub fn quote(text: &str) -> String {
    match text.char_indices().nth(QUOTE_CHARS) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

/// Runs the whole conversion.
pub fn convert(doc: Document) -> Result<Imported, ImportError> {
    convert_with_assets(doc, None, Tools::default())
}

pub(crate) fn convert_with_assets(
    doc: Document,
    archive: Option<&AssetArchive<'_>>,
    tools: Tools,
) -> Result<Imported, ImportError> {
    convert_tool(doc, archive, tools, None).map(|(mut out, kernel)| {
        out.tools = kernel.tools().clone();
        out
    })
}

/// The conversion of the construction of a custom tool with the labels
/// `inputs`, or of a document, which is `None`.
/// The layers of objects without a `<layer>` tag that the reference puts above
/// layer 0: an object it makes takes the highest layer used so far, but at
/// most `MAX_LAYERS - 1` (`ConstructionDefaults.setMaxLayerUsed`), and the
/// layer tags read before raise that (`App.updateMaxLayerUsed`). An object is made by its
/// expression or command, or by its element tag when nothing made it before.
fn untagged_layers<'a>(
    items: &'a [Item],
    elements: &BTreeMap<&'a str, &'a Element>,
) -> BTreeMap<&'a str, u8> {
    let mut highest = 0u8;
    let mut made = BTreeSet::new();
    let mut layers = BTreeMap::new();
    let mut make = |label: &'a str, highest: u8, layers: &mut BTreeMap<&'a str, u8>| {
        if made.insert(label) && highest > 0 {
            if let Some(el) = elements.get(label) {
                if el.object_style.layer.is_none() {
                    layers.insert(label, highest.min(8));
                }
            }
        }
    };
    for item in items {
        match item {
            Item::Expression { label, .. } => make(label, highest, &mut layers),
            Item::Command { outputs, .. } => {
                for label in outputs.iter().filter(|label| !label.is_empty()) {
                    make(label, highest, &mut layers);
                }
            }
            Item::Element(el) => {
                make(&el.label, highest, &mut layers);
                if el.object_style.layer.is_some() {
                    highest = highest.max(el.layer);
                }
            }
        }
    }
    layers
}

pub(crate) fn convert_tool(
    doc: Document,
    archive: Option<&AssetArchive<'_>>,
    tools: Tools,
    inputs: Option<&BTreeSet<String>>,
) -> Result<(Imported, Construction), ImportError> {
    let mut c = Converter {
        function_path_bounds: doc.function_path_bounds,
        tool_inputs: inputs.cloned().unwrap_or_default(),
        in_tool: inputs.is_some(),
        parts_along_path: inputs.is_some() || doc.names_platform,
        ..Converter::default()
    };
    c.kernel.set_tools(tools);
    c.kernel.set_file_labels(true);
    doc.options.apply_grid_spacing(&mut c.kernel);
    doc.options.apply_path_parameters(&mut c.kernel);
    let mut intersects: Vec<(Vec<String>, Vec<String>)> = Vec::new();
    if let Some(rounding) = doc
        .settings
        .significant_figures
        .map(NumberRounding::SignificantFigures)
        .or_else(|| doc.settings.decimals.map(NumberRounding::Decimals))
    {
        let property = Property::NumberRounding(rounding);
        property
            .apply(&mut c.kernel)
            .expect("rounding does not require an object");
        c.out.script.push(property.to_string());
    }
    // The reference makes roots in the view on screen and removes those that
    // the view of the file does not show when its settings follow.
    let nested = |text: &String| text.contains("Root") || text.contains("Extremum");
    // A point on an implicit curve or a locus is put on the path that the
    // view traces.
    let traced = |label: &String| {
        let mut items = doc.items.iter();
        items.any(|item| {
            matches!(item, Item::Element(element)
                if matches!(element.kind.as_str(), "implicitpoly" | "locus")
                    && element.label == *label)
        })
    };
    let counts_in_view = |item: &Item| match item {
        Item::Command { name, inputs, .. } => {
            inputs.len() == 1 && matches!(name.as_str(), "Root" | "Roots" | "Extremum")
                || name == "Point" && inputs.first().is_some_and(traced)
                || inputs.iter().any(nested)
        }
        Item::Expression { exp, .. } => nested(exp),
        Item::Element(_) => false,
    };
    if let Some(view) = doc.view.filter(|_| doc.items.iter().any(counts_in_view)) {
        let [width, height] = view.size.map(f64::from);
        let ([x, y], [xscale, yscale]) = (view.origin, view.scale);
        let property = Property::SamplingView([
            -x / xscale,
            (width - x) / xscale,
            (y - height) / yscale,
            y / yscale,
            xscale,
            yscale,
        ]);
        property
            .apply(&mut c.kernel)
            .expect("a view does not require an object");
        c.out.script.push(property.to_string());
    }
    let mut flags = Flags::default();
    let mut elements = BTreeMap::new();
    let mut repeated = BTreeSet::new();
    let mut polygon_inputs = BTreeMap::new();
    let mut images: Vec<Option<&Element>> = Vec::new();
    let mut deferred_images: BTreeMap<&str, usize> = BTreeMap::new();
    let mut image_bindings = Vec::new();
    let mut deferred_checks = Vec::new();
    let mut awaited = vector_starts::AwaitedStarts::default();
    let mut assets = ImageAssets::default();
    for item in &doc.items {
        match item {
            Item::Expression { .. } => {}
            // A command that makes several objects: every output is a label.
            Item::Command {
                name,
                inputs,
                outputs,
                ..
            } => {
                if let ("Intersect", [a, b, selector], [label]) =
                    (name.as_str(), inputs.as_slice(), outputs.as_slice())
                {
                    if a == b && selector == "1" && !label.is_empty() {
                        c.self_circle_first
                            .entry(a.clone())
                            .or_insert_with(|| label.clone());
                    }
                }
                if name == "Polygon" && inputs.len() >= 3 {
                    if let Some(label) = outputs.first() {
                        polygon_inputs.insert(label.as_str(), inputs.as_slice());
                    }
                }
                if name == "Intersect" {
                    intersects.push((inputs.clone(), outputs.clone()));
                }
                if name == "LaTeX" {
                    c.latex_command_texts.extend(outputs.first().cloned());
                }
            }
            Item::Element(el) => {
                if elements.insert(el.label.as_str(), el.as_ref()).is_some() {
                    repeated.insert(el.label.as_str());
                }
            }
        }
    }
    let undefined_in_file = |label: &str| {
        elements
            .get(label)
            .is_none_or(|el| !coords3(el).is_some_and(|[x, y, _]| x.is_finite() && y.is_finite()))
    };
    // The indexed form saves every output as a command of its own, so the
    // outputs of the commands on one operand pair are kept together.
    let mut groups: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for (inputs, outputs) in &intersects {
        let Some([first, second]) = inputs.first_chunk::<2>() else {
            continue;
        };
        let group = *groups.entry((first, second)).or_insert_with(|| {
            c.intersect_groups.push(IntersectGroup {
                first: first.clone(),
                second: second.clone(),
                undefined: Vec::new(),
            });
            c.intersect_groups.len() - 1
        });
        for label in outputs {
            let undefined = &mut c.intersect_groups[group].undefined;
            if undefined.len() < MAX_UNDEFINED_SIBLINGS && undefined_in_file(label) {
                undefined.push(label.clone());
            }
            c.intersect_siblings.insert(label.clone(), group);
        }
    }
    let saved_polygon = |el: &Element| {
        polygon_inputs.get(el.label.as_str()).and_then(|inputs| {
            inputs
                .iter()
                .map(|label| {
                    let point = elements
                        .get(label.as_str())
                        .filter(|el| el.kind == "point")?;
                    let [x, y, z] = coords3(point)?;
                    let (x, y) = (x / z, y / z);
                    (x.is_finite() && y.is_finite()).then_some([x, y])
                })
                .collect::<Option<Vec<_>>>()
        })
    };
    for item in &doc.items {
        match item {
            Item::Expression {
                label,
                exp,
                equation_type,
            } => {
                if !elements
                    .get(label.as_str())
                    .is_some_and(|el| el.export_helper)
                {
                    c.expressions.insert(label.clone(), exp.clone());
                    if let Some(kind) = equation_type {
                        c.equation_types.insert(label.clone(), *kind);
                    } else {
                        c.equation_types.remove(label);
                    }
                }
            }
            Item::Command {
                name,
                variables,
                inputs,
                outputs,
            } => {
                for input in inputs {
                    let Some(index) = deferred_images.remove(input.as_str()) else {
                        continue;
                    };
                    let el = images[index].take().expect("indexed deferred image");
                    let pending = !image_anchors_ready(&c.kernel, el);
                    c.image(el, archive, &mut assets, pending)?;
                    if pending && c.kernel.id(input).is_some() {
                        image_bindings.push(el);
                    }
                }
                let auxiliary =
                    |label: &str| elements.get(label).is_some_and(|el| el.export_helper);
                if outputs.iter().any(|label| auxiliary(label)) {
                    let outputs = outputs
                        .iter()
                        .map(|label| {
                            if auxiliary(label) {
                                String::new()
                            } else {
                                label.clone()
                            }
                        })
                        .collect::<Vec<_>>();
                    c.command(name, variables.as_deref(), inputs, &outputs, &elements)?;
                } else {
                    c.command(name, variables.as_deref(), inputs, outputs, &elements)?;
                }
            }
            Item::Element(el) => {
                if el.export_helper {
                    c.claim(&el.label)?;
                    continue;
                }
                flags.count(el);
                if el.kind == "image" && !c.produced.contains(&el.label) {
                    c.claim(&el.label)?;
                    // Load an image in construction order when its anchors are
                    // ready, so subsequent commands can use it as an input.
                    if image_anchors_ready(&c.kernel, el) {
                        c.image(el, archive, &mut assets, false)?;
                    } else {
                        deferred_images.insert(el.label.as_str(), images.len());
                        images.push(Some(el.as_ref()));
                    }
                    continue;
                }
                let points = saved_polygon(el);
                let deferred = !image_bindings.is_empty() || !awaited.is_empty();
                c.element(
                    el,
                    points,
                    f64::from(doc.settings.gui_font_size.unwrap_or(12)),
                    deferred.then_some(&mut deferred_checks),
                )?;
                c.read_vector_start(el, &mut awaited)?;
                c.read_awaited_starts(&el.label, &mut awaited)?;
                c.restore_outlying_early(el);
                c.restore_slider_early(el);
            }
        }
    }
    // Saved corner references can name points that appear later in the file.
    for el in images.into_iter().flatten() {
        c.image(el, archive, &mut assets, false)?;
    }
    // GeoGebra links saved anchor expressions after reading the construction.
    // Keep an image available to its commands while those anchors are pending.
    if !image_bindings.is_empty() {
        for el in image_bindings {
            c.image(el, archive, &mut assets, false)?;
        }
    }
    c.read_last_starts(awaited)?;
    for check in deferred_checks {
        c.check_saved_value(
            check.element,
            check.expression.as_deref(),
            check.polygon.as_deref(),
        );
    }
    c.link_input_boxes(&elements);
    for el in elements.values() {
        if !c.early_bounds.contains(&el.label) {
            c.restore_slider(el);
        }
        c.restore_random(el);
        c.restore_animation(el, doc.settings.start_animation);
        c.retain_scripts(el);
    }
    for (&label, element) in &elements {
        if let Some(condition) = &element.condition {
            if c.kernel.id(label).is_some() {
                let result = expression_line(condition).and_then(|source| {
                    visibility_boolean(&mut c.kernel, label, &source)?;
                    Ok(source)
                });
                match result {
                    Ok(source) => c.out.conditions.push((label.to_owned(), source)),
                    Err(reason) => c.out.warn(
                        format!(
                            "visibility condition for `{}`: {}",
                            quote(label),
                            quote(&reason)
                        ),
                        format!("Nie udało się wczytać warunku widoczności obiektu „{label}”."),
                    ),
                }
            }
        }
    }
    // A text start point may be named later in the construction.
    for el in elements.values() {
        c.apply_text_position(el);
    }
    let mut expressions = StyleExpressions::default();
    let untagged_layers = untagged_layers(&doc.items, &elements);
    for el in elements.values() {
        let Some(id) = c.kernel.id(&el.label) else {
            continue;
        };
        let default_style = c.kernel.drawing_style(id);
        let layer = untagged_layers
            .get(el.label.as_str())
            .copied()
            .unwrap_or(el.layer);
        let mut style = DrawingStyle {
            layer,
            ..default_style
        };
        // Labels and thickness can be edited on the canvas. The other
        // saved properties still retain their original export representation.
        let mut saved_style = el.object_style.clone();
        if c.kernel.is_drawn_number(id) {
            // ConsElementXMLHandler restores objColor alpha through
            // Float.parseFloat, including on an already visible chart.
            saved_style.alpha = saved_style.alpha.map(|a| f64::from(a as f32));
        }
        if el.kind == "list"
            && c.kernel
                .list_type(id)
                .and_then(Kind::list_type_name)
                .is_some()
        {
            saved_style.remove_live_list_type();
        }
        if c.kernel.kind(id) == Kind::PolyLine && saved_style.views.unwrap_or_default() & 12 == 0 {
            // ConsElementXMLHandler initializes polylines as hidden in 3D.
            saved_style.views = Some(saved_style.views.unwrap_or_default() | 8);
        }
        if let Some(mode) = saved_style.label_mode.as_mut() {
            let default = geo_kernel::kernel::appearance::default_label_mode(&c.kernel, id);
            *mode = geo_kernel::kernel::control::resolve_label_mode(*mode, default);
        }
        saved_style.literal_expression = c.literal_expressions.contains(&el.label);
        if untagged_layers.contains_key(el.label.as_str()) {
            saved_style.layer = Some(layer);
        }
        style.show_label = el.label_shown.unwrap_or(style.show_label);
        // ConsElementXMLHandler.handleSlider reads the bounds before
        // the required width. A bounds-only tag can drive an optimizer
        // even though the reader never completed a track layout.
        let numeric_track = el.kind == "numeric"
            && saved_style
                .slider
                .as_deref()
                .is_some_and(|s| s.width.is_some());
        // Classic loads GeoAngle with its angle class default, including
        // angles shown as sliders. An explicit track width always wins.
        style.line_thickness = match el.thickness {
            Some(width) => width,
            // The XML reader starts a numeric at four. Drawing an
            // uncoloured slider can still give it the slider default.
            None if numeric_track => 4,
            None if el.kind == "angle" => DrawingStyle::GRAPHICS_THICKNESS,
            None => style.line_thickness,
        };
        // ConsElementXMLHandler.finish defaults only numeric two-variable
        // functions to zero width. Even a type-only lineStyle suppresses it.
        if !el.line_style_seen && c.kernel.is_numeric_two_variable_function(id) {
            style.line_thickness = 0;
            saved_style.line = Some(crate::export::LineStyle {
                thickness: Some(0),
                ..Default::default()
            });
        }
        saved_style.show_label = el.label_shown;
        saved_style.untagged = el.shown.is_none();
        // An independent typed constant can change numeric class on
        // read. Use the new class defaults even when the file only
        // contains the previous class's empty slider layout.
        if c.changed_scalar_classes.contains_key(&id)
            && c.kernel.is_free_scalar(id)
            && el.shown != Some(true)
            && !c.kernel.has_slider_bounds(id)
        {
            if c.kernel.kind(id) == Kind::Angle {
                saved_style.untagged = false;
                if saved_style.line.is_none() {
                    style.line_thickness = DrawingStyle::GRAPHICS_THICKNESS;
                    saved_style.line = Some(crate::export::LineStyle {
                        thickness: Some(style.line_thickness),
                        ..Default::default()
                    });
                }
            } else if el.kind == "angle"
                && el
                    .slider
                    .as_ref()
                    .is_none_or(|ends| ends.iter().all(Option::is_none))
            {
                saved_style.slider = None;
                saved_style.line = None;
            }
        }
        // The reader opens every element at line opacity 255. At the end of
        // a number with a `<slider>` tag and no line opacity it moves the
        // alpha of the background into the line opacity, or takes 100 without
        // one (`ConsElementXMLHandler`); a number writes its opacity always.
        if matches!(el.kind.as_str(), "numeric" | "angle") {
            let slider = saved_style.slider.is_some();
            if numeric_track && saved_style.line.is_none() {
                saved_style.line = Some(crate::export::LineStyle {
                    thickness: Some(style.line_thickness),
                    ..Default::default()
                });
            }
            let background = saved_style.background;
            if let Some(line) = saved_style.line.as_mut().filter(|l| l.opacity.is_none()) {
                line.opacity = Some(match background {
                    Some([.., alpha]) if slider => i32::from(alpha),
                    _ if slider => 100,
                    _ => 255,
                });
                if let Some(background) = saved_style.background.as_mut().filter(|_| slider) {
                    background[3] = 255;
                }
            }
        }
        if c.kernel.control(id).is_none() {
            saved_style.caption.clone_from(&el.caption);
        }
        let label = quote(&el.label);
        // `AlgoInputBox.compute` clears the edit in progress of a field once
        // its linked object is defined, which the update after loading does.
        let edit_cleared = match c.kernel.def(id) {
            Def::InputBox(Some(link)) => c.kernel.value(link).is_defined(),
            _ => false,
        };
        if let Some(properties) = saved_style.preserved.as_deref_mut() {
            properties.retain_effective_chart_images();
            properties.retain(|tag| {
                if edit_cleared && tag.name == "tempUserInput" {
                    return false;
                }
                // The XML reader reports a nonnumeric step even when
                // it can keep the point with a constant NaN increment.
                let check_step =
                    tag.name == "incrementY" && tag.attr("val").is_some_and(|s| s.trim() != "NaN");
                if !tag.validate_import(&c.kernel, id, &mut expressions) {
                    c.out.warn(
                        format!("{} of `{label}`: unsupported saved attributes", tag.name),
                        format!(
                            "Pominięto nieobsługiwane atrybuty znacznika <{}> obiektu „{label}”.",
                            tag.name
                        ),
                    );
                    return false;
                }
                if check_step && tag.attr("val") == Some("NaN") {
                    c.out.warn(
                        format!("incrementY of `{label}`: nonnumeric expression read as NaN"),
                        format!(
                            "Krok pionowy punktu „{label}” nie jest liczbą. Przyjęto wartość NaN."
                        ),
                    );
                }
                // An explicitly cleared bar loses its empty name on read.
                if tag.is_chart_image() && tag.attr("value") == Some("") {
                    return false;
                }
                if let Some(name) = tag.chart_image_name() {
                    if crate::widget_icons::find(name).is_some() {
                        return true;
                    }
                    match assets.load(&mut c.kernel, archive, name) {
                        Ok(asset) => tag.set_chart_image(asset),
                        Err(reason) => {
                            c.out.warn(
                                format!(
                                    "chart image of `{label}` (`{}`): {}",
                                    quote(name),
                                    quote(&reason)
                                ),
                                format!("Nie udało się wczytać obrazu „{name}” wykresu „{label}”."),
                            );
                            // `ChartStyle.setBarImage` keeps the name of a
                            // picture the archive does not hold and `barXML`
                            // saves it again, while Desktop reports it missing.
                            // Only such a name stays, as text: an entry that is
                            // too large or does not decode leaves nothing, and
                            // neither does a name that is not plainly relative.
                            let absent = archive.is_none_or(|archive| !archive.holds(name));
                            if !absent || !crate::properties::missing_image_name(name) {
                                return false;
                            }
                            tag.set_missing_chart_image();
                        }
                    }
                }
                true
            });
            if let Some(chart) = c.kernel.chart(id) {
                let value = el.value.as_deref().map(str::trim);
                properties.read_chart_parts(chart.parts(), value == Some("NaN"));
            }
        }
        saved_style.saved_angle_style = c.kernel.angle_style(id);
        if let Some(name) = el.widget_icon.as_deref().filter(|name| !name.is_empty()) {
            let kind = c.kernel.kind(id);
            if crate::widget_icons::resource_name(name) {
                saved_style.widget_icon = crate::widget_icons::asset(name).map(|icon| (kind, icon));
                saved_style.widget_icon_path = Some((kind, name.to_owned()));
            } else {
                match assets.load(&mut c.kernel, archive, name) {
                    Ok(asset) => saved_style.widget_icon = Some((kind, asset)),
                    Err(reason) => c.out.warn(
                        format!("icon of `{label}`: {}", quote(&reason)),
                        format!("Nie udało się wczytać ikony obiektu „{label}”."),
                    ),
                }
            }
        }
        if let Some(dynamic) = saved_style.dynamic_color.take() {
            match expressions.dynamic_color(&c.kernel, &dynamic) {
                Ok(dynamic) => saved_style.dynamic_color = Some(Box::new(dynamic)),
                Err(reason) => c.out.warn(
                    format!("dynamic colour of `{label}`: {}", quote(&reason)),
                    format!("Nie udało się wczytać koloru dynamicznego obiektu „{label}”."),
                ),
            }
        }
        if let Some(fill) = saved_style.fill.as_deref_mut() {
            use crate::export::{Fill, FillImage};
            let image = match fill.image.take() {
                Some(FillImage::Internal(name)) if name.is_empty() => {
                    // FillingModel.applyImage("") keeps the image pattern.
                    fill.image_name = Some(name);
                    Ok(None)
                }
                Some(FillImage::Internal(name)) if name.starts_with(FillImage::INTERNAL_ROOT) => {
                    Ok(Some(FillImage::Internal(name)))
                }
                Some(FillImage::Internal(name)) => {
                    assets.load(&mut c.kernel, archive, &name).map(|asset| {
                        fill.image_name = Some(name);
                        Some(FillImage::Raster(asset))
                    })
                }
                other => other.map(Some).ok_or_else(|| "no image is named".into()),
            };
            match image {
                Ok(image) => fill.image = image,
                Err(reason) if fill.pattern == Fill::IMAGE_PATTERN => {
                    c.out.warn(
                        format!(
                            "the image fill of `{label}` is not kept: {}",
                            quote(&reason)
                        ),
                        format!("Nie udało się wczytać wypełnienia obrazem obiektu „{label}”."),
                    );
                    fill.pattern = 0;
                }
                Err(_) => {}
            }
        }
        if c.kernel.kind(id) == Kind::Sector {
            style.sector_outline_only = saved_style.alpha.is_some_and(|alpha| alpha <= 0.0)
                && saved_style.fill.as_ref().is_none_or(|fill| {
                    matches!(fill.pattern, 0 | crate::export::Fill::IMAGE_PATTERN)
                });
        }
        // A caption taken from a text that is not there is dropped, as the
        // reference reader drops it.
        if let Some(caption) = saved_style.dynamic_caption.take() {
            if c.kernel
                .id(&caption)
                .is_some_and(|text| c.kernel.kind(text) == Kind::Text)
            {
                saved_style.dynamic_caption = Some(caption);
            } else {
                c.out.warn(
                    format!("dynamic caption of `{label}`: `{}` is not a text", quote(&caption)),
                    format!("Nie udało się wczytać podpisu obiektu „{label}”. „{caption}” nie jest tekstem."),
                );
            }
        }
        // The reference reader gives up the whole file at such a tag.
        if let Some(tag) = el.reader_stops.first() {
            return Err(ImportError::UnreadableTag {
                label: label.to_owned(),
                tag: (*tag).into(),
            });
        }
        let mut automatic_source = None;
        if let Some(mut animation) = el.slider_animation.clone() {
            let mut automatic = false;
            for (text, what) in [
                (&mut animation.step, "step"),
                (&mut animation.speed, "speed"),
            ] {
                let Some(source) = text.take() else { continue };
                match expressions.checked_channel(
                    &c.kernel,
                    &source,
                    geo_kernel::expr::numeric_style_value,
                ) {
                    Ok((source, value)) => {
                        automatic |= what == "step" && value.is_nan();
                        *text = Some(source);
                    }
                    Err(reason) => c.out.warn(
                        format!("animation {what} of `{label}`: {}", quote(&reason)),
                        format!(
                            "Nie udało się wczytać {} animacji obiektu „{label}”.",
                            if what == "step" {
                                "kroku"
                            } else {
                                "prędkości"
                            }
                        ),
                    ),
                }
            }
            if el.slider.is_some() {
                // In the absence of an XML step a new angle keeps its
                // default increment of one degree. A number stays automatic.
                if animation.step.is_none() {
                    animation.step = c.kernel.default_slider_step(id).map(|s| s.to_string());
                } else if automatic {
                    // processAnimationStepList marks a step automatic
                    // when it is NaN at load. Infinity stays attached.
                    // The property panel still distinguishes an
                    // anonymous literal from a dependent step.
                    automatic_source = animation.step.take();
                    let property = Property::SliderIncrement {
                        label: el.label.clone(),
                        step: None,
                    };
                    if property.apply(&mut c.kernel).is_ok() {
                        c.out.script.push(property.to_string());
                    }
                }
                c.out.slider_animation.insert(el.label.clone(), animation);
            } else {
                saved_style.animation = Some(Box::new(animation));
            }
        } else if !c.produced.contains(&el.label) && !c.element_made.contains(&el.label) {
            // GeoElement.needsAnimationAttributes includes independent equations
            // and functions even when they are fixed.
            let independent = match c.kernel.def(id) {
                Def::Equation(_) if c.kernel.kind(id) == Kind::Line => {
                    c.kernel.is_independent_equation(id)
                }
                Def::Expr(_) => c
                    .kernel
                    .function_formula_inputs(id)
                    .is_some_and(<[_]>::is_empty),
                _ => false,
            };
            if independent {
                saved_style.animation = Some(Box::new(crate::export::SliderAnimation {
                    step: Some("0.1".into()),
                    speed: None,
                    mode: 0,
                    playing: false,
                }));
            }
        }
        let canvas_property = match c.kernel.def(id) {
            // a free angle with an interval is a slider too
            def if def.free_scalar().is_some() && el.slider.is_some() => {
                if let Some(mode) = saved_style.label_mode {
                    let property = Property::SliderLabel {
                        label: el.label.clone(),
                        presentation: SliderLabel {
                            mode,
                            caption: el.caption.as_str().into(),
                        },
                    };
                    property
                        .apply(&mut c.kernel)
                        .expect("the slider was just checked");
                    c.out.script.push(property.to_string());
                }
                use geo_kernel::kernel::control::SliderStyle;
                let layout = saved_style.slider.as_deref().filter(|layout| {
                    layout.absolute || layout.width.is_some() || layout.position.is_some()
                });
                let absolute = layout.is_none_or(|layout| layout.absolute);
                let flags = layout.and_then(|layout| layout.flags);
                let step_source = c
                    .out
                    .slider_animation
                    .get(&el.label)
                    .and_then(|animation| animation.step.as_deref())
                    .or(automatic_source.as_deref());
                // an angle's increment may be saved in degrees, `5°`
                let step = step_source
                    .and_then(|step| {
                        geo_kernel::expr::plain_number(step).or_else(|| {
                            // A numeric slider displays a degree expression
                            // as written. Retain its unit on a fresh read.
                            if c.kernel.kind(id) != Kind::Angle {
                                return None;
                            }
                            let degrees =
                                geo_kernel::expr::plain_number(step.strip_suffix('°')?.trim())?;
                            Some(degrees.to_radians())
                        })
                    })
                    .filter(|step| step.is_finite());
                style.show_label = el.label_shown.unwrap_or(style.show_label);
                let style = SliderStyle {
                    position: layout
                        .and_then(|layout| layout.position)
                        .filter(|[x, y]| x.is_finite() && y.is_finite())
                        .map(|[x, y]| (x, y)),
                    absolute,
                    width: layout
                        .and_then(|layout| layout.width)
                        .filter(|v| v.is_finite())
                        .unwrap_or(if absolute { 200.0 } else { 4.0 }),
                    horizontal: flags.is_none_or(|flags| flags.horizontal),
                    fixed: flags.is_some_and(|flags| flags.fixed)
                        || saved_style.fixed == Some(true),
                    knob_size: saved_style.knob_size.filter(|v| v.is_finite()),
                    step,
                    step_expression: step_source.filter(|_| step.is_none()).map(Into::into),
                };
                (style != SliderStyle::default()).then(|| Property::SliderStyle {
                    label: el.label.clone(),
                    style,
                })
            }
            Def::InputBox(_) => {
                style.show_label = el.label_shown.unwrap_or(style.show_label);
                let mut input = geo_kernel::kernel::control::InputBoxStyle {
                    independent: !c.produced.contains(&el.label),
                    ..Default::default()
                };
                input.position = el.label_offset.unwrap_or(if input.independent {
                    [0, 0]
                } else {
                    input.position
                });
                input.length = el.input_box_length.unwrap_or(input.length);
                Some(Property::InputBoxStyle {
                    label: el.label.clone(),
                    style: input,
                })
            }
            // ConsElementXMLHandler accepts a checkbox tag on any
            // GeoBoolean, including a comparison with an algorithm.
            _ if c.kernel.kind(id) == Kind::Boolean => {
                style.show_label = el.label_shown.unwrap_or(style.show_label);
                let checkbox = geo_kernel::kernel::control::CheckboxStyle {
                    position: el.label_offset,
                    // `GeoBoolean` starts with `checkboxFixed = true`
                    // and `getStyleXML` writes `<checkbox fixed="true"/>`
                    // for a locked box only, so an element without the
                    // tag is a locked box. A tag without fixed="true"
                    // frees it.
                    // The independent object's <fixed> protects the
                    // value and has no bearing on the screen position.
                    fixed: saved_style.checkbox_fixed.unwrap_or(true),
                };
                // A free check box is a canvas control and always carries
                // its style line. A Boolean value with a definition is no
                // control (`GeoBoolean.showInEuclidianView` needs
                // `isIndependent()`): its constructor state, locked and
                // without a place, is what the kernel holds already, so
                // only a file that changes it (`<checkbox fixed="false"/>`
                // or a `<labelOffset>`) adds a line. Otherwise the script
                // of a plain comparison stays definitions only.
                let control = matches!(c.kernel.def(id), Def::Boolean(_));
                (control || checkbox != c.kernel.checkbox_style(id)).then(|| {
                    Property::CheckboxStyle {
                        label: el.label.clone(),
                        style: checkbox,
                    }
                })
            }
            _ => None,
        };
        if let Some(property) = canvas_property {
            property
                .apply(&mut c.kernel)
                .expect("the control kind was just checked");
            c.out.script.push(property.to_string());
        }
        c.out.object_styles.insert(el.label.clone(), saved_style);
        if let Some([x, y]) = el.label_offset.filter(|&position| {
            position != [0, 0] && !matches!(c.kernel.def(id), Def::Boolean(_) | Def::InputBox(_))
        }) {
            c.out
                .label_offsets
                .insert(el.label.clone(), (f64::from(x), f64::from(y)));
        }
        if style != default_style {
            c.kernel.set_drawing_style(id, style);
            c.out.script.push(
                Property::DrawingStyle {
                    label: el.label.clone(),
                    style,
                }
                .to_string(),
            );
        }
    }
    // A spreadsheet lookup can acquire its value when the XML defines a
    // cell later in the construction. Recheck those results after loading.
    c.out.locus_readers = c.kernel.locus_reader_positions(|label| {
        let el = elements.get(label)?;
        if el.kind != "point" {
            return None;
        }
        let [x, y, z] = coords3(el)?;
        let point = [x / z, y / z];
        point.iter().all(|n| n.is_finite()).then_some(point)
    });
    // The moving point of a locus can be saved where one of its loci put it,
    // or where reading the file does, and so can what reads the point.
    if !c.out.mismatched.is_empty() {
        let mut drivers = c.kernel.placed_locus_drivers();
        let cells = c.kernel.spreadsheet_cells().map(|(_, id)| id);
        let mut later = c
            .kernel
            .everything_below(cells.chain(drivers.iter().copied()));
        later.extend(&drivers);
        // A locus that moved a point can be deleted before the file is saved.
        let mismatched = c.out.mismatched.iter();
        drivers.extend(mismatched.filter_map(|mismatch| c.kernel.id(&mismatch.label)));
        let fits = |kernel: &Construction, id: Id| {
            let label = kernel.label(id);
            let expression = c.expressions.get(label).map(String::as_str);
            elements
                .get(label)
                .is_some_and(|el| cross_check(el, kernel, id, expression, None).is_none())
        };
        c.kernel.check_locus_driver_places(
            &drivers,
            &c.out.locus_readers,
            fits,
            |kernel, readers| {
                c.out.mismatched.retain(|mismatch| {
                    kernel.id(&mismatch.label).is_none_or(|id| {
                        !(later.contains(&id) || readers.contains(&id)) || !fits(kernel, id)
                    })
                });
            },
        );
    }
    for (address, input) in doc.spreadsheet_cells {
        if doc.archive_spreadsheet_cells.contains(&address) {
            if let Some(id) = c.kernel.spreadsheet_cell(address) {
                // Older exports could retain the typed literal after a
                // change in Algebra. Keep the saved construction value.
                let source = input.strip_prefix('=').unwrap_or(&input).trim();
                let stale = match c.kernel.def(id) {
                    Def::Number(saved) => source.parse::<f64>().is_ok_and(|typed| typed != saved),
                    Def::Angle(saved) => source.strip_suffix('°').is_some_and(|source| {
                        source
                            .trim()
                            .parse::<f64>()
                            .is_ok_and(|typed| typed.to_radians() != saved)
                    }),
                    Def::FreePoint { x, y } => source
                        .strip_prefix('(')
                        .and_then(|s| s.strip_suffix(')'))
                        .and_then(|s| s.split_once(','))
                        .and_then(|(a, b)| {
                            Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?))
                        })
                        .is_some_and(|typed| typed != (x, y)),
                    _ => false,
                };
                // The main document already reconstructed the cell and
                // its style. The private entry supplies only editor text.
                if !stale {
                    let property = Property::CellInput {
                        label: address.label(),
                        input,
                    };
                    match property.apply(&mut c.kernel) {
                        Ok(()) => c.out.script.push(property.to_string()),
                        Err(reason) => c.out.skipped.push(Skipped {
                            label: address.label(),
                            kind: "cell".into(),
                            reason,
                        }),
                    }
                }
                continue;
            }
        }
        let line = geo_kernel::spreadsheet::edit_line(address, &input);
        match geo_kernel::script::exec(&mut c.kernel, &line) {
            Ok(_) => c.out.script.push(line),
            Err(reason) => c.out.skipped.push(Skipped {
                label: address.label(),
                kind: "cell".into(),
                reason,
            }),
        }
    }
    // A document keeps the script and the tools only. A macro needs its
    // kernel, so never move its objects while checking saved values.
    if !c.in_tool && !c.out.mismatched.is_empty() && c.kernel.has_tangents() {
        let agrees = |kernel: &Construction, id| {
            let label = kernel.label(id);
            // The map contains only the last occurrence. It cannot
            // explain a mismatch on an earlier element of that name.
            if repeated.contains(label) {
                return false;
            }
            let Some(el) = elements.get(label) else {
                return true;
            };
            let expression = c.expressions.get(label).map(String::as_str);
            cross_check(el, kernel, id, expression, saved_polygon(el).as_deref()).is_none()
        };
        let mut suspects: Vec<_> = c
            .out
            .mismatched
            .iter()
            .filter_map(|mismatch| c.kernel.id(&mismatch.label))
            .filter(|&id| !agrees(&c.kernel, id))
            .collect();
        suspects.sort_unstable();
        let reader_cost = |label: &str| polygon_inputs.get(label).map_or(0, |points| points.len());
        let verified = c
            .kernel
            .check_nested_tangents(&suspects, reader_cost, agrees);
        c.out.mismatched.retain(|mismatch| {
            c.kernel
                .id(&mismatch.label)
                .is_none_or(|id| !verified.contains(&id) || suspects.binary_search(&id).is_err())
        });
    }
    // XML restores the common tangent order after the last label in
    // the file is known. A newly visible slot must not take the name
    // of an object that follows the Tangent command.
    c.out.script.extend(c.contact_orders);
    if c.read_path_projections && c.kernel.reset_path_projections() {
        c.out
            .script
            .push(Property::ResetPathProjections.to_string());
    }
    if c.kernel.reset_graph_guards() {
        c.out.script.push(Property::ResetGraphGuards.to_string());
    }
    // Desktop constructs dependent function bodies before it updates
    // the direct numeric readers. A script runs in declaration order.
    if c.kernel.function_calls_out_of_order()
        && c.kernel
            .reset_command_variables()
            .map_err(ImportError::Internal)?
    {
        c.out
            .script
            .push(Property::ResetCommandVariables.to_string());
    }
    let mut out = c.out;
    out.settings = doc.settings;
    out.cas_rows = doc.cas_rows;
    out.cas_visible = doc.cas_visible;
    out.toolbars = doc.toolbars;
    out.layout = doc.layout.filter(|layout| !layout.panels.is_empty());
    out.second_view = doc.second_view;
    out.spreadsheet_view = doc.spreadsheet_view;
    out.protocol = doc.protocol;
    if let Some(bar) = &mut out.protocol.navigation {
        bar.through_step = bar.step.map_or_else(Vec::new, |step| {
            crate::protocol::through_step(&doc.items, step)
        });
    }
    out.options = doc.options;
    out.options.complete();
    out.view = doc.view;
    if out.settings.continuous {
        out.warn(
            "the construction was saved with continuity on; the kernel does not use it, so \
             the choice between two intersection points can differ from what the file shows"
                .into(),
            "Konstrukcję zapisano z włączoną ciągłością. Wybór punktów przecięcia może różnić się od zapisanego.".into(),
        );
    }
    if doc.constructions > 1 {
        out.notes.push(format!(
            "the file has {} construction sections; their elements are appended one after \
             the other, as the reader of the format does",
            doc.constructions
        ));
    }
    flags.notes(&mut out.notes);
    Ok((out, c.kernel))
}

/// The evaluation work all style expressions of one document may take
/// together, on import and again on each export: the budget of a single
/// evaluation. Past it the remaining expressions are not kept.
pub const STYLE_EVALUATION_WORK: u64 = geo_kernel::expr::MAX_EVALUATION_WORK;

/// Evaluates the numeric expressions of saved styles (dynamic colour
/// channels, animation steps and speeds) within one budget per document.
pub struct StyleExpressions {
    used: u64,
    budget: u64,
}

impl Default for StyleExpressions {
    fn default() -> Self {
        Self::with_budget(STYLE_EVALUATION_WORK)
    }
}

impl StyleExpressions {
    /// A budget other than [`STYLE_EVALUATION_WORK`], for tests.
    pub fn with_budget(budget: u64) -> Self {
        Self { used: 0, budget }
    }

    /// The work done so far, in the units of the kernel's evaluation budget.
    pub fn work(&self) -> u64 {
        self.used
    }

    /// A saved numeric expression in the kernel's syntax, when the kernel
    /// evaluates it as arithmetic over the construction. Its current value
    /// does not matter: an expression whose inputs are undefined right now
    /// is kept, as the reference reader keeps it.
    pub fn number(&mut self, c: &Construction, source: &str) -> Result<String, String> {
        self.checked_channel(c, source, geo_kernel::expr::numeric_style_value)
            .map(|(line, _)| line)
    }

    fn checked_channel(
        &mut self,
        c: &Construction,
        source: &str,
        evaluate: impl FnOnce(&Construction, &str, u64) -> Option<f64>,
    ) -> Result<(String, f64), String> {
        if self.used >= self.budget {
            return Err("the style expressions of the file exceed the evaluation budget".into());
        }
        let line = expression_line(source)?;
        let before = geo_kernel::expr::work_done();
        let value = evaluate(c, &line, self.budget - self.used);
        // A parsed expression costs at least one unit, so that a file of
        // many cheap ones is bounded as well.
        self.used += (geo_kernel::expr::work_done() - before).max(1);
        // A command the kernel parses without running it is refused by
        // the kernel itself, whatever value it would give.
        value
            .map(|value| (line, value))
            .ok_or_else(|| format!("`{source}` is not a number of the construction"))
    }

    fn charge_source(&mut self, source: &str) -> Result<(), String> {
        self.used = self.used.saturating_add((source.len() as u64).max(1));
        if self.used > self.budget {
            return Err("the style expressions of the file exceed the evaluation budget".into());
        }
        Ok(())
    }

    /// The saved point increment and the lists it requires.
    pub fn point_increment(
        &mut self,
        c: &Construction,
        source: &str,
    ) -> Result<(String, Vec<Id>), String> {
        self.read_point_increment(c, source, true)
    }

    pub(super) fn read_point_increment(
        &mut self,
        c: &Construction,
        source: &str,
        initial: bool,
    ) -> Result<(String, Vec<Id>), String> {
        use geo_kernel::expr::{validate_point_increment, work_done, PointIncrement};

        self.charge_source(source)?;
        let line = normalized_expression_line(source, true)?;
        let remaining = self.budget - self.used;
        let before = work_done();
        let increment = if initial {
            validate_point_increment(c, &line, remaining)
        } else {
            geo_kernel::expr::validate_live_point_increment(c, &line, remaining)
        };
        if remaining != 0 && !matches!(increment, Ok(Some(PointIncrement::ListLength(_)))) {
            self.used += (work_done() - before).max(1);
        }
        match increment? {
            Some(PointIncrement::Scalar) => {
                let saved = if line.contains('[') {
                    expression_line(source)?
                } else {
                    line
                };
                Ok((saved, Vec::new()))
            }
            Some(PointIncrement::ListLength(id)) => {
                let label = c.label(id);
                let saved = if "Length[]".len() + label.len() <= crate::xml::MAX_ATTRIBUTE_BYTES {
                    format!("Length[{label}]")
                } else {
                    source.trim().to_owned()
                };
                Ok((saved, vec![id]))
            }
            Some(PointIncrement::ConstantNaN) => Ok(("NaN".to_owned(), Vec::new())),
            Some(PointIncrement::ListExpression(lists)) => Ok((source.trim().to_owned(), lists)),
            None if remaining == 0 => {
                Err("the style expressions of the file exceed the evaluation budget".into())
            }
            None => Err(format!("`{source}` is not a number of the construction")),
        }
    }

    /// A dependent start point expressed as supported geometry over named
    /// objects. Charge parsing even if the expression is later rejected.
    pub fn point(&mut self, c: &Construction, source: &str) -> Result<(String, Vec<Id>), String> {
        self.charge_source(source)?;
        let line = expression_line(source)?;
        let inputs = geo_kernel::expr::arithmetic_point_inputs(c, &line)
            .ok_or_else(|| "expected a point expression over the construction".to_owned())?;
        Ok((line, inputs))
    }

    /// The channels of a dynamic colour as expressions the kernel evaluates.
    pub fn dynamic_color(
        &mut self,
        c: &Construction,
        saved: &DynamicColor,
    ) -> Result<DynamicColor, String> {
        let mut channel = |source: &str| {
            self.checked_channel(c, source, |c, line, work| {
                // Validate Random without consuming a draw on import/export.
                if let Some([low, _]) = geo_kernel::kernel::appearance::random_color_bounds(line) {
                    return Some(low);
                }
                geo_kernel::expr::numeric_style_value(c, line, work)
            })
            .map(|(line, _)| line)
        };
        Ok(DynamicColor {
            red: channel(&saved.red)?,
            green: channel(&saved.green)?,
            blue: channel(&saved.blue)?,
            alpha: saved.alpha.as_deref().map(channel).transpose()?,
            space: saved.space,
        })
    }

    /// Uses the XML template for a validated expression that will be written.
    pub fn format_xml(&mut self, c: &Construction, source: &str) -> Option<String> {
        self.formatted(c, source, Construction::presentation_expression_xml)
    }

    pub(crate) fn slider_xml(&mut self, c: &Construction, source: &str) -> Option<String> {
        self.formatted(c, source, Construction::slider_expression_xml)
    }

    fn formatted(
        &mut self,
        c: &Construction,
        source: &str,
        format: fn(&Construction, &str) -> Option<String>,
    ) -> Option<String> {
        self.charge_source(source).ok()?;
        format(c, source)
            .or_else(|| {
                // The template does not know every condition with a text.
                let texts = crate::export::literal_texts(source);
                (texts != source).then(|| texts.into_owned())
            })
            .filter(|text| text.len() <= crate::xml::MAX_ATTRIBUTE_BYTES)
    }
}

/// Properties of elements that no value depends on and the kernel has no
/// place for; only counted.
#[derive(Default)]
struct Flags {
    fixed: usize,
    auxiliary: usize,
    start_points: usize,
    has_scripts: bool,
}

impl Flags {
    fn count(&mut self, el: &Element) {
        self.fixed += el.fixed as usize;
        self.auxiliary += el.auxiliary as usize;
        self.start_points += el.start_point as usize;
        self.has_scripts |= !el.scripts.is_empty();
    }

    fn notes(&self, notes: &mut Vec<String>) {
        if self.has_scripts {
            notes.push("object scripts stay off until you allow them".into());
        }
        for (n, what) in [
            (self.fixed, "fixed objects"),
            (self.auxiliary, "auxiliary objects"),
            (self.start_points, "objects with a start point"),
        ] {
            if n > 0 {
                notes.push(format!("the file has {n} {what}"));
            }
        }
    }
}

fn image_anchors_ready(kernel: &Construction, element: &Element) -> bool {
    element.image.as_ref().is_none_or(|image| {
        image.start_points.iter().all(|(_, corner)| match corner {
            ImageCorner::Coordinates(_) => true,
            ImageCorner::Point(source) => kernel.id(source).is_some(),
        })
    })
}

#[derive(Default)]
struct ImageAssets {
    by_name: BTreeMap<Arc<str>, Result<Arc<RasterAsset>, String>>,
    by_offset: BTreeMap<u64, Result<Arc<RasterAsset>, String>>,
    emitted: BTreeSet<Arc<str>>,
}

impl ImageAssets {
    fn load(
        &mut self,
        kernel: &mut Construction,
        archive: Option<&AssetArchive<'_>>,
        name: &str,
    ) -> Result<Arc<RasterAsset>, String> {
        if let Some(result) = self.by_name.get(name) {
            return result.clone();
        }
        let result = (|| {
            let (entry, data) = archive
                .ok_or("the image has no archive asset")?
                .image_entry(name)?;
            self.by_offset
                .entry(entry.local_offset)
                .or_insert_with(|| {
                    kernel.reserve_image_input(entry.size.max(data.len() as u64))?;
                    let bytes =
                        crate::archive::extract_entry(entry, data).map_err(|e| e.to_string())?;
                    kernel
                        .decode_image_asset(name.into(), bytes)?
                        .ok_or_else(|| "the image asset was already registered".into())
                })
                .clone()
        })();
        self.by_name.insert(name.into(), result.clone());
        result
    }
}

/// The outputs of one `Intersect` command that the file left undefined that
/// a saved point can have moved to: a line or conic pair has four at most,
/// and a hostile file does not make the search longer.
const MAX_UNDEFINED_SIBLINGS: usize = 16;

/// The `Intersect` commands of a file on the same two operands.
struct IntersectGroup {
    first: String,
    second: String,
    /// The outputs that the file left undefined, up to
    /// [`MAX_UNDEFINED_SIBLINGS`].
    undefined: Vec<String>,
}

struct SavedCheck<'a> {
    element: &'a Element,
    expression: Option<String>,
    polygon: Option<Vec<[f64; 2]>>,
}

#[derive(Default)]
struct Converter {
    out: Imported,
    contact_orders: Vec<String>,
    read_path_projections: bool,
    /// The scratch construction every accepted line was run on.
    kernel: Construction,
    /// The inputs when the construction is that of a custom tool.
    tool_inputs: BTreeSet<String>,
    /// The construction is the one of a custom tool, whose outputs keep the
    /// visibility `AlgoMacro` gives them.
    in_tool: bool,
    /// The outputs of a clipped path are its parts in order.
    parts_along_path: bool,
    /// Labels of objects made by a command, to tell their elements from free ones.
    produced: BTreeSet<String>,
    /// The arbitrary constants commands made while they loaded: their
    /// elements come after the command and set their values.
    constants_made: BTreeSet<String>,
    /// Every label seen so far, to find duplicates.
    seen: BTreeSet<String>,
    /// A label of the command had been the default name of another output.
    moved_default: bool,
    /// Labels of skipped objects and why.
    skipped: BTreeMap<String, String>,
    /// `<expression>` texts waiting for their element.
    expressions: BTreeMap<String, String>,
    equation_types: BTreeMap<String, Kind>,
    /// Literals loaded from their element at the full saved precision.
    literal_expressions: BTreeSet<String>,
    function_path_bounds: Option<[f64; 2]>,
    /// Sliders whose expression endpoints were restored right after their
    /// element, before the objects that read them.
    early_bounds: BTreeSet<String>,
    /// An independent expression, read before its slider tag, can
    /// change the number/angle class of its own numeric readers.
    changed_scalar_classes: BTreeMap<Id, Kind>,
    undefined_slider_inputs: BTreeSet<String>,
    self_circle_first: BTreeMap<String, String>,
    self_circle_swaps: BTreeMap<Id, bool>,
    /// A renamed coefficient invalidated a previously restored NaN integral.
    stale_integrals: BTreeSet<Id>,
    /// Texts of a `LaTeX` command, whose algorithm sets the mode itself.
    latex_command_texts: BTreeSet<String>,
    /// Objects that only their element tag creates.
    element_made: BTreeSet<String>,
    /// The label of a free element that a later element of the file sets
    /// again, while its line runs.
    redefining: Option<String>,
    /// The [`IntersectGroup`] of every output of an `Intersect` command.
    intersect_siblings: BTreeMap<String, usize>,
    intersect_groups: Vec<IntersectGroup>,
    /// The vectors that wait for their start point, with the points on them
    /// and their saved places.
    awaited_starts: BTreeMap<String, Vec<(String, f64, f64)>>,
}

/// One script line and the labels it has to create.
struct Step {
    line: String,
    labels: Vec<String>,
    /// The kernel chooses the labels of the objects this line makes (a
    /// polygon and its sides, the vertices of a polygon, its angles); the
    /// labels of the file are matched to them afterwards.
    auto: bool,
}

/// The line of `step` with its labels stated in the order in which the
/// kernel makes the objects: the new vertices of a regular polygon come
/// before its sides, which GeoGebra lists first.
fn stated_line(
    step: &Step,
    elements: &BTreeMap<&str, &Element>,
    made: &[String],
    slots: &[String],
    kernel: &Construction,
) -> Option<String> {
    let call = step.line.split_once('=')?.1.trim();
    let polygon = call.starts_with("Polygon(") || call.starts_with("$regularPolygon(");
    if polygon && slots.len() == made.len() && slots.iter().any(String::is_empty) {
        let (first, rest) = slots.split_first()?;
        let vertices = made
            .iter()
            .skip(1)
            .take_while(|label| {
                kernel
                    .id(label)
                    .is_some_and(|id| kernel.kind(id) == Kind::Point)
            })
            .count();
        let (sides, vertices) = rest.split_at(rest.len() - vertices);
        let labels: Vec<_> = std::iter::once(first)
            .chain(vertices)
            .chain(sides)
            .map(String::as_str)
            .collect();
        return Some(format!("{{{}}} = {call}", labels.join(", ")));
    }
    // The vertices of a conic that the file leaves without a name take a
    // default one, not the next index of the command.
    let conic_vertices = made
        .first()
        .and_then(|label| kernel.output_slots(kernel.id(label)?));
    if conic_vertices.is_some_and(|all| all.len() == slots.len() && all.len() > made.len()) {
        return Some(format!("{{{}}} = {call}", slots.join(", ")));
    }
    // AlgoVertexPolygon keeps outputs when the polygon loses vertices.
    let retained_vertices = call.starts_with("Vertex(") && made.len() < step.labels.len();
    if made.len() != step.labels.len() && !retained_vertices {
        return None;
    }
    let (first, rest) = step.labels.split_first()?;
    let is_point = |label: &&String| {
        elements
            .get(label.as_str())
            .is_some_and(|el| el.kind == "point")
    };
    let mut labels = vec![first.as_str()];
    if polygon {
        labels.extend(rest.iter().filter(is_point).map(String::as_str));
        labels.extend(rest.iter().filter(|l| !is_point(l)).map(String::as_str));
    } else {
        labels.extend(rest.iter().map(String::as_str));
    }
    if labels.iter().copied().eq(made.iter().map(String::as_str)) {
        return None;
    }
    Some(format!("{{{}}} = {call}", labels.join(", ")))
}

/// Commands whose outputs the kernel labels itself, as GeoGebra does.
fn labels_by_kernel(name: &str, args: &[String]) -> bool {
    matches!(name, "Polygon" | "PolyLine" | "Vertex" | "InteriorAngles")
        || (name == "Angle" && args.len() == 1)
}

impl Converter {
    fn skip(&mut self, label: &str, kind: &str, mut reason: String) {
        // Whatever produced the reason, it stays short.
        if let Some((end, _)) = reason.char_indices().nth(MAX_REASON_CHARS) {
            reason.truncate(end);
            reason.push_str("...");
        }
        if !label.is_empty() {
            self.skipped.insert(label.to_string(), reason.clone());
        }
        self.out.skipped.push(Skipped {
            label: label.into(),
            kind: kind.into(),
            reason,
        });
    }

    fn claim(&mut self, label: &str) -> Result<(), ImportError> {
        if !label.is_empty() && !self.seen.insert(label.to_string()) {
            return Err(ImportError::DuplicateLabel(label.into()));
        }
        self.moved_default |= self.kernel.yield_default_labels([label]);
        Ok(())
    }

    fn command(
        &mut self,
        name: &str,
        variables: Option<&str>,
        inputs: &[String],
        outputs: &[String],
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<(), ImportError> {
        // MyXMLHandler.handleCmdOutput ignores commands with no labels.
        if outputs.iter().all(String::is_empty) {
            return Ok(());
        }
        self.moved_default = false;
        for label in outputs {
            self.claim(label)?;
            if !label.is_empty() {
                self.produced.insert(label.clone());
            }
        }
        let labelled: Vec<&String> = outputs.iter().filter(|l| !l.is_empty()).collect();
        let steps = match labelled.iter().find(|l| !is_label(l)) {
            Some(bad) => Err(format!(
                "`{}` is not a label the script can use",
                quote(bad)
            )),
            None if name == "Locus"
                && outputs.len() == 1
                && inputs.len() == 2
                && elements
                    .get(outputs[0].as_str())
                    .is_some_and(|el| el.kind == "locus")
                && elements
                    .get(inputs[1].as_str())
                    .is_some_and(|el| el.slider.is_some())
                && self
                    .kernel
                    .id(&inputs[0])
                    .zip(self.kernel.id(&inputs[1]))
                    .is_some_and(|(point, driver)| {
                        self.kernel.inactive_locus_driver(point, driver)
                    }) =>
            {
                let label = &outputs[0];
                return self.accept_expression(
                    label,
                    name,
                    Ok((format!("{label} = $frozenLocus(0)"), Some(Kind::Locus))),
                    None,
                );
            }
            None if name == "If" && outputs.len() == 1 => {
                let label = &outputs[0];
                let element = elements.get(label.as_str());
                if let Some(el) = element.filter(|el| matches!(el.kind.as_str(), "line" | "conic"))
                {
                    let args = inputs
                        .iter()
                        .map(|arg| pass_argument(&expression_line(arg)?, false))
                        .collect::<Result<Vec<_>, _>>();
                    return self.accept_expression(
                        label,
                        name,
                        args.and_then(|args| {
                            let kind = expression_kind(&el.kind)?;
                            Ok((format!("{label} = If({})", args.join(", ")), Some(kind)))
                        }),
                        None,
                    );
                }
                let rhs = format!("If({})", inputs.join(", "));
                // `AlgoIf` gives a copy of any element, also of one that no
                // expression makes: an arc or a polygon.
                let kind = element.and_then(|el| expression_kind(&el.kind).ok());
                let result = match (kind, variables) {
                    (None, _) => {
                        expression_line(&rhs).map(|rhs| (format!("{label} = {rhs}"), None))
                    }
                    (Some(Kind::Function | Kind::FunctionNVar), Some(parameters))
                        if !parameters.split(',').all(|name| is_label(name.trim())) =>
                    {
                        Err("unsupported function parameter in saved command".into())
                    }
                    (Some(kind), variables) => {
                        let rhs = match variables {
                            Some(parameters)
                                if matches!(kind, Kind::Function | Kind::FunctionNVar) =>
                            {
                                format!("{label}({parameters}) = {rhs}")
                            }
                            _ => rhs,
                        };
                        object_expression(&self.kernel, label, kind, &rhs)
                            .map(|line| (line, Some(kind)))
                    }
                };
                return self.accept_expression(label, name, result, None);
            }
            None if matches!(
                name,
                "Button" | "Checkbox" | "CheckBox" | "Textfield" | "InputBox"
            ) && outputs.len() == 1 =>
            {
                let label = &outputs[0];
                let element = elements.get(label.as_str()).copied();
                let result = match name {
                    "Button" => Ok(control_line(label, "$button", None, element)),
                    "Checkbox" | "CheckBox" => Ok(control_line(
                        label,
                        "$checkBox",
                        Some(boolean_value(element)),
                        element,
                    )),
                    _ => match inputs {
                        [] => Ok(control_line(label, "$inputBox", Some(""), element)),
                        [linked] if is_label(linked) && self.kernel.id(linked).is_some() => {
                            Ok(control_line(label, "$inputBox", Some(linked), element))
                        }
                        [linked] => Err(format!(
                            "the linked object `{}` was not imported",
                            quote(linked)
                        )),
                        _ => Err("an input box can link to one object".into()),
                    },
                };
                result.map(|line| {
                    vec![Step {
                        line,
                        labels: vec![label.clone()],
                        auto: false,
                    }]
                })
            }
            None => match self.tool_steps(name, inputs, outputs) {
                Some(steps) => {
                    return self.tool_command(name, steps, outputs, elements);
                }
                None => self.steps(name, inputs, outputs, elements),
            },
        };
        match steps {
            Ok(steps) => {
                for mut step in steps {
                    if step.auto {
                        match self.run_auto(&mut step, elements, outputs)? {
                            Ok(unmatched) => {
                                self.out.script.push(step.line);
                                if name == "Polygon" {
                                    // GeoGebra lists the sides before the vertices.
                                    // Restore their inputs before checking saved sides.
                                    for label in &step.labels {
                                        if let Some(el) = elements.get(label.as_str()) {
                                            self.restore_regular_vertex(el)?;
                                        }
                                    }
                                }
                                let reason = format!(
                                    "the kernel does not make an object with this label for `{}`",
                                    step.labels[0]
                                );
                                for label in unmatched {
                                    self.skip(&label, name, reason.clone());
                                }
                            }
                            Err(reason) => {
                                for label in &step.labels {
                                    self.skip(label, name, reason.clone());
                                }
                            }
                        }
                        continue;
                    }
                    match self.run(&step.line, &step.labels)? {
                        Ok(()) => {
                            self.out.script.push(step.line);
                            // A short output list assigns the defined lines by
                            // position. Only a full list carries the slot order.
                            if name == "Tangent" && outputs.len() == 4 {
                                let saved = |label: &str| {
                                    outputs.iter().find(|&output| output == label)?;
                                    raw_coords3(elements.get(label)?)
                                };
                                for label in outputs.iter().filter(|label| !label.is_empty()) {
                                    let Some(slot) = self.kernel.id(label) else {
                                        continue;
                                    };
                                    // Older writers omitted the coordinates of an
                                    // undefined line. Only allow this if there is
                                    // an element and the slot really is undefined.
                                    if saved(label).is_none()
                                        && elements.get(label.as_str()).is_none_or(|el| {
                                            el.coords.is_some()
                                                || self.kernel.value(slot).is_defined()
                                        })
                                    {
                                        self.out.mismatched.push(Mismatch {
                                            label: label.clone(),
                                            saved: "missing tangent coordinates".into(),
                                            computed: format!("{:?}", self.kernel.value(slot)),
                                        });
                                    }
                                }
                                let order = step
                                    .labels
                                    .first()
                                    .and_then(|label| self.kernel.id(label))
                                    .and_then(|id| {
                                        Some((id, self.kernel.common_tangent_order(id, saved)?))
                                    });
                                if let Some((id, property)) = order {
                                    // Reading a limited conic can move contacts off
                                    // the arc. Check the original group and its
                                    // dependents before replaying the read order.
                                    let matches_file = self.kernel.check_common_tangent_places(
                                        id,
                                        |label, value| {
                                            let Some(line) = saved(label) else {
                                                // A slot omitted from the saved group
                                                // cannot absorb another slot's contact.
                                                return matches!(value, Value::Undefined);
                                            };
                                            match value {
                                                Value::Line { a, b, c } => {
                                                    geo_kernel::algo::line_is_defined(line)
                                                        && same_line([a, b, c], line)
                                                }
                                                Value::Undefined => {
                                                    !geo_kernel::algo::line_is_defined(line)
                                                }
                                                _ => false,
                                            }
                                        },
                                    );
                                    if !matches_file {
                                        property
                                            .apply(&mut self.kernel)
                                            .map_err(ImportError::Internal)?;
                                    }
                                    self.contact_orders.push(property.to_string());
                                }
                            }
                        }
                        Err(reason) => {
                            for label in &step.labels {
                                self.skip(label, name, reason.clone());
                            }
                        }
                    }
                }
            }
            Err(reason) => {
                for label in labelled {
                    self.skip(label, name, reason.clone());
                }
            }
        }
        Ok(())
    }

    /// Runs a line on the scratch construction. The line is accepted only when
    /// it creates exactly the objects the file has for it. A line that makes
    /// other ones is taken back: how many a command gives can depend on more
    /// than the file tells. The outer error is a bug: a line the kernel
    /// refused that nevertheless changed it.
    fn run(&mut self, line: &str, expected: &[String]) -> Result<Result<(), String>, ImportError> {
        let before = self.kernel.len();
        let start = self.kernel.checkpoint();
        let vacancies: BTreeSet<_> = expected
            .iter()
            .filter(|label| {
                self.kernel
                    .id(label)
                    .is_some_and(|id| self.kernel.is_blank_cell(id))
                    || self.redefining.as_ref() == Some(*label)
            })
            .collect();
        let result = self
            .kernel
            .with_explicit_labels(|kernel| exec(kernel, line));
        self.note_constants_made(before, expected);
        // Inline arguments can make anonymous objects in addition to the outputs.
        let made: Vec<_> = self
            .kernel
            .ids_from(before)
            .filter(|&id| {
                !self.kernel.label(id).starts_with('\0')
                    && !self.kernel.is_blank_cell(id)
                    && !self.constants_made.contains(self.kernel.label(id))
            })
            .collect();
        let created = made.len();
        let filled_empty_slots = line.starts_with('{')
            && made
                .iter()
                .filter(|&&id| !expected.iter().any(|label| label == self.kernel.label(id)))
                .all(|&id| self.kernel.is_labelled_saved_slot(id));
        let matches = (created + vacancies.len() == expected.len() || filled_empty_slots)
            && expected.iter().all(|label| {
                self.kernel.id(label).is_some_and(|id| {
                    !self.kernel.is_blank_cell(id)
                        && (id.index() >= before || vacancies.contains(label))
                })
            });
        match result {
            Ok(_) if matches => {
                // A default name of an output that the file leaves without
                // one gives way to a later object (`claim`).
                self.seen.extend(
                    made.into_iter()
                        .filter(|&id| !self.kernel.is_labelled_saved_slot(id))
                        .map(|id| self.kernel.label(id).to_owned()),
                );
                Ok(Ok(()))
            }
            Ok(_) => {
                let reason = format!("`{line}` created {created} objects, expected {expected:?}");
                // A cell that was filled cannot be emptied again.
                if !vacancies.is_empty() || self.kernel.rollback(start).is_err() {
                    return Err(ImportError::Internal(reason));
                }
                let kernel = &self.kernel;
                self.constants_made
                    .retain(|label| kernel.id(label).is_some());
                Ok(Err(reason))
            }
            Err(e) if self.kernel.len() == before => Ok(Err(e)),
            Err(e) => Err(ImportError::Internal(format!(
                "`{line}` failed ({e}) after it had created objects"
            ))),
        }
    }

    /// Runs a line whose objects the kernel labels itself, as GeoGebra does.
    /// Where the file has other labels for as many objects (a side the user
    /// renamed, a pasted copy) the line states them. Every other label the
    /// file has must be one the kernel made; a file label with no such object
    /// is skipped with its dependents, and everything else stays in the
    /// script. The outer error is a bug.
    fn run_auto(
        &mut self,
        step: &mut Step,
        elements: &BTreeMap<&str, &Element>,
        slots: &[String],
    ) -> Result<Result<Vec<String>, String>, ImportError> {
        let before = self.kernel.len();
        let start = self.kernel.checkpoint();
        match exec(&mut self.kernel, &step.line) {
            Err(e) if self.kernel.len() == before => return Ok(Err(e)),
            Err(e) => {
                return Err(ImportError::Internal(format!(
                    "`{}` failed ({e}) after it had created objects",
                    step.line
                )))
            }
            Ok(_) => {}
        }
        self.note_constants_made(before, &step.labels);
        let made: Vec<String> = self
            .kernel
            .ids_from(before)
            .map(|id| self.kernel.label(id))
            .filter(|label| !label.starts_with('\0') && !self.constants_made.contains(*label))
            .map(str::to_owned)
            .collect();
        // The document moves that output on for the names a line states.
        let stated = stated_line(step, elements, &made, slots, &self.kernel).or_else(|| {
            let (_, call) = step.line.split_once('=').filter(|_| self.moved_default)?;
            Some(format!("{{{}}} ={call}", made.join(", ")))
        });
        if let Some(line) = stated {
            let undone = self.kernel.rollback(start).is_ok();
            if undone
                && self
                    .kernel
                    .with_explicit_labels(|kernel| exec(kernel, &line))
                    .is_ok()
            {
                step.line = line;
                self.seen.extend(
                    self.kernel
                        .ids_from(before)
                        .filter(|&id| !self.kernel.is_labelled_saved_slot(id))
                        .map(|id| self.kernel.label(id))
                        .filter(|label| {
                            !label.starts_with('\0') && !self.constants_made.contains(*label)
                        })
                        .map(str::to_owned),
                );
                return Ok(Ok(Vec::new()));
            }
            if self.kernel.len() != before || exec(&mut self.kernel, &step.line).is_err() {
                return Err(ImportError::Internal(format!(
                    "`{line}` could not be taken back"
                )));
            }
        }
        for label in &made {
            // A name the file uses later for another object cannot be told
            // from this one; the duplicate check of `claim` reports it.
            self.seen.insert(label.clone());
        }
        let unmatched = step
            .labels
            .iter()
            .filter(|l| !made.contains(l))
            .cloned()
            .collect();
        Ok(Ok(unmatched))
    }

    /// Runs the line of a custom tool and puts the points on paths it makes
    /// where the file has them.
    fn tool_command(
        &mut self,
        name: &str,
        steps: Result<Step, String>,
        outputs: &[String],
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<(), ImportError> {
        let labelled = outputs.iter().filter(|label| !label.is_empty());
        let result = match steps {
            Ok(step) => self.run(&step.line, &step.labels)?.map(|()| step.line),
            Err(reason) => Err(reason),
        };
        let line = match result {
            Ok(line) => line,
            Err(reason) => {
                for label in labelled {
                    self.skip(label, name, reason.clone());
                }
                return Ok(());
            }
        };
        self.out.script.push(line);
        for label in labelled {
            let point = elements
                .get(label.as_str())
                .filter(|el| el.kind == "point")
                .and_then(|el| coords3(el));
            let Some([x, y, z]) = point.filter(|p| p.iter().all(|v| v.is_finite())) else {
                continue;
            };
            let on_path = self
                .kernel
                .id(label)
                .is_some_and(|id| self.kernel.path_state(id).is_some());
            if on_path && z != 0.0 {
                let property = Property::PathPoint {
                    label: label.clone(),
                    x: x / z,
                    y: y / z,
                };
                if property.apply(&mut self.kernel).is_ok() {
                    self.out.script.push(property.to_string());
                }
            }
        }
        Ok(())
    }

    /// The script line of the command of a custom tool.
    fn tool_steps(
        &self,
        name: &str,
        inputs: &[String],
        outputs: &[String],
    ) -> Option<Result<Step, String>> {
        let tool = find(self.kernel.tools(), name)?;
        Some((|| {
            let mut args = Vec::with_capacity(inputs.len());
            for arg in inputs {
                let arg = expression_line(arg)?;
                if let Some(token) = geo_kernel::expr::expression_names(&arg)
                    .into_iter()
                    .find(|name| self.skipped.contains_key(*name))
                {
                    return Err(format!("depends on the skipped object `{}`", quote(token)));
                }
                args.push(arg);
            }
            let call = format!("{}({})", tool.command, args.join(", "));
            let line = match outputs {
                [label] if tool.outputs.len() == 1 => format!("{label} = {call}"),
                outputs if outputs.len() == tool.outputs.len() => {
                    format!("{{{}}} = {call}", outputs.join(", "))
                }
                outputs => {
                    return Err(format!(
                        "the file lists {} outputs, the tool makes {}",
                        outputs.len(),
                        tool.outputs.len()
                    ))
                }
            };
            Ok(Step {
                line,
                labels: outputs.iter().filter(|l| !l.is_empty()).cloned().collect(),
                auto: false,
            })
        })())
    }

    /// The script lines of a command, or why there are none.
    fn steps(
        &mut self,
        name: &str,
        inputs: &[String],
        outputs: &[String],
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<Vec<Step>, String> {
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(format!("`{}` is not a command name", quote(name)));
        }
        // A malformed wide command must not cause repeated processing or
        // replication of a large serialized input for each claimed output.
        if inputs
            .iter()
            .map(String::len)
            .sum::<usize>()
            .saturating_mul(outputs.len())
            > crate::xml::MAX_ATTRIBUTE_BYTES
        {
            return Err("command inputs are too long for the number of outputs".into());
        }
        let text_command = match name {
            "Text" | "LaTeX" | "FormulaText" | "LetterToUnicode" | "TextToUnicode"
            | "UnicodeToLetter" | "UnicodeToText" | "Ordinal" | "FractionText"
            | "ScientificText" | "SurdText" | "ContinuedFraction" | "TableText"
            | "FrequencyTable" | "VerticalText" | "RotateText" | "ReplaceAll" | "Split" => true,
            "Length" | "Take" | "IndexOf" => inputs.first().is_some_and(|arg| {
                arg.contains('"')
                    || self
                        .kernel
                        .id(arg)
                        .is_some_and(|id| self.kernel.kind(id) == Kind::Text)
            }),
            _ => false,
        };
        let legacy_interval = name == "Function" && matches!(inputs.len(), 3 | 4);
        let mut args = Vec::with_capacity(inputs.len());
        for (index, input) in inputs.iter().enumerate() {
            let arg = expression_line(input)?;
            // Keep the anonymous table inside the reader. Lowering it
            // to a hidden object loses its one-time XML template update.
            let table_reader = index == 0
                && matches!(name, "Length" | "Take" | "IndexOf")
                && matches!(
                    geo_kernel::script::split_call(&arg),
                    Some(("FrequencyTable", _))
                );
            let raw = text_command
                || table_reader
                || legacy_interval
                || self.reads_own_variables(name, inputs, index, &arg)
                || matches!(name, "Curve" | "CurveCartesian" | "Slider")
                || has_local_variable(name, inputs.len())
                || (name == "Angle"
                    && inputs.len() == 1
                    && input
                        .trim()
                        .strip_suffix('°')
                        .is_some_and(|degrees| degrees.trim().parse::<f64>().is_ok()))
                || (index == 0 && matches!(name, "Locus" | "SlopeField"));
            // The input of a pinned pen stroke is its original Bezier
            // definition. The element stores the transformed display copy.
            if name == "AttachCopyToView" && index == 0 {
                if let Some(coords) = arg
                    .strip_prefix("PenStrokeBezier(")
                    .and_then(|s| s.strip_suffix(')'))
                {
                    args.push(format!("$penStroke({coords})"));
                    continue;
                }
            }
            if !self.skipped.is_empty() {
                if let Some(token) = geo_kernel::expr::expression_names(&arg)
                    .into_iter()
                    .find(|name| self.skipped.contains_key(*name))
                {
                    return Err(format!("depends on the skipped object `{}`", quote(token)));
                }
            }
            args.push(pass_argument(&arg, raw)?);
        }
        // The reference does not check the variable of `Derivative(f, t)` in a
        // file: `f` may have got another variable after the command was made.
        if let ("Derivative", [function, variable]) = (name, args.as_mut_slice()) {
            if is_label(variable) && self.kernel.id(variable).is_none() {
                if let Some(name) = self
                    .kernel
                    .id(function)
                    .filter(|id| self.kernel.kind(*id) == Kind::Function)
                    .and_then(|id| self.kernel.function_variable(id))
                {
                    *variable = name.to_owned();
                }
            }
        }
        let name = match name {
            "CurveCartesian" => "Curve",
            "Function" if legacy_interval => "$functionInterval",
            "Mirror"
                if args.len() == 2
                    && self
                        .kernel
                        .id(&args[0])
                        .is_some_and(|id| self.kernel.kind(id) == Kind::Vector)
                    && self
                        .kernel
                        .id(&args[1])
                        .is_some_and(|id| self.kernel.kind(id) == Kind::Circle) =>
            {
                "$invertVector"
            }
            _ => name,
        };
        if let ("PointIn", [region], [label]) = (name, args.as_slice(), outputs) {
            let element = elements.get(label.as_str());
            if let Some((second, third, u, v)) = element.and_then(|el| el.polygon_region) {
                return Ok(vec![Step {
                    line: format!(
                        "{label} = $pointInRegion({region}, {second}, {third}, {u}, {v})"
                    ),
                    labels: vec![label.clone()],
                    auto: false,
                }]);
            }
            if let Some([x, y, z]) = element.and_then(|el| coords3(el)) {
                let (x, y) = (x / z, y / z);
                if x.is_finite() && y.is_finite() {
                    return Ok(vec![Step {
                        line: format!("{label} = $pointInRegion({region}, {x}, {y})"),
                        labels: vec![label.clone()],
                        auto: false,
                    }]);
                }
            }
        }
        if let ("Point", [path], [label]) = (name, args.as_slice(), outputs) {
            let kind = self
                .kernel
                .id(path)
                .map(|id| self.kernel.kind(id))
                .or_else(|| {
                    // Segment(point, length) is saved with an anonymous circle
                    // as the point's path. Its saved coordinates choose the
                    // position on that circle just as for a labelled path.
                    let inline = path.strip_prefix("$arg(")?.strip_suffix(')')?;
                    if inline.starts_with('{') {
                        return Some(Kind::List);
                    }
                    let (command, _) = geo_kernel::script::split_call(inline)?;
                    (command == "Circle").then_some(Kind::Circle)
                });
            if let Some((el, kind)) = elements.get(label.as_str()).zip(kind) {
                if kind == Kind::Curve {
                    if let Some(t) = el.curve_parameter {
                        return Ok(vec![Step {
                            line: format!("{label} = $pointOnPath({path}, {t})"),
                            labels: vec![label.clone()],
                            auto: false,
                        }]);
                    }
                }
                let list_path = self.kernel.id(path).map_or_else(
                    || path.starts_with("$arg({"),
                    |id| geo_kernel::algo::path::list_is_path(&self.kernel, id),
                );
                // GeoPoint saves the attempted x even if a conditional
                // graph gave it an undefined ordinate. Validate that
                // position first. The reader later restarts at x=0.
                let saved = coords3(el).or_else(|| {
                    raw_coords3(el).filter(|&[x, y, z]| {
                        x.is_finite()
                            && y.is_nan()
                            && z == 1.
                            && self
                                .kernel
                                .id(path)
                                .is_some_and(|id| self.kernel.conditional_graph(id))
                    })
                });
                if let Some([x, y, z]) = saved.filter(|_| kind != Kind::List || list_path) {
                    let (mut x, mut y) = (x / z, y / z);
                    if let Some(vector) =
                        elements.get(path.as_str()).filter(|_| kind == Kind::Vector)
                    {
                        if let Some((dx, dy)) = self.replaced_start_offset(vector) {
                            (x, y) = (x + dx, y + dy);
                        }
                        if let Some(waiting) = self.awaited_starts.get_mut(path) {
                            waiting.push((label.clone(), x, y));
                        }
                    }
                    if x.is_finite() && !y.is_infinite() {
                        let bounds = self
                            .function_path_bounds
                            .filter(|_| kind == Kind::Function)
                            .map_or_else(String::new, |[min, max]| format!(", {min}, {max}"));
                        return Ok(vec![Step {
                            line: format!("{label} = $pointOnPath({path}, {x}, {y}{bounds})"),
                            labels: vec![label.clone()],
                            auto: false,
                        }]);
                    }
                }
            }
        }
        if let ("Point", [list]) = (name, args.as_slice()) {
            if self
                .kernel
                .id(list)
                .is_some_and(|id| self.kernel.kind(id) == Kind::List)
            {
                let count = multi_output_count(&self.kernel, &format!("Point({list})"))
                    .and_then(Result::ok)
                    .unwrap_or(0);
                if outputs.len() > count {
                    // The XML handler runs Point with the rows present on
                    // load. Surplus element labels are restored separately.
                    let (active, surplus) = outputs.split_at(count);
                    let mut steps = Vec::new();
                    if active.iter().any(|label| !label.is_empty()) {
                        steps.push(Step {
                            line: format!("{{{}}} = Point({list})", active.join(", ")),
                            labels: active.iter().filter(|l| !l.is_empty()).cloned().collect(),
                            auto: false,
                        });
                    }
                    steps.extend(surplus.iter().filter(|l| !l.is_empty()).map(|label| Step {
                        line: format!("{label} = (?, ?)"),
                        labels: vec![label.clone()],
                        auto: false,
                    }));
                    return Ok(steps);
                }
            }
        }
        if let ("Intersect", [a, b, selector], [_]) = (name, args.as_mut_slice(), outputs) {
            if a == b {
                if let Some(id) = self
                    .kernel
                    .id(a)
                    .filter(|&id| self.kernel.kind(id) == Kind::Circle)
                {
                    if matches!(selector.as_str(), "1" | "2")
                        && self.saved_self_circle_swap(id, a, elements)?
                    {
                        *selector = if selector == "1" { "2" } else { "1" }.into();
                    }
                }
            }
        }
        if let ("Intersect", [a, b]) = (name, args.as_slice()) {
            if geo_kernel::algo::intersect::BoundaryDef::grows_on_polygon_boundary(
                &self.kernel,
                &[a, b],
            ) {
                return Ok(vec![Step {
                    line: format!("{{{}}} = Intersect({a}, {b})", outputs.join(", ")),
                    labels: outputs
                        .iter()
                        .filter(|label| !label.is_empty())
                        .cloned()
                        .collect(),
                    auto: false,
                }]);
            }
        }
        // A single point of a line and a conic (or two conics) is read as a
        // command with one output below.
        let outputs = match (name, args.as_slice(), outputs) {
            ("Intersect", [_, _], [point, rest @ ..])
                if !point.is_empty()
                    && rest.iter().all(String::is_empty)
                    && !args.iter().any(|arg| {
                        let kind = self.kernel.id(arg).map(|id| self.kernel.kind(id));
                        matches!(kind, Some(Kind::Curve | Kind::Function))
                    }) =>
            {
                &outputs[..1]
            }
            _ => outputs,
        };
        // GeoGebra saves `Intersect(a, b)` of a line and a conic (or two
        // conics) without an index and lists both points as outputs.
        if name == "Intersect"
            && args.len() == 2
            && outputs.len() >= 2
            && !args.iter().any(|arg| {
                self.kernel
                    .id(arg)
                    .is_some_and(|id| self.kernel.kind(id) == Kind::Curve)
            })
        {
            let swapped = self.circle_intersection_swapped(&args, outputs, elements)?;
            // With every output labelled the file holds one shared algorithm
            // whose labelled second point survives a tangency
            // (`AlgoIntersect.avoidDoubleTangentPoint`), so the outputs stay
            // one group. A line/conic pair can also restore its saved order.
            let call = format!("Intersect({}, {})", args[0], args[1]);
            let swapped_line_conic = swapped
                && outputs.len() == 2
                && args.iter().any(|arg| {
                    self.kernel
                        .id(arg)
                        .is_some_and(|id| self.kernel.kind(id) == Kind::Line)
                });
            if (!swapped || swapped_line_conic)
                && outputs[..2].iter().all(|label| !label.is_empty())
                && !args.iter().any(|arg| arg.starts_with("$arg("))
                && (matches!(
                    multi_output_count(&self.kernel, &call),
                    Some(Ok(count)) if count == outputs.len()
                ) || geo_kernel::script::keeps_named_points(&self.kernel, &call, outputs.len()))
            {
                let call = if swapped_line_conic {
                    format!("$swappedLineConic({}, {})", args[0], args[1])
                } else {
                    call
                };
                return Ok(vec![Step {
                    line: format!("{{{}}} = {call}", outputs.join(", ")),
                    labels: outputs.iter().filter(|l| !l.is_empty()).cloned().collect(),
                    auto: false,
                }]);
            }
            // Otherwise the kernel takes the n-th point as `Intersect(a, b, n)`.
            return Ok(outputs
                .iter()
                .enumerate()
                .filter(|(_, label)| !label.is_empty())
                .map(|(n, label)| Step {
                    line: format!(
                        "{label} = Intersect({}, {}, {})",
                        args[0],
                        args[1],
                        if swapped { 2 - n } else { n + 1 }
                    ),
                    labels: vec![label.clone()],
                    auto: false,
                })
                .collect());
        }
        if let ("Polygon", [_, _, count]) = (name, args.as_slice()) {
            let allocated = outputs.len().div_ceil(2);
            let kind = |label: &String, kind| {
                elements
                    .get(label.as_str())
                    .is_some_and(|el| el.kind == kind)
            };
            if allocated >= 3
                && outputs.len() % 2 == 1
                && outputs[1..=allocated]
                    .iter()
                    .all(|label| kind(label, "segment"))
                && outputs[allocated + 1..]
                    .iter()
                    .all(|label| kind(label, "point"))
                && geo_kernel::algo::polygon::regular_vertex_count(&self.kernel, count)
                    .is_some_and(|current| current != allocated)
            {
                return Ok(vec![Step {
                    line: format!(
                        "{} = $regularPolygon({}, {allocated})",
                        outputs.iter().find(|label| !label.is_empty()).unwrap(),
                        args.join(", ")
                    ),
                    labels: outputs
                        .iter()
                        .filter(|label| !label.is_empty())
                        .cloned()
                        .collect(),
                    auto: true,
                }]);
            }
        }
        let command = match args.as_slice() {
            [a, b, _]
                if name == "Polygon"
                    && outputs
                        .get(1)
                        .and_then(|label| elements.get(label.as_str()))
                        .is_some_and(|el| el.kind == "segment")
                    && [a, b]
                        .into_iter()
                        .filter_map(|label| self.kernel.id(label))
                        .any(|id| {
                            self.kernel.kind(id) == Kind::Point
                                && !self.kernel.value(id).is_defined()
                        })
                    && outputs.iter().any(|label| {
                        elements
                            .get(label.as_str())
                            .is_some_and(|el| el.kind == "point")
                    }) =>
            {
                // A polygon saved with side labels already created them while
                // its endpoints were defined. Allocate those slots on reload.
                "$regularPolygon"
            }
            _ => name,
        };
        let call = format!("{command}({})", args.join(", "));
        let labelled: Vec<String> = outputs.iter().filter(|l| !l.is_empty()).cloned().collect();
        if name == "Intersect" && args.len() == 4 && outputs.len() > 1 {
            return Ok(vec![Step {
                line: format!("{{{}}} = {call}", outputs.join(", ")),
                labels: labelled,
                auto: false,
            }]);
        }
        if name == "Polygon"
            && outputs.len() == args.len() + 1
            && !outputs[0].is_empty()
            && args.iter().all(|arg| {
                self.kernel
                    .id(arg)
                    .is_some_and(|id| self.kernel.kind(id) == Kind::Point)
            })
            && args.iter().any(|arg| {
                self.kernel
                    .id(arg)
                    .is_some_and(|id| !self.kernel.value(id).is_defined())
            })
            && outputs.iter().any(String::is_empty)
        {
            return Ok(vec![Step {
                line: format!("{{{}}} = {call}", outputs.join(", ")),
                labels: labelled,
                auto: false,
            }]);
        }
        if matches!(name, "Vertex" | "Corner" | "Angle" | "InteriorAngles")
            && matches!(args.as_slice(), [source] if self.kernel.id(source).is_some_and(|id| {
                matches!(self.kernel.kind(id), Kind::Polygon | Kind::PolyLine)
            }))
            && matches!(multi_output_count(&self.kernel, &call), Some(Ok(count)) if outputs.len() >= count)
        {
            // A saved polygon can have labelled vertices or angles that
            // are currently undefined. Preserve their slots and labels.
            return Ok(vec![Step {
                line: format!("{{{}}} = {call}", outputs.join(", ")),
                labels: labelled,
                auto: false,
            }]);
        }
        if labels_by_kernel(name, inputs) {
            return Ok(vec![Step {
                line: format!("{} = {call}", labelled[0]),
                labels: labelled,
                auto: true,
            }]);
        }
        if let Some(sizes) = self.saved_clip_sizes(name, &args, &labelled, elements) {
            let line = match multi_output_count(&self.kernel, &call) {
                // The clip gives as many outputs as the file names.
                Some(Ok(count)) if count == labelled.len() => {
                    format!("{{{}}} = {call}", labelled.join(", "))
                }
                // Outputs that are undefined now keep their labels as slots.
                _ => format!(
                    "{{{}}} = $clip({call}, {}, {}, {})",
                    labelled.join(", "),
                    sizes[0],
                    sizes[1],
                    sizes[2]
                ),
            };
            return Ok(vec![Step {
                line,
                labels: labelled,
                auto: false,
            }]);
        }
        let lowered = args.iter().any(|arg| arg.starts_with("$arg("));
        // The parts of a path inside a polygon or a conic. Each has a slot,
        // also one that has no value now.
        let parts = matches!(
            name,
            "IntersectPath" | "IntersectionPaths" | "IntersectRegion"
        ) && labelled
            .first()
            .and_then(|label| elements.get(label.as_str()))
            .is_some_and(|el| el.kind == "segment");
        let line = match (!lowered)
            .then(|| multi_output_count(&self.kernel, &call))
            .flatten()
        {
            Some(Ok(4)) if name == "Tangent" && outputs.len() < 4 => {
                format!(
                    "{{{}}} = {call}",
                    self.tangent_names(&call, outputs).join(", ")
                )
            }
            // This program names the first of the points and leaves out the
            // others.
            count
                if outputs.len() == 1
                    && matches!(name, "Intersect" | "Root" | "Roots")
                    && (count.is_some() || lowered)
                    && !matches!(count, Some(Ok(0 | 1))) =>
            {
                let count = count.and_then(Result::ok).unwrap_or(1);
                self.single_point_line(&call, count, &outputs[0], elements)?
            }
            // A command that makes several objects: every output gets its label.
            Some(_) => format!("{{{}}} = {call}", outputs.join(", ")),
            None if parts && self.parts_along_path => {
                format!("{{{}}} = $clip({call})", outputs.join(", "))
            }
            None if parts => format!("{{{}}} = {call}", outputs.join(", ")),
            None if outputs.len() == 1 => format!("{} = {call}", outputs[0]),
            None => match self.image_line(name, &call, outputs) {
                Some(line) => line,
                None if lowered => format!("{{{}}} = {call}", outputs.join(", ")),
                None => {
                    return Err(format!(
                        "the file lists {} outputs, the kernel makes one object for this command",
                        outputs.len()
                    ))
                }
            },
        };
        Ok(vec![Step {
            line,
            labels: labelled,
            auto: false,
        }])
    }

    /// The line of a command that is known to make one object and still has
    /// several outputs in the file: this program saves the image of a polygon
    /// or polyline as one command with its vertices and sides. `None` when no
    /// line gives just the objects of the file. A rigid copy has a free
    /// vertex, whose place the line cannot tell.
    fn image_line(&mut self, name: &str, call: &str, outputs: &[String]) -> Option<String> {
        if name == "RigidPolygon" {
            return None;
        }
        // Not every image takes names; its own ones may be those of the file.
        let lines = [
            format!("{{{}}} = {call}", outputs.join(", ")),
            format!("{} = {call}", outputs[0]),
        ];
        lines.into_iter().find(|line| {
            let start = self.kernel.checkpoint();
            let before = self.kernel.len();
            let made = self
                .kernel
                .with_explicit_labels(|kernel| exec(kernel, line))
                .is_ok_and(|_| {
                    let ids = self.kernel.ids_from(before);
                    let labels = ids.map(|id| self.kernel.label(id));
                    // A number in the command is an object without a name.
                    labels
                        .filter(|label| !label.starts_with('\0'))
                        .eq(outputs.iter().map(String::as_str))
                });
            // A refused line leaves nothing behind.
            (self.kernel.len() == before || self.kernel.rollback(start).is_ok()) && made
        })
    }

    /// Whether the input at `index` reads variables that the command makes:
    /// `A`, `B` and `C` of `TriangleCurve`, the variable of the heights of a
    /// `BarChart` and `x` and `y` of a differential equation.
    fn reads_own_variables(&self, name: &str, inputs: &[String], index: usize, arg: &str) -> bool {
        use geo_kernel::expr::{expression_names, slope_variables};
        let count = inputs.len();
        match name {
            // The solver binds its own indeterminates in the equations,
            // variable lists and initial values, e.g. Solutions(t^2=4,t=1).
            "Solve" | "Solutions" | "NSolve" | "NSolutions" => matches!(count, 1 | 2),
            "TriangleCurve" => index == 3,
            // A list literal containing the function variable is folded
            // as written. Lowering it to a saved list first would turn a
            // mixed input such as Sum({x, 2}) into a numeric expression.
            "Sum" | "Product" if count <= 2 && index == 0 && arg.starts_with('{') => {
                expression_names(arg).iter().any(|&label| {
                    label == "x"
                        || self
                            .kernel
                            .id(label)
                            .is_some_and(|id| self.kernel.kind(id) == Kind::Function)
                })
            }
            // A free t in Slope(2 t) gets its local meaning only in Slope.
            "Slope" if count == 1 => {
                self.kernel.id("t").is_none() && expression_names(arg).contains(&"t")
            }
            "BarChart" if count >= 6 => {
                index == 3 || index == 2 && expression_names(arg).contains(&inputs[3].trim())
            }
            // Without `y` the input is an object, as a nested command is.
            "SolveODE" => {
                let functions = match count {
                    6 => 2,
                    8 => 3,
                    _ => 1,
                };
                index < functions && matches!(slope_variables(&self.kernel, arg), Some((_, true)))
            }
            _ => false,
        }
    }

    /// The line of an intersection or of roots with one name for `count` or
    /// more points. The name goes to a point that is there, wherever the file
    /// has it. Several points would each get a name: then it goes to the one
    /// where the file has it.
    fn single_point_line(
        &mut self,
        call: &str,
        count: usize,
        label: &str,
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<String, String> {
        let line = format!("{label} = {call}");
        let (mut slot, mut count) = (0, count);
        // A blank cell that is filled cannot be emptied again.
        if self.kernel.id(label).is_none() {
            let (before, start) = (self.kernel.len(), self.kernel.checkpoint());
            let made = self
                .kernel
                .with_explicit_labels(|kernel| exec(kernel, &line));
            let mut points: Vec<_> = self.kernel.ids_from(before).collect();
            points.retain(|&id| !self.kernel.label(id).starts_with('\0'));
            let saved = elements.get(label).and_then(|el| coords3(el));
            let is_there = |&id: &Id| match (self.kernel.value(id), saved) {
                (Value::Point { x, y }, Some([u, v, w])) => {
                    same_coordinate(u, x * w) && same_coordinate(v, y * w)
                }
                _ => false,
            };
            let at = points.iter().position(is_there).unwrap_or(0);
            let alone = matches!(points[..], [id] if self.kernel.label(id) == label);
            self.kernel.rollback(start).map_err(|e| e.to_string())?;
            made?;
            if alone {
                return Ok(line);
            }
            // Only the points that are there now were made.
            let slots = initial_output_slots(&self.kernel, call).unwrap_or_default();
            let mut there = (0..slots.len()).filter(|&n| slots[n]);
            slot = there.nth(at).unwrap_or(at);
            count = count.max(points.len()).max(slot + 1);
        }
        let (skipped, rest) = (", ".repeat(slot), ", ".repeat(count - 1 - slot));
        Ok(format!("{{{skipped}{label}{rest}}} = {call}"))
    }

    /// The names of the common tangents of two conics with an empty one for
    /// each that a short list leaves out. Files of version 1.4.0 and before
    /// list only the tangents that were defined: with an arc they need not be
    /// the first ones.
    fn tangent_names(&self, call: &str, outputs: &[String]) -> Vec<String> {
        let slots = initial_output_slots(&self.kernel, call).unwrap_or_default();
        if slots.iter().filter(|&&defined| defined).count() != outputs.len() {
            let mut names = outputs.to_vec();
            names.resize(outputs.len().max(4), String::new());
            return names;
        }
        let mut names = outputs.iter().cloned();
        let name = |defined| if defined { names.next() } else { None };
        slots
            .into_iter()
            .map(name)
            .map(Option::unwrap_or_default)
            .collect()
    }

    /// The numbers of polygons, points and edges the file names as outputs
    /// of a clip of two polygons (`Union`, `Difference`, `IntersectPath` and
    /// its aliases), in the order the reference writes them. `None` for any
    /// other command, and for a clip of a path against a region, which
    /// gives segments.
    fn saved_clip_sizes(
        &self,
        name: &str,
        args: &[String],
        labelled: &[String],
        elements: &BTreeMap<&str, &Element>,
    ) -> Option<[usize; 3]> {
        let polygons = args
            .iter()
            .filter(|arg| {
                self.kernel
                    .id(arg)
                    .is_some_and(|id| self.kernel.kind(id) == Kind::Polygon)
            })
            .count();
        let clip = match name {
            "Union" | "IntersectPath" | "IntersectionPaths" | "IntersectRegion" => {
                args.len() == 2 && polygons == 2
            }
            "Difference" => (args.len() == 2 || args.len() == 3) && polygons == 2,
            _ => false,
        };
        if !clip {
            return None;
        }
        let mut sizes = [0; 3];
        for label in labelled {
            match elements.get(label.as_str())?.kind.as_str() {
                "polygon" => sizes[0] += 1,
                "point" => sizes[1] += 1,
                "segment" => sizes[2] += 1,
                _ => return None,
            }
        }
        (sizes[0] > 0).then_some(sizes)
    }

    /// Loading an indexed self-intersection seeds the shared solver from
    /// the saved first position. If that position is stale, the incident
    /// point moves to the second output on the first update.
    fn saved_self_circle_swap(
        &mut self,
        circle: Id,
        name: &str,
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<bool, String> {
        if let Some(&swap) = self.self_circle_swaps.get(&circle) {
            return Ok(swap);
        }
        let Some((label, [x, y, z])) = self
            .self_circle_first
            .get(name)
            .and_then(|label| Some((label, coords3(elements.get(label.as_str())?)?)))
        else {
            return Ok(false);
        };
        let saved = [x / z, y / z];
        if !saved.iter().all(|v| v.is_finite()) {
            return Ok(false);
        }
        let checkpoint = self.kernel.checkpoint();
        let actual = exec(
            &mut self.kernel,
            &format!("{label} = Intersect({name}, {name}, 1)"),
        )
        .ok()
        .flatten()
        .map(|id| self.kernel.value(id));
        self.kernel
            .rollback(checkpoint)
            .map_err(|e| e.to_string())?;
        let swap = matches!(actual, Some(Value::Point { x, y }) if !close(saved[0], x) || !close(saved[1], y));
        self.self_circle_swaps.insert(circle, swap);
        Ok(swap)
    }

    /// A saved pair can keep the permutation from an earlier edit. Select
    /// the opposite slots only when both saved coordinates prove a swap.
    fn circle_intersection_swapped(
        &mut self,
        args: &[String],
        outputs: &[String],
        elements: &BTreeMap<&str, &Element>,
    ) -> Result<bool, String> {
        let [first, second, rest @ ..] = outputs else {
            return Ok(false);
        };
        if rest.iter().any(|label| !label.is_empty()) {
            return Ok(false);
        }
        let [a, b] = args else { return Ok(false) };
        let kind = |label: &str| self.kernel.id(label).map(|id| self.kernel.kind(id));
        if !matches!(
            (kind(a), kind(b)),
            (Some(Kind::Line), Some(Kind::Circle | Kind::Conic))
                | (
                    Some(Kind::Circle | Kind::Conic),
                    Some(Kind::Line | Kind::Circle | Kind::Conic)
                )
        ) {
            return Ok(false);
        }
        let point = |label: &str| {
            let [x, y, z] = coords3(elements.get(label)?)?;
            let xy = [x / z, y / z];
            xy.iter().all(|v| v.is_finite()).then_some(xy)
        };
        let (Some(p), Some(q)) = (point(first), point(second)) else {
            return Ok(false);
        };
        let agrees = |p: [f64; 2], q: [f64; 2]| close(p[0], q[0]) && close(p[1], q[1]);
        if agrees(p, q) {
            return Ok(false);
        }
        let start = self.kernel.checkpoint();
        let mut probe = |label: &str, slot| {
            let id = exec(
                &mut self.kernel,
                &format!("{label} = Intersect({a}, {b}, {slot})"),
            )
            .ok()??;
            match self.kernel.value(id) {
                Value::Point { x, y } => Some([x, y]),
                _ => None,
            }
        };
        let actual_first = probe(first, 1);
        let actual_second = probe(second, 2);
        self.kernel.rollback(start).map_err(|e| e.to_string())?;
        Ok(actual_first.is_some_and(|actual| agrees(actual, q))
            && actual_second.is_some_and(|actual| agrees(actual, p)))
    }

    /// The arbitrary constants a line just made beside the labels the file
    /// has for it (`ArbitraryConstantRegistry`).
    fn note_constants_made(&mut self, before: usize, expected: &[String]) {
        let made: Vec<String> = self
            .kernel
            .ids_from(before)
            .filter(|&id| self.kernel.is_arbitrary_constant(id))
            .map(|id| self.kernel.label(id).to_owned())
            .filter(|label| !expected.contains(label))
            .collect();
        self.constants_made.extend(made);
    }

    /// The saved value of an arbitrary constant its command made: the
    /// element after the command finds the number and sets it.
    fn set_arbitrary_constant(&mut self, el: &Element) {
        let id = self.kernel.id(&el.label);
        let value = el.value.as_deref().and_then(|v| v.parse::<f64>().ok());
        if let (Some(id), Some(v)) = (id, value) {
            if self.kernel.set_number(id, v).is_ok() {
                self.out.script.push(format!("SetValue({}, {v})", el.label));
            }
        }
    }

    fn element<'a>(
        &mut self,
        el: &'a Element,
        polygon: Option<Vec<[f64; 2]>>,
        font_size: f64,
        deferred_checks: Option<&mut Vec<SavedCheck<'a>>>,
    ) -> Result<(), ImportError> {
        let expression = self.expressions.remove(&el.label);
        // A Boolean saved as `true` or `false` keeps its definition too
        // (`GeoBoolean`, 112919f), until `setValue` clears it.
        if matches!(el.kind.as_str(), "numeric" | "point" | "boolean")
            && expression.as_deref().is_some_and(|exp| {
                has_saved_literal(el, exp)
                    || (el.kind == "numeric" && exp.trim().parse::<f64>().is_ok_and(f64::is_finite))
            })
        {
            self.literal_expressions.insert(el.label.clone());
        }
        if self.constants_made.contains(&el.label) && expression.is_none() {
            self.claim(&el.label)?;
            self.set_arbitrary_constant(el);
        } else if !self.produced.contains(&el.label) {
            // A second free element of a label redefines the first: the
            // reader keeps the later object (`ConsElementXMLHandler` finds
            // the label and sets the new values on it).
            let again = expression.is_none() && self.element_made.contains(&el.label);
            if expression.is_none() {
                self.element_made.insert(el.label.clone());
            }
            if again {
                self.redefining = Some(el.label.clone());
            } else {
                self.claim(&el.label)?;
            }
            let defined = self.define_element(el, expression.as_deref());
            self.redefining = None;
            defined?;
        }
        if el.kind == "point" {
            self.restore_projection(el)?;
            self.read_path_projections |= raw_coords3(el).is_some_and(|[_,y,_]|y.is_nan())
                && self.kernel.id(&el.label).is_some_and(|id| matches!(self.kernel.def(id),
                     Def::Path(geo_kernel::algo::path::PathDef::On {path}) if self.kernel.conditional_graph(path)));
        } else if el.kind == "line" {
            self.restore_tangent_order(el)?;
        } else if el.kind == "turtle" {
            self.restore_turtle(el)?;
        } else if el.kind == "list" {
            self.restore_list_properties(el)?;
        } else if el.kind == "function" && !el.nan_cas_keys.is_empty() {
            if let Some(id) = self.kernel.id(&el.label) {
                // The Desktop XML handler fills the per-function map
                // in key order before evaluating its dependents.
                let mut keys: Vec<_> = el.nan_cas_keys.iter().collect();
                keys.sort_unstable();
                for key in keys {
                    if let Some(state) = self.kernel.remember_nan_cas(id, key) {
                        if state == geo_kernel::algo::calculus::NanCasState::Inactive
                            && key.starts_with("Integral[")
                        {
                            self.stale_integrals.insert(id);
                        }
                        let property = Property::NanCasResult {
                            label: el.label.clone(),
                            key: key.clone(),
                            state,
                        };
                        self.out.script.push(property.to_string());
                    }
                }
            }
        }
        self.apply_text_style(el, font_size);
        self.apply_text_rounding(el);
        if let Some(id) = self.kernel.id(&el.label) {
            if self.kernel.read_frequency_table(id) {
                self.out.script.push(
                    Property::ReadFrequencyTable {
                        label: el.label.clone(),
                    }
                    .to_string(),
                );
            }
        }
        self.apply_coefficient_simplification(el)?;
        if el.kind == "list" {
            let saved = el
                .object_style
                .preserved_attribute("list", "listType", "val");
            if let Some(kind) = saved.and_then(Kind::from_list_type) {
                let property = Property::ListType {
                    label: el.label.clone(),
                    kind,
                };
                property
                    .apply(&mut self.kernel)
                    .map_err(ImportError::Internal)?;
                self.out.script.push(property.to_string());
            }
        }
        self.record_element(el, expression.as_deref());
        self.restore_random_number(el);
        if let Some(checks) = deferred_checks {
            checks.push(SavedCheck {
                element: el,
                expression,
                polygon,
            });
        } else {
            self.check_saved_value(el, expression.as_deref(), polygon.as_deref());
        }
        Ok(())
    }

    fn restore_list_properties(&mut self, el: &Element) -> Result<(), ImportError> {
        let Some(id) = self.kernel.id(&el.label) else {
            return Ok(());
        };
        let Some(properties) = el.object_style.preserved.as_deref() else {
            return Ok(());
        };
        let index = properties.selected_index();
        // An angle interval can change a later Element(L, n) numerically.
        // Apply it during script replay, before checking dependent objects.
        let interval = properties
            .for_class("list")
            .iter()
            .any(|tag| tag.is_angle_style());
        if index.is_none() && !interval {
            return Ok(());
        }
        let mut style = self.kernel.appearance(id).clone();
        style.selected_index = index;
        if interval {
            let mut tags = el.object_style.saved_tags();
            if let Some(saved) = &mut tags {
                saved.tags.retain(|tag| {
                    matches!(
                        tag.name.as_str(),
                        "angleStyle" | "allowReflexAngle" | "forceReflexAngle"
                    )
                });
            }
            style.saved_tags = tags;
        }
        let property = Property::Appearance {
            label: el.label.clone(),
            style: Box::new(style),
        };
        property
            .apply(&mut self.kernel)
            .map_err(ImportError::Internal)?;
        self.out.script.push(property.to_string());
        Ok(())
    }

    fn apply_coefficient_simplification(&mut self, el: &Element) -> Result<(), ImportError> {
        let Some(id) = self
            .kernel
            .id(&el.label)
            .filter(|&id| el.kind == "function" && self.kernel.kind(id) == Kind::Function)
        else {
            return Ok(());
        };
        // ConsElementXMLHandler disables simplification before reading the tag.
        let tag = "simplifyCoefficients";
        let simplify = el.object_style.preserved_attribute("function", tag, "val") == Some("true");
        if self.kernel.simplifies_coefficients(id) != simplify {
            let mut style = self.kernel.appearance(id).clone();
            style.file_tags.insert(
                tag.to_owned(),
                vec![("val".to_owned(), simplify.to_string())],
            );
            let property = Property::Appearance {
                label: el.label.clone(),
                style: Box::new(style),
            };
            property
                .apply(&mut self.kernel)
                .map_err(ImportError::Internal)?;
            self.out.script.push(property.to_string());
        }
        Ok(())
    }

    fn restore_projection(&mut self, el: &Element) -> Result<(), ImportError> {
        let Some(id) = self.kernel.id(&el.label) else {
            return Ok(());
        };
        let Some([x, y, z]) = coords3(el).filter(|&[_, _, z]| z != 0.0) else {
            return Ok(());
        };
        if self.kernel.curve_projection(id) && (x / z).is_finite() && (y / z).is_finite() {
            let property = Property::CurveProjection {
                label: el.label.clone(),
                x: x / z,
                y: y / z,
            };
            // Reject invalid positions through the normal cross-check.
            // Their dependents must never be evaluated at those coordinates.
            if property.apply(&mut self.kernel).is_ok() {
                self.read_path_projections = true;
                self.out.script.push(property.to_string());
            }
        } else if let Some(angle) = self.kernel.saved_closest_circle_angle(id, x / z, y / z) {
            let property = Property::ClosestCircleAngle {
                label: el.label.clone(),
                angle,
            };
            property
                .apply(&mut self.kernel)
                .map_err(ImportError::Internal)?;
            self.out.script.push(property.to_string());
        }
        Ok(())
    }

    /// The saved place of the first tangent of a pair tells which is which
    /// (`AlgoTangentPoint.initForNearToRelationship`).
    fn restore_tangent_order(&mut self, el: &Element) -> Result<(), ImportError> {
        let id = self.kernel.id(&el.label);
        if !id.is_some_and(|id| self.kernel.is_first_tangent(id)) {
            return Ok(());
        }
        let property = Property::FirstTangent {
            label: el.label.clone(),
            line: coords3(el).unwrap_or([f64::NAN; 3]),
        };
        property
            .apply(&mut self.kernel)
            .map_err(ImportError::Internal)?;
        self.out.script.push(property.to_string());
        Ok(())
    }

    /// The place of a turtle; its path is not saved.
    fn restore_turtle(&mut self, el: &Element) -> Result<(), ImportError> {
        let turtle = self
            .kernel
            .id(&el.label)
            .and_then(|id| self.kernel.turtle(id));
        let (Some(turtle), Some([x, y, z])) = (turtle, raw_coords3(el)) else {
            return Ok(());
        };
        let [x, y] = if z == 1.0 { [x, y] } else { [x / z, y / z] };
        if turtle.coords() == [x, y] {
            return Ok(());
        }
        let property = Property::TurtleCoords {
            label: el.label.clone(),
            x,
            y,
        };
        property
            .apply(&mut self.kernel)
            .map_err(ImportError::Internal)?;
        self.out.script.push(property.to_string());
        Ok(())
    }

    fn restore_regular_vertex(&mut self, el: &Element) -> Result<(), ImportError> {
        let Some(id) = self.kernel.id(&el.label).filter(|_| el.kind == "point") else {
            return Ok(());
        };
        let Def::Polygon(PolygonDef::RegularVertex { a, b, .. }) = self.kernel.def(id) else {
            return Ok(());
        };
        if self.kernel.value(a).is_defined() && self.kernel.value(b).is_defined() {
            return Ok(());
        }
        let Some(coords) = &el.coords else {
            return Ok(());
        };
        let finite = coords3(el)
            .map(|[x, y, z]| (x / z, y / z))
            .filter(|(x, y)| x.is_finite() && y.is_finite());
        let (x, y) = if let Some(point) = finite {
            point
        } else if coords.iter().all(|coord| coord == "NaN") {
            (f64::NAN, f64::NAN)
        } else {
            return Ok(());
        };
        let saved = if x.is_nan() && y.is_nan() {
            Value::Undefined
        } else {
            Value::Point { x, y }
        };
        if self.kernel.value(id) != saved {
            let property = Property::RegularVertex {
                label: el.label.clone(),
                x,
                y,
            };
            property
                .apply(&mut self.kernel)
                .map_err(ImportError::Internal)?;
            self.out.script.push(property.to_string());
        }
        Ok(())
    }

    fn image(
        &mut self,
        el: &Element,
        archive: Option<&AssetArchive<'_>>,
        assets: &mut ImageAssets,
        pending_anchors: bool,
    ) -> Result<(), ImportError> {
        let line = (|| {
            let image = el
                .image
                .as_deref()
                .ok_or("the image has no saved properties")?;
            let name = image.file.as_deref().unwrap_or_default();
            if image.invalid_position {
                return Err("invalid image position".into());
            }
            let mut corners = [None; 4];
            let mut place = |anchor| {
                let (index, corner): &(i32, ImageCorner<String>) = anchor;
                if pending_anchors && matches!(corner, ImageCorner::Point(_)) {
                    return;
                }
                let index = if image.centered { 3 } else { *index as usize };
                if matches!(index, 1 | 2) && corners[0].is_none() {
                    return;
                }
                if let Some(slot) = corners.get_mut(index) {
                    *slot = Some(match corner {
                        ImageCorner::Coordinates(coords) => ImageCorner::Coordinates(*coords),
                        ImageCorner::Point(source) => ImageCorner::Point(source.as_str()),
                    });
                }
            };
            // Inline corner zero is set during XML reading. Other corners
            // and named/expression anchors are installed in their saved order.
            let immediate = |(index, corner): &&(i32, ImageCorner<String>)| {
                *index == 0 && matches!(corner, ImageCorner::Coordinates(_))
            };
            for anchor in image.start_points.iter().filter(immediate) {
                place(anchor);
            }
            for anchor in image
                .start_points
                .iter()
                .filter(|anchor| !immediate(anchor))
            {
                place(anchor);
            }
            let [a, b, d, center] = corners;
            let placement = match (image.anchors_in_screen_coords, image.centered, a) {
                (true, true, _) | (true, false, None) => {
                    ImagePlacement::Screen(image.screen.unwrap_or_default())
                }
                _ => ImagePlacement::World {
                    corners: if image.centered {
                        [center, None, None]
                    } else {
                        [a, b, d]
                    },
                    centered: image.centered,
                    screen_coords: image.anchors_in_screen_coords,
                },
            };
            if !name.is_empty() {
                assets.load(&mut self.kernel, archive, name)?;
            }
            let rhs = geo_kernel::script::image::definition(name, placement, image.style);
            Ok(format!("{} = {rhs}", el.label))
        })();
        if self.kernel.id(&el.label).is_some() {
            match line.and_then(|line| {
                exec(&mut self.kernel, &line)?;
                Ok(line)
            }) {
                Ok(line) => self.out.script.push(line),
                Err(reason) => self.skip(&el.label, &el.kind, reason),
            }
            return Ok(());
        }
        match line {
            Ok(line) => match self.run(&line, std::slice::from_ref(&el.label))? {
                Ok(()) => {
                    let id = self.kernel.id(&el.label).expect("accepted image");
                    let image = self.kernel.image(id).expect("accepted raster");
                    if !image.name.is_empty() && assets.emitted.insert(image.name.clone()) {
                        self.out.image_assets.push(Property::ImageAsset {
                            name: image.name.clone(),
                            asset: image.asset.clone(),
                        });
                    }
                    self.out.script.push(line);
                    self.record_element(el, None);
                    self.check_saved_value(el, None, None);
                }
                Err(e) => self.skip(&el.label, &el.kind, e),
            },
            Err(e) => self.skip(&el.label, &el.kind, e),
        }
        Ok(())
    }

    fn define_element(
        &mut self,
        el: &Element,
        expression: Option<&str>,
    ) -> Result<(), ImportError> {
        if let Some(source) = el.frozen_copy.as_deref().filter(|source| {
            matches!(el.kind.as_str(), "conicpart" | "locus" | "list")
                && geo_kernel::script::has_frozen_copy(source)
        }) {
            let line = format!("{} = {source}", el.label);
            match self.run(&line, std::slice::from_ref(&el.label))? {
                Ok(()) => self.out.script.push(line),
                Err(error) => self.skip(&el.label, &el.kind, error),
            }
            return Ok(());
        }
        // `(?, ?)` leaves a free object too, which can take a value.
        let typed_undefined = expression.is_some_and(|exp| exp.trim() == "(?, ?)")
            && matches!(el.kind.as_str(), "point" | "vector")
            && el.coords.as_ref().is_none_or(|c| has_nan(c));
        if el.slider.is_some()
            && matches!(el.kind.as_str(), "numeric" | "angle")
            && expression.is_some_and(|s| {
                matches!(s.trim(), "NaN" | "?")
                    || self.kernel.input_box_number(s).is_some_and(f64::is_nan)
            })
            && is_label(&el.label)
        {
            // NaN on input makes a free GeoNumeric. A live endpoint
            // will resolve it after the element has supplied its bounds.
            self.undefined_slider_inputs.insert(el.label.clone());
            let line = format!("{} = $slider(NaN, -inf, inf)", el.label);
            return self.accept_expression(
                &el.label,
                &el.kind,
                Ok((line, expression_kind(&el.kind).ok())),
                expression.map(|s| (el, s)),
            );
        }
        if let Some(infinite) = expression
            .filter(|_| {
                el.slider.is_some()
                    && el.kind == "numeric"
                    && is_label(&el.label)
                    && el.value.as_deref().and_then(saved_infinity).is_some()
            })
            .and_then(|exp| self.kernel.input_box_number(exp))
            .filter(|n| n.is_infinite())
        {
            let line = format!("{} = $slider({infinite}, -inf, inf)", el.label);
            return self.accept_expression(
                &el.label,
                &el.kind,
                Ok((line, Some(Kind::Number))),
                expression.map(|s| (el, s)),
            );
        }
        if let Some(exp) = expression.filter(|exp| !typed_undefined && !has_saved_literal(el, exp))
        {
            // A direct copy has the source's type, even for a conic part
            // (arc or sector) or a function saved without a new signature.
            if let Some(source) = self.kernel.id(exp.trim()) {
                let kind = self.kernel.kind(source);
                if matches!(
                    kind,
                    Kind::Polygon | Kind::PolyLine | Kind::Arc | Kind::Sector | Kind::FunctionNVar
                ) && kind_agrees(&el.kind, kind)
                    && is_label(exp.trim())
                    && is_label(&el.label)
                {
                    let line = format!("{} = {}", el.label, exp.trim());
                    return self.accept_expression(
                        &el.label,
                        &el.kind,
                        Ok((line, Some(kind))),
                        Some((el, exp)),
                    );
                }
            }
            let result = expression_kind(&el.kind).and_then(|kind| {
                let line = match self.typed_function_line(&el.label, kind, exp) {
                    Some(line) => line,
                    None => object_expression(&self.kernel, &el.label, kind, exp)?,
                };
                Ok((line, Some(kind)))
            });
            return self.accept_expression(&el.label, &el.kind, result, Some((el, exp)));
        }
        if self.define_user_input(el)? {
            return Ok(());
        }
        match self.free_object(el, expression)? {
            // Without a square term the equation would make a line.
            Ok(line) if el.kind == "conic" => {
                let made = Ok((line, Some(Kind::Conic)));
                return self.accept_expression(&el.label, &el.kind, made, None);
            }
            Ok(line) => match self.run(&line, std::slice::from_ref(&el.label))? {
                Ok(()) => self.out.script.push(line),
                Err(e) => self.skip(&el.label, &el.kind, e),
            },
            Err(reason) => {
                let sample = self
                    .tool_inputs
                    .contains(&el.label)
                    .then(|| crate::tools::sample(el))
                    .flatten();
                let undefined = sample.is_none();
                // The reader finds the object and has nothing to set on it.
                if undefined
                    && self.redefining.is_some()
                    && matches!(el.kind.as_str(), "point" | "list")
                    && el.coords.is_none()
                {
                    return Ok(());
                }
                match sample.or_else(|| undefined_object(el, typed_undefined)) {
                    Some(line) => match self.run(&line, std::slice::from_ref(&el.label))? {
                        Ok(()) => {
                            self.out.script.push(line);
                            // A free point or vector keeps no expression: its
                            // value is taken away once it is there.
                            if undefined && matches!(el.kind.as_str(), "point" | "vector") {
                                let label = el.label.clone();
                                let property = Property::UndefinedValue { label };
                                property
                                    .apply(&mut self.kernel)
                                    .map_err(ImportError::Internal)?;
                                self.out.script.push(property.to_string());
                            }
                        }
                        Err(e) => self.skip(&el.label, &el.kind, e),
                    },
                    None => self.skip(&el.label, &el.kind, reason),
                }
            }
        }
        Ok(())
    }

    /// The line of a function that the file holds as the equation the user
    /// typed, `f: y = sin(x)` or `f: z = x y`. The file says that it is a
    /// function (`setForceFunction`): an equation that alone would make
    /// another object, as `y = x^2`, is written with a signature.
    fn typed_function_line(&mut self, label: &str, kind: Kind, exp: &str) -> Option<String> {
        let at = defining_equals(exp).filter(|_| is_label(label))?;
        let side = exp[..at].trim();
        let side = side
            .strip_prefix(label)
            .and_then(|side| side.trim_start().strip_prefix(':'))
            .map_or(side, str::trim);
        let body = expression_line(&exp[at + 1..]).ok()?;
        match (kind, side) {
            (Kind::Function, "y") => {}
            (Kind::FunctionNVar, "z") => return Some(format!("{label}(x, y) = {body}")),
            _ => return None,
        }
        let typed = format!("{label}: y = {body}");
        let (before, start) = (self.kernel.len(), self.kernel.checkpoint());
        let function = matches!(exec(&mut self.kernel, &typed),
            Ok(Some(id)) if self.kernel.kind(id) == Kind::Function);
        if self.kernel.len() != before {
            self.kernel.rollback(start).ok()?;
        }
        Some(if function {
            typed
        } else {
            format!("{label}(x) = {body}")
        })
    }

    /// `handleUserInput`: an independent implicit curve is defined by the
    /// equation its `<userinput value=>` holds. An equation the kernel does
    /// not make an implicit curve of leaves the saved coefficients to define
    /// it.
    fn define_user_input(&mut self, el: &Element) -> Result<bool, ImportError> {
        let Some(line) = el.implicit_user_input.as_deref().and_then(|value| {
            object_expression(&self.kernel, &el.label, Kind::ImplicitCurve, value).ok()
        }) else {
            return Ok(false);
        };
        let before = self.kernel.len();
        let checkpoint = self.kernel.checkpoint();
        let made = exec(&mut self.kernel, &line).ok().flatten();
        let accepted = made.is_some_and(|id| {
            self.kernel.label(id) == el.label
                && self.kernel.kind(id) == Kind::ImplicitCurve
                && self
                    .kernel
                    .ids_from(before)
                    .all(|other| other == id || self.kernel.label(other).starts_with('\0'))
        });
        if accepted {
            self.out.script.push(line);
        } else if self.kernel.len() != before {
            self.kernel
                .rollback(checkpoint)
                .map_err(|e| ImportError::Internal(e.to_string()))?;
        }
        Ok(accepted)
    }

    fn record_element(&mut self, el: &Element, expression: Option<&str>) {
        if let Some(id) = self.kernel.id(&el.label) {
            // A conic that has no definition any more shows the equation of
            // its coefficients (`GeoConicND.toValueString`).
            let implicit = EquationForm::Implicit;
            let saved = match &el.equation_form {
                None | Some(EquationForm::User)
                    if el.kind == "conic"
                        && expression.is_none()
                        && matches!(self.kernel.def(id), Def::Equation(_)) =>
                {
                    Some(&implicit)
                }
                form => form.as_ref(),
            };
            if let Some(form) = saved.filter(|form| self.kernel.equation_form(id) != Some(*form)) {
                let line = EquationStyle {
                    label: &el.label,
                    form: form.clone(),
                }
                .to_string();
                match exec(&mut self.kernel, &line) {
                    Ok(_) => self.out.script.push(line),
                    Err(e) => self.out.warn(
                        format!("equation style for `{}`: {e}", quote(&el.label)),
                        format!(
                            "Nie udało się wczytać postaci równania obiektu „{}”.",
                            el.label
                        ),
                    ),
                }
            }
            if let Some(current) = self.kernel.angle_style(id) {
                let initial =
                    if expression.is_none() && matches!(self.kernel.def(id), Def::Angle(_)) {
                        AngleStyle::default()
                    } else {
                        current
                    };
                let style = el
                    .object_style
                    .preserved
                    .as_deref()
                    .map_or(initial, |properties| properties.angle_style(initial));
                if style != current {
                    let line = format!("$angleStyle({}, {})", el.label, style.xml_code());
                    match exec(&mut self.kernel, &line) {
                        Ok(_) => self.out.script.push(line),
                        Err(e) => self.out.warn(
                            format!("angle style for `{}`: {e}", quote(&el.label)),
                            format!("Nie udało się wczytać stylu kąta obiektu „{}”.", el.label),
                        ),
                    }
                }
            }
            // A saved point or vector prints in the coordinate style of its
            // file; one whose style follows its definition keeps that.
            if let Some(style) = el
                .object_style
                .preserved
                .as_deref()
                .and_then(|properties| properties.coordinate_style(&el.kind))
            {
                if self.kernel.coordinate_mode(id) != Some(style) {
                    let line = format!("$coordStyle({}, {})", el.label, style.xml_name());
                    match exec(&mut self.kernel, &line) {
                        Ok(_) => self.out.script.push(line),
                        Err(e) => self.out.warn(
                            format!("coordinate style for `{}`: {e}", quote(&el.label)),
                            format!(
                                "Nie udało się wczytać zapisu współrzędnych obiektu „{}”.",
                                el.label
                            ),
                        ),
                    }
                }
            }
            // An explicit false also overrides the mode inherited by FormulaText.
            let symbolic = el
                .object_style
                .preserved
                .as_deref()
                .and_then(|properties| properties.symbolic(&el.kind));
            if (symbolic == Some(true)
                || (symbolic == Some(false)
                    && self.kernel.kind(id) == Kind::Text
                    && self.kernel.symbolic_mode(id)))
                && matches!(
                    self.kernel.kind(id),
                    Kind::Number | Kind::Angle | Kind::List | Kind::Text | Kind::InputBox
                )
            {
                let line = format!("$symbolic({}, {})", el.label, symbolic == Some(true));
                match exec(&mut self.kernel, &line) {
                    Ok(_) => self.out.script.push(line),
                    Err(e) => self.out.warn(
                        format!("symbolic mode of `{}`: {e}", quote(&el.label)),
                        format!(
                            "Nie udało się wczytać trybu symbolicznego obiektu „{}”.",
                            el.label
                        ),
                    ),
                }
            }
            // The reader hides an object that its element tag creates until
            // a `<show>` tag shows it (`ConsElementXMLHandler`); an object of
            // a command or an expression keeps its visibility without one.
            // A number or an angle starts hidden (`GeoNumeric` hides itself
            // in its constructor), and the writer leaves `<show>` out of an
            // object that cannot be drawn, so a number, an angle or a list
            // saved without one normally loads hidden. A chart, area or
            // slope turns visibility back on when its algorithm calls
            // setDrawable(true). A tool takes visibility from AlgoMacro.
            let untagged_free = el.shown.is_none()
                && !self
                    .kernel
                    .id(&el.label)
                    .is_some_and(|id| self.kernel.is_drawn_number(id))
                && (self.element_made.contains(&el.label)
                    || (!self.in_tool && matches!(el.kind.as_str(), "numeric" | "angle" | "list")));
            if el.shown == Some(false)
                || untagged_free
                || self.undefined_slider_inputs.contains(&el.label)
            {
                self.out.hidden.push(el.label.clone());
            }
        }
    }

    /// ConsElementXMLHandler.needsValuesFromXML includes algorithms
    /// implementing SetRandomValue. Give the saved number to that
    /// algorithm before reading dependents. It still checks its input
    /// range and the usual cross-check still runs. Opening a document
    /// performs a separate full random update afterwards.
    fn restore_random_number(&mut self, el: &Element) {
        if el.kind != "numeric" {
            return;
        }
        let Some(id) = self.kernel.id(&el.label) else {
            return;
        };
        let Some(value) = el.value.as_deref().and_then(num).filter(|v| v.is_finite()) else {
            return;
        };
        if self.kernel.random_root_values(id).is_none() {
            return;
        }
        // RandomElement records the index, rather than the number at
        // that index. Let the kernel resolve the saved element first.
        if !self.kernel.set_random_element(id, &Value::Number(value)) {
            self.kernel.set_random_root_values(id, &[value], true);
        }
        if let Some(values) = self.kernel.random_root_values(id).filter(|v| !v.is_empty()) {
            self.out.script.push(
                Property::RandomValues {
                    label: el.label.clone(),
                    values,
                }
                .to_string(),
            );
        }
    }

    fn check_saved_value(
        &mut self,
        el: &Element,
        expression: Option<&str>,
        polygon: Option<&[[f64; 2]]>,
    ) {
        let Some(id) = self.kernel.id(&el.label) else {
            return;
        };
        // A restored self-intersection can exchange its output slots.
        let restored_self_intersection = matches!(
            self.kernel.def(id),
            Def::IntersectCircles { c1, c2, .. }
                if c1 == c2 && self.self_circle_swaps.get(&c1) == Some(&true)
        );
        if restored_self_intersection || self.slot_reinitialized(el, id) {
            return;
        }
        // The expression has already selected the numeric class at this
        // point. Compare against that class, still checking the saved
        // value and coordinates as for any other imported object.
        let mut corrected;
        let expected = if self.changed_scalar_classes.contains_key(&id) {
            corrected = el.clone();
            corrected.kind = if self.kernel.kind(id) == Kind::Angle {
                "angle"
            } else {
                "numeric"
            }
            .into();
            &corrected
        } else {
            el
        };
        if let Some((saved, computed)) =
            cross_check(expected, &self.kernel, id, expression, polygon)
        {
            // The first save after a rename can still contain the former
            // NaN. Only a symbolic definite integral with a recognized
            // stale key can transition from that literal to a number.
            if el.kind == "numeric"
                && el.value.as_deref() == Some("NaN")
                && matches!(self.kernel.value(id), Value::Number(n) if n.is_finite())
                && self
                    .kernel
                    .nan_cas_source(id)
                    .is_some_and(|source| self.stale_integrals.contains(&source))
            {
                return;
            }
            // The reader makes one tangent where the file can have both, or
            // gives the only one of an arc to the first.
            if self.kernel.reads_missing_tangent(id) {
                return;
            }
            // A later point of a root command that a file has without its
            // root does not update its readers when the root comes back, nor
            // when it goes again: they are saved with the value they had, and
            // reading that file computes them, here and there.
            let number = el
                .value
                .as_deref()
                .and_then(num)
                .is_some_and(f64::is_finite);
            if el.kind == "numeric" && self.kernel.reads_late_roots_only(id, number) {
                return;
            }
            self.out.mismatched.push(Mismatch {
                label: el.label.clone(),
                saved,
                computed,
            });
        }
    }

    /// Whether `el` is a point of an `Intersect` command with a limited path
    /// whose saved coordinates are now those of another output of the same
    /// command that the file left undefined.
    fn slot_reinitialized(&self, el: &Element, id: Id) -> bool {
        if el.kind != "point" || self.kernel.value(id).is_defined() {
            return false;
        }
        let Some(&group) = self.intersect_siblings.get(&el.label) else {
            return false;
        };
        let IntersectGroup {
            first,
            second,
            undefined,
        } = &self.intersect_groups[group];
        let kind = |label: &str| self.kernel.id(label).map(|x| self.kernel.kind(x));
        if ![first, second]
            .iter()
            .any(|a| kind(a).is_some_and(|k| k.is_limited_path()))
        {
            return false;
        }
        let Some(saved) = coords3(el).map(|[x, y, z]| (x / z, y / z)) else {
            return false;
        };
        undefined.iter().any(|other| {
            self.kernel.id(other).is_some_and(|id| {
                matches!(self.kernel.value(id), Value::Point { x, y }
                    if close(x, saved.0) && close(y, saved.1))
            })
        })
    }

    /// The reference's reader sets whether a segment, ray, arc or sector
    /// allows outlying intersections while it reads its element: to the
    /// saved value, or to `true` for a file too old to save the tag. An
    /// intersection the file makes later already sees it, so the flag is
    /// restored here and not with the other style properties. The image of
    /// a limited path has the flag of its original until then.
    fn restore_outlying_early(&mut self, el: &Element) {
        let allowed = el.outlying_intersections.unwrap_or(true);
        if self
            .kernel
            .id(&el.label)
            .is_none_or(|id| self.kernel.allow_outlying_intersections(id) == allowed)
        {
            return;
        }
        let property = Property::OutlyingIntersections {
            label: el.label.clone(),
            allowed,
        };
        // An object of another kind: the reference ignores the tag there too.
        if property.apply(&mut self.kernel).is_ok() {
            self.out.script.push(property.to_string());
        }
    }

    /// The reference's reader sets a slider's endpoints while it reads the
    /// slider's element, so an object that reads the slider later (an
    /// optimizer checking its bounds) already sees them. Expression
    /// endpoints whose objects exist at this point are restored now; the
    /// others wait for the end of the file.
    fn restore_slider_early(&mut self, el: &Element) {
        let Some([Some(min), Some(max)]) = &el.slider else {
            return;
        };
        // The bounds of an angle are no part of its line, also when they are
        // numbers.
        match el.kind.as_str() {
            "numeric"
                if literal_slider_bounds(el).is_none()
                    || self
                        .kernel
                        .id(&el.label)
                        .is_some_and(|id| !self.kernel.has_slider_bounds(id)) => {}
            "angle" => {}
            _ => return,
        }
        let (Ok(min), Ok(max)) = (expression_line(min), expression_line(max)) else {
            return;
        };
        if self.kernel.id(&el.label).is_none() {
            return;
        }
        let shown = self.shown_slider_interval(el);
        let property = Property::SliderBounds {
            label: el.label.clone(),
            bounds: [Some(min), Some(max)],
        };
        let checkpoint = self.kernel.checkpoint();
        let (restored, errors) = property.restore(&mut self.kernel);
        match restored {
            Some(property) if errors.is_empty() => {
                self.out.script.push(property.to_string());
                self.read_slider_value(el, shown);
                self.early_bounds.insert(el.label.clone());
            }
            _ => {
                // an endpoint object comes later in the file
                let _ = self.kernel.rollback(checkpoint);
            }
        }
    }

    /// `<value random="true">`: the slider jumps to random values.
    fn restore_random(&mut self, el: &Element) {
        if !el.random {
            return;
        }
        let property = Property::SliderRandom {
            label: el.label.clone(),
            random: true,
        };
        if let Err(reason) = property.apply(&mut self.kernel) {
            self.out.warn(
                format!("random slider `{}`: {}", quote(&el.label), quote(&reason)),
                format!(
                    "Nie udało się wczytać ustawienia losowości suwaka „{}”.",
                    el.label
                ),
            );
        } else {
            self.out.script.push(property.to_string());
        }
    }

    /// A slider or a point on a path saved as playing plays again, and
    /// moves when the file started the timer. A step or speed that is no
    /// plain number stays the expression it is, which the kernel evaluates
    /// and every frame reads again, as the reference reader does.
    fn restore_animation(&mut self, el: &Element, running: bool) {
        let Some(animation) = el.slider_animation.as_ref().filter(|a| a.playing) else {
            return;
        };
        let Some(id) = self.kernel.id(&el.label) else {
            return;
        };
        if el.slider.is_none() && !self.kernel.is_point_on_path(id) {
            return;
        }
        let plain = |source: &Option<String>| -> Option<f64> {
            source
                .as_deref()
                .and_then(|s| geo_kernel::expr::plain_number(s.trim()))
                .filter(|v| v.is_finite())
        };
        // what is no plain number is an expression
        let expression = |source: &Option<String>, plain: Option<f64>| -> Option<String> {
            match source.as_deref().map(str::trim) {
                Some(source) if plain.is_none() => Some(source.to_owned()),
                _ => None,
            }
        };
        let label = quote(&el.label);
        let (step, speed) = (plain(&animation.step), plain(&animation.speed));
        let property = Property::SliderAnimation {
            label: el.label.clone(),
            step,
            speed: speed.unwrap_or(1.0),
            mode: animation.mode,
            running,
            speed_source: expression(&animation.speed, speed),
            step_source: expression(&animation.step, step),
        };
        match property.apply(&mut self.kernel) {
            Ok(()) => {
                let refused = matches!(
                    &property,
                    Property::SliderAnimation {
                        speed_source: Some(_),
                        ..
                    }
                ) && self
                    .kernel
                    .animation(id)
                    .is_some_and(|a| a.speed_object.is_none() && !a.speed.is_nan());
                if refused {
                    self.out.warn(
                        format!("animation of `{label}`: its saved speed is not a number"),
                        format!("Zapisana prędkość animacji obiektu „{label}” nie jest liczbą."),
                    );
                }
                self.out.script.push(property.to_string());
            }
            Err(reason) => self.out.warn(
                format!("animation of `{label}`: {}", quote(&reason)),
                format!("Nie udało się wczytać animacji obiektu „{label}”."),
            ),
        }
    }

    fn read_slider_value(&mut self, el: &Element, shown: Option<[f64; 2]>) {
        if self.undefined_slider_inputs.contains(&el.label)
            && self.kernel.id(&el.label).is_some_and(|id| {
                !self.kernel.reads(id).is_empty()
                    && matches!(self.kernel.slider_bounds(id),[Some(lo),Some(hi)] if lo<=hi)
            })
        {
            let edit = Property::RetainedSliderValue {
                label: el.label.clone(),
                value: 1.0,
            };
            if let (Some(kept), _) = edit.restore(&mut self.kernel) {
                self.out.script.push(kept.to_string());
            }
        }
        if let Some(edit) = self
            .kernel
            .id(&el.label)
            .and_then(|id| slider_value_on_read(&self.kernel, id, shown))
        {
            if let (Some(kept), _) = edit.restore(&mut self.kernel) {
                self.out.script.push(kept.to_string());
            }
        }
    }

    fn restore_slider(&mut self, el: &Element) {
        let shown = self.shown_slider_interval(el);
        let saved = match (&el.slider, shown) {
            (Some(saved), _) => saved.clone(),
            (None, Some(_)) => [None, None],
            (None, None) => return,
        };
        // The short slider command records the values only. Keep the
        // original spelling when a literal such as 7.0 would lose it.
        if literal_slider_bounds(el).is_some_and(|[min, max]| {
            saved[0].as_deref() == Some(min.to_string().as_str())
                && saved[1].as_deref() == Some(max.to_string().as_str())
                && self
                    .kernel
                    .id(&el.label)
                    .and_then(|id| self.kernel.slider_interval(id))
                    == Some((min, max))
        }) {
            return;
        }

        let label = quote(&el.label);
        let mut bounds = [None, None];
        let endpoints = bounds.iter_mut().zip(&saved).zip(["minimum", "maximum"]);
        for (k, ((bound, saved), endpoint)) in endpoints.enumerate() {
            if let Some(source) = saved {
                match expression_line(source) {
                    Ok(source) => *bound = Some(source),
                    Err(reason) => self.out.warn(
                        format!("slider `{label}` {endpoint}: {}", quote(&reason)),
                        format!(
                            "Nie udało się wczytać {} suwaka „{label}”.",
                            if k == 0 { "minimum" } else { "maksimum" }
                        ),
                    ),
                }
            }
            // what the file leaves out, or what the reference's parser
            // refuses too, keeps the endpoint `<show>` gave
            if bound.is_none() {
                *bound = shown.map(|interval| interval[k].to_string());
            }
        }
        if bounds == [None, None] {
            if saved == [None, None] {
                self.out
                    .notes
                    .push(format!("slider `{label}` has no saved endpoints"));
            }
            return;
        }
        let property = Property::SliderBounds {
            label: el.label.clone(),
            bounds: bounds.clone(),
        };
        let (mut restored, errors) = property.restore(&mut self.kernel);
        if !errors.is_empty() {
            // The reference evaluates an endpoint the kernel cannot, and the
            // reload of the file keeps it as an undefined endpoint object.
            let mut retry = bounds.clone();
            for (k, endpoint) in ["minimum", "maximum"].into_iter().enumerate() {
                if errors.iter().any(|e| e.starts_with(endpoint)) {
                    retry[k] = Some("?".into());
                }
            }
            if retry != bounds {
                let property = Property::SliderBounds {
                    label: el.label.clone(),
                    bounds: retry,
                };
                if let (Some(kept), _) = property.restore(&mut self.kernel) {
                    restored = Some(kept);
                }
            }
        }
        if let Some(property) = restored {
            self.out.script.push(property.to_string());
            self.read_slider_value(el, shown);
        }
        for reason in errors {
            let bound = if reason.starts_with("minimum") {
                "minimum"
            } else if reason.starts_with("maximum") {
                "maksimum"
            } else {
                "zakresu"
            };
            self.out.warn(
                format!("slider `{label}` bounds: {}", quote(&reason)),
                format!("Nie udało się wczytać {bound} suwaka „{label}”."),
            );
        }
    }

    /// `GeoNumeric.setEuclidianVisible(true)` gives a free number shown by
    /// its `<show>` tag an interval before the reader sets the endpoints the
    /// file names (`processMinMaxList`); an endpoint the file leaves out, or
    /// one that does not parse, stays as `setMinFrom` and `setMaxFrom`
    /// derived it from the value.
    fn shown_slider_interval(&self, el: &Element) -> Option<[f64; 2]> {
        if el.shown != Some(true) {
            return None;
        }
        let id = self.kernel.id(&el.label)?;
        match self.kernel.def(id) {
            Def::Number(_)
                if el.kind == "numeric" || self.changed_scalar_classes.contains_key(&id) =>
            {
                el.value
                    .as_deref()
                    .and_then(|value| num(value).or_else(|| saved_infinity(value)))
                    .map(|value| shown_slider_interval(value, false))
            }
            // the value the angle style of the file left
            def if (el.kind == "angle" || self.changed_scalar_classes.contains_key(&id))
                && def.is_free()
                && self.kernel.kind(id) == Kind::Angle =>
            {
                match self.kernel.value(id) {
                    Value::Number(value) => Some(shown_slider_interval(value, true)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn retain_scripts(&mut self, el: &Element) {
        if el.scripts.is_empty()
            || self
                .kernel
                .id(&el.label)
                .is_some_and(|id| self.kernel.control(id).is_some())
        {
            return;
        }
        self.out.script.push(
            Property::ObjectScripts {
                label: el.label.clone(),
                scripts: el.scripts.clone(),
            }
            .to_string(),
        );
    }

    fn apply_text_style(&mut self, el: &Element, font_size: f64) {
        let Some(style) = el
            .text
            .as_deref()
            .filter(|_| self.kernel.id(&el.label).is_some())
        else {
            return;
        };
        self.apply_text_overrides(
            &el.label,
            TextOverrides {
                // `AlgoLaTeX.compute` sets the mode on every update, so the
                // saved flag of its text does not survive a load.
                latex: style
                    .latex
                    .filter(|_| !self.latex_command_texts.contains(&el.label)),
                font: style.font.as_ref().map(|font| TextFont {
                    size: font.multiplier.unwrap_or_else(|| {
                        font.legacy_size.map_or(1.0, |size| {
                            (font_size + f64::from(size)).max(4.0) / font_size
                        })
                    }),
                    serif: font.serif,
                    bold: font.style & 1 != 0,
                    italic: font.style & 2 != 0,
                }),
                offset: style.offset,
                ..TextOverrides::default()
            },
        );
    }

    /// `ConsElementXMLHandler.handleTextDecimals` and `handleTextFigures`:
    /// only a dependent text takes the rounding.
    fn apply_text_rounding(&mut self, el: &Element) {
        use crate::export::Rounding;
        use geo_kernel::kernel::control::NumberRounding;
        let rounding = match el.object_style.rounding {
            Some(Rounding::Decimals(digits)) => {
                u32::try_from(digits).ok().map(NumberRounding::Decimals)
            }
            Some(Rounding::SignificantFigures(digits)) => u32::try_from(digits)
                .ok()
                .filter(|&digits| digits > 0)
                .map(NumberRounding::SignificantFigures),
            None => None,
        };
        let Some(rounding) = rounding.filter(|_| {
            self.kernel.id(&el.label).is_some_and(|id| {
                self.kernel.kind(id) == Kind::Text && !self.kernel.is_independent_text(id)
            })
        }) else {
            return;
        };
        let property = Property::TextRounding {
            label: el.label.clone(),
            rounding,
        };
        match property.apply(&mut self.kernel) {
            Ok(()) => self.out.script.push(property.to_string()),
            Err(e) => self.out.warn(
                format!("text rounding for `{}`: {e}", quote(&el.label)),
                format!(
                    "Nie udało się wczytać zaokrąglenia tekstu obiektu „{}”.",
                    el.label
                ),
            ),
        }
    }

    fn apply_text_position(&mut self, el: &Element) {
        let Some((saved, id)) = el
            .text
            .as_deref()
            .and_then(|style| style.position.as_ref())
            .zip(self.kernel.id(&el.label))
            .filter(|&(_, id)| self.kernel.kind(id) == Kind::Text)
        else {
            return;
        };
        let from_command = self.produced.contains(&el.label)
            && self.kernel.text_position(id) != Some(TextPosition::Origin);
        let position = match saved {
            TextPosition::Point(label) | TextPosition::ScreenPoint(label) => {
                if !self
                    .kernel
                    .id(label)
                    .is_some_and(|p| self.kernel.kind(p) == Kind::Point)
                {
                    self.out.warn(
                        format!("text `{}` has an unavailable start point `{}`", quote(&el.label), quote(label)),
                        format!("Tekst „{}” odwołuje się do niedostępnego punktu początkowego „{label}”.", el.label),
                    );
                    None
                } else if matches!(saved, TextPosition::ScreenPoint(_)) {
                    Some(TextPosition::ScreenPoint(label.as_str()))
                } else {
                    Some(TextPosition::Point(label.as_str()))
                }
            }
            TextPosition::World { x, y } if !from_command => {
                Some(TextPosition::World { x: *x, y: *y })
            }
            TextPosition::Screen { x, y } => Some(TextPosition::Screen { x: *x, y: *y }),
            TextPosition::Undefined if !from_command => Some(TextPosition::Undefined),
            _ => None,
        };
        self.apply_text_overrides(
            &el.label,
            TextOverrides {
                position,
                ..TextOverrides::default()
            },
        );
    }

    fn apply_text_overrides(&mut self, label: &str, overrides: TextOverrides<&str>) {
        if overrides == TextOverrides::default() {
            return;
        }
        let properties = TextProperties { label, overrides };
        match properties.apply(&mut self.kernel) {
            Ok(()) => self.out.script.push(properties.to_string()),
            Err(e) => self.out.warn(
                format!("text properties for `{}`: {e}", quote(label)),
                format!("Nie udało się wczytać właściwości tekstu „{label}”."),
            ),
        }
    }

    /// Roll back any objects that script dispatch creates while trying a
    /// definition that doesn't yield exactly the saved object.
    fn accept_expression(
        &mut self,
        label: &str,
        saved_type: &str,
        line: Result<(String, Option<Kind>), String>,
        expression: Option<(&Element, &str)>,
    ) -> Result<(), ImportError> {
        let before = self.kernel.len();
        let vacancy = self
            .kernel
            .id(label)
            .filter(|&id| self.kernel.is_blank_cell(id));
        let mut checkpoint = Some(self.kernel.checkpoint());
        let mut equation_type = None;
        let result = line.and_then(|(line, kind)| {
            let rhs = line.split_once('=').map_or("", |(_, rhs)| rhs.trim_start());
            let rhs = rhs
                .strip_prefix("$point")
                .or_else(|| rhs.strip_prefix("$vector"))
                .unwrap_or(rhs);
            if !self.skipped.is_empty() {
                if let Some(name) = geo_kernel::expr::expression_names(rhs)
                    .into_iter()
                    .find(|name| self.skipped.contains_key(*name))
                {
                    return Err(format!("depends on the skipped object `{}`", quote(name)));
                }
            }
            let (line, result) = match exec(&mut self.kernel, &line) {
                Err(error) if self.kernel.len() == before && saved_type == "function" => {
                    match geo_kernel::script::read_command_parameter(&mut self.kernel, label, &line)
                    {
                        Some((id, saved)) => (saved, Ok(Some(id))),
                        None => (line, Err(error)),
                    }
                }
                result => (line, result),
            };
            let id = result.map_err(|error| {
                for prefix in ["unknown object `", "unknown command `"] {
                    if let Some(name) = error.strip_prefix(prefix).and_then(|e| e.strip_suffix('`'))
                    {
                        if self.skipped.contains_key(name) {
                            return format!("depends on the skipped object `{}`", quote(name));
                        }
                    }
                }
                format!("expression: {error}")
            })?;
            let Some(id) = id.filter(|&id| {
                self.kernel.label(id) == label
                    && (id.index() >= before || vacancy == Some(id))
                    && !self.kernel.is_blank_cell(id)
                    && self.kernel.ids_from(before).all(|made| {
                        made == id
                            || self.kernel.is_blank_cell(made)
                            || self.kernel.label(made).starts_with('\0')
                    })
            }) else {
                return Err(
                    "the expression must create exactly one object with the saved label".into(),
                );
            };
            if let Some(&preferred) = self.equation_types.get(label) {
                if kind == Some(preferred) && self.kernel.restore_equation_type(id, preferred) {
                    equation_type = Some(Property::EquationType {
                        label: label.to_owned(),
                        kind: preferred,
                    });
                }
            }
            let actual = self.kernel.kind(id);
            // processReplace can leave the element's old class on a
            // slider after a constant of the other class was entered.
            if let Some(saved) = kind.filter(|k| k.is_number() && actual.is_number()) {
                let independent_input = self.kernel.is_free_scalar(id)
                    && expression.is_some_and(|(el, source)| {
                        // A free angle includes an empty layout even
                        // without an interval. Keep its saved definition,
                        // including the input box expression, in that case.
                        el.slider.as_ref().is_some_and(|bounds| {
                            saved != actual
                                || saved != Kind::Angle
                                || bounds.iter().any(Option::is_some)
                        }) || saved != actual && self.kernel.input_box_number(source).is_some()
                    });
                // A reference alone is insufficient. The saved class of
                // the input must cause the saved class of the result.
                let follows_input = saved != actual
                    && !self.changed_scalar_classes.is_empty()
                    && geo_kernel::expr::scalar_class_with_inputs(
                        &self.kernel,
                        id,
                        &self.changed_scalar_classes,
                    ) == Some(saved);
                if independent_input || follows_input {
                    if saved != actual {
                        self.changed_scalar_classes.insert(id, saved);
                    }
                    return Ok(line);
                }
            }
            // An input box can put an independent numeric expression
            // on an angle. The expression creates a number before the
            // angle element is read. Keep its exact value and formula.
            if kind == Some(Kind::Angle)
                && actual == Kind::Number
                && expression
                    .is_some_and(|(_, source)| self.kernel.input_box_number(source).is_some())
            {
                return Ok(line);
            }
            // a saved conic is a circle when its expression makes one
            if let Some(kind) = kind
                .filter(|&kind| kind != actual && !(kind == Kind::Conic && actual == Kind::Circle))
            {
                return Err(format!(
                    "the expression gives a {actual}, expected a {kind}"
                ));
            }
            if let Some((el, exp)) = expression.filter(|_| {
                vacancy.is_none()
                    && self.kernel.reads(id).is_empty()
                    && !self.kernel.reads_view(id)
                    && !self.kernel.has_own_random_draws(id)
            }) {
                if let Some(literal) = exact_literal(el) {
                    let line = format!("{label} = $saved({literal}, {})", expression_line(exp)?);
                    self.kernel
                        .rollback(
                            checkpoint
                                .take()
                                .expect("the original expression is still installed"),
                        )
                        .map_err(|e| e.to_string())?;
                    checkpoint = Some(self.kernel.checkpoint());
                    exec(&mut self.kernel, &line)?;
                    return Ok(line);
                }
            }
            Ok(line)
        });
        match result {
            Ok(line) => {
                self.out.script.push(line);
                if let Some(property) = equation_type {
                    self.out.script.push(property.to_string());
                }
            }
            Err(reason) => {
                if self.kernel.len() != before {
                    self.kernel
                        .rollback(
                            checkpoint
                                .take()
                                .expect("the original expression is still installed"),
                        )
                        .map_err(|e| ImportError::Internal(e.to_string()))?;
                }
                self.skip(label, saved_type, reason);
            }
        }
        Ok(())
    }

    /// The script line of an element that no command made, or why there is
    /// none. The outer `Result` is for a file that is damaged.
    fn free_object(
        &self,
        el: &Element,
        expression: Option<&str>,
    ) -> Result<Result<String, String>, ImportError> {
        let label = el.label.as_str();
        if !is_label(label) {
            return Ok(Err(format!(
                "`{}` is not a label the script can use",
                quote(label)
            )));
        }
        let number = |text: &str| -> Result<f64, ImportError> {
            text.trim()
                .parse::<f64>()
                .map_err(|_| ImportError::BadNumber {
                    label: label.into(),
                    text: text.into(),
                })
        };
        // The line is written with `{}`, which prints the shortest text that
        // reads back as the same f64.
        Ok(match el.kind.as_str() {
            "point" | "vector" => {
                let Some([x, y, z]) = &el.coords else {
                    return Ok(Err("the element has no coordinates".into()));
                };
                let (x, y, z) = (number(x)?, number(y)?, number(z)?);
                if el.kind == "point" {
                    if ![x, y, z].into_iter().all(f64::is_finite) {
                        return Ok(Err("the coordinates are not finite".into()));
                    }
                    if z != 1.0 {
                        return Ok(Ok(format!("{label} = $homogeneousPoint({x}, {y}, {z})")));
                    }
                    Ok(if is_vector_label(label) {
                        format!("{label} = $point({x}, {y})")
                    } else {
                        format!("{label} = ({x}, {y})")
                    })
                } else {
                    if !(x.is_finite() && y.is_finite()) {
                        return Ok(Err("the coordinates are not finite".into()));
                    }
                    Ok(if is_vector_label(label) {
                        format!("{label} = ({x}, {y})")
                    } else {
                        format!("{label} = $vector({x}, {y})")
                    })
                }
            }
            "line" => {
                // A line without an expression stores its equation as ax + by + c = 0.
                let Some([a, b, c]) = &el.coords else {
                    return Ok(Err("the line has no coefficients".into()));
                };
                let [a, b, c] = [number(a)?, number(b)?, number(c)?];
                if [a, b, c].into_iter().all(f64::is_finite) {
                    Ok(format!("{label}: ({a}) * x + ({b}) * y = {}", -c))
                } else {
                    Err("the line coefficients are not finite".into())
                }
            }
            "numeric" => {
                let Some(text) = &el.value else {
                    return Ok(Err("the element has no value".into()));
                };
                let v = number(text)?;
                let bounds = literal_slider_bounds(el);
                // Keep one line per element and its exact literal spelling,
                // including trailing zeros. Two active bounds set the double
                // again on read but leave the definition in place.
                Ok(
                    if let Some(token) = expression.map(str::trim).filter(|token| {
                        // ConsElementXMLHandler.needsValuesFromXML leaves a
                        // typed number alone even if the cached value is stale.
                        geo_kernel::expr::plain_number(token).is_some_and(f64::is_finite)
                    }) {
                        if bounds
                            .is_some_and(|[lo, hi]| lo.is_finite() && hi.is_finite() && lo <= hi)
                        {
                            format!("{label} = $saved({token}, {token})")
                        } else {
                            format!("{label} = {token}")
                        }
                    } else if let Some([min, max]) = bounds {
                        format!("{label} = $slider({v}, {min}, {max})")
                    } else if !v.is_finite() && el.slider.is_some() {
                        // A free number; `restore_slider` sets its endpoints.
                        format!("{label} = $slider({v}, -inf, inf)")
                    } else if v.is_nan() && expression.is_some() {
                        format!("{label} = ?")
                    } else if v.is_infinite() && expression.is_some() {
                        format!("{label} = {}infinity", if v < 0.0 { "-" } else { "" })
                    } else {
                        // A cached value is not a typed decimal, even when
                        // the shortest string for the double is an integer.
                        // Nor is an undefined one a definition: such a number
                        // is as drawable as any other (`GeoElement.isSimple`).
                        format!("{label} = $double({v})")
                    },
                )
            }
            "penstroke" => {
                use geo_kernel::algo::stroke::{
                    parse_saved_coords, saved_definition, smooth_saved_vertices, StrokeData,
                    StrokeView,
                };
                // Bezier points replace whatever the vertices made; the
                // vertices apply to a stroke without points
                let bezier = el
                    .stroke_coords
                    .as_deref()
                    .map(parse_saved_coords)
                    .transpose()
                    .map(|numbers| numbers.map(|n| StrokeData::from_triplets(&n)));
                match bezier {
                    Err(reason) => Err(reason),
                    Ok(Some(data)) if !data.points.is_empty() => {
                        Ok(format!("{label} = {}", saved_definition(&data)))
                    }
                    Ok(_) => match &el.legacy_stroke {
                        None => Ok(format!("{label} = PenStroke()")),
                        Some(coords) => match parse_saved_coords(coords) {
                            Err(reason) => Err(reason),
                            // The reference reader uses its live view before
                            // the saved view is applied to the construction.
                            Ok(numbers) => {
                                let view = StrokeView::of(&self.kernel);
                                smooth_saved_vertices(&numbers, Some(view))
                                    .map(|data| format!("{label} = {}", saved_definition(&data)))
                                    .ok_or_else(|| "invalid view for smoothing a pen stroke".into())
                            }
                        },
                    },
                }
            }
            // GeoGebra writes `1.0E-7`; a rename would find the name `e` in `1e-7`
            "implicitpoly" => Ok(format!(
                "$implicitCoefficients({label}, {})",
                el.implicit_coefficients
                    .as_deref()
                    .unwrap_or("[]")
                    .replace('e', "E")
            )),
            "angle" => match free_angle_raw(el) {
                Some(radians) if radians.is_finite() && expression.is_none() => {
                    Ok(format!("{label} = $double({radians} rad)"))
                }
                Some(radians) if radians.is_finite() => Ok(format!(
                    "{label} = $saved({radians} rad, {}°)",
                    radians.to_degrees()
                )),
                // the value of a slider whose ends are reversed
                _ if el.value.as_deref() == Some("NaN") => {
                    Ok(format!("{label} = $saved(NaN rad, ?)"))
                }
                _ => Err("the angle has no finite value".into()),
            },
            "boolean" => Ok(control_line(
                label,
                "$checkBox",
                Some(boolean_value(Some(el))),
                Some(el),
            )),
            "button" => Ok(control_line(label, "$button", None, Some(el))),
            // an older field is linked to the object its `<linkedGeo>`
            // names once the construction is read (`link_input_boxes`)
            "textfield" => Ok(control_line(label, "$inputBox", Some(""), Some(el))),
            "text" => el
                .value
                .as_ref()
                .map(|s| format!("{label} = {}", text_literal(s)))
                .ok_or_else(|| "the text has no saved expression or value".into()),
            // Dragging a conic leaves only its matrix (`GeoConicND.translate`).
            "conic" => matrix6(el)
                .filter(|matrix| matrix.iter().any(|v| v.abs() > 1e-8))
                .map(|matrix| crate::tools::conic_line(label, matrix))
                .ok_or_else(|| "the matrix of the conic is not finite or 0".into()),
            other => Err(unsupported_element(other)),
        })
    }
}

fn has_nan(texts: &[String]) -> bool {
    texts.iter().any(|text| text.trim() == "NaN")
}

/// The line of an object that the file has without a value, as a script
/// (`SetValue(A, ?)`) or an update of the view left it.
/// `typed` is a point or vector whose expression is `(?, ?)`.
fn undefined_object(el: &Element, typed: bool) -> Option<String> {
    use crate::xml::java_double;
    use geo_kernel::spreadsheet::Address;
    let label = el.label.as_str();
    let coords = el.coords.as_ref();
    Some(match el.kind.as_str() {
        // A vector and a cell are saved with their definition: it must not be
        // the value that they have for a moment here.
        // `new GeoPoint` is undefined until it gets coordinates.
        "point" if typed || coords.is_none_or(|c| has_nan(c)) => {
            if typed || Address::parse(label).is_some() {
                format!("{label} = $saved($point(0, 0), (?, ?))")
            } else if is_vector_label(label) {
                format!("{label} = $point(0, 0)")
            } else {
                format!("{label} = (0, 0)")
            }
        }
        "vector" if typed || coords.is_some_and(|c| has_nan(c)) => {
            format!("{label} = $saved($vector(0, 0), (?, ?))")
        }
        "line" if coords.is_some_and(|c| has_nan(c)) => {
            format!("{label}: (?) * x + (?) * y = ?")
        }
        // `GeoConicND.checkDefined`: a number is not finite or all are 0
        "conic" if el.matrix.as_ref()?.iter().all(|v| java_double(v).is_some()) => {
            undefined_line(label, "conic")?
        }
        "list" => undefined_line(label, "list")?,
        _ => return None,
    })
}

/// The line of a conic or a list without a value. The object has no
/// definition in the file. A second space tells it from a typed line.
pub(crate) fn undefined_line(label: &str, kind: &str) -> Option<String> {
    Some(match kind {
        "conic" => format!("{label}: ?  x^2 + ? y^2 + ? x y + ? x + ? y + ? = 0"),
        "list" => format!("{label} = If(false,  {{}})"),
        _ => return None,
    })
}

fn boolean_value(element: Option<&Element>) -> &'static str {
    if element.and_then(|el| el.value.as_deref()) == Some("false") {
        "false"
    } else {
        "true"
    }
}

fn control_line(label: &str, form: &str, value: Option<&str>, element: Option<&Element>) -> String {
    let caption = element.map_or("", |el| el.caption.as_str());
    let mut args = vec![encode_text(caption)];
    if let Some(value) = value {
        args.insert(0, value.to_string());
    }
    if let Some(el) = element {
        args.extend(encode_scripts(&el.scripts));
    }
    format!("{label} = {form}({})", args.join(", "))
}

fn unsupported_element(kind: &str) -> String {
    let reason = match kind {
        "audio" | "video" | "embed" => "out of scope: media playback and embedded applications",
        "implicitpoly" => "there is no implicit curve kind",
        "turtle" => "only the command `Turtle` makes a turtle",
        _ => return format!("the element type `{}` is not supported", quote(kind)),
    };
    format!("element type `{kind}`: {reason}")
}

/// `GeoNumeric.setMinFrom` and `setMaxFrom` with the factory number (-5 to
/// 5) or angle (0 to 2π): the construction defaults of a file are read after
/// its construction (`MyXMLioJre.readZip`). An angle is in radians.
pub fn shown_slider_interval(value: f64, angle: bool) -> [f64; 2] {
    let bounds = if angle {
        [0.0, std::f64::consts::TAU]
    } else {
        [-5.0, 5.0]
    };
    extend_slider_interval(value, angle, bounds)
}

/// File and undo reads install the minimum first, with the maximum
/// from the show tag still active (ConsElementXMLHandler.processMinMaxList).
/// A broken maximum leaves the intermediate result in place. A broken
/// minimum prevents either cut. A value saved as undefined stays so.
pub fn slider_value_on_read(c: &Construction, id: Id, shown: Option<[f64; 2]>) -> Option<Property> {
    if !c.is_free_scalar(id) || !c.has_slider_bounds(id) {
        return None;
    }
    let Value::Number(value) = c.value(id) else {
        return None;
    };
    let [Some(min), max] = c.slider_bounds(id) else {
        return None;
    };
    if min > max.or_else(|| shown.map(|bounds| bounds[1]))? {
        return Some(Property::UndefinedValue {
            label: c.label(id).to_owned(),
        });
    }
    // A GeoBoolean endpoint registers no min/max listener, so the saved
    // value can lie outside the interval the boolean gives now. The
    // reader's setIntervalMin/Max run resolveMinMax, which sets the value
    // again between two active ordered ends. Other endpoints have already
    // cut the value when they changed.
    if let Some(max) = max {
        // `min <= max` after the check above, and both are finite.
        let inside = value.clamp(min, max);
        if inside != value && c.slider_boolean_inputs(id).iter().any(Option::is_some) {
            return Some(Property::RetainedSliderValue {
                label: c.label(id).to_owned(),
                value: inside,
            });
        }
    }
    (max.is_none() && value < min && min.is_finite()).then(|| Property::RetainedSliderValue {
        label: c.label(id).to_owned(),
        value: min,
    })
}

/// Extends the default interval to cover the value of an existing number.
pub fn extend_slider_interval(value: f64, angle: bool, [mut min, mut max]: [f64; 2]) -> [f64; 2] {
    // `MyMath.nextMultiple(t, Math.PI)`
    let next_multiple = |t: f64| (t / std::f64::consts::PI).ceil() * std::f64::consts::PI;
    if value < min {
        min = if value.floor() > 0.0 {
            0.0
        } else if angle {
            -next_multiple(value.abs())
        } else {
            -next_pretty_number(value.abs())
        };
    }
    if value > max {
        max = if value.ceil() < 0.0 {
            0.0
        } else if angle {
            next_multiple(value)
        } else {
            next_pretty_number(value)
        };
    }
    [min, max]
}

/// `MyMath.nextPrettyNumber(t, 0)`.
fn next_pretty_number(t: f64) -> f64 {
    if t < 0.0 {
        return 1.0;
    }
    // `log10` of a whole power of ten is exact in every libm
    let pot = 10f64.powi(t.log10().floor() as i32);
    let n = t / pot;
    if n > 5.0 {
        10.0 * pot
    } else if n > 2.0 {
        5.0 * pot
    } else {
        2.0 * pot
    }
}

fn literal_slider_bounds(el: &Element) -> Option<[f64; 2]> {
    let [min, max] = el.slider.as_ref()?;
    let bound = |text: &str| num(text).or_else(|| saved_infinity(text));
    Some([bound(min.as_deref()?)?, bound(max.as_deref()?)?])
}

fn expression_kind(saved_type: &str) -> Result<Kind, String> {
    Ok(match saved_type {
        "point" => Kind::Point,
        "vector" => Kind::Vector,
        "numeric" => Kind::Number,
        "button" => Kind::Button,
        "textfield" => Kind::InputBox,
        "image" => Kind::Image,
        "piechart" => Kind::PieChart,
        "angle" => Kind::Angle,
        "function" => Kind::Function,
        "functionnvar" => Kind::FunctionNVar,
        "boolean" => Kind::Boolean,
        "list" => Kind::List,
        "text" => Kind::Text,
        "line" => Kind::Line,
        "segment" => Kind::Segment,
        "ray" => Kind::Ray,
        "conic" => Kind::Conic,
        "curvecartesian" => Kind::Curve,
        "implicitpoly" => Kind::ImplicitCurve,
        other => return Err(unsupported_element(other)),
    })
}

/// Literal objects use the full precision of the saved value.
fn has_saved_literal(el: &Element, exp: &str) -> bool {
    if el.kind == "numeric"
        && el.slider.is_some()
        && el.value.is_some()
        && matches!(exp.trim(), "Infinity" | "-Infinity" | "∞" | "-∞")
    {
        // An infinite literal still supplies a free slider. A changeable
        // endpoint can become inactive after this assignment.
        return true;
    }
    if el.kind == "penstroke" {
        // `AlgoLocusStroke` saves `PenStroke[]`; the points are in the
        // element
        return matches!(exp.trim(), "PenStroke[]" | "PenStroke()");
    }
    if el.kind == "boolean" && el.value.is_some() {
        return matches!(exp.trim(), "true" | "false" | "True" | "False");
    }
    if el.kind == "numeric"
        && el.slider.is_some()
        && exp
            .trim()
            .parse::<f64>()
            .ok()
            .zip(el.value.as_deref().and_then(|v| v.parse::<f64>().ok()))
            .is_some_and(|(definition, value)| {
                definition.is_finite() && value.is_finite() && definition != value
            })
    {
        // The cached double may have been clamped before a live end
        // grew again. The reader starts with the typed definition.
        return false;
    }
    let has_value = match el.kind.as_str() {
        "point" | "vector" => el.coords.is_some(),
        // `ConsElementXMLHandler.needsValuesFromXML` keeps a number's
        // definition. In older files its cached value may still be NaN.
        "numeric" => el
            .value
            .as_deref()
            .is_some_and(|value| value.trim() != "NaN"),
        _ => false,
    };
    has_value && is_literal(exp)
}

fn free_angle_raw(el: &Element) -> Option<f64> {
    let raw = num(el.value.as_deref()?)?;
    Some(match el.object_style.preserved.as_deref() {
        Some(properties) => properties.free_angle_raw(raw, el.angle_value_position),
        None => AngleStyle::Anticlockwise.value(raw),
    })
}

fn exact_literal(el: &Element) -> Option<String> {
    match el.kind.as_str() {
        "point" | "vector" => {
            let [mut x, mut y, z] = coords3(el)?;
            let form = if el.kind == "point" {
                x /= z;
                y /= z;
                "$point"
            } else {
                "$vector"
            };
            (x.is_finite() && y.is_finite()).then(|| format!("{form}({x}, {y})"))
        }
        "numeric" => Some(num(el.value.as_deref()?)?.to_string()),
        "angle" => Some(format!("{} rad", num(el.value.as_deref()?)?)),
        _ => None,
    }
}

fn object_expression(
    c: &Construction,
    label: &str,
    kind: Kind,
    exp: &str,
) -> Result<String, String> {
    if !is_label(label) {
        return Err(format!(
            "`{}` is not a label the script can use",
            quote(label)
        ));
    }
    if matches!(kind, Kind::Function | Kind::FunctionNVar) {
        // The XML writer includes the signature of a named function in `exp`.
        let signature = defining_equals(exp).and_then(|at| {
            let (lhs, rhs) = (&exp[..at], &exp[at + 1..]);
            let (name, parameter) = lhs.trim_end().strip_suffix(')')?.split_once('(')?;
            (!rhs.starts_with('=')).then_some((name.trim(), parameter.trim(), rhs.trim()))
        });
        if kind == Kind::FunctionNVar {
            let Some((name, parameters, function_body)) = signature else {
                let body = expression_line(exp)?;
                if geo_kernel::expr::saved_function_coordinates(c, &body) == Some((true, true)) {
                    return Ok(format!("{label}(x, y) = {body}"));
                }
                return Err("a function of multiple variables needs a signature".into());
            };
            if name != label {
                return Err("the function signature names a different object".into());
            }
            return Ok(format!(
                "{label}({parameters}) = {}",
                expression_line(function_body)?
            ));
        }
        let (parameter, body) = if let Some((name, parameter, body)) = signature {
            if name != label {
                return Err(format!(
                    "the function signature names `{}`, expected `{}`",
                    quote(name),
                    quote(label)
                ));
            }
            if parameter.contains(',') {
                return Err("a function with multiple variables is unsupported".into());
            }
            if !is_label(parameter) {
                return Err(format!(
                    "the function parameter `{}` is unsupported",
                    quote(parameter)
                ));
            }
            (parameter, body)
        } else {
            let body = expression_line(exp)?;
            let parameter =
                if geo_kernel::expr::saved_function_coordinates(c, &body) == Some((false, true)) {
                    "y"
                } else {
                    "x"
                };
            return Ok(format!("{label}({parameter}) = {body}"));
        };
        return Ok(format!("{label}({parameter}) = {}", expression_line(body)?));
    }
    let exp = if kind == Kind::ImplicitCurve {
        exp.strip_prefix(label)
            .and_then(|s| s.strip_prefix(":="))
            .unwrap_or(exp)
    } else {
        exp
    };
    let rhs = expression_line(exp)?;
    let rhs = if kind == Kind::List {
        legacy_function_list(rhs)
    } else {
        rhs
    };
    Ok(match kind {
        Kind::Line | Kind::Conic | Kind::ImplicitCurve => format!("{label}: {rhs}"),
        Kind::Point if is_vector_label(label) || geo_kernel::expr::needs_point_context(c, &rhs) => {
            format!("{label} = $point({rhs})")
        }
        Kind::Vector if !is_vector_label(label) => format!("{label} = $vector({rhs})"),
        _ => format!("{label} = {rhs}"),
    })
}

fn legacy_function_list(rhs: String) -> String {
    let Some(items) = geo_kernel::script::split_list_literal(&rhs) else {
        return rhs;
    };
    let mut changed = false;
    let items = items.into_iter().map(|item| {
        if matches!(geo_kernel::script::split_call(item), Some(("Function", args)) if matches!(args.len(), 3 | 4)) {
            changed = true;
            format!("$functionInterval{}", &item["Function".len()..])
        } else {
            item.to_owned()
        }
    }).collect::<Vec<_>>();
    if changed {
        format!("{{{}}}", items.join(", "))
    } else {
        rhs
    }
}

/// The byte index of the `=` that separates a signature from a body: one
/// outside texts and brackets that is no part of `<=`, `>=`, `==`, `!=` or
/// `:=`.
pub(crate) fn defining_equals(exp: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut previous = ' ';
    let mut chars = exp.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        match ch {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '=' if depth == 0
                && !matches!(previous, '<' | '>' | '!' | '=' | ':')
                && chars.peek().is_none_or(|&(_, next)| next != '=') =>
            {
                return Some(at);
            }
            _ => {}
        }
        previous = ch;
    }
    None
}

/// Convert saved command brackets to parentheses. The kernel already reads
/// the saved spellings of comparisons, logical operators, powers and degrees.
pub fn expression_line(exp: &str) -> Result<String, String> {
    normalized_expression_line(exp, false)
}

fn normalized_expression_line(
    exp: &str,
    preserve_point_increment_brackets: bool,
) -> Result<String, String> {
    let mut out = String::with_capacity(exp.len());
    let mut closers = Vec::new();
    let mut quoted = false;
    for ch in exp.trim().chars() {
        if quoted {
            if ch == '"' {
                quoted = false;
                out.push(ch);
            } else {
                push_escaped_char(&mut out, ch);
            }
            continue;
        }
        let normalized = match ch {
            '#' => {
                return Err("a script comment marker `#` in an expression is unsupported".into())
            }
            '"' => {
                quoted = true;
                ch
            }
            '[' => {
                let end = out.trim_end().len();
                let name = out[..end]
                    .rsplit(|ch: char| !ch.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or("")
                    // `2DataFunction[...]` is a product
                    .trim_start_matches(|ch: char| ch.is_ascii_digit());
                if !name.starts_with(|ch: char| ch.is_ascii_alphabetic()) {
                    return Err("a square bracket must follow a command or function name".into());
                }
                // Keep the spelling until the step parser can distinguish
                // a command from a named function or a list index. This
                // matters for nested calls and the body of Zip as well.
                if preserve_point_increment_brackets && end != out.len() {
                    return Err("a command name must touch its square bracket".into());
                }
                let keep = preserve_point_increment_brackets;
                out.truncate(end);
                closers.push((']', if keep { ']' } else { ')' }));
                if keep {
                    '['
                } else {
                    '('
                }
            }
            '(' | '{' => {
                let close = if ch == '(' { ')' } else { '}' };
                closers.push((close, close));
                ch
            }
            ')' | ']' | '}' => {
                let close = closers.pop();
                match close {
                    Some((expected, normalized)) if expected == ch => normalized,
                    _ if ch == ']' || close.is_some_and(|(expected, _)| expected == ']') => {
                        return Err("mismatched command square brackets in expression".into());
                    }
                    _ => return Err(format!("unexpected `{ch}` in expression")),
                }
            }
            '·' => '*',
            '\r' | '\n' => ' ',
            _ => ch,
        };
        out.push(normalized);
    }
    if quoted {
        return Err("unclosed text literal in expression".into());
    }
    if let Some((closer, _)) = closers.pop() {
        return Err(format!("missing `{closer}` in expression"));
    }
    Ok(out)
}

/// Whether the command reads its first input with a variable of its own.
pub(crate) fn has_local_variable(name: &str, count: usize) -> bool {
    match name {
        "Sequence" | "Iteration" | "IterationList" => count >= 4,
        "Sum" | "Product" => count == 4,
        "KeepIf" | "CountIf" => count == 3,
        "Zip" => true,
        _ => false,
    }
}

/// Labels and numbers keep the command's ordinary overload resolution.
/// The remaining arguments can create anonymous expression objects on demand.
fn pass_argument(arg: &str, raw: bool) -> Result<String, String> {
    if arg.contains('\0') || arg.is_empty() {
        return Err("invalid command input".into());
    }
    if raw || (arg.len() <= MAX_TOKEN_BYTES && (is_label(arg) || num(arg).is_some())) {
        Ok(arg.to_owned())
    } else {
        Ok(format!("$arg({arg})"))
    }
}

/// A number written by GeoGebra: `3`, `-0.5`, `1.0E-5`, or a point `(x, y)`.
fn is_literal(s: &str) -> bool {
    let number = |t: &str| t.trim().parse::<f64>().is_ok_and(f64::is_finite);
    let s = s.trim();
    match s.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        Some(inner) => matches!(inner.split_once(','), Some((x, y)) if number(x) && number(y)),
        None => number(s),
    }
}

/// An expression with no object in it, only numbers and operators:
/// digits, `.`, `,`, `+ - * / ^`, parentheses, white space, and an exponent
/// `E` or `e` right after a digit or `.`. The importer uses parsed dependencies
/// to recognize independent objects, including expressions with named constants.
pub fn is_constant_expression(s: &str) -> bool {
    let mut previous = ' ';
    let mut digits = false;
    for ch in s.chars() {
        let ok = match ch {
            '0'..='9' => {
                digits = true;
                true
            }
            '.' | ',' | '+' | '-' | '*' | '/' | '^' | '(' | ')' => true,
            c if c.is_whitespace() => true,
            'E' | 'e' => previous.is_ascii_digit() || previous == '.',
            _ => false,
        };
        if !ok {
            return false;
        }
        previous = ch;
    }
    digits
}

/// A label: letters, digits, `_`, `'` and an index `_{...}` whose inside has
/// letters, digits, `_` and `'` (the same rule as the kernel's output labels).
fn is_label(s: &str) -> bool {
    let (base, index) = match s.strip_suffix('}').and_then(|t| t.split_once("_{")) {
        Some((base, inner)) => (base, Some(inner)),
        None => (s, None),
    };
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';
    let ok_index = index.is_none_or(|d| !d.is_empty() && d.chars().all(word));
    let mut chars = base.chars();
    let first = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_');
    ok_index && first && chars.all(word)
}

const TOLERANCE: f64 = 1e-9;

/// `|p - q| <= 1e-9 * max(1, |p|, |q|)`, the comparison of the golden files.
fn close(p: f64, q: f64) -> bool {
    p.is_finite() && q.is_finite() && (p - q).abs() <= TOLERANCE * 1.0_f64.max(p.abs()).max(q.abs())
}

fn num(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

/// The infinity a saved number holds, as Java writes it.
fn saved_infinity(text: &str) -> Option<f64> {
    match text.trim() {
        "Infinity" => Some(f64::INFINITY),
        "-Infinity" => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

/// Three numbers of `<coords>`, all finite.
fn coords3(el: &Element) -> Option<[f64; 3]> {
    let [x, y, z] = el.coords.as_ref()?;
    Some([num(x)?, num(y)?, num(z)?])
}

/// Lines and vectors can retain infinite coordinates, and undefined fits can retain NaN.
fn raw_coords3(el: &Element) -> Option<[f64; 3]> {
    let [x, y, z] = el.coords.as_ref()?;
    let parse = crate::xml::java_double;
    Some([parse(x)?, parse(y)?, parse(z)?])
}

fn same_coordinate(p: f64, q: f64) -> bool {
    p == q || close(p, q)
}

/// Whether the lines `(a, b, c)` and `(sa, sb, sc)` are the same up to a
/// positive factor (the orientation of a line is part of its value).
fn same_line(mut line: [f64; 3], mut saved: [f64; 3]) -> bool {
    let normalized = |coords: [f64; 3]| {
        if coords[0].is_infinite() || coords[1].is_infinite() {
            // Only the finite components can supply a positive scale.
            let scale = coords
                .into_iter()
                .filter(|v| v.is_finite() && *v != 0.0)
                .map(f64::abs)
                .reduce(f64::max)
                .unwrap_or(1.0);
            Some(coords.map(|v| v / scale))
        } else {
            geo_kernel::algo::unit_normal_coefficients(coords)
        }
    };
    loop {
        let (Some(unit), Some(saved_unit)) = (normalized(line), normalized(saved)) else {
            return false;
        };
        if line[2].is_finite()
            && saved[2].is_finite()
            && (unit[2].is_infinite() || saved_unit[2].is_infinite())
        {
            // Compare both offsets in the same units. A factor of 2^-52
            // leaves an overflowing distance well within the relative-tolerance range.
            line[2] *= f64::EPSILON;
            saved[2] *= f64::EPSILON;
            continue;
        }
        return (0..3).all(|i| {
            if line[i].is_infinite() || saved[i].is_infinite() {
                line[i] == saved[i]
            } else {
                close(unit[i], saved_unit[i])
            }
        });
    }
}

fn saved_text(el: &Element) -> String {
    let mut parts = Vec::new();
    if let Some([x, y, z]) = &el.coords {
        parts.push(format!("coords ({x}, {y}, {z})"));
    }
    if let Some(m) = &el.matrix {
        parts.push(format!("matrix [{}]", m.join(", ")));
    }
    if let Some(v) = &el.value {
        parts.push(format!("value {v}"));
    }
    parts.join(", ")
}

/// A circle read from a saved `<matrix A0..A5>`: centre, squared radius, and
/// the scale of the terms the squared radius is the difference of.
///
/// GeoGebra writes `A0 x^2 + A1 y^2 + A2 + 2 A3 x y + 2 A4 x + 2 A5 y = 0`.
struct SavedCircle {
    cx: f64,
    cy: f64,
    r2: f64,
    /// `cx^2 + cy^2 + |A2 / A0|`: `r2` is a difference of terms of this size,
    /// so its rounding error is a few units of `1e-16` times it.
    scale: f64,
}

/// How many units of `f64::EPSILON * scale` the squared radius recovered from
/// a saved matrix may be off. The matrix elements are computed by GeoGebra
/// from the centre and the radius with a handful of multiplications and
/// additions (each at most one rounding error of a term of size `scale`), and
/// the recovery subtracts terms of the same size: about ten roundings, with a
/// safety factor of four.
const MATRIX_ULPS: f64 = 40.0;

fn saved_circle(el: &Element) -> Option<Option<SavedCircle>> {
    let m = el.matrix.as_ref()?;
    let a: Option<Vec<f64>> = m.iter().map(|t| num(t)).collect();
    let Some(a) = a else {
        return Some(None);
    };
    if a[0] == 0.0 || !close(a[0], a[1]) || a[3].abs() > TOLERANCE * a[0].abs() {
        return Some(None);
    }
    let (cx, cy) = (-a[4] / a[0], -a[5] / a[0]);
    let r2 = cx * cx + cy * cy - a[2] / a[0];
    let scale = cx * cx + cy * cy + (a[2] / a[0]).abs();
    // A radius below the rounding noise of the matrix is a single point;
    // a clearly negative squared radius is no circle.
    (r2 >= -MATRIX_ULPS * f64::EPSILON * scale)
        .then_some(Some(SavedCircle { cx, cy, r2, scale }))
        .or(Some(None))
}

/// Whether the saved matrix, classified on a fresh record the way GeoGebra
/// classifies a conic (`ConicData::set_matrix`), is a single point. GeoGebra
/// reports a circle whose squared radius is within the tolerance of that
/// classification as a single point of radius 0, while the matrix it saves
/// still encodes the tiny radius (a circle of radius 4e-5 dilated by 2, for
/// example).
fn saved_single_point(el: &Element) -> bool {
    let Some(m) = el.matrix.as_ref() else {
        return false;
    };
    let a: Option<Vec<f64>> = m.iter().map(|t| num(t)).collect();
    let Some(Ok(a)) = a.map(<[f64; 6]>::try_from) else {
        return false;
    };
    let mut conic = ConicData::new();
    conic.set_matrix(a);
    conic.defined && conic.ty == ConicType::SinglePoint
}

/// Whether the transformed object `id` has a single point as its source. A
/// degenerate conic keeps its type under a transformation
/// (`GeoConic.dilate`), so the image is a single point although its saved
/// matrix, classified afresh, can encode a tiny radius.
fn single_point_source(c: &Construction, id: Id) -> bool {
    c.inputs(id)
        .any(|source| matches!(c.value(source), Value::Circle { r, .. } if r == 0.0))
}

/// Whether `def` makes the image of an object under a transformation.
fn is_transform_image(def: &Def) -> bool {
    match def {
        Def::Transform(_) => true,
        Def::GeneralConic(g) => matches!(
            g,
            GeneralConicDef::Translate { .. }
                | GeneralConicDef::Rotate { .. }
                | GeneralConicDef::Dilate { .. }
                | GeneralConicDef::MirrorPoint { .. }
                | GeneralConicDef::MirrorLine { .. }
        ),
        _ => false,
    }
}

/// Whether the saved element is defined, judged from its own data: `None`
/// when the file saved nothing to judge by.
fn saved_defined(el: &Element) -> Option<bool> {
    match el.kind.as_str() {
        "point" | "turtle" => el
            .coords
            .as_ref()
            .map(|_| coords3(el).is_some_and(|[_, _, z]| z != 0.0)),
        "vector" => el.coords.as_ref().map(|_| {
            raw_coords3(el).is_some_and(|[x, y, z]| !x.is_nan() && !y.is_nan() && z.is_finite())
        }),
        // A degenerate segment (equal end points) is a defined object whose
        // saved line is (0, 0, 0).
        "segment" => el.coords.as_ref().map(|_| coords3(el).is_some()),
        "line" => el
            .coords
            .as_ref()
            .map(|_| raw_coords3(el).is_some_and(geo_kernel::algo::line_is_defined)),
        "ray" => el
            .coords
            .as_ref()
            .map(|_| coords3(el).is_some_and(|[a, b, _]| a != 0.0 || b != 0.0)),
        // A saved matrix of finite numbers is a defined conic, whatever
        // conic it is (`saved_circle` reads only the circles among them);
        // a matrix with no numbers in it is not.
        "conic" => el.matrix.as_ref().map(|m| {
            m.iter()
                .map(|t| num(t))
                .collect::<Option<Vec<f64>>>()
                .is_some_and(|v| v.iter().all(|x| x.is_finite()) && v.iter().any(|x| *x != 0.0))
        }),
        // an infinite number is a defined value, an infinite angle is not
        "numeric" => el
            .value
            .as_ref()
            .map(|v| num(v).is_some() || saved_infinity(v).is_some()),
        "angle" => el.value.as_ref().map(|v| num(v).is_some()),
        "boolean" => el
            .value
            .as_deref()
            .map(|v| matches!(v.trim(), "true" | "false")),
        _ => None,
    }
}

/// Compares what the kernel computed with what the file saved for the same
/// object. `Some((saved, computed))` for a disagreement: a different value,
/// or one side defined and the other not. `None` when they agree or when the
/// file saved nothing to compare with. Explicit polygons also provide the
/// ordered vertex labels in the command and their coordinates in the elements.
fn cross_check(
    el: &Element,
    c: &Construction,
    id: Id,
    expression: Option<&str>,
    polygon: Option<&[[f64; 2]]>,
) -> Option<(String, String)> {
    let kind = c.kind(id);
    // Saved rays carry their line coefficients even without a finite start.
    let value = if kind == Kind::Ray {
        c.stored_value(id)
    } else {
        c.value(id)
    };
    let kind_matches = kind_agrees(&el.kind, kind);
    // GeoGebra writes independent text as a quoted expression. Dependent
    // texts normally save their definition or command and omit the result.
    let saved_string = (el.kind == "text")
        .then(|| {
            el.value.as_deref().or_else(|| {
                let body = expression?.trim().strip_prefix('"')?.strip_suffix('"')?;
                (!body.contains('"')).then_some(body)
            })
        })
        .flatten();
    let report = || {
        let saved =
            saved_string.map_or_else(|| saved_text(el), |s| format!("value {:?}", quote(s)));
        let computed = if let Some(text) = c.text(id) {
            format!("{kind}, {:?}", quote(text))
        } else if kind == Kind::Conic {
            format!(
                "{kind}, {value:?}, matrix {:?}",
                c.conic(id).map(|d| d.matrix)
            )
        } else {
            format!("{kind}, {value:?}")
        };
        let saved = if !saved.is_empty() {
            if kind_matches {
                saved
            } else {
                format!("{} {saved}", el.kind)
            }
        } else if let Some(exp) = expression {
            format!("{} definition `{}`", el.kind, quote(exp))
        } else if let Some(points) = polygon {
            format!("{} vertices {}", el.kind, points.len())
        } else {
            el.kind.clone()
        };
        Some((saved, computed))
    };
    if !kind_matches {
        return report();
    }
    if polygon.is_some_and(|points| !polygon_agrees(c, id, points)) {
        return report();
    }
    if let Some(saved) = saved_string {
        return (c.text(id) != Some(saved)).then(report).flatten();
    }
    if let Some(exp) = expression {
        let exp = exp.trim();
        match kind {
            Kind::Number
                if el.kind == "numeric" && el.value.as_deref().map(str::trim) == Some("NaN") =>
            {
                if let Some(expected) = num(exp) {
                    return (!matches!(value, Value::Number(actual) if close(actual, expected)))
                        .then(report)
                        .flatten();
                }
            }
            Kind::Function => {
                let body = defining_equals(exp).map_or(exp, |at| exp[at + 1..].trim());
                if let Some(expected) = num(body) {
                    if ![-1.0, 0.0, 1.0].into_iter().all(|x| {
                        c.function_value(id, x)
                            .is_some_and(|actual| close(actual, expected))
                    }) {
                        return report();
                    }
                }
            }
            Kind::List => {
                // A command can give several elements, also in brackets.
                let call = |part: &&str| {
                    let inner = part.strip_prefix('(').and_then(|s| s.strip_suffix(')'));
                    let part = inner.unwrap_or(part);
                    part.ends_with(']') || geo_kernel::script::split_call(part).is_some()
                };
                let parts = geo_kernel::expr::list_literal_elements(exp);
                if let Some(parts) = parts.filter(|parts| !parts.iter().any(call)) {
                    if let Some(list) = c.elements(id) {
                        if !list_agrees(list, parts) {
                            return report();
                        }
                    } else if parts.iter().all(|s| num(s).is_some()) {
                        return report();
                    }
                }
            }
            _ => {}
        }
    }
    // A Cartesian-infinite point can still define a circle. Compare its
    // raw coordinates before checking whether the point can be drawn.
    match value {
        Value::Point { x, y } if x.is_infinite() || y.is_infinite() => {
            if let Some([sx, sy, sz]) =
                raw_coords3(el).filter(|[_, _, z]| z.is_finite() && *z != 0.0)
            {
                return (!(same_coordinate(x, sx / sz) && same_coordinate(y, sy / sz)))
                    .then(report)
                    .flatten();
            }
        }
        _ => {}
    }
    if !value.is_defined() && kind == Kind::Point {
        if let Some([sx, sy, sz]) = coords3(el) {
            match c.stored_value(id) {
                Value::NormalizedPointAtInfinity { x, y } => {
                    return (!(sz == 1.0 && close(x, sx) && close(y, sy)))
                        .then(report)
                        .flatten();
                }
                // Cartesian overflow leaves the XML triple available to
                // geometry. Check that the importer kept all three fields.
                Value::HomogeneousPoint { x, y, z }
                    if sz != 0.0 && (!(sx / sz).is_finite() || !(sy / sz).is_finite()) =>
                {
                    let saved = [sx, sy, sz];
                    let computed = [x, y, z];
                    return (computed != saved && computed != saved.map(|n| -n))
                        .then(report)
                        .flatten();
                }
                _ => {}
            }
        }
    }
    if let Value::Ray { a, b, c, .. } = value {
        // Coincident endpoints leave a zero carrier, also in the file.
        // This is an undefined ray even though its raw start is available.
        if [a, b, c] == [0.0; 3] && el.coords.is_some() {
            return (coords3(el) != Some([0.0; 3])).then(report).flatten();
        }
    }
    // A finite circle far out on a hyperbola can overflow just the
    // constant term in the unscaled XML matrix. A radius cannot be
    // recovered from it, but the centre and the sign are still known.
    if let Value::Circle { cx, cy, r } = value {
        if let Some([xx, yy, constant, xy, x, y]) = &el.matrix {
            let term = cx * cx + cy * cy - r * r;
            if el.kind == "conic"
                && value.is_defined()
                && cx.is_finite()
                && cy.is_finite()
                && r.is_finite()
                && term.is_infinite()
                && saved_infinity(constant) == Some(term)
                && num(xx) == Some(1.0)
                && num(yy) == Some(1.0)
                && num(xy) == Some(0.0)
                && num(x).is_some_and(|x| close(x, -cx))
                && num(y).is_some_and(|y| close(y, -cy))
            {
                return None;
            }
        }
    }
    let saved_defined =
        saved_defined(el).or_else(|| expression.filter(|exp| exp.trim() == "?").map(|_| false));
    match (value.is_defined(), saved_defined) {
        // The value a distribution showed from the distribution it kept
        // after an invalid edit: the reference loads it as undefined too.
        (false, Some(true)) if c.reads_failed_distribution(id) => return None,
        // The first file still holds the numerical integral. The next
        // open sees the saved CAS function and the value becomes NaN.
        (false, Some(true))
            if el.kind == "numeric"
                && el
                    .value
                    .as_deref()
                    .and_then(num)
                    .zip(c.integral_before_cas_restore(id))
                    .is_some_and(|(saved, before)| close(saved, before)) =>
        {
            return None
        }
        (false, Some(true)) | (true, Some(false)) => return report(),
        (false, Some(false)) if kind == Kind::Line && el.coords.is_some() => {
            if let Value::UndefinedLine { a, b, c: intercept } = c.stored_value(id) {
                // Two undefined fits can still have different observable directions.
                let agrees = raw_coords3(el).is_some_and(|saved| {
                    [a, b, intercept]
                        .into_iter()
                        .zip(saved)
                        .all(|(p, q)| same_coordinate(p, q) || p.is_nan() && q.is_nan())
                });
                return (!agrees).then(report).flatten();
            }
            return None;
        }
        (false, _) | (_, None) => return None,
        (true, Some(true)) => {}
    }
    let agrees: Option<bool> = match value {
        Value::Point { x, y } => {
            coords3(el).map(|[sx, sy, sz]| close(x, sx / sz) && close(y, sy / sz))
        }
        Value::Vector { x, y } => raw_coords3(el).map(|[sx, sy, _]| {
            same_coordinate(x, sx) && same_coordinate(y, sy)
        }),
        Value::Line { a, b, c } => raw_coords3(el).map(|saved| same_line([a, b, c], saved)),
        Value::Ray { a, b, c, .. } => {
            coords3(el).map(|saved| same_line([a, b, c], saved))
        }
        Value::Segment { x1, y1, x2, y2 } => coords3(el).map(|saved| {
            if x1 == x2 && y1 == y2 {
                // GeoGebra saves the line of a degenerate segment as (0, 0, 0).
                saved == [0.0, 0.0, 0.0]
            } else {
                same_line([y1 - y2, x2 - x1, x1 * y2 - y1 * x2], saved)
            }
        }),
        Value::Circle { cx, cy, r } => saved_circle(el).map(|s| {
            s.is_some_and(|s| {
                // Centre and radius at the golden rules. The saved radius comes
                // from a difference of terms of size `scale`, so it is no more
                // precise than that: its error is bounded by the rounding of the
                // matrix, not by 1e-9 of the (possibly tiny) radius.
                let rs = s.r2.max(0.0).sqrt();
                let r2_error = MATRIX_ULPS * f64::EPSILON * s.scale;
                let radius_ok = close(r, rs)
                    || (r * r - s.r2).abs() <= r2_error
                    || (r == 0.0
                        && is_transform_image(&c.def(id))
                        && (saved_single_point(el) || single_point_source(c, id)));
                close(cx, s.cx) && close(cy, s.cy) && radius_ok
            })
        }),
        Value::Conic { .. } => matrix6(el)
            .zip(c.conic(id))
            .map(|(saved, computed)| same_matrix(saved, computed.matrix)),
        Value::Number(n) if n.is_infinite() => el
            .value
            .as_deref()
            .map(|saved| saved_infinity(saved) == Some(n)),
        Value::Number(n) => el.value.as_deref().and_then(num).map(|s| {
            let s = if kind == Kind::Angle {
                let raw = if expression.is_none() && c.def(id).is_free() {
                    free_angle_raw(el).unwrap_or(s)
                } else {
                    s
                };
                c.angle_style(id).map_or(raw, |style| style.value(raw))
            } else {
                s
            };
            // The reference computes in one order and writes the inputs
            // in the other. Check the cache against the pre-save value as
            // well as the recomputed value in file order.
            close(n, s) || matches!(c.def(id), Def::Measure(MeasureDef::DistanceLines(first, second))
                if distance_between_lines(c, second, first).is_some_and(|before_save| close(before_save, s)))
        }),
        Value::Bool(b) => el
            .value
            .as_deref()
            .map(|v| v.trim() == if b { "true" } else { "false" }),
        _ => None,
    };
    (agrees == Some(false)).then(report).flatten()
}

fn polygon_agrees(c: &Construction, id: Id, saved: &[[f64; 2]]) -> bool {
    let mut vertices = c.vertices(id);
    saved.iter().all(|&[x, y]| {
        vertices
            .next()
            .flatten()
            .is_some_and(|(px, py)| close(x, px) && close(y, py))
    }) && vertices.next().is_none()
}

fn kind_agrees(saved: &str, actual: Kind) -> bool {
    let expected = match saved {
        "point" | "turtle" => Kind::Point,
        "vector" => Kind::Vector,
        "line" => Kind::Line,
        "ray" => Kind::Ray,
        "segment" => Kind::Segment,
        "conic" => return matches!(actual, Kind::Conic | Kind::Circle),
        "conicpart" => return matches!(actual, Kind::Arc | Kind::Sector),
        "numeric" => Kind::Number,
        "button" => Kind::Button,
        "textfield" => Kind::InputBox,
        "image" => Kind::Image,
        "piechart" => Kind::PieChart,
        "angle" => Kind::Angle,
        "boolean" => Kind::Boolean,
        "function" => Kind::Function,
        "functionnvar" => Kind::FunctionNVar,
        "list" => Kind::List,
        "polygon" => Kind::Polygon,
        "polyline" => Kind::PolyLine,
        "text" => Kind::Text,
        "locus" => Kind::Locus,
        "penstroke" => Kind::PenStroke,
        "curvecartesian" => Kind::Curve,
        "implicitpoly" => Kind::ImplicitCurve,
        _ => return true,
    };
    expected == actual
}

fn matrix6(el: &Element) -> Option<[f64; 6]> {
    let mut matrix = [0.0; 6];
    for (slot, text) in matrix.iter_mut().zip(el.matrix.as_ref()?) {
        *slot = num(text)?;
    }
    Some(matrix)
}

fn same_matrix(saved: [f64; 6], actual: [f64; 6]) -> bool {
    let pivot = (0..6)
        .max_by(|&a, &b| saved[a].abs().total_cmp(&saved[b].abs()))
        .unwrap();
    saved[pivot] != 0.0
        && actual[pivot] != 0.0
        && actual.iter().all(|x| x.is_finite())
        && (0..6).all(|i| close(saved[i] / saved[pivot], actual[i] / actual[pivot]))
}

fn list_agrees(list: geo_kernel::expr::List<'_>, parts: Vec<&str>) -> bool {
    list.len() == parts.len()
        && list
            .iter()
            .zip(parts)
            .all(|(actual, saved)| list_item_agrees(actual, saved))
}

fn list_item_agrees(actual: geo_kernel::expr::Element<'_>, saved: &str) -> bool {
    use geo_kernel::expr::Element as ListElement;
    if let Some(n) = num(saved) {
        matches!(actual, ListElement::Value(Kind::Number, Value::Number(v)) if close(v, n))
    } else if matches!(saved, "true" | "false") {
        matches!(actual, ListElement::Value(Kind::Boolean, Value::Bool(v)) if v == (saved == "true"))
    } else if let Some(parts) = geo_kernel::expr::list_literal_elements(saved) {
        matches!(actual, ListElement::List(inner) if list_agrees(inner, parts))
    } else {
        true
    }
}

#[cfg(test)]
mod tests {
    use crate::import;
    use geo_kernel::{script, Value};

    #[test]
    fn large_finite_line_normals_preserve_slope_and_orientation() {
        use super::same_line;
        let line = [1.62e308, -1.62e308, 0.0];
        assert!(same_line(line, [8.1e307, -8.1e307, 0.0]));
        assert!(!same_line(line, [1.7e308, -9e307, 0.0]));
        assert!(!same_line(line, [-1.62e308, 1.62e308, 0.0]));
        let distant = [0.25, 0.0, 1e308];
        assert!(same_line(distant, [0.125, 0.0, 5e307]));
        assert!(!same_line(distant, [0.25, 0.0, 9e307]));
        assert!(!same_line(distant, [0.25, 0.0, f64::INFINITY]));
    }

    #[test]
    fn saved_text_verification_reports_exact_string_differences() {
        use super::cross_check;
        use crate::xml::{parse, Item};
        let xml = crate::archive::extract_xml(include_bytes!(
            "../../../golden/ggb/saved/saved-texts-001.ggb"
        ))
        .unwrap();
        let mut doc = parse(&xml).unwrap();
        let label = "note";
        let (el, exp) = (
            doc.items
                .iter()
                .find_map(|item| match item {
                    Item::Element(el) if el.label == label => Some(el.as_ref()),
                    _ => None,
                })
                .unwrap(),
            doc.items
                .iter()
                .find_map(|item| match item {
                    Item::Expression {
                        label: name, exp, ..
                    } if name == label => Some(exp.as_str()),
                    _ => None,
                })
                .unwrap(),
        );
        let c = script::load(r#"note = "Survey note second line""#).unwrap();
        assert!(cross_check(el, &c, c.id(label).unwrap(), Some(exp), None).is_some());

        // Supply a cached value alongside the saved expression to exercise
        // mismatch reporting through the converter's normal entry point.
        for item in &mut doc.items {
            if let Item::Element(el) = item {
                if el.label == label {
                    el.value = c.text(c.id(label).unwrap()).map(str::to_owned);
                }
            }
        }
        let imported = super::convert(doc).unwrap();
        assert_eq!(imported.mismatched.len(), 1, "{:?}", imported.mismatched);
        let mismatch = &imported.mismatched[0];
        assert_eq!(mismatch.label, label);
        assert!(mismatch.saved.contains("Survey note second line"));
        assert!(mismatch.computed.contains(r"Survey note\nsecond line"));
    }

    #[test]
    fn saved_verification_detects_different_kinds_and_serialized_values() {
        use super::{coords3, cross_check};
        use crate::xml::{parse, Item};
        let doc = parse(include_str!(
            "../../../golden/ggb/saved/saved-review-001.xml"
        ))
        .unwrap();
        let element = |label| {
            doc.items
                .iter()
                .find_map(|item| match item {
                    Item::Element(el) if el.label == label => Some(el.as_ref()),
                    _ => None,
                })
                .unwrap()
        };
        let exp = |label| {
            doc.items.iter().find_map(|item| match item {
                Item::Expression { label: l, exp, .. } if l == label => Some(exp.as_str()),
                _ => None,
            })
        };
        let c = script::load(
            "chosen = (1.4142135623730951, 1)\nflat(x) = 6\nq = {(1, 1), 1/3, 6, 2pi}\n\
             A = (1, 1)\nB = (3, 4)\nC = (2, 5)\ntri = Polygon(A, B, C)\n\
             n = 6\nel = Ellipse(A, B, n)",
        )
        .unwrap();
        for label in ["chosen", "flat", "q", "el"] {
            assert!(
                cross_check(element(label), &c, c.id(label).unwrap(), exp(label), None).is_some(),
                "{label}"
            );
        }
        let points: Vec<_> = ["A", "B", "C"]
            .into_iter()
            .map(|label| {
                let [x, y, z] = coords3(element(label)).unwrap();
                [x / z, y / z]
            })
            .collect();
        assert!(cross_check(
            element("tri"),
            &c,
            c.id("tri").unwrap(),
            None,
            Some(&points)
        )
        .is_some());
    }

    #[test]
    fn saved_transform_ray_uses_hidden_helpers() {
        let imported = import(include_bytes!(
            "../../../golden/ggb/transform/transform-dilate-007.xml"
        ))
        .unwrap();
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        let c = script::load(&imported.script.join("\n")).unwrap();
        let helpers: Vec<_> = c
            .ids()
            .filter(|&id| c.label(id).starts_with('\0'))
            .collect();
        assert_eq!(helpers.len(), 2);
        assert!(c.id("dir").is_none() && c.id("img").is_none());
    }

    #[test]
    fn skipped_arc_leaves_no_helpers() {
        let xml = include_str!("../../../golden/ggb/transform/transform-arcpart-005.xml");
        // Use a line for the end point so the arc fails after expanding its
        // transformed conic into a helper.
        let broken = xml.replace(
            "a0=\"Shear[k, n, f]\" a1=\"P&apos;\" a2=\"Q&apos;\"",
            "a0=\"Shear[k, n, f]\" a1=\"P&apos;\" a2=\"n\"",
        );
        assert_ne!(xml, broken);
        let imported = import(broken.as_bytes()).unwrap();
        assert_eq!(imported.skipped.len(), 1, "{:?}", imported.skipped);
        assert_eq!(imported.skipped[0].label, "m");
        let c = script::load(&imported.script.join("\n")).unwrap();
        assert!(c
            .ids()
            .all(|id| !c.label(id).starts_with('\0') && c.label(id) != "img"));
    }

    #[test]
    fn saved_ray_uses_the_position_vector_of_a_point() {
        let imported = import(include_bytes!(
            "../../../golden/transformsfix/import-ray.xml"
        ))
        .unwrap();
        assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
        let mut c = script::load(&imported.script.join("\n")).unwrap();
        let ray = c.id("r").unwrap();
        assert_eq!(
            c.value(ray),
            Value::Ray {
                x: 1.0,
                y: 2.0,
                a: -4.0,
                b: 3.0,
                c: -2.0
            }
        );
        c.move_point(c.id("B").unwrap(), -1.0, 3.0).unwrap();
        assert_eq!(
            c.value(ray),
            Value::Ray {
                x: 1.0,
                y: 2.0,
                a: -3.0,
                b: -1.0,
                c: 5.0
            }
        );
    }
}
