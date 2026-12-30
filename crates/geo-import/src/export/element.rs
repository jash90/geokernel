use super::{
    failure, flag, number, syntax, ExportError, Fill, FillImage, ObjectStyle, RasterEntry,
    RasterReadOrder, Rounding, SliderAnimation, SliderLayout, Writer,
};
use geo_kernel::algo::path::PathDef;
use geo_kernel::algo::vector::{self, VectorDef};
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, RasterAsset};
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::spreadsheet::names_cell;
use geo_kernel::{script, Def, Id, Kind, Value};
use std::hash::{DefaultHasher, Hash, Hasher};

/// GeoNumeric writes the anonymous endpoint's label. The expression
/// reader inserts a multiplication sign before the degree unit, but
/// a literal angle has no multiplication sign in that label.
fn slider_label(source: &str) -> String {
    if let Some(number) = source.strip_suffix("*°").map(str::trim_end) {
        if geo_kernel::expr::plain_number(number).is_some_and(f64::is_finite) {
            return format!("{number}°");
        }
    }
    source.to_owned()
}

/// The XML writer in Desktop uses an ASCII prime for derivatives,
/// even if the input contained a typographic apostrophe. A function
/// with that exact label can then take precedence on the next read.
fn step_primes(source: &str) -> Option<String> {
    if !source.contains('’') {
        return None;
    }
    let mut out = String::with_capacity(source.len());
    let mut start = 0;
    for (i, ch) in script::unquoted(source) {
        if ch == '’' {
            out.push_str(&source[start..i]);
            out.push('\'');
            start = i + ch.len_utf8();
        }
    }
    out.push_str(&source[start..]);
    Some(out)
}

pub(super) fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Point => "point",
        Kind::Line => "line",
        Kind::Segment => "segment",
        Kind::Circle | Kind::Conic => "conic",
        Kind::Number => "numeric",
        Kind::Angle => "angle",
        Kind::Vector => "vector",
        Kind::Ray => "ray",
        Kind::Boolean => "boolean",
        Kind::Function => "function",
        Kind::FunctionNVar => "functionnvar",
        Kind::Text => "text",
        Kind::Polygon => "polygon",
        Kind::PolyLine => "polyline",
        Kind::List => "list",
        Kind::Arc | Kind::Sector => "conicpart",
        Kind::Locus => "locus",
        Kind::Curve => "curvecartesian",
        Kind::ImplicitCurve => "implicitpoly",
        Kind::Button => "button",
        Kind::InputBox => "textfield",
        Kind::Image => "image",
        Kind::PieChart => "piechart",
        Kind::PenStroke => "penstroke",
        _ => "",
    }
}

/// Kinds whose reference class keeps a trace flag.
fn traceable(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Point
            | Kind::Line
            | Kind::Segment
            | Kind::Ray
            | Kind::Vector
            | Kind::Circle
            | Kind::Conic
            | Kind::Arc
            | Kind::Sector
            | Kind::Function
            | Kind::Polygon
            | Kind::PolyLine
            | Kind::List
            | Kind::Locus
            | Kind::PenStroke
            | Kind::Curve
            | Kind::ImplicitCurve
    )
}

