//! Writes a .ggb archive from a live construction and its definition journal.
//!
//! Definitions preserve dependencies and output slots. Element tags record
//! the current coordinates and presentation, including edits made after the
//! definitions ran.

mod element;
mod layout;
mod live;
pub(crate) mod options;
mod protocol;
pub mod tools;

use crate::options::Section;
use crate::{archive, Settings};
use geo_kernel::algo::measure::MeasureDef;
use geo_kernel::algo::polygon::PolygonDef;
use geo_kernel::kernel::image::RasterAsset;
use geo_kernel::{script, Construction, Def, Id, Kind};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::io::{Cursor, Write};

/// The `type` of the `<element>` a saved object of `kind` has, which also
/// keys the tags it keeps without a live field; empty for a kind that is
/// not saved.
pub fn element_class(kind: Kind) -> &'static str {
    element::kind(kind)
}

/// One definition and the labelled outputs it created, in slot order.
pub struct Definition<'a> {
    pub line: &'a str,
    pub outputs: &'a [String],
}

/// Raster entries that fit beside the construction, the default styles and the
/// spreadsheet metadata.
pub const MAX_INSERTED_IMAGE_ASSETS: usize = archive::MAX_ZIP_ENTRIES - 3;

/// The primary graphics view in file coordinates (origin relative to the view).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub size: [u32; 2],
    pub origin: [f64; 2],
    pub scale: [f64; 2],
    pub axes: [bool; 2],
    pub grid: bool,
}

impl Default for View {
    fn default() -> Self {
        Self {
            size: [800, 600],
            origin: [215.0, 315.0],
            scale: [50.0; 2],
            axes: [true; 2],
            grid: false,
        }
    }
}

/// Presentation data kept outside the kernel by the document.
#[derive(Default)]
pub struct Presentation<'a> {
    pub view: View,
    pub settings: Settings,
    pub cas_rows: Vec<crate::SavedCasRow>,
    pub cas_visible: Option<bool>,
    /// The second graphics view.
    pub second_view: Option<View>,
    /// The perspective, in place of one made of the visible panels.
    pub layout: Option<crate::layout::Layout>,
    pub toolbars: crate::toolbar::Toolbars,
    pub spreadsheet_view: Option<crate::SpreadsheetView>,
    pub protocol: crate::protocol::ProtocolSettings,
    /// Options outside the construction that have no field of their own.
    pub options: crate::options::Options,
    pub defaults: crate::defaults::Defaults,
    /// Colours of the objects that have no saved style.
    pub colors: BTreeMap<&'a str, [u8; 3]>,
    /// Fill opacity the application draws those objects with, from 0 to 1.
    pub opacity: BTreeMap<&'a str, f64>,
    pub hidden: HashSet<&'a str>,
    /// View membership (`<show ev=>`), in place of the saved styles.
    pub views: BTreeMap<&'a str, i32>,
    /// The breakpoints; without them the saved styles say which they are.
    pub breakpoints: Option<HashSet<&'a str>>,
    pub conditions: BTreeMap<&'a str, &'a str>,
    pub label_offsets: BTreeMap<&'a str, (i32, i32)>,
    pub object_styles: BTreeMap<&'a str, &'a ObjectStyle>,
    pub slider_animation: BTreeMap<&'a str, &'a SliderAnimation>,
    pub slider_bounds: BTreeMap<&'a str, [Option<&'a str>; 2]>,
    /// The objects traced to the sheet, in place of their saved settings.
    pub traces: Option<BTreeMap<&'a str, &'a crate::SpreadsheetTrace>>,
}

/// Presentation of one object as its source file saved it. The editor does
/// not change it and export writes it back. `None` means that the file had no
/// such tag or attribute, so the reader keeps its own default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectStyle {
    pub caption: String,
    /// `<show label=>`.
    pub show_label: Option<bool>,
    /// The file had no `<show>` tag, so its reader decides the visibility.
    pub untagged: bool,
    /// View membership (`<show ev=>`): bit 0 leaves the first view, bit 1
    /// joins the second, 4 and 8 switch the 3D view on and off, 16 and 32
    /// the view of a plane.
    pub views: Option<i32>,
    /// `<layer val=>`. The reader gives an object without the tag the layer
    /// of the object before it, so its absence is kept.
    pub layer: Option<u8>,
    /// `<labelMode val=>`: name, name and value, value, caption, caption and value.
    pub label_mode: Option<i32>,
    /// `<tooltipMode val=>`.
    pub tooltip_mode: Option<i32>,
    /// `<objColor r= g= b=>`.
    pub color: Option<[u8; 3]>,
    /// Fill opacity from 0 to 1 (`<objColor alpha=>`).
    pub alpha: Option<f64>,
    pub fill: Option<Box<Fill>>,
    pub dynamic_color: Option<Box<DynamicColor>>,
    /// `<bgColor r= g= b= alpha=>`.
    pub background: Option<[u8; 4]>,
    /// `<lineStyle>`.
    pub line: Option<LineStyle>,
    /// `<pointSize val=>` of a point or a list.
    pub point_size: Option<i32>,
    /// `<pointStyle val=>`; -1 selects the document default.
    pub point_style: Option<i32>,
    /// `<fixed val=>`.
    pub fixed: Option<bool>,
    /// `<auxiliary val=>`.
    pub auxiliary: Option<bool>,
    /// `<selectionAllowed val=>`.
    pub selection_allowed: Option<bool>,
    /// `<trace val=>`.
    pub trace: Option<bool>,
    /// `<decoration type=>`: ticks and arcs of segments and angles.
    pub decoration: Option<i32>,
    /// `<ordering val=>`: the drawing order within a layer.
    pub ordering: Option<f64>,
    /// `<dynamicCaption val=>`: the label of the text shown as the caption.
    pub dynamic_caption: Option<String>,
    /// `<pointSize val=>` of a number: the size of the knob of its slider.
    pub knob_size: Option<f64>,
    /// `<fixedSize val=>`.
    pub fixed_size: Option<bool>,
    /// `<showTrimmed val=>`: only the parts of the intersecting lines near
    /// an intersection point are drawn.
    pub show_trimmed: Option<bool>,
    /// `<breakpoint val=>` of the construction protocol.
    pub breakpoint: Option<bool>,
    /// `<algebra labelVisible=>`.
    pub algebra_label: Option<bool>,
    /// `<startStyle val=>` and `<endStyle val=>` of a segment or a broken line.
    pub ends: [Option<SegmentEnd>; 2],
    /// `<headStyle val=>` of a vector: 0 plain, 1 arrow.
    pub head_style: Option<u8>,
    /// Rounding of one text (`<decimals>` or `<significantfigures>`).
    pub rounding: Option<Rounding>,
    /// `<arcSize val=>` of an angle, in pixels.
    pub arc_size: Option<i32>,
    /// `<emphasizeRightAngle val=>`.
    pub emphasize_right_angle: Option<bool>,
    /// `<checkbox fixed=>`.
    pub checkbox_fixed: Option<bool>,
    /// Placement of a slider (`<slider>` without its bounds).
    pub slider: Option<Box<SliderLayout>>,
    /// `<animation>` of an object that is not a slider.
    pub animation: Option<Box<SliderAnimation>>,
    /// The angle style after loading the saved tags.
    pub saved_angle_style: Option<geo_kernel::kernel::angle::AngleStyle>,
    /// A decoded icon referenced by the file's button or text field.
    pub widget_icon: Option<(Kind, std::sync::Arc<RasterAsset>)>,
    /// Additional file properties without live fields.
    pub preserved: Option<Box<crate::properties::Properties>>,
}

