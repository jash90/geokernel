//! Writes a .ggb archive from a live construction and its definition journal.
//!
//! Definitions preserve dependencies and output slots. Element tags record
//! the current coordinates and presentation, including edits made after the
//! definitions ran.

mod element;
pub use element::is_simple_number;
mod frozen;
mod helpers;
mod layout;
mod live;
mod lossless;
pub use lossless::{
    check_native_file, checked_native_entries, preserve_native_file, Origin, Origins,
};
pub(crate) mod options;
mod protocol;
mod source;
pub(crate) use source::literal_texts;
pub mod tools;

use crate::options::Section;
use crate::{archive, Settings};
use geo_kernel::algo::measure::MeasureDef;
use geo_kernel::algo::path::PathDef;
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

/// The reader's coordinates and conic matrix come from the same
/// construction. A missing matrix after replay must stay absent.
#[derive(Clone, Copy)]
pub struct RebuiltValue {
    value: geo_kernel::Value,
    matrix: Option<[f64; 6]>,
}

impl RebuiltValue {
    pub fn read(c: &Construction, id: Id) -> Self {
        Self {
            value: c.stored_value(id),
            matrix: c
                .arc(id)
                .map(|arc| arc.conic)
                .or_else(|| c.conic(id))
                .map(|conic| conic.matrix),
        }
    }
}

/// Presentation data kept outside the kernel by the document.
#[derive(Default)]
pub struct Presentation<'a> {
    /// Cached values of readers whose inputs are rebuilt during loading.
    pub rebuilt_values: BTreeMap<Id, RebuiltValue>,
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
    /// The current results of show conditions used when updating drawables.
    pub condition_visibility: BTreeMap<&'a str, bool>,
    pub label_offsets: BTreeMap<&'a str, (i32, i32)>,
    pub object_styles: BTreeMap<&'a str, &'a ObjectStyle>,
    pub slider_animation: BTreeMap<&'a str, &'a SliderAnimation>,
    pub slider_bounds: BTreeMap<&'a str, [Option<&'a str>; 2]>,
    /// The objects traced to the sheet, in place of their saved settings.
    pub traces: Option<BTreeMap<&'a str, &'a crate::SpreadsheetTrace>>,
    /// The PNG picture of the active view (`MyXMLioJre.writeThumbnail`).
    pub thumbnail: Option<&'a [u8]>,
    /// Keep a raster's path stable across the two projections of a native save.
    pub stable_raster_paths: bool,
}

/// Presentation of one object as its source file saved it. The editor does
/// not change it and export writes it back. `None` means that the file had no
/// such tag or attribute, so the reader keeps its own default.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObjectStyle {
    pub caption: String,
    /// A saved literal point, number or Boolean had an `<expression>` tag.
    pub literal_expression: bool,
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
    /// Application resource referenced by a widget's file tag.
    pub widget_icon_path: Option<(Kind, String)>,
    /// Additional file properties without live fields.
    pub preserved: Option<Box<crate::properties::Properties>>,
}

impl ObjectStyle {
    /// The object was made here and is in no file yet.
    pub(crate) fn is_made(&self) -> bool {
        !self.untagged && self.show_label.is_none()
    }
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
    /// Archive name retained with an imported raster.
    pub image_name: Option<String>,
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

    pub fn widget_raster(&self) -> Option<std::sync::Arc<RasterAsset>> {
        match self {
            Self::Raster(asset) => Some(asset.clone()),
            Self::Internal(name) => crate::widget_icons::asset(name),
        }
    }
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
pub struct ExportError(String, Option<Vec<u8>>);

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ExportError {}

const TOO_MANY_ITEMS: &str = "construction exceeds the import object limit";

impl ExportError {
    /// A replay needed to reproduce a saved value did not finish.
    pub fn replay(message: String) -> Self {
        failure(format!("could not reconstruct the saved values: {message}"))
    }

    /// Whether the file would have more items than a reader takes.
    pub fn too_many_items(&self) -> bool {
        self.0 == TOO_MANY_ITEMS
    }

    /// The file, when only a property that names an object that is gone stops the save.
    pub fn file(self) -> Result<Vec<u8>, String> {
        self.1.ok_or(self.0)
    }
}

/// `Kernel.defaultLibraryJavaScript`.
pub const DEFAULT_LIBRARY_JAVASCRIPT: &str = "function ggbOnInit() {}";

fn failure(message: impl Into<String>) -> ExportError {
    ExportError(message.into(), None)
}

/// The slot of an output that is saved at its place among the outputs of its
/// command, whose other slots can be empty. `slotted` has the first outputs
/// of the root commands to save that way ([`slotted_roots`]).
fn saved_slot_index(c: &Construction, slotted: &HashSet<Id>, id: Id) -> Option<usize> {
    match c.def(id) {
        Def::IntersectBoundary(def) => def.interval_index(),
        Def::Analysis(def) if slotted.contains(&c.output_owner(id).unwrap_or(id)) => {
            def.removable_slot()
        }
        _ => None,
    }
}

/// Whether the journal wrote `source` for a point that a command got after a
/// change: a new root, or one that came back.
fn is_slot_line(source: &str) -> bool {
    let call = source.split_once('=').map(|(_, call)| call.trim());
    call.and_then(script::boundary_slot_owner).is_some()
}

/// The root commands to save slot by slot: a slot is empty, or the points are
/// not in the order of the roots. The export fails when the reopened command
/// would give a root a point that it does not get here.
fn slotted_roots(c: &Construction) -> Result<HashSet<Id>, ExportError> {
    struct Slots {
        roots: usize,
        labelled: Vec<usize>,
        lost: Vec<usize>,
        /// A point has a line of its own, so that the file did not have the
        /// empty slot before it.
        grown: bool,
    }
    let mut commands = BTreeMap::<Id, Slots>::new();
    for id in c.ids() {
        let Def::Analysis(def) = c.def(id) else {
            continue;
        };
        let Some(slot) = def.removable_slot() else {
            continue;
        };
        let lost = c.is_freed_output(id);
        if !lost && c.label(id).starts_with('\0') {
            continue;
        }
        let command = commands.entry(c.output_owner(id).unwrap_or(id));
        let command = command.or_insert_with(|| Slots {
            roots: def.output_count(c),
            labelled: Vec::new(),
            lost: Vec::new(),
            grown: false,
        });
        if lost {
            command.lost.push(slot);
        } else {
            command.labelled.push(slot);
            command.grown |= c.file_definition(id).is_some_and(is_slot_line);
        }
    }
    let gap = |slots: &[usize]| slots.iter().enumerate().any(|(at, &slot)| at != slot);
    let mut slotted = HashSet::new();
    for (owner, mut command) in commands {
        let short = command.labelled.len() < command.roots;
        let regular = command.lost.is_empty() && !short && !gap(&command.labelled);
        command.labelled.sort_unstable();
        let twice = command.labelled.windows(2).any(|two| two[0] == two[1]);
        // Without its first point a command gives no root a new point.
        let grows = command.labelled.first().is_none_or(|&slot| slot == 0);
        let mut all = [&command.labelled[..], &command.lost[..]].concat();
        all.sort_unstable();
        all.dedup();
        // Each slot of the opened file has a point again, so that a slot
        // without one here is no empty slot of the file.
        let differs = gap(&all) && (command.grown || !command.lost.is_empty());
        if twice || grows && differs {
            return Err(failure(
                "the points of a root command do not match its roots, \
                 which the export cannot save",
            ));
        }
        if !regular {
            slotted.insert(owner);
        }
    }
    Ok(slotted)
}

/// Whether a root command has a point that lost its root and its label.
pub fn has_lost_root(c: &Construction) -> bool {
    c.ids()
        .any(|id| c.is_freed_output(id) && matches!(c.def(id), Def::Analysis(_)))
}

/// The definitions in the order of the reference's construction list: an
/// arbitrary constant after the command whose answer made it
/// (`ArbitraryConstantRegistry` labels it while the command computes), so
/// that loading the file makes it with the command and then sets its value.
fn reference_order<'a>(
    construction: &Construction,
    definitions: impl IntoIterator<Item = Definition<'a>>,
) -> Vec<Definition<'a>> {
    let owner = |definition: &Definition<'_>| match definition.outputs {
        [label] => construction
            .id(label)
            .and_then(|id| construction.arbitrary_constant_creator(id)),
        _ => None,
    };
    let mut ordered = Vec::new();
    let mut waiting: Vec<(Id, Definition<'a>)> = Vec::new();
    for definition in definitions {
        if let Some(owner) = owner(&definition) {
            waiting.push((owner, definition));
            continue;
        }
        let made: Vec<Id> = definition
            .outputs
            .iter()
            .filter_map(|label| construction.id(label))
            .collect();
        ordered.push(definition);
        let (after, rest): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .partition(|(owner, _)| made.contains(owner));
        waiting = rest;
        ordered.extend(after.into_iter().map(|(_, definition)| definition));
    }
    ordered.extend(waiting.into_iter().map(|(_, definition)| definition));
    ordered
}