impl<'a> Writer<'a> {
    /// `bare`: no command or expression precedes the element, so its tag
    /// creates the object.
    pub(super) fn element(&mut self, id: Id, line: &str, bare: bool) -> Result<(), ExportError> {
        let c = self.c;
        let label = c.label(id);
        use geo_kernel::kernel::appearance::{
            default_control_background, default_fixed, default_hidden_line_type,
            default_label_mode, default_line_opacity, default_point_size,
        };

        let object_kind = c.kind(id);
        let class = if c.turtle(id).is_some() {
            "turtle"
        } else {
            kind(object_kind)
        };
        if class.is_empty() {
            return Err(failure(format!(
                "unsupported object `{label}` ({object_kind})"
            )));
        }
        let attributes = [("type", class), ("label", label)];
        if let Some(source) = super::frozen_copy_source(c, id, line) {
            self.xml.open(
                "element",
                &[attributes[0], attributes[1], ("geokernelFrozen", source)],
            )?;
        } else {
            self.xml.open("element", &attributes)?;
        }

        if c.image(id).is_some() {
            self.image(id)?;
        }
        if let Some(stroke) = c.stroke(id) {
            let coords = geo_kernel::algo::stroke::saved_coords(stroke);
            if coords.len() > geo_kernel::algo::stroke::MAX_SAVED_COORDS_BYTES {
                return Err(failure(format!(
                    "pen stroke `{label}` exceeds the saved XML limit"
                )));
            }
            self.xml.tag("strokeBezierCoords", &[("val", &coords)])?;
        }
        let style = c.drawing_style(id);
        // An object from a file writes the tags its file had. A tag the file
        // left out stays out, so the reader keeps the same default.
        let saved = self.presentation.object_styles.get(label).copied();
        if let Some((_, name)) = saved
            .and_then(|style| style.widget_icon_path.as_ref())
            .filter(|(owner_kind, name)| {
                *owner_kind == object_kind && crate::widget_icons::resource_name(name)
            })
        {
            self.xml.tag("file", &[("name", name)])?;
        } else if let Some((_, icon)) = saved
            .and_then(|style| style.widget_icon.as_ref())
            .filter(|(owner_kind, _)| *owner_kind == object_kind)
        {
            let name = self.raster_name(icon, RasterReadOrder::Style(label, self.xml.buffer.len()));
            self.xml.tag("file", &[("name", &name)])?;
        }
        let shown = !self.presentation.hidden.contains(label);
        // A free number or angle with a show flag and no interval yet
        // (`GeoNumeric.isDrawable`). The reader gives it one.
        let waits = c.appearance(id).off_drawing && c.def(id).free_scalar().is_some();
        let off_drawing = c.number_off_drawing(id) && !waits;
        // A copy takes over the drawable flag of a slider or a geometric
        // angle even though it has no independent interval.
        let drawable_copy = matches!(object_kind, Kind::Number | Kind::Angle)
            && c.copies_drawable_scalar(id, |source| {
                !self.presentation.hidden.contains(c.label(source))
            });
        // The reader hides the copy when its file has no tag.
        let untagged_copy = drawable_copy && saved.is_some_and(|style| style.untagged);
        let label_shown = if style.label_edited {
            style.show_label
        } else if untagged_copy {
            true
        } else {
            saved.and_then(|s| s.show_label).unwrap_or(style.show_label)
        };

        // A free number is a slider when it has a bound, or when its file
        // placed one for it.
        let numeric = c.slider_bound_sources(id);
        let literals = c.slider_literal_bounds(id);
        let frozen = c.frozen_slider_ends(id);
        let slider_command = script::split_comment(line)
            .0
            .split_once([':', '='])
            .and_then(|(_, rhs)| script::split_call(rhs.trim_start_matches('=').trim()))
            .filter(|(command, args)| *command == "Slider" && args.len() >= 2);
        let saved_bounds = self.presentation.slider_bounds.get(label).copied();
        let format_slider_expressions = saved.is_some() || slider_command.is_some();
        let explicit = saved_bounds.is_some() || slider_command.is_some();
        let mut bounds: [Option<String>; 2] = match c.def(id) {
            Def::Number(_) => match (saved_bounds, slider_command.as_ref()) {
                (Some(saved), _) => saved.map(|bound| bound.map(str::to_owned)),
                (None, Some(_)) if c.copied_slider_bounds(id) => numeric.clone(),
                (None, Some((_, args))) => [0, 1].map(|i| match numeric[i].as_deref() {
                    Some("NaN") => Some("NaN".to_owned()),
                    _ => Some(args[i].to_owned()),
                }),
                (None, None) => numeric.clone(),
            },
            // a free angle with an interval is a slider too
            Def::Angle(_) => numeric.clone(),
            def @ Def::AngleObject(_) if def.is_free() => numeric.clone(),
            _ => [None, None],
        };
        // An end which lost its input on a change of class keeps a
        // constant. The old name can come from the Slider command, or
        // from the saved bounds of a pasted slider. Writing it in either
        // case would bind the end to an unrelated object on reload.
        for i in 0..2 {
            if frozen[i] {
                bounds[i].clone_from(&numeric[i]);
            }
        }
        // A pasted slider can have two missing endpoint labels.
        // Its XML still has a visible slider, without min or max.
        let bounded = bounds.iter().any(Option::is_some)
            || (saved_bounds.is_some() && c.def(id).free_scalar().is_some());
        for end in 0..2 {
            // An assignment widened a literal endpoint (`GeoNumeric.
            // extendMinMax`): the file keeps the live one.
            if bounds[end]
                .as_deref()
                .is_some_and(|s| matches!(s, "Infinity" | "-Infinity" | "inf" | "-inf"))
                && c.slider_bound_values(id)[end]
                    .is_some_and(|v| v.is_infinite() && c.value(id) == Value::Number(v))
            {
                bounds[end] = None;
                continue;
            }
            if let (Some(text), Some(live)) = (bounds[end].as_deref(), literals[end]) {
                let same = c.numeric_value(text) == Some(live);
                // GeoNumeric writes inactive bounds supplied as objects.
                // An infinite bound set by extendMinMax is a plain double.
                if (!live.is_finite() && c.copied_slider_bounds(id))
                    || (live.is_infinite()
                        && (!(explicit && same)
                            || matches!(c.value(id), Value::Number(v) if v==live)))
                {
                    bounds[end] = None;
                } else if text != "NaN" && !same {
                    bounds[end].clone_from(&numeric[end]);
                }
            }
        }
        let bounds = bounds.each_ref().map(|bound| bound.as_deref());
        // The reference shows a number by giving it an interval around its
        // current value, so the value, and the slider with its bounds, come
        // before `<show>`, as in the files of the reference application.
        let is_number = matches!(object_kind, Kind::Number | Kind::Angle);
        // Only a number or an angle takes the tag in the reference reader.
        let fallback_angle_layout = SliderLayout {
            absolute: true,
            width: Some(180.0),
            flags: Some(super::SliderFlags {
                fixed: true,
                horizontal: true,
                show_algebra: false,
            }),
            ..SliderLayout::default()
        };
        let layout = saved
            .and_then(|style| style.slider.as_deref())
            .filter(|_| is_number)
            .or_else(|| {
                (object_kind == Kind::Angle && c.def(id).is_free() && !bounded)
                    .then_some(&fallback_angle_layout)
            });
        if is_number {
            self.angle(id, saved)?;
            self.value(id)?;
            // `GeoNumeric.getStyleXML` starts with it
            self.symbolic_mode(id)?;
            if bounded || layout.is_some() {
                self.slider(id, bounds, layout, format_slider_expressions)?;
            }
        }
        // An independent GeoNumeric without bounds still writes a hidden
        // show tag. An expression can suppress the layer and label mode,
        // but the same number after SetValue writes both again.
        let inherited = c.inherited_scalar_drawing(id).is_some();
        let free_number = !inherited && !bounded && matches!(c.def(id), Def::Number(_));
        // A free angle is drawable, so its `<show>` is written; shown, it
        // would have an interval (`setEuclidianVisible`), so one without
        // bounds is saved hidden.
        let free_angle = !inherited
            && !bounded
            && object_kind == Kind::Angle
            && c.def(id).free_scalar().is_some();
        let numeric_definition = is_number && self.defined_by_expression.contains(&id);
        let complex_number = !bounded
            && c.inherited_scalar_drawing(id) != Some(true)
            && matches!(c.def(id), Def::Number(_))
            && numeric_definition
            && !simple_numeric_definition(line, c.construction_source(id));
        let reader_decides = match saved {
            // The file had no tag and the reader gives the object the
            // visibility it has: it hides one that its element tag creates
            // (`ConsElementXMLHandler`) and keeps another one visible, but a
            // number, an angle or a list starts hidden whatever made it.
            Some(saved) => {
                let hidden_untagged =
                    bare || matches!(object_kind, Kind::Number | Kind::Angle | Kind::List);
                saved.untagged && (shown != hidden_untagged || free_number) && !style.label_edited
            }
            None => false,
        };
        let mut views = self
            .presentation
            .views
            .get(label)
            .copied()
            .or_else(|| saved.and_then(|style| style.views))
            .unwrap_or_default();
        if object_kind == Kind::Function
            && views & 12 == 0
            && (self.function_paths.contains(&id)
                || (views & 1 == 0
                    && self
                        .presentation
                        .condition_visibility
                        .get(label)
                        .copied()
                        .unwrap_or(shown)
                    && c.value(id).is_defined()
                    && geo_kernel::expr::function_plot_queries_path_bounds(c, id)))
        {
            // Kernel.getViewBoundsForGeo resolves unknown 3D membership
            // while a point or the parametric plotter queries the domain.
            views |= if views & 1 == 0 { 4 } else { 8 };
        }
        // made here, in no file yet: `GeoElement` saves what a file can leave
        // out, also when it is the usual
        let made = saved.is_none_or(|style| style.is_made());
        if made && views & 12 == 0 {
            use geo_kernel::LocusDef;
            views |= match (object_kind, c.def(id)) {
                (Kind::PenStroke, _) => 8,
                // their points and samples ask for the views at once
                // (`GeoElement.isVisibleInView3DNotSet`), a slope field does not
                (Kind::ImplicitCurve, _)
                | (_, Def::Locus(LocusDef::Path { .. } | LocusDef::Slider { .. })) => {
                    // they were in the first view then, unless they came
                    // from the second one
                    if views & 3 == 3 {
                        8
                    } else {
                        4
                    }
                }
                _ => 0,
            };
        }
        let views = (views != 0).then(|| views.to_string());
        if !off_drawing
            && !complex_number
            && (drawable_copy || views.is_some() || !c.is_undrawn_scalar_formula(id))
            && (!reader_decides || views.is_some() || drawable_copy)
        {
            // a free number without bounds stays no slider
            let shown = shown
                && c.typed_slider_source(id) != Some("NaN")
                && !(is_number
                    && bounded
                    && !c.value(id).is_defined()
                    && c.construction_source(id).is_none())
                && (waits || !free_angle && !free_number)
                && !untagged_copy
                && (!reader_decides || saved.is_some());
            let mut attrs = vec![("object", flag(shown)), ("label", flag(label_shown))];
            if let Some(views) = &views {
                attrs.push(("ev", views));
            }
            self.xml.tag("show", &attrs)?;
        }
        if let Some(condition) = self.presentation.conditions.get(label) {
            let xml = self.expressions.format_xml(c, condition);
            let condition = xml.as_deref().unwrap_or(condition);
            self.xml.tag("condition", &[("showObject", condition)])?;
        }
        self.color(id, saved)?;
        let background = match saved {
            Some(style) => style.background,
            None => default_control_background(object_kind),
        };
        if let Some([r, g, b, a]) = background {
            self.xml.tag(
                "bgColor",
                &[
                    ("r", &r.to_string()),
                    ("g", &g.to_string()),
                    ("b", &b.to_string()),
                    ("alpha", &a.to_string()),
                ],
            )?;
        }
        // `XMLBuilder.getXMLVisualTags`: the layer and the label mode only
        // of a drawable object, and not the layer of a number with a
        // definition, nor its label mode when it shows name and value
        let combo_box = saved
            .and_then(|s| s.preserved.as_deref())
            .is_some_and(|properties| {
                properties
                    .for_class(class)
                    .iter()
                    .any(|tag| tag.name == "comboBox")
            });
        // a dependent number is drawable once it was shown or made a slider
        // (`GeoNumeric.setDrawable`)
        // and one made here when it is drawn
        let shown_number = bounded
            || saved.map_or(
                c.is_drawn_number(id) || c.angle_geometry(id).is_some(),
                |s| !s.untagged,
            );
        let drawable =
            !off_drawing && (combo_box || free_number || is_drawable(c, id, shown_number));
        let saved_free_number = saved.is_some_and(|style| !style.untagged) && free_number;
        if drawable
            && !numeric_definition
            && (saved.is_none_or(|saved| saved.layer.is_some())
                || style.color.is_some()
                || saved_free_number)
        {
            self.xml.val("layer", &style.layer.to_string())?;
        }
        // a slider shows its name and value (`CmdSlider`), an angle slider too
        let default_mode = default_label_mode(c, id).max(i32::from(is_number && bounded));
        if let Some(mode) = saved
            .map_or(Some(default_mode), |style| {
                style
                    .label_mode
                    .or(saved_free_number.then_some(default_mode))
            })
            .filter(|&mode| drawable && (!numeric_definition || mode != 1))
        {
            self.xml.val("labelMode", &mode.to_string())?;
        }
        // `GeoNumeric.getStyleXML` and `GeoAngle.getStyleXML`: a number or an
        // angle that is not drawn has its look, but it is not saved. What its
        // file holds stays.
        let look = c.appearance(id);
        let undrawn = is_number
            && !bounded
            && layout.is_none()
            && !drawable_copy
            && match object_kind {
                Kind::Angle => !drawable,
                _ => !shown && !c.is_drawn_number(id),
            };
        let tooltip = saved.and_then(|style| style.tooltip_mode);
        if let Some(mode) = tooltip.filter(|_| !is_number || drawable || look.tooltip.is_none()) {
            self.xml.val("tooltipMode", &mode.to_string())?;
        }
        if let Some(trace) = saved
            .and_then(|style| style.trace)
            .filter(|_| traceable(object_kind))
        {
            self.xml.val("trace", flag(trace))?;
        }
        if let Some(decoration) = saved.and_then(|style| style.decoration) {
            self.xml
                .tag("decoration", &[("type", &decoration.to_string())])?;
        }
        if let Some(order) = saved.and_then(|style| style.ordering) {
            self.xml.val("ordering", &number(order))?;
        }
        // The caption text must still be a text of the construction.
        if let Some(caption) = saved
            .and_then(|style| style.dynamic_caption.as_deref())
            .filter(|caption| c.id(caption).is_some_and(|id| c.kind(id) == Kind::Text))
        {
            self.xml.val("dynamicCaption", caption)?;
        }
        if matches!(object_kind, Kind::Segment | Kind::PolyLine) {
            let ends = saved.map_or([None; 2], |style| style.ends);
            for (tag, end) in ["startStyle", "endStyle"].into_iter().zip(ends) {
                if let Some(end) = end.or(made.then_some(super::SegmentEnd::Default)) {
                    self.xml.val(tag, end.xml_name())?;
                }
            }
        }
        if object_kind == Kind::Vector {
            if let Some(head) = saved.and_then(|style| style.head_style) {
                self.xml.val("headStyle", &head.to_string())?;
            }
        }
        if is_number {
            if let Some(size) = saved.and_then(|style| style.knob_size) {
                self.xml.val("pointSize", &number(size))?;
            }
        }
        // GeoNumeric.getStyleXML writes lineStyle only for an
        // explicitly drawable number or one with interval endpoints.
        let plain_number = object_kind == Kind::Number
            && !bounded
            && !drawable_copy
            && (free_number
                || c.is_undrawn_scalar_formula(id)
                || c.inherited_scalar_drawing(id) == Some(false));
        let no_lines = matches!(
            object_kind,
            Kind::Point | Kind::Image | Kind::Text | Kind::Boolean | Kind::Button | Kind::InputBox
        );
        match saved {
            Some(saved) => {
                let line = if style.color.is_some() && !no_lines {
                    let mut line = saved.line.unwrap_or_default();
                    line.thickness = Some(style.line_thickness);
                    Some(line)
                } else {
                    saved.line.or_else(|| {
                        drawable_copy.then(|| super::LineStyle {
                            thickness: Some(if object_kind == Kind::Angle { 5 } else { 4 }),
                            opacity: Some(255),
                            ..Default::default()
                        })
                    })
                };
                let edited = style.color.is_some()
                    || look.line_type.is_some()
                    || look.line_opacity.is_some()
                    || look.edited_thickness;
                let of_default = look.template_color.is_some();
                let line = line.filter(|line| {
                    let look_only = edited && line.hidden_kind.is_none();
                    !off_drawing
                        && !(plain_number && made)
                        && class != "turtle"
                        && !(no_lines && edited)
                        && !(undrawn && (of_default || look_only))
                });
                if let Some(line) = line {
                    // A tag the reader left early is written as far as it got.
                    let mut attrs = vec![("type", line.kind.to_string())];
                    if let Some(thickness) = line.thickness {
                        attrs.push(("thickness", thickness.to_string()));
                    }
                    if let Some(hidden) = look.hidden_line_type.or(line.hidden_kind).or_else(|| {
                        line.thickness
                            .map(|_| if object_kind == Kind::Angle { 2 } else { 1 })
                    }) {
                        attrs.push(("typeHidden", hidden.to_string()));
                    }
                    if let Some(opacity) = line.opacity {
                        attrs.push(("opacity", opacity.to_string()));
                    }
                    if line.draw_arrow == Some(true)
                        && matches!(object_kind, Kind::Locus | Kind::PenStroke)
                    {
                        attrs.push(("drawArrow", "true".to_owned()));
                    }
                    let attrs: Vec<_> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                    self.xml.tag("lineStyle", &attrs)?;
                }
            }
            None if !no_lines && !off_drawing && !plain_number => {
                let thickness = style.line_thickness.to_string();
                let hidden = default_hidden_line_type(object_kind).to_string();
                let mut attrs = vec![
                    ("thickness", thickness.as_str()),
                    ("type", "0"),
                    ("typeHidden", hidden.as_str()),
                ];
                let opacity = default_line_opacity(c, id).map(|alpha| alpha.to_string());
                if let Some(alpha) = &opacity {
                    attrs.push(("opacity", alpha));
                }
                self.xml.tag("lineStyle", &attrs)?;
            }
            None => {}
        }
        let offset = self
            .presentation
            .label_offsets
            .get(label)
            .filter(|_| object_kind != Kind::Text)
            .copied()
            .or_else(|| {
                if object_kind == Kind::Boolean {
                    c.checkbox_style(id)
                        .position
                        .map(|[x, y]| (x, y))
                        .or_else(|| {
                            if saved.is_none() && shown {
                                c.checkbox_position(id).map(|(x, y)| (x as i32, y as i32))
                            } else {
                                None
                            }
                        })
                } else {
                    None
                }
            });
        if object_kind == Kind::InputBox {
            let [x, y] = c.input_box_style(id).position;
            // `XMLBuilder` writes none at 0, so an input box in the corner is
            // back at its first place when the file is opened
            if (x, y) != (0, 0) {
                self.xml.pixels("labelOffset", x, y)?;
            }
        } else if let Some((x, y)) =
            // `XMLBuilder` writes none at 0, and a check box without one gets
            // its place when the file is opened
            offset.filter(|place| object_kind != Kind::Boolean || *place != (0, 0))
        {
            self.xml.pixels("labelOffset", x, y)?;
        }
        if !is_number {
            self.angle(id, saved)?;
        }
        if object_kind == Kind::Angle && self.changed_sliders.get(&id) != Some(&Kind::Number) {
            let usual = geo_kernel::kernel::angle::DEFAULT_ARC_SIZE as i32;
            let size = saved.map_or_else(
                || (drawable || c.angle_geometry(id).is_some()).then_some(usual),
                |style| style.arc_size.or((made && bounded).then_some(usual)),
            );
            if let Some(size) = size.filter(|_| !undrawn || look.angle_radius.is_none()) {
                self.xml.val("arcSize", &size.to_string())?;
            }
        }
        if object_kind == Kind::ImplicitCurve {
            if let Some(coefficients) = c.implicit_coefficients(id) {
                let data = format!("{coefficients:?}");
                self.xml
                    .tag("coefficients", &[("rep", "array"), ("data", &data)])?;
            }
            let user = c.equation_form(id) == Some(&geo_kernel::kernel::EquationForm::User);
            self.xml.tag("userinput", &[("show", flag(user))])?;
        } else if let Some(form) =
            c.equation_form(id).or((object_kind == Kind::Segment)
                .then_some(&geo_kernel::kernel::EquationForm::Implicit))
        {
            // the form of a segment never changes; a line and an arc without
            // one are left without the tag, as its reader would keep a form
            // that no later object of another kind with the label could take
            let mut attrs = vec![("style", form.xml_style())];
            if let geo_kernel::kernel::EquationForm::Parametric(parameter) = form {
                attrs.push(("parameter", parameter));
            }
            self.xml.tag("eqnStyle", &attrs)?;
        }
        // `GeoSegment`, `GeoRay` and `GeoConicPart` save the flag right after
        // the equation style, whatever its value.
        if object_kind.is_limited_path() {
            self.xml.charge_items(1)?;
            self.xml.val(
                "outlyingIntersections",
                flag(c.allow_outlying_intersections(id)),
            )?;
        }
        let fixed = match saved {
            Some(style) => style.fixed,
            None => default_fixed(c, id).then_some(true),
        };
        if let Some(fixed) = fixed.filter(|&flag| flag || !c.is_drawn_number(id)) {
            self.xml.val("fixed", flag(fixed))?;
        }
        if let Some(fixed) = saved.and_then(|style| style.fixed_size) {
            self.xml.val("fixedSize", flag(fixed))?;
        }
        if let Some(allowed) = saved.and_then(|style| style.selection_allowed) {
            self.xml.val("selectionAllowed", flag(allowed))?;
        }
        if let Some(trimmed) = saved.and_then(|style| style.show_trimmed) {
            self.xml.val("showTrimmed", flag(trimmed))?;
        }
        let breakpoint = match &self.presentation.breakpoints {
            // Only a breakpoint is written down.
            Some(labels) => labels.contains(label).then_some(true),
            None => saved.and_then(|style| style.breakpoint),
        };
        if let Some(breakpoint) = breakpoint {
            self.xml.val("breakpoint", flag(breakpoint))?;
        }
        if let Some(visible) = saved.and_then(|style| style.algebra_label) {
            self.xml
                .tag("algebra", &[("labelVisible", flag(visible))])?;
        }
        let auxiliary = match saved {
            Some(style) => style.auxiliary,
            None => matches!(object_kind, Kind::Button | Kind::InputBox).then_some(true),
        };
        // auxiliary by default (`GeoLocusND.isAuxiliaryObjectByDefault`)
        let shown_in_algebra = made && matches!(object_kind, Kind::Locus | Kind::PenStroke);
        if let Some(auxiliary) = auxiliary.or(shown_in_algebra.then_some(false)) {
            self.xml.val("auxiliary", flag(auxiliary))?;
        }
        let caption = c.control(id).map_or_else(
            || saved.map_or("", |style| style.caption.as_str()),
            |control| control.caption.as_str(),
        );
        if !caption.is_empty() {
            self.xml.val("caption", caption)?;
        }
        // GeoBoolean.getStyleXML writes only a locked position. An
        // unlocked box keeps no tag and therefore reopens locked.
        if object_kind == Kind::Boolean && c.checkbox_style(id).fixed {
            self.xml.tag("checkbox", &[("fixed", "true")])?;
        }
        for script in c.object_scripts(label) {
            let tag = match script.language.as_str() {
                "ggbscript" => "ggbscript",
                "javascript" => "javascript",
                _ => return Err(failure(format!("unsupported script language on `{label}`"))),
            };
            let attr = match script.event.as_str() {
                "click" => "val",
                "update" => "onUpdate",
                "dragEnd" => "onDragEnd",
                "change" => "onChange",
                _ => return Err(failure(format!("unsupported script event on `{label}`"))),
            };
            self.xml.tag(tag, &[(attr, &script.text)])?;
        }
        if matches!(object_kind, Kind::Point | Kind::List) {
            if let Some(size) =
                saved.map_or_else(|| Some(default_point_size(c, id)), |style| style.point_size)
            {
                self.xml.val("pointSize", &size.to_string())?;
            }
            // `XMLBuilder.appendPointProperties`: a new object takes the
            // default style, a saved one only a style that is set; a list
            // always gets the default the reference writes for it.
            let point_style = saved
                .map_or(Some(0), |style| style.point_style)
                .or((object_kind == Kind::List).then_some(0));
            if let Some(point_style) = point_style.filter(|&point_style| point_style >= 0) {
                self.xml.val("pointStyle", &point_style.to_string())?;
            }
        }
        if matches!(object_kind, Kind::Text | Kind::List) {
            self.rounding(id, saved)?;
        }

        if !is_number {
            self.value(id)?;
        }
        let animation = self
            .presentation
            .slider_animation
            .get(label)
            .copied()
            .or(saved.and_then(|style| style.animation.as_deref()));
        // a speed that is a number object or an expression is saved as that
        let speed_object = c.animation_speed_source(id);
        let copied_angle = object_kind == Kind::Angle
            && c.is_free_scalar(id)
            && c.copied_slider_bounds(id)
            && c.construction_source(id).is_none();
        if c.omit_slider_animation(id)
            || (!bounded
                && c.is_free_scalar(id)
                && numeric_definition
                // the reader leaves the usual speed out (`handleAnimation`)
                && animation.is_none_or(|a| a.speed.as_deref().is_none_or(|speed| speed == "1"))
                && speed_object.is_none())
            || (is_number && !c.is_free_scalar(id) && c.has_slider_bounds(id))
        {
            // GeoNumeric.needsAnimationAttributes skips this definition.
        } else if bounded || copied_angle {
            let step = c.slider_step_source(id);
            let speed = c.slider_animation_options(id)[1];
            // A slider whose file had no such tag saves these texts as they are.
            for source in step.into_iter().chain(speed_object.as_deref().or(speed)) {
                self.refuse_lost(id, source);
            }
            // CmdSlider makes an undefined step automatic. An automatic
            // increment leaves out the attribute even on an angle.
            // Imported animation attributes are formatted by animation()
            // below. Applying the XML template twice would parse its
            // output and can change the grouping of a negative angle.
            let formatted = step
                .filter(|_| animation.is_none() || !format_slider_expressions)
                .map(|s| self.numeric_label(s));
            let step = formatted.as_deref().or(step);
            let format_speed = animation.is_none() || !format_slider_expressions;
            let source = speed_object.as_deref().or(speed);
            let formatted_speed = source
                .filter(|_| format_speed)
                .map(|s| self.numeric_label(s));
            let speed = formatted_speed.as_deref().or(source);
            let detached = c.appearance(id).detached_slider.as_deref();
            // The animation() path below validates the source itself.
            // Check the direct writer against the same numeric budget.
            let mut checked = |source: &&str| {
                if animation.is_some() {
                    return true;
                }
                self.refuse_lost(id, source);
                self.expressions.number(c, source).is_ok()
            };
            let step = detached
                .and_then(|d| d.step.as_deref())
                .filter(&mut checked)
                .or(step);
            let speed = detached
                .and_then(|d| d.speed.as_deref())
                .filter(checked)
                .or(speed);
            match animation {
                Some(animation) => self.animation(
                    id,
                    &SliderAnimation {
                        step: if c.automatic_option(id) {
                            None
                        } else {
                            step.map(str::to_owned).or_else(|| animation.step.clone())
                        },
                        speed: speed.map(str::to_owned).or_else(|| animation.speed.clone()),
                        playing: c.animation(id).map_or(animation.playing, |a| a.playing),
                        mode: animation.mode,
                    },
                    format_slider_expressions,
                )?,
                // The file of the slider had no such tag.
                None if saved.is_some()
                    && !copied_angle
                    && step.is_none()
                    && speed.is_none()
                    && !c.automatic_option(id) => {}
                // An animation the construction runs (`SlowPlot`).
                None if c.animation(id).is_some() => {
                    // As the reference writes it: an automatic increment has
                    // no step, the default speed is left out.
                    let a = c.animation(id).expect("checked above");
                    let saved_step = number(a.step);
                    let saved_speed = number(a.speed);
                    let mode = a.mode.code().to_string();
                    let mut attrs = Vec::new();
                    if let Some(step) = step.or((!a.auto_step).then_some(saved_step.as_str())) {
                        attrs.push(("step", step));
                    }
                    if let Some(speed) = speed
                        .filter(|&s| s != "1")
                        .or((a.speed != 1.0).then_some(saved_speed.as_str()))
                    {
                        attrs.push(("speed", speed));
                    }
                    attrs.extend([("type", mode.as_str()), ("playing", flag(a.playing))]);
                    self.xml.tag("animation", &attrs)?;
                }
                None => {
                    // the default speed is left out
                    let speed = speed.filter(|&s| s != "1");
                    let mut attrs = Vec::new();
                    if let Some(speed) = speed {
                        attrs.push(("speed", speed));
                    }
                    attrs.extend([("type", "0"), ("playing", "false")]);
                    let style_step = if step.is_none() {
                        c.fixed_slider_step(id).map(number)
                    } else {
                        None
                    };
                    if let Some(step) = step.or(style_step.as_deref()) {
                        attrs.push(("step", step));
                    }
                    self.xml.tag("animation", &attrs)?;
                }
            }
        } else if let Some(a) = c.animation(id).filter(|_| c.is_point_on_path(id)) {
            // A point on a path the construction animates: the tag the
            // reference writes for a point that moves along its path.
            let mode = a.mode.code().to_string();
            // the increment the point was given as typed, else as a
            // number, or the reference's "1" for a point that has none
            let step = animation.and_then(|animation| animation.step.clone());
            let step = match step.inspect(|step| self.refuse_lost(id, step)) {
                Some(step) => step,
                None if a.auto_step => "1".to_owned(),
                None => number(a.step),
            };
            let mut attrs = vec![("step", step.as_str())];
            let saved_speed = number(a.speed);
            if let Some(speed) = speed_object
                .as_deref()
                .or((a.speed != 1.0).then_some(saved_speed.as_str()))
            {
                attrs.push(("speed", speed));
            }
            attrs.extend([("type", mode.as_str()), ("playing", flag(a.playing))]);
            self.xml.tag("animation", &attrs)?;
        } else if object_kind == Kind::InputBox && !c.input_box_style(id).independent {
            // Only a box made by an algorithm omits these attributes,
            // including the result of a command with no arguments.
        } else if let Some(animation) = animation {
            self.animation(id, animation, true)?;
        } else if free_angle && !numeric_definition {
            let step = number(c.fixed_slider_step(id).unwrap_or_else(|| 1f64.to_radians()));
            self.xml.tag(
                "animation",
                &[("step", &step), ("type", "0"), ("playing", "false")],
            )?;
        } else if matches!(c.def(id), Def::Number(_)) || free_number {
            self.xml
                .tag("animation", &[("type", "0"), ("playing", "false")])?;
        } else {
            // `GeoElement.needsAnimationAttributes` ignores the fixed flag.
            let defaults = match c.def(id) {
                Def::FreePoint { .. } => Some(("0.1", "1")),
                Def::Path(
                    PathDef::On { .. }
                    | PathDef::InRegion { .. }
                    | PathDef::FixedEndpoint { .. }
                    | PathDef::RigidEndpoint { .. }
                    | PathDef::RigidCopyEndpoint { .. },
                ) => Some(("0.1", "1")),
                Def::Button | Def::Image(_) | Def::InputBox(None) => Some(("0.1", "0")),
                // `isIndependent`: typed without another object
                _ if made
                    && self.defined_by_expression.contains(&id)
                    && c.reads(id).is_empty()
                    && matches!(
                        object_kind,
                        Kind::Function
                            | Kind::FunctionNVar
                            | Kind::ImplicitCurve
                            | Kind::Line
                            | Kind::Circle
                            | Kind::Conic
                            | Kind::Vector
                            | Kind::List
                    ) =>
                {
                    Some(("0.1", "0"))
                }
                _ => None,
            };
            if let Some((step, mode)) = defaults {
                self.xml.tag(
                    "animation",
                    &[("step", step), ("type", mode), ("playing", "false")],
                )?;
            }
        }
        if c.text_presentation(id).is_some() {
            self.text_style(id)?;
        }
        if matches!(object_kind, Kind::Point | Kind::Vector) {
            self.coordinate_style(id)?;
        }
        let preserved = saved.and_then(|s| s.preserved.as_deref());
        if let Some(properties) = preserved {
            self.properties(id, properties, class, false)?;
        } else if object_kind == Kind::InputBox {
            self.input_box_style(id)?;
        }
        // `GeoList.getStyleXML` ends with it
        if object_kind == Kind::List {
            if !matches!(c.value(id), Value::List { len: 1.. }) {
                if let Some(name) = c.list_type(id).and_then(Kind::list_type_name) {
                    self.xml.tag("listType", &[("val", name)])?;
                }
            }
            self.symbolic_mode(id)?;
        }
        // `GeoFunction.getStyleXML` always writes the flag, and the reader
        // turns it off for a function without one
        let written = preserved.is_some_and(|properties| {
            properties
                .for_class(class)
                .iter()
                .any(|tag| tag.name == "simplifyCoefficients")
        });
        if object_kind == Kind::Function && !written {
            self.xml.val(
                "simplifyCoefficients",
                if c.simplifies_coefficients(id) {
                    "true"
                } else {
                    "false"
                },
            )?;
        }
        if object_kind == Kind::Function {
            let keys = c.nan_cas_keys(id);
            if !keys.is_empty() {
                self.xml.open("casMap", &[])?;
                for key in keys {
                    self.xml.tag("entry", &[("key", &key), ("val", "NaN")])?;
                }
                self.xml.close("casMap");
            }
        }
        let trace = self.presentation.traces.as_ref();
        if let Some(trace) = trace.and_then(|traces| traces.get(c.label(id))) {
            let attributes = trace.attributes();
            let attributes: Vec<_> = attributes.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.xml.tag("spreadsheetTrace", &attributes)?;
        }
        self.xml.buffer.push_str("</element>\n");
        Ok(())
    }