/// `<lineStyle type= thickness= typeHidden= opacity= drawArrow=>`.
///
/// The reference reader applies the attributes in this order and stops at
/// the first one it cannot read, so a later field is only set when every
/// earlier attribute was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineStyle {
    /// Dash pattern code: 0 full, 10 and 15 dashed, 20 dotted, 30 dash-dotted.
    pub kind: i32,
    /// Any value of 0 or more.
    pub thickness: Option<i32>,
    pub hidden_kind: Option<i32>,
    /// Stroke opacity from 0 to 255.
    pub opacity: Option<i32>,
    /// A locus drawn as arrows (a slope field).
    pub draw_arrow: Option<bool>,
}

/// The fill attributes of `<objColor>`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fill {
    /// Index of the pattern (`fillType`): 0 plain, 1 hatched, 2 cross-hatched,
    /// 3 chessboard, 4 dotted, 5 honeycomb, 6 brick, 7 weaving, 8 symbols,
    /// 9 image.
    pub pattern: u8,
    /// `hatchAngle` in degrees and `hatchDistance` in pixels.
    pub hatch: Option<[i32; 2]>,
    /// `fillSymbol`.
    pub symbol: Option<String>,
    /// `inverseFill`.
    pub inverse: Option<bool>,
    /// `image`.
    pub image: Option<FillImage>,
}

/// The picture of an image fill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillImage {
    Raster(std::sync::Arc<RasterAsset>),
    /// A vector picture of the application, by its path: the reference
    /// paints the plain fill for it (`HatchingHandler.setTexture`).
    Internal(String),
}

impl FillImage {
    /// The path the pictures of the application start with
    /// (`GeoElementGraphicsAdapterD`).
    pub const INTERNAL_ROOT: &'static str = "/org/geogebra";
}

impl Fill {
    /// The index of the image fill.
    pub const IMAGE_PATTERN: u8 = geo_kernel::kernel::appearance::FillStyle::IMAGE;
    /// The distance of a hatch whose distance the reader never set.
    pub const DEFAULT_DISTANCE: i32 = 10;
}

/// The decoration of one end of a segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentEnd {
    Default,
    Line,
    Arrow,
    CrowsFoot,
    ArrowOutline,
    ArrowFilled,
    CircleOutline,
    Circle,
    SquareOutline,
    Square,
    DiamondOutline,
    Diamond,
}

impl SegmentEnd {
    const NAMES: [(&'static str, SegmentEnd); 12] = [
        ("default", Self::Default),
        ("line", Self::Line),
        ("arrow", Self::Arrow),
        ("crows_foot", Self::CrowsFoot),
        ("arrow_outline", Self::ArrowOutline),
        ("arrow_filled", Self::ArrowFilled),
        ("circle_outline", Self::CircleOutline),
        ("circle", Self::Circle),
        ("square_outline", Self::SquareOutline),
        ("square", Self::Square),
        ("diamond_outline", Self::DiamondOutline),
        ("diamond", Self::Diamond),
    ];

    /// The saved name, in any letter case.
    pub fn from_xml(name: &str) -> Option<Self> {
        Self::NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|&(_, end)| end)
    }

    pub fn xml_name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|&&(_, end)| end == self)
            .map_or("default", |&(name, _)| name)
    }
}

/// Colour channels computed from numeric expressions (`dynamicr`, ...).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicColor {
    pub red: String,
    pub green: String,
    pub blue: String,
    pub alpha: Option<String>,
    /// `colorSpace`: 0 RGB, 1 HSB, 2 HSL.
    pub space: i32,
}

impl DynamicColor {
    pub fn channels(&self) -> impl Iterator<Item = &str> {
        [&self.red, &self.green, &self.blue]
            .into_iter()
            .chain(&self.alpha)
            .map(String::as_str)
    }
}

/// Rounding saved on one text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    Decimals(i32),
    SignificantFigures(i32),
}