/// Serializes the document before the caller opens the destination file.
pub fn ggb<'a>(
    construction: &Construction,
    definitions: impl IntoIterator<Item = Definition<'a>>,
    presentation: &Presentation<'_>,
) -> Result<Vec<u8>, ExportError> {
    let slotted = slotted_roots(construction)?;
    let saved_slot = |id| saved_slot_index(construction, &slotted, id);
    let mut lost_output = false;
    for id in construction.ids() {
        if !construction.is_freed_output(id) {
            continue;
        }
        // `AlgoElement.getCmdOutputXML` saves such an output as an empty slot.
        if saved_slot(id).is_some() {
            lost_output = true;
        } else if !construction.is_deleted_point_row_owner(id) {
            return Err(failure(
                "a command has an output whose label it freed, \
                 which the export cannot save as an empty output slot",
            ));
        }
    }
    let mut writer = Writer {
        c: construction,
        slotted: &slotted,
        lost_output,
        refusal: None,
        presentation,
        xml: Xml::default(),
        images: BTreeMap::new(),
        missing_images: std::collections::BTreeSet::new(),
        // `ChartStyle.barXML` writes the name of a bar picture whether the
        // picture exists or not, so every such name of the saved tags is set
        // aside here, before any element chooses the path of a raster: which
        // of them comes first in the construction makes no difference.
        reserved_images: presentation
            .object_styles
            .values()
            .filter_map(|style| style.preserved.as_deref())
            .flat_map(|properties| properties.missing_chart_images())
            .map(str::to_ascii_lowercase)
            .collect(),
        raster_names: HashSet::new(),
        skipped_raster_numbers: 0,
        seen: HashSet::new(),
        function_paths: construction
            .ids()
            .filter_map(|id| match construction.def(id) {
                Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. })
                    if construction.kind(path) == Kind::Function =>
                {
                    Some(path)
                }
                _ => None,
            })
            .collect(),
        changed_sliders: geo_kernel::expr::changed_slider_classes(construction),
        defined_by_expression: HashSet::new(),
        export_helpers: 0,
        expressions: crate::convert::StyleExpressions::default(),
    };
    writer.xml.buffer.push_str(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<geogebra format=\"5.0\" app=\"classic\" platform=\"d\">\n",
    );
    writer.settings()?;
    writer
        .xml
        .buffer
        .push_str("<construction title=\"\" author=\"\" date=\"\">\n");
    let mut retained_groups = BTreeMap::<Id, Vec<Id>>::new();
    for id in construction.ids() {
        let owner = construction.output_owner(id);
        if script::retained_output_index(construction.def(id)).is_some() || saved_slot(id).is_some()
        {
            retained_groups
                .entry(owner.unwrap_or(id))
                .or_default()
                .push(id);
        } else if let Some(owner) = owner.filter(|&owner| {
            matches!(
                construction.def(owner),
                Def::Polygon(PolygonDef::Polygon(_))
            ) && matches!(construction.def(id), Def::Segment(..))
        }) {
            retained_groups.entry(owner).or_default().push(id);
        }
    }
    for definition in reference_order(construction, definitions) {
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
        if let Some(slots) = ids.first().and_then(|&id| {
            // A late label can put a different line first in the journal.
            // Collect the empty slots from the owner of the whole command.
            let owner = if saved_slot(id).is_some()
                || script::retained_output_index(construction.def(id)).is_some()
            {
                construction.output_owner(id).unwrap_or(id)
            } else {
                id
            };
            retained_groups.remove(&owner)
        }) {
            let owner = ids[0];
            for id in slots {
                if writer.seen.insert(id) {
                    ids.push(id);
                }
            }
            if matches!(
                construction.def(owner),
                Def::Polygon(PolygonDef::Polygon(_))
            ) {
                ids[1..].sort_unstable();
            }
        }
        // `Relation` opens a dialog in the reference and leaves no object.
        if let Some(&id) = ids
            .first()
            .filter(|&&id| construction.relation_reports(id).is_some())
        {
            if construction.has_dependents(id) {
                return Err(failure(format!(
                    "relation report `{}` has no saved object form",
                    construction.label(id)
                )));
            }
            continue;
        }
        // `MyXMLHandler` leaves out a command without a label.
        if ids
            .first()
            .is_some_and(|&id| construction.awaits_first_label(id))
        {
            continue;
        }
        // The reference lists the parts of a clipped path in their order.
        if ids
            .iter()
            .all(|&id| script::path_clip_slot(construction.def(id)).is_some())
        {
            ids.sort_by_key(|&id| script::path_clip_slot(construction.def(id)));
        }
        // An empty cell an expression names is an undefined object of the
        // reference (`createSpreadsheetGeoElement`), saved before its reader.
        for &id in &ids {
            for parent in construction.reads(id) {
                if construction.is_named_blank_cell(parent) && writer.seen.insert(parent) {
                    writer.element(parent, "?", true)?;
                }
            }
        }
        ids.retain(|&id| !construction.is_blank_cell(id));
        if let Some(&first) = ids.first() {
            // A returning root can carry the journal's slot definition. The
            // group supplies the original call.
            let interval = matches!(construction.def(first),
                Def::IntersectBoundary(def) if def.interval_index().is_some());
            let edited = construction.edited_equation_line(first);
            let source = edited
                .as_deref()
                .or_else(|| construction.file_definition(first))
                .filter(|source| !interval && !is_slot_line(source))
                .unwrap_or(definition.line);
            if construction.rigid_vertices_need_definitions()
                && ids
                    .iter()
                    .all(|&id| live::is_rigid_vertex(construction.def(id)))
            {
                for id in ids {
                    writer.live_rigid_vertex(id, construction.def(id))?;
                    writer.element(id, source, false)?;
                }
            } else if !writer.live_fixed_segment(&ids, source)?
                && !writer.slow_plot(&ids, source)?
            {
                let start = writer.xml.buffer.len();
                writer.definition(first, &ids, source)?;
                // Without a definition the element tag creates the object.
                let bare = writer.xml.buffer.len() == start;
                for id in ids {
                    if !construction.label(id).starts_with('\0') {
                        writer.element(id, source, bare)?;
                    }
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
    let pictures = writer.images.values();
    let pictures = pictures
        .map(|entry| (entry.name.as_str(), entry.asset.bytes()))
        .chain(
            presentation
                .thumbnail
                .map(|png| (archive::THUMBNAIL_FILE, png)),
        );
    // The name of a missing picture is taken, with nothing in it: the icon of
    // a tool with that name gets another one, and no entry is written for it.
    let absent = writer.missing_images.iter();
    let pictures = pictures.chain(absent.map(|&name| (name, &[] as &[u8])));
    let tools = tools::entries(construction.tools(), pictures)?;
    if writer.xml.buffer.len() as u64 > archive::MAX_XML_BYTES
        || writer.images.len()
            + 3
            + usize::from(spreadsheet.is_some())
            + tools.len()
            + usize::from(presentation.thumbnail.is_some())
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
    // `writeGeoGebraFile` puts the thumbnail after the images.
    if let Some(png) = presentation.thumbnail {
        write(archive::THUMBNAIL_FILE, png)?;
    }
    for (name, bytes) in &tools {
        write(name, bytes)?;
    }
    if let Some(metadata) = spreadsheet {
        write(crate::spreadsheet::METADATA_FILE, metadata.as_bytes())?;
    }
    // `MyXMLioJre.writeGeoGebraFile` writes the library of the kernel, which
    // is `Kernel.defaultLibraryJavaScript` unless the file brought one.
    let library = presentation
        .settings
        .library_javascript
        .as_deref()
        .unwrap_or(DEFAULT_LIBRARY_JAVASCRIPT);
    write(archive::JAVASCRIPT_FILE, library.as_bytes())?;
    write(crate::defaults::FILE, defaults.as_bytes())?;
    write(archive::XML_FILE, writer.xml.buffer.as_bytes())?;
    let file = zip.finish().map_err(|e| failure(e.to_string()))?;
    match writer.refusal {
        Some(message) => Err(ExportError(message, Some(file.into_inner()))),
        None => Ok(file.into_inner()),
    }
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
    /// The root commands to save slot by slot ([`slotted_roots`]).
    slotted: &'a HashSet<Id>,
    /// A command is saved with the empty slot of an output that lost its label.
    lost_output: bool,
    /// Why the document cannot be saved, although the file can be written.
    refusal: Option<String>,
    presentation: &'a Presentation<'a>,
    xml: Xml,
    images: BTreeMap<u64, RasterEntry<'a>>,
    /// The names written for pictures the source file lacked. No entry of
    /// the archive gets one of them, or a reader would show that entry.
    missing_images: std::collections::BTreeSet<&'a str>,
    /// The names the saved tags keep for missing pictures, in ASCII lower
    /// case, collected before the first raster gets a path. A raster never
    /// takes one of them in any letter case: neither a numbered path, a
    /// stable hash path nor the path it had in its source file.
    reserved_images: HashSet<String>,
    /// The entry names of `images`, to find a taken one without a scan.
    raster_names: HashSet<String>,
    /// The numbers of `images/image{n}` passed over as reserved or taken.
    /// It only grows, so the search for a free number never starts again.
    skipped_raster_numbers: usize,
    seen: HashSet<Id>,
    function_paths: HashSet<Id>,
    /// The objects saved with an `<expression>`: a number among them has a
    /// definition (`GeoElement.getDefinition`).
    defined_by_expression: HashSet<Id>,
    changed_sliders: BTreeMap<Id, Kind>,
    export_helpers: usize,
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
        self.view_coord_system(Section::View, [x, y, sx, sy])?;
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
        self.kept_options(Section::Legacy, &["spreadsheetLayoutSuite"])?;
        if self
            .presentation
            .options
            .section(Section::Legacy)
            .tag("spreadsheetLayoutSuite", None)
            .is_some()
        {
            self.xml.open("spreadsheetLayoutSuite", &[])?;
            self.kept_options(Section::SuiteSpreadsheet, &[])?;
            self.xml.close("spreadsheetLayoutSuite");
        }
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

    fn saved_slot(&self, id: Id) -> Option<usize> {
        saved_slot_index(self.c, self.slotted, id)
    }

    fn definition(&mut self, id: Id, outputs: &[Id], line: &str) -> Result<(), ExportError> {
        let c = self.c;
        let def = c.def(id);
        let regular_outputs;
        let outputs = if self.saved_slot(id).is_some() {
            regular_outputs = {
                let mut ordered = outputs.to_vec();
                ordered.sort_by_key(|&id| self.saved_slot(id));
                ordered
            };
            regular_outputs.as_slice()
        } else if script::retained_output_index(def).is_some() {
            regular_outputs = {
                let mut ordered = outputs.to_vec();
                ordered.sort_by_key(|&id| script::retained_output_index(c.def(id)));
                ordered
            };
            regular_outputs.as_slice()
        } else if matches!(def, Def::Polygon(PolygonDef::Regular { .. })) {
            // The archive lists the sides before the vertices, even when
            // the construction allocated both groups in several updates.
            regular_outputs = {
                let mut ordered = outputs.to_vec();
                ordered[1..].sort_by_key(|&id| match c.def(id) {
                    Def::Polygon(PolygonDef::RegularSide { k, .. }) => (0, k),
                    Def::Polygon(PolygonDef::RegularVertex { k, .. }) => (1, k),
                    _ => (2, 0),
                });
                ordered
            };
            regular_outputs.as_slice()
        } else {
            outputs
        };
        let label = c.label(id);
        if let Some(source) = frozen_copy_source(c, id, line) {
            return self.frozen_definition(id, source);
        }
        if let Def::Point(geo_kernel::algo::point::PointDef::Coordinates { list, .. }) = def {
            if c.output_owner(id)
                .is_some_and(|owner| c.is_deleted_point_row_owner(owner))
                && !c.label(list).starts_with('\0')
            {
                return self.command("Point", &[c.label(list)], outputs);
            }
        }
        // A stored inline expression can describe inputs without public
        // labels. The live command path is for definitions with named inputs.
        // A fixed segment whose endpoint has its own new definition is
        // written as a segment between the two live points.
        if let Def::Polygon(PolygonDef::Polygon(points)) = def {
            let rigid = script::split_comment(line)
                .0
                .split_once([':', '='])
                .and_then(|(_, rhs)| script::split_call(rhs.trim()))
                .is_some_and(|(name, _)| name == "RigidPolygon");
            if rigid
                && c.rigid_vertices_need_definitions()
                && self.live_replacement_polygon(c.list(points), outputs)?
            {
                return Ok(());
            }
        }
        if (c.construction_source(id).is_none() || matches!(def, Def::Segment(..)))
            && self.live_definition(def, outputs)?
        {
            return Ok(());
        }
        let saved_style = self.presentation.object_styles.get(label);
        // The journal gives a CAS constant its own numeric line for
        // replay. In reference_order the integral or ODE creates it first,
        // so only the value element belongs here, even after a rename.
        if c.arbitrary_constant_creator(id).is_some() {
            return Ok(());
        }
        // The first read of a slider consumes its pending class
        // change but can leave the original decimal in place.
        if let Some(expression) = c.typed_slider_source(id).or_else(|| {
            c.construction_source(id).filter(|source| {
                c.has_slider_track(id)
                    && c.is_free_scalar(id)
                    && geo_kernel::expr::plain_number(source).is_some()
            })
        }) {
            return self.expression(id, syntax(expression)?);
        }
        // The journal still contains the original definition after
        // SetValue; only a surviving exact scalar can use that line.
        if c.has_exact_scalar_definition(id) && c.construction_source(id).is_none() {
            if let Some((_, rhs)) = script::split_comment(line).0.split_once('=') {
                let rhs = script::saved_definition(rhs.trim()).unwrap_or(rhs.trim());
                let literal = geo_kernel::expr::plain_number(rhs).is_some();
                let angle = c.kind(id) == Kind::Angle && c.edit_scalar_definition(rhs).is_some();
                if literal || angle {
                    return self.expression(id, syntax(rhs)?);
                }
            }
        }
        // The element already stores these values. A spreadsheet edit can
        // clear the cell source while its journal still names a fill command.
        match def {
            Def::Angle(_) => {
                if let Some(expression) = c.construction_source(id) {
                    if c.input_box_number(expression).is_some() {
                        return self.expression(id, syntax(expression)?);
                    }
                }
                return Ok(());
            }
            Def::AngleObject(_) if def.is_free() => return Ok(()),
            Def::Number(value)
                if c.construction_source(id).is_none()
                    || (saved_style.is_some_and(|style| !style.is_made())
                        && !c.is_blank_cell(id)
                        && c.construction_source(id)
                            .is_some_and(|source| source.trim().parse::<f64>().is_ok())) =>
            {
                // A bare numeric cell has source text in the spreadsheet journal.
                // Only a cell with a saved definition writes an expression.
                if value.is_finite()
                    && c.has_exact_scalar_definition(id)
                    && saved_style.is_some_and(|style| style.literal_expression)
                {
                    // A cell has a separate input string. Once the file
                    // has been read the journal need not contain that spelling.
                    if let Some(source) = c.construction_source(id).filter(|s| {
                        geo_kernel::expr::plain_number(s)
                            .is_some_and(|v| v.to_bits() == value.to_bits())
                    }) {
                        return self.expression(id, syntax(source)?);
                    }
                    return self.expression(id, &number(value));
                }
                return Ok(());
            }
            Def::FreePoint { x, y } if c.construction_source(id).is_none() => {
                if x.is_finite()
                    && y.is_finite()
                    && saved_style.is_some_and(|style| style.literal_expression)
                {
                    let exp = format!("({}, {})", number(x), number(y));
                    return self.expression(id, &exp);
                }
                return Ok(());
            }
            // Desktop 112919f saves a typed `k = false` as an expression
            // before its element. `GeoBoolean.setValue` clears that
            // definition (`setDefinition(null)`), so only a literal no set
            // has consumed is written: one typed in this document, or one
            // of the file whose saved style is untouched. The journal line
            // is not asked: it stays `k = false` after a `SetValue`.
            Def::Boolean(value)
                if c.has_boolean_literal(id)
                    || saved_style.is_some_and(|style| style.literal_expression) =>
            {
                return self.expression(id, if value { "true" } else { "false" });
            }
            _ => {}
        }
        let line = script::split_comment(line).0;
        // An object without a value has no definition, only its element.
        if line.starts_with("$implicitCoefficients(")
            || crate::convert::undefined_line(label, element::kind(c.kind(id)))
                .is_some_and(|undefined| undefined == line)
        {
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
            None => script::split_call(script::saved_path_clip(source).unwrap_or(source)),
        };

        match def {
            Def::Image(_) | Def::Boolean(_) | Def::Button => return Ok(()),
            // `AlgoLocusStroke` saves an empty command; the element holds the
            // points
            Def::PenStroke => return self.expression(id, "PenStroke[]"),
            Def::Turtle => return self.command("Turtle", &[], outputs),
            Def::InputBox(None) if c.input_box_style(id).independent => return Ok(()),
            Def::InputBox(link) => {
                let args = link.map(|id| c.label(id)).into_iter().collect::<Vec<_>>();
                return self.command("Textfield", &args, outputs);
            }
            _ => {}
        }

        // AlgoElement.getCmdXML uses the definition of an anonymous
        // AlgoLocusStroke. Preserve its untransformed Bezier points, even
        // after a view change has moved the output stroke.
        if let Some(("AttachCopyToView", inputs)) = &call {
            if let Some(src) = c
                .attached_stroke_source(id)
                .filter(|&src| c.label(src).starts_with('\0') && c.def(src) == Def::PenStroke)
            {
                let stroke = c
                    .stroke(src)
                    .ok_or_else(|| failure("missing original pen stroke"))?;
                let original = format!(
                    "PenStrokeBezier[{}]",
                    geo_kernel::algo::stroke::saved_coords(stroke)
                );
                let mut args = inputs.clone();
                let window = c.attached_stroke_window(id);
                if let (2, Some(window)) = (args.len(), &window) {
                    args.extend(window.iter().map(String::as_str));
                }
                if args.len() != 6 {
                    return Err(failure("missing original pen stroke window"));
                }
                args[0] = &original;
                if args.iter().map(|arg| arg.len()).sum::<usize>() > crate::xml::MAX_ATTRIBUTE_BYTES
                {
                    return Err(failure("pinned stroke inputs exceed the archive limit"));
                }
                return self.command("AttachCopyToView", &args, outputs);
            }
        }
        if c.is_independent_text(id) {
            return self.file_expression(id, &text_expression(c.text(id).unwrap_or_default()));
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
            let rhs = syntax(source)?;
            // A whole command can produce a univariate function even
            // under a multivariate head. Write the actual parameter.
            if c.kind(id) == Kind::Function && lhs.contains(',') {
                let variable = c.function_variable(id).unwrap_or("x");
                return self.expression(id, &format!("{label}({variable}) = {rhs}"));
            }
            if let Some(resolved) = geo_kernel::expr::saved_function_expression(c, id, lhs, rhs) {
                return self.expression(id, &resolved);
            }
            return self.expression(id, &format!("{lhs} = {rhs}"));
        }
        // `GeoFunction.initStringBuilder`: the text of a function that was typed
        // as an equation starts with its label.
        if c.kind(id) == Kind::Function && lhs == label {
            if let Some(resolved) = geo_kernel::expr::saved_function_expression(c, id, lhs, source)
            {
                return self.expression(id, &resolved);
            }
            let equals = crate::convert::defining_equals(source);
            if let Some(at) = equals.filter(|&at| source[..at].trim() == "y") {
                let (equation, body) = (syntax(source)?, source[at + 1..].trim());
                let text = if c.reads(id).is_empty() {
                    format!("{label}: {equation}")
                } else {
                    format!("{label}(x) = {body}")
                };
                return self.expression(id, &text);
            }
        }
        // Only a function on an interval from an old file is still a command.
        if let Some((variable, condition)) = source::interval_condition(c, source) {
            return self.expression(id, &format!("{label}({variable}) = {condition}"));
        }
        if c.is_plane_inequality(id) {
            return self.expression(id, &format!("{label}(x, y) = {}", syntax(source)?));
        }
        // A data function is an expression in the reference, with the cells
        // its lists have now.
        if let Some(("DataFunction", inputs)) = &call {
            // The function of an argument other than `x` has the data below.
            let (mut points, mut below, mut seen) = (None, vec![id], HashSet::new());
            while let (None, Some(id)) = (&points, below.pop()) {
                points = c.data_function_points(id);
                let hidden = |id: &Id| c.label(*id).starts_with('\0') && seen.insert(*id);
                below.extend(c.reads(id).into_iter().filter(hidden));
            }
            let [keys, values] = points
                .ok_or_else(|| failure(format!("data function `{label}` has no lists")))?
                .map(|cells| cells.into_iter().map(cell).collect::<Vec<_>>().join(", "));
            let argument = syntax(inputs.get(2).copied().unwrap_or("x"))?;
            let source = format!("{label}(x) = DataFunction[{{{keys}}}, {{{values}}},{argument}]");
            return self.expression(id, &source);
        }
        if let Some((name, mut inputs)) = call {
            let name = match name {
                "$regularPolygon" => {
                    inputs.truncate(3);
                    "Polygon"
                }
                // a function restricted to an interval is saved as the
                // command that made it (`CmdFunction`)
                "$functionInterval" => "Function",
                "$invertVector" => "Mirror",
                "$swappedLineConic" => "Intersect",
                name => name,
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
                && self.growable_intersection(&inputs, outputs)?
            {
                return Ok(());
            }
            // An expression can multiply an object of that name.
            let command = outputs.len() > 1 || !matches!(def, Def::Expr(_));
            if name.chars().next().is_some_and(char::is_uppercase)
                && name.chars().all(char::is_alphanumeric)
                && (command || c.id(name).is_none())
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
                let coefficients;
                if name == "Conic" && inputs.len() == 6 {
                    coefficients = format!("{{{}}}", inputs.join(", "));
                    inputs = vec![&coefficients];
                }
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
        } else if self.c.kind(id) == Kind::List {
            normalized = saved_interval_list(self.c, source);
            normalized.as_ref()
        } else {
            source
        };
        // A definition entered as X=(a(t),b(t)) can reach the journal
        // as a bare pair. A line needs the equation marker in the XML,
        // even when its label is itself X. A colon-labelled equation
        // already includes the marker.
        if self.c.is_parametric_line(id) && source.trim_start().starts_with('(') {
            return self.file_expression(id, &format!("X = {}", source::literal_texts(source)));
        }
        self.file_expression(id, &source::literal_texts(source))
    }

    /// An expression as it stands in the file.
    fn file_expression(&mut self, id: Id, source: &str) -> Result<(), ExportError> {
        self.defined_by_expression.insert(id);
        self.xml.tag(
            "expression",
            &[
                ("label", self.c.label(id)),
                ("exp", source),
                (
                    "type",
                    match self.c.kind(id) {
                        Kind::FunctionNVar if self.c.is_plane_inequality(id) => "inequality",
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
            .map(|input| command_input(self.c, input))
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
                .map(|input| {
                    if crate::convert::has_local_variable(name, inputs.len()) {
                        return Ok(source::literal_texts(syntax(input)?).into_owned());
                    }
                    command_input(self.c, input)
                })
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
        let mut slots = Vec::with_capacity(outputs.len());
        for &id in outputs {
            // An empty slot of the file this command came from has no object.
            // After a rebuild a lost root and the one that returned share a slot.
            let at = self.saved_slot(id).unwrap_or(slots.len());
            slots.resize(slots.len().max(at + 1), "");
            let label = self.c.label(id);
            if !label.starts_with('\0') {
                slots[at] = label;
            }
        }
        // A reader refuses a command that makes more outputs than it names.
        if let Some(&id) = outputs.first().filter(|&&id| self.saved_slot(id).is_some()) {
            if let Def::Analysis(def) = self.c.def(id) {
                slots.resize(slots.len().max(def.output_count(self.c)), "");
            }
        }
        // `AlgoElement.getCmdOutputXML` writes every point of an intersection,
        // also one without a name.
        if let ("Intersect", [_, _], Some(&id)) = (name, inputs, outputs.first()) {
            let points = match self.c.def(id) {
                Def::IntersectLineConic(def) => def.output_count(self.c),
                Def::IntersectConics(_) => 4,
                _ => 0,
            };
            slots.resize(slots.len().max(points), "");
        }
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

fn frozen_copy_source<'a>(c: &'a Construction, id: Id, line: &'a str) -> Option<&'a str> {
    if !matches!(
        c.kind(id),
        Kind::Arc | Kind::Sector | Kind::Locus | Kind::List
    ) {
        return None;
    }
    let source = c.construction_source(id).or_else(|| {
        let (_, rhs) = script::split_comment(line).0.split_once('=')?;
        Some(rhs.trim())
    })?;
    script::has_frozen_copy(source).then_some(source)
}

fn saved_interval_list<'a>(c: &Construction, source: &'a str) -> std::borrow::Cow<'a, str> {
    let items = if source.contains("Function(") || source.contains("$functionInterval(") {
        script::split_list_literal(source)
    } else {
        None
    };
    let Some(items) = items else {
        return source.into();
    };
    let items = items
        .into_iter()
        .map(|item| {
            if let Some(args) = item.strip_prefix("$functionInterval(") {
                format!("Function({args}")
            } else {
                source::argument_condition(c, item).unwrap_or_else(|| item.to_owned())
            }
        })
        .collect::<Vec<_>>();
    format!("{{{}}}", items.join(", ")).into()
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

/// A parameter of a command as it stands in the file.
fn command_input(c: &Construction, source: &str) -> Result<String, ExportError> {
    if let Some(("$point" | "$vector", args)) = script::split_call(source) {
        return command_input(c, &format!("({})", args.join(", ")));
    }
    let source = syntax(source)?;
    let condition = source::argument_condition(c, source);
    let source = distribution_function_defaults(condition.as_deref().unwrap_or(source));
    Ok(source::literal_texts(&source).into_owned())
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
            return Err(failure(TOO_MANY_ITEMS));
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
                    '\0' => {
                        return Err(failure(
                            "a construction attribute contains an invalid XML character",
                        ));
                    }
                    // `XMLStringBuilder.appendEncoded` writes the null
                    // character so too, which stays refused here.
                    '\u{1}'..='\u{1f}' => {
                        self.buffer.push_str(&format!("&#x{:x};", u32::from(ch)));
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
    use geo_kernel::Value;

    #[test]
    fn an_out_of_range_conic_selection_reopens_and_recovers() {
        let lines = [
            "n = 1",
            "c = Circle((1, 2), 3)",
            "e = Ellipse((-2, 0), (2, 0), 3)",
            "l = {c, e}",
            "p = l(n)",
        ];
        let mut c = geo_kernel::script::load(&lines.join("\n")).unwrap();
        let index = c.id("n").unwrap();
        let selected = c.id("p").unwrap();
        assert_eq!(c.kind(selected), Kind::Conic);
        c.set_number(index, 3.0).unwrap();
        assert_eq!(c.kind(selected), Kind::ImplicitCurve);
        assert_eq!(c.value(selected), Value::Undefined);

        let outputs = ["n", "c", "e", "l", "p"].map(|label| [label.to_owned()]);
        let definitions = lines
            .iter()
            .zip(&outputs)
            .map(|(line, outputs)| Definition { line, outputs });
        let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
        let reopened = crate::import(&bytes).unwrap();
        assert!(reopened.skipped.is_empty(), "{:?}", reopened.skipped);
        assert!(reopened.mismatched.is_empty(), "{:?}", reopened.mismatched);
        let mut reopened = geo_kernel::script::load(&reopened.script.join("\n")).unwrap();
        let index = reopened.id("n").unwrap();
        let selected = reopened.id("p").unwrap();
        assert_eq!(reopened.kind(selected), Kind::ImplicitCurve);
        assert_eq!(reopened.value(selected), Value::Undefined);
        reopened.set_number(index, 2.0).unwrap();
        let conic = reopened.conic(selected).unwrap();
        assert_eq!(conic.ty, geo_kernel::ConicType::Ellipse);
        assert_eq!(conic.matrix, [5.0, 9.0, -45.0, 0.0, 0.0, 0.0]);
    }

    /// `ChartStyle.setBarImage` keeps the name of a bar picture without the
    /// picture and `ChartStyle.barXML` writes it back. The name can be one
    /// the writer would give a picture: a numbered path, a stable hash path
    /// or the path a fill had in its source file. It is reserved before any
    /// picture gets a path, so the pictures step aside, also the one written
    /// before the name, and no entry of the archive revives the name.
    #[test]
    fn a_missing_bar_picture_keeps_a_name_the_writer_gives_pictures() {
        use crate::properties::{SavedPart, SavedParts};
        use geo_kernel::kernel::chart_parts::PartStyle;
        use std::hash::{DefaultHasher, Hash, Hasher};
        use std::io::Read;
        use std::sync::Arc;

        let lines = [
            "bars = BarChart({1, 2, 3, 4, 5}, {2, 3, 4, 5, 6})",
            "k = Circle((0, 0), 2)",
        ];
        let c = geo_kernel::script::load(&lines.join("\n")).unwrap();
        let class = element_class(c.kind(c.id("bars").unwrap()));
        let picture = |shade: u8| {
            let bytes = geo_kernel::kernel::image::encode_png(1, 1, &[shade; 3]).unwrap();
            Arc::new(RasterAsset::decode(bytes).unwrap())
        };
        let (bar, tile) = (picture(1), picture(2));
        let stable_path = |asset: &RasterAsset, copy: &str| {
            let mut hasher = DefaultHasher::new();
            asset.bytes().hash(&mut hasher);
            let hash = hasher.finish();
            format!("images/geokernel-{hash:016x}{copy}.png")
        };
        let stable = stable_path(&bar, "");
        // In another letter case: a reader on some file systems finds it too.
        let numbered = "Images/Image1.PNG";
        let absent = [
            numbered,
            "tile.png",
            "geokernel-assets/1/scan.TIFF",
            stable.as_str(),
        ];
        let missing = |name: &str| SavedPart {
            style: PartStyle {
                missing_image: Some(name.to_owned()),
                ..Default::default()
            },
            image: None,
        };
        // The picture of the first bar is written before every name.
        let shown = SavedPart {
            style: PartStyle::default(),
            image: Some(bar.clone()),
        };
        let pictures = SavedParts::from([(1, shown)]);
        let mut parts = pictures.clone();
        parts.extend(
            (2_u32..)
                .zip(absent)
                .map(|(bar, name)| (bar, missing(name))),
        );

        let chart = |parts: &SavedParts| {
            let mut style = ObjectStyle::default();
            style.set_chart_parts(class, 5, parts);
            style
        };
        // The fill had the path `tile.png` in the file it came from.
        let filled = ObjectStyle {
            color: Some([0, 0, 0]),
            fill: Some(Box::new(Fill {
                pattern: Fill::IMAGE_PATTERN,
                image: Some(FillImage::Raster(tile.clone())),
                image_name: Some("tile.png".to_owned()),
                ..Fill::default()
            })),
            ..ObjectStyle::default()
        };
        let outputs = ["bars", "k"].map(|label| [label.to_owned()]);
        let export = |bars: &ObjectStyle, stable_raster_paths: bool| {
            let presentation = Presentation {
                object_styles: [("bars", bars), ("k", &filled)].into(),
                stable_raster_paths,
                ..Presentation::default()
            };
            let definitions = lines
                .iter()
                .zip(&outputs)
                .map(|(line, outputs)| Definition { line, outputs });
            ggb(&c, definitions, &presentation).unwrap()
        };
        let entry = |bytes: &[u8], name: &str| {
            let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
            let mut file = zip.by_name(name).ok()?;
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            Some(data)
        };
        let entries = |bytes: &[u8]| zip::ZipArchive::new(Cursor::new(bytes)).unwrap().len();
        let tag = |bar: u32, name: &str| {
            format!(r#"<tag key="barImage" barNumber="{bar}" value="{name}"/>"#)
        };

        let (with_names, without) = (chart(&parts), chart(&pictures));
        for stable_paths in [false, true] {
            let bytes = export(&with_names, stable_paths);
            let xml = archive::extract_xml(&bytes).unwrap().into_owned();
            // Every name is written once, as it was read, and has no entry.
            for (bar, name) in (2_u32..).zip(absent) {
                assert_eq!(xml.matches(&tag(bar, name)).count(), 1, "{name}: {xml}");
                assert_eq!(entry(&bytes, name), None, "{name}");
                assert_eq!(entry(&bytes, &name.to_ascii_lowercase()), None, "{name}");
            }
            assert_eq!(xml.matches(r#"key="barImage""#).count(), 5, "{xml}");
            // The pictures take the next free paths, in a fixed way.
            let (bar_path, tile_path) = if stable_paths {
                (stable_path(&bar, "-1"), stable_path(&tile, ""))
            } else {
                // `images/image1.png` is reserved, and so is `tile.png`.
                (
                    "images/image2.png".to_owned(),
                    "images/image3.png".to_owned(),
                )
            };
            assert!(xml.contains(&tag(1, &bar_path)), "{xml}");
            assert!(xml.contains(&format!(r#"image="{tile_path}""#)), "{xml}");
            assert_eq!(entry(&bytes, &bar_path).as_deref(), Some(bar.bytes()));
            assert_eq!(entry(&bytes, &tile_path).as_deref(), Some(tile.bytes()));
            // A name adds no entry to the archive.
            assert_eq!(entries(&bytes), entries(&export(&without, stable_paths)));
            // The same document is saved to the same paths again.
            let again = export(&with_names, stable_paths);
            assert_eq!(archive::extract_xml(&again).unwrap(), xml.as_str());

            // The file reads back as it was written: the picture of the
            // first bar, and the names of the others without a picture.
            let reopened = crate::import(&bytes).unwrap();
            assert!(reopened.skipped.is_empty(), "{:?}", reopened.skipped);
            let read = &reopened.object_styles["bars"];
            assert!(read.keeps_chart_parts(class, 5, &parts), "{xml}");
            assert!(!read.keeps_chart_parts(class, 5, &pictures), "{xml}");
            let read = read.preserved.as_deref().unwrap();
            let names: Vec<&str> = read.missing_chart_images().collect();
            assert_eq!(names, absent, "{xml}");
        }

        // Without the names the pictures have the paths they always had.
        let bytes = export(&without, false);
        let xml = archive::extract_xml(&bytes).unwrap().into_owned();
        assert!(xml.contains(&tag(1, "images/image1.png")), "{xml}");
        assert!(xml.contains(r#"image="tile.png""#), "{xml}");
        assert_eq!(entry(&bytes, "tile.png").as_deref(), Some(tile.bytes()));
        let bytes = export(&without, true);
        assert_eq!(entry(&bytes, &stable).as_deref(), Some(bar.bytes()));
    }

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
    fn layer_and_label_mode_follow_the_visual_tags_of_the_reference() {
        // `XMLBuilder.getXMLVisualTags`: no layer for a number with a
        // definition nor for a list of numbers, which is not drawable
        let lines = [
            "a = 2",
            "b = a + 1",
            "l = {1, 2}",
            "A = (1, 2)",
            "k = Circle((0, 0), 2)",
            "w = Angle(k)",
        ];
        let mut c = Construction::new();
        for line in lines {
            geo_kernel::script::exec(&mut c, line).unwrap();
        }
        let outputs: Vec<[String; 1]> = lines
            .iter()
            .map(|line| [line.split(' ').next().unwrap().to_owned()])
            .collect();
        let definitions: Vec<Definition> = lines
            .iter()
            .zip(&outputs)
            .map(|(line, outputs)| Definition { line, outputs })
            .collect();
        let bytes = ggb(&c, definitions, &Presentation::default()).unwrap();
        let xml = archive::extract_xml(&bytes).unwrap().into_owned();
        let element = |label: &str| {
            let start = xml.find(&format!("label=\"{label}\">")).unwrap();
            let end = start + xml[start..].find("</element>").unwrap();
            xml[start..end].to_owned()
        };
        assert!(element("A").contains("<layer "));
        assert!(!element("b").contains("<layer "));
        assert!(!element("b").contains("<labelMode "));
        assert!(!element("l").contains("<layer "));
        // The conic angle uses the default name and value mode.
        assert!(element("w").contains(r#"<labelMode val="1"/>"#));
        // Desktop 112919f. A typed decimal still has its expression
        // and omits the default label mode until SetValue consumes it.
        assert!(xml.contains(r#"<expression label="a" exp="2""#));
        assert!(!element("a").contains("<labelMode "));
        assert!(!element("a").contains("<layer "));
        assert!(element("A").contains(r#"<labelMode val="0"/>"#));
        // A new list still gets the factory point style, even if it is
        // made of numbers (saved-export-point-increments-001).
        assert!(element("l").contains(r#"<pointStyle val="0"/>"#));
    }

    #[test]
    fn a_function_on_an_interval_from_a_file_is_saved_as_its_command() {
        let line = "f = $functionInterval(x^2, 0, 8)";
        let mut c = Construction::new();
        geo_kernel::script::exec(&mut c, line).unwrap();
        let outputs = ["f".to_owned()];
        let bytes = ggb(
            &c,
            [Definition {
                line,
                outputs: &outputs,
            }],
            &Presentation::default(),
        )
        .unwrap();
        let xml = archive::extract_xml(&bytes).unwrap().into_owned();
        assert!(xml.contains("<command name=\"Function\">"), "{xml}");
        let reopened = crate::import(&bytes).unwrap();
        assert!(reopened
            .script
            .iter()
            .any(|line| line.contains("$functionInterval")));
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

    /// The file of a root command whose `slots` are its outputs, with `b`
    /// and the `reader` of its points.
    fn roots_file(b: &str, slots: &str, reader: (&str, &str, &str)) -> String {
        let (label, exp, kind) = reader;
        let points: String = slots
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|name| !name.is_empty())
            .map(|name| format!("<element type=\"point\" label=\"{name}\"/>\n"))
            .collect();
        format!(
            "<geogebra format=\"5.0\"><construction>\n\
             <element type=\"numeric\" label=\"b\"><value val=\"{b}\"/></element>\n\
             <expression label=\"f\" exp=\"f(x) = sin(x)\" type=\"function\"/>\n\
             <element type=\"function\" label=\"f\"/>\n\
             <command name=\"Roots\"><input a0=\"f\" a1=\"1\" a2=\"b\"/>\n\
             <output {slots}/></command>\n{points}\
             <expression label=\"{label}\" exp=\"{exp}\" type=\"{kind}\"/>\n\
             <element type=\"{kind}\" label=\"{label}\"/>\n\
             </construction></geogebra>"
        )
    }

    /// The line the reader has for the root command of `file`.
    fn roots_line(file: &[u8]) -> String {
        let imported = crate::import(file).unwrap();
        let line = imported.script.iter().find(|line| line.contains("Roots("));
        line.expect("the line of the root command").clone()
    }

    /// The kernel of the lines of a file, read as such.
    fn opened(lines: &[&str]) -> Construction {
        let mut c = Construction::new();
        c.set_file_labels(true);
        for line in lines {
            geo_kernel::script::exec(&mut c, line).unwrap();
        }
        c.end_file_slots();
        c
    }

    /// The saved outputs of the root command, and the file.
    fn saved_roots(c: &Construction, journal: &[(&str, Vec<String>)]) -> (String, Vec<u8>) {
        let definitions = journal
            .iter()
            .map(|(line, outputs)| Definition { line, outputs });
        let bytes = ggb(c, definitions, &Presentation::default()).unwrap();
        let xml = archive::extract_xml(&bytes).unwrap().into_owned();
        let output = xml
            .split_once("<command name=\"Roots\">")
            .and_then(|(_, rest)| rest.lines().find(|line| line.starts_with("<output ")))
            .unwrap_or_else(|| panic!("{xml}"));
        (output.to_owned(), bytes)
    }

    fn root_points(c: &Construction) -> usize {
        c.ids()
            .filter(|&id| matches!(c.def(id), Def::Analysis(def) if def.removable_slot().is_some()))
            .count()
    }

    /// Desktop 112919f, measured: `P=(1,1)`, `k=2`, `b=10`, `f(x)=sin(x)`,
    /// `{A,B,C}=Roots(f,1,b)`, `n=x(B)`, `SetValue(b,2)`, save and open give
    /// `a0="" a1="B" a2=""`, and the opened file is saved with the same three
    /// attributes. `AlgoRootsPolynomial.setLabels` makes a point for each
    /// label of the line, the empty ones too, and
    /// `AlgoElement.getCmdOutputXML` writes one attribute for each output.
    /// The reader made no point for the last slot behind an empty first one,
    /// so that the file was saved as `a0="" a1="B"`.
    #[test]
    fn a_vacant_last_slot_behind_an_empty_first_slot_is_saved_again() {
        const SAVED: &str = r#"<output a0="" a1="B" a2=""/>"#;
        let reader = ("n", "x(B)", "numeric");
        let mut file = roots_file("2", r#"a0="" a1="B" a2="""#, reader).into_bytes();
        // Saved and opened again and again: the last slot stays.
        for round in 0..3 {
            let line = roots_line(&file);
            assert!(line.starts_with("{, B, } = Roots("), "{round}: {line}");
            let c = opened(&["b = 2", "f(x) = sin(x)", line.as_str(), "n = x(B)"]);
            // The hidden first point, `B` and the point of the last slot.
            assert_eq!(root_points(&c), 3, "{round}");
            assert_eq!(c.value(c.id("B").unwrap()), Value::Undefined, "{round}");
            let journal = [
                ("b = 2", vec!["b".to_owned()]),
                ("f(x) = sin(x)", vec!["f".to_owned()]),
                (line.as_str(), vec!["B".to_owned()]),
                ("n = x(B)", vec!["n".to_owned()]),
            ];
            let (output, bytes) = saved_roots(&c, &journal);
            assert_eq!(output, SAVED, "{round}");
            file = bytes;
        }
    }

    /// Desktop 112919f, the next recorded step: `SetValue(b,4)` after the
    /// reload is saved as `a0="A" a1="B" a2=""`. The first root labels the
    /// hidden point of the first slot, `B` stays for `n`, and the point of
    /// the last slot is written without a name.
    #[test]
    fn a_vacant_last_slot_is_saved_behind_the_first_root_that_returned() {
        let reader = ("n", "x(B)", "numeric");
        let file = roots_file("2", r#"a0="" a1="B" a2="""#, reader);
        let line = roots_line(file.as_bytes());
        let mut c = opened(&["b = 2", "f(x) = sin(x)", line.as_str(), "n = x(B)"]);
        let mut groups = geo_kernel::script::BoundaryOutputs::default();
        groups.record(&c, &line, c.id("B").unwrap(), 1);
        let b = c.id("b").unwrap();
        c.set_number(b, 4.0).unwrap();
        groups.grow(&mut c, b, |_, _, _| {});
        let Some(Value::Point { x, .. }) = c.id("A").map(|id| c.value(id)) else {
            panic!("the first root has no point");
        };
        // Desktop 112919f, b = 4 after opening with b = 2. At b = 10
        // the search uses different samples and returns 3.141592653612576.
        assert!((x - 3.1415928959590937).abs() < 1e-9, "{x}");
        assert_eq!(root_points(&c), 3);
        // One command of the file: the first point and `B` are its outputs.
        let journal = [
            ("b = 4", vec!["b".to_owned()]),
            ("f(x) = sin(x)", vec!["f".to_owned()]),
            (line.as_str(), vec!["A".to_owned(), "B".to_owned()]),
            ("n = x(B)", vec!["n".to_owned()]),
        ];
        let (output, _) = saved_roots(&c, &journal);
        assert_eq!(output, r#"<output a0="A" a1="B" a2=""/>"#);
    }

    /// The files that end with a name are read and saved as before: `C` read
    /// by `n = x(C)`, and `B` and `C` read by `Q = (x(B), x(C))`. Their
    /// commands get no point for a slot that the file does not have.
    #[test]
    fn an_empty_first_slot_before_a_named_last_one_is_saved_as_before() {
        for (slots, reader, labels) in [
            (
                r#"a0="" a1="" a2="C""#,
                ("n", "x(C)", "numeric"),
                &["C"][..],
            ),
            (
                r#"a0="" a1="B" a2="C""#,
                ("Q", "(x(B), x(C))", "point"),
                &["B", "C"],
            ),
        ] {
            let file = roots_file("2", slots, reader);
            let line = roots_line(file.as_bytes());
            let read = format!("{} = {}", reader.0, reader.1);
            let c = opened(&["b = 2", "f(x) = sin(x)", line.as_str(), read.as_str()]);
            assert_eq!(root_points(&c), 3, "{slots}");
            let journal = [
                ("b = 2", vec!["b".to_owned()]),
                ("f(x) = sin(x)", vec!["f".to_owned()]),
                (
                    line.as_str(),
                    labels.iter().map(|&label| label.to_owned()).collect(),
                ),
                (read.as_str(), vec![reader.0.to_owned()]),
            ];
            let (output, _) = saved_roots(&c, &journal);
            assert_eq!(output, format!("<output {slots}/>"), "{slots}");
        }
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