    fn properties(
        &mut self,
        id: Id,
        properties: &'a crate::properties::Properties,
        class: &str,
        before_matrix: bool,
    ) -> Result<(), ExportError> {
        let mut input_box = class == "textfield" && !before_matrix;
        for tag in properties.for_class(class).iter().filter(|tag| {
            (class != "angle" || !tag.is_angle_style())
                && (tag.name == "eigenvectors") == before_matrix
                // the coordinate style of the construction is written by `coordinate_style`
                && tag.name != "coordStyle"
                // The live first element supersedes its saved class.
                && (tag.name != "listType" || self.c.list_type(id).is_none())
                // and the symbolic mode of a number, a list or an input box by `symbolic_mode`
                && (tag.name != "symbolic"
                    || !matches!(class, "numeric" | "angle" | "list" | "textfield"))
                && (tag.name != "contentSerif" || class != "textfield")
                && (tag.name != "spreadsheetTrace" || self.presentation.traces.is_none())
        }) {
            if input_box && matches!(tag.name, "textAlign" | "tempUserInput") {
                self.input_box_style(id)?;
                input_box = false;
            }
            // `AlgoVector` keeps a start point without a name at the first
            // point, but for the time after an undo.
            if (class, tag.name) == ("vector", "startPoint")
                && tag.attr("exp").or_else(|| tag.attr("label")).is_none()
                && matches!(self.c.def(id), Def::Vector(VectorDef::Between(..)))
            {
                let given = self.c.vector_anchor(id);
                if let Some((x, y)) = given.unwrap_or_else(|| vector::start(self.c, id)) {
                    self.xml.coords("startPoint", [x, y, 1.0])?;
                    continue;
                }
            }
            self.property(id, tag)?;
        }
        if input_box {
            self.input_box_style(id)?;
        }
        Ok(())
    }