/// Where and how a slider is drawn (`<slider>` without its bounds).
///
/// The reference reader applies the placement mode, the position, the width
/// and then the flags, and stops at the first attribute it cannot read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SliderLayout {
    pub absolute: bool,
    /// Pixels when `absolute`, otherwise world coordinates.
    pub position: Option<[f64; 2]>,
    /// `None` when the reader stopped at or before the width.
    pub width: Option<f64>,
    /// `fixed`, `showAlgebra` and `horizontal`, read after the width.
    pub flags: Option<SliderFlags>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SliderFlags {
    pub fixed: bool,
    pub show_algebra: bool,
    pub horizontal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SliderAnimation {
    pub step: Option<String>,
    pub speed: Option<String>,
    pub mode: u8,
    pub playing: bool,
}

#[derive(Debug)]
pub struct ExportError(String);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

impl ExportError {
    pub fn incomplete_import(skipped: usize, mismatched: usize) -> Self {
        failure(format!("Export refused: the source had {skipped} skipped objects and {mismatched} saved value mismatches."))
    }
}

fn failure(message: impl Into<String>) -> ExportError {
    ExportError(message.into())
}

/// Serializes the document before the caller opens the destination file.
pub fn ggb<'a>(
    construction: &Construction,
    definitions: impl IntoIterator<Item = Definition<'a>>,
    presentation: &Presentation<'_>,
) -> Result<Vec<u8>, ExportError> {
    // `AlgoElement.getCmdOutputXML` saves such an output as an empty slot.
    if construction
        .ids()
        .any(|id| construction.is_freed_output(id))
    {
        return Err(failure(
            "an interval intersection has an output whose label it freed, \
             which the export cannot save as an empty output slot",
        ));
    }
    let mut writer = Writer {
        c: construction,
        presentation,
        xml: Xml::default(),
        images: BTreeMap::new(),
        seen: HashSet::new(),
        expressions: crate::convert::StyleExpressions::default(),
    };
    writer.xml.buffer.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" app=\"classic\">\n",
    );
    writer.settings()?;
    writer
        .xml
        .buffer
        .push_str("<construction title=\"\" author=\"\" date=\"\">\n");
    for definition in definitions {
        let mut ids = definition
            .outputs
            .iter()
            .map(|label| {
                let id = construction
                    .id(label)
                    .ok_or_else(|| failure(format!("missing output `{label}`")))?;
                if !writer.seen.insert(id) {
                    return Err(failure(format!("duplicate output `{label}`")));
                }
                Ok(id)
            })
            .collect::<Result<Vec<_>, _>>()?;
        ids.retain(|&id| !construction.is_blank_cell(id));
        if let Some(&first) = ids.first() {
            let source = construction
                .file_definition(first)
                .unwrap_or(definition.line);
            if !writer.live_fixed_segment(&ids, source)? {
                let start = writer.xml.buffer.len();
                writer.definition(first, &ids, source)?;
                // Without a definition the element tag creates the object.
                let bare = writer.xml.buffer.len() == start;
                for id in ids {
                    writer.element(id, source, bare)?;
                }
            }
        }
        if writer.xml.buffer.len() as u64 > archive::MAX_XML_BYTES {
            return Err(failure("construction XML exceeds the import size limit"));
        }
    }
    if let Some(id) = construction.ids().find(|&id| {
        !construction.label(id).starts_with('\0')
            && !construction.is_blank_cell(id)
            && !writer.seen.contains(&id)
    }) {
        return Err(failure(format!(
            "missing definition for `{}`",
            construction.label(id)
        )));
    }
    for row in &presentation.cas_rows {
        writer.xml.cas_row(row)?;
        if writer.xml.buffer.len() as u64 > archive::MAX_XML_BYTES {
            return Err(failure("construction XML exceeds the import size limit"));
        }
    }
    writer.xml.buffer.push_str("</construction>\n</geogebra>\n");
    let spreadsheet = spreadsheet_metadata(construction, writer.xml.items)?;
    let defaults = options::defaults_xml(&presentation.defaults)?;
    let tools = tools::entries(construction.tools())?;
    if writer.xml.buffer.len() as u64 > archive::MAX_XML_BYTES
        || writer.images.len() + 2 + usize::from(spreadsheet.is_some()) + tools.len()
            > archive::MAX_ZIP_ENTRIES
    {
        return Err(failure("construction exceeds the import archive limits"));
    }

    let mut rasters: Vec<_> = writer.images.values().collect();
    rasters.sort_unstable_by_key(|entry| entry.read_order);
    RasterAsset::check_archive_budget(
        rasters
            .into_iter()
            .map(|entry| (entry.name.as_str(), entry.asset)),
    )
    .map_err(failure)?;

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut write = |name: &str, bytes: &[u8]| -> Result<(), ExportError> {
        zip.start_file(name, options)
            .map_err(|e| failure(e.to_string()))?;
        zip.write_all(bytes).map_err(|e| failure(e.to_string()))
    };
    for entry in writer.images.values() {
        write(&entry.name, entry.asset.bytes())?;
    }
    for (name, bytes) in &tools {
        if !writer.images.values().any(|entry| entry.name == *name) {
            write(name, bytes)?;
        }
    }
    if let Some(metadata) = spreadsheet {
        write(crate::spreadsheet::METADATA_FILE, metadata.as_bytes())?;
    }
    write(archive::XML_FILE, writer.xml.buffer.as_bytes())?;
    write(crate::defaults::FILE, defaults.as_bytes())?;
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|e| failure(e.to_string()))
}

fn spreadsheet_metadata(c: &Construction, items: usize) -> Result<Option<String>, ExportError> {
    let mut xml = Xml {
        items,
        ..Xml::default()
    };
    for (address, id) in c.spreadsheet_cells() {
        let Some(input) = c.spreadsheet_editor_input(id) else {
            continue;
        };
        if xml.buffer.is_empty() {
            xml.open("spreadsheetView", &[])?;
        }
        xml.tag("cell", &[("label", &address.label()), ("input", input)])?;
        if xml.buffer.len() as u64 + 19 > crate::spreadsheet::MAX_METADATA_BYTES {
            return Err(failure(
                "spreadsheet metadata exceeds the import size limit",
            ));
        }
    }
    if xml.buffer.is_empty() {
        return Ok(None);
    }
    xml.buffer.push_str(
        "</spreadsheetView>
",
    );
    Ok(Some(xml.buffer))
}

struct Writer<'a> {
    c: &'a Construction,
    presentation: &'a Presentation<'a>,
    xml: Xml,
    images: BTreeMap<u64, RasterEntry<'a>>,
    seen: HashSet<Id>,
    /// The budget of the style expressions written in this export.
    expressions: crate::convert::StyleExpressions,
}

struct RasterEntry<'a> {
    name: String,
    asset: &'a RasterAsset,
    read_order: RasterReadOrder<'a>,
}

/// The importer loads Image objects in construction order, retries images
/// with forward anchors, then loads chart textures and icons by object label.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RasterReadOrder<'a> {
    Image(usize),
    DeferredImage(usize),
    Style(&'a str, usize),
}

