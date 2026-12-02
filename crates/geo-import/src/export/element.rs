use super::{
    failure, flag, number, ExportError, Fill, FillImage, ObjectStyle, RasterEntry, RasterReadOrder,
    Rounding, SliderAnimation, SliderLayout, Writer,
};
use geo_kernel::algo::path::PathDef;
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement, RasterAsset};
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::{script, Def, Id, Kind, Value};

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
        self.xml
            .open("element", &[("type", class), ("label", label)])?;

        if c.image(id).is_some() {
            self.image(id)?;
        }
        // Every number exactly: the reader parses each field as a double.
        if let Some(stroke) = c.stroke(id).filter(|s| s.defined && !s.points.is_empty()) {
            let coords = geo_kernel::algo::stroke::saved_coords(stroke);
            self.xml.tag("strokeBezierCoords", &[("val", &coords)])?;
        }
        let style = c.drawing_style(id);
        // An object from a file writes the tags its file had. A tag the file
        // left out stays out, so the reader keeps the same default.
        let saved = self.presentation.object_styles.get(label).copied();
        if let Some((_, icon)) = saved
            .and_then(|style| style.widget_icon.as_ref())
            .filter(|(owner_kind, _)| *owner_kind == object_kind)
        {
            let name = self.raster_name(
                icon,
                label,
                RasterReadOrder::Style(label, self.xml.buffer.len()),
            )?;
            self.xml.tag("file", &[("name", &name)])?;
        }
        let shown = !self.presentation.hidden.contains(label);
        let label_shown = if style.label_edited {
            style.show_label
        } else {
            saved.and_then(|s| s.show_label).unwrap_or(style.show_label)
        };

        // A free number is a slider when it has a bound, or when its file
        // placed one for it.
        let numeric = c.slider_bound_sources(id);
        let literals = c.slider_literal_bounds(id);
        let slider_command = script::split_comment(line)
            .0
            .split_once([':', '='])
            .and_then(|(_, rhs)| script::split_call(rhs.trim_start_matches('=').trim()))
            .filter(|(command, args)| *command == "Slider" && args.len() >= 2);
        let mut bounds: [Option<String>; 2] = match c.def(id) {
            Def::Number(_) => match (
                self.presentation.slider_bounds.get(label).copied(),
                slider_command,
            ) {
                (Some(saved), _) => saved.map(|bound| bound.map(str::to_owned)),
                (None, Some((_, args))) => [0, 1].map(|i| match numeric[i].as_deref() {
                    Some("NaN") => Some("NaN".to_owned()),
                    _ => Some(args[i].to_owned()),
                }),
                (None, None) => numeric.clone(),
            },
            // a free angle with an interval is a slider too
            Def::Angle(_) => numeric.clone(),
            _ => [None, None],
        };
        for end in 0..2 {
            // An assignment widened a literal endpoint (`GeoNumeric.
            // extendMinMax`): the file keeps the live one.
            if let (Some(text), Some(live)) = (bounds[end].as_deref(), literals[end]) {
                if text != "NaN" && c.numeric_value(text) != Some(live) {
                    bounds[end].clone_from(&numeric[end]);
                }
            }
        }
        let bounds = bounds.each_ref().map(|bound| bound.as_deref());
        let bounded = bounds.iter().any(Option::is_some);
        // The reference shows a number by giving it an interval around its
        // current value, so the value, and the slider with its bounds, come
        // before `<show>`, as in the files of the reference application.
        let is_number = matches!(object_kind, Kind::Number | Kind::Angle);
        // Only a number or an angle takes the tag in the reference reader.
        let layout = saved
            .and_then(|style| style.slider.as_deref())
            .filter(|_| is_number);
        if is_number {
            self.angle(id, saved)?;
            self.value(id)?;
            if bounded || layout.is_some() {
                self.slider(id, bounds, layout)?;
            }
        }
        // The canvas draws nothing for a free number without bounds. Shown,
        // the reference would make it a slider and clamp its value.
        let free_number = shown && !bounded && matches!(c.def(id), Def::Number(_));
        let reader_decides = match saved {
            // The file had no tag and the reader gives the object the
            // visibility it has: it hides one that its element tag creates
            // (`ConsElementXMLHandler`) and keeps another one visible.
            Some(saved) => saved.untagged && (shown != bare || free_number) && !style.label_edited,
            None => free_number,
        };
        let views = self
            .presentation
            .views
            .get(label)
            .copied()
            .or_else(|| saved.and_then(|style| style.views))
            .filter(|&views| views != 0)
            .map(|views| views.to_string());
        if !reader_decides || views.is_some() {
            // a free number without bounds stays no slider
            let shown = shown && (!reader_decides || saved.is_some());
            let mut attrs = vec![("object", flag(shown)), ("label", flag(label_shown))];
            if let Some(views) = &views {
                attrs.push(("ev", views));
            }
            self.xml.tag("show", &attrs)?;
        }
        if let Some(condition) = self.presentation.conditions.get(label) {
            self.xml.tag("condition", &[("showObject", condition)])?;
        }
        self.color(id, saved)?;
        if let Some([r, g, b, a]) = saved.and_then(|style| style.background) {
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
        if saved.is_none_or(|saved| saved.layer.is_some()) || style.color.is_some() {
            self.xml.val("layer", &style.layer.to_string())?;
        }
        // a slider shows its name and value (`CmdSlider`), an angle slider too
        let default_mode = i32::from(matches!(object_kind, Kind::Number | Kind::Angle) && bounded);
        if let Some(mode) = saved.map_or(Some(default_mode), |style| style.label_mode) {
            self.xml.val("labelMode", &mode.to_string())?;
        }
        if let Some(mode) = saved.and_then(|style| style.tooltip_mode) {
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
                if let Some(end) = end {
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
        match saved {
            Some(saved) => {
                let line = if style.color.is_some() {
                    let mut line = saved.line.unwrap_or_default();
                    line.thickness = Some(i32::from(style.line_thickness));
                    Some(line)
                } else {
                    saved.line
                };
                if let Some(line) = line.filter(|_| class != "turtle") {
                    // A tag the reader left early is written as far as it got.
                    let mut attrs = vec![("type", line.kind.to_string())];
                    if let Some(thickness) = line.thickness {
                        attrs.push(("thickness", thickness.to_string()));
                    }
                    if let Some(hidden) = line.hidden_kind {
                        attrs.push(("typeHidden", hidden.to_string()));
                    }
                    if let Some(opacity) = line.opacity {
                        attrs.push(("opacity", opacity.to_string()));
                    }
                    if let Some(arrows) = line
                        .draw_arrow
                        .filter(|_| matches!(object_kind, Kind::Locus | Kind::PenStroke))
                    {
                        attrs.push(("drawArrow", flag(arrows).to_owned()));
                    }
                    let attrs: Vec<_> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
                    self.xml.tag("lineStyle", &attrs)?;
                }
            }
            None if !matches!(
                object_kind,
                Kind::Point
                    | Kind::Image
                    | Kind::Text
                    | Kind::Boolean
                    | Kind::Button
                    | Kind::InputBox
            ) =>
            {
                self.xml.tag(
                    "lineStyle",
                    &[
                        ("thickness", &style.line_thickness.to_string()),
                        ("type", "0"),
                        ("typeHidden", "1"),
                    ],
                )?;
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
            use geo_kernel::kernel::control::InputBoxStyle;
            let input = c.input_box_style(id);
            let [x, y] = input.position;
            self.xml.pixels("labelOffset", x, y)?;
            if input.length != InputBoxStyle::default().length {
                self.xml.val("length", &input.length.to_string())?;
            }
        } else if let Some((x, y)) = offset {
            self.xml.pixels("labelOffset", x, y)?;
        }
        if !is_number {
            self.angle(id, saved)?;
        }
        if object_kind == Kind::Angle {
            if let Some(size) = saved.and_then(|style| style.arc_size) {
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
        } else if let Some(form) = c.equation_form(id) {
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
        if let Some(fixed) = saved.and_then(|style| style.fixed) {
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
        if let Some(auxiliary) = saved.and_then(|style| style.auxiliary) {
            self.xml.val("auxiliary", flag(auxiliary))?;
        }
        let caption = c.control(id).map_or_else(
            || saved.map_or("", |style| style.caption.as_str()),
            |control| control.caption.as_str(),
        );
        if !caption.is_empty() {
            self.xml.val("caption", caption)?;
        }
        if object_kind == Kind::Boolean {
            // Keep the fixed setting of a canvas checkbox.
            let fixed = match saved {
                Some(saved) => saved.checkbox_fixed,
                None => c.checkbox_position(id).map(|_| c.checkbox_style(id).fixed),
            };
            if let Some(fixed) = fixed {
                self.xml.tag("checkbox", &[("fixed", flag(fixed))])?;
            }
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
            if let Some(size) = saved.and_then(|style| style.point_size) {
                self.xml.val("pointSize", &size.to_string())?;
            }
            if let Some(point_style) = saved.and_then(|style| style.point_style) {
                self.xml.val("pointStyle", &point_style.to_string())?;
            }
        }
        if matches!(object_kind, Kind::Text | Kind::InputBox | Kind::List) {
            match saved.and_then(|style| style.rounding) {
                Some(Rounding::Decimals(digits)) => {
                    self.xml.val("decimals", &digits.to_string())?;
                }
                Some(Rounding::SignificantFigures(digits)) => {
                    self.xml.val("significantfigures", &digits.to_string())?;
                }
                None => {}
            }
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
        if bounded {
            let [step, speed] = c.slider_animation_options(id);
            let style_step = c.slider_style(id).step.map(number);
            match animation {
                Some(animation) => self.animation(&SliderAnimation {
                    step: step.map(str::to_owned).or_else(|| animation.step.clone()),
                    speed: speed_object
                        .or_else(|| speed.map(str::to_owned))
                        .or_else(|| animation.speed.clone()),
                    playing: c.animation(id).map_or(animation.playing, |a| a.playing),
                    mode: animation.mode,
                })?,
                // The file of the slider had no such tag.
                None if saved.is_some() && step.is_none() && speed.is_none() => {}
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
                    if let Some(speed) = speed_object
                        .as_deref()
                        .or(speed)
                        .or((a.speed != 1.0).then_some(saved_speed.as_str()))
                    {
                        attrs.push(("speed", speed));
                    }
                    attrs.extend([("type", mode.as_str()), ("playing", flag(a.playing))]);
                    self.xml.tag("animation", &attrs)?;
                }
                None => self.xml.tag(
                    "animation",
                    &[
                        ("speed", speed_object.as_deref().or(speed).unwrap_or("1")),
                        ("type", "0"),
                        ("playing", "false"),
                        ("step", step.or(style_step.as_deref()).unwrap_or("0.1")),
                    ],
                )?,
            }
        } else if let Some(a) = c.animation(id).filter(|_| c.is_point_on_path(id)) {
            // A point on a path the construction animates: the tag the
            // reference writes for a point that moves along its path.
            let mode = a.mode.code().to_string();
            // the increment the point was given as typed, else as a
            // number, or the reference's "1" for a point that has none
            let step = match animation.and_then(|animation| animation.step.clone()) {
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
        } else if let Some(animation) = animation {
            self.animation(animation)?;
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
            self.xml.val("simplifyCoefficients", "true")?;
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
        for tag in properties.for_class(class).iter().filter(|tag| {
            (class != "angle" || !tag.is_angle_style())
                && (tag.name == "eigenvectors") == before_matrix
                // the coordinate style of the construction is written by `coordinate_style`
                && tag.name != "coordStyle"
                && (tag.name != "spreadsheetTrace" || self.presentation.traces.is_none())
        }) {
            self.property(id, tag)?;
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

    fn property(&mut self, id: Id, tag: &'a crate::properties::Tag) -> Result<(), ExportError> {
        if !tag.can_write(self.c, id, &mut self.expressions) {
            return Ok(());
        }
        self.xml.charge_items(1)?;
        let label = self.c.label(id);
        let image_name = tag
            .chart_image()
            .map(|asset| {
                self.raster_name(
                    asset,
                    label,
                    RasterReadOrder::Style(label, self.xml.buffer.len()),
                )
            })
            .transpose()?;
        let mut attributes = tag
            .attributes
            .iter()
            .map(|(key, value)| (*key, value.as_str()))
            .collect::<Vec<_>>();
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
        if matches!(object_kind, Kind::Angle | Kind::List) {
            if let Some(emphasize) = saved.and_then(|style| style.emphasize_right_angle) {
                self.xml.val("emphasizeRightAngle", flag(emphasize))?;
            }
        }
        Ok(())
    }

    /// `<objColor>` with the opacity, the dynamic channels and the fill pattern.
    fn color(&mut self, id: Id, saved: Option<&'a ObjectStyle>) -> Result<(), ExportError> {
        let c = self.c;
        let label = c.label(id);
        let rgb = c.drawing_style(id).color.or_else(|| match saved {
            Some(saved) => saved.color,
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
            (None, Some(saved)) => saved.alpha.map(|alpha| alpha.to_string()),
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
        // the kernel itself evaluates is written, in the kernel's syntax.
        // Inputs that are undefined right now do not drop them; an object
        // they name that is gone does.
        let dynamic = saved
            .and_then(|style| style.dynamic_color.as_deref())
            .and_then(|dynamic| self.expressions.dynamic_color(c, dynamic).ok());
        if let Some(dynamic) = dynamic {
            attrs.push(("dynamicr", dynamic.red));
            attrs.push(("dynamicg", dynamic.green));
            attrs.push(("dynamicb", dynamic.blue));
            if let Some(alpha) = dynamic.alpha {
                attrs.push(("dynamica", alpha));
            }
            attrs.push(("colorSpace", dynamic.space.to_string()));
        }
        if let Some(fill) = saved.and_then(|style| style.fill.as_deref()) {
            // `appendObjectColorXML`: an image is written by its name alone.
            let image = fill.image.as_ref();
            if let Some(image) = image.filter(|_| fill.pattern == Fill::IMAGE_PATTERN) {
                let name = match image {
                    FillImage::Raster(asset) => self.raster_name(
                        asset,
                        label,
                        RasterReadOrder::Style(label, self.xml.buffer.len()),
                    )?,
                    FillImage::Internal(name) => name.clone(),
                };
                attrs.push(("image", name));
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
    ) -> Result<(), ExportError> {
        let mut attrs: Vec<(&str, String)> = Vec::new();
        match layout {
            // A tag the reader left early is written as far as it got.
            Some(layout) => {
                attrs.push(("absoluteScreenLocation", flag(layout.absolute).into()));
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
                attrs.extend([
                    ("absoluteScreenLocation", flag(style.absolute).into()),
                    ("x", number(x)),
                    ("y", number(y)),
                    ("width", number(style.width)),
                    ("fixed", flag(style.fixed).into()),
                    ("showAlgebra", "true".into()),
                    ("horizontal", flag(style.horizontal).into()),
                ]);
            }
        }
        if bounds.iter().any(Option::is_some) {
            // The reader supplies default bounds for visible sliders
            // before reading this tag. An undefined endpoint clears it.
            attrs.extend([
                ("min", bounds[0].unwrap_or("0 / 0").into()),
                ("max", bounds[1].unwrap_or("0 / 0").into()),
            ]);
        }
        let attrs: Vec<_> = attrs.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.xml.tag("slider", &attrs)
    }

    /// `<animation>` of a saved object. The step and the speed are numeric
    /// expressions; one that is no arithmetic over the construction any more
    /// (an object it names is gone) is left out, one whose inputs are
    /// undefined right now is kept.
    fn animation(&mut self, animation: &SliderAnimation) -> Result<(), ExportError> {
        let c = self.c;
        let mut numeric = |source: &Option<String>| {
            source
                .as_deref()
                .and_then(|source| self.expressions.number(c, source).ok())
        };
        let step = numeric(&animation.step);
        let speed = numeric(&animation.speed);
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

    fn value(&mut self, id: Id) -> Result<(), ExportError> {
        let c = self.c;
        if let Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) = c.def(id) {
            if let Some(state) = c.path_state(id).filter(|_| c.kind(path) == Kind::Curve) {
                self.xml
                    .tag("curveParam", &[("t", &number(state.parameter()))])?;
            }
        }
        if let Some((second, third, u, v)) = c
            .path_state(id)
            .and_then(|state| state.polygon_region_parameters())
        {
            let [x, y, z] = match c.stored_value(id) {
                Value::Point { x, y } => [x, y, 1.0],
                Value::HomogeneousPoint { x, y, z } => [x, y, z],
                _ => [f64::NAN; 3],
            };
            return self.xml.tag(
                "coords",
                &[
                    ("x", &number(x)),
                    ("y", &number(y)),
                    ("z", &number(z)),
                    ("geokernelRegion", &format!("{second} {third} {u} {v}")),
                ],
            );
        }
        // the coordinates are all that is saved of a turtle
        if let Some([x, y]) = c.turtle(id).map(|turtle| turtle.coords()) {
            return self.xml.coords("coords", [x, y, 1.0]);
        }
        match c.stored_value(id) {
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
            Value::Undefined if c.kind(id).is_number() => {
                self.xml
                    .val("value", &number(c.infinite_number(id).unwrap_or(f64::NAN)))?;
            }
            _ => {}
        }

        if let Some(conic) = c.arc(id).map(|arc| arc.conic).or_else(|| c.conic(id)) {
            if let Some(properties) = self
                .presentation
                .object_styles
                .get(c.label(id))
                .and_then(|s| s.preserved.as_deref())
            {
                self.properties(id, properties, kind(c.kind(id)), true)?;
            }
            let values = conic.matrix.map(number);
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

    fn raster_name(
        &mut self,
        asset: &'a RasterAsset,
        label: &str,
        read_order: RasterReadOrder<'a>,
    ) -> Result<String, ExportError> {
        let bytes = asset.bytes();
        let extension = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            "jpg"
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            "gif"
        } else {
            return Err(failure(format!("unsupported raster data for `{label}`")));
        };
        let next = self.images.len() + 1;
        let entry = self
            .images
            .entry(asset.id())
            .or_insert_with(|| RasterEntry {
                name: format!("images/image{next}.{extension}"),
                asset,
                read_order,
            });
        entry.read_order = entry.read_order.min(read_order);
        Ok(entry.name.clone())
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
        let name = self.raster_name(&image.asset, c.label(id), read_order)?;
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
                            attrs.push(("exp", c.label(point)));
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