    fn rounding(&mut self, id: Id, saved: Option<&super::ObjectStyle>) -> Result<(), ExportError> {
        match saved.and_then(|style| style.rounding) {
            Some(Rounding::Decimals(digits)) => {
                self.xml.val("decimals", &digits.to_string())?;
            }
            // GeoList forwards figures to anonymous texts while loading,
            // but its XML writer always uses the decimals branch.
            Some(Rounding::SignificantFigures(_)) if self.c.kind(id) == Kind::List => {}
            Some(Rounding::SignificantFigures(digits)) => {
                self.xml.val("significantfigures", &digits.to_string())?;
            }
            None => {}
        }
        Ok(())
    }

    /// The tags `GeoInputBox.getStyleXML` writes between those of the button
    /// and the alignment: the font of the content only beside the mode.
    fn input_box_style(&mut self, id: Id) -> Result<(), ExportError> {
        let saved = self
            .presentation
            .object_styles
            .get(self.c.label(id))
            .copied();
        self.rounding(id, saved)?;
        if self.c.symbolic_mode(id) {
            self.symbolic_mode(id)?;
            let serif = crate::FileTags::new("textfield", saved, self.c.appearance(id))
                .attr("contentSerif", "val")
                != Some("false");
            self.xml.charge_items(1)?;
            self.xml.val("contentSerif", &serif.to_string())?;
        }
        let length = self.c.input_box_style(id).length;
        if length != geo_kernel::kernel::control::InputBoxStyle::default().length {
            self.xml.val("length", &length.to_string())?;
        }
        Ok(())
    }