impl Writer<'_> {
    fn settings(&mut self) -> Result<(), ExportError> {
        let sheet = self.presentation.spreadsheet_view.as_ref();
        let sheet_visible = sheet.and_then(|sheet| sheet.visible);
        let font = self.presentation.settings.gui_font_size;
        let protocol = &self.presentation.protocol;
        let perspectives = self.presentation.cas_visible.is_some()
            || sheet_visible.is_some()
            || protocol.visible.is_some()
            || self.presentation.layout.is_some()
            || !self.presentation.toolbars.is_empty();
        let gui =
            font.is_some() || perspectives || protocol.in_gui() || self.has_options(Section::Gui);
        if gui {
            self.xml.buffer.push_str("<gui>\n");
        }
        self.kept_options(Section::Gui, &["font"])?;
        let toolbars = self.presentation.toolbars.clone();
        let layout = self.presentation.layout.clone();
        if let Some(mut layout) = layout {
            toolbars.stamp(&mut layout);
            layout::write(&mut self.xml, &layout)?;
        } else if perspectives {
            let cas_visible = self.presentation.cas_visible.unwrap_or(false);
            let sheet_visible = sheet_visible.unwrap_or(false);
            let protocol_visible = protocol.visible.unwrap_or(false);
            self.xml.buffer.push_str(
                "<perspectives><perspective id=\"tmp\"><panes>\n\
                 <pane location=\"\" divider=\"0.32\" orientation=\"1\"/>\n\
                 </panes><views>\n",
            );
            for (id, visible, location, size) in [
                ("1", true, "1", "600"),
                (
                    "2",
                    !cas_visible && !sheet_visible && !protocol_visible,
                    "3",
                    "300",
                ),
                ("8", cas_visible, "3", "300"),
                ("4", sheet_visible, "3", "300"),
                (crate::protocol::VIEW_ID, protocol_visible, "3", "300"),
            ] {
                let toolbar = id.parse().ok().and_then(|id| toolbars.panel(id));
                if toolbar.is_none()
                    && (id == "4" && sheet.is_none()
                        || id == crate::protocol::VIEW_ID && protocol.visible.is_none())
                {
                    continue;
                }
                let mut attributes = vec![("id", id)];
                attributes.extend(toolbar.map(|definition| ("toolbar", definition)));
                attributes.extend([
                    ("visible", if visible { "true" } else { "false" }),
                    ("inframe", "false"),
                    ("stylebar", "false"),
                    ("location", location),
                    ("size", size),
                    ("window", "0,0,640,480"),
                ]);
                self.xml.tag("view", &attributes)?;
            }
            let written = ["1", "2", "8", "4", crate::protocol::VIEW_ID];
            layout::hidden_panels(&mut self.xml, &toolbars, &written)?;
            self.xml.buffer.push_str("</views>\n");
            layout::program_bars(&mut self.xml, &toolbars)?;
            self.xml.buffer.push_str("</perspective></perspectives>\n");
        }
        if let Some(size) = font {
            self.xml.tag("font", &[("size", &size.to_string())])?;
        }
        protocol.write(&mut self.xml)?;
        if gui {
            self.xml.buffer.push_str("</gui>\n");
        }
        let View {
            size: [width, height],
            origin: [x, y],
            scale: [sx, sy],
            axes,
            grid,
        } = self.presentation.view;
        if width == 0
            || height == 0
            || ![x, y, sx, sy].iter().all(|n| n.is_finite())
            || sx <= 0.0
            || sy <= 0.0
        {
            return Err(failure("invalid graphics view"));
        }
        self.xml.buffer.push_str("<euclidianView>\n");
        self.xml.tag(
            "size",
            &[
                ("width", &width.to_string()),
                ("height", &height.to_string()),
            ],
        )?;
        self.xml.tag(
            "coordSystem",
            &[
                ("xZero", &x.to_string()),
                ("yZero", &y.to_string()),
                ("scale", &sx.to_string()),
                ("yscale", &sy.to_string()),
            ],
        )?;
        self.option(
            Section::View,
            "evSettings",
            None,
            &[
                ("axes", flag(axes[0] && axes[1])),
                ("grid", flag(grid)),
                ("gridIsBold", "false"),
                ("gridType", "3"),
                ("pointCapturing", "3"),
                ("rightAngleStyle", "1"),
            ],
            &["axes", "grid"],
        )?;
        self.kept_options(
            Section::View,
            &["size", "coordSystem", "evSettings", "axis"],
        )?;
        for (i, show) in axes.into_iter().enumerate() {
            self.option(
                Section::View,
                "axis",
                Some(i),
                &[
                    ("id", &i.to_string()),
                    ("show", flag(show)),
                    ("label", ""),
                    ("unitLabel", ""),
                    ("tickStyle", "1"),
                    ("showNumbers", "true"),
                ],
                &["id", "show"],
            )?;
        }
        let settings = &self.presentation.settings;
        self.xml.buffer.push_str("</euclidianView>\n");
        self.second_view()?;
        if self.has_options(Section::Algebra) {
            self.xml.open("algebraView", &[])?;
            self.kept_options(Section::Algebra, &[])?;
            self.xml.close("algebraView");
        }
        if let Some(sheet) = sheet {
            self.xml.open("spreadsheetView", &[])?;
            for entry in &sheet.settings {
                self.xml.charge_items(1)?;
                let attributes: Vec<_> = entry
                    .attributes
                    .iter()
                    .map(|(key, value)| (*key, value.as_str()))
                    .collect();
                self.xml.tag(entry.name, &attributes)?;
            }
            self.xml.buffer.push_str("</spreadsheetView>\n");
        }
        self.xml.buffer.push_str("<kernel>\n");
        self.xml.val("continuous", flag(settings.continuous))?;
        self.option(
            Section::Kernel,
            "usePathAndRegionParameters",
            None,
            &[("val", "true")],
            &[],
        )?;
        if let Some(figures) = settings.significant_figures {
            self.xml.val("significantfigures", &figures.to_string())?;
        } else {
            self.xml
                .val("decimals", &settings.decimals.unwrap_or(2).to_string())?;
        }
        self.xml.val(
            "angleUnit",
            settings.angle_unit.as_deref().unwrap_or("degree"),
        )?;
        self.kept_options(
            Section::Kernel,
            &[
                "continuous",
                "usePathAndRegionParameters",
                "decimals",
                "significantfigures",
                "angleUnit",
            ],
        )?;
        // an animation that runs starts again when the file is opened
        if self.c.is_animating() {
            self.xml.val("startAnimation", "true")?;
        }
        self.xml.buffer.push_str("</kernel>\n");
        // `App.getScriptingXML`
        let settings = &self.presentation.settings;
        self.xml.tag(
            "scripting",
            &[
                ("blocked", flag(settings.scripting_blocked)),
                ("disabled", flag(settings.scripting_disabled)),
            ],
        )?;
        Ok(())
    }

    fn definition(&mut self, id: Id, outputs: &[Id], line: &str) -> Result<(), ExportError> {
        let c = self.c;
        let def = c.def(id);
        let label = c.label(id);
        if c.relation_reports(id).is_some() {
            return Err(failure(format!(
                "relation report `{label}` has no saved object form"
            )));
        }
        // A stored inline expression can describe inputs without public
        // labels. The live command path is for definitions with named inputs.
        if c.construction_source(id).is_none() && self.live_definition(def, outputs)? {
            return Ok(());
        }
        // The element already stores these values. A spreadsheet edit can
        // clear the cell source while its journal still names a fill command.
        match def {
            Def::Angle(_) => return Ok(()),
            Def::AngleObject(_) if def.is_free() => return Ok(()),
            Def::Number(_) | Def::FreePoint { .. } if c.construction_source(id).is_none() => {
                return Ok(());
            }
            _ => {}
        }
        let line = script::split_comment(line).0;
        if line.starts_with("$implicitCoefficients(") {
            return Ok(());
        }
        let separator = line
            .find([':', '='])
            .ok_or_else(|| failure(format!("missing definition for `{label}`")))?;
        let (lhs, source) = (line[..separator].trim(), line[separator + 1..].trim());
        let source = c
            .construction_source(id)
            .or_else(|| script::saved_definition(source))
            .unwrap_or(source);
        // `gamma(a, b, x)` is the command `Gamma` (`CmdGamma`); the reference
        // reads no expression `gamma` of three arguments
        let gamma;
        let source = match script::split_call(source) {
            Some(("gamma", args)) if args.len() >= 3 => {
                gamma = format!("Gamma({})", args.join(", "));
                gamma.as_str()
            }
            _ => source,
        };
        // `$clip(Union(p, q), 1, 8, 8)` is a saved clip; the sizes below
        // come from its outputs.
        let call = match script::saved_clip(source) {
            Some((inner, _)) => script::split_call(inner),
            None => script::split_call(source),
        };

        match def {
            Def::Image(_) | Def::Boolean(_) | Def::Button => return Ok(()),
            // `AlgoLocusStroke` saves an empty command; the element holds the
            // points
            Def::PenStroke => return self.expression(id, "PenStroke[]"),
            Def::Turtle => return self.command("Turtle", &[], outputs),
            Def::InputBox(link) => {
                let args = link.map(|id| c.label(id)).into_iter().collect::<Vec<_>>();
                return self.command("Textfield", &args, outputs);
            }
            _ => {}
        }

        if c.is_independent_text(id) {
            return self.expression(id, &text_expression(c.text(id).unwrap_or_default()));
        }
        if let Some((form @ ("$pointOnPath" | "$pointInRegion"), args)) = &call {
            let command = if *form == "$pointOnPath" {
                "Point"
            } else {
                "PointIn"
            };
            return self.command(command, &args[..1], outputs);
        }
        if let Some((
            name @ ("Normal" | "Exponential" | "Cauchy" | "Logistic" | "LogNormal" | "Weibull"
            | "Gamma" | "ChiSquared" | "Erlang" | "TDistribution" | "FDistribution"),
            inputs,
        )) = &call
        {
            let sample_slot = if matches!(*name, "Exponential" | "ChiSquared" | "TDistribution") {
                1
            } else {
                2
            };
            if c.kind(id) == Kind::Function
                && inputs
                    .get(sample_slot)
                    .is_some_and(|input| is_distribution_variable(input))
            {
                // The file reader needs an explicit cumulative flag.
                let mut args = inputs.clone();
                args[sample_slot] = "x";
                if args.len() == sample_slot + 1 {
                    args.push("true");
                }
                return self.command(name, &args, outputs);
            }
        }
        if matches!(c.kind(id), Kind::Function | Kind::FunctionNVar) && lhs.ends_with(')') {
            return self.expression(id, &format!("{lhs} = {}", syntax(source)?));
        }
        // A data function is an expression in the reference, with the cells
        // its lists have now.
        if let Some(("DataFunction", inputs)) = &call {
            let points = c
                .data_function_points(id)
                .or_else(|| c.inputs(id).find_map(|input| c.data_function_points(input)));
            let [keys, values] = points
                .ok_or_else(|| failure(format!("data function `{label}` has no lists")))?
                .map(|cells| cells.into_iter().map(cell).collect::<Vec<_>>().join(", "));
            let argument = syntax(inputs.get(2).copied().unwrap_or("x"))?;
            let source = format!("{label}(x) = DataFunction[{{{keys}}}, {{{values}}},{argument}]");
            return self.expression(id, &source);
        }
        if let Some((name, inputs)) = call {
            let name = if name == "$regularPolygon" {
                "Polygon"
            } else {
                name
            };
            if let Some(tool) = geo_kernel::kernel::tools::find(c.tools(), name) {
                let slots = c.tool_outputs(id).unwrap_or(outputs);
                let command = tool.command.as_str();
                return self.tool_command(command, &inputs, slots);
            }
            if name == "$point" || name == "$vector" {
                return self.expression(id, syntax(&format!("({})", inputs.join(", ")))?);
            }
            if name == "Intersect"
                && inputs.len() == 2
                && c.inputs(id).any(|id| c.kind(id) == Kind::Curve)
                && lhs
                    .strip_prefix('{')
                    .and_then(|labels| labels.strip_suffix('}'))
                    .is_some_and(|labels| labels.split(',').any(|label| label.trim().is_empty()))
            {
                return Err(failure(format!(
                    "curve intersection `{label}` has an unlabelled output slot"
                )));
            }
            if name.chars().next().is_some_and(char::is_uppercase)
                && name.chars().all(char::is_alphanumeric)
                && c.id(name).is_none()
            {
                let name = match name {
                    "PerpendicularLine" => "OrthogonalLine",
                    "PerpendicularBisector" => "LineBisector",
                    "AngleBisector" => "AngularBisector",
                    "CircularArc" => "CircleArc",
                    "CircularSector" => "CircleSector",
                    "CircumcircularArc" => "CircumcircleArc",
                    "CircumcircularSector" => "CircumcircleSector",
                    "Reflect" => "Mirror",
                    "Curve" => "CurveCartesian",
                    other => other,
                };
                let joined;
                let mut inputs = inputs
                    .iter()
                    .copied()
                    .filter(|arg| !arg.is_empty())
                    .collect::<Vec<_>>();
                // `CmdJoin` reads several lists as the list of them, and the
                // reference saves that one list (`Join({L, {4}})`)
                if name == "Join" && inputs.len() > 1 {
                    let lists = inputs
                        .iter()
                        .map(|input| syntax(input))
                        .collect::<Result<Vec<_>, _>>()?;
                    joined = format!("{{{}}}", lists.join(", "));
                    inputs = vec![joined.as_str()];
                }
                if name == "Distance" && matches!(def, Def::Measure(MeasureDef::DistanceLines(..)))
                {
                    inputs.reverse();
                }
                if name == "Polygon"
                    && inputs.len() == 3
                    && outputs.get(1).is_some_and(|&id| c.kind(id) == Kind::Point)
                {
                    // The kernel allocates the generated points before the
                    // edges that use them. The saved output slots put edges first.
                    let ordered = std::iter::once(id)
                        .chain(
                            outputs[1..]
                                .iter()
                                .copied()
                                .filter(|&id| c.kind(id) == Kind::Segment),
                        )
                        .chain(
                            outputs[1..]
                                .iter()
                                .copied()
                                .filter(|&id| c.kind(id) != Kind::Segment),
                        )
                        .collect::<Vec<_>>();
                    return self.command(name, &inputs, &ordered);
                }
                return self.command_with_sizes(
                    name,
                    &inputs,
                    outputs,
                    region_clip_sizes(c, &def, outputs),
                );
            }
        }
        if outputs.len() != 1 {
            return Err(failure(format!(
                "no command for multi-output object `{label}`"
            )));
        }
        self.expression(id, syntax(source)?)
    }

    fn expression(&mut self, id: Id, source: &str) -> Result<(), ExportError> {
        let normalized;
        let source = if matches!(self.c.kind(id), Kind::Function | Kind::FunctionNVar) {
            normalized = distribution_function_defaults(source);
            normalized.as_ref()
        } else {
            source
        };
        self.xml.tag(
            "expression",
            &[
                ("label", self.c.label(id)),
                ("exp", source),
                (
                    "type",
                    match self.c.kind(id) {
                        Kind::FunctionNVar => "function",
                        kind => element::kind(kind),
                    },
                ),
            ],
        )
    }

    fn command(&mut self, name: &str, inputs: &[&str], outputs: &[Id]) -> Result<(), ExportError> {
        self.command_with_sizes(name, inputs, outputs, None)
    }

    /// The call of a custom tool; an output without a label is an empty slot.
    fn tool_command(
        &mut self,
        name: &str,
        inputs: &[&str],
        outputs: &[Id],
    ) -> Result<(), ExportError> {
        self.xml.open("command", &[("name", name)])?;
        let inputs: Vec<_> = inputs
            .iter()
            .filter(|input| !input.is_empty())
            .map(|input| syntax(input).map(distribution_function_defaults))
            .collect::<Result<_, _>>()?;
        self.xml.numbered("input", inputs)?;
        let label = |&id: &Id| Some(self.c.label(id)).filter(|label| !label.starts_with('\0'));
        let slots: Vec<&str> = outputs.iter().map(|id| label(id).unwrap_or("")).collect();
        self.xml.numbered("output", slots)?;
        self.xml.buffer.push_str("</command>\n");
        Ok(())
    }

    /// A command with its outputs; a clip of two polygons also saves the
    /// sizes of its three output handlers (`sizes`).
    fn command_with_sizes(
        &mut self,
        name: &str,
        inputs: &[&str],
        outputs: &[Id],
        sizes: Option<[usize; 3]>,
    ) -> Result<(), ExportError> {
        self.xml.open("command", &[("name", name)])?;
        self.xml.numbered(
            "input",
            inputs
                .iter()
                .map(|input| syntax(input).map(distribution_function_defaults))
                .collect::<Result<Vec<_>, _>>()?,
        )?;
        if let Some([polygons, points, edges]) = sizes {
            // `AlgoPolygonOperation.getCmdOutputXML` writes the sizes of its
            // three output kinds before the outputs: the reference reader
            // runs the command when it reads them and needs the sizes first.
            self.xml.tag(
                "outputSizes",
                &[("val", &format!("{polygons},{points},{edges}"))],
            )?;
        }
        let mut slots: Vec<&str> = outputs.iter().map(|&id| self.c.label(id)).collect();
        let empty = [""];
        // The edge of an empty clip has no label; it is saved as an empty slot.
        if let Some(sizes) = sizes {
            let total: usize = sizes.iter().sum();
            slots.extend(empty.iter().cycle().take(total.saturating_sub(slots.len())));
        }
        self.xml.numbered("output", slots)?;
        self.xml.buffer.push_str("</command>\n");
        Ok(())
    }
}

/// A cell of a saved list of numbers.
fn cell(value: f64) -> String {
    match value {
        value if value.is_nan() => "?".into(),
        value if value.is_infinite() && value > 0.0 => "∞".into(),
        value if value.is_infinite() => "-∞".into(),
        value => value.to_string(),
    }
}

/// The sizes `AlgoPolygonOperation.getCmdOutputXML` saves for a clip of two
/// polygons: its polygons, its points and its edges, each counted over all
/// outputs. The one edge of an empty result has no label and no object, so
/// it makes the empty output slot. `None` for any other command.
fn region_clip_sizes(c: &Construction, def: &Def, outputs: &[Id]) -> Option<[usize; 3]> {
    if !matches!(def, Def::Polygon(PolygonDef::Clip(_)))
        || !outputs.iter().any(|&id| c.kind(id) == Kind::Polygon)
    {
        return None;
    }
    let mut sizes = [0; 3];
    for &id in outputs {
        match c.kind(id) {
            Kind::Polygon => sizes[0] += 1,
            Kind::Point => sizes[1] += 1,
            Kind::Segment => sizes[2] += 1,
            _ => {}
        }
    }
    sizes[2] = sizes[2].max(1);
    Some(sizes)
}

/// GeoGebra's archive reader needs an explicit cumulative flag even when the
/// defaulted distribution function is nested in a larger expression.
fn distribution_function_defaults(source: &str) -> std::borrow::Cow<'_, str> {
    if ![
        "Normal",
        "Exponential",
        "Cauchy",
        "Logistic",
        "Weibull",
        "Gamma",
        "ChiSquared",
        "Erlang",
        "TDistribution",
        "FDistribution",
    ]
    .iter()
    .any(|command| source.contains(command))
    {
        return source.into();
    }
    struct Group {
        sample_slot: Option<usize>,
        commas: usize,
        sample: usize,
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut replacements = Vec::new();
    for (index, ch) in script::unquoted(source) {
        match ch {
            '(' | '[' | '{' => {
                let sample_slot = (ch != '{')
                    .then(|| {
                        let name = source[..index].trim_end();
                        [
                            ("Normal", 2),
                            ("Exponential", 1),
                            ("Cauchy", 2),
                            ("Logistic", 2),
                            ("LogNormal", 2),
                            ("Weibull", 2),
                            ("Gamma", 2),
                            ("ChiSquared", 1),
                            ("Erlang", 2),
                            ("TDistribution", 1),
                            ("FDistribution", 2),
                        ]
                        .into_iter()
                        .find_map(|(command, slot)| {
                            let prefix = name.strip_suffix(command)?;
                            (!prefix.chars().next_back().is_some_and(|c| {
                                c.is_alphanumeric() || matches!(c, '_' | '$' | '\'')
                            }))
                            .then_some(slot)
                        })
                    })
                    .flatten();
                groups.push(Group {
                    sample_slot,
                    commas: 0,
                    sample: 0,
                });
            }
            ',' => {
                if let Some(group) = groups.last_mut() {
                    group.commas += 1;
                    if group.sample_slot == Some(group.commas) {
                        group.sample = index + 1;
                    }
                }
            }
            ')' | ']' | '}' => {
                if let Some(group) = groups.pop().filter(|g| g.sample_slot == Some(g.commas)) {
                    if is_distribution_variable(&source[group.sample..index]) {
                        replacements.push((group.sample, index));
                    }
                }
            }
            _ => {}
        }
    }
    if replacements.is_empty() {
        return source.into();
    }
    let mut normalized = String::with_capacity(source.len());
    let mut start = 0;
    for (argument, end) in replacements {
        normalized.push_str(&source[start..argument]);
        normalized.push_str("x, true");
        start = end;
    }
    normalized.push_str(&source[start..]);
    normalized.into()
}