    /// `<coordStyle>`: a point writes the style it prints in unless it is
    /// the Cartesian one, a vector always writes it (`GeoPoint` and
    /// `GeoVector`).
    fn coordinate_style(&mut self, id: Id) -> Result<(), ExportError> {
        use geo_kernel::algo::point::CoordMode;
        let style = self.c.coordinate_mode(id).unwrap_or(CoordMode::Cartesian);
        if self.c.kind(id) == Kind::Vector || style != CoordMode::Cartesian {
            self.xml.charge_items(1)?;
            self.xml.tag("coordStyle", &[("style", style.xml_name())])?;
        }
        Ok(())
    }

    /// `<symbolic>` of a number, a list or an input box in symbolic mode
    /// (`XMLBuilder.appendSymbolicMode`).
    fn symbolic_mode(&mut self, id: Id) -> Result<(), ExportError> {
        if self.c.symbolic_mode(id) {
            self.xml.charge_items(1)?;
            self.xml.val("symbolic", "true")?;
        }
        Ok(())
    }

    /// Refuses to lose a property of `id` whose text reads a lost root: the open document can get
    /// it back with the root, an opened file cannot. A lost root has no name left that would tell
    /// it from another object that is gone.
    fn refuse_lost(&mut self, id: Id, source: &str) {
        if self.lost_output
            && crate::convert::expression_line(source)
                .is_ok_and(|line| geo_kernel::expr::names_missing_object(self.c, &line))
        {
            self.refusal.get_or_insert(format!(
                "a property of `{}` names an object that is gone (`{source}`), \
                 which the export cannot save while a command has a lost root",
                self.c.label(id)
            ));
        }
    }