/// Whether a distribution argument parses to the bare variable `x`.
///
/// The parser drops a leading `+`, an even run of leading `-` signs and
/// redundant brackets, so `+x`, `--x` and `(+(x))` all select the function
/// form. `-(-x)` does not, because it keeps the multiplications by -1.
fn is_distribution_variable(argument: &str) -> bool {
    let compact: String = argument.chars().filter(|ch| !ch.is_whitespace()).collect();
    let mut rest = compact.as_str();
    loop {
        let next = if let Some(inner) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            inner
        } else if let Some(inner) = rest.strip_prefix("--") {
            inner
        } else if let Some(inner) = rest.strip_prefix('+') {
            inner
        } else {
            return rest == "x";
        };
        rest = next;
    }
}

/// Lower journal-only inline arguments before writing the command parameters.
fn syntax(mut source: &str) -> Result<&str, ExportError> {
    if let Some(inner) = source
        .strip_prefix("$arg(")
        .and_then(|s| s.strip_suffix(')'))
    {
        source = inner;
    }
    let internal = source.starts_with('$')
        && source
            .split(|ch: char| !(ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '$'))
            .next()
            .and_then(geo_kernel::spreadsheet::Address::parse)
            .is_none();
    if source.contains('\0') || internal {
        return Err(failure(format!("unsupported definition `{source}`")));
    }
    Ok(source)
}

// File expressions use literal backslashes. An ASCII quote inside a text
// is expressed as its character code so it cannot close the quoted literal.
fn text_expression(text: &str) -> String {
    text.split('"')
        .map(|part| format!("\"{part}\""))
        .collect::<Vec<_>>()
        .join(" + UnicodeToLetter[34] + ")
}

fn number(value: f64) -> String {
    match value {
        f64::INFINITY => "Infinity".into(),
        f64::NEG_INFINITY => "-Infinity".into(),
        other => other.to_string(),
    }
}

fn flag(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

#[cfg(test)]
pub(crate) fn protocol_tags(settings: &crate::protocol::ProtocolSettings) -> String {
    let mut xml = Xml::default();
    settings.write(&mut xml).expect("small tags");
    xml.buffer
}

#[derive(Default)]
struct Xml {
    buffer: String,
    items: usize,
}

impl Xml {
    fn attributes(&mut self, name: &str, attrs: &[(&str, &str)]) -> Result<(), ExportError> {
        self.attributes_with_limit(name, attrs, crate::xml::MAX_ATTRIBUTE_BYTES)
    }

    fn charge_items(&mut self, count: usize) -> Result<(), ExportError> {
        self.items += count;
        if self.items > crate::xml::MAX_ITEMS {
            return Err(failure("construction exceeds the import object limit"));
        }
        Ok(())
    }

    fn attributes_with_limit(
        &mut self,
        name: &str,
        attrs: &[(&str, &str)],
        limit: usize,
    ) -> Result<(), ExportError> {
        self.charge_items(match name {
            "command" | "element" | "cellPair" | "cell" => 1,
            "expression" if attrs.iter().any(|(key, _)| *key == "label") => 1,
            "output" => attrs.len(),
            _ => 0,
        })?;
        self.buffer.push('<');
        self.buffer.push_str(name);
        for (key, value) in attrs {
            if value.len() > limit {
                return Err(failure(
                    "construction XML attribute exceeds the import size limit",
                ));
            }
            self.buffer.push(' ');
            self.buffer.push_str(key);
            self.buffer.push_str("=\"");
            let start = self.buffer.len();
            for ch in value.chars() {
                match ch {
                    '&' => self.buffer.push_str("&amp;"),
                    '<' => self.buffer.push_str("&lt;"),
                    '>' => self.buffer.push_str("&gt;"),
                    '"' => self.buffer.push_str("&quot;"),
                    '\n' => self.buffer.push_str("&#10;"),
                    '\r' => self.buffer.push_str("&#13;"),
                    '\t' => self.buffer.push_str("&#9;"),
                    '\0'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {
                        return Err(failure(
                            "a construction attribute contains an invalid XML character",
                        ));
                    }
                    _ => self.buffer.push(ch),
                }
            }
            if self.buffer.len() - start > limit {
                return Err(failure(
                    "construction XML attribute exceeds the import size limit",
                ));
            }
            self.buffer.push('"');
            if self.buffer.len() as u64 > archive::MAX_XML_BYTES {
                return Err(failure("construction XML exceeds the import size limit"));
            }
        }
        Ok(())
    }

    fn open(&mut self, name: &str, attrs: &[(&str, &str)]) -> Result<(), ExportError> {
        self.attributes(name, attrs)?;
        self.buffer.push_str(">\n");
        Ok(())
    }

    fn close(&mut self, name: &str) {
        self.buffer.push_str("</");
        self.buffer.push_str(name);
        self.buffer.push_str(">\n");
    }

    fn tag(&mut self, name: &str, attrs: &[(&str, &str)]) -> Result<(), ExportError> {
        self.attributes(name, attrs)?;
        self.buffer.push_str("/>\n");
        Ok(())
    }

    fn cas_row(&mut self, row: &crate::SavedCasRow) -> Result<(), ExportError> {
        self.open("cascell", &[])?;
        self.open("cellPair", &[])?;
        if row.as_text {
            self.open("useAsText", &[])?;
            self.tag("FontStyle", &[("value", "0")])?;
            self.buffer.push_str("</useAsText>\n");
        }
        if !row.input.is_empty() {
            self.open("inputCell", &[])?;
            let mut attrs = vec![("value", row.input.as_str())];
            let input = &row.input_options;
            attrs.extend(
                [
                    ("prefix", input.prefix.as_deref()),
                    ("eval", input.eval.as_deref()),
                    ("postfix", input.postfix.as_deref()),
                    ("evalCmd", input.command.as_deref()),
                    ("pointList", input.point_list.then_some("true")),
                ]
                .into_iter()
                .filter_map(|(key, value)| Some((key, value?))),
            );
            self.cas_expression(&attrs)?;
            self.buffer.push_str("</inputCell>\n");
        }
        if let Some(value) = &row.output {
            self.open("outputCell", &[])?;
            let output = &row.output_options;
            let mut attrs = vec![("value", value.as_str())];
            attrs.extend(
                [
                    ("evalCommand", output.command.as_deref()),
                    ("evalComment", output.comment.as_deref()),
                    ("error", output.error.then_some("true")),
                    ("native", output.native.then_some("true")),
                ]
                .into_iter()
                .filter_map(|(key, value)| Some((key, value?))),
            );
            self.cas_expression(&attrs)?;
            self.buffer.push_str("</outputCell>\n");
        }
        self.buffer.push_str("</cellPair>\n</cascell>\n");
        Ok(())
    }

    fn cas_expression(&mut self, attrs: &[(&str, &str)]) -> Result<(), ExportError> {
        self.attributes_with_limit("expression", attrs, archive::MAX_XML_BYTES as usize)?;
        self.buffer.push_str("/>\n");
        Ok(())
    }

    fn val(&mut self, name: &str, value: &str) -> Result<(), ExportError> {
        self.tag(name, &[("val", value)])
    }

    fn numbered(
        &mut self,
        name: &str,
        values: impl IntoIterator<Item = impl AsRef<str>>,
    ) -> Result<(), ExportError> {
        let values: Vec<_> = values
            .into_iter()
            .enumerate()
            .map(|(i, v)| (format!("a{i}"), v))
            .collect();
        if values.len() > crate::xml::MAX_ARGUMENTS {
            return Err(failure("command exceeds the import argument limit"));
        }
        let attrs: Vec<_> = values
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_ref()))
            .collect();
        self.tag(name, &attrs)
    }

    fn coords(&mut self, name: &str, [x, y, z]: [f64; 3]) -> Result<(), ExportError> {
        self.tag(
            name,
            &[("x", &number(x)), ("y", &number(y)), ("z", &number(z))],
        )
    }

    fn pixels(&mut self, name: &str, x: i32, y: i32) -> Result<(), ExportError> {
        self.tag(name, &[("x", &x.to_string()), ("y", &y.to_string())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_counts_spreadsheet_metadata_with_the_main_document() {
        let mut c = Construction::new();
        let address = geo_kernel::spreadsheet::Address::parse("A1").unwrap();
        c.edit_spreadsheet_cell(address, "1").unwrap();
        let outputs = ["A1".to_owned()];
        let mut presentation = Presentation {
            cas_rows: vec![crate::SavedCasRow::default(); crate::xml::MAX_ITEMS - 3],
            ..Presentation::default()
        };
        let export = |presentation: &Presentation<'_>| {
            ggb(
                &c,
                [Definition {
                    line: "A1 = 1",
                    outputs: &outputs,
                }],
                presentation,
            )
        };

        let bytes = export(&presentation).unwrap();
        assert!(crate::import(&bytes).is_ok());
        let limit_error = |presentation: &Presentation<'_>| {
            export(presentation)
                .map(|_| ())
                .expect_err("export budget")
                .to_string()
        };

        presentation.cas_rows.push(crate::SavedCasRow::default());
        assert_eq!(
            limit_error(&presentation),
            "construction exceeds the import object limit",
        );
        presentation.cas_rows.pop();

        let mut sheet = crate::SpreadsheetView::default();
        sheet.set_selected(address);
        presentation.spreadsheet_view = Some(sheet);
        assert_eq!(
            limit_error(&presentation),
            "construction exceeds the import object limit",
        );
    }

    #[test]
    fn a_clip_of_two_polygons_saves_its_output_sizes() {
        use geo_kernel::script;
        // the script of `geomclip-union-001`, with a disjoint square for an
        // empty clip
        let c = script::load(
            "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
             E = (3, 2)\nF = (8, 2)\nG = (8, 7)\nH = (3, 7)\nq = Polygon(E, F, G, H)\n\
             u = Union(p, q)\nR = (20, 20)\nS = (24, 20)\nT = (24, 24)\nU = (20, 24)\n\
             sq = Polygon(R, S, T, U)\ncut = IntersectPath(p, sq)",
        )
        .unwrap();
        let labelled: Vec<String> = c
            .ids()
            .map(|id| c.label(id).to_owned())
            .filter(|label| !label.starts_with('\0'))
            .collect();
        let lines = [
            ("A = (0, 0)", 1),
            ("B = (6, 0)", 1),
            ("C = (6, 5)", 1),
            ("D = (0, 5)", 1),
            ("p = Polygon(A, B, C, D)", 5),
            ("E = (3, 2)", 1),
            ("F = (8, 2)", 1),
            ("G = (8, 7)", 1),
            ("H = (3, 7)", 1),
            ("q = Polygon(E, F, G, H)", 5),
            ("u = Union(p, q)", 17),
            ("R = (20, 20)", 1),
            ("S = (24, 20)", 1),
            ("T = (24, 24)", 1),
            ("U = (20, 24)", 1),
            ("sq = Polygon(R, S, T, U)", 5),
            ("cut = IntersectPath(p, sq)", 2),
        ];
        let mut at = 0;
        let journal: Vec<(String, Vec<String>)> = lines
            .iter()
            .map(|(line, count)| {
                let outputs = labelled[at..at + count].to_vec();
                at += count;
                ((*line).to_owned(), outputs)
            })
            .collect();
        assert_eq!(at, labelled.len());
        let union = &journal[10].1;
        assert_eq!(union[0], "u_{1}");
        let empty = &journal[16].1;
        let export = |journal: &[(String, Vec<String>)]| {
            let definitions: Vec<Definition> = journal
                .iter()
                .map(|(line, outputs)| Definition { line, outputs })
                .collect();
            let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
            archive::extract_xml(&bytes).unwrap().into_owned()
        };
        let union_command = |outputs: &str| {
            format!(
                "<command name=\"Union\">\n<input a0=\"p\" a1=\"q\"/>\n<outputSizes val=\"1,8,8\"/>\n\
                 <output {outputs}/>\n</command>\n"
            )
        };
        let slots = "a0=\"u_{1}\" a1=\"I\" a2=\"J\" a3=\"K\" a4=\"L\" a5=\"M\" a6=\"N\" \
                     a7=\"O\" a8=\"P\" a9=\"i\" a10=\"j\" a11=\"k\" a12=\"l\" a13=\"m\" \
                     a14=\"n\" a15=\"r\" a16=\"s\"";
        // `AlgoPolygonOperation.getCmdOutputXML`: the sizes, then the outputs
        let xml = export(&journal);
        assert!(
            xml.contains(&union_command(slots)),
            "{}",
            xml.split("<command name=\"Union\">").nth(1).unwrap_or(&xml)
        );
        // the edge of an empty clip is an empty slot, and counts as one
        assert!(
            xml.contains(&format!(
                "<command name=\"IntersectPath\">\n<input a0=\"p\" a1=\"sq\"/>\n<outputSizes val=\"1,1,1\"/>\n\
                 <output a0=\"cut_{{1}}\" a1=\"{}\" a2=\"\"/>\n</command>\n",
                empty[1]
            )),
            "{}",
            xml
        );
        // a journal of a saved clip writes the same command
        let saved = format!("{{{}}} = $clip(Union(p, q), 1, 8, 8)", union.join(", "));
        let mut resaved = journal.clone();
        resaved[10].0 = saved;
        assert!(export(&resaved).contains(&union_command(slots)));
    }

    #[test]
    fn coordinates_use_reference_spellings_for_nonfinite_numbers() {
        let mut xml = Xml::default();
        xml.coords("coords", [f64::INFINITY, f64::NEG_INFINITY, f64::NAN])
            .unwrap();
        assert_eq!(
            xml.buffer,
            "<coords x=\"Infinity\" y=\"-Infinity\" z=\"NaN\"/>\n"
        );
    }
}