    fn property(&mut self, id: Id, tag: &'a crate::properties::Tag) -> Result<(), ExportError> {
        if !tag.can_write(self.c, id, &mut self.expressions) {
            if let Some(source) = tag.attr("val").or_else(|| tag.start_point_label()) {
                self.refuse_lost(id, source);
            }
            return Ok(());
        }
        if let Some(name) = tag.missing_chart_image() {
            // `ChartStyle.barXML` writes the name of a picture that is
            // missing as it read it. It stays a name without an entry: the
            // export reserved it before the first raster got a path, so
            // `raster_name_with_source` gave no picture this name, wherever
            // the picture stands in the construction. A name that was not
            // reserved could be the one of an entry and is left out.
            if !self.reserved_images.contains(&name.to_ascii_lowercase()) {
                return Ok(());
            }
            self.missing_images.insert(name);
        }
        self.xml.charge_items(1)?;
        let label = self.c.label(id);
        let image_name = tag.chart_image().map(|asset| {
            self.raster_name(asset, RasterReadOrder::Style(label, self.xml.buffer.len()))
        });
        let mut attributes = tag
            .attributes
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect::<Vec<_>>();
        let saved_step;
        if tag.name == "incrementY" {
            if let Some((_, value)) = attributes.iter_mut().find(|(key, _)| *key == "val") {
                saved_step = step_primes(value);
                if let Some(normalized) = &saved_step {
                    *value = normalized;
                }
            }
        }
        if let Some(name) = &image_name {
            attributes.push(("value", name));
        }
        if tag.children.is_empty() {
            self.xml.tag(tag.name, &attributes)?;
        } else {
            self.xml.open(tag.name, &attributes)?;
            for child in &tag.children {
                self.property(id, child)?;
            }
            self.xml.close(tag.name);
        }
        if self.xml.buffer.len() as u64 > crate::archive::MAX_XML_BYTES {
            return Err(failure("construction XML exceeds the import size limit"));
        }
        Ok(())
    }

    /// The interval of an angle and its right-angle marker.
    fn angle(&mut self, id: Id, saved: Option<&'a ObjectStyle>) -> Result<(), ExportError> {
        let object_kind = self.c.kind(id);
        if object_kind == Kind::List {
            // The interval is journaled with the other list properties.
            // Keep its position relative to selectedIndex and legacy flags.
            if saved.and_then(|s| s.emphasize_right_angle) == Some(false) {
                self.xml.val("emphasizeRightAngle", "false")?;
            }
            return Ok(());
        }
        if self.changed_sliders.get(&id) == Some(&Kind::Number) {
            // The reader has already evaluated the numeric expression.
            // ConsElementXMLHandler rejects angle tags on this object.
            return Ok(());
        }
        // Legacy flags and angleStyle are applied in the order they appear.
        // Write any subsequent live edit after those saved tags.
        let mut wrote_style = false;
        if let Some(properties) = saved
            .and_then(|s| s.preserved.as_deref())
            .filter(|_| object_kind == Kind::Angle)
        {
            for tag in properties
                .for_class("angle")
                .iter()
                .filter(|t| t.is_angle_style())
            {
                self.property(id, tag)?;
                wrote_style = true;
            }
        }
        if let Some(angle) = self.c.angle_style(id) {
            if !wrote_style || saved.and_then(|s| s.saved_angle_style) != Some(angle) {
                self.xml.charge_items(1)?;
                self.xml.val("angleStyle", &angle.xml_code().to_string())?;
            }
        }
        if object_kind == Kind::Angle {
            if let Some(emphasize) = saved.and_then(|style| style.emphasize_right_angle) {
                self.xml.val("emphasizeRightAngle", flag(emphasize))?;
            }
        }
        Ok(())
    }

    /// `<objColor>` with the opacity, the dynamic channels and the fill pattern.
    fn color(&mut self, id: Id, saved: Option<&'a ObjectStyle>) -> Result<(), ExportError> {
        let c = self.c;
        // A missing root can still recover in the live construction.
        // Check before omitting a number's unchosen foreground.
        let sources = saved.and_then(|style| style.dynamic_color.as_deref());
        for source in sources.into_iter().flat_map(|sources| sources.channels()) {
            self.refuse_lost(id, source);
        }
        // `XMLBuilder.appendObjectColorXML`: only a colour that is set
        if c.keeps_template_color(id) {
            return Ok(());
        }
        let label = c.label(id);
        let rgb = c.drawing_style(id).color.or_else(|| match saved {
            Some(saved) => saved
                .color
                .or_else(|| (c.kind(id) == Kind::Angle).then_some([0, 100, 0])),
            None if c.has_default_number_color(id) => self.presentation.colors.get(label).copied(),
            None => Some(
                self.presentation
                    .colors
                    .get(label)
                    .copied()
                    .unwrap_or([0; 3]),
            ),
        });
        // Without a colour the reference reader skips the whole tag.
        let Some([r, g, b]) = rgb else { return Ok(()) };
        let mut attrs = vec![
            ("r", r.to_string()),
            ("g", g.to_string()),
            ("b", b.to_string()),
        ];
        // The shortest decimal of the stored value: the opacity of an image
        // is a 32-bit float, which widened would read 0.30000001192092896
        // for a saved 0.3.
        let alpha = match (c.image(id), saved) {
            (Some(image), _) => Some(image.style.alpha.to_string()),
            (None, Some(saved)) => saved
                .alpha
                .or_else(|| {
                    // A first colour after opening an uncoloured number
                    // also writes its default opacity.
                    (saved.color.is_none() && matches!(c.kind(id), Kind::Angle | Kind::Number))
                        .then_some(f64::from(0.1_f32))
                })
                .map(|alpha| alpha.to_string()),
            (None, None) => Some(
                self.presentation
                    .opacity
                    .get(label)
                    .copied()
                    .unwrap_or(0.0)
                    .to_string(),
            ),
        };
        if let Some(alpha) = alpha {
            attrs.push(("alpha", alpha));
        }
        // Channels reach the reader's command processor, so only arithmetic
        // the kernel itself evaluates is written.
        // Inputs that are undefined right now do not drop them; an object
        // they name that is gone does.
        let dynamic = saved
            .and_then(|style| style.dynamic_color.as_deref())
            .and_then(|dynamic| self.expressions.dynamic_color(c, dynamic).ok());
        if let Some(dynamic) = dynamic {
            let channels = [
                Some(dynamic.red),
                Some(dynamic.green),
                Some(dynamic.blue),
                dynamic.alpha,
            ];
            for (name, source) in ["dynamicr", "dynamicg", "dynamicb", "dynamica"]
                .into_iter()
                .zip(channels)
            {
                if let Some(source) = source {
                    let value = if let Some([lo, hi]) =
                        geo_kernel::kernel::appearance::random_color_bounds(&source)
                    {
                        format!("Random[{lo}, {hi}]")
                    } else {
                        self.expressions.format_xml(c, &source).unwrap_or(source)
                    };
                    attrs.push((name, value));
                }
            }
            attrs.push(("colorSpace", dynamic.space.to_string()));
        }
        if let Some(fill) = saved.and_then(|style| style.fill.as_deref()) {
            // `appendObjectColorXML`: an image is written by its name alone.
            let image = fill.image.as_ref();
            if let Some(image) = image.filter(|_| fill.pattern == Fill::IMAGE_PATTERN) {
                let name = match image {
                    FillImage::Raster(asset) => self.raster_name_with_source(
                        asset,
                        RasterReadOrder::Style(label, self.xml.buffer.len()),
                        fill.image_name.as_deref(),
                    ),
                    FillImage::Internal(name) => name.clone(),
                };
                attrs.push(("image", name));
            } else if fill.pattern == Fill::IMAGE_PATTERN && fill.image_name.as_deref() == Some("")
            {
                attrs.push(("image", String::new()));
            } else {
                if fill.pattern != 0 || fill.hatch.is_some() {
                    attrs.push(("fillType", fill.pattern.to_string()));
                }
                if let Some([angle, distance]) = fill.hatch {
                    attrs.push(("hatchAngle", angle.to_string()));
                    attrs.push(("hatchDistance", distance.to_string()));
                }
            }
            if let Some(symbol) = &fill.symbol {
                attrs.push(("fillSymbol", symbol.clone()));
            }
            if let Some(inverse) = fill.inverse {
                attrs.push(("inverseFill", flag(inverse).to_owned()));
            }
        }
        let attrs: Vec<_> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.xml.tag("objColor", &attrs)
    }

    fn slider(
        &mut self,
        id: Id,
        bounds: [Option<&str>; 2],
        layout: Option<&SliderLayout>,
        imported: bool,
    ) -> Result<(), ExportError> {
        let mut attrs: Vec<(&str, String)> = Vec::new();
        match layout {
            // A tag the reader left early is written as far as it got.
            Some(layout) => {
                if layout.absolute {
                    attrs.push(("absoluteScreenLocation", "true".into()));
                }
                let placed = self.c.slider_style(id).position.map(|(x, y)| [x, y]);
                if let Some([x, y]) = placed.or(layout.position) {
                    attrs.extend([("x", number(x)), ("y", number(y))]);
                }
                if let Some(width) = layout.width {
                    attrs.push(("width", number(width)));
                }
                if let Some(flags) = layout.flags {
                    attrs.extend([
                        ("fixed", flag(flags.fixed).into()),
                        ("showAlgebra", flag(flags.show_algebra).into()),
                        ("horizontal", flag(flags.horizontal).into()),
                    ]);
                }
            }
            None => {
                let style = self.c.slider_style(id);
                let (x, y) = self.c.slider_position(id, style);
                if style.absolute {
                    attrs.push(("absoluteScreenLocation", "true".into()));
                }
                attrs.extend([
                    ("x", number(x)),
                    ("y", number(y)),
                    ("width", number(style.width)),
                    ("fixed", flag(style.fixed).into()),
                    ("showAlgebra", "true".into()),
                    ("horizontal", flag(style.horizontal).into()),
                ]);
            }
        }
        // only the endpoints the number has (`GeoNumeric.getXMLsliderTag`)
        let detached = self.c.appearance(id).detached_slider.as_deref();
        for (i, (key, bound)) in ["min", "max"].into_iter().zip(bounds).enumerate() {
            if let Some(xml) = detached
                .and_then(|d| d.bounds[i].as_deref())
                .filter(|_| bound.is_some())
            {
                self.refuse_lost(id, xml);
                if self.expressions.number(self.c, xml).is_ok() {
                    attrs.push((key, xml.to_owned()));
                    continue;
                }
            }
            if let Some(bound) = bound {
                let own = self.c.label(id);
                let label = if imported {
                    self.numeric_label(bound)
                } else {
                    slider_label(bound)
                };
                // `a12` was `a1 * 2` when the slider `a` was typed, and no
                // reading of today says so.
                let bound = if names_cell(&label, own) && !names_cell(bound, own) {
                    slider_label(bound)
                } else {
                    label
                };
                attrs.push((key, bound));
            }
        }
        let attrs: Vec<_> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.xml.tag("slider", &attrs)
    }

    /// `<animation>` of a saved object. The step and the speed are numeric
    /// expressions; one that is no arithmetic over the construction any more
    /// (an object it names is gone) is left out, one whose inputs are
    /// undefined right now is kept.
    fn animation(
        &mut self,
        id: Id,
        animation: &SliderAnimation,
        format_expressions: bool,
    ) -> Result<(), ExportError> {
        let c = self.c;
        for source in animation.step.iter().chain(&animation.speed) {
            self.refuse_lost(id, source);
        }
        let mut numeric = |source: &Option<String>| {
            source
                .as_deref()
                .and_then(|source| self.expressions.number(c, source).ok())
        };
        let step = numeric(&animation.step);
        // `GeoElement.getXMLAnimationTags` leaves out a speed of 1.
        let speed = numeric(&animation.speed).filter(|speed| speed != "1");
        // The labels of detached objects are already in XML form.
        // Re-parsing here would group a product inside a quotient a
        // second time, before the document has even been read.
        let detached = c.appearance(id).detached_slider.as_deref();
        let step = step.as_deref().map(|value| {
            if let Some(xml) = detached.and_then(|d| d.step.clone()) {
                xml
            } else if format_expressions {
                self.numeric_label(value)
            } else {
                slider_label(value)
            }
        });
        let speed = speed.map(|value| {
            if let Some(xml) = detached.and_then(|d| d.speed.clone()) {
                xml
            } else if format_expressions {
                self.numeric_label(&value)
            } else {
                value
            }
        });
        let mode = animation.mode.to_string();
        let mut attrs = vec![
            ("type", mode.as_str()),
            ("playing", flag(animation.playing)),
        ];
        if let Some(step) = &step {
            attrs.push(("step", step));
        }
        if let Some(speed) = &speed {
            attrs.push(("speed", speed));
        }
        self.xml.tag("animation", &attrs)
    }

    fn numeric_label(&mut self, source: &str) -> String {
        // Literal values keep their spelling. Anonymous computed numbers
        // use the XML template when GeoElement.getLabel writes the definition.
        let label = slider_label(source);
        if label != source || geo_kernel::expr::plain_number(source).is_some() {
            return label;
        }
        self.expressions.slider_xml(self.c, source).unwrap_or(label)
    }

    fn value(&mut self, id: Id) -> Result<(), ExportError> {
        let c = self.c;
        if let Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) = c.def(id) {
            if let Some(state) = c.path_state(id).filter(|_| c.kind(path) == Kind::Curve) {
                self.xml
                    .tag("curveParam", &[("t", &number(state.parameter()))])?;
            }
        }
        // the coordinates are all that is saved of a turtle
        if let Some([x, y]) = c.turtle(id).map(|turtle| turtle.coords()) {
            return self.xml.coords("coords", [x, y, 1.0]);
        }
        let saved = self
            .presentation
            .rebuilt_values
            .get(&id)
            .copied()
            .unwrap_or_else(|| super::RebuiltValue::read(c, id));
        match saved.value {
            Value::Point { x, y } | Value::NormalizedPointAtInfinity { x, y } => {
                self.xml.coords("coords", [x, y, 1.0])?;
            }
            Value::HomogeneousPoint { x, y, z } => self.xml.coords("coords", [x, y, z])?,
            Value::Vector { x, y } => self.xml.coords("coords", [x, y, 0.0])?,
            Value::Line { a, b, c }
            | Value::UndefinedLine { a, b, c }
            | Value::Ray { a, b, c, .. } => {
                self.xml.coords("coords", [a, b, c])?;
            }
            // An undefined labelled tangent resets its contact when read.
            // A missing XML element, in contrast, leaves the initial line.
            Value::Undefined
                if matches!(
                    c.def(id),
                    Def::Lines(geo_kernel::algo::lines::LineDef::CommonTangent(_))
                ) =>
            {
                self.xml.coords("coords", [f64::NAN; 3])?;
            }
            Value::Segment { x1, y1, x2, y2 } => {
                self.xml
                    .coords("coords", [y1 - y2, x2 - x1, x1 * y2 - y1 * x2])?;
            }
            Value::Number(n) => {
                let value = number(c.free_angle_raw(id).unwrap_or(n));
                // a slider that jumps to random values saves that with its value
                if c.is_random_slider(id) {
                    self.xml
                        .tag("value", &[("val", value.as_str()), ("random", "true")])?;
                } else {
                    self.xml.val("value", &value)?;
                }
            }
            Value::Bool(b) => self.xml.val("value", flag(b))?,
            Value::Undefined
                if matches!(
                    c.def(id),
                    Def::Polygon(geo_kernel::algo::polygon::PolygonDef::RegularVertex { .. })
                ) =>
            {
                self.xml.coords("coords", [f64::NAN; 3])?;
            }
            Value::Undefined if matches!(c.def(id),Def::Path(PathDef::On { path }) if c.conditional_graph(path)) => {
                if let Some(state) = c.path_state(id) {
                    let (x, y, z) = state.coords();
                    self.xml.coords("coords", [x, y, z])?;
                }
            }
            Value::Undefined if c.kind(id).is_number() => {
                self.xml
                    .val("value", &number(c.infinite_number(id).unwrap_or(f64::NAN)))?;
            }
            _ => {}
        }

        if let Some(mut matrix) = saved.matrix {
            // A straight part is made again by its command. The reader would
            // then turn the copy of one into a double line, but it leaves
            // the part alone when all is zero.
            if c.arc(id).is_some_and(|part| part.segment().is_some()) {
                matrix = [0.0; 6];
            }
            if let Some(properties) = self
                .presentation
                .object_styles
                .get(c.label(id))
                .and_then(|s| s.preserved.as_deref())
            {
                self.properties(id, properties, kind(c.kind(id)), true)?;
            }
            let values = matrix.map(number);
            self.xml.tag(
                "matrix",
                &[
                    ("A0", &values[0]),
                    ("A1", &values[1]),
                    ("A2", &values[2]),
                    ("A3", &values[3]),
                    ("A4", &values[4]),
                    ("A5", &values[5]),
                ],
            )?;
        }
        Ok(())
    }

    fn text_style(&mut self, id: Id) -> Result<(), ExportError> {
        let c = self.c;
        let text = c.text_presentation(id).expect("text checked by caller");
        if text.latex || c.text_latex_override(id) == Some(false) {
            self.xml.val("isLaTeX", flag(text.latex))?;
        }
        let style = u8::from(text.bold) | (u8::from(text.italic) << 1);
        if text.latex || text.serif || text.size != 1.0 || style != 0 {
            self.xml.tag(
                "font",
                &[
                    ("serif", flag(text.serif)),
                    ("sizeM", &text.size.to_string()),
                    ("style", &style.to_string()),
                ],
            )?;
        }
        if text.offset != [0, 0] {
            self.xml
                .pixels("labelOffset", text.offset[0], text.offset[1])?;
        }
        match text.position {
            TextPosition::Origin => Ok(()),
            TextPosition::World { x, y } => self.xml.coords("startPoint", [x, y, 1.0]),
            TextPosition::Point(point) | TextPosition::ScreenPoint(point) => self.xml.tag(
                "startPoint",
                &[
                    ("exp", c.label(point)),
                    (
                        "absolute",
                        flag(matches!(text.position, TextPosition::ScreenPoint(_))),
                    ),
                ],
            ),
            TextPosition::Screen { x, y } => {
                self.xml
                    .pixels("absoluteScreenLocation", x as i32, y as i32)
            }
            TextPosition::Undefined => self.xml.coords("startPoint", [f64::NAN; 3]),
        }
    }

    fn raster_name(&mut self, asset: &'a RasterAsset, read_order: RasterReadOrder<'a>) -> String {
        self.raster_name_with_source(asset, read_order, None)
    }

    fn raster_name_with_source(
        &mut self,
        asset: &'a RasterAsset,
        read_order: RasterReadOrder<'a>,
        source: Option<&str>,
    ) -> String {
        if let Some(entry) = self.images.get_mut(&asset.id()) {
            entry.read_order = entry.read_order.min(read_order);
            return entry.name.clone();
        }
        // `ChartStyle.barXML` saves the name of a missing bar picture, and a
        // reader must find no entry under it. Those names were reserved
        // before the first path was chosen, so a picture steps aside here,
        // in the same way wherever it stands in the construction.
        let reserved = &self.reserved_images;
        let is_reserved = |name: &str| reserved.contains(&name.to_ascii_lowercase());
        let extension = asset.extension();
        let source = source.filter(|name| {
            !name.starts_with("images/")
                && !name.eq_ignore_ascii_case(crate::archive::THUMBNAIL_FILE)
                && !name.chars().any(|ch| ch == ':' || ch.is_control())
                && name
                    .split(['/', '\\'])
                    .all(|part| !part.is_empty() && part != "." && part != "..")
                && name.rsplit_once('.').is_some_and(|(_, ext)| {
                    ext.eq_ignore_ascii_case(extension)
                        || extension == "jpg" && ext.eq_ignore_ascii_case("jpeg")
                })
                && !self.raster_names.contains(*name)
                // A picture never takes the name written for a missing one.
                && !is_reserved(name)
        });
        let name = if self.presentation.stable_raster_paths {
            let mut hasher = DefaultHasher::new();
            asset.bytes().hash(&mut hasher);
            let hash = hasher.finish();
            // The first free copy of the path, which depends on the bytes
            // and the reserved names alone. Each step meets another
            // reserved name, so all pictures together take no more steps
            // than there are such names.
            let mut name = format!("images/geokernel-{hash:016x}.{extension}");
            let mut copy = 0_usize;
            while is_reserved(&name) {
                copy += 1;
                name = format!("images/geokernel-{hash:016x}-{copy}.{extension}");
            }
            name
        } else if let Some(name) = source {
            name.to_owned()
        } else {
            // The number after the pictures so far, as before, past every
            // number that is reserved. The count of the passed ones only
            // grows, so the numbers tried only rise over the whole export.
            loop {
                let next = self.images.len() + 1 + self.skipped_raster_numbers;
                let name = format!("images/image{next}.{extension}");
                if !is_reserved(&name) && !self.raster_names.contains(&name) {
                    break name;
                }
                self.skipped_raster_numbers += 1;
            }
        };
        self.raster_names.insert(name.clone());
        self.images.insert(
            asset.id(),
            RasterEntry {
                name: name.clone(),
                asset,
                read_order,
            },
        );
        name
    }

    fn image(&mut self, id: Id) -> Result<(), ExportError> {
        let c = self.c;
        let image = c.image(id).expect("image checked by caller");
        let position = self.xml.buffer.len();
        let read_order = match image.placement {
            ImagePlacement::World { corners, .. }
                if corners.into_iter().flatten().any(
                    |corner| matches!(corner, ImageCorner::Point(point) if !self.seen.contains(&point)),
                ) =>
            {
                RasterReadOrder::DeferredImage(position)
            }
            _ => RasterReadOrder::Image(position),
        };
        let name = if image.name.is_empty() {
            String::new()
        } else {
            self.raster_name(&image.asset, read_order)
        };
        self.xml.tag("file", &[("name", &name)])?;
        self.xml.val("inBackground", flag(image.style.background))?;
        if !image.style.interpolate {
            self.xml.val("interpolate", "false")?;
        }
        match image.placement {
            ImagePlacement::Screen([x, y]) => {
                self.xml
                    .pixels("absoluteScreenLocation", x as i32, y as i32)?
            }
            ImagePlacement::World {
                corners,
                centered,
                screen_coords,
            } => {
                if centered {
                    self.xml.val("centered", "true")?;
                }
                for (slot, corner) in corners.into_iter().enumerate() {
                    let slot = if centered && slot == 0 { 3 } else { slot };
                    let mut attrs = Vec::new();
                    if screen_coords {
                        attrs.push(("absolute", "true"));
                    }
                    let index = slot.to_string();
                    attrs.push(("number", &index));
                    match corner {
                        Some(ImageCorner::Point(point)) => {
                            let label = c.label(point);
                            let source = if label.starts_with('\0') {
                                syntax(c.construction_source(point).ok_or_else(|| {
                                    failure("missing definition of an image corner")
                                })?)?
                            } else {
                                label
                            };
                            attrs.push(("exp", source));
                            self.xml.tag("startPoint", &attrs)?;
                        }
                        Some(ImageCorner::Coordinates([x, y])) => {
                            let x = number(x);
                            let y = number(y);
                            attrs.extend_from_slice(&[("x", &x), ("y", &y), ("z", "1")]);
                            self.xml.tag("startPoint", &attrs)?;
                        }
                        None => {}
                    }
                }
            }
        }
        if let Some([x, y, w, h]) = image.style.crop {
            self.xml.tag(
                "cropBox",
                &[
                    ("cropped", "true"),
                    ("x", &x.to_string()),
                    ("y", &y.to_string()),
                    ("width", &w.to_string()),
                    ("height", &h.to_string()),
                ],
            )?;
        }
        Ok(())
    }
}

fn simple_numeric_definition(line: &str, source: Option<&str>) -> bool {
    let Some((_, rhs)) = script::split_comment(line).0.split_once('=') else {
        return false;
    };
    let source = source.or_else(|| script::saved_definition(rhs.trim()));
    is_simple_number(source.unwrap_or(rhs.trim()))
}

/// Whether a number that is defined by `source` can be drawn:
/// `GeoElement.isSimple` excludes compound expressions and both
/// mathematical constants even when they were written as decimals.
pub fn is_simple_number(source: &str) -> bool {
    let mut token = source;
    while let Some(inner) = token.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
        token = inner.trim();
    }
    // A numeric can retain its class until reload after typing degrees.
    if let Some(degrees) = token.strip_suffix('°') {
        return geo_kernel::expr::plain_number(degrees.trim()).is_some_and(f64::is_finite);
    }
    geo_kernel::expr::plain_number(token).is_some_and(|v| {
        v.is_finite()
            && [std::f64::consts::PI, std::f64::consts::E]
                .into_iter()
                .all(|constant| (v - constant).abs() > geo_kernel::tol::STANDARD_PRECISION)
    })
}

/// `GeoElement.isDrawable` as far as the kernel knows it: a free number,
/// an angle of the `Angle` command and a number that was `shown` are
/// drawable (`GeoNumeric.isDrawable`, `GeoAngle.isDrawable`). A list
/// checks the drawability of each member (`GeoList.updateDrawableFlag`).
fn is_drawable(c: &geo_kernel::Construction, id: Id, shown: bool) -> bool {
    match c.kind(id) {
        Kind::Number | Kind::Angle => {
            shown || c.def(id).free_scalar().is_some() || matches!(c.def(id), Def::AngleObject(_))
        }
        Kind::List => c.elements(id).is_none_or(|list| list_drawable(c, list)),
        _ => true,
    }
}

fn list_drawable(c: &geo_kernel::Construction, list: geo_kernel::expr::List<'_>) -> bool {
    use geo_kernel::expr::Element;
    list.iter()
        .enumerate()
        .all(|(index, element)| match element {
            Element::Value(Kind::Number, _) => list
                .object(index)
                .is_some_and(|id| matches!(c.def(id), Def::Number(_)) && !c.has_slider_bounds(id)),
            Element::Value(kind, _) => !matches!(kind, Kind::Boolean | Kind::Button),
            Element::Text(_) => true,
            Element::List(inner) => list_drawable(c, inner),
        })
}
