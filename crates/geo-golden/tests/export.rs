//! The same live Rust constructions go to the importer and to the headless
//! reference reader. The Java test builds no goldens and checks every label.

use geo_app_core::workbench::{FileView, Workbench};
use geo_golden::compare::{compare_construction_object, numbers_agree};
use geo_golden::model::{expected_from_json, load_all, Expected, ExpectedData, Step};
use geo_golden::repo_root;
use geo_kernel::algo::path::PathDef;
use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};
use geo_kernel::kernel::text::TextPosition;
use geo_kernel::kernel::DrawingStyle;
use geo_kernel::script::saved::Property;
use geo_kernel::{Construction, Def, Id, Kind};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[path = "export/anchors.rs"]
mod anchors;
#[path = "export/chart_parts.rs"]
mod chart_parts;
#[path = "export/frequency.rs"]
mod frequency;
#[path = "export/frozen.rs"]
mod frozen;
#[path = "export/options.rs"]
mod options;
#[path = "export/reopen.rs"]
mod reopen;
#[path = "export/resaved.rs"]
mod resaved;
#[path = "export/toolbars.rs"]
mod toolbars;
#[path = "export/views.rs"]
mod views;
#[path = "export/window.rs"]
mod window;

// Existing Java goldens, with an explicit step where the reloaded state matters.
const GOLDEN_CASES: &[(&str, usize)] = &[
    ("algebralogic-logic-019", 0),
    ("algebralogic-logic-024", 0),
    ("algebralogic-sides-001", 0),
    ("angle-conic-001", 0),
    ("angle-lines-012", 0),
    ("angle-numeric-001", 0),
    ("arcs-points-001", 1),
    ("charts-barchart-001", 0),
    ("charts-piechart-001", 0),
    // Definition texts of commands, after a change and a reload.
    ("commandtexts-arclists-001", 2),
    ("commandtexts-brackets-001", 2),
    ("commandtexts-complexroot-001", 2),
    ("commandtexts-derivatives-001", 2),
    ("commandtexts-distributions-001", 2),
    ("commandtexts-gamma-001", 2),
    ("commandtexts-lists-001", 2),
    ("commandtexts-numbers-001", 2),
    ("commandtexts-tangents-001", 2),
    ("commandtexts-vectors-001", 2),
    // Edited lists and separate points, including a second XML read.
    ("coordstats-lists-001", 7),
    ("coordstats-lists-008", 8),
    ("coordstats-lists-015", 7),
    ("coordstats-lists-022", 8),
    ("coordstats-lists-029", 7),
    ("coordstats-lists-036", 8),
    ("coordstats-separate-001", 6),
    ("coordstats-separate-006", 6),
    ("coordstats-separate-011", 6),
    ("coordstats-separate-016", 6),
    ("coordstats-computed-001", 4),
    ("coordstats-computed-010", 4),
    ("coordstats-computed-019", 4),
    ("coordstats-computed-024", 4),
    ("coordstats-complexargs-002", 7),
    ("coordstats-vectorargs-003", 6),
    ("coordstats-vectorargs-009", 8),
    ("coordstats-vectorargs-015", 7),
    ("coordstats-vectorargs-021", 2),
    ("coordstats-operands-005", 7),
    ("coordstats-operands-023", 8),
    ("coordstats-factors-001", 0),
    ("coordstats-factors-002", 4),
    ("coordstats-factors-013", 5),
    ("coordstats-factors-027", 8),
    ("coordstats-factors-033", 8),
    ("coordstats-factors-041", 7),
    ("expr-apply-001", 1),
    ("keptvalues-pointgrowth-004", 3),
    ("export-geometry-001", 0),
    ("export-transforms-001", 0),
    ("export-conics-001", 0),
    ("export-paths-001", 3),
    ("export-curve-001", 0),
    // Free numbers outside the interval the reference gives a new slider.
    ("export-numbers-001", 0),
    ("export-sliders-001", 0),
    // Sliders set outside the interval the reference gives a shown number.
    ("export-sliders-002", 2),
    ("export-texts-001", 0),
    ("funcanalysis-curvatureupstream-002", 0),
    ("functionvariable-conditions-001", 0),
    ("functionvariable-derivatives-001", 2),
    ("functionvariable-hidesobject-001", 1),
    ("functionvariable-reload-001", 5),
    ("functionvariable-reloadseveral-001", 2),
    ("functionvariable-sequences-001", 2),
    // A polygon union with its points and edges, after the file round trip
    // of the case (step 5) while every output is defined.
    ("geomclip-union-007", 5),
    ("georestintersect-affine-002", 0),
    ("georestintersect-growth-001", 2),
    ("georestintersect-pathcurve-001", 0),
    ("georestsmall-dilatecurve-001", 2),
    ("georestsmall-matrixcurve-001", 0),
    ("implicit-equations-001", 0),
    ("implicit-equations-003", 2),
    ("lists-objects-001", 0),
    ("locus-slider-001", 0),
    ("polygonangles-growth-001", 5),
    // Root commands with empty output slots, and two whose roots returned.
    ("rootgrowth-freedtail-001", 2),
    ("rootgrowth-freedread-002", 2),
    ("rootgrowth-freedback-006", 5),
    ("rootgrowth-freedback-007", 7),
    ("rigidzero-points-001", 2),
    ("optimizerreview-reload-001", 1),
    ("optimizerreview-roundtrip-001", 4),
    ("optimizerreview-redefine-001", 2),
    ("optimizerreview-redefine-002", 1),
    ("optimizerreview-forms-001", 1),
    ("optimizerreview-forms-002", 0),
    ("paths-chain-001", 1),
    ("polygon-polyline-001", 0),
    ("polygon-regular-001", 0),
    // Pen strokes: cubic pieces, breaks and a lone point.
    ("stroke-breaks-001", 0),
    ("stroke-literals-002", 0),
    ("stroke-points-010", 0),
    ("stroke-points-004", 0),
    ("redefine-assignment-001", 2),
    ("redefine-assignment-015", 3),
    ("textobjects-dynamic-001", 1),
    ("vector-chain-001", 0),
    ("points-infinityedit-003", 2),
];

const SAVED_CASES: &[&str] = &[
    "saved-controls-002.xml",
    "saved-curve-branch-001.xml",
    "saved-curve-intersections-001.xml",
    "saved-curve-intersections-002.xml",
    "saved-paths-002.xml",
    "saved-slope-arrows-001.xml",
    "saved-export-fixed-segment-001.xml",
    "saved-implicit-001.xml",
    "saved-images-001.ggb",
    "saved-images-002.ggb",
    "saved-object-scripts-001.xml",
    "saved-slider-bounds-001.xml",
    "saved-strokes-001.xml",
    "saved-texts-001.ggb",
    "saved-datafunction-001.xml",
    "saved-turtle-001.xml",
    "saved-fill-image-001.ggb",
    "saved-text-equations-001.xml",
    "saved-projective-001.xml",
    "saved-projectiveoverflow-001.xml",
    // Presentation properties per kind, set by the reference application.
    "saved-styles-001.xml",
    "saved-styles-002.xml",
    "saved-styles-003.xml",
    "saved-styles-004.xml",
    "saved-styles-005.xml",
    "saved-styles-006.xml",
    "saved-styles-007.xml",
    "saved-input-box-001.xml",
    "saved-input-rounding-001.xml",
    "saved-canvas-sector-001.xml",
    "saved-styles-008.ggb",
    "saved-element-properties-001.xml",
    "saved-element-properties-002.xml",
    "saved-element-properties-003.xml",
    "saved-element-properties-004.xml",
    "saved-element-properties-005.xml",
    "saved-element-properties-extra-001.xml",
    // Class defaults: a function saved without a `<fixed>` tag.
    "saved-class-defaults-002.xml",
    // The defaults of the core classes, saved by the reference application.
    "saved-class-defaults-001.xml",
    "saved-element-raster-properties-001.ggb",
    // Styled objects that are undefined in the saved state.
    "saved-styles-009.xml",
    "saved-styles-010.xml",
    "saved-styles-011.xml",
    // Dynamic colour channels, a step and a speed over objects that are
    // undefined in the saved state.
    "saved-styles-012.xml",
    // Pen strokes with presentation properties.
    "saved-styles-013.xml",
    "saved-export-limits-001.xml",
    "saved-export-limits-002.xml",
    "saved-export-limits-003.ggb",
    "saved-export-limits-004.xml",
    // Angle sliders: degree ends and increments as the reference saves them.
    "saved-angle-slider-001.xml",
    "saved-angle-slider-002.xml",
    "saved-angle-slider-003.xml",
];

#[test]
fn a_curve_with_a_free_parameter_and_its_coordinate_reopen() {
    let wb = Workbench::from_script("f: (cos(t), sin(t + 1))\ng = x(f)").unwrap();
    let (_, reopened) = round_trip("parametric", &wb, None);
    let c = reopened.construction();
    let curve = c.id("f").unwrap();
    assert_eq!(c.curve_parameter(curve), Some("t"));
    let g = c.id("g").unwrap();
    assert!(numbers_agree(
        c.function_value(g, -1.0).unwrap(),
        1.0_f64.cos()
    ));
}

#[test]
fn a_conditional_conic_reopens_with_its_line_branch() {
    let wb =
        Workbench::from_script("n = 1\nl: 2x - 3y = 6\ne: x^2 + 4y^2 = 4\ng = If(n > 0, l, e)")
            .unwrap();
    let (_, mut reopened) = round_trip("conditional-conic", &wb, None);
    let g = reopened.construction().id("g").unwrap();
    let n = reopened.construction().id("n").unwrap();
    assert_eq!(
        reopened.construction().conic(g).unwrap().ty,
        geo_kernel::ConicType::DoubleLine
    );
    assert!(reopened.set_number(n, -1.0));
    assert_eq!(
        reopened.construction().conic(g).unwrap().ty,
        geo_kernel::ConicType::Ellipse
    );
}

const STYLED_FILE: &[u8] = br#"<geogebra format="5.0">
  <euclidianView>
    <size width="720" height="640"/>
    <coordSystem xZero="377.5" yZero="296" scale="70" yscale="43.25"/>
    <evSettings axes="false" grid="true"/>
    <axis id="0" show="true"/>
  </euclidianView>
  <kernel><significantfigures val="6"/><angleUnit val="radiant"/></kernel>
  <construction>
    <element type="point" label="A">
      <coords x="2" y="3" z="1"/>
      <layer val="7"/>
      <labelOffset x="-5" y="6"/>
      <show object="false" label="false"/>
    </element>
    <element type="point" label="B"><coords x="4" y="1" z="1"/></element>
    <command name="Line"><input a0="A" a1="B"/><output a0="g"/></command>
    <element type="line" label="g">
      <objColor r="123" g="45" b="67" alpha="0"/>
      <lineStyle thickness="7" type="10"/>
      <labelMode val="3"/>
      <caption val="A caption"/>
      <labelOffset x="9" y="-12"/>
    </element>
    <element type="numeric" label="a">
      <value val="2"/>
      <slider min="0" max="5" x="20" y="40" width="100" horizontal="true" absoluteScreenLocation="true"/>
      <animation step="0.125" speed="2.5" type="2" playing="false"/>
    </element>
  </construction>
</geogebra>"#;

const IMPLICIT_MATRIX_FILE: &[u8] = br#"<geogebra format="5.0">
  <construction>
    <element type="implicitpoly" label="c">
      <userinput show="false"/>
      <coefficients rep="array" data="[[-1,0,0,1],[0,0,0,0],[0,0,0,0],[1,0,0,0]]"/>
    </element>
  </construction>
</geogebra>"#;

fn labelled(c: &Construction) -> BTreeMap<&str, Id> {
    c.ids()
        .filter_map(|id| {
            let label = c.label(id);
            (!label.starts_with('\0')).then_some((label, id))
        })
        .collect()
}

/// Where a document comes from.
enum Origin {
    /// A script of the golden corpus, replayed.
    Script,
    /// A file the reference application reads without reporting anything.
    File(Vec<u8>),
    /// A hand-written file with tags the reference application does not
    /// write, which may make the reader report a problem and read on. A file
    /// at which the reader gives up is refused by the import and left out.
    Hand { source: Vec<u8> },
}

/// A document to export: its name, the live workbench, the view of a golden
/// case, and where it comes from.
type Case = (String, Workbench, Option<FileView>, Origin);

/// Hand-written files: `<name>.xml`.
fn hand_written() -> Vec<(String, Vec<u8>)> {
    let dir = repo_root().join("crates/geo-golden/tests/fixtures/export");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".xml"))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|file| {
            let stem = file.strip_suffix(".xml").unwrap();
            (format!("hand-{stem}"), fs::read(dir.join(&file)).unwrap())
        })
        .collect()
}

fn corpus() -> Vec<Case> {
    let mut cases: BTreeMap<_, _> = load_all(&repo_root())
        .unwrap()
        .into_iter()
        .map(|case| (case.id.clone(), case))
        .collect();
    let mut out = Vec::new();
    for &(name, step) in GOLDEN_CASES {
        let case = cases
            .remove(name)
            .unwrap_or_else(|| panic!("missing {name}"));
        let mut wb = Workbench::from_script(&case.script.join("\n"))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        for action in &case.steps[..=step] {
            match action {
                Step::Initial => {}
                Step::Move { label, x, y, .. } => {
                    let id = wb.construction().id(label).unwrap();
                    wb.move_point(id, *x, *y);
                }
                Step::SetNumber { label, value, .. } => {
                    let id = wb.construction().id(label).unwrap();
                    wb.set_number(id, *value);
                }
                Step::Add { line } | Step::Redefine { line } | Step::Run { line, .. } => {
                    wb.run_line(line).unwrap()
                }
                Step::ReloadGgb => {
                    let bytes = wb.export_ggb(None).unwrap();
                    wb.load_for_export(&bytes, name).unwrap();
                }
                Step::Undo => assert!(wb.undo(), "{name}: cannot undo"),
                Step::Redo => assert!(wb.redo(), "{name}: cannot redo"),
                Step::Delete { label, .. } => {
                    let id = wb.construction().id(label).unwrap();
                    assert!(wb.delete(id), "{name}: cannot delete {label}");
                }
                Step::Reject { .. }
                | Step::SetSliderBounds { .. }
                | Step::OutlyingIntersections { .. }
                | Step::SliderAnimation { .. }
                | Step::Append { .. }
                | Step::AnchorText { .. }
                | Step::SetScript { .. }
                | Step::SymbolicInput { .. }
                | Step::Click { .. }
                | Step::DragEnd { .. }
                | Step::EditorKey { .. }
                | Step::EditorSubmit { .. }
                | Step::Look { .. }
                | Step::Animation { .. }
                | Step::Reload => {
                    panic!("{name}: unexpected step")
                }
                Step::Animate { frames, fps } => {
                    let fps =
                        fps.unwrap_or(geo_kernel::kernel::animation::MAX_ANIMATION_FRAME_RATE);
                    for _ in 0..*frames {
                        wb.animate(fps);
                    }
                }
            }
        }
        let c = wb.construction();
        for (label, expected) in &case.snapshots[step] {
            compare_construction_object(expected, c, c.id(label).unwrap())
                .unwrap_or_else(|why| panic!("{name} #{step} {label}: {why}"));
        }
        let view = case.view.map(|[xmin, xmax, ymin, ymax, sx, sy]| FileView {
            size: [
                ((xmax - xmin) * sx).round() as u32,
                ((ymax - ymin) * sy).round() as u32,
            ],
            origin: [-xmin * sx, ymax * sy],
            scale: [sx, sy],
            ..FileView::default()
        });
        out.push((name.into(), wb, view, Origin::Script));
    }
    for &file in SAVED_CASES {
        let mut wb = Workbench::default();
        let bytes = fs::read(repo_root().join("golden/ggb/saved").join(file)).unwrap();
        wb.load_for_export(&bytes, file).unwrap();
        let name = file.split_once('.').unwrap().0;
        out.push((name.into(), wb, None, Origin::File(bytes)));
    }
    for (name, source) in hand_written() {
        let mut wb = Workbench::default();
        if wb.load_for_export(&source, &name).is_err() {
            continue;
        }
        out.push((name, wb, None, Origin::Hand { source }));
    }
    out.push((
        "live-fixed-segment".into(),
        Workbench::from_script("A = (1, 1)\ns = Segment(A, 4)").unwrap(),
        None,
        Origin::Script,
    ));
    let mut styled = Workbench::default();
    styled.load_for_export(STYLED_FILE, "styled").unwrap();
    out.push((
        "styled".into(),
        styled,
        None,
        Origin::File(STYLED_FILE.to_vec()),
    ));
    let mut matrix = Workbench::default();
    matrix
        .load_for_export(IMPLICIT_MATRIX_FILE, "implicit-matrix")
        .unwrap();
    assert_eq!(
        matrix
            .construction()
            .implicit_degree(matrix.construction().id("c").unwrap()),
        Some(3)
    );
    out.push((
        "implicit-matrix".into(),
        matrix,
        None,
        Origin::File(IMPLICIT_MATRIX_FILE.to_vec()),
    ));
    out
}

fn round_trip(name: &str, wb: &Workbench, view: Option<FileView>) -> (Vec<u8>, Workbench) {
    let bytes = wb
        .export_ggb(view)
        .unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut again = Workbench::default();
    again.load_for_export(&bytes, name).unwrap();
    let original = wb.construction();
    let restored = again.construction();
    for (label, id) in labelled(original) {
        let new_id = restored
            .id(label)
            .unwrap_or_else(|| panic!("{name}: missing {label}"));
        assert_eq!(original.kind(id), restored.kind(new_id), "{name}: {label}");
        assert_eq!(
            original.drawing_style(id),
            restored.drawing_style(new_id),
            "{name}: {label}"
        );
        assert_eq!(
            original.equation_form(id),
            restored.equation_form(new_id),
            "{name}: {label}"
        );
        assert_eq!(
            original.angle_style(id),
            restored.angle_style(new_id),
            "{name}: {label}"
        );
        assert_eq!(
            original.slider_bounds(id),
            restored.slider_bounds(new_id),
            "{name}: {label}"
        );
        assert_eq!(
            original.object_scripts(label),
            restored.object_scripts(label),
            "{name}: {label}"
        );
        assert_eq!(
            original.control(id),
            restored.control(new_id),
            "{name}: {label}"
        );
        assert_eq!(original.text(id), restored.text(new_id), "{name}: {label}");
        if original.kind(id) == Kind::List
            && !matches!(original.value(id), geo_kernel::Value::List { len: 1.. })
        {
            assert_eq!(
                original.list_type(id).and_then(Kind::list_type_name),
                restored.list_type(new_id).and_then(Kind::list_type_name),
                "{name}: {label} empty list class"
            );
        }
        if let Some(mut text) = original.text_presentation(id) {
            let resolve = |point| restored.id(original.label(point)).unwrap();
            text.position = match text.position {
                TextPosition::Point(point) => TextPosition::Point(resolve(point)),
                TextPosition::ScreenPoint(point) => TextPosition::ScreenPoint(resolve(point)),
                other => other,
            };
            assert_eq!(
                Some(text),
                restored.text_presentation(new_id),
                "{name}: {label}"
            );
        }
        // The reference reader hides a free number or angle without
        // bounds, whether its file had a hidden show tag or no tag.
        let hidden_free_number = original.def(id).free_scalar().is_some()
            && original.slider_bounds(id).iter().all(Option::is_none)
            && !again.is_visible(new_id);
        assert!(
            wb.is_visible(id) == again.is_visible(new_id) || hidden_free_number,
            "{name}: {label}"
        );
        assert_eq!(
            wb.label_offset(id),
            again.label_offset(new_id),
            "{name}: {label}"
        );
        if let Some(image) = original.image(id) {
            let reloaded = restored.image(new_id).unwrap();
            assert_eq!(
                image.asset.bytes(),
                reloaded.asset.bytes(),
                "{name}: {label}"
            );
        }
        match original.kind(id) {
            Kind::Image | Kind::Button | Kind::InputBox => {
                assert_eq!(
                    special(original, id),
                    special(restored, new_id),
                    "{name}: {label}"
                );
            }
            _ => {}
        }
    }
    assert_eq!(labelled(original).len(), labelled(restored).len(), "{name}");
    // What the document holds from its file is read back from its export.
    let (before, after) = (
        wb.export_presentation(view),
        again.export_presentation(view),
    );
    if !before.object_styles.is_empty() {
        for (label, style) in &before.object_styles {
            let mut expected = (*style).clone();
            if let Some(after) = after.object_styles.get(label) {
                let id = original.id(label).unwrap();
                let kind = original.kind(id);
                // The reference writes these defaults even when the file left
                // them implicit. Keep checking every non-default style value.
                if let Some(line) = expected
                    .line
                    .as_mut()
                    .filter(|line| line.thickness.is_some())
                {
                    line.hidden_kind
                        .get_or_insert(if kind == Kind::Angle { 2 } else { 1 });
                }
                if kind == Kind::List {
                    expected.point_style.get_or_insert(0);
                }
                if expected.animation.is_none()
                    && matches!(original.def(id), Def::Number(_))
                    && !expected.literal_expression
                    && original.construction_source(id).is_none()
                    && original
                        .slider_bound_sources(id)
                        .iter()
                        .all(Option::is_none)
                    && expected.slider.is_none()
                {
                    expected.animation = Some(Box::new(geo_import::export::SliderAnimation {
                        step: None,
                        speed: None,
                        mode: 0,
                        playing: false,
                    }));
                }
                if expected.animation.is_none() && kind == Kind::Point {
                    if let Some(animation) = after.animation.as_ref().filter(|animation| {
                        animation.mode == 1
                            && !animation.playing
                            && animation.speed.is_none()
                            && matches!(animation.step.as_deref(), Some("0.1" | "1"))
                    }) {
                        expected.animation = Some(animation.clone());
                    }
                }
                if expected.literal_expression && kind == Kind::Number {
                    expected.label_mode = expected.label_mode.filter(|&mode| mode != 1);
                }
            }
            // By their text: a width read as NaN equals itself here.
            assert_eq!(
                format!("{:?}", Some(expected)),
                format!("{:?}", after.object_styles.get(label)),
                "{name}: {label}"
            );
        }
        assert_eq!(
            before.object_styles.len(),
            after.object_styles.len(),
            "{name}"
        );
        assert_eq!(before.slider_animation, after.slider_animation, "{name}");
        assert_eq!(before.conditions, after.conditions, "{name}");
        assert_eq!(before.label_offsets, after.label_offsets, "{name}");
    }
    assert_eq!(
        again.file_view(),
        Some(view.or(wb.file_view()).unwrap_or_default()),
        "{name}"
    );
    (bytes, again)
}

#[test]
fn function_equations_and_conic_cell_copies_reopen_as_conics() {
    let wb = Workbench::from_script("f(x,y) = xx + y\nB20: f(x,y) = 0\nD20 = B20").unwrap();
    let (_, reopened) = round_trip("conic equation and cell copy", &wb, None);
    let c = reopened.construction();
    for label in ["B20", "D20"] {
        let conic = c.conic(c.id(label).unwrap()).unwrap();
        assert_eq!(conic.matrix, [1.0, 0.0, 0.0, 0.0, 0.0, 0.5]);
    }
}

#[test]
fn live_geometry_keeps_command_inputs_when_the_journal_definition_is_unavailable() {
    let wb = Workbench::from_script(
        "A = (1, 2)\nB = (4, 3)\nC = (3, 5)\nm = Midpoint(A, B)\n\
         s = Segment(A, m)\nr = Ray(B, m)\np = PolyLine(A, C, m)",
    )
    .unwrap();
    let exported = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&exported).unwrap();
    assert!(
        xml.contains("<command name=\"Midpoint\">\n<input a0=\"A\" a1=\"B\"/>\n<output a0=\"m\"/>")
    );
    for label in ["m", "s", "r", "p"] {
        let independent = wb
            .export_ggb_without_definition(None, label)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        assert_eq!(independent, exported, "{label}");
    }
}

#[test]
fn native_polyline_export_checks_the_argument_limit() {
    use geo_import::export::{ggb, Definition, Presentation};
    use geo_kernel::algo::polygon::PolygonDef;

    let mut c = Construction::new();
    let a = c.add("A", Def::FreePoint { x: 1.0, y: 2.0 }).unwrap();
    let b = c.add("B", Def::FreePoint { x: 4.0, y: 3.0 }).unwrap();
    let points: Vec<_> = [a, b].into_iter().cycle().take(10_001).collect();
    c.add_with_list("p", &points, |ids| Def::Polygon(PolygonDef::PolyLine(ids)))
        .unwrap();
    let definitions = [
        Definition {
            line: "A = (1, 2)",
            outputs: &["A".into()],
        },
        Definition {
            line: "B = (4, 3)",
            outputs: &["B".into()],
        },
        Definition {
            line: "p = $unlisted()",
            outputs: &["p".into()],
        },
    ];
    assert_eq!(
        ggb(&c, definitions, &Presentation::default())
            .unwrap_err()
            .to_string(),
        "command exceeds the import argument limit"
    );
}

#[test]
fn native_fixed_segment_checks_the_generated_circle_attribute_limit() {
    use geo_import::export::{ggb, Definition, Presentation};
    use geo_kernel::algo::polygon::Count;

    let mut c = Construction::new();
    let label = "A".repeat(geo_import::xml::MAX_ATTRIBUTE_BYTES);
    let start = c.add(&label, Def::FreePoint { x: 1.0, y: 1.0 }).unwrap();
    let endpoint = c
        .add(
            "B",
            Def::Path(PathDef::FixedEndpoint {
                start,
                length: Count::Literal(4.0),
            }),
        )
        .unwrap();
    c.add("s", Def::Segment(start, endpoint)).unwrap();
    let definitions = [
        Definition {
            line: "A = (1, 1)",
            outputs: &[label],
        },
        Definition {
            line: "s = $unlisted()",
            outputs: &["B".into(), "s".into()],
        },
    ];
    assert_eq!(
        ggb(&c, definitions, &Presentation::default())
            .unwrap_err()
            .to_string(),
        "fixed segment circle exceeds the import attribute size limit"
    );
}

#[test]
fn a_fixed_segment_saves_its_endpoint_as_a_point_on_an_inline_circle() {
    let wb = Workbench::from_script("A = (1, 1)\ns = Segment(A, 4)").unwrap();
    let exported = wb.export_ggb_without_definition(None, "s").unwrap();
    let xml = geo_import::archive::extract_xml(&exported).unwrap();
    assert!(
        xml.contains("<command name=\"Point\">\n<input a0=\"Circle[A, 4]\"/>\n<output a0=\"B\"/>"),
        "{xml}"
    );
    assert!(
        xml.contains("<command name=\"Segment\">\n<input a0=\"A\" a1=\"B\"/>\n<output a0=\"s\"/>"),
        "{xml}"
    );
    let mut again = Workbench::default();
    again.load_for_export(&exported, "fixed segment").unwrap();
    let c = wb.construction();
    let restored = again.construction();
    for label in ["B", "s"] {
        assert_eq!(
            restored.value(restored.id(label).unwrap()),
            c.value(c.id(label).unwrap())
        );
    }
}

#[test]
fn a_polygon_union_saves_its_outputs_and_reads_back_in_any_state() {
    let mut wb = Workbench::from_script(
        "A = (0, 0)\nB = (6, 0)\nC = (6, 5)\nD = (0, 5)\np = Polygon(A, B, C, D)\n\
         E = (3, 2)\nF = (8, 2)\nG = (8, 7)\nH = (3, 7)\nq = Polygon(E, F, G, H)\nu = Union(p, q)",
    )
    .unwrap();
    // `AlgoPolygonOperation.getCmdOutputXML`: the sizes of the three output
    // kinds, then the outputs
    let exported = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&exported).unwrap();
    assert!(
        xml.contains(
            "<command name=\"Union\">\n<input a0=\"p\" a1=\"q\"/>\n<outputSizes val=\"1,8,8\"/>\n\
             <output a0=\"u_{1}\" a1=\"I\" a2=\"J\" a3=\"K\" a4=\"L\" a5=\"M\" a6=\"N\" a7=\"O\" \
             a8=\"P\" a9=\"i\" a10=\"j\" a11=\"k\" a12=\"l\" a13=\"m\" a14=\"n\" a15=\"r\" a16=\"s\"/>\n\
             </command>\n"
        ),
        "{xml}"
    );
    let round_trip = |wb: &Workbench| {
        let exported = wb.export_ggb(None).unwrap();
        let mut again = Workbench::default();
        again.load_for_export(&exported, "union").unwrap();
        let (c, restored) = (wb.construction(), again.construction());
        let labels: Vec<_> = c
            .ids()
            .map(|id| c.label(id).to_owned())
            .filter(|label| !label.starts_with('\0'))
            .collect();
        assert_eq!(labels.len(), 35);
        for label in &labels {
            assert_eq!(
                restored.value(restored.id(label).unwrap()),
                c.value(c.id(label).unwrap()),
                "{label}"
            );
        }
    };
    round_trip(&wb);
    // the second square moves inside the first: eight outputs are undefined
    // and keep their labels, which the file keeps as slots
    let inside = [
        ("E", 1.0, 1.0),
        ("F", 5.0, 1.0),
        ("G", 5.0, 4.0),
        ("H", 1.0, 4.0),
    ];
    for &(label, x, y) in &inside {
        wb.move_point(wb.construction().id(label).unwrap(), x, y);
    }
    assert_eq!(
        wb.construction().value(wb.construction().id("M").unwrap()),
        geo_kernel::Value::Undefined
    );
    round_trip(&wb);
    for &(label, x, y) in &[
        ("E", 3.0, 2.0),
        ("F", 8.0, 2.0),
        ("G", 8.0, 7.0),
        ("H", 3.0, 7.0),
    ] {
        wb.move_point(wb.construction().id(label).unwrap(), x, y);
    }
    round_trip(&wb);
    assert_ne!(
        wb.construction().value(wb.construction().id("M").unwrap()),
        geo_kernel::Value::Undefined
    );
}

#[test]
fn live_expression_definitions_survive_redefinition_and_undo() {
    let mut wb = Workbench::from_script("a = 2\nf(x) = a x\nL = {a, f(3)}").unwrap();
    let compare = |wb: &Workbench, expression| {
        let export = wb.export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&export).unwrap();
        assert!(xml.contains(expression), "{xml}");
        for label in ["f", "L"] {
            assert_eq!(
                wb.export_ggb_without_definition(None, label).unwrap(),
                export
            );
        }
    };
    compare(&wb, "f(x) = a x");
    wb.run_line("f(x) = a + x").unwrap();
    compare(&wb, "f(x) = a + x");
    wb.undo();
    compare(&wb, "f(x) = a x");
}

#[test]
fn exported_constructions_import_with_all_labelled_kinds_and_properties() {
    for (name, wb, view, _) in corpus() {
        round_trip(&name, &wb, view);
    }
}

#[test]
fn a_session_slider_keeps_its_expression_bound_in_the_archive() {
    let wb = Workbench::from_script("m = 10\na = Slider(0, m - 1)\na = 8").unwrap();
    let mut restored = Workbench::default();
    restored
        .load_for_export(&wb.export_ggb(None).unwrap(), "live-slider")
        .unwrap();
    let m = restored.construction().id("m").unwrap();
    assert!(restored.set_number(m, 5.0));
    let c = restored.construction();
    assert_eq!(c.value(c.id("a").unwrap()), geo_kernel::Value::Number(4.0));
}

#[test]
fn a_saved_show_condition_keeps_its_decimal_literal() {
    let source = r#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><value val="1"/></element>
        <element type="point" label="P">
            <coords x="2" y="3" z="1"/><condition showObject="a ≤ 2.0"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_for_export(source.as_bytes(), "decimal-condition")
        .unwrap();
    let output = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&output).unwrap();
    assert!(xml.contains(r#"<condition showObject="a ≤ 2.0""#), "{xml}");

    let mut reopened = Workbench::default();
    reopened
        .load_for_export(&output, "decimal-condition")
        .unwrap();
    let a = reopened.construction().id("a").unwrap();
    let p = reopened.construction().id("P").unwrap();
    assert!(reopened.is_visible(p));
    assert!(reopened.set_number(a, 3.0));
    assert!(!reopened.is_visible(p));
}

#[test]
fn archive_preserves_view_kernel_settings_and_application_edits() {
    let mut wb = Workbench::default();
    wb.load_for_export(STYLED_FILE, "settings").unwrap();
    let id = wb.construction().id("A").unwrap();
    assert!(!wb.snapshot_text().contains("$drawingStyle(g,"));
    assert!(wb.move_point(id, -1.5, 2.25));
    let (exported, again) = round_trip("settings", &wb, None);
    let imported = geo_import::import(&exported).unwrap();
    assert_eq!(
        imported.settings,
        geo_import::import(STYLED_FILE).unwrap().settings
    );
    let view = again.file_view().unwrap();
    assert_eq!(view.axes, [true, false]);
    assert!(view.grid);
    assert_eq!(view.scale, [70.0, 43.25]);
    assert_eq!(view.origin, [377.5, 296.0]);
    assert_eq!(
        again
            .construction()
            .value(again.construction().id("A").unwrap()),
        wb.construction().value(id)
    );
}

/// The CI oracle job supplies the pinned source checkout and built harness.
/// Run locally with the same environment and `cargo test --test export -- --ignored`.
///
/// It also derives the proof of every presentation property and compares it
/// with `tests/fixtures/export-proof.json`, which the always-run test of the
/// kind table reads. `GEOKERNEL_EXPORT_BLESS=1` rewrites that file.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_exports_and_matches_the_kernel() {
    // Exports and files the reference application must read without a report.
    let exports = Scratch::new("exports");
    let sources = Scratch::new("sources");
    // The documents of the files without their saved presentation, as a
    // construction made in the application exports.
    let plain = Scratch::new("plain");
    // Hand-written files and their exports, read with the reports recorded.
    let hand = Scratch::new("hand");
    let zipped = |bytes: &[u8]| {
        if geo_import::archive::is_zip(bytes) {
            bytes.to_vec()
        } else {
            archive(bytes, None)
        }
    };
    let constructions: Vec<_> = corpus()
        .into_iter()
        .map(|(name, wb, view, origin)| {
            let (bytes, again) = round_trip(&name, &wb, view);
            let write = |scratch: &Scratch, file: &str, bytes: &[u8]| {
                fs::write(scratch.0.join(format!("{file}.ggb")), bytes).unwrap();
            };
            match &origin {
                Origin::Script => write(&exports, &name, &bytes),
                Origin::File(source) => {
                    write(&exports, &name, &bytes);
                    write(&sources, &name, &zipped(source));
                    let mut stripped = Workbench::default();
                    let plain_snapshot = without_saved_canvas_styles(&wb, view);
                    let rejected = stripped.restore_text(&plain_snapshot).unwrap();
                    assert!(rejected.is_empty(), "{name}: {rejected:?}");
                    let bytes = stripped
                        .export_ggb(view.or(wb.file_view()))
                        .unwrap_or_else(|e| panic!("{name}: {e}"));
                    write(&plain, &name, &bytes);
                }
                Origin::Hand { source } => {
                    write(&hand, &name, &zipped(source));
                    write(&hand, &format!("{name}.export"), &bytes);
                }
            }
            (name, wb, again, view, origin, bytes)
        })
        .collect();
    for (scratch, run) in [
        (&exports, tag_snapshots as fn(&std::path::Path) -> _),
        (&sources, tag_snapshots),
        (&plain, java_snapshots),
        (&hand, lenient_java_snapshots),
    ] {
        let output = run(&scratch.0);
        assert!(
            output.status.success(),
            "Java export oracle failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let read = |scratch: &Scratch, file: &str| -> Value {
        let path = scratch.0.join(format!("{file}.ggb.snapshot"));
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    };

    let mut count = 0;
    let mut tag_proof = BTreeMap::new();
    let mut limit_proof = BTreeMap::new();
    let mut limit_failures = Vec::new();
    // Per fixture: the styles of the source and of the export without the
    // saved presentation, for the witnesses.
    let mut saved_styles: BTreeMap<&str, (Value, Value)> = BTreeMap::new();
    for (name, live, imported, view, origin, bytes) in &constructions {
        let snap = match origin {
            Origin::Hand { .. } => read(&hand, &format!("{name}.export")),
            _ => read(&exports, name),
        };
        let snapshot = snap["objects"].as_object().unwrap();
        check_styles(name, live, *view, &snap);
        match origin {
            Origin::Script => {}
            Origin::File(_) => {
                // The reference application reads the source file and the
                // export of its import to the same presentation, property
                // by property, for every object.
                let source = read(&sources, name);
                compare_presentation(name, live, &source, &snap, bytes);
                record_tag_witnesses(&mut tag_proof, name, &source, &snap);
                record_export_limit_witnesses(
                    &mut limit_proof,
                    &mut limit_failures,
                    name,
                    &source,
                    &snap,
                );
                assert_json(&source["settings"], &snap["settings"], name);
                let stripped = read(&plain, name);
                // A witness needs the same object in the stripped export.
                assert!(
                    labels_of(&source).eq(labels_of(&stripped)),
                    "{name}: the export without saved styles has other labels"
                );
                if name == "saved-styles-012" {
                    undefined_inputs_as_the_reference_reads_them(&source["styles"]);
                }
                if name == "saved-styles-013" {
                    // The fixture asks GeoLocus to set arrows on the stroke.
                    // The reference only accepts that setting on slope fields.
                    assert_eq!(source["styles"]["s"]["draw_arrows"], json!(false));
                }
                if name == "saved-slope-arrows-001" {
                    assert_eq!(source["styles"]["field"]["draw_arrows"], json!(true));
                    assert_json(&source["objects"]["field"], &snapshot["field"], name);
                }
                saved_styles.insert(name, (source["styles"].clone(), stripped["styles"].clone()));
            }
            Origin::Hand { .. } => {
                let source = read(&hand, name);
                assert!(
                    source.get("failed").is_none(),
                    "{name}: the reference gives up a file the import reads ({})",
                    source["failed"]
                );
                {
                    // A stroke is what the reference reads from the file:
                    // older vertices smoothed in the file's view, Bezier
                    // points as written.
                    let c = live.construction();
                    for (label, id) in labelled(c) {
                        if c.kind(id) == Kind::PenStroke {
                            let expected = expected_from_json(&source["objects"][label]).unwrap();
                            compare_construction_object(&expected, c, id)
                                .unwrap_or_else(|why| panic!("{name}: source {label}: {why}"));
                        }
                    }
                    // The export makes the reader report nothing that the
                    // source did not: a tag that set nothing is not written,
                    // a tag read halfway is written as far as it was read.
                    let mut reports = source["reported"].as_array().unwrap().clone();
                    for report in snap["reported"].as_array().unwrap() {
                        let at = reports
                            .iter()
                            .position(|known| known == report)
                            .unwrap_or_else(|| panic!("{name}: the export reports {report}"));
                        reports.remove(at);
                    }
                    compare_presentation(name, live, &source, &snap, bytes);
                }
            }
        }
        let c = live.construction();
        let labels = labelled(c);
        assert!(
            labels
                .keys()
                .copied()
                .eq(snapshot.keys().map(String::as_str)),
            "{name}: labels differ"
        );
        for (label, id) in labels {
            let kind = c.kind(id);
            let snap = &snapshot[label];
            let reconstructed = imported.construction();
            let restored = reconstructed.id(label).unwrap();
            if name == "saved-slope-arrows-001" && label == "field" {
                let expected = slope_field_shafts(snap);
                for (kernel, id) in [(c, id), (reconstructed, restored)] {
                    compare_construction_object(&expected, kernel, id)
                        .unwrap_or_else(|why| panic!("{name}: {label}: {why}"));
                }
            } else if matches!(kind, Kind::Image | Kind::Button | Kind::InputBox) {
                assert_json(snap, &special(c, id), &format!("{name}: {label}"));
            } else if kind == Kind::PenStroke {
                use geo_kernel::algo::stroke::{parse_saved_coords, saved_coords, StrokeData};

                let expected = expected_from_json(snap).unwrap();
                let stroke = c.stroke(id).unwrap();
                let value = c.value(id);
                let saved = value.is_defined().then(|| {
                    StrokeData::from_triplets(&parse_saved_coords(&saved_coords(stroke)).unwrap())
                });
                geo_golden::compare::compare_stroke(&expected, kind, &value, saved.as_ref())
                    .unwrap_or_else(|why| panic!("{name}: {label}: {why}"));
                compare_construction_object(&expected, reconstructed, restored)
                    .unwrap_or_else(|why| panic!("{name}: {label}: {why}"));
            } else {
                let expected = expected_from_json(snap).unwrap();
                for (kernel, id) in [(c, id), (reconstructed, restored)] {
                    compare_construction_object(&expected, kernel, id)
                        .unwrap_or_else(|why| panic!("{name}: {label}: {why}"));
                }
            }
            count += 1;
        }
    }
    assert!(limit_failures.is_empty(), "{}", limit_failures.join("\n"));

    // The proof: for every kind and property an object of a named fixture
    // whose source value differs from what the reader gives the same object
    // without the saved tag.
    let mut proof: BTreeMap<&str, BTreeMap<&str, Value>> = BTreeMap::new();
    for &(kind, objects) in WITNESSES {
        for property in kind_properties(kind) {
            let witness = objects.iter().find_map(|&(fixture, label)| {
                let (source, stripped) = saved_styles
                    .get(fixture)
                    .unwrap_or_else(|| panic!("{fixture} is no file of the corpus"));
                let live = &constructions
                    .iter()
                    .find(|case| case.0 == fixture)
                    .unwrap()
                    .1;
                let c = live.construction();
                let id = c
                    .id(label)
                    .unwrap_or_else(|| panic!("{fixture} has no {label}"));
                assert_eq!(format!("{:?}", c.kind(id)), kind, "{fixture}: {label}");
                let (mut saved, mut unsaved) = (BTreeMap::new(), BTreeMap::new());
                flatten("", &source[label], &mut saved);
                flatten("", &stripped[label], &mut unsaved);
                let value = saved.get(property)?;
                // What the reader gives the object without its saved tag:
                // the stripped export, or, for a property the document keeps
                // in its own state, the value of a new object.
                let without =
                    new_object(kind, property).or_else(|| unsaved.get(property).cloned())?;
                (without != *value).then(|| {
                    json!({
                        "fixture": fixture,
                        "label": label,
                        "saved": value,
                        "without": without,
                    })
                })
            });
            if let Some(witness) = witness {
                proof.entry(kind).or_default().insert(property, witness);
            }
        }
    }
    // `Boolean.checkbox_fixed` has no witness of the form above: the reader
    // gives a checkbox the same locked position with `<checkbox fixed="true"/>`
    // and without it. Its proof is the negative control of
    // `checkbox_fixed_witness`, marked by the `control` key.
    let generic = proof
        .entry("Boolean")
        .or_default()
        .insert("checkbox_fixed", checkbox_fixed_witness());
    assert!(
        generic.is_none(),
        "Boolean.checkbox_fixed has a corpus witness now ({generic:?}); drop the control"
    );
    proof
        .entry("CAS")
        .or_default()
        .insert("rows", cas_export_witness());
    proof
        .entry("Spreadsheet")
        .or_default()
        .insert("cells", spreadsheet_export_witness());
    for (kind, properties) in limit_proof {
        proof.entry(kind).or_default().extend(properties);
    }
    proof.insert("ElementTags", tag_proof);
    let serialized = serde_json::to_string_pretty(&proof).unwrap() + "\n";
    let path = proof_path();
    if std::env::var_os("GEOKERNEL_EXPORT_BLESS").is_some() {
        fs::write(&path, &serialized).unwrap();
    }
    let recorded = fs::read_to_string(&path).unwrap();
    if recorded != serialized {
        let recorded: BTreeMap<&str, BTreeMap<&str, Value>> =
            serde_json::from_str(&recorded).expect("invalid export-proof.json");
        let mut differences = Vec::new();
        for kind in recorded.keys().chain(proof.keys()).collect::<BTreeSet<_>>() {
            let empty = BTreeMap::new();
            let expected = recorded.get(kind).unwrap_or(&empty);
            let actual = proof.get(kind).unwrap_or(&empty);
            for property in expected
                .keys()
                .chain(actual.keys())
                .collect::<BTreeSet<_>>()
            {
                let expected = expected.get(property).map(Value::to_string);
                let actual = actual.get(property).map(Value::to_string);
                if expected != actual {
                    let expected = expected.as_deref().unwrap_or("<missing>");
                    let actual = actual.as_deref().unwrap_or("<missing>");
                    differences.push(format!(
                        "{kind}.{property}: recorded {expected}, computed {actual}"
                    ));
                }
            }
        }
        let details = if differences.is_empty() {
            "The JSON entries agree, but the file serialization differs.".into()
        } else {
            differences.join("\n")
        };
        panic!(
            "tests/fixtures/export-proof.json is stale; rerun with GEOKERNEL_EXPORT_BLESS=1\n{details}"
        );
    }
    let element_tags = proof["ElementTags"].len();
    let pairs = proof.values().map(BTreeMap::len).sum::<usize>() - element_tags;
    println!(
        "{} exported files, {count} objects, {} kinds, {pairs} proven kind and property pairs, \
         {element_tags} element tags",
        constructions.len(),
        WITNESSES.len(),
    );
}

/// Build the witness control with the same explicit thickness and label
/// defaults as the original stripped archives. The source and full export
/// still carry their real presentation and are compared property by property.
fn without_saved_canvas_styles(wb: &Workbench, view: Option<FileView>) -> String {
    let c = wb.construction();
    let presentation = wb.export_presentation(view);
    let mut script = String::new();
    for line in wb.snapshot_text().lines().filter(|line| {
        !line.starts_with("$sliderStyle(")
            && !line.starts_with("$checkboxStyle(")
            && !line.starts_with("$inputBoxStyle(")
            && !line.starts_with("$drawingStyle(")
            && !line.starts_with("$sliderAnimation(")
            && !line.starts_with("$breakpoint(")
            // the presentation that loading journals
            && !line.starts_with("$objectAppearance(")
    }) {
        writeln!(script, "{line}").unwrap();
    }
    for (label, id) in labelled(c) {
        let mut style = c.drawing_style(id);
        let chart = c.chart(id).is_some();
        let slider = matches!(c.def(id), Def::Number(_))
            && presentation
                .object_styles
                .get(label)
                .is_some_and(|saved| saved.slider.is_some());
        if !chart {
            // Strip the live slider thickness too. A simple free number
            // has no lineStyle to distinguish it from the control.
            style.line_thickness = DrawingStyle::default().line_thickness;
            if !slider && !matches!(c.def(id), Def::Boolean(_) | Def::InputBox(_)) {
                style.show_label = DrawingStyle::default().show_label;
            }
        }
        let property = Property::DrawingStyle {
            label: label.into(),
            style,
        };
        writeln!(script, "{property}").unwrap();
    }
    script
}

fn proof_path() -> PathBuf {
    repo_root().join("crates/geo-golden/tests/fixtures/export-proof.json")
}

/// The proof of `Boolean.checkbox_fixed`, by a negative control.
///
/// The constructor of `GeoBoolean` sets `checkboxFixed = true`, and its style
/// XML writes `<checkbox fixed="true"/>` only for a locked position. So a new
/// checkbox, one read without the tag and one read with the tag are all
/// locked, and the saved tag of the corpus cannot differ from the stripped
/// export. The only value that tells whether the tag is read at all is an
/// explicit `fixed="false"`, which no export writes.
///
/// The control is `saved-styles-003.xml` with only `check` changed, with
/// its checkbox tag replaced by the explicit false. Both recorded values are
/// what the reference reader reports: `saved` for that edited file, `without`
/// for the export of its import, which has no checkbox tag. They must differ,
/// and the element with the tag removed must read as the export does.
fn checkbox_fixed_witness() -> Value {
    const FIXTURE: &str = "saved-styles-003";
    const LABEL: &str = "check";
    const LOCKED: &str = r#"<checkbox fixed="true"/>"#;
    const CLOSE: &str = "</element>";

    let file = String::from_utf8(saved_review_file(&format!("{FIXTURE}.xml"))).unwrap();
    let open = format!(r#"<element type="boolean" label="{LABEL}">"#);
    assert_eq!(
        file.matches(&open).count(),
        1,
        "{FIXTURE}: expected one Boolean element {LABEL}"
    );
    let from = file.find(&open).unwrap();
    let length = file[from..]
        .find(CLOSE)
        .unwrap_or_else(|| panic!("{FIXTURE}: {LABEL} is not closed"))
        + CLOSE.len();
    let element = &file[from..from + length];
    assert!(
        element.contains(LOCKED) && element.matches("<checkbox").count() == 1,
        "{FIXTURE}: {LABEL} must hold exactly one checkbox tag, {LOCKED}"
    );
    // Keep the other objects of the file: check reads its visibility,
    // colour and caption from show, r, g, b and note.
    let document = |checkbox: &str| {
        file.replacen(element, &element.replacen(LOCKED, checkbox, 1), 1)
            .into_bytes()
    };
    let unlocked = document(r#"<checkbox fixed="false"/>"#);
    let untagged = document("");

    // The kernel: the explicit false unlocks the position, the export keeps
    // no tag for it, and the export and the untagged element open locked.
    let locked = |wb: &Workbench| {
        let c = wb.construction();
        c.checkbox_style(c.id(LABEL).unwrap()).fixed
    };
    let wb = review_workbench(&unlocked);
    assert!(!locked(&wb), "the explicit false must unlock {LABEL}");
    let export = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&export).unwrap();
    let body = xml
        .split_once(&open)
        .unwrap()
        .1
        .split_once(CLOSE)
        .unwrap()
        .0;
    assert!(
        !body.contains("<checkbox"),
        "an unlocked checkbox must be exported without a checkbox tag"
    );
    assert!(
        locked(&review_workbench(&export)),
        "the export reopens locked"
    );
    assert!(locked(&review_workbench(&untagged)), "no tag reads locked");

    // The reference reader, for the same three documents.
    let fixed = |snapshot: &Value, what: &str| {
        let value = snapshot["styles"][LABEL]["checkbox_fixed"].clone();
        assert!(value.is_boolean(), "{what}: no checkbox_fixed of {LABEL}");
        value
    };
    let (source, exported) = review_oracle(&unlocked, &export);
    let saved = fixed(&source, "explicit false");
    let without = fixed(&exported, "export");
    let (stripped, again) = review_oracle(&untagged, &export);
    let stripped = fixed(&stripped, "stripped");
    assert_eq!(stripped, json!(true), "the reference locks an untagged box");
    assert_eq!(
        without, stripped,
        "the export must read as the untagged box"
    );
    assert_eq!(
        without,
        fixed(&again, "export"),
        "the export reads the same twice"
    );
    assert_ne!(
        saved, without,
        "the control must change what the reader gives"
    );
    json!({
        "fixture": FIXTURE,
        "label": LABEL,
        "saved": saved,
        "without": without,
        "control": "explicit false",
    })
}

fn labels_of(snapshot: &Value) -> impl Iterator<Item = &String> {
    snapshot["styles"].as_object().unwrap().keys()
}

/// Hand-written files at which the reference reader gives up the whole file,
/// and which the import refuses.
const HAND_GIVEN_UP: &[&str] = &[
    "hand-fill-alpha-not-a-number",
    "hand-fill-angle-not-a-number",
    "hand-fill-distance-missing",
    "hand-fill-pattern-negative",
];

/// Properties that differ between a source and its export on purpose:
/// fixture, label, property and the reason.
const KNOWN_LOSSES: &[(&str, &str, &str, &str)] = &[(
    "hand-animation-speed",
    "A",
    "animation.speed",
    "the kernel has no limit command, so the speed is dropped with an import note",
)];

/// Every property of every object of `before` (the reference application's
/// reading of a source) against `after` (its reading of the export).
fn compare_presentation(name: &str, wb: &Workbench, before: &Value, after: &Value, export: &[u8]) {
    assert!(
        labels_of(before).eq(labels_of(after)),
        "{name}: labels differ from the source"
    );
    let c = wb.construction();
    let xml = geo_import::archive::extract_xml(export).unwrap();
    // Whether the export defines the object by an expression or a command.
    let defined = |label: &str| {
        xml.contains(&format!("<expression label=\"{label}\""))
            || xml
                .lines()
                .any(|line| line.starts_with("<output") && line.contains(&format!("=\"{label}\"")))
    };
    for (label, style) in before["styles"].as_object().unwrap() {
        let (mut source, mut exported) = (BTreeMap::new(), BTreeMap::new());
        flatten("", style, &mut source);
        flatten("", &after["styles"][label], &mut exported);
        assert!(
            source.keys().eq(exported.keys()),
            "{name}: {label}: other properties"
        );
        let [min, max] = c.slider_bounds(c.id(label).unwrap());
        for (property, value) in &source {
            // A file that gives a visible slider one endpoint only: the
            // reference fills in the other when it reads its own file. The
            // export keeps the interval of the saved state, which
            // `check_styles` compares with the kernel.
            let open_end = match property.as_str() {
                "slider.min" => min.is_none() && max.is_some(),
                "slider.max" => max.is_none() && min.is_some(),
                _ => false,
            };
            let known = KNOWN_LOSSES
                .iter()
                .any(|&(file, object, lost, _)| (file, object, lost) == (name, label, property));
            if known {
                assert_ne!(value, &exported[property], "{name}: {label}.{property}");
                continue;
            }
            if open_end && *value != exported[property] {
                assert_eq!(
                    exported[property],
                    Value::Null,
                    "{name}: {label}.{property}"
                );
                continue;
            }
            // The reference shows the algebra label again when it names an
            // object that only its element tag creates. The writer saves a
            // free object that way, whatever its file did.
            if property == "algebra_label" && !defined(label) && *value != exported[property] {
                assert_eq!(exported[property], json!(true), "{name}: {label}");
                continue;
            }
            assert_json(
                value,
                &exported[property],
                &format!("{name}: {label}.{property}"),
            );
        }
    }
}

/// What the reference reader makes of style expressions whose inputs are
/// undefined in the saved file (`saved-styles-012`): it keeps the channels
/// of the dynamic colour as written, an undefined channel gives 0, and an
/// undefined increment becomes automatic. The speed expression stays
/// with the slider, with a value of 0 until its input becomes defined.
fn undefined_inputs_as_the_reference_reads_them(styles: &Value) {
    let point = &styles["P"];
    assert_eq!(
        point["dynamic_color"],
        json!(["x(Q) / 10", "sqrt(a)", "b"]),
        "{point}"
    );
    assert_eq!(point["color"], json!([0, 0, 191]), "{point}");
    let animation = &styles["n"]["animation"];
    assert_eq!(animation["step"], Value::Null, "{animation}");
    assert_eq!(animation["speed"], json!(0.0), "{animation}");
}

/// The objects whose saved presentation proves the properties of a kind:
/// fixture and label. Only these count, so that a property is never proven by
/// an object that happens to differ for another reason.
const WITNESSES: &[(&str, &[(&str, &str)])] = &[
    (
        "Point",
        &[
            ("saved-styles-001", "A"),
            ("saved-styles-001", "P"),
            ("saved-styles-001", "B"),
            ("saved-paths-002", "S"),
        ],
    ),
    (
        "Line",
        &[("saved-styles-001", "l"), ("saved-styles-001", "l2")],
    ),
    (
        "Segment",
        &[("saved-styles-001", "s"), ("saved-styles-001", "s2")],
    ),
    (
        "Ray",
        &[("saved-styles-001", "h"), ("saved-styles-001", "h2")],
    ),
    (
        "Vector",
        &[("saved-styles-001", "v"), ("saved-styles-001", "v2")],
    ),
    (
        "Circle",
        &[("saved-styles-002", "k"), ("saved-styles-002", "k2")],
    ),
    (
        "Conic",
        &[("saved-styles-002", "e"), ("saved-styles-002", "e2")],
    ),
    (
        "Arc",
        &[("saved-styles-002", "a"), ("saved-styles-002", "a2")],
    ),
    (
        "Sector",
        &[("saved-styles-002", "d"), ("saved-styles-002", "d2")],
    ),
    (
        "Number",
        &[
            ("saved-styles-003", "a"),
            ("saved-styles-003", "a2"),
            ("saved-styles-003", "n"),
        ],
    ),
    (
        "Angle",
        &[("saved-styles-003", "w"), ("saved-styles-003", "w2")],
    ),
    (
        "Boolean",
        &[
            ("saved-styles-003", "check"),
            ("saved-styles-003", "flag"),
            ("saved-styles-003", "lock"),
        ],
    ),
    (
        "Function",
        &[
            ("saved-styles-004", "f"),
            ("saved-styles-004", "f2"),
            // A function saved without a `<fixed>` tag: the reference reads
            // a function without the tag as not fixed, while a new one takes
            // the class default of ConstructionDefaults (fixed).
            ("saved-class-defaults-002", "f"),
        ],
    ),
    (
        "Polygon",
        &[("saved-styles-005", "tri"), ("saved-styles-005", "sq")],
    ),
    (
        "PolyLine",
        &[("saved-styles-005", "open"), ("saved-styles-005", "open2")],
    ),
    (
        "List",
        &[("saved-styles-005", "pts"), ("saved-styles-005", "nums")],
    ),
    (
        "Text",
        &[
            ("saved-styles-006", "title"),
            ("saved-styles-006", "value"),
            ("saved-styles-006", "boxed"),
            ("saved-styles-006", "tally"),
            ("saved-styles-006", "total"),
            ("saved-styles-006", "hiddenText"),
        ],
    ),
    (
        "Locus",
        &[
            ("saved-styles-004", "path"),
            ("saved-styles-004", "path2"),
            ("saved-slope-arrows-001", "field"),
        ],
    ),
    (
        "PenStroke",
        &[("saved-styles-013", "s"), ("saved-styles-013", "s2")],
    ),
    (
        "Curve",
        &[("saved-styles-004", "c"), ("saved-styles-004", "c2")],
    ),
    (
        "ImplicitCurve",
        &[("saved-styles-010", "p"), ("saved-styles-010", "q")],
    ),
    (
        "FunctionNVar",
        &[("saved-styles-004", "j"), ("saved-styles-004", "j2")],
    ),
    (
        "Image",
        &[("saved-styles-008", "art"), ("saved-styles-008", "pinned")],
    ),
    (
        "PieChart",
        &[
            ("saved-styles-005", "chart"),
            ("saved-styles-005", "chart2"),
        ],
    ),
    (
        "InputBox",
        &[
            ("saved-styles-007", "field"),
            ("saved-styles-007", "empty"),
            ("saved-input-box-001", "field"),
            ("saved-input-rounding-001", "fixedPlaces"),
            ("saved-input-rounding-001", "significantDigits"),
        ],
    ),
    (
        "Button",
        &[("saved-styles-007", "run"), ("saved-styles-007", "run2")],
    ),
];

/// Properties the document keeps in its own state instead of the saved
/// style, with the value an object made in the application exports. They
/// survive the stripped export, so they are proven where the source differs
/// from that value.
fn new_object(kind: &str, property: &str) -> Option<Value> {
    Some(match (kind, property) {
        (_, "shown") => json!(true),
        (_, "layer") => json!(0),
        // The first graphics view.
        (_, "views") => json!(0),
        (_, "condition") => Value::Null,
        ("InputBox", "label_offset") => json!([30, 30]),
        ("InputBox", "input_length") => json!(20),
        (_, "label_offset") => json!([0, 0]),
        // The kernel keeps the caption of a control and the opacity of an image.
        ("Boolean" | "Button" | "InputBox", "caption") => json!(""),
        ("Image", "alpha") => json!(1.0),
        // Drawable controls and charts keep label visibility in the journal.
        ("Number" | "Boolean" | "PieChart", "label_shown") => json!(true),
        ("PieChart", "line.thickness") => json!(3),
        ("Angle", "angle_style") => json!(0),
        ("Text", "latex") => json!(false),
        ("Text", "font.size") => json!(1.0),
        ("Text", "font.serif") => json!(false),
        ("Text", "font.style") => json!(0),
        ("Text", "screen_location") => json!(false),
        ("Text", "start_point") => Value::Null,
        _ => return None,
    })
}

/// The presentation properties an object of a kernel kind keeps in the
/// reference application, by the names of the style snapshot. A property is
/// left out where the reference application itself does not keep it; the
/// comments say which.
fn kind_properties(kind: &str) -> Vec<&'static str> {
    const SHARED: &[&str] = &[
        "shown",
        "views",
        "layer",
        "ordering",
        "color",
        "condition",
        "dynamic_color",
        "color_space",
        "selection_allowed",
        "tooltip_mode",
        "dynamic_caption",
        "breakpoint",
        "algebra_label",
        "fixed_size",
    ];
    const FLAGS: &[&str] = &["fixed", "auxiliary"];
    const LABEL: &[&str] = &["label_shown", "label_mode", "caption", "label_offset"];
    const LINE: &[&str] = &[
        "line.type",
        "line.thickness",
        "line.opacity",
        "line.hidden_type",
    ];
    const FILL: &[&str] = &[
        "alpha",
        "fill.type",
        "fill.angle",
        "fill.distance",
        "fill.symbol",
        "fill.inverse",
    ];
    let groups: &[&[&str]] = match kind {
        "Point" => &[
            SHARED,
            FLAGS,
            LABEL,
            &[
                "point_size",
                "point_style",
                "trace",
                "show_trimmed",
                "animation.playing",
            ],
        ],
        "Line" | "Ray" | "Function" | "Curve" | "ImplicitCurve" => {
            &[SHARED, FLAGS, LABEL, LINE, &["trace"]]
        }
        "PolyLine" => &[
            SHARED,
            FLAGS,
            LABEL,
            LINE,
            &["trace", "start_style", "end_style"],
        ],
        "Vector" => &[SHARED, FLAGS, LABEL, LINE, &["trace", "head_style"]],
        "Locus" => &[SHARED, &["fixed"], LABEL, LINE, &["trace", "draw_arrows"]],
        // GeoLocus.drawAsArrows ignores pen strokes.
        "PenStroke" => &[SHARED, &["fixed"], LABEL, LINE, &["trace"]],
        "Segment" => &[
            SHARED,
            FLAGS,
            LABEL,
            LINE,
            &["trace", "decoration", "start_style", "end_style"],
        ],
        "Circle" | "Conic" | "Arc" | "Sector" | "Polygon" => {
            &[SHARED, FLAGS, LABEL, LINE, FILL, &["trace"]]
        }
        "List" => &[
            SHARED,
            FLAGS,
            LABEL,
            LINE,
            FILL,
            &["point_size", "point_style", "trace"],
        ],
        "FunctionNVar" => &[SHARED, FLAGS, LABEL, FILL, &["line.type", "line.thickness"]],
        "PieChart" => &[SHARED, &["auxiliary"], LABEL, LINE, FILL],
        "Number" => &[
            SHARED,
            FLAGS,
            LABEL,
            &[
                "line.thickness",
                "line.opacity",
                "slider.position",
                "slider.width",
                "slider.knob_size",
                "slider.horizontal",
                "slider.fixed",
                "slider.absolute",
                "slider.show_algebra",
                "animation.step",
                "animation.speed",
                "animation.mode",
                "animation.playing",
            ],
        ],
        "Angle" => &[
            SHARED,
            FLAGS,
            LABEL,
            LINE,
            FILL,
            &[
                "angle_style",
                "arc_size",
                "emphasize_right_angle",
                "decoration",
            ],
        ],
        "Boolean" => &[SHARED, FLAGS, LABEL, &["checkbox_fixed"]],
        "Text" => &[
            SHARED,
            &[
                "fixed",
                "background",
                "font.size",
                "font.serif",
                "font.style",
                "latex",
                "decimals",
                "figures",
                "screen_location",
                "start_point",
                "label_offset",
            ],
        ],
        "InputBox" => &[
            SHARED,
            &[
                "fixed",
                "caption",
                "background",
                "label_offset",
                "input_length",
                "decimals",
                "figures",
            ],
        ],
        // The reference shows the algebra label again when it names an
        // object that only its element tag creates, as a button and an image
        // are, so it does not keep that flag for them.
        "Button" => &[&[
            "shown",
            "views",
            "layer",
            "ordering",
            "color",
            "condition",
            "dynamic_color",
            "color_space",
            "selection_allowed",
            "tooltip_mode",
            "dynamic_caption",
            "breakpoint",
            "fixed_size",
            "fixed",
            "caption",
            "background",
        ]],
        "Image" => &[
            &[
                "shown",
                "views",
                "layer",
                "ordering",
                "condition",
                "selection_allowed",
                "tooltip_mode",
                "dynamic_caption",
                "breakpoint",
                "fixed_size",
                "alpha",
            ],
            FLAGS,
        ],
        other => panic!("no property list for {other}"),
    };
    groups
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect()
}

/// Additional limits specific to a construction kind.
const PROPERTY_LIMITS: &[(&str, &str)] = &[
    (
        "Point",
        "vertical increments accept bounded list operations and function applications including selected derivatives and integrals. Unsupported expressions or ones that exceed the shared work limit are omitted with an import notice",
    ),
];

fn definition_limit(kind: &str) -> &'static str {
    match kind {
        "Function" | "FunctionNVar" => "function expressions need a saved journal definition",
        "Curve" => "parametric curves need a saved journal definition",
        "List" => "dependent lists need a saved journal definition",
        "Text" => "dependent text expressions need a saved journal definition",
        _ => "its definition needs a saved form",
    }
}

/// The leaves of a style snapshot by their path (`line.type`). A list is one leaf.
fn flatten(path: &str, value: &Value, out: &mut BTreeMap<String, Value>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                flatten(&path, value, out);
            }
        }
        leaf => {
            out.insert(path.to_owned(), leaf.clone());
        }
    }
}

/// Whether the export of every object of a kind is written from its own
/// stored data: the archive is the same when the journal line that made the
/// object is replaced by a form no writer knows. `None` for a kind without
/// an object in the corpus.
fn journal_independence() -> BTreeMap<String, bool> {
    let mut independent: BTreeMap<String, bool> = BTreeMap::new();
    for (name, wb, view, _) in corpus() {
        let whole = wb
            .export_ggb(view)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let c = wb.construction();
        for (label, id) in labelled(c) {
            if !c.value(id).is_defined() {
                continue;
            }
            let same = wb
                .export_ggb_without_definition(view, label)
                .is_ok_and(|bytes| bytes == whole);
            *independent
                .entry(format!("{:?}", c.kind(id)))
                .or_insert(true) &= same;
        }
    }
    independent
}

/// The `export` column of `docs/kinds.csv`, derived in a normal test run.
///
/// `yes` needs all of: every object of the kind in the corpus is exported
/// from its own stored data, whatever its journal line says (a construction
/// kind also depends on a saved form of its definition and on the command
/// history); the reload oracle has a witness for each modeled property; and
/// none of the listed property limits apply. The note qualifies the forms
/// the writer supports. A kind with a missing witness or a listed loss is
/// `partial`. A kind without a defined example in the corpus is `no`.
#[test]
fn the_export_column_follows_the_journal_rule_and_the_recorded_proof() {
    let proof: BTreeMap<String, BTreeMap<String, Value>> =
        serde_json::from_str(&fs::read_to_string(proof_path()).unwrap()).unwrap();
    let independent = journal_independence();
    let table = fs::read_to_string(repo_root().join("docs/kinds.csv")).unwrap();
    let matrix = geo_golden::table::Table::parse(&table, "docs/kinds.csv").unwrap();
    let mut errors = Vec::new();
    for row in matrix.records() {
        if row["export"] == "yes"
            && row["notes"]
                .split_once("Export: ")
                .is_none_or(|(_, limits)| limits.trim().is_empty())
        {
            errors.push(format!(
                "{}: qualify the supported export forms",
                row["kind"]
            ));
        }
        let kind = match row["kind"] {
            // View settings round-trip in `archive_preserves_view_kernel_settings_and_application_edits`.
            "Axis" => continue,
            // Turtles are points of the kernel; `a_turtle_draws_and_goes_through_files`.
            "Turtle" => continue,
            "Formula" => "Text",
            _ => row["kernel_kind"],
        };
        let Some(&own_data) = independent.get(kind) else {
            if row["export"] != "no" {
                errors.push(format!("{kind}: no defined example is exported"));
            }
            continue;
        };
        let proven = proof.get(kind);
        let mut reasons = Vec::new();
        if !own_data {
            reasons.push(definition_limit(kind).to_owned());
        }
        let mut properties = kind_properties(kind);
        properties.extend(
            EXPORT_LIMIT_WITNESSES
                .iter()
                .filter_map(|&(_, _, owner, property)| (owner == kind).then_some(property)),
        );
        let missing: Vec<_> = properties
            .iter()
            .copied()
            .filter(|property| proven.is_none_or(|proven| !proven.contains_key(*property)))
            .collect();
        if !missing.is_empty() {
            reasons.push(format!("no witness for {}", missing.join(" and ")));
        }
        reasons.extend(
            PROPERTY_LIMITS
                .iter()
                .filter(|(lossy, _)| *lossy == kind)
                .map(|(_, loss)| (*loss).to_owned()),
        );
        let (cell, note) = if reasons.is_empty() {
            ("yes", String::new())
        } else {
            ("partial", format!("Export: {}.", reasons.join("; ")))
        };
        println!(
            "{kind}: {cell}, {} of {} properties proven. {note}",
            properties.len() - missing.len(),
            properties.len()
        );
        if row["export"] != cell {
            errors.push(format!(
                "{kind}: export is `{}`, derived `{cell}`. {note}",
                row["export"]
            ));
        } else if !note.is_empty() && !row["notes"].ends_with(&note) {
            errors.push(format!("{kind}: the note must end with `{note}`"));
        }
    }
    assert!(
        errors.is_empty(),
        "docs/kinds.csv export column:\n{}",
        errors.join("\n")
    );
}

const ELEMENT_TAGS: &[&str] = &[
    "show",
    "objColor",
    "lineStyle",
    "pointSize",
    "pointStyle",
    "labelMode",
    "labelOffset",
    "caption",
    "dynamicCaption",
    "tooltipMode",
    "fixed",
    "auxiliary",
    "layer",
    "animation",
    "slider",
    "condition",
    "decoration",
    "angleStyle",
    "allowReflexAngle",
    "forceReflexAngle",
    "emphasizeRightAngle",
    "arcSize",
    "eqnStyle",
    "coords",
    "coordStyle",
    "value",
    "matrix",
    "eigenvectors",
    "coefficients",
    "startPoint",
    "curveParam",
    "trace",
    "spreadsheetTrace",
    "selectionAllowed",
    "breakpoint",
    "font",
    "decimals",
    "significantfigures",
    "isLaTeX",
    "textAlign",
    "verticalAlign",
    "userinput",
    "tempUserInput",
    "content",
    "contentSerif",
    "contentSize",
    "dimensions",
    "fixedSize",
    "checkbox",
    "comboBox",
    "listType",
    "selectedIndex",
    "length",
    "incrementY",
    "absoluteScreenLocation",
    "inBackground",
    "centered",
    "interpolate",
    "isMask",
    "cropBox",
    "fading",
    "bgColor",
    "borderColor",
    "boundingBox",
    "file",
    "audio",
    "video",
    "embed",
    "embedSettings",
    "linkedGeo",
    "parent",
    "parentLabel",
    "ordering",
    "algebra",
    "tableview",
    "keepTypeOnTransform",
    "outlyingIntersections",
    "showTrimmed",
    "showOnAxis",
    "symbolic",
    "simplifyCoefficients",
    "slopeTriangleSize",
    "startStyle",
    "endStyle",
    "headStyle",
    "levelOfDetailQuality",
    "strokeCoords",
    "strokeBezierCoords",
    "variables",
    "autocolor",
    "tag",
    "tags",
    "casMap",
    "listener",
    "ggbscript",
    "javascript",
];

/// Inventory rows with limits documented under Construction export.
const UNWITNESSED_ELEMENT_TAGS: &[&str] = &[
    "allowReflexAngle",
    "audio",
    "autocolor",
    "borderColor",
    "boundingBox",
    "casMap",
    "content",
    "contentSize",
    "embed",
    "embedSettings",
    "fading",
    "forceReflexAngle",
    "linkedGeo",
    "listener",
    "parent",
    "spreadsheetTrace",
    "strokeCoords",
    "variables",
    "verticalAlign",
    "video",
];

#[test]
fn element_tag_proof_accounts_for_the_inventory() {
    let proof: Value = serde_json::from_str(&fs::read_to_string(proof_path()).unwrap()).unwrap();
    let witnesses = proof["ElementTags"].as_object().unwrap();
    let all: BTreeSet<_> = ELEMENT_TAGS.iter().copied().collect();
    let documented: BTreeSet<_> = UNWITNESSED_ELEMENT_TAGS.iter().copied().collect();
    let proven: BTreeSet<_> = witnesses.keys().map(String::as_str).collect();
    assert_eq!(all.len(), 96);
    assert!(proven.is_disjoint(&documented));
    assert_eq!(
        proven.union(&documented).copied().collect::<BTreeSet<_>>(),
        all
    );
    for witness in witnesses.values() {
        assert!(witness["fixture"].is_string() && witness["label"].is_string());
        for stage in ["source", "export", "reload"] {
            assert!(witness[stage].is_array(), "{stage}: {witness}");
        }
    }
    println!("{} of {} element tags witnessed", proven.len(), all.len());
}

/// Non-default values set by the saved-file generator. A tag already
/// witnessed on a different kind must still survive on these objects.
const PROPERTY_CASES: &[(&str, &str, &[&str])] = &[
    (
        "saved-element-properties-001",
        "field",
        &[
            "font",
            "symbolic",
            "contentSerif",
            "textAlign",
            "tempUserInput",
            "length",
            "decimals",
        ],
    ),
    (
        "saved-element-properties-001",
        "b",
        &["font", "dimensions", "labelOffset"],
    ),
    (
        "saved-element-properties-002",
        "L",
        &["comboBox", "selectedIndex", "font", "decimals"],
    ),
    ("saved-element-properties-002", "M", &["listType"]),
    (
        "saved-element-properties-003",
        "A",
        &["coordStyle", "incrementY"],
    ),
    (
        "saved-element-properties-003",
        "v",
        &["coordStyle", "startPoint"],
    ),
    (
        "saved-element-properties-003",
        "s",
        &["outlyingIntersections", "keepTypeOnTransform"],
    ),
    ("saved-element-properties-003", "p", &["isMask"]),
    ("saved-element-properties-003", "n", &["slopeTriangleSize"]),
    (
        "saved-element-properties-004",
        "f",
        &[
            "tableview",
            "showOnAxis",
            "simplifyCoefficients",
            "lineStyle",
        ],
    ),
    (
        "saved-element-properties-004",
        "t",
        &["symbolic", "font", "isLaTeX", "startPoint"],
    ),
    ("saved-element-properties-005", "pie", &["tags/tag"]),
    (
        "saved-element-properties-extra-001",
        "h",
        &["levelOfDetailQuality"],
    ),
    ("saved-element-properties-extra-001", "s", &["parentLabel"]),
    (
        "saved-element-raster-properties-001",
        "anchoredImage",
        &["file", "interpolate", "cropBox"],
    ),
];

fn record_tag_witnesses(
    proof: &mut BTreeMap<&str, Value>,
    fixture: &str,
    source: &Value,
    export: &Value,
) {
    let witness = |label: &str, name: &str| {
        let original = &source["elementTags"][label][name];
        let written = &export["elementTags"][label][name];
        let reference = &source["reloadedTags"][label][name];
        let reloaded = &export["reloadedTags"][label][name];
        // The archive writer allocates its own names for raster assets.
        let hash = &source["rasterHashes"][label];
        let raster = name == "file" && hash.is_string() && hash == &export["rasterHashes"][label];
        if original.is_null()
            || written.is_null()
            || reloaded.is_null()
            || !(reference == reloaded || raster)
        {
            return None;
        }
        let mut value = json!({
            "fixture": fixture, "label": label, "source": original,
            "export": written, "reload": reloaded,
        });
        if raster {
            value["sha256"] = hash.clone();
        }
        Some(value)
    };

    for &(case, label, tags) in PROPERTY_CASES
        .iter()
        .filter(|(case, _, _)| *case == fixture)
    {
        for &tag in tags {
            if tag == "tempUserInput" {
                // `AlgoInputBox.compute` clears the pending input of a field
                // whose linked object is defined when the file is read, and
                // so does the import.
                let input = &source["elementTags"][label][tag];
                assert!(input[0]["eval"].is_string() && input[0]["display"].is_string());
                assert!(export["elementTags"][label][tag].is_null());
                assert!(source["reloadedTags"][label][tag].is_null());
                assert!(export["reloadedTags"][label][tag].is_null());
            } else {
                assert!(
                    witness(label, tag).is_some(),
                    "{case}: {label}.{tag} changed across the reference reload"
                );
            }
        }
    }

    for (label, tags) in source["elementTags"].as_object().unwrap() {
        for name in tags.as_object().unwrap().keys() {
            let tag = if name == "tags/tag" { "tag" } else { name };
            let Some(&tag) = ELEMENT_TAGS.iter().find(|&&key| key == tag) else {
                continue;
            };
            let std::collections::btree_map::Entry::Vacant(entry) = proof.entry(tag) else {
                continue;
            };
            if let Some(value) = witness(label, name) {
                entry.insert(value);
            }
        }
    }
}

const EXPORT_LIMIT_WITNESSES: &[(&str, &str, &str, &str)] = &[
    ("saved-export-limits-001", "P", "Point", "pointSize"),
    ("saved-export-limits-001", "P", "Point", "incrementY"),
    ("saved-export-limits-002", "v", "Vector", "startPoint"),
    ("saved-export-limits-003", "bars", "Number", "barImage"),
    ("saved-export-limits-003", "pie", "PieChart", "barImage"),
    ("saved-export-limits-004", "b", "Button", "file"),
    ("saved-export-limits-004", "field", "InputBox", "file"),
];

fn record_export_limit_witnesses(
    proof: &mut BTreeMap<&str, BTreeMap<&str, Value>>,
    failures: &mut Vec<String>,
    fixture: &str,
    source: &Value,
    export: &Value,
) {
    for &(_, label, kind, property) in EXPORT_LIMIT_WITNESSES
        .iter()
        .filter(|&&(case, ..)| case == fixture)
    {
        let mut hash = Value::Null;
        let chart_tag = |snapshot: &Value, stage: &str, key: &str| {
            snapshot[stage][label]["tags/tag"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|tag| tag["key"] == key && tag["barNumber"] == "2")
                .cloned()
                .unwrap_or(Value::Null)
        };
        let tag = |snapshot: &Value, stage: &str| {
            let tags = &snapshot[stage][label];
            if property == "barImage" {
                chart_tag(snapshot, stage, property)
            } else {
                tags[property].clone()
            }
        };
        let saved = tag(source, "elementTags");
        let written = tag(export, "elementTags");
        let reference = tag(source, "reloadedTags");
        let reloaded = tag(export, "reloadedTags");
        let evaluated = match property {
            "incrementY" => Some("pointIncrements"),
            "startPoint" => Some("vectorAnchors"),
            _ => None,
        };
        let agrees = if property == "barImage" {
            hash = source["chartRasterHashes"][label]["2"].clone();
            let fill = chart_tag(source, "reloadedTags", "barFillType");
            !fill.is_null()
                && fill == chart_tag(export, "reloadedTags", "barFillType")
                && hash.is_string()
                && hash == export["chartRasterHashes"][label]["2"]
                && reloaded["value"] == written["value"]
        } else if property == "file" {
            saved == written && reference == reloaded && saved == reference
        } else {
            reference == reloaded
                && evaluated.is_none_or(|key| {
                    !source[key][label].is_null() && source[key][label] == export[key][label]
                })
        };
        assert!(
            !saved.is_null() && !reference.is_null(),
            "{fixture}: missing reference {label}.{property}"
        );
        if !agrees || written.is_null() || reloaded.is_null() {
            failures.push(format!(
                "{fixture}: {label}.{property} changed: {reference} -> {reloaded}"
            ));
            continue;
        }
        let mut witness = json!({
            "fixture": fixture, "label": label, "source": saved,
            "export": written, "reload": reloaded,
        });
        if !hash.is_null() {
            witness["sha256"] = hash;
        }
        if let Some(key) = evaluated {
            witness["value"] = export[key][label].clone();
        }
        proof.entry(kind).or_default().insert(property, witness);
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_the_button_menu_and_a_preset_shared_by_chart_parts() {
    use geo_app_core::fill::PRESET_IMAGES;
    let mut wb = Workbench::from_script(
        "pie = PieChart({1,3,2})\nbars = BarChart({1,2,3}, {1,3,2})\nA = (0,0)\nk = Circle(A,2)",
    )
    .unwrap();
    let mut buttons = Vec::new();
    for (index, icon) in PRESET_IMAGES.iter().enumerate() {
        let label = format!("btn{}", index + 1);
        wb.run_line(&format!("{label} = Button(\"Run\")")).unwrap();
        wb.set_fill_preset(std::slice::from_ref(&label), 0, Some(icon))
            .unwrap();
        buttons.push(label);
    }
    let charts = ["pie".into(), "bars".into()];
    let icon = &PRESET_IMAGES[16];
    wb.set_fill_preset(&charts, 2, Some(icon)).unwrap();
    wb.set_fill_preset(&["k".into()], 0, Some(icon)).unwrap();
    let selected = wb.export_ggb(None).unwrap();
    wb.set_fill_preset(&buttons, 0, None).unwrap();
    wb.set_fill_preset(&charts, 2, None).unwrap();
    wb.set_fill_preset(&["k".into()], 0, None).unwrap();
    let cleared = wb.export_ggb(None).unwrap();
    let (selected, cleared) = review_oracle(&selected, &cleared);
    for stage in ["elementTags", "reloadedTags"] {
        for (label, preset) in buttons.iter().zip(&PRESET_IMAGES) {
            assert_eq!(
                selected[stage][label]["file"][0]["name"], preset.path,
                "{stage} {label}"
            );
            assert!(selected[stage][label]["objColor"][0].get("image").is_none());
            assert!(
                cleared[stage][label].get("file").is_none(),
                "{stage} {label}"
            );
            assert_eq!(
                cleared[stage][label]["objColor"][0]["alpha"]
                    .as_str()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap(),
                0.0
            );
        }
        assert_eq!(selected[stage]["k"]["objColor"][0]["image"], icon.path);
        assert_eq!(cleared[stage]["k"]["objColor"][0]["image"], "");
        for label in &charts {
            for (document, path) in [
                (&selected, Some(icon.path)),
                (&cleared, (stage == "elementTags").then_some("")),
            ] {
                let tags = document[stage][label]["tags/tag"].as_array().unwrap();
                let field = |key: &str| {
                    tags.iter()
                        .find(|tag| tag["barNumber"] == "2" && tag["key"] == key)
                        .and_then(|tag| tag["value"].as_str())
                };
                assert_eq!(field("barFillType"), Some("9"), "{stage} {label}");
                assert_eq!(field("barImage"), path, "{stage} {label}");
                assert!(document["chartRasterHashes"].get(label).is_none());
            }
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_increments_vector_anchors_chart_images_and_widget_files() {
    let mut failures = Vec::new();
    let mut proof = BTreeMap::new();
    for file in SAVED_CASES
        .iter()
        .filter(|file| file.starts_with("saved-export-limits-"))
    {
        let input = saved_review_file(file);
        let wb = review_workbench(&input);
        let bytes = wb.export_ggb(wb.file_view()).unwrap();
        let (source, export) = review_oracle(&input, &bytes);
        record_export_limit_witnesses(
            &mut proof,
            &mut failures,
            file.split_once('.').unwrap().0,
            &source,
            &export,
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const LIST_POINT_INCREMENTS: &str = "saved-export-point-increments-001.xml";

#[test]
fn point_list_increments_keep_the_reference_spelling() {
    let wb = review_workbench(&saved_review_file(LIST_POINT_INCREMENTS));
    let xml = exported_xml(&wb);
    assert_eq!(xml.matches("<incrementY ").count(), 3, "{xml}");
    for value in ["Length[L]", "Length[L] + 1", "Sum[L]"] {
        assert!(
            xml.contains(&format!(r#"<incrementY val="{value}"/>"#)),
            "{xml}"
        );
    }
}

#[test]
fn point_list_increment_length_survives_an_object_named_length() {
    let shadow = r#"<element type="numeric" label="Length"><value val="7"/></element>"#;
    for label in ["L", "L_{1}"] {
        let increment = format!(r#"<incrementY val="Length[{label}]"/>"#);
        let document = |extra: &str| {
            format!(
                r#"<geogebra><construction>
                  <expression label="{label}" exp="{{2, 4, 8}}"/>
                  <element type="list" label="{label}"/>
                  {extra}
                  <element type="point" label="P"><coords x="0" y="1" z="1"/>{increment}</element>
                </construction></geogebra>"#
            )
        };

        let loaded_with_shadow = review_workbench(document(shadow).as_bytes());
        assert!(loaded_with_shadow.construction().id("Length").is_some());
        assert!(
            exported_xml(&loaded_with_shadow).contains(&increment),
            "{label}"
        );

        let mut edited = review_workbench(document("").as_bytes());
        assert!(exported_xml(&edited).contains(&increment), "{label}");
        edited.run_line("Length = 7").unwrap();
        assert!(edited.construction().id("Length").is_some());
        assert!(exported_xml(&edited).contains(&increment), "{label}");
    }
}

#[test]
fn point_list_increment_length_alias_uses_canonical_spelling_when_it_fits() {
    let input = br#"<geogebra><construction>
      <expression label="L_{1}" exp="{2, 4, 8}"/>
      <element type="list" label="L_{1}"/>
      <element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="Length[L_1]"/></element>
    </construction></geogebra>"#;
    let wb = review_workbench(input);
    assert!(exported_xml(&wb).contains(r#"<incrementY val="Length[L_{1}]"/>"#));
}

#[test]
fn point_list_increment_length_alias_round_trips_at_the_attribute_limit() {
    use geo_import::xml::MAX_ATTRIBUTE_BYTES;

    let base = "l".repeat(MAX_ATTRIBUTE_BYTES - "Length[_1]".len());
    let label = format!("{base}_{{1}}");
    let value = format!("Length[{base}_1]");
    assert_eq!(value.len(), MAX_ATTRIBUTE_BYTES);
    assert!(label.len() < MAX_ATTRIBUTE_BYTES);
    assert_eq!("Length[]".len() + label.len(), MAX_ATTRIBUTE_BYTES + 2);

    // The list definition and element both fit the XML attribute cap.
    // Its short alias is one identifier token and the increment fits too.
    let input = format!(
        r#"<geogebra><construction>
          <expression label="{label}" exp="{{2, 4, 8}}"/>
          <element type="list" label="{label}"/>
          <element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="{value}"/></element>
        </construction></geogebra>"#
    );
    let wb = review_workbench(input.as_bytes());
    let xml = exported_xml(&wb);
    let increment = format!(r#"<incrementY val="{value}"/>"#);
    assert!(xml.contains(&increment));

    let reloaded = review_workbench(xml.as_bytes());
    let c = reloaded.construction();
    assert_eq!(c.kind(c.id(&label).unwrap()), Kind::List);
    assert!(exported_xml(&reloaded).contains(&increment));
}

#[test]
fn bracketed_segment_length_still_exports_in_point_arithmetic() {
    let wb = review_workbench(
        br#"<geogebra><construction>
      <element type="point" label="A"><coords x="0" y="0" z="1"/></element>
      <element type="point" label="B"><coords x="3" y="4" z="1"/></element>
      <command name="Segment"><input a0="A" a1="B"/><output a0="s"/></command>
      <element type="segment" label="s"/>
      <element type="point" label="P"><coords x="0" y="1" z="1"/>
        <incrementY val="Length[s] + 1"/>
      </element>
    </construction></geogebra>"#,
    );
    assert_eq!(
        wb.construction().kind(wb.construction().id("s").unwrap()),
        Kind::Segment
    );
    assert!(exported_xml(&wb).contains(r#"<incrementY val="Length(s) + 1"/>"#));
}

const SHADOWED_POINT_INCREMENTS: &str = "saved-export-point-increment-shadow-001.xml";
const SHADOWED_LIST_LENGTHS: [(&str, &str, f64); 4] = [
    ("P", "Length[L]", 3.0),
    ("Q", "Length[L] + 1", 4.0),
    ("R", "Length[L_{1}]", 3.0),
    ("S", "Length[L] + Length[L_{1}]", 6.0),
];

#[test]
fn point_list_length_arithmetic_survives_an_object_named_length() {
    let wb = review_workbench(&saved_review_file(SHADOWED_POINT_INCREMENTS));
    assert!(wb.construction().id("Length").is_some());
    let xml = exported_xml(&wb);
    for (label, value, _) in SHADOWED_LIST_LENGTHS {
        assert!(
            xml.contains(&format!(r#"<incrementY val="{value}"/>"#)),
            "{label}: {value} was dropped"
        );
    }
}

#[test]
fn point_list_length_arithmetic_survives_a_later_object_named_length() {
    let input = review_xml(
        SHADOWED_POINT_INCREMENTS,
        &[(r#"label="Length""#, r#"label="initial""#)],
    );
    let mut wb = review_workbench(&input);
    assert_eq!(exported_xml(&wb).matches("<incrementY ").count(), 4);
    wb.run_line("Length = 7").unwrap();
    assert_eq!(exported_xml(&wb).matches("<incrementY ").count(), 4);

    assert!(wb.delete(wb.construction().id("L_{1}").unwrap()));
    for replacement in [false, true] {
        if replacement {
            wb.run_line("L_{1} = (3, 4)").unwrap();
        }
        let xml = exported_xml(&wb);
        assert_eq!(xml.matches("<incrementY ").count(), 4);
        assert!(xml.contains(r#"<incrementY val="Length[L] + 1"/>"#));
        assert!(xml.contains(r#"<incrementY val="Length[{2, 4, 8}]"/>"#));
        assert!(xml.contains(r#"<incrementY val="Length[L] + Length[{2, 4, 8}]"/>"#));
        let again = review_workbench(&wb.export_ggb(None).unwrap());
        for (label, _, expected) in SHADOWED_LIST_LENGTHS {
            let c = again.construction();
            let step = again
                .file_tag(c.id(label).unwrap(), "incrementY", "val")
                .unwrap();
            assert_eq!(
                geo_kernel::expr::point_increment_value(c, step),
                Some(expected),
                "{step}"
            );
        }
    }

    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(exported_xml(&wb).matches("<incrementY ").count(), 4);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_shadowed_point_list_lengths() {
    let input = saved_review_file(SHADOWED_POINT_INCREMENTS);
    let wb = review_workbench(&input);
    let (source, exported) = review_oracle(&input, &wb.export_ggb(None).unwrap());
    for (label, value, expected) in SHADOWED_LIST_LENGTHS {
        for snapshot in [&source, &exported] {
            let actual = snapshot["pointIncrements"][label]
                .as_f64()
                .unwrap_or_else(|| panic!("{label}: missing reloaded increment"));
            assert!(numbers_agree(expected, actual), "{label}: {actual}");
            for tags in ["elementTags", "reloadedTags"] {
                assert_eq!(
                    snapshot[tags][label]["incrementY"][0]["val"], value,
                    "{label}"
                );
            }
        }
    }
}

const POINT_SUM_INCREMENT: &str = r#"<incrementY val="Sum[L]"/>"#;

#[test]
fn point_list_increment_sum_survives_an_object_named_sum() {
    let input = review_xml(
        LIST_POINT_INCREMENTS,
        &[(
            r#"<expression label="L" exp="{2, 4, 8}"/>"#,
            concat!(
                r#"<element type="numeric" label="Sum"><value val="7"/></element>"#,
                r#"<expression label="L" exp="{2, 4, 8}"/>"#,
            ),
        )],
    );
    let wb = review_workbench(&input);
    let c = wb.construction();
    assert_eq!(c.kind(c.id("Sum").unwrap()), Kind::Number);

    let xml = exported_xml(&wb);
    assert!(xml.contains(POINT_SUM_INCREMENT), "{xml}");
    let reloaded = review_workbench(xml.as_bytes());
    assert!(exported_xml(&reloaded).contains(POINT_SUM_INCREMENT));
}

#[test]
fn point_list_increment_sum_survives_a_later_object_named_sum() {
    let mut wb = review_workbench(&saved_review_file(LIST_POINT_INCREMENTS));
    assert!(exported_xml(&wb).contains(POINT_SUM_INCREMENT));

    wb.run_line("Sum = 7").unwrap();
    assert!(exported_xml(&wb).contains(POINT_SUM_INCREMENT));
    assert_eq!(wb.construction().arithmetic_value("Sum(2)"), Some(14.0));

    assert!(wb.delete(wb.construction().id("L").unwrap()));
    assert!(!exported_xml(&wb).contains(POINT_SUM_INCREMENT));
    wb.run_line("L = 2").unwrap();
    assert!(!exported_xml(&wb).contains(POINT_SUM_INCREMENT));

    assert!(wb.undo());
    assert!(wb.undo());
    assert!(exported_xml(&wb).contains(POINT_SUM_INCREMENT));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_shadowed_point_list_sum() {
    let input = saved_review_file("saved-export-point-increment-sum-shadow-001.xml");
    let wb = review_workbench(&input);
    let (source, exported) = review_oracle(&input, &wb.export_ggb(None).unwrap());
    for snapshot in [&source, &exported] {
        assert_eq!(snapshot["pointIncrements"]["P"].as_f64(), Some(14.0));
        for tags in ["elementTags", "reloadedTags"] {
            assert_eq!(snapshot[tags]["P"]["incrementY"][0]["val"], "Sum[L]");
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_increments_that_combine_sum_and_length() {
    let fixture = "saved-export-point-increment-sum-shadow-001.xml";
    let expression = "Sum[L] + Length[L]";
    let input = review_xml(fixture, &[("Sum[L]", expression)]);
    let wb = review_workbench(&input);
    let check = |wb: &Workbench| {
        assert_eq!(
            geo_kernel::expr::point_increment_value(wb.construction(), expression),
            Some(17.0)
        );
        assert!(exported_xml(wb).contains(expression));
    };
    check(&wb);
    let bytes = wb.export_ggb(None).unwrap();
    check(&review_workbench(&bytes));
    let (source, exported) = review_oracle(&input, &bytes);
    for snapshot in [&source, &exported] {
        assert_eq!(snapshot["pointIncrements"]["P"].as_f64(), Some(17.0));
    }
}

#[test]
fn point_list_increments_require_the_list_at_export() {
    use geo_import::export::{ggb, Definition, Presentation};
    // An unedited style may be transferred to another construction.
    // It must never pick up the magnitude of an unrelated point named L.
    let wb = review_workbench(&saved_review_file(LIST_POINT_INCREMENTS));
    let mut presentation = Presentation::default();
    for label in ["P", "Q", "R"] {
        presentation
            .object_styles
            .insert(label, wb.saved_style(label).unwrap());
    }
    for replacement in [false, true] {
        let mut c = Construction::new();
        let mut lines = vec![
            ("P", "P = (0, 1)", 0.0, 1.0),
            ("Q", "Q = (0, 2)", 0.0, 2.0),
            ("R", "R = (0, 3)", 0.0, 3.0),
        ];
        if replacement {
            lines.insert(0, ("L", "L = (3, 4)", 3.0, 4.0));
        }
        let mut outputs = Vec::new();
        for &(name, _, x, y) in &lines {
            c.add(name, Def::FreePoint { x, y }).unwrap();
            outputs.push([name.to_owned()]);
        }
        let definitions = lines
            .iter()
            .zip(&outputs)
            .map(|((_, line, _, _), labels)| Definition {
                line,
                outputs: labels,
            });
        let file = ggb(&c, definitions, &presentation).unwrap();
        let xml = geo_import::archive::extract_xml(&file).unwrap();
        assert_eq!(
            xml.matches("<element type=\"point\"").count(),
            lines.len(),
            "{xml}"
        );
        assert!(!xml.contains("<incrementY "), "{xml}");
    }
}

#[test]
fn point_list_increments_preserve_anonymous_values_on_delete_and_reuse() {
    let mut wb = review_workbench(&saved_review_file(LIST_POINT_INCREMENTS));
    assert_eq!(exported_xml(&wb).matches("<incrementY ").count(), 3);
    let list = wb.construction().id("L").unwrap();
    assert!(wb.delete(list));
    let check = |w: &Workbench| {
        let xml = exported_xml(w);
        assert_eq!(xml.matches("<incrementY ").count(), 3, "{xml}");
        assert!(!xml.contains("[L]"), "{xml}");
        let again = review_workbench(xml.as_bytes());
        for (label, expected) in [("P", 3.0), ("Q", 4.0), ("R", 14.0)] {
            let id = again.construction().id(label).unwrap();
            let step = again.file_tag(id, "incrementY", "val").unwrap();
            assert!(step.contains("{2, 4, 8}"), "{label} = {step}");
            assert_eq!(
                geo_kernel::expr::point_increment_value(again.construction(), step),
                Some(expected)
            );
        }
    };
    check(&wb);
    wb.run_line("L = (3, 4)").unwrap();
    assert_eq!(
        wb.construction().kind(wb.construction().id("L").unwrap()),
        Kind::Point
    );
    check(&wb);
    assert!(wb.undo());
    check(&wb);
    assert!(wb.undo());
    let xml = exported_xml(&wb);
    assert_eq!(xml.matches("<incrementY ").count(), 3);
    assert_eq!(xml.matches("[L]").count(), 3);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments_after_deletion() {
    let input = saved_review_file(LIST_POINT_INCREMENTS);
    let mut wb = review_workbench(&input);
    assert!(wb.delete(wb.construction().id("L").unwrap()));
    wb.run_line("L = (3, 4)").unwrap();
    let (source, exported) = review_oracle(&input, &wb.export_ggb(None).unwrap());
    for (label, expected) in [("P", 3.0), ("Q", 4.0), ("R", 14.0)] {
        for snapshot in [&source, &exported] {
            assert_eq!(
                snapshot["pointIncrements"][label].as_f64(),
                Some(expected),
                "{label}"
            );
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_steps_of_deleted_functions_and_constructions() {
    use geo_app_core::properties::Field;
    let mut wb = Workbench::from_script(
        "D = (5,1)\nE = (2,5)\nF = (1,1)\ns = Segment(D,E)\ng(x) = x^2\n\
         f = Derivative(g)\nh(x) = x+x(D)\np = Polygon(D,E,F)\nm = 2\nn = 3m\n\
         P = (0,0)\nQ = (1,1)\nR = (2,2)\nS = (3,3)\nT = (4,4)\nV = (5,5)",
    )
    .unwrap();
    for (point, step) in [
        ("P", "h(3)"),
        ("Q", "s/2"),
        ("R", "f(3)"),
        ("S", "p/2"),
        ("T", "2n*3"),
        ("V", "Sum[Zip[s*i,i,{1,2,3}]]"),
    ] {
        wb.edit_property(&[point.to_owned()], Field::VerticalIncrement, step, None)
            .unwrap();
    }
    let initial = wb.export_ggb(None).unwrap();
    for line in [
        "Delete(h)",
        "Delete(s)",
        "Delete(f)",
        "Delete(p)",
        "Delete(n)",
        "SetValue(D,(2,1))",
        "SetValue(m,3)",
        "h(x) = 900+x",
        "s = 0.1",
        "f(x) = 90+x",
        "p = 4",
        "n = 8",
    ] {
        wb.run_line(line).unwrap();
    }
    let file = wb.export_ggb(None).unwrap();
    // Desktop itself saves the now anonymous f(3) as Derivative[g],
    // without the argument. Its XML reader reports this one expression.
    let (before, after) = review_oracle_with(&initial, &file, &["--lenient", "--element-tags"]);
    assert_eq!(before["reported"], json!([]));
    let reports = after["reported"].as_array().unwrap();
    assert_eq!(reports.len(), 1);
    assert!(reports[0].as_str().unwrap().contains("Derivative[g]"));
    assert_eq!(
        before["pointIncrements"],
        json!({"P":8.,"Q":2.5,"R":6.,"S":4.,"T":36.,"V":30.})
    );
    assert_eq!(
        after["pointIncrements"],
        json!({"P":5.,"Q":2.,"R":"NaN","S":1.,"T":54.,"V":24.})
    );

    // Check both files with the strict reader as well, after replacing
    // the one step whose value is no longer numeric.
    wb.edit_property(&["R".to_owned()], Field::VerticalIncrement, "1", None)
        .unwrap();
    let (original, corrected) = review_oracle(&initial, &wb.export_ggb(None).unwrap());
    assert_eq!(original["pointIncrements"], before["pointIncrements"]);
    assert_eq!(
        corrected["pointIncrements"],
        json!({"P":5.,"Q":2.,"R":1.,"S":1.,"T":54.,"V":24.})
    );
}

const STEP_CACHED_DERIVATIVES: &str = r#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="q" exp="q(x) = 1/(x-n)" type="function"/><element type="function" label="q"/>
<expression label="h" exp="h(x) = sin(n*x)" type="function"/><element type="function" label="h"/>
<element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="Defined[Integral[Derivative[q], 0, 1]]"/></element>
<element type="point" label="Q"><coords x="1" y="1" z="1"/><incrementY val="Defined[Integral[h&apos;, 0, n]]"/></element>
<element type="point" label="R"><coords x="2" y="2" z="1"/><incrementY val="Integral[Derivative[q], 1, 1]"/></element>
<element type="point" label="S"><coords x="3" y="3" z="1"/><incrementY val="Integral[Derivative[h], 0, 0]"/></element>
<element type="point" label="T"><coords x="4" y="3" z="1"/><incrementY val="Defined[Derivative[h]]"/></element>
</construction></geogebra>"#;

#[test]
fn the_function_keeps_a_failed_step_derivative_under_its_original_symbols() {
    const OLD: &str = "Derivative[1 / (x - n),x,1]";
    const NEW: &str = "Derivative[1 / (x - m),x,1]";
    let check = |wb: &Workbench, expected: &[&str]| {
        let c = wb.construction();
        let mut got = c.nan_cas_keys(c.id("q").unwrap());
        got.sort_unstable();
        assert_eq!(got, expected);
        if let Some(id) = c.id("P") {
            let src = wb.file_tag(id, "incrementY", "val").unwrap();
            assert_eq!(c.vertical_increment(id, src), Some(0.));
        }
    };
    geo_kernel::expr::without_cas(|| {
        for rename in [true, false] {
            let mut wb = review_workbench(STEP_CACHED_DERIVATIVES.as_bytes());
            check(&wb, &[OLD]);
            if rename {
                wb.run_line(r#"Rename(n, "m")"#).unwrap();
                check(&wb, &[OLD]);
                wb = review_workbench(&wb.export_ggb(None).unwrap());
                check(&wb, &[NEW, OLD]);
            }
            wb.run_line("Delete(P)").unwrap();
            wb.run_line("Delete(R)").unwrap();
            assert!(wb.construction().id("P").is_none());
            assert!(wb.construction().id("R").is_none());
            let expected: &[&str] = if rename { &[NEW, OLD] } else { &[OLD] };
            check(&wb, expected);
            check(&review_workbench(&wb.export_ggb(None).unwrap()), expected);
        }
    });
}

#[test]
fn the_nan_result_of_a_symbolic_derivative_is_rebound_after_a_file_read() {
    fn check(wb: &Workbench, restored: bool) {
        let c = wb.construction();
        let want = if restored {
            [1., 1., 0., 0., 0.]
        } else {
            [0., 0., f64::NAN, f64::NAN, 0.]
        };
        assert_eq!(wb.file_import_losses(), (0, 0));
        for (name, expected) in INTEGRAL_LABELS.into_iter().zip(want) {
            let id = c.id(name).unwrap();
            let src = wb.file_tag(id, "incrementY", "val").unwrap();
            let got = c.vertical_increment(id, src).unwrap();
            assert!(
                got == expected || (got.is_nan() && expected.is_nan()),
                "{name} {src}: {got} expected {expected}"
            );
        }
        for (name, key) in [
            ("h", "Derivative[sin(n x),x,1]"),
            ("q", "Derivative[1 / (x - n),x,1]"),
        ] {
            assert_eq!(c.nan_cas_keys(c.id(name).unwrap()), [key]);
        }
    }
    geo_kernel::expr::without_cas(|| {
        let mut wb = review_workbench(STEP_CACHED_DERIVATIVES.as_bytes());
        check(&wb, false);
        let initial = wb.export_ggb(None).unwrap();
        check(&wb, false);
        check(&review_workbench(&initial), true);
        let n = wb.construction().id("n").unwrap();
        for v in [1., 3.] {
            assert!(wb.set_number(n, v));
            check(&wb, false);
        }
        let bytes = wb.export_ggb(None).unwrap();
        let read = review_workbench(&bytes);
        check(&read, true);
        check(&review_workbench(&read.export_ggb(None).unwrap()), true);
    });
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_same_cached_derivatives_in_point_steps() {
    let (initial, edited) = geo_kernel::expr::without_cas(|| {
        let mut wb = review_workbench(STEP_CACHED_DERIVATIVES.as_bytes());
        let before = wb.export_ggb(None).unwrap();
        let n = wb.construction().id("n").unwrap();
        assert!(wb.set_number(n, 1.));
        assert!(wb.set_number(n, 3.));
        (before, wb.export_ggb(None).unwrap())
    });
    let (before, after) = review_oracle(&initial, &edited);
    for record in [before, after] {
        assert_eq!(record["reported"], json!([]));
        assert_eq!(
            record["pointIncrements"],
            json!({"P":1.0,"Q":1.0,"R":0.0,"S":0.0,"T":0.0})
        );
    }
}

const STEP_INTEGRALS: &str = r#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="f" exp="f(x) = n*x" type="function"/><element type="function" label="f"/>
<expression label="g" exp="g(x) = x^3+n*x^2-1" type="function"/><element type="function" label="g"/>
<expression label="K" exp="{1,n,3}"/><element type="list" label="K"/>
<element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="Integral[f, 0, n]"/></element>
<element type="point" label="Q"><coords x="1" y="1" z="1"/><incrementY val="IntegralBetween[g, f, 0, n]"/></element>
<element type="point" label="R"><coords x="2" y="2" z="1"/><incrementY val="Integral[Derivative[g], 0, 1]"/></element>
<element type="point" label="S"><coords x="3" y="3" z="1"/><incrementY val="Sum[Zip[Integral[f, 0, k], k, K]]"/></element>
<element type="point" label="T"><coords x="4" y="3" z="1"/><incrementY val="Integral[g&apos;(x), 0, 1]"/></element>
</construction></geogebra>"#;

const INTEGRAL_LABELS: [&str; 5] = ["P", "Q", "R", "S", "T"];
const INITIAL_AREAS: [f64; 5] = [4., 10. / 3., 3., 14., 3.];
const EDITED_AREAS: [f64; 5] = [13.5, 30.75, 4., 28.5, 4.];

#[test]
fn the_integrand_and_each_zip_bound_follow_the_number_through_export() {
    fn check(w: &Workbench, want: [f64; 5]) {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        for (name, expected) in INTEGRAL_LABELS.into_iter().zip(want) {
            let id = c.id(name).unwrap();
            let src = w.file_tag(id, "incrementY", "val").unwrap();
            let got = c.vertical_increment(id, src).unwrap();
            assert!(
                (got - expected).abs() <= 1e-9,
                "{src} got {got} expected {expected}"
            );
        }
    }
    let mut wb = review_workbench(STEP_INTEGRALS.as_bytes());
    check(&wb, INITIAL_AREAS);
    let initial = wb.export_ggb(None).unwrap();
    check(&review_workbench(&initial), INITIAL_AREAS);
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    check(&wb, [0.5, -11. / 12., 2., 5.5, 2.]);
    assert!(wb.set_number(n, 3.));
    check(&wb, EDITED_AREAS);
    let bytes = wb.export_ggb(None).unwrap();
    check(&wb, EDITED_AREAS);
    check(&review_workbench(&bytes), EDITED_AREAS);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_function_derivatives_and_nested_bounds_in_saved_point_steps() {
    let mut wb = review_workbench(STEP_INTEGRALS.as_bytes());
    let initial = wb.export_ggb(None).unwrap();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    assert!(wb.set_number(n, 3.));
    let bytes = wb.export_ggb(None).unwrap();
    let (before, after) = review_oracle(&initial, &bytes);
    for (record, want) in [(before, INITIAL_AREAS), (after, EDITED_AREAS)] {
        assert_eq!(record["reported"], json!([]));
        let steps = &record["pointIncrements"];
        assert_eq!(steps.as_object().unwrap().len(), INTEGRAL_LABELS.len());
        for (key, expected) in INTEGRAL_LABELS.into_iter().zip(want) {
            let got = steps[key].as_f64().unwrap();
            assert!(
                (got - expected).abs() <= 1e-9,
                "{key} got {got} expected {expected}"
            );
        }
    }
}

const STEP_PRIMES: &str = r#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="f" exp="f(x) = n*x" type="function"/><element type="function" label="f"/>
<expression label="f&apos;" exp="f&apos;(x) = x^2+n" type="function"/><element type="function" label="f&apos;"/>
<expression label="h" exp="h(x) = DataFunction[{0,1,2,3}, {1,2,4,8},x]" type="function"/><element type="function" label="h"/>
<element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="f’(3)"/></element>
<element type="point" label="Q"><coords x="1" y="1" z="1"/><incrementY val="f&apos;(3)"/></element>
<element type="point" label="R"><coords x="2" y="2" z="1"/><incrementY val="h(n / 2)"/></element>
<element type="point" label="S"><coords x="3" y="3" z="1"/><incrementY val="f&apos;&apos;(1)"/></element>
<element type="point" label="T"><coords x="4" y="3" z="1"/><incrementY val="Length[&quot;f’&quot;] + f’(3)"/></element>
</construction></geogebra>"#;

#[test]
fn the_xml_writer_normalizes_primes_in_point_steps_only_outside_text() {
    fn steps(w: &Workbench) -> [f64; 5] {
        let c = w.construction();
        ["P", "Q", "R", "S", "T"].map(|name| {
            let id = c.id(name).unwrap();
            let src = w.file_tag(id, "incrementY", "val").unwrap();
            c.vertical_increment(id, src).unwrap()
        })
    }
    // A named f' takes precedence over differentiation only with
    // the same apostrophe. Desktop writes a straight prime either
    // way. h retains the sampled cells from the saved DataFunction.
    let mut wb = review_workbench(STEP_PRIMES.as_bytes());
    assert_eq!(wb.file_import_losses(), (0, 0));
    assert_eq!(steps(&wb), [2., 11., 2., 0., 4.]);
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    assert_eq!(steps(&wb), [1., 10., 1.5, 0., 3.]);
    assert!(wb.set_number(n, 3.));
    assert_eq!(steps(&wb), [3., 12., 3., 0., 5.]);
    let bytes = wb.export_ggb(None).unwrap();
    assert_eq!(steps(&wb), [3., 12., 3., 0., 5.]);
    let reopened = review_workbench(&bytes);
    assert_eq!(reopened.file_import_losses(), (0, 0));
    assert_eq!(steps(&reopened), [12., 12., 3., 0., 14.]);
    let id = reopened.construction().id("T").unwrap();
    assert_eq!(
        reopened.file_tag(id, "incrementY", "val"),
        Some(r#"Length["f’"] + f'(3)"#)
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_saved_prime_as_the_named_function_in_a_point_step() {
    let mut wb = review_workbench(STEP_PRIMES.as_bytes());
    let initial = wb.export_ggb(None).unwrap();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    assert!(wb.set_number(n, 3.));
    let bytes = wb.export_ggb(None).unwrap();
    let (before, after) = review_oracle(&initial, &bytes);
    assert_eq!(before["reported"], json!([]));
    assert_eq!(after["reported"], json!([]));
    assert_eq!(
        before["pointIncrements"],
        json!({"P":11.,"Q":11.,"R":2.,"S":0.,"T":13.})
    );
    assert_eq!(
        after["pointIncrements"],
        json!({"P":12.,"Q":12.,"R":3.,"S":0.,"T":14.})
    );
}

const STEP_BRANCHES: &str = r#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="K" exp="{1,2,3}"/><element type="list" label="K"/>
<expression label="L" exp="{n,&quot;a&quot;,3}"/><element type="list" label="L"/>
<expression label="T" exp="{&quot;a&quot;,n,3}"/><element type="list" label="T"/>
<element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="If[n ≟ 2, 0, Element[L, n]] + 1"/></element>
<element type="point" label="Q"><coords x="1" y="1" z="1"/><incrementY val="If[n &gt; 1, Sum[K], Element[L, n]]"/></element>
<element type="point" label="R"><coords x="2" y="2" z="1"/><incrementY val="If[n &gt; 1, Element[T, n], 0]"/></element>
<element type="point" label="S"><coords x="3" y="3" z="1"/><incrementY val="n + Element[T, n]"/></element>
</construction></geogebra>"#;

#[test]
fn point_list_increments_remember_a_text_branch_only_while_the_file_stays_open() {
    fn steps(w: &Workbench) -> [f64; 4] {
        let c = w.construction();
        ["P", "Q", "R", "S"].map(|label| {
            let id = c.id(label).unwrap();
            let src = w.file_tag(id, "incrementY", "val").unwrap();
            c.vertical_increment(id, src).unwrap()
        })
    }
    let mut wb = review_workbench(STEP_BRANCHES.as_bytes());
    assert_eq!(wb.file_import_losses(), (0, 0));
    assert_eq!(steps(&wb), [1., 6., 2., 4.]);
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    let [p, q, r, s] = steps(&wb);
    assert!(p.is_nan() && q.is_nan() && s.is_nan());
    assert_eq!(r, 0.);
    assert!(wb.set_number(n, 3.));
    let [p, q, r, s] = steps(&wb);
    assert!(p.is_nan());
    assert_eq!([q, r, s], [6., 3., 6.]);
    let bytes = wb.export_ggb(None).unwrap();
    let reopened = review_workbench(&bytes);
    assert_eq!(reopened.file_import_losses(), (0, 0));
    assert_eq!(steps(&reopened), [4., 6., 3., 6.]);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments_with_a_different_conditional_branch() {
    let mut wb = review_workbench(STEP_BRANCHES.as_bytes());
    let initial = wb.export_ggb(None).unwrap();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    assert!(wb.set_number(n, 3.));
    let bytes = wb.export_ggb(None).unwrap();
    let (before, after) = review_oracle(&initial, &bytes);
    assert_eq!(before["reported"], json!([]));
    assert_eq!(after["reported"], json!([]));
    assert_eq!(
        before["pointIncrements"],
        json!({"P":1.,"Q":6.,"R":2.,"S":4.})
    );
    assert_eq!(
        after["pointIncrements"],
        json!({"P":4.,"Q":6.,"R":3.,"S":6.})
    );
}

const MIXED_STEPS: &[u8] = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="K" exp="{1,2,3}"/><element type="list" label="K"/>
<expression label="L" exp="{n,&quot;a&quot;,3}"/><element type="list" label="L"/>
<expression label="T" exp="{&quot;a&quot;,n,3}"/><element type="list" label="T"/>
<expression label="B" exp="{n,true,3}"/><element type="list" label="B"/>
<element type="point" label="P"><coords x="0" y="1" z="1"/><incrementY val="Element[T,n]"/></element>
<element type="point" label="Q"><coords x="1" y="1" z="1"/><incrementY val="Sum[If[n &gt; 1,K,L]]"/></element>
<element type="point" label="R"><coords x="2" y="2" z="1"/><incrementY val="Element[L,n]"/></element>
<element type="point" label="S"><coords x="3" y="3" z="1"/><incrementY val="Sum[B]"/></element>
</construction></geogebra>"#;

#[test]
fn point_list_increments_keep_mixed_steps_until_a_file_read() {
    fn step(w: &Workbench, label: &str) -> Option<f64> {
        let c = w.construction();
        let val = w.file_tag(c.id(label).unwrap(), "incrementY", "val")?;
        geo_kernel::expr::point_increment_value(c, val)
    }
    let imported = geo_import::import(MIXED_STEPS).unwrap();
    assert_eq!(imported.load_warnings.len(), 1, "{:?}", imported.notes);
    assert!(imported
        .notes
        .iter()
        .any(|note| note.contains("incrementY of `R`") && note.contains("NaN")));
    let mut wb = review_workbench(MIXED_STEPS);
    assert_eq!(wb.file_import_losses(), (0, 0));
    assert_eq!(step(&wb, "P"), Some(2.));
    assert_eq!(step(&wb, "Q"), Some(6.));
    assert!(step(&wb, "R").is_some_and(f64::is_nan));
    assert_eq!(step(&wb, "S"), Some(6.));
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    for label in ["P", "Q", "R"] {
        assert!(step(&wb, label).is_some_and(f64::is_nan), "{label}");
    }
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert_eq!(xml.matches("<incrementY ").count(), 4, "{xml}");
    assert!(
        xml.contains("Element[T,n]") && xml.contains("Sum[If["),
        "{xml}"
    );
    assert_eq!(xml.matches(r#"<incrementY val="NaN""#).count(), 1, "{xml}");
    assert!(wb.set_number(n, 3.));
    assert_eq!(step(&wb, "P"), Some(3.));
    assert_eq!(step(&wb, "Q"), Some(6.));
    assert!(step(&wb, "R").is_some_and(f64::is_nan));
    assert_eq!(step(&wb, "S"), Some(7.));

    let reimported = geo_import::import(&bytes).unwrap();
    assert_eq!(reimported.load_warnings.len(), 2, "{:?}", reimported.notes);
    assert!(reimported
        .notes
        .iter()
        .any(|note| note.contains("incrementY of `P`") && note.contains("NaN")));
    assert!(reimported
        .notes
        .iter()
        .any(|note| note.contains("incrementY of `Q`") && note.contains("unsupported")));
    let mut read = review_workbench(&bytes);
    assert!(read.set_number(read.construction().id("n").unwrap(), 3.));
    assert!(step(&read, "P").is_some_and(f64::is_nan));
    assert_eq!(step(&read, "Q"), None);
    assert!(step(&read, "R").is_some_and(f64::is_nan));
    assert_eq!(step(&read, "S"), Some(7.));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments_after_mixed_list_edits() {
    let mut wb = review_workbench(MIXED_STEPS);
    assert!(wb.set_number(wb.construction().id("n").unwrap(), 1.));
    let bytes = wb.export_ggb(None).unwrap();
    // This input deliberately changes the class of two expressions
    // during the edit. Desktop logs the diagnostics below, then keeps
    // all nine objects. Compare the diagnostics and the values.
    let (before, after) = review_oracle_with(MIXED_STEPS, &bytes, &["--lenient", "--element-tags"]);
    assert_eq!(before["objects"].as_object().unwrap().len(), 9);
    assert_eq!(after["objects"].as_object().unwrap().len(), 9);
    let initial_notes = before["reported"].as_array().unwrap();
    let edited_notes = after["reported"].as_array().unwrap();
    assert_eq!(initial_notes.len(), 1);
    assert!(initial_notes[0].as_str().unwrap().contains("Element[L,n]"));
    assert_eq!(edited_notes.len(), 2);
    for note in edited_notes {
        assert!(note
            .as_str()
            .unwrap()
            .contains("Illegal argument: List If(n > 1, K, L)"));
    }
    assert!(edited_notes
        .iter()
        .any(|n| n.as_str().unwrap().contains("Element[T,n]")));
    let initial = &before["pointIncrements"];
    let edited = &after["pointIncrements"];
    assert_eq!(initial["P"], 2.);
    assert_eq!(initial["Q"], 6.);
    assert_eq!(initial["R"], "NaN");
    assert_eq!(initial["S"], 6.);
    assert_eq!(edited["P"], "NaN");
    assert!(edited.get("Q").is_none());
    assert_eq!(edited["R"], "NaN");
    assert_eq!(edited["S"], 5.);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments_cleanly_after_type_recovery() {
    // When the index comes back to a number before the file is saved,
    // a fresh reader accepts the file without any warnings.
    let mut wb = review_workbench(MIXED_STEPS);
    let initial = wb.export_ggb(None).unwrap();
    let n = wb.construction().id("n").unwrap();
    assert!(wb.set_number(n, 1.));
    assert!(wb.set_number(n, 3.));
    let bytes = wb.export_ggb(None).unwrap();
    let (before, after) = review_oracle(&initial, &bytes);
    assert_eq!(before["reported"], json!([]));
    assert_eq!(after["reported"], json!([]));
    assert_eq!(
        before["pointIncrements"],
        json!({"P":2.,"Q":6.,"R":"NaN","S":6.})
    );
    assert_eq!(
        after["pointIncrements"],
        json!({"P":3.,"Q":6.,"R":"NaN","S":7.})
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments_from_function_bodies_and_rows() {
    let xml = br#"<geogebra format="5.0"><construction>
<expression label="n" exp="2"/><element type="numeric" label="n"><value val="2"/></element>
<expression label="L" exp="{2,n,8}"/><element type="list" label="L"/>
<expression label="M" exp="{{1,n},{3,5}}"/><element type="list" label="M"/>
<expression label="f" exp="f(x) = x^2 + n" type="function"/><element type="function" label="f"/>
<element type="point" label="A"><coords x="0" y="0" z="1"/><incrementY val="Sum[f(L)]"/></element>
<element type="point" label="B"><coords x="1" y="1" z="1"/><incrementY val="Sum[Zip[f(k),k,L]]"/></element>
<element type="point" label="C"><coords x="2" y="2" z="1"/><incrementY val="Sum[Flatten[f(M)]]"/></element>
<element type="point" label="D"><coords x="3" y="3" z="1"/><incrementY val="Length[f*L]"/></element>
</construction></geogebra>"#;
    let mut wb = review_workbench(xml);
    wb.rename_object("L", "R").unwrap();
    wb.rename_object("f", "h").unwrap();
    assert!(wb.set_number(wb.construction().id("n").unwrap(), 3.0));
    let bytes = wb.export_ggb(None).unwrap();
    let (before, after) = review_oracle(xml, &bytes);
    for (label, initial, edited) in [
        ("A", 78.0, 86.0),
        ("B", 78.0, 86.0),
        ("C", 47.0, 56.0),
        ("D", 3.0, 3.0),
    ] {
        for (snapshot, expected) in [(&before, initial), (&after, edited)] {
            assert_eq!(
                snapshot["pointIncrements"][label].as_f64(),
                Some(expected),
                "{label}"
            );
        }
        let id = wb.construction().id(label).unwrap();
        let step = wb.file_tag(id, "incrementY", "val").unwrap();
        assert_eq!(
            geo_kernel::expr::point_increment_value(wb.construction(), step),
            Some(edited)
        );
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_point_list_increments() {
    let input = saved_review_file(LIST_POINT_INCREMENTS);
    let wb = review_workbench(&input);
    let (source, exported) = review_oracle(&input, &wb.export_ggb(None).unwrap());
    for (label, expected) in [("P", 3.0), ("Q", 4.0), ("R", 14.0)] {
        for snapshot in [&source, &exported] {
            let value = snapshot["pointIncrements"][label]
                .as_f64()
                .unwrap_or_else(|| panic!("{label}: missing reloaded increment"));
            assert!(numbers_agree(expected, value), "{label}: {value}");
        }
        assert_eq!(
            source["elementTags"][label]["incrementY"],
            exported["elementTags"][label]["incrementY"],
            "{label}: saved XML"
        );
        assert_eq!(
            source["reloadedTags"][label]["incrementY"],
            exported["reloadedTags"][label]["incrementY"],
            "{label}"
        );
    }
}

fn saved_review_file(file: &str) -> Vec<u8> {
    fs::read(repo_root().join("golden/ggb/saved").join(file)).unwrap()
}

fn review_xml(file: &str, changes: &[(&str, &str)]) -> Vec<u8> {
    let mut xml = String::from_utf8(saved_review_file(file)).unwrap();
    for &(from, to) in changes {
        assert!(xml.contains(from), "{file}: missing {from}");
        xml = xml.replacen(from, to, 1);
    }
    xml.into_bytes()
}

const STYLED_X: &[u8] = br#"<geogebra format="5.0"><construction>
<element type="point" label="Q"><coords x="3" y="4" z="1"/></element>
<element type="point" label="X"><show object="true" label="true"/><objColor r="50" g="60" b="70" alpha="0"/><layer val="4"/><caption val="pin"/><coords x="2" y="3" z="1"/></element>
</construction></geogebra>"#;

#[test]
fn parametric_line_replacing_a_point_survives_reload_and_undo() {
    // AlgebraProcessor followed by an XML read at 112919f. X keeps
    // its layer, colour, caption and dependency on the point Q.
    let mut wb = review_workbench(STYLED_X);
    let check = |w: &Workbench, offset: f64| {
        let c = w.construction();
        let x = c.id("X").unwrap();
        assert_eq!(w.file_import_losses(), (0, 0));
        assert!(c.id("eq1").is_none() && c.id("M").is_none());
        assert_eq!(c.kind(x), Kind::Line);
        assert!(c.is_parametric_line(x));
        assert_eq!(
            c.value(x),
            geo_kernel::Value::Line {
                a: -1.,
                b: 0.,
                c: offset
            }
        );
        let imported = w.saved_style("X").unwrap();
        assert_eq!(
            c.drawing_style(x).color.or(imported.color),
            Some([50, 60, 70])
        );
        assert_eq!(c.drawing_style(x).layer, 4);
        assert_eq!(imported.caption, "pin");
    };
    wb.run_line("X = (x(Q) + 1, M)").unwrap();
    check(&wb, 4.);
    assert!(wb.undo());
    assert_eq!(
        wb.construction().kind(wb.construction().id("X").unwrap()),
        Kind::Point
    );
    assert!(wb.redo());
    check(&wb, 4.);
    let bytes = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(r#"<expression label="X" exp="X = "#), "{xml}");
    assert!(xml.contains(r#"<element type="line" label="X""#), "{xml}");
    let mut reloaded = review_workbench(&bytes);
    check(&reloaded, 4.);
    assert!(reloaded.move_point(reloaded.construction().id("Q").unwrap(), 5., 6.));
    check(&reloaded, 6.);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_parametric_line_that_replaced_a_point() {
    // The expression, equation form and coordinates emitted by the
    // Java XML writer after entering X=(x(Q)+1,M) on the styled point.
    let reference=br#"<geogebra format="5.0"><construction>
<element type="point" label="Q"><coords x="3" y="4" z="1"/></element>
<expression label="X" exp="X = (x(Q) + 1, M)" type="line"/>
<element type="line" label="X"><show object="true" label="true"/><objColor r="50" g="60" b="70" alpha="0"/><layer val="4"/><caption val="pin"/><lineStyle thickness="5" type="0" typeHidden="1"/><eqnStyle style="user"/><coords x="-1" y="0" z="4"/></element>
</construction></geogebra>"#;
    let mut wb = review_workbench(STYLED_X);
    wb.run_line("X = (x(Q) + 1, M)").unwrap();
    let (source, export) = review_oracle(reference, &wb.export_ggb(None).unwrap());
    assert_eq!(source["objects"]["X"]["type"], "line");
    assert_eq!(source["objects"]["X"]["defined"], true);
    assert_eq!(export["objects"]["X"], source["objects"]["X"]);
    assert!(export["objects"].get("eq1").is_none());
    for name in ["coords", "objColor", "layer", "caption", "eqnStyle"] {
        let expected = &source["reloadedTags"]["X"][name];
        assert!(!expected.is_null(), "{name}");
        assert_eq!(&export["reloadedTags"]["X"][name], expected, "{name}");
    }
}

#[test]
fn entering_a_parametric_line_in_an_opened_file_with_no_x_allocates_a_label() {
    let source = br#"<geogebra format="5.0"><construction>
<element type="point" label="Q"><coords x="3" y="4" z="1"/></element>
</construction></geogebra>"#;
    let mut wb = review_workbench(source);
    wb.run_line("X = (x(Q)+1, M)").unwrap();
    let bytes = wb.export_ggb(None).unwrap();
    let read = review_workbench(&bytes);
    for w in [&wb, &read] {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        assert_eq!(
            c.value(c.id("eq1").unwrap()),
            geo_kernel::Value::Line {
                a: -1.,
                b: 0.,
                c: 4.
            }
        );
        assert!(c.id("X").is_none() && c.id("M").is_none());
    }
}

#[test]
fn a_parametric_line_can_replace_an_ordinary_line_and_change_back() {
    // Desktop keeps the equation style of the original line, including
    // implicit for a line through two points and user for a typed equation.
    use geo_kernel::kernel::EquationForm;
    for (initial, form) in [
        ("X: y=2x+1", EquationForm::User),
        ("X = Line(A,B)", EquationForm::Implicit),
    ] {
        let mut wb =
            Workbench::from_script(&format!("A=(0,0)\nB=(1,1)\n{initial}\np=x(X)")).unwrap();
        let check = |w: &Workbench, abc: (f64, f64, f64), parametric| {
            let c = w.construction();
            let x = c.id("X").unwrap();
            assert!(c.id("eq1").is_none());
            assert_eq!(c.is_parametric_line(x), parametric);
            assert_eq!(c.equation_form(x), Some(&form));
            assert_eq!(
                c.value(x),
                geo_kernel::Value::Line {
                    a: abc.0,
                    b: abc.1,
                    c: abc.2
                }
            );
            assert_eq!(
                c.value(c.id("p").unwrap()),
                geo_kernel::Value::Number(abc.0)
            );
        };
        let snapshot = |w: &Workbench| {
            let c = w.construction();
            let x = c.id("X").unwrap();
            (
                c.value(x),
                c.equation_form(x).cloned(),
                c.is_parametric_line(x),
                c.value(c.id("p").unwrap()),
            )
        };
        for (input, abc, parametric) in [
            ("X=(1,t)", (-1., 0., 1.), true),
            ("X: y=2x+1", (-2., 1., -1.), false),
            ("X=(2t,3t+1)", (-3., 2., -2.), true),
            ("X=Line(A,B)", (-1., 1., 0.), false),
        ] {
            let before = snapshot(&wb);
            wb.run_line(input)
                .unwrap_or_else(|e| panic!("{initial} then {input}: {e}"));
            check(&wb, abc, parametric);
            assert!(wb.undo());
            assert_eq!(snapshot(&wb), before, "undo {input}");
            assert!(wb.redo());
            check(&wb, abc, parametric);
            let bytes = wb.export_ggb(None).unwrap();
            wb = review_workbench(&bytes);
            check(&wb, abc, parametric);
        }
        let b = wb.construction().id("B").unwrap();
        assert!(wb.move_point(b, 1., 2.));
        check(&wb, (-2., 1., 0.), false);
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_a_redefined_line_with_its_original_implicit_form() {
    // At 112919f each replacement keeps the implicit form inherited from
    // Line(A,B), even after reopening the file. The dependent p reads
    // the first coefficient, not the x-intercept.
    let reference = br#"<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="0" y="0" z="1"/></element>
<element type="point" label="B"><coords x="1" y="1" z="1"/></element>
<expression label="X" exp="X = ((2 * t), (3 * t) + 1)" type="line"/>
<element type="line" label="X"><show object="true" label="true"/><eqnStyle style="implicit"/><coords x="-3" y="2" z="-2"/></element>
<expression label="p" exp="x(X)" type="numeric"/>
<element type="numeric" label="p"><value val="-3"/></element>
</construction></geogebra>"#;
    let mut wb = Workbench::from_script("A=(0,0)\nB=(1,1)\nX=Line(A,B)\np=x(X)").unwrap();
    for edit in ["X=(1,t)", "X: y=2x+1", "X=(2t,3t+1)"] {
        wb.run_line(edit).unwrap();
    }
    let (source, export) = review_oracle(reference, &wb.export_ggb(None).unwrap());
    assert!(export["objects"].get("eq1").is_none());
    for name in ["X", "p"] {
        let expected = &source["objects"][name];
        assert_eq!(expected["defined"], true);
        assert_eq!(&export["objects"][name], expected, "{name}");
    }
    for name in ["coords", "eqnStyle"] {
        let expected = &source["reloadedTags"]["X"][name];
        assert!(!expected.is_null());
        assert_eq!(&export["reloadedTags"]["X"][name], expected, "{name}");
    }
}

#[test]
fn a_parametric_line_entered_before_x_stays_separate_in_the_file() {
    let mut wb = Workbench::default();
    wb.run_line("X=(1,t)").unwrap();
    wb.run_line("X=(3,4)").unwrap();
    wb.run_line("X=(t,5)").unwrap();
    let bytes = wb.export_ggb(None).unwrap();
    let read = review_workbench(&bytes);
    for w in [&wb, &read] {
        assert_eq!(w.file_import_losses(), (0, 0));
        let c = w.construction();
        assert_eq!(
            c.value(c.id("eq1").unwrap()),
            geo_kernel::Value::Line {
                a: -1.,
                b: 0.,
                c: 1.
            }
        );
        assert_eq!(
            c.value(c.id("X").unwrap()),
            geo_kernel::Value::Line {
                a: 0.,
                b: 1.,
                c: -5.
            }
        );
        assert!(c.id("t").is_none() && c.id("eq2").is_none());
    }
}

fn review_workbench(input: &[u8]) -> Workbench {
    let mut wb = Workbench::default();
    wb.load_for_export(input, "property review").unwrap();
    wb
}

fn review_oracle(source: &[u8], exported: &[u8]) -> (Value, Value) {
    review_oracle_with(source, exported, &["--element-tags"])
}

fn review_oracle_with(source: &[u8], exported: &[u8], args: &[&str]) -> (Value, Value) {
    let scratch = Scratch::new("property-review");
    for (name, bytes) in [("source", source), ("export", exported)] {
        let bytes = if geo_import::archive::is_zip(bytes) {
            bytes.to_vec()
        } else {
            archive(bytes, None)
        };
        fs::write(scratch.0.join(format!("{name}.ggb")), bytes).unwrap();
    }
    let result = oracle_command(args, &scratch.0).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let read = |name| {
        serde_json::from_slice(&fs::read(scratch.0.join(format!("{name}.ggb.snapshot"))).unwrap())
            .unwrap()
    };
    (read("source"), read("export"))
}

const SAVED_SPREADSHEET_TRACE: &[u8] = br#"<geogebra format="5.0">
<construction>
  <element type="numeric" label="n">
    <value val="7"/>
    <autocolor val="true"/>
    <spreadsheetTrace val="true" traceColumn1="1" traceColumn2="1"
        traceRow1="2" traceRow2="6" tracingRow="4" numRows="4" headerOffset="1"
        doColumnReset="false" doRowLimit="true" showLabel="true"
        showTraceList="false" doTraceGeoCopy="false"/>
  </element>
</construction>
</geogebra>"#;

#[test]
fn the_export_preserves_active_spreadsheet_traces() {
    let source = review_workbench(SAVED_SPREADSHEET_TRACE);
    let bytes = source.export_ggb(None).unwrap();
    let mut again = review_workbench(&bytes);
    let trace = again.trace("n").unwrap();
    assert_eq!(trace, source.trace("n").unwrap());
    assert_eq!((trace.column1, trace.tracing_row), (1, 4));
    let n = again.construction().id("n").unwrap();
    assert!(again.trace_test_frame(n, 12.0));
    let c = again.construction();
    assert_eq!(
        c.value(c.id("B6").unwrap()),
        geo_kernel::Value::Number(12.0)
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn exported_trace_and_automatic_colour_tags_open_in_the_reference() {
    let bytes = review_workbench(SAVED_SPREADSHEET_TRACE)
        .export_ggb(None)
        .unwrap();
    let (source, exported) = review_oracle(SAVED_SPREADSHEET_TRACE, &bytes);
    assert_json(&source["objects"], &exported["objects"], "trace object");
    for tag in ["spreadsheetTrace", "autocolor"] {
        let expected = &source["elementTags"]["n"][tag];
        assert!(expected.is_array(), "{tag}: {expected}");
        assert_json(expected, &exported["elementTags"]["n"][tag], tag);
    }
}

fn compare_saved_regression(file: &str, script: &str, labels: &[&str]) {
    let live = Workbench::from_script(script).unwrap();
    let archive = live
        .export_ggb(None)
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let source = review_workbench(&saved_review_file(file));
    let restored = review_workbench(&archive);
    for label in labels {
        let value = |wb: &Workbench| {
            let c = wb.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&source), value(&live), "{file}: {label}");
        assert_eq!(value(&restored), value(&source), "{file}: {label}");
    }
}

#[test]
fn a_spreadsheet_fill_can_be_saved_and_reopened() {
    compare_saved_regression("saved-export-fill-row-001.xml", "FillRow(1,{7})", &["A1"]);
}

const EDITED_FILL_FILE: &str = "saved-export-edited-fill-001.xml";
const EDITED_FILL_SCRIPT: &str = "FillRow(1,{7})\nSetValue(A1,9)";
const MOVED_FILL_FILE: &str = "saved-export-moved-fill-001.xml";
const MOVED_FILL_SCRIPT: &str = "FillRow(1,{(7,8)})\nSetCoords(A1,9,10)";
const RAY_AND_FUNCTION_FILE: &str = "saved-export-ray-and-function-001.xml";
const RAY_AND_FUNCTION_SCRIPT: &str = "A = (1,2)\nB = (3,4)\nr = Ray(A,B)\nf(x,y)=x+y";

#[test]
fn an_edited_spreadsheet_fill_can_be_saved_and_reopened() {
    compare_saved_regression(EDITED_FILL_FILE, EDITED_FILL_SCRIPT, &["A1"]);
}

#[test]
fn a_moved_spreadsheet_fill_can_be_saved_and_reopened() {
    compare_saved_regression(MOVED_FILL_FILE, MOVED_FILL_SCRIPT, &["A1"]);
}

#[test]
fn ray_and_multivariable_function_export_notes_follow_the_xml() {
    use geo_import::xml::{parse, Item};

    let live = Workbench::from_script(RAY_AND_FUNCTION_SCRIPT).unwrap();
    let output = live.export_ggb(None).unwrap();
    let source = saved_review_file(RAY_AND_FUNCTION_FILE);
    for bytes in [&source, &output] {
        let xml = geo_import::archive::extract_xml(bytes).unwrap();
        let document = parse(&xml).unwrap();
        assert!(document.items.iter().any(|item| matches!(
            item,
            Item::Command { name, inputs, outputs, .. }
                if name == "Ray" && inputs == &["A", "B"] && outputs == &["r"]
        )));
        assert!(document.items.iter().any(|item| matches!(
            item,
            Item::Element(el)
                if el.label == "r" && el.kind == "ray" && el.coords.is_some() && !el.start_point
        )));
        assert!(document.items.iter().any(|item| matches!(
            item,
            Item::Element(el) if el.label == "f" && el.kind == "functionnvar"
        )));
        assert!(xml
            .lines()
            .any(|line| line.starts_with("<expression label=\"f\" ")
                && line.contains("type=\"function\"")));
    }
    let table = fs::read_to_string(repo_root().join("docs/kinds.csv")).unwrap();
    let matrix = geo_golden::table::Table::parse(&table, "docs/kinds.csv").unwrap();
    let mut missing = Vec::new();
    for (kind, clauses) in [
        (
            "Ray",
            [
                "command carries the start",
                "element carries the line coefficients",
            ],
        ),
        (
            "FunctionNVar",
            [
                "expression type is `function`",
                "element type is `functionnvar`",
            ],
        ),
    ] {
        let row = matrix
            .records()
            .into_iter()
            .find(|row| row["kind"] == kind)
            .unwrap();
        for clause in clauses {
            if !row["notes"].contains(clause) {
                missing.push(format!("{kind}: missing {clause}"));
            }
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn edited_fill_ray_and_multivariable_function_match_the_reference_reader() {
    for (file, script) in [
        (EDITED_FILL_FILE, EDITED_FILL_SCRIPT),
        (MOVED_FILL_FILE, MOVED_FILL_SCRIPT),
        (RAY_AND_FUNCTION_FILE, RAY_AND_FUNCTION_SCRIPT),
    ] {
        let live = Workbench::from_script(script).unwrap();
        let output = live.export_ggb(None).unwrap();
        let (source, exported) = review_oracle(&saved_review_file(file), &output);
        if file == EDITED_FILL_FILE {
            assert_eq!(source["objects"]["A1"]["value"], 9.0);
        }
        assert_json(&source["objects"], &exported["objects"], file);
    }
}

#[test]
fn an_inline_fixed_segment_can_be_saved_and_reopened() {
    compare_saved_regression(
        "saved-export-inline-fixed-segment-001.xml",
        "s = Segment((1,1),4)",
        &["A", "s"],
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn fill_and_inline_fixed_segment_match_the_reference_reader() {
    for (file, script) in [
        ("saved-export-fill-row-001.xml", "FillRow(1,{7})"),
        (
            "saved-export-inline-fixed-segment-001.xml",
            "s = Segment((1,1),4)",
        ),
    ] {
        let live = Workbench::from_script(script).unwrap();
        let output = live.export_ggb(None).unwrap();
        let (source, exported) = review_oracle(&saved_review_file(file), &output);
        assert_json(&source["objects"], &exported["objects"], file);
    }
}

#[test]
fn stored_line_distances_import_at_the_reference_reload_values() {
    let root = repo_root();
    let recordings: BTreeMap<String, BTreeMap<String, f64>> = serde_json::from_str(
        &fs::read_to_string(root.join("golden/ggb/distance-reload.snapshot")).unwrap(),
    )
    .unwrap();
    for case in load_all(&root)
        .unwrap()
        .into_iter()
        .filter(|case| recordings.contains_key(&case.id))
    {
        let source = fs::read(
            root.join("golden/ggb")
                .join(&case.group)
                .join(format!("{}.xml", case.id)),
        )
        .unwrap();
        let wb = review_workbench(&source);
        let c = wb.construction();
        for (label, value) in &recordings[&case.id] {
            let geo_kernel::Value::Number(actual) = c.value(c.id(label).unwrap()) else {
                panic!("{}: {label} is not a distance", case.id);
            };
            assert!(numbers_agree(actual, *value), "{}: {label}", case.id);
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn line_distances_save_in_the_reference_argument_order() {
    let root = repo_root();
    let recordings: BTreeMap<String, BTreeMap<String, f64>> = serde_json::from_str(
        &fs::read_to_string(root.join("golden/ggb/distance-reload.snapshot")).unwrap(),
    )
    .unwrap();
    for case in load_all(&root)
        .unwrap()
        .into_iter()
        .filter(|case| recordings.contains_key(&case.id))
    {
        let live = Workbench::from_script(&case.script.join("\n")).unwrap();
        let exported = live.export_ggb(None).unwrap();
        let source = fs::read(
            root.join("golden/ggb")
                .join(&case.group)
                .join(format!("{}.xml", case.id)),
        )
        .unwrap();
        let (source, snapshot) = review_oracle(&source, &exported);
        let restored = review_workbench(&exported);
        for (label, value) in &recordings[&case.id] {
            let expected = expected_from_json(&source["objects"][label]).unwrap();
            assert!(numbers_agree(
                source["objects"][label]["value"].as_f64().unwrap(),
                *value
            ));
            assert_json(
                &source["objects"][label],
                &snapshot["objects"][label],
                &case.id,
            );
            let c = restored.construction();
            compare_construction_object(&expected, c, c.id(label).unwrap()).unwrap();
        }
    }
}

// GeoGebra appends three head vertices to each two-point shaft. The
// kernel stores the shaft; the archive preserves the separate arrow flag.
fn slope_field_shafts(reference: &Value) -> Expected {
    let mut expected = expected_from_json(reference).unwrap();
    let Some(ExpectedData::Locus(points)) = &mut expected.data else {
        panic!("the arrow witness must contain a defined slope field");
    };
    let (glyphs, remainder) = points.as_chunks::<5>();
    assert!(remainder.is_empty());
    let shafts = glyphs
        .iter()
        .flat_map(|glyph| {
            assert_eq!(glyph.map(|point| point.1), [false, true, false, true, true]);
            assert_eq!(
                glyph[1], glyph[3],
                "the head must meet the tip of the shaft"
            );
            [glyph[0], glyph[1]]
        })
        .collect();
    *points = shafts;
    expected
}

#[test]
fn slope_field_samples_match_the_recorded_arrows() {
    let witness = "saved-slope-arrows-001";
    let source: Value =
        serde_json::from_slice(&saved_review_file(&format!("{witness}.snapshot"))).unwrap();
    let live = review_workbench(&saved_review_file(&format!("{witness}.xml")));
    let saved = live.export_ggb(live.file_view()).unwrap();
    let restored = review_workbench(&saved);
    let expected = slope_field_shafts(&source["objects"]["field"]);
    for wb in [&live, &restored] {
        let c = wb.construction();
        compare_construction_object(&expected, c, c.id("field").unwrap())
            .unwrap_or_else(|why| panic!("{witness}: {why}"));
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn ordered_angle_tags_survive_reference_reload() {
    for flag in ["allowReflexAngle", "forceReflexAngle"] {
        let before = r#"<angleStyle val="2"/>"#;
        let after = format!(r#"<{flag} val="false"/>{before}"#);
        let input = review_xml("saved-styles-003.xml", &[(before, &after)]);
        let wb = review_workbench(&input);
        let output = wb.export_ggb(None).unwrap();
        let (source, exported) = review_oracle(&input, &output);
        let expected = &source["objects"]["w"];
        assert_eq!(expected["value"], json!(7.0 * std::f64::consts::PI / 4.0));
        assert_json(expected, &exported["objects"]["w"], flag);
        assert_eq!(
            source["reloadedTags"]["w"]["angleStyle"], exported["reloadedTags"]["w"]["angleStyle"],
            "{flag}"
        );
        let xml = geo_import::archive::extract_xml(&output).unwrap();
        let angle = xml.split_once(r#"label="w">"#).unwrap().1;
        assert!(
            angle.find(&format!("<{flag} ")).unwrap() < angle.find("<angleStyle ").unwrap(),
            "{flag} must precede angleStyle"
        );
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn final_legacy_flag_also_changes_the_live_angle() {
    let input = review_xml(
        "saved-styles-003.xml",
        &[(
            r#"<angleStyle val="2"/>"#,
            r#"<angleStyle val="2"/><allowReflexAngle val="false"/>"#,
        )],
    );
    let wb = review_workbench(&input);
    let (source, exported) = review_oracle(&input, &wb.export_ggb(None).unwrap());
    let angle = &source["objects"]["w"];
    assert_eq!(angle["value"], json!(std::f64::consts::FRAC_PI_4));
    assert_json(angle, &exported["objects"]["w"], "w");
    let c = wb.construction();
    compare_construction_object(&expected_from_json(angle).unwrap(), c, c.id("w").unwrap())
        .unwrap();
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn ordered_button_tags_survive_reference_reload() {
    let dimensions = r#"<dimensions width="120" height="42"/>"#;
    let input = review_xml(
        "saved-element-properties-001.xml",
        &[(
            dimensions,
            &format!(r#"{dimensions}<fixedSize val="false"/>"#),
        )],
    );
    let wb = review_workbench(&input);
    let output = wb.export_ggb(None).unwrap();
    let (source, exported) = review_oracle(&input, &output);
    assert!(source["reloadedTags"]["b"]["dimensions"].is_null());
    assert_eq!(
        source["reloadedTags"]["b"]["dimensions"],
        exported["reloadedTags"]["b"]["dimensions"]
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn list_angle_presentation_survives_reference_reload() {
    let input = saved_review_file("saved-property-review-001.xml");
    let (source, exported) =
        review_oracle(&input, &review_workbench(&input).export_ggb(None).unwrap());
    assert_json(&source["objects"]["L"], &exported["objects"]["L"], "L");
    for tag in ["angleStyle", "emphasizeRightAngle"] {
        let expected = &source["reloadedTags"]["L"][tag];
        assert!(!expected.is_null());
        assert_eq!(*expected, exported["reloadedTags"]["L"][tag], "{tag}");
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn bar_colors_survive_reference_reload() {
    let input = saved_review_file("saved-property-review-001.xml");
    let (source, exported) =
        review_oracle(&input, &review_workbench(&input).export_ggb(None).unwrap());
    let tags = &source["reloadedTags"]["chart"]["tags/tag"];
    assert_eq!(tags[0]["value"], "rgba(255,0,0,1.0)");
    assert_eq!(*tags, exported["reloadedTags"]["chart"]["tags/tag"]);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn reused_point_label_does_not_reattach_vector() {
    let input = saved_review_file("saved-element-properties-003.xml");
    let mut wb = review_workbench(&input);
    assert!(wb.delete(wb.construction().id("A").unwrap()));
    wb.run_line("A = (30, 40)").unwrap();
    let reference = saved_review_file("saved-property-review-002.xml");
    let (source, exported) = review_oracle(&reference, &wb.export_ggb(None).unwrap());
    assert_json(&source["objects"]["v"], &exported["objects"]["v"], "v");
    assert!(source["reloadedTags"]["v"]["startPoint"].is_null());
    assert_eq!(
        source["reloadedTags"]["v"]["startPoint"],
        exported["reloadedTags"]["v"]["startPoint"]
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn legacy_widget_font_multipliers_survive_reference_reload() {
    for (file, fonts, labels) in [
        (
            "saved-element-properties-001.xml",
            &[
                (r#"sizeM="1.5" size="6""#, r#"size="6""#),
                (r#"sizeM="1.25" size="3""#, r#"size="6""#),
            ][..],
            &["field", "b"][..],
        ),
        (
            "saved-element-properties-002.xml",
            &[(r#"sizeM="1.25" size="3""#, r#"size="6""#)][..],
            &["L"][..],
        ),
    ] {
        let mut changes = vec![(r#"<font size="12"/>"#, r#"<font size="24"/>"#)];
        changes.extend_from_slice(fonts);
        let input = review_xml(file, &changes);
        let (source, exported) =
            review_oracle(&input, &review_workbench(&input).export_ggb(None).unwrap());
        for label in labels {
            let expected = &source["reloadedTags"][label]["font"][0]["sizeM"];
            assert_eq!(*expected, "1.25", "{label}");
            assert_eq!(
                *expected, exported["reloadedTags"][label]["font"][0]["sizeM"],
                "{label}"
            );
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn archived_widget_icons_survive_reference_reload() {
    let input = saved_review_file("saved-property-review-003.ggb");
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let (source, exported) = review_oracle(&input, &output);
    let entry = |bytes: &[u8], name: &str| {
        use std::io::Read;
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let mut data = Vec::new();
        zip.by_name(name).unwrap().read_to_end(&mut data).unwrap();
        data
    };
    for label in ["field", "b"] {
        assert_eq!(source["reloadedTags"][label]["file"][0]["name"], "tile.png");
        let name = exported["reloadedTags"][label]["file"][0]["name"]
            .as_str()
            .unwrap();
        assert_eq!(entry(&input, "tile.png"), entry(&output, name), "{label}");
    }
}

/// The labels of `saved-fill-image-001.ggb` and the picture of each.
const PICTURES: [(&str, &str); 6] = [
    ("tri", "tile.png"),
    ("k", "photo.jpg"),
    ("L", "tile.png"),
    ("go", "tile.png"),
    ("T", "photo.jpg"),
    ("sector", "tile.png"),
];

/// The bytes of an entry of an archive.
fn archive_entry(bytes: &[u8], name: &str) -> Vec<u8> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut data = Vec::new();
    zip.by_name(name).unwrap().read_to_end(&mut data).unwrap();
    data
}

#[test]
fn an_image_corner_keeps_its_live_expression_through_save_and_reopen() {
    use geo_kernel::kernel::image::{ImageCorner, ImagePlacement};
    use std::io::{Cursor, Write};

    let xml = br#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><coords x="1" y="2" z="1"/></element>
        <element type="image" label="pic">
            <file name="tile.png"/>
            <startPoint number="0" exp="(x(A) + 1, y(A))"/>
        </element>
    </construction></geogebra>"#;
    let source = saved_review_file("saved-property-review-003.ggb");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml).unwrap();
    zip.start_file("tile.png", options).unwrap();
    zip.write_all(&archive_entry(&source, "tile.png")).unwrap();
    let input = zip.finish().unwrap().into_inner();
    let mut wb = review_workbench(&input);
    let saved = wb.export_ggb(None).unwrap();
    assert!(geo_import::archive::extract_xml(&saved)
        .unwrap()
        .contains(r#"exp="(x(A) + 1, y(A))""#));
    wb.load_bytes(&saved, "image-reopened.ggb").unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetCoords(A, 3, 4)").unwrap();
    let c = wb.construction();
    let pic = c.id("pic").unwrap();
    let ImagePlacement::World { corners, .. } = c.image(pic).unwrap().placement else {
        panic!("expected a world image");
    };
    let Some(ImageCorner::Point(point)) = corners[0] else {
        panic!("expected a live corner");
    };
    assert_eq!(c.point(point), Some((4.0, 4.0)));
}

#[test]
fn a_world_positioned_slider_saves_without_an_absolute_screen_flag() {
    let input = br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="a"><show object="true" label="true"/>
            <value val="1"/><slider min="0" max="5" x="2" y="3" width="4" horizontal="true"/>
        </element>
    </construction></geogebra>"#;
    let mut wb = review_workbench(input);
    let saved = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&saved).unwrap();
    let slider = xml
        .split_once("<slider ")
        .unwrap()
        .1
        .split_once('>')
        .unwrap()
        .0;
    assert!(!slider.contains("absoluteScreenLocation"), "{slider}");
    wb.load_bytes(&saved, "world-slider-reopened.ggb").unwrap();
    let c = wb.construction();
    let style = c.slider_style(c.id("a").unwrap());
    assert!(!style.absolute);
    assert_eq!(style.position, Some((2.0, 3.0)));
}

#[test]
fn image_fills_are_read_kept_and_written() {
    use geo_import::export::{Fill, FillImage};
    let input = saved_review_file("saved-fill-image-001.ggb");
    let imported = geo_import::import_for_replay(&input).unwrap();
    assert!(
        !imported.notes.iter().any(|note| note.contains("image")),
        "{:?}",
        imported.notes
    );
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let mut again = Workbench::default();
    again.load_for_export(&output, "again").unwrap();
    for (label, name) in PICTURES {
        let style = again.exported_style(label).unwrap();
        let fill = style.fill.unwrap_or_else(|| panic!("{label}"));
        assert_eq!(fill.pattern, Fill::IMAGE_PATTERN, "{label}");
        let Some(FillImage::Raster(asset)) = fill.image else {
            panic!("{label}: no picture");
        };
        assert_eq!(asset.bytes(), archive_entry(&input, name), "{label}");
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn image_fills_survive_reference_reload() {
    let input = saved_review_file("saved-fill-image-001.ggb");
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let (source, exported) = review_oracle(&input, &output);
    for (label, name) in PICTURES {
        let color = |oracle: &Value| oracle["reloadedTags"][label]["objColor"][0].clone();
        let (expected, actual) = (color(&source), color(&exported));
        assert_eq!(expected["image"], name, "{label}");
        for field in [
            "fillType",
            "hatchAngle",
            "hatchDistance",
            "alpha",
            "inverseFill",
        ] {
            assert_eq!(expected[field], actual[field], "{label} {field}");
        }
        let written = actual["image"].as_str().unwrap();
        assert_eq!(
            archive_entry(&input, name),
            archive_entry(&output, written),
            "{label}"
        );
    }
}

#[test]
fn widget_icons_obey_the_raster_entry_limit() {
    use std::io::{Cursor, Write};

    let source = saved_review_file("saved-property-review-003.ggb");
    let xml = geo_import::archive::extract_xml(&source).unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.start_file("tile.png", options).unwrap();
    let size = geo_kernel::kernel::image::MAX_ASSET_BYTES as usize;
    zip.write_all(&vec![0; size + 1]).unwrap();
    let oversized = zip.finish().unwrap().into_inner();
    let imported = geo_import::import_for_replay(&oversized).unwrap();
    for label in ["field", "b"] {
        assert!(imported.notes.iter().any(|note| {
            note.contains(&format!("icon of `{label}`")) && note.contains("too large")
        }));
    }
    assert!(!exported_xml(&review_workbench(&oversized)).contains("<file "));
}

#[test]
fn chart_images_obey_the_raster_entry_limit_and_report_missing_assets() {
    use std::io::{Cursor, Write};

    let source = saved_review_file("saved-export-limits-003.ggb");
    let xml = geo_import::archive::extract_xml(&source).unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.start_file("bar.png", options).unwrap();
    let size = geo_kernel::kernel::image::MAX_ASSET_BYTES as usize;
    zip.write_all(&vec![0; size + 1]).unwrap();
    let damaged = zip.finish().unwrap().into_inner();

    let imported = geo_import::import_for_replay(&damaged).unwrap();
    for (label, reason) in [("bars", "too large"), ("pie", "missing from the archive")] {
        assert!(imported.notes.iter().any(|note| {
            note.contains(&format!("chart image of `{label}`")) && note.contains(reason)
        }));
    }
    let wb = review_workbench(&damaged);
    let export = wb.export_ggb(wb.file_view()).unwrap();
    // `ChartStyle.barXML` saves the name of a picture the archive lacks, as
    // text alone. An entry over the limit is no missing picture: its name is
    // not kept, and no picture stands in for either.
    let written = geo_import::archive::extract_xml(&export).unwrap();
    let pictures: Vec<&str> = written
        .lines()
        .map(str::trim)
        .filter(|line| line.contains(r#"key="barImage""#))
        .collect();
    let absent: Vec<&str> = xml
        .lines()
        .map(str::trim)
        .filter(|line| line.contains(r#"key="barImage""#) && !line.contains(r#"value="bar.png""#))
        .collect();
    assert_eq!(pictures, absent);
    assert!(!written.contains(r#"value="bar.png""#));
    // the document, its library and its default styles, and no image
    assert_eq!(zip::ZipArchive::new(Cursor::new(export)).unwrap().len(), 3);
}

const RASTER_BUDGET_FILE: &str = "saved-export-raster-budget-001.ggb";

#[test]
fn an_image_that_would_evict_a_chart_texture_on_reload_is_refused() {
    use geo_app_core::{app::App, editor::ImageRequest};
    use std::io::{Cursor, Read};

    let input = saved_review_file(RASTER_BUDGET_FILE);
    let mut source = zip::ZipArchive::new(Cursor::new(&input)).unwrap();
    let mut candidate = Vec::new();
    source
        .by_name("candidate.jpg")
        .unwrap()
        .read_to_end(&mut candidate)
        .unwrap();

    let mut app = App::new(review_workbench(&input), None);
    let before = app.wb.export_ggb(None).unwrap();
    let request = ImageRequest {
        corners: Vec::new(),
        at: (0.0, 0.0),
        scale: 50.0,
        yscale: 50.0,
        xmax: 8.0,
        ymax: 6.0,
    };
    app.image_request = Some(request.clone());
    // The document holds the picture of the bar like any other one.
    let error = app.finish_image(candidate.clone()).unwrap_err();
    assert!(error.contains("memory limit"), "{error}");
    assert_eq!(app.wb.export_ggb(None).unwrap(), before);
    let mut image_only = App::new(Workbench::default(), None);
    image_only.image_request = Some(request);
    image_only.finish_image(candidate).unwrap();
    assert!(image_only.wb.export_ggb(None).is_ok());
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_the_large_chart_texture() {
    let input = saved_review_file(RASTER_BUDGET_FILE);
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let (source, exported) = review_oracle(&input, &output);
    let texture = &source["chartRasterHashes"]["bars"]["2"];
    assert!(texture.is_string());
    assert_eq!(exported["chartRasterHashes"]["bars"]["2"], *texture);
}

fn duplicate_chart_image_input() -> Vec<u8> {
    chart_with_missing_texture("missing.png")
}

fn chart_with_missing_texture(name: &str) -> Vec<u8> {
    chart_with_bar_pictures(&["bar.png", name])
}

/// The review file with the `barImage` tags of bar 2 naming `names`, in order.
fn chart_with_bar_pictures(names: &[&str]) -> Vec<u8> {
    use std::io::{Cursor, Write};

    let input = saved_review_file("saved-export-limits-003.ggb");
    let xml = geo_import::archive::extract_xml(&input).unwrap();
    let first = r#"<tag key="barImage" barNumber="2" value="bar.png"/>"#;
    let tag = |name: &&str| format!(r#"<tag key="barImage" barNumber="2" value="{name}"/>"#);
    let tags = names.iter().map(tag).collect::<Vec<_>>().join("\n");
    assert_eq!(xml.matches(first).count(), 1);
    let mut source = zip::ZipArchive::new(Cursor::new(&input)).unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let entry = source.by_index(index).unwrap();
        if entry.name().unwrap() == "geogebra.xml" {
            zip.start_file("geogebra.xml", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(xml.replacen(first, &tags, 1).as_bytes())
                .unwrap();
        } else {
            zip.raw_copy_file(entry).unwrap();
        }
    }
    zip.finish().unwrap().into_inner()
}

/// The `barImage` tags of bar 2 a file can have, with the name Desktop at pin
/// 112919f was seen to save for them: `ConsElementXMLHandler.handleExtraTag`
/// skips an empty value before `ChartStyle.setBarImage`, so the last nonempty
/// name stays, with its raster when the archive holds one.
const BAR_PICTURE_SEQUENCES: [(&[&str], Option<&str>); 7] = [
    (&["missing.png", ""], Some("missing.png")),
    (&["bar.png", ""], Some("bar.png")),
    (&["", "missing.png"], Some("missing.png")),
    (&["", "bar.png"], Some("bar.png")),
    (&[""], None),
    (&["missing.png"], Some("missing.png")),
    (&["nonexistent", "missing.png"], Some("missing.png")),
];

#[test]
fn an_empty_chart_image_tag_does_not_shadow_the_name_before_it() {
    let missing = r#"<tag key="barImage" barNumber="2" value="missing.png"/>"#;
    for (names, kept) in BAR_PICTURE_SEQUENCES {
        let (absent, raster) = (kept == Some("missing.png"), kept == Some("bar.png"));
        let input = chart_with_bar_pictures(names);
        let reported = |file: &[u8]| -> Vec<String> {
            let notes = geo_import::import_for_replay(file).unwrap().notes;
            let notes = notes.into_iter().map(|note| note.to_string());
            notes
                .filter(|note| note.contains("chart image of `bars`"))
                .collect()
        };
        // Only the missing picture is reported, once, and no shadowed name.
        let notes = reported(&input);
        assert_eq!(notes.len(), usize::from(absent), "{names:?} {notes:?}");
        assert!(notes.iter().all(|note| note.contains("missing.png")));

        let output = review_workbench(&input).export_ggb(None).unwrap();
        let xml = geo_import::archive::extract_xml(&output).unwrap();
        // The pie keeps its picture; bar 2 has the kept name or none.
        let pictures = 1 + usize::from(kept.is_some());
        assert_eq!(
            xml.matches(r#"key="barImage""#).count(),
            pictures,
            "{names:?}"
        );
        assert_eq!(xml.matches(missing).count(), usize::from(absent), "{xml}");
        assert!(!xml.contains(r#"barNumber="2" value="""#), "{names:?}");
        assert!(!xml.contains("nonexistent"), "{names:?}");
        // The document, its library, its default styles and the pie, with
        // the original raster of the bar only where its name stays.
        let zip = zip::ZipArchive::new(std::io::Cursor::new(&output)).unwrap();
        let entries: Vec<String> = zip
            .file_names()
            .map(|name| name.unwrap().to_string())
            .collect();
        assert_eq!(entries.len(), 4 + usize::from(raster), "{names:?}");
        let original = archive_entry(&input, "bar.png");
        let held = entries
            .iter()
            .any(|name| archive_entry(&output, name) == original);
        assert_eq!(held, raster, "{names:?}");
        assert!(entries.iter().all(|name| name != "missing.png"));

        // Read again, the bar says the same.
        assert_eq!(reported(&output).len(), usize::from(absent), "{names:?}");
        let again = exported_xml(&review_workbench(&output));
        assert_eq!(
            again.matches(r#"key="barImage""#).count(),
            pictures,
            "{names:?}"
        );
        assert_eq!(again.matches(missing).count(), usize::from(absent));
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_ignores_an_empty_chart_image_tag_like_the_import() {
    let scratch = Scratch::new("empty-chart-image-tags");
    for (i, (names, _)) in BAR_PICTURE_SEQUENCES.iter().enumerate() {
        let input = chart_with_bar_pictures(names);
        let output = review_workbench(&input).export_ggb(None).unwrap();
        fs::write(scratch.0.join(format!("{i}-source.ggb")), input).unwrap();
        fs::write(scratch.0.join(format!("{i}-saved.ggb")), output).unwrap();
    }
    let result = oracle_command(&["--lenient", "--element-tags"], &scratch.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for (i, (names, kept)) in BAR_PICTURE_SEQUENCES.iter().enumerate() {
        let read = |file: &str| -> Value {
            let path = scratch.0.join(format!("{i}-{file}.ggb.snapshot"));
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        };
        let (source, saved) = (read("source"), read("saved"));
        // The names Desktop saves for bar 2 of a document.
        let pictures = |document: &Value| -> Vec<Value> {
            let tags = document["reloadedTags"]["bars"]["tags/tag"].as_array();
            let tags = tags.into_iter().flatten();
            let tags = tags.filter(|tag| tag["key"] == "barImage" && tag["barNumber"] == "2");
            tags.map(|tag| tag["value"].clone()).collect()
        };
        let missing = |document: &Value| -> Vec<String> {
            let notes = document["reported"].as_array().unwrap().iter();
            let notes = notes.filter_map(|note| note.as_str());
            let notes = notes.filter(|note| note.contains("missing raster"));
            notes.map(str::to_owned).collect()
        };
        let expected: Vec<Value> = kept.iter().map(|name| json!(name)).collect();
        assert_eq!(pictures(&source), expected, "{names:?}");
        let texture = &source["chartRasterHashes"]["bars"]["2"];
        if *kept == Some("bar.png") {
            // The export names the entry anew and keeps its raster.
            assert!(texture.is_string(), "{names:?}");
            assert_eq!(pictures(&saved).len(), 1, "{names:?}");
        } else {
            assert!(texture.is_null(), "{names:?}");
            assert_eq!(
                saved["reloadedTags"]["bars"]["tags/tag"],
                source["reloadedTags"]["bars"]["tags/tag"],
                "{names:?}"
            );
        }
        assert_eq!(
            saved["chartRasterHashes"], source["chartRasterHashes"],
            "{names:?}"
        );
        let absent = *kept == Some("missing.png");
        assert_eq!(missing(&source).is_empty(), !absent, "{names:?}");
        assert!(missing(&source)
            .iter()
            .all(|note| note.contains("missing raster missing.png")));
        assert_eq!(missing(&saved), missing(&source), "{names:?}");
    }
}

#[test]
fn an_unavailable_last_chart_image_does_not_restore_an_earlier_texture() {
    let input = duplicate_chart_image_input();
    let imported = geo_import::import_for_replay(&input).unwrap();
    assert!(imported
        .notes
        .iter()
        .any(|note| { note.contains("chart image of `bars`") && note.contains("missing.png") }));
    // `ChartStyle.setBarImage` keeps the last name of the bar and `barXML`
    // saves it: the name of the missing picture, once, and the texture of the
    // pie. The texture the earlier tag named does not come back, and the
    // archive gets no entry for the name.
    let wb = review_workbench(&input);
    let output = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&output).unwrap();
    let last = r#"<tag key="barImage" barNumber="2" value="missing.png"/>"#;
    assert_eq!(xml.matches(r#"key="barImage""#).count(), 2, "{xml}");
    assert_eq!(xml.matches(last).count(), 1, "{xml}");
    assert_eq!(xml.matches("missing.png").count(), 1, "{xml}");
    assert!(!xml.contains(r#"value="bar.png""#), "{xml}");
    // The absent bar texture allocates no image number. The pie can
    // consequently get another archive name, but keeps its exact bytes.
    let zip = zip::ZipArchive::new(std::io::Cursor::new(&output)).unwrap();
    // The document, its library, its default styles and only the pie.
    assert_eq!(zip.len(), 4);
    let slice = zip
        .file_names()
        .map(|name| name.unwrap())
        .find(|name| name.ends_with(".jpg"))
        .unwrap();
    assert!(zip.file_names().all(|name| name.unwrap() != "missing.png"));
    assert!(xml.contains(&format!(r#"key="barImage" barNumber="2" value="{slice}""#)));
    assert_eq!(
        archive_entry(&input, "slice.jpg"),
        archive_entry(&output, &slice)
    );

    // Read again, the name is missing as before and still the only one.
    let reloaded = geo_import::import_for_replay(&output).unwrap();
    assert!(reloaded
        .notes
        .iter()
        .any(|note| { note.contains("chart image of `bars`") && note.contains("missing.png") }));
    let again = exported_xml(&review_workbench(&output));
    assert_eq!(again.matches(last).count(), 1, "{again}");
    assert_eq!(again.matches(r#"key="barImage""#).count(), 2, "{again}");
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_keeps_a_missing_chart_picture_name_without_resolving_it_to_another_entry() {
    // Includes the path an unrelated real slice would normally receive.
    // Send all pairs through one Java invocation.
    let long = format!("test/{}.png", "a".repeat(252));
    let names = [
        "missing.png",
        "images/image1.jpg",
        "images/image2.jpg",
        "images/missing.png",
        "geokernel-assets/1/ghost.tiff",
        "missing.wbmp",
        "missing.tif",
        "missing.TIFF",
        "missing.webp",
        "brak",
        "abc/łatwy obraz 2.png",
        &long,
        "other.bmp",
        "BAR.png",
    ];
    let scratch = Scratch::new("missing-chart-textures");
    for (i, name) in names.iter().enumerate() {
        let input = chart_with_missing_texture(name);
        let output = review_workbench(&input).export_ggb(None).unwrap();
        let zip = zip::ZipArchive::new(std::io::Cursor::new(&output)).unwrap();
        assert_eq!(zip.len(), 4, "{name}");
        assert!(zip.file_names().all(|n| n.unwrap() != *name), "{name}");
        fs::write(scratch.0.join(format!("{i}-source.ggb")), input).unwrap();
        fs::write(scratch.0.join(format!("{i}-saved.ggb")), output).unwrap();
    }
    let result = oracle_command(&["--lenient", "--element-tags"], &scratch.0)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for (i, name) in names.iter().enumerate() {
        let read = |file: &str| -> Value {
            let path = scratch.0.join(format!("{i}-{file}.ggb.snapshot"));
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        };
        let (source, saved) = (read("source"), read("saved"));
        let tag = json!({"key": "barImage", "barNumber": "2", "value": name});
        let bars = &source["reloadedTags"]["bars"]["tags/tag"];
        assert!(bars.as_array().unwrap().contains(&tag), "{name}");
        assert_eq!(saved["reloadedTags"]["bars"]["tags/tag"], *bars, "{name}");
        assert!(source["chartRasterHashes"]["bars"]["2"].is_null(), "{name}");
        assert!(
            source["chartRasterHashes"]["pie"]["2"].is_string(),
            "{name}"
        );
        assert_eq!(
            source["chartRasterHashes"], saved["chartRasterHashes"],
            "{name}"
        );
        assert!(!source["reported"].as_array().unwrap().is_empty(), "{name}");
        assert_eq!(source["reported"], saved["reported"], "{name}");
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_only_the_effective_chart_texture() {
    let input = duplicate_chart_image_input();
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let (source, exported) = review_oracle_with(&input, &output, &["--lenient", "--element-tags"]);
    assert!(source["reported"].as_array().unwrap().iter().any(|note| {
        note.as_str()
            .is_some_and(|note| note.contains("missing raster missing.png"))
    }));
    assert!(source["reloadedTags"]["bars"]["tags/tag"]
        .as_array()
        .unwrap()
        .contains(&json!({"key": "barImage", "barNumber": "2", "value": "missing.png"})));
    assert!(source["chartRasterHashes"]["bars"]["2"].is_null());
    assert!(source["chartRasterHashes"]["pie"]["2"].is_string());
    assert_eq!(exported["chartRasterHashes"], source["chartRasterHashes"]);
    // The export keeps the name `ChartStyle.barXML` saves, so Desktop reads
    // the same tags from it and reports the same missing picture as for the
    // source, and nothing else.
    let missing = json!({"key": "barImage", "barNumber": "2", "value": "missing.png"});
    for stage in ["elementTags", "reloadedTags"] {
        let tags = exported[stage]["bars"]["tags/tag"].as_array().unwrap();
        let pictures: Vec<&Value> = tags
            .iter()
            .filter(|tag| tag["key"] == "barImage" && tag["barNumber"] == "2")
            .collect();
        assert_eq!(pictures, [&missing], "{stage}");
    }
    assert_eq!(
        exported["reloadedTags"]["bars"]["tags/tag"], source["reloadedTags"]["bars"]["tags/tag"],
        "Desktop saves the bars of both files alike"
    );
    let reported = |document: &Value| -> Vec<String> {
        let notes = document["reported"].as_array().unwrap().iter();
        let notes = notes.filter_map(|note| note.as_str());
        let notes = notes.filter(|note| note.contains("missing raster"));
        notes.map(str::to_owned).collect()
    };
    assert_eq!(reported(&exported), reported(&source));
    assert!(
        reported(&exported)
            .iter()
            .all(|note| note.contains("missing raster missing.png")),
        "{}",
        exported["reported"]
    );
    assert!(!reported(&exported).is_empty(), "{}", exported["reported"]);
    assert_eq!(
        exported["reported"],
        json!(reported(&exported)),
        "Desktop reports the missing picture of the export and nothing else"
    );
}

#[test]
fn deleting_an_input_detaches_a_dependent_vector_anchor() {
    let input = saved_review_file("saved-export-limits-002.xml");
    let mut wb = review_workbench(&input);
    assert!(exported_xml(&wb).contains("<startPoint exp="));
    let point = wb.construction().id("A").unwrap();
    assert!(wb.delete(point));
    assert!(!exported_xml(&wb).contains("<startPoint "));
    wb.run_line("A = (30, 40)").unwrap();
    assert!(!exported_xml(&wb).contains("<startPoint "));
}

fn explicit_plain_text_source() -> Vec<u8> {
    review_xml(
        "saved-text-equations-001.xml",
        &[(r#"<isLaTeX val="true"/>"#, r#"<isLaTeX val="false"/>"#)],
    )
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn latex_command_text_is_saved_in_the_mode_the_reference_reloads() {
    // The saved `isLaTeX="false"` does not survive the reference reload, so
    // the export writes the mode of the command.
    let input = explicit_plain_text_source();
    let output = review_workbench(&input).export_ggb(None).unwrap();
    let (source, exported) = review_oracle(&input, &output);
    assert_eq!(exported["elementTags"]["pTex"]["isLaTeX"][0]["val"], "true");
    let expected = &source["reloadedTags"]["pTex"]["isLaTeX"];
    assert_eq!(expected[0]["val"], "true");
    assert_eq!(*expected, exported["reloadedTags"]["pTex"]["isLaTeX"]);
}

#[test]
fn a_saved_plain_flag_of_a_latex_command_text_does_not_survive_reload() {
    // `AlgoLaTeX.compute` sets the mode on every update, as the reference
    // reload of the same file shows (the ignored oracle test above).
    let input = explicit_plain_text_source();
    let wb = review_workbench(&input);
    let c = wb.construction();
    assert!(c.text_presentation(c.id("pTex").unwrap()).unwrap().latex);
    round_trip("plain text flag", &wb, None);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn malformed_chart_property_refuses_the_file_as_the_reference_reader() {
    let input = review_xml(
        "saved-property-review-001.xml",
        &[(
            r#"key="barFillType" barNumber="2" value="1""#,
            r#"key="barFillType" barNumber="2" value="invalid""#,
        )],
    );
    let scratch = Scratch::new("malformed-chart");
    let path = scratch.0.join("malformed.ggb");
    fs::write(&path, archive(&input, None)).unwrap();
    let result = lenient_java_snapshots(&scratch.0);
    assert!(result.status.success());
    let reference: Value =
        serde_json::from_slice(&fs::read(path.with_extension("ggb.snapshot")).unwrap()).unwrap();
    assert!(reference["failed"]
        .as_str()
        .unwrap()
        .contains("NumberFormatException"));
    let error = geo_import::import(&input).unwrap_err().to_string();
    assert!(error.contains("`<tag>` of `pie`"), "{error}");
}

fn recorded_legacy_xml(id: &str) -> String {
    let saved: Value =
        serde_json::from_str(include_str!("../../../tools/ggb-harness/saved/saved.json")).unwrap();
    saved["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == id)
        .unwrap()["steps"][0]["xml"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_free_angle_value_survives_reference_reload() {
    let id = "saved-property-final-001";
    let input = recorded_legacy_xml(id);
    let wb = review_workbench(input.as_bytes());
    let output = wb.export_ggb(None).unwrap();
    let reference = saved_review_file(&format!("{id}.xml"));
    let (source, exported) = review_oracle(&reference, &output);
    let angle = &source["objects"]["w"];
    assert_json(angle, &exported["objects"]["w"], "free angle after save");
    let c = wb.construction();
    compare_construction_object(&expected_from_json(angle).unwrap(), c, c.id("w").unwrap())
        .unwrap();
    let reopened = review_workbench(&output);
    let c = reopened.construction();
    compare_construction_object(&expected_from_json(angle).unwrap(), c, c.id("w").unwrap())
        .unwrap();
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_free_angles_preserve_the_raw_sweep() {
    let id = "saved-property-final-006";
    let input = recorded_legacy_xml(id);
    let wb = review_workbench(input.as_bytes());
    let output = wb.export_ggb(None).unwrap();
    let reference = saved_review_file(&format!("{id}.xml"));
    let (source, exported) = review_oracle(&reference, &output);
    let reopened = review_workbench(&output);
    for label in ["r", "u", "w"] {
        let angle = &source["objects"][label];
        assert_json(angle, &exported["objects"][label], label);
        let expected = source["reloadedTags"][label]["value"][0]["val"]
            .as_str()
            .unwrap()
            .parse::<f64>()
            .unwrap();
        for stage in ["elementTags", "reloadedTags"] {
            let raw = exported[stage][label]["value"][0]["val"]
                .as_str()
                .unwrap()
                .parse::<f64>()
                .unwrap();
            assert_json(&json!(expected), &json!(raw), &format!("{label} {stage}"));
        }
        for c in [wb.construction(), reopened.construction()] {
            compare_construction_object(
                &expected_from_json(angle).unwrap(),
                c,
                c.id(label).unwrap(),
            )
            .unwrap();
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_undo_restores_vector_anchor_through_save() {
    let input = saved_review_file("saved-element-properties-003.xml");
    let mut wb = review_workbench(&input);
    assert!(wb.delete(wb.construction().id("A").unwrap()));
    assert!(wb.undo());
    let reference = saved_review_file("saved-property-final-002.xml");
    let (source, exported) = review_oracle(&reference, &wb.export_ggb(None).unwrap());
    assert_json(&source["objects"]["v"], &exported["objects"]["v"], "vector");
    let anchor = &source["reloadedTags"]["v"]["startPoint"];
    assert_eq!(anchor[0]["exp"], "A");
    assert_eq!(*anchor, exported["reloadedTags"]["v"]["startPoint"]);

    assert!(wb.redo());
    wb.run_line("A = (30, 40)").unwrap();
    let detached = saved_review_file("saved-property-review-002.xml");
    let (source, exported) = review_oracle(&detached, &wb.export_ggb(None).unwrap());
    assert!(source["reloadedTags"]["v"]["startPoint"].is_null());
    assert_eq!(
        source["reloadedTags"]["v"]["startPoint"],
        exported["reloadedTags"]["v"]["startPoint"]
    );
}

#[test]
fn last_round_generated_angle_style_is_charged_to_the_item_limit() {
    let at_limit = format!(
        r#"<geogebra><construction><element type="angle" label="w"><value val="1"/>{}</element></construction></geogebra>"#,
        r#"<coordStyle style="polar"/>"#.repeat(geo_import::xml::MAX_ITEMS - 1)
    );
    let wb = review_workbench(at_limit.as_bytes());
    match wb.export_ggb(None) {
        Err(error) => assert!(error.to_string().contains("import object limit"), "{error}"),
        Ok(output) => {
            geo_import::import(&output).expect("a successfully saved archive must reopen");
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_hex_bar_opacity_survives_reference_reload() {
    let file = "saved-property-final-003.xml";
    let input = review_xml(
        file,
        &[(
            r#"key="barAlpha" barNumber="2" value="0.5""#,
            r#"key="barAlpha" barNumber="2" value="0x1.0p-1""#,
        )],
    );
    let wb = review_workbench(&input);
    let reference = saved_review_file(file);
    let (source, exported) = review_oracle(&reference, &wb.export_ggb(None).unwrap());
    let tags = &source["reloadedTags"]["chart"]["tags/tag"];
    assert!(tags
        .as_array()
        .unwrap()
        .iter()
        .any(|tag| tag["key"] == "barAlpha" && tag["value"] == "0.5"));
    assert_eq!(*tags, exported["reloadedTags"]["chart"]["tags/tag"]);
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_legacy_positions_follow_live_control_moves() {
    let id = "saved-property-final-004";
    let input = recorded_legacy_xml(id);
    let mut wb = review_workbench(input.as_bytes());
    let reference = saved_review_file(&format!("{id}.xml"));
    let (source, exported) = review_oracle(&reference, &wb.export_ggb(None).unwrap());
    assert_eq!(source["styles"]["b"]["label_offset"], json!([90, 110]));
    assert_eq!(
        source["styles"]["n"]["slider"]["position"],
        json!([95.0, 115.0])
    );
    assert_eq!(
        source["styles"]["b"]["label_offset"],
        exported["styles"]["b"]["label_offset"]
    );
    assert_eq!(
        source["styles"]["n"]["slider"]["position"],
        exported["styles"]["n"]["slider"]["position"]
    );
    let check_box = wb.construction().id("b").unwrap();
    let slider = wb.construction().id("n").unwrap();
    assert_eq!(
        wb.construction().checkbox_position(check_box),
        Some((90.0, 110.0))
    );
    assert_eq!(
        wb.construction().slider_style(slider).position,
        Some((95.0, 115.0))
    );
    // A missing checkbox tag starts locked in GeoBoolean. Verify that
    // state, then unlock the box for the placement part of this test.
    assert!(wb.construction().checkbox_style(check_box).fixed);
    wb.move_checkbox(check_box, [130, 150]);
    assert_eq!(
        wb.construction().checkbox_position(check_box),
        Some((90.0, 110.0))
    );
    wb.edit_property(
        &["b".into()],
        geo_app_core::properties::Field::CheckboxFixed,
        "false",
        None,
    )
    .unwrap();
    wb.move_checkbox(check_box, [130, 150]);
    wb.move_slider(slider, (135.0, 155.0));
    let (_, moved) = review_oracle(&reference, &wb.export_ggb(None).unwrap());
    assert_eq!(moved["styles"]["b"]["label_offset"], json!([130, 150]));
    assert_eq!(
        moved["styles"]["n"]["slider"]["position"],
        json!([135.0, 155.0])
    );
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn last_round_vertical_increment_uses_the_validated_expression() {
    let id = "saved-property-final-005";
    let input = recorded_legacy_xml(id);
    let wb = review_workbench(input.as_bytes());
    let output = wb.export_ggb(None).unwrap();
    let reference = saved_review_file(&format!("{id}.xml"));
    let (source, exported) = review_oracle(&reference, &output);
    assert_eq!(
        source["reloadedTags"]["P"]["incrementY"],
        exported["reloadedTags"]["P"]["incrementY"]
    );
    assert_eq!(
        exported["elementTags"]["P"]["incrementY"][0]["val"],
        "0.25 * 2"
    );
}

fn oracle_command(args: &[&str], dir: &std::path::Path) -> Command {
    let root = repo_root();
    let (script, path) = if std::env::var_os("GEOKERNEL_EXPORT_CONTAINER").is_some() {
        (
            "linux-x86_64.sh",
            PathBuf::from("/geokernel").join(dir.strip_prefix(&root).unwrap()),
        )
    } else {
        ("harness.sh", dir.to_owned())
    };
    let mut command = Command::new(root.join("tools/ggb-harness").join(script));
    command.arg("export-snapshot").args(args).arg(path);
    command
}

fn tag_snapshots(dir: &std::path::Path) -> std::process::Output {
    oracle_command(&["--element-tags"], dir)
        .output()
        .expect("run Java element tag oracle")
}

fn java_snapshots(dir: &std::path::Path) -> std::process::Output {
    oracle_command(&[], dir).output().expect("run Java harness")
}

/// Snapshots that record what the reader reports instead of stopping at it.
fn lenient_java_snapshots(dir: &std::path::Path) -> std::process::Output {
    oracle_command(&["--lenient"], dir)
        .output()
        .expect("run Java harness")
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn java_oracle_rejects_an_unknown_element_tag() {
    let dir = Scratch::new("unknown-tag");
    let xml = br#"<geogebra format="5.0"><construction>
      <element type="point" label="A">
        <coords x="1" y="2" z="1"/>
        <unknownExportTag val="1"/>
      </element>
    </construction></geogebra>"#;
    fs::write(dir.0.join("bad.ggb"), archive(xml, None)).unwrap();
    let result = java_snapshots(&dir.0);
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(!result.status.success(), "{error}");
    assert!(
        error.contains("unknown tag in <element>: unknownExportTag"),
        "{error}"
    );
}

fn check_styles(name: &str, wb: &Workbench, view: Option<FileView>, snap: &Value) {
    let presentation = wb.export_presentation(view);
    let view = presentation.view;
    let settings = presentation.settings;
    assert_json(
        &json!({
            "origin": view.origin,
            "scale": view.scale,
            "axes": view.axes,
            "grid": view.grid,
            "angle": settings.angle_unit.as_deref().unwrap_or("degree"),
            "rounding": if settings.significant_figures.is_some() { "figures" } else { "decimals" },
            "digits": settings.significant_figures.or(settings.decimals).unwrap_or(2),
        }),
        &snap["settings"],
        name,
    );

    let c = wb.construction();
    let mut positions = BTreeSet::new();
    for (label, id) in labelled(c) {
        let actual = &snap["styles"][label];
        let where_ = format!("{name}: {label}");
        let drawing = c.drawing_style(id);
        if matches!(c.def(id), Def::Path(PathDef::On { path } | PathDef::OnParam { path, .. }) if c.kind(path) == Kind::Curve)
        {
            assert_json(
                &json!(c.path_state(id).unwrap().parameter()),
                &actual["curve_parameter"],
                &where_,
            );
        }
        if matches!(c.def(id), Def::Number(_)) {
            let [min, max] = c.slider_bounds(id);
            if min.is_some() || max.is_some() {
                // The bounds are the kernel's: the reference gives a visible
                // slider a default for an endpoint its own file leaves out.
                let slider = &actual["slider"];
                assert_json(&json!(min), &slider["min"], &where_);
                assert_json(&json!(max), &slider["max"], &where_);
                let moving = &actual["animation"];
                let animation = presentation.slider_animation.get(label);
                // A slider made by its command keeps the step of the command.
                let command_options = wb
                    .definition(label)
                    .and_then(geo_kernel::script::split_call)
                    .filter(|(name, _)| *name == "Slider")
                    .map(|(_, args)| args);
                let option = |index| {
                    command_options
                        .as_ref()
                        .and_then(|args| args.get(index).copied())
                };
                let from_file = presentation.object_styles.contains_key(label);
                let step = match animation {
                    Some(animation) => {
                        number_or_reference(c, option(2).or(animation.step.as_deref()))
                    }
                    // A file slider without the tag steps automatically.
                    None if from_file && option(2).is_none() => Value::Null,
                    None => match c.slider_style(id).step.filter(|_| option(2).is_none()) {
                        Some(step) => json!(step),
                        // The reference reports an automatic number as null.
                        None => number_or_reference(c, option(2)),
                    },
                };
                let speed = option(3)
                    .or_else(|| animation.and_then(|a| a.speed.as_deref()))
                    .or(Some("1"));
                assert_json(&step, &moving["step"], &format!("{where_}.step"));
                // The reference reports the speed of an undefined
                // expression as 0 (`GeoElement.getAnimationSpeed`).
                let speed = match number_or_reference(c, speed) {
                    Value::Null => json!(0.0),
                    speed => speed,
                };
                assert_json(&speed, &moving["speed"], &where_);
                assert_json(
                    &json!(animation.map_or(0, |a| a.mode)),
                    &moving["mode"],
                    &where_,
                );
                assert_json(
                    &json!(animation.is_some_and(|a| a.playing)),
                    &moving["playing"],
                    &where_,
                );
                // A slider made in the application gets a place of its own.
                assert!(
                    presentation.object_styles.contains_key(label)
                        || positions.insert(slider["position"].to_string()),
                    "{where_}: overlapping sliders"
                );
            }
        }
        // An object from a file is compared with its source, tag by tag.
        if presentation.object_styles.contains_key(label) {
            continue;
        }
        let caption = c.control(id).map_or("", |control| control.caption.as_str());
        let offset = c.text_presentation(id).map_or_else(
            || {
                presentation
                    .label_offsets
                    .get(label)
                    .map(|&(x, y)| [x, y])
                    .or_else(|| {
                        (!presentation.hidden.contains(label))
                            .then(|| c.checkbox_position(id).map(|(x, y)| [x as i32, y as i32]))
                            .flatten()
                    })
                    .unwrap_or([0, 0])
            },
            |text| match text.position {
                TextPosition::Screen { x, y } => [x as i32, y as i32],
                _ => text.offset,
            },
        );
        // A free number or angle without bounds is saved out of the view:
        // shown, it would become a slider.
        let plain_number = c.def(id).free_scalar().is_some() && c.slider_bounds(id) == [None, None];
        // `GeoNumeric.setLabelModeDefault` gives a number or an angle its
        // name and value in the default labeling style, whether the element
        // writes `<labelMode>` (`XMLBuilder.getXMLVisualTags`) or the reader
        // supplies it. Every other class keeps the field default; a saved 4
        // of a pie chart reads back as the name (`GeoElement.setLabelMode`).
        let label_mode = i32::from(matches!(c.kind(id), Kind::Number | Kind::Angle));
        // A fresh numeric without a chosen colour omits objColor. Compare
        // the reader's construction default too (saved-new-look-007).
        let color = if c.has_default_number_color(id) {
            assert!(!presentation.colors.contains_key(label), "{where_}");
            [28, 28, 31]
        } else {
            presentation.colors[label]
        };
        let mut expected = json!({
            "shown": !presentation.hidden.contains(label) && !plain_number,
            "label_shown": drawing.show_label,
            "layer": drawing.layer,
            "label_mode": label_mode,
            "label_offset": offset,
            "caption": caption,
            "color": color,
            "dynamic_color": null,
            "background": null,
            "selection_allowed": true,
            "tooltip_mode": 0,
            "decoration": 0,
        });
        // The canvas tints polygons and angle sectors; an image has its own opacity.
        if c.image(id).is_none() {
            // The reference reads `alpha` as a 32-bit float
            // (`Float.parseFloat`), whatever decimal the file spells.
            expected["alpha"] = json!(geo_app_core::style::fill_opacity(c, id) as f32);
        }
        for (key, value) in expected.as_object().unwrap() {
            assert_json(value, &actual[key], &format!("{where_}.{key}"));
        }
        let kind = c.kind(id);
        if !matches!(
            kind,
            Kind::Point | Kind::Image | Kind::Text | Kind::Boolean | Kind::Button | Kind::InputBox
        ) {
            assert_json(&json!(0), &actual["line"]["type"], &where_);
            assert_json(
                &json!(drawing.line_thickness),
                &actual["line"]["thickness"],
                &where_,
            );
        }
        if let Some(text) = c.text_presentation(id) {
            assert_json(&json!(text.latex), &actual["latex"], &where_);
        }
    }
}

fn number_or_reference(c: &Construction, source: Option<&str>) -> Value {
    // A step or a speed is a number or arithmetic over the construction. An
    // undefined value is null, as in the reference snapshot.
    source.map_or(Value::Null, |source| {
        let value = c
            .numeric_value(source)
            .unwrap_or_else(|| panic!("`{source}` is not a number of the construction"));
        json!(value)
    })
}

fn special(c: &Construction, id: Id) -> Value {
    let defined = c.value(id).is_defined();
    if let Some(image) = c.image(id) {
        let mut result = json!({
            "type": "image", "defined": defined, "size": image.asset.size(),
            "background": image.style.background, "alpha": image.style.alpha,
            "interpolate": image.style.interpolate, "centered": false,
        });
        if let Some(crop) = image.style.crop {
            result["crop"] = json!(crop);
        }
        match image.placement {
            ImagePlacement::Screen(screen) => result["screen"] = json!(screen),
            ImagePlacement::World {
                corners,
                centered,
                screen_coords,
            } => {
                result["centered"] = json!(centered);
                result["screen_coords"] = json!(screen_coords);
                result["anchors"] = json!(corners.map(|corner| match corner {
                    Some(ImageCorner::Point(point)) => json!(c.label(point)),
                    Some(ImageCorner::Coordinates(xy)) => json!(xy),
                    None => Value::Null,
                }));
            }
        }
        result
    } else {
        let caption = c.control(id).map_or("", |control| control.caption.as_str());
        if let Def::InputBox(link) = c.def(id) {
            json!({ "type": "textfield", "defined": defined, "caption": caption, "link": link.map_or("", |id| c.label(id)) })
        } else {
            json!({ "type": "button", "defined": defined, "caption": caption })
        }
    }
}

fn assert_json(expected: &Value, actual: &Value, where_: &str) {
    match (expected, actual) {
        (Value::Number(a), Value::Number(b)) => assert!(
            numbers_agree(a.as_f64().unwrap(), b.as_f64().unwrap()),
            "{where_}: {a} vs {b}"
        ),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (a, b) in a.iter().zip(b) {
                assert_json(a, b, where_);
            }
        }
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            for (key, value) in a {
                assert_json(value, &b[key], &format!("{where_}.{key}"));
            }
        }
        _ => assert_eq!(expected, actual, "{where_}"),
    }
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(case: &str) -> Self {
        let parent = if std::env::var_os("GEOKERNEL_EXPORT_CONTAINER").is_some() {
            repo_root().join("target")
        } else {
            std::env::temp_dir()
        };
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT_SCRATCH: AtomicUsize = AtomicUsize::new(0);
        let sequence = NEXT_SCRATCH.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(
            "geokernel-ggb-oracle-{case}-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn archive(xml: &[u8], library: Option<&[u8]>) -> Vec<u8> {
    use std::io::{Cursor, Write};

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml).unwrap();
    if let Some(library) = library {
        zip.start_file("geogebra_javascript.js", options).unwrap();
        zip.write_all(library).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The `alpha` attribute of every `<objColor>` in `xml`, by element label.
fn alphas(xml: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for element in xml.split("<element ").skip(1) {
        let attribute = |text: &str, name: &str| {
            let start = text
                .find(&format!(" {name}=\""))
                .map(|at| at + name.len() + 3)?;
            Some(text[start..start + text[start..].find('"')?].to_owned())
        };
        let element = &element[..element.find("</element>").unwrap_or(element.len())];
        let label = attribute(&format!(" {element}"), "label").unwrap();
        if let Some(color) = element.find("<objColor") {
            if let Some(alpha) = attribute(&element[color..], "alpha") {
                out.insert(label, alpha);
            }
        }
    }
    out
}

#[test]
fn opacities_are_written_as_the_shortest_decimal_of_the_stored_value() {
    use std::io::{Cursor, Read, Write};

    // An image saved with an opacity of 0.3, which the kernel stores as a
    // 32-bit float.
    let source = fs::read(repo_root().join("golden/ggb/saved/saved-images-001.ggb")).unwrap();
    let mut fixture = zip::ZipArchive::new(Cursor::new(source.as_slice())).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..fixture.len() {
        let mut file = fixture.by_index(i).unwrap();
        let name = file.name().unwrap().into_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "geogebra.xml" {
            let xml = String::from_utf8(data).unwrap();
            assert_eq!(xml.matches(r#"alpha="0.5""#).count(), 1);
            data = xml.replace(r#"alpha="0.5""#, r#"alpha="0.3""#).into_bytes();
        }
        out.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&data).unwrap();
    }
    let source = out.finish().unwrap().into_inner();
    let mut wb = Workbench::default();
    wb.load_for_export(&source, "opacity.ggb").unwrap();
    let written = alphas(&exported_xml(&wb));
    assert_eq!(written["anchoredImage"], "0.3", "{written:?}");
    assert_eq!(written["fixedImage"], "1", "{written:?}");

    // Objects made in the application: the canvas tints a polygon.
    let mut wb = Workbench::default();
    wb.load_script("A = (0, 0)\nB = (4, 0)\nC = (1, 3)\ntri = Polygon(A, B, C)")
        .unwrap();
    let written = alphas(&exported_xml(&wb));
    assert_eq!(written["tri"], "0.1", "{written:?}");
    assert_eq!(written["A"], "0", "{written:?}");
    for alpha in written.values() {
        assert!(alpha.len() <= 3, "{written:?}");
    }
}

#[test]
fn the_library_of_the_file_is_saved_again() {
    // `MyXMLioJre.writeGeoGebraFile` writes the library of the kernel: the
    // one the file brought, or `Kernel.defaultLibraryJavaScript`.
    let library = b"function ggbOnInit() { throw Error('unexpected execution'); }";
    let source = archive(b"<geogebra><construction/></geogebra>", Some(library));
    assert_eq!(geo_import::import(&source).unwrap().javascript, library);
    let saved = |wb: &Workbench| {
        let exported = wb.export_ggb(None).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(exported)).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(
            &mut archive.by_name("geogebra_javascript.js").unwrap(),
            &mut text,
        )
        .unwrap();
        text
    };
    let mut wb = Workbench::default();
    wb.load_for_export(&source, "library.ggb").unwrap();
    assert_eq!(saved(&wb).as_bytes(), library);
    let exported = wb.export_ggb(None).unwrap();
    let mut again = Workbench::default();
    again.load_for_export(&exported, "again.ggb").unwrap();
    assert_eq!(saved(&again).as_bytes(), library);
    // the flags of scripting are those of the source (`App.getScriptingXML`)
    let xml = geo_import::archive::extract_xml(&exported).unwrap();
    assert!(xml.contains("<scripting blocked=\"false\" disabled=\"false\"/>"));
    let made = Workbench::from_script("A = (1, 2)").unwrap();
    assert_eq!(saved(&made), geo_import::export::DEFAULT_LIBRARY_JAVASCRIPT);
}

/// Attributes the reference reader hands to its command processor, filled
/// with commands that would change the construction when the file is read.
const HOSTILE_FILE: &[u8] = br#"<geogebra format="5.0"><construction>
  <element type="point" label="B"><coords x="0" y="0" z="1"/></element>
  <element type="numeric" label="r"><value val="0.5"/></element>
  <element type="point" label="A"><coords x="1" y="2" z="1"/>
    <objColor r="10" g="20" b="30" alpha="0"
      dynamicr="Execute[{&quot;Delete[B]&quot;}]" dynamicg="r" dynamicb="r"/>
    <animation step="RunClickScript[A]" speed="Execute[{&quot;Delete[B]&quot;}]"
      type="1" playing="false"/>
  </element>
  <element type="point" label="C"><coords x="3" y="2" z="1"/>
    <objColor r="10" g="20" b="30" alpha="0" dynamicr="r" dynamicg="1 - r" dynamicb="r"/>
  </element>
  <element type="numeric" label="a"><value val="1"/>
    <slider min="0" max="5" x="20" y="40" width="100" horizontal="true"
      absoluteScreenLocation="true"/>
    <animation step="Execute[{&quot;Delete[B]&quot;}]" speed="SetValue[r, 3]"
      type="0" playing="false"/>
  </element>
</construction></geogebra>"#;

/// `SlowPlot` hides its source graph and plays its new slider from 0 to 1,
/// again and again with the repeat flag 1 and once otherwise. The export of
/// the same script says so as the file the reference application saved
/// does: the visibility of every object, and the bounds and animation of
/// every slider.
#[test]
fn slow_plot_hides_its_source_and_plays_its_slider_as_the_reference_saves_it() {
    let dir = repo_root().join("golden/ggb/saved");
    let saved = fs::read_to_string(dir.join("saved-slowplot-001.xml")).unwrap();
    let snapshot: Value =
        serde_json::from_slice(&fs::read(dir.join("saved-slowplot-001.snapshot")).unwrap())
            .unwrap();
    let script: Vec<&str> = snapshot["script"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect();
    let wb = Workbench::from_script(&script.join("\n")).unwrap();
    let elements = |text: &str| {
        geo_import::xml::parse(text)
            .unwrap()
            .items
            .into_iter()
            .filter_map(|item| match item {
                geo_import::xml::Item::Element(el) => Some((el.label.clone(), el)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>()
    };
    let (reference, ours) = (elements(&saved), elements(&exported_xml(&wb)));
    let mut sliders = 0;
    for (label, want) in &reference {
        let got = ours
            .get(label)
            .unwrap_or_else(|| panic!("the export has no `{label}`"));
        assert_eq!(
            got.shown.unwrap_or(true),
            want.shown.unwrap_or(true),
            "{label}: shown"
        );
        assert_eq!(got.slider, want.slider, "{label}: slider bounds");
        // every element of the reference has an animation tag; a slider's
        // is the one SlowPlot sets
        if want.slider.is_some() {
            assert_eq!(
                got.slider_animation, want.slider_animation,
                "{label}: animation"
            );
            sliders += 1;
        }
    }
    assert_eq!(sliders, 3);
    assert!(wb.is_animating());
}

/// A running animation is saved with `<startAnimation>` and the slider as
/// playing, which the reference reader starts again (`MyXMLHandler`); a
/// slider that has played once to its end is saved as stopped.
#[test]
fn a_running_slow_plot_animation_is_saved_and_restarts_on_load() {
    let mut wb = Workbench::from_script("f(x) = x\ng = SlowPlot(f)\nh = SlowPlot(f, 0)").unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("<startAnimation val=\"true\"/>"), "{xml}");
    // (the functions read view corners, which the importer skips)
    let imported = geo_import::import(&wb.export_ggb(None).unwrap()).unwrap();
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert!(c.is_animating());
    for (label, mode) in [("a", 1), ("b", 3)] {
        let a = c.animation(c.id(label).unwrap()).unwrap();
        assert!(a.playing && a.auto_step && a.speed == 1.0, "{label}");
        assert_eq!(a.mode.code(), mode, "{label}");
    }
    // the slider that plays once stops; the other keeps the timer running
    for _ in 0..400 {
        wb.animate(geo_kernel::kernel::animation::MAX_ANIMATION_FRAME_RATE);
    }
    let xml = exported_xml(&wb);
    assert!(xml.contains("<startAnimation val=\"true\"/>"));
    assert!(xml.contains("type=\"3\" playing=\"false\""), "{xml}");
    let mut once = Workbench::from_script("f(x) = x\ng = SlowPlot(f, 0)").unwrap();
    for _ in 0..400 {
        once.animate(geo_kernel::kernel::animation::MAX_ANIMATION_FRAME_RATE);
    }
    assert!(!once.is_animating());
    assert!(!exported_xml(&once).contains("startAnimation"));
}

/// The angle sliders the reference saved keep their slider and animation
/// tags as it writes them: an interval and an increment typed in degrees
/// stay `0°`, `360°`, `5°`, radian ones stay as typed (`0.5`, `pi`).
#[test]
fn explicit_degree_products_reopen_as_literal_angle_labels() {
    let source = r#"<geogebra format="5.0"><construction>
        <element type="angle" label="α"><value val="0.5"/>
          <slider min="-45*°" max="90*°" width="100" horizontal="true"/>
          <animation step="0.25*°" type="0" playing="false"/>
        </element></construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(source.as_bytes(), "angle-label").unwrap();
    let xml = exported_xml(&wb);
    for attr in [r#"min="-45°""#, r#"max="90°""#, r#"step="0.25°""#] {
        assert!(xml.contains(attr), "{attr}: {xml}");
    }
    let mut restored = Workbench::default();
    restored
        .load_for_export(xml.as_bytes(), "angle-label")
        .unwrap();
    let c = restored.construction();
    let (lo, hi) = c.slider_interval(c.id("α").unwrap()).unwrap();
    assert!((lo.to_degrees() + 45.0).abs() < 1e-9);
    assert!((hi.to_degrees() - 90.0).abs() < 1e-9);
}

#[test]
fn slider_increments_keep_their_units_and_automatic_state_through_two_file_reads() {
    // Desktop 112919f. Slider(0°,360°) inherits the 1° setting from
    // ConstructionDefaults, whereas Slider(0,5) starts in automatic mode.
    // Compare AnimationStepModel.getText and the saved step attribute
    // before and after changing a named step and reloading the file.
    use geo_app_core::properties::Field;
    const DEGREE: &str = "0.017453292519943295";
    for (args, kind, field, step) in [
        ("0°,360°", Kind::Angle, "1°", Some(DEGREE)),
        ("0,n", Kind::Angle, "1°", Some(DEGREE)),
        ("n,360°", Kind::Angle, "1°", Some(DEGREE)),
        ("0°,5", Kind::Angle, "1°", Some(DEGREE)),
        ("0°,360°,1°", Kind::Angle, "1°", Some("1°")),
        ("-90°,90°,2°", Kind::Angle, "2°", Some("2°")),
        ("0°,360°,0.1", Kind::Angle, "5.72957795°", Some("0.1")),
        ("0°,360°,0", Kind::Angle, "0°", Some("0")),
        ("0°,360°,k", Kind::Angle, "k", Some("k")),
        ("0,5,1,1,100,true", Kind::Angle, "57.29577951°", Some("1")),
        ("0,5,1°,1,100,true", Kind::Angle, "1°", Some("1°")),
        ("0,360°,k,1,100,false", Kind::Angle, "k", Some("k")),
        ("0,5,?,1,100,true", Kind::Angle, "1°", None),
        ("0°,360°,?,1,100,false", Kind::Angle, "1°", None),
        ("0,5", Kind::Number, "", None),
        ("0,5,0.1", Kind::Number, "0.1", Some("0.1")),
        (
            "0,10,2.898376864566",
            Kind::Number,
            "2.89837686",
            Some("2.898376864566"),
        ),
        ("0,10,0/0", Kind::Number, "", None),
        ("0,10,1/0", Kind::Number, "", None),
        ("0,5,0", Kind::Number, "0", Some("0")),
        ("0,5,k", Kind::Number, "k", Some("k")),
        ("0,5,?", Kind::Number, "", None),
        ("0°,360°,?", Kind::Angle, "1°", None),
        ("0,5,2/7", Kind::Number, "2 / 7", Some("2 / 7")),
        ("0,5,(k*1°)^2", Kind::Number, "(k°)²", Some("(k°)^(2)")),
        ("0,5,-(k*1°)", Kind::Number, "-(k°)", Some("(-(k°))")),
        ("0,5,1°", Kind::Number, "1°", Some("1°")),
        ("0,5,-1°", Kind::Number, "-1°", Some("-1°")),
        (
            "0,5,(π/180)/k",
            Kind::Number,
            "π / 180 / k",
            Some("pi / 180 / k"),
        ),
        ("0,5,k/(-k)", Kind::Number, "k / (-k)", Some("k / ((-k))")),
        (
            "0,5,k/(-k°)",
            Kind::Number,
            "k / (-(k°))",
            Some("k / ((-(k°)))"),
        ),
        ("0,5,k/1°", Kind::Number, "k / (1°)", Some("k / (1°)")),
        (
            "0,5,2°/1°",
            Kind::Number,
            "(2°) / (1°)",
            Some("(2°) / (1°)"),
        ),
        ("0,5,k/(-2°)", Kind::Number, "k / (-2°)", Some("k / (-2°)")),
        (
            "0,5,(1°/2)/k",
            Kind::Number,
            "(1°) / 2 / k",
            Some("(1°) / 2 / k"),
        ),
        (
            "0,5,k/(1°/2)",
            Kind::Number,
            "k / ((1°) / 2)",
            Some("k / ((1°) / 2)"),
        ),
        ("0,5,k*1°", Kind::Number, "k°", Some("k°")),
        ("0,5,(k/2)*1°", Kind::Number, "(k / 2)°", Some("(k / 2)°")),
        ("0,5,k*1.0°", Kind::Number, "k°", Some("(k * 1.0°)")),
        (
            "0,5,k*1.001°",
            Kind::Number,
            "k * 1.001°",
            Some("(k * 1.001°)"),
        ),
        ("0,360°,2*k", Kind::Angle, "2k", Some("(2 * k)")),
        ("0,360°,2π/180", Kind::Angle, "2°", Some("(2 * pi / 180)")),
        ("0,360°,2°+3°", Kind::Angle, "5°", Some("2° + 3°")),
    ] {
        let mut wb = Workbench::from_script("k = 5°\nn = 90°").unwrap();
        wb.run_line(&format!("a = Slider({args})")).unwrap();
        for phase in ["make", "open", "move", "reload"] {
            if phase == "move" {
                wb.run_line("SetValue(k,7°)").unwrap();
            }
            let c = wb.construction();
            let id = c.id("a").unwrap();
            let at = format!("Slider({args}) after {phase}");
            assert_eq!(c.kind(id), kind, "{at}");
            let file = wb.export_ggb(None).unwrap();
            let xml = geo_import::archive::extract_xml(&file).unwrap();
            let a = geo_import::xml::parse(&xml)
                .unwrap()
                .items
                .into_iter()
                .find_map(|item| match item {
                    geo_import::xml::Item::Element(el) if el.label == "a" => el.slider_animation,
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{at} lost its animation"));
            // The XML reader starts with the angle default when
            // an automatic step left the attribute out.
            let step = if kind == Kind::Angle && step.is_none() && phase != "make" {
                Some(DEGREE)
            } else {
                step
            };
            // The XML reader distributes the minus through a bracketed
            // degree product. A second read returns to the first form.
            let (field, step) = match (args, phase) {
                ("0,5,k/(-k°)", "open" | "move") => ("k / ((-k)°)", Some("k / (((-k))°)")),
                ("0,5,-(k*1°)", "open" | "move") => ("(-k)°", Some("((-k))°")),
                _ => (field, step),
            };
            assert_eq!(a.step.as_deref(), step, "{at}");
            assert_eq!(wb.property_value(id, Field::SliderStep), field, "{at}");
            if matches!(phase, "make" | "move") {
                wb.load_bytes(&file, "angles.ggb").unwrap();
            }
        }
    }
}

#[test]
fn a_live_slider_step_changes_to_automatic_only_if_nan_when_opened() {
    // Desktop 112919f. A command rejects either non-finite value as a
    // fixed increment. The XML reader tests NaN alone. A later change
    // to the argument does not re-run either of those tests.
    use geo_app_core::properties::Field;
    for (end, source, label) in [
        ("100", "v/v", "v / v"),
        ("720°", "v/v", "v / v"),
        ("100", "1/v", "1 / v"),
        ("720°", "1/v", "1 / v"),
    ] {
        let line = format!("v = 1\nk = 2\na = Slider(0,{end},{source},k)");
        let mut wb = Workbench::from_script(&line).unwrap();
        let nan = source == "v/v";
        for phase in ["make", "pole", "open", "recover", "reload"] {
            match phase {
                "open" | "reload" => {
                    let file = wb.export_ggb(None).unwrap();
                    wb.load_bytes(&file, "pole.ggb").unwrap();
                }
                "pole" => {
                    wb.run_line("SetValue(v,0)").unwrap();
                }
                "recover" => {
                    wb.run_line("SetValue(v,1)").unwrap();
                }
                _ => (),
            }
            let at = format!("{line} after {phase}");
            let c = wb.construction();
            let a = c.id("a").unwrap();
            let angle = c.kind(a) == Kind::Angle;
            let lost = nan && matches!(phase, "open" | "recover" | "reload");
            let default = angle && lost && phase == "reload";
            let expected = if default {
                "1°"
            } else if nan && phase != "make" {
                ""
            } else {
                label
            };
            assert_eq!(wb.property_value(a, Field::SliderStep), expected, "{at}");
            let drag = c.slider_pointer_value(a, (49., c.slider_style(a).width), false);
            if phase == "pole" || (phase == "open" && !nan) {
                assert_eq!(drag, None, "{at}");
            } else {
                let target: f64 = if !angle {
                    if lost {
                        24.6
                    } else {
                        25.
                    }
                } else if default {
                    196_f64.to_radians()
                } else if lost {
                    195_f64.to_radians()
                } else {
                    3.
                };
                assert!((drag.unwrap() - target).abs() <= 1e-9, "{at}: {drag:?}");
            }
            let xml = exported_xml(&wb);
            let attributes = xml
                .split_once(r#"label="a">"#)
                .unwrap()
                .1
                .split_once("</element>")
                .unwrap()
                .0;
            let step = attributes
                .split_once(" step=\"")
                .map(|(_, rest)| rest.split('"').next().unwrap());
            let want = if default {
                Some("0.017453292519943295")
            } else if lost {
                None
            } else {
                Some(label)
            };
            assert_eq!(step, want, "{at}");
        }
    }
}

#[test]
fn crossed_slider_bounds_clear_the_sweep_until_a_value_is_set_again() {
    // Desktop 112919f. A bound update and an explicit assignment take
    // different paths through GeoNumeric when the interval is reversed.
    for (style, shown, sweep) in [(0, 45, 300), (1, 120, 300), (2, 45, 300), (3, 45, 45)] {
        let line = format!("k = 360°\nb = 0°\na = Slider(b,k)\n$angleStyle(a, {style})\nd = a/1°");
        let mut wb = Workbench::from_script(&line).unwrap();
        for cmd in ["SetValue(a,60°)", "SetValue(k,45°)", "SetValue(b,120°)"] {
            wb.run_line(cmd).unwrap();
        }
        let check = |wb: &Workbench, want: Option<(i32, i32)>| {
            let c = wb.construction();
            let a = c.id("a").unwrap();
            let raw = c.free_angle_raw(a).unwrap();
            let d = c.numeric_value("d").unwrap_or(f64::NAN);
            if let Some((shown, sweep)) = want {
                assert!((d - f64::from(shown)).abs() <= 1e-9, "{style}: {d}");
                assert!(
                    (raw.to_degrees() - f64::from(sweep)).abs() <= 1e-9,
                    "{style}: {raw}"
                );
            } else {
                assert!(d.is_nan() && raw.is_nan(), "{style}: {d}, {raw}");
                assert!(!c.value(a).is_defined());
            }
        };
        check(&wb, None);
        wb.run_line("SetValue(a,90°)").unwrap();
        check(
            &wb,
            Some((
                if style == 2 { 45 } else { 120 },
                if style == 3 { 120 } else { 90 },
            )),
        );
        wb.run_line("SetValue(a,300°)").unwrap();
        check(&wb, Some((shown, sweep)));
        let file = wb.export_ggb(None).unwrap();
        wb.load_bytes(&file, "crossing.ggb").unwrap();
        check(&wb, None);
        wb.run_line("SetValue(a,120°)").unwrap();
        check(&wb, Some((45, if style == 3 { 45 } else { 120 })));
        wb.run_line("SetValue(b,5°)").unwrap();
        check(&wb, Some((45, 45)));
    }
}

#[test]
fn a_slider_with_a_live_endpoint_resolves_its_sweep_again_on_file_read() {
    // Desktop 112919f. With two independent literals the lower limit is
    // applied first. An update of either named endpoint resolves the
    // number again with both limits in place.
    for (ends, style, value, visible, raw) in [
        ("0°,90°", 1, 120, 90, 120),
        ("0°,90°", 1, 240, 90, 120),
        ("0°,90°", 1, 295, 65, 65),
        ("0°,90°", 2, 120, 90, 240),
        ("0°,45°*2", 1, 120, 90, 120),
        ("0°,π/2", 1, 120, 90, 120),
        ("0°,k", 1, 120, 90, 90),
        ("b,90°", 1, 120, 90, 90),
        ("b,k", 2, 120, 90, 90),
        ("b+0°,90°", 1, 120, 90, 90),
        ("0°,n*90°", 1, 120, 90, 90),
        ("120°,360°", 1, 40, 120, 120),
        ("120°,180°", 2, 40, 180, 320),
    ] {
        let line = format!(
            "k = 90°\nb = 0°\nn = 1\na = Slider({ends})\n$angleStyle(a, {style})\nd = a/1°"
        );
        let mut wb = Workbench::from_script(&line).unwrap();
        wb.run_line(&format!("SetValue(a,{value}°)")).unwrap();
        for phase in ["make", "open", "reload"] {
            if phase != "make" {
                let file = wb.export_ggb(None).unwrap();
                wb.load_bytes(&file, "sweep.ggb").unwrap();
            }
            let at = format!("{line}, {value}° after {phase}");
            let c = wb.construction();
            let a = c.id("a").unwrap();
            let sweep = c.free_angle_raw(a).unwrap().to_degrees();
            let expected = if phase == "make" { value } else { raw };
            assert!(
                (sweep - f64::from(expected)).abs() <= 1e-9,
                "{at}: {sweep} expected {expected}"
            );
            let read = c.numeric_value("d").unwrap();
            assert!(
                (read - f64::from(visible)).abs() <= 1e-9,
                "{at}: {read} expected {visible}"
            );
        }
    }
}

#[test]
fn moving_an_endpoint_reapplies_the_angle_style_before_limiting_the_value() {
    // Desktop 112919f. GeoAngle.setValue applies the angle style, then
    // GeoNumeric.setValue limits the result to the interval. The arrays
    // give the value used by dependents and the raw angle saved to XML
    // in degrees. The next endpoint update starts with the first value.
    use geo_kernel::Value as Scalar;
    for (style, deg, values, sweeps) in [
        (
            0,
            60,
            [60, 45, 45, 45, 120, 120, 120, 300, 120],
            [60, 60, 45, 45, 45, 120, 120, 300, 300],
        ),
        (
            0,
            295,
            [295, 45, 45, 45, 120, 120, 120, 300, 120],
            [295, 295, 45, 45, 45, 120, 120, 300, 300],
        ),
        (
            0,
            390,
            [30, 30, 30, 30, 120, 120, 120, 300, 120],
            [30, 30, 30, 30, 30, 120, 120, 300, 300],
        ),
        (
            0,
            -20,
            [340, 45, 45, 45, 120, 120, 120, 300, 120],
            [340, 340, 45, 45, 45, 120, 120, 300, 300],
        ),
        (
            1,
            60,
            [60, 45, 45, 45, 120, 120, 120, 60, 60],
            [60, 60, 45, 45, 45, 120, 120, 300, 60],
        ),
        (
            1,
            295,
            [65, 45, 45, 45, 120, 120, 120, 60, 60],
            [295, 65, 45, 45, 45, 120, 120, 300, 60],
        ),
        (
            1,
            390,
            [30, 30, 30, 30, 120, 120, 120, 60, 60],
            [30, 30, 30, 30, 30, 120, 120, 300, 60],
        ),
        (
            1,
            -20,
            [20, 20, 20, 20, 120, 120, 120, 60, 60],
            [340, 20, 20, 20, 20, 120, 120, 300, 60],
        ),
        (
            2,
            60,
            [300, 45, 45, 315, 315, 315, 315, 300, 120],
            [60, 300, 45, 45, 315, 315, 315, 300, 300],
        ),
        (
            2,
            295,
            [295, 45, 45, 315, 315, 315, 315, 300, 120],
            [295, 295, 45, 45, 315, 315, 315, 300, 300],
        ),
        (
            2,
            390,
            [330, 45, 45, 315, 315, 315, 315, 300, 120],
            [30, 330, 45, 45, 315, 315, 315, 300, 300],
        ),
        (
            2,
            -20,
            [340, 45, 45, 315, 315, 315, 315, 300, 120],
            [340, 340, 45, 45, 315, 315, 315, 300, 300],
        ),
        (
            3,
            60,
            [60, 45, 45, 45, 120, 120, 120, 300, 120],
            [60, 45, 45, 45, 120, 120, 120, 300, 120],
        ),
        (
            3,
            295,
            [295, 45, 45, 45, 120, 120, 120, 300, 120],
            [295, 45, 45, 45, 120, 120, 120, 300, 120],
        ),
        (
            3,
            390,
            [360, 45, 45, 45, 120, 120, 120, 300, 120],
            [360, 45, 45, 45, 120, 120, 120, 300, 120],
        ),
        (
            3,
            -20,
            [0, 0, 0, 0, 120, 120, 120, 300, 120],
            [0, 0, 0, 0, 120, 120, 120, 300, 120],
        ),
    ] {
        let line = format!("k = 360°\nb = 0°\na = Slider(b,k)\n$angleStyle(a, {style})\nd = a/1°");
        let mut wb = Workbench::from_script(&line).unwrap();
        let initial = format!("SetValue(a,{deg}°)");
        let commands = [
            initial.as_str(),
            "SetValue(k,45°)",
            "open",
            "SetValue(k,360°)",
            "SetValue(b,120°)",
            "open",
            "SetValue(b,0°)",
            "SetValue(a,300°)",
            "SetValue(k,120°)",
        ];
        for (cmd, (shown, raw)) in commands.into_iter().zip(values.into_iter().zip(sweeps)) {
            if cmd == "open" {
                let file = wb.export_ggb(None).unwrap();
                wb.load_bytes(&file, "style.ggb").unwrap();
            } else {
                wb.run_line(cmd).unwrap();
            }
            let at = format!("style {style}, {deg}° after {cmd}");
            let c = wb.construction();
            let a = c.id("a").unwrap();
            let Scalar::Number(angle) = c.value(a) else {
                panic!("{at}")
            };
            let Scalar::Number(read) = c.value(c.id("d").unwrap()) else {
                panic!("{at}")
            };
            let raw_angle = c.free_angle_raw(a).unwrap();
            assert_eq!(c.angle_style(a).unwrap().xml_code(), style, "{at}");
            assert!(
                (angle - f64::from(shown).to_radians()).abs() <= 1e-9,
                "{at} angle {} expected {shown}",
                angle.to_degrees()
            );
            assert!(
                (read - f64::from(shown)).abs() <= 1e-9,
                "{at} dependent {read} expected {shown}"
            );
            assert!(
                (raw_angle - f64::from(raw).to_radians()).abs() <= 1e-9,
                "{at} raw {} expected {raw}",
                raw_angle.to_degrees()
            );
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_decimal_definition_before_the_cached_double() {
    // The two adjacent doubles also occur in the importer's free_objects test.
    let xml = br#"<geogebra format="5.0"><construction>
        <expression label="r" exp="0.3"/>
        <element type="numeric" label="r"><value val="0.30000000000000004"/></element>
        <element type="numeric" label="s"><value val="0.30000000000000004"/></element>
        <expression label="u" type="numeric" exp="0.20"/>
        <element type="numeric" label="u"><value val="0.3"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(xml, "decimals.xml").unwrap();
    let exported = wb.export_ggb(None).unwrap();
    let (a, b) = review_oracle(xml, &exported);
    for snap in [a, b] {
        assert_eq!(snap["reported"], json!([]));
        for (label, expected) in [("r", 0.3), ("s", 0.1 + 0.2), ("u", 0.2)] {
            assert_eq!(
                snap["objects"][label]["value"].as_f64(),
                Some(expected),
                "{label}"
            );
            assert_eq!(
                wb.construction().numeric_value(label),
                Some(expected),
                "{label}"
            );
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_saved_definition_of_a_reassigned_slider_before_its_interval() {
    let mut w=Workbench::from_script("k=2\na=Slider(0,k,0.1)\nd=2a\nb=Slider(0°,k,5°)\np=2b\nh=Slider(0,k,0.2)\nq=2h\nj=Slider(0,k,0.2)\nr=2j\ns=2k\nt=2s").unwrap();
    for line in ["a=9", "b=-9", "h=9°", "j=?", "s=Slider(0,k,0.1)"] {
        w.run_line(line).unwrap();
    }
    let before = w.export_ggb(None).unwrap();
    w.load_bytes(&before, "assignments.ggb").unwrap();
    assert!(w.notice.is_none(), "{:?}", w.notice);
    let after = w.export_ggb(None).unwrap();
    let (a, b) = review_oracle(&before, &after);
    for snap in [a, b] {
        assert_eq!(snap["reported"], json!([]));
        for (name, expected) in [
            ("a", 2.),
            ("d", 4.),
            ("b", -9.),
            ("p", -18.),
            ("h", 9_f64.to_radians()),
            ("q", 18_f64.to_radians()),
            ("j", 1.),
            ("r", 2.),
            ("s", 4.),
            ("t", 8.),
        ] {
            assert_json(&json!(expected), &snap["objects"][name]["value"], name);
            assert_json(
                &json!(expected),
                &json!(w.construction().numeric_value(name).unwrap()),
                name,
            );
        }
        for (name, kind) in [("b", "number"), ("h", "angle"), ("j", "number")] {
            assert_eq!(snap["objects"][name]["type"], kind, "{name}");
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_same_angle_steps_and_clamps_the_reopened_slider() {
    let mut wb=Workbench::from_script("k = 5°\nu = Slider(0,5)\na = Slider(0°,360°)\ng = Slider(0°,360°,k)\nh = Slider(0°,360°,2*k)\nb = 0°\nm = 360°\nr = Slider(b,m)\n$angleStyle(r, 1)\np = r/1°").unwrap();
    wb.run_line("SetValue(r,295°)").unwrap();
    let before = wb.export_ggb(None).unwrap();
    wb.load_bytes(&before, "sliders.ggb").unwrap();
    wb.run_line("SetValue(k,7°)").unwrap();
    wb.run_line("SetValue(m,45°)").unwrap();
    let after = wb.export_ggb(None).unwrap();
    let (a, b) = review_oracle(&before, &after);
    for (snap, deg, angle) in [(a, 5_f64, 65_f64), (b, 7., 45.)] {
        assert_eq!(snap["reported"], json!([]));
        let style = &snap["styles"];
        assert_eq!(style["u"]["animation"]["step"], Value::Null);
        assert_eq!(style["r"]["angle_style"], json!(1));
        for (name, step) in [("a", 1_f64), ("g", deg), ("h", 2. * deg), ("r", 1.)] {
            assert_json(
                &json!(step.to_radians()),
                &style[name]["animation"]["step"],
                name,
            );
        }
        let objects = &snap["objects"];
        assert_json(&json!(angle.to_radians()), &objects["r"]["value"], "r");
        assert_json(&json!(angle), &objects["p"]["value"], "p");
    }
}

#[test]
fn angle_sliders_keep_their_degrees_as_the_reference_saves_them() {
    let elements = |text: &str| {
        geo_import::xml::parse(text)
            .unwrap()
            .items
            .into_iter()
            .filter_map(|item| match item {
                geo_import::xml::Item::Element(el) => Some((el.label.clone(), el)),
                _ => None,
            })
            .collect::<BTreeMap<_, _>>()
    };
    let dir = repo_root().join("golden/ggb/saved");
    for case in 1..=3 {
        let file = format!("saved-angle-slider-00{case}.xml");
        let saved = fs::read_to_string(dir.join(&file)).unwrap();
        let mut wb = Workbench::default();
        wb.load_bytes(saved.as_bytes(), &file).unwrap();
        let c = wb.construction();
        let alpha = c.id("α").unwrap();
        assert_eq!(c.kind(alpha), Kind::Angle, "{file}");
        assert!(c.has_slider_bounds(alpha), "{file}");
        let (want, got) = (elements(&saved), elements(&exported_xml(&wb)));
        let (want, got) = (&want["α"], &got["α"]);
        assert_eq!(got.slider, want.slider, "{file}: slider");
        assert_eq!(
            got.slider_animation, want.slider_animation,
            "{file}: animation"
        );
        assert_eq!(
            got.object_style.slider, want.object_style.slider,
            "{file}: slider layout"
        );
        assert_eq!(
            got.object_style.knob_size, want.object_style.knob_size,
            "{file}: knob"
        );
    }
    // the slider tab keeps a typed increment and interval
    let mut wb = Workbench::from_script("α = Slider(0°, 90°)").unwrap();
    for (field, value) in [
        (geo_app_core::properties::Field::SliderStep, "5°"),
        (geo_app_core::properties::Field::SliderMax, "270°"),
    ] {
        wb.edit_property(&["α".to_owned()], field, value, None)
            .unwrap();
    }
    let xml = exported_xml(&wb);
    let angle = xml.split_once(r#"label="α">"#).unwrap().1;
    let angle = angle.split_once("</element>").unwrap().0;
    assert!(
        angle.contains(r#"min="0°""#) && angle.contains(r#"max="270°""#),
        "{angle}"
    );
    assert!(angle.contains(r#"step="5°""#), "{angle}");
    // a random angle slider stays random and an angle (`GeoNumeric.setRandom`)
    wb.edit_property(
        &["α".to_owned()],
        geo_app_core::properties::Field::SliderRandom,
        "true",
        None,
    )
    .unwrap();
    let (_, reloaded) = round_trip("a random angle slider", &wb, None);
    let c = reloaded.construction();
    let alpha = c.id("α").unwrap();
    assert_eq!(c.kind(alpha), Kind::Angle);
    assert!(c.is_random_slider(alpha));
    assert_eq!(
        c.slider_bound_sources(alpha),
        [Some("0°".into()), Some("270°".into())]
    );
}

fn exported_xml(wb: &Workbench) -> String {
    let bytes = wb.export_ggb(None).unwrap();
    geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned()
}

#[test]
fn an_object_its_element_tag_creates_stays_hidden_without_a_show_tag() {
    // `ConsElementXMLHandler` hides an object that its element tag creates
    // until a `<show>` tag; an object with a definition stays visible.
    let xml = br#"<?xml version="1.0" encoding="utf-8"?>
<geogebra format="5.0"><construction>
<element type="point" label="A"><coords x="1" y="2" z="1"/></element>
<expression label="B" exp="(3, 4)"/>
<element type="point" label="B"><coords x="3" y="4" z="1"/></element>
<element type="point" label="C"><coords x="5" y="6" z="1"/></element>
</construction></geogebra>"#;
    let mut wb = review_workbench(xml);
    let id = |wb: &Workbench, label: &str| wb.construction().id(label).unwrap();
    assert!(!wb.is_visible(id(&wb, "A")));
    assert!(wb.is_visible(id(&wb, "B")));
    let c = id(&wb, "C");
    wb.toggle_visible(c);
    assert!(wb.is_visible(c));
    let xml = exported_xml(&wb);
    let element = |label: &str| {
        let start = xml.find(&format!(r#"label="{label}">"#)).unwrap();
        xml[start..start + xml[start..].find("</element>").unwrap()].to_owned()
    };
    // The reader hides A without the tag, while B keeps its expression and
    // stays visible. C needs an explicit tag after it is shown by the user.
    assert!(!element("A").contains("<show"), "{}", element("A"));
    assert!(xml.contains(r#"<expression label="B" exp="(3, 4)" type="point"/>"#));
    assert!(!element("B").contains("<show"), "{}", element("B"));
    assert!(
        element("C").contains(r#"<show object="true""#),
        "{}",
        element("C")
    );
    let again = review_workbench(&wb.export_ggb(None).unwrap());
    assert!(!again.is_visible(id(&again, "A")));
    assert!(again.is_visible(id(&again, "B")));
    assert!(again.is_visible(id(&again, "C")));
}

#[test]
fn normal_function_archive_keeps_the_default_cumulative_flag() {
    let wb = Workbench::from_script(
        "m = 2\ns = 3\nf = Normal(m,s,x)\ng = Normal(m,s,(( x )),false)\nh = Normal(m,s,(x))\na = f(-1)\nb = g(-1)\ni = h(-1)\nf2 = (Normal(m,s,x))\nf3 = 2*Normal(m,s,(x))\nu = f2(-1)\nv = f3(-1)\nf4 = If(x>0,Normal(0,1,(x)),0)\nw = f4(1)\nf5 = Normal(0,1,+x)\nf6 = 2*Normal(0,1,--x)\nf7 = Normal(0,1,+(x),false)\np = f5(1)\nq = f6(1)\nr = f7(1)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert_eq!(
        xml.matches("a0=\"m\" a1=\"s\" a2=\"x\" a3=\"true\"")
            .count(),
        2
    );
    assert!(xml.contains("a0=\"m\" a1=\"s\" a2=\"x\" a3=\"false\""));
    assert!(xml.contains("(Normal(m,s,x, true))"));
    assert!(xml.contains("2*Normal(m,s,x, true)"));
    assert!(xml.contains("a1=\"Normal(0,1,x, true)\""));
    // A unary plus or an even run of minus signs still selects the function.
    assert!(xml.contains("a0=\"0\" a1=\"1\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Normal(0,1,x, true)"));
    assert!(xml.contains("a0=\"0\" a1=\"1\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x") && !xml.contains("--x"));
    let (_, reopened) = round_trip("normal CDF and density", &wb, None);
    for label in ["a", "b", "i", "u", "v", "w", "p", "q", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn exponential_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "r = 2\nf = Exponential(r,(x))\ng = 2*Exponential(r,x)\nh = If(x>0,Exponential(r,x),0)\na = f(1)\nb = g(1)\nc = h(1)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"r\" a1=\"x\" a2=\"true\""));
    assert!(xml.contains("2*Exponential(r,x, true)"));
    assert!(xml.contains("a1=\"Exponential(r,x, true)\""));
    let (_, reopened) = round_trip("exponential functions", &wb, None);
    for label in ["a", "b", "c"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn cauchy_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 2\nf = Cauchy(0,s,(x))\ng = 2*Cauchy(0,s,x)\nh = If(x>0,Cauchy(0,s,x),0)\nk = Cauchy(0,s,+x)\nl = Exponential(2,--x)\na = f(1)\nb = g(1)\nc = h(1)\nd = k(1)\ne = l(1)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"0\" a1=\"s\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Cauchy(0,s,x, true)"));
    assert!(xml.contains("a1=\"Cauchy(0,s,x, true)\""));
    assert!(!xml.contains("+x") && !xml.contains("--x"));
    let (_, reopened) = round_trip("Cauchy functions", &wb, None);
    for label in ["a", "b", "c", "d", "e"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn logistic_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 2\nf = Logistic(1,s,(x))\ng = 2*Logistic(1,s,x)\nh = If(x>0,Logistic(1,s,x),0)\nk = Logistic(1,s,+x,false)\na = f(1)\nb = g(1)\nc = h(1)\nd = k(1)\ne = InverseLogistic(1,s,0.25)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"1\" a1=\"s\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Logistic(1,s,x, true)"));
    assert!(xml.contains("a1=\"Logistic(1,s,x, true)\""));
    assert!(xml.contains("a0=\"1\" a1=\"s\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("Logistic functions", &wb, None);
    for label in ["a", "b", "c", "d", "e"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn log_normal_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 2\nf = LogNormal(1,s,(x))\ng = 2*LogNormal(1,s,x)\nh = If(x>0,LogNormal(1,s,x),0)\nk = LogNormal(1,s,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseLogNormal(1,s,0.25)\nr = LogNormal(1,s,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"1\" a1=\"s\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*LogNormal(1,s,x, true)"));
    assert!(xml.contains("a1=\"LogNormal(1,s,x, true)\""));
    assert!(xml.contains("a0=\"1\" a1=\"s\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("LogNormal functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn weibull_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 2\nf = Weibull(1.5,s,(x))\ng = 2*Weibull(1.5,s,x)\nh = If(x>0,Weibull(1.5,s,x),0)\nk = Weibull(1.5,s,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseWeibull(1.5,s,0.25)\nr = Weibull(1.5,s,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"1.5\" a1=\"s\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Weibull(1.5,s,x, true)"));
    assert!(xml.contains("a1=\"Weibull(1.5,s,x, true)\""));
    assert!(xml.contains("a0=\"1.5\" a1=\"s\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("Weibull functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn gamma_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 2\nf = Gamma(1.5,s,(x))\ng = 2*Gamma(1.5,s,x)\nh = If(x>0,Gamma(1.5,s,x),0)\nk = Gamma(1.5,s,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseGamma(1.5,s,0.25)\nr = Gamma(1.5,s,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"1.5\" a1=\"s\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Gamma(1.5,s,x, true)"));
    assert!(xml.contains("a1=\"Gamma(1.5,s,x, true)\""));
    assert!(xml.contains("a0=\"1.5\" a1=\"s\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("Gamma functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn chisquared_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 3\nf = ChiSquared(s,(x))\ng = 2*ChiSquared(s,x)\nh = If(x>0,ChiSquared(s,x),0)\nk = ChiSquared(s,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseChiSquared(s,0.25)\nr = ChiSquared(s,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"s\" a1=\"x\" a2=\"true\""));
    assert!(xml.contains("2*ChiSquared(s,x, true)"));
    assert!(xml.contains("a1=\"ChiSquared(s,x, true)\""));
    assert!(xml.contains("a0=\"s\" a1=\"x\" a2=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("ChiSquared functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn erlang_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "k = 3\nl = 2\nf = Erlang(k,l,(x))\ng = 2*Erlang(k,l,x)\nh = If(x>0,Erlang(k,l,x),0)\nq = Erlang(k,l,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = q(1.5)\nr = Erlang(k,l,1.5,false)\ns = Erlang(k,l,1.5)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"k\" a1=\"l\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*Erlang(k,l,x, true)"));
    assert!(xml.contains("a1=\"Erlang(k,l,x, true)\""));
    assert!(xml.contains("a0=\"k\" a1=\"l\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("Erlang functions", &wb, None);
    for label in ["a", "b", "c", "d", "r", "s"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn tdistribution_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "s = 3\nf = TDistribution(s,(x))\ng = 2*TDistribution(s,x)\nh = If(x>0,TDistribution(s,x),0)\nk = TDistribution(s,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseTDistribution(s,0.25)\nr = TDistribution(s,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"s\" a1=\"x\" a2=\"true\""));
    assert!(xml.contains("2*TDistribution(s,x, true)"));
    assert!(xml.contains("a1=\"TDistribution(s,x, true)\""));
    assert!(xml.contains("a0=\"s\" a1=\"x\" a2=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("TDistribution functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn fdistribution_functions_round_trip_with_explicit_flags() {
    let wb = Workbench::from_script(
        "m = 3\nn = 5\nf = FDistribution(m,n,(x))\ng = 2*FDistribution(m,n,x)\nh = If(x>0,FDistribution(m,n,x),0)\nk = FDistribution(m,n,+x,false)\na = f(1.5)\nb = g(1.5)\nc = h(1.5)\nd = k(1.5)\ne = InverseFDistribution(m,n,0.25)\nr = FDistribution(m,n,1.5,false)",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    assert!(xml.contains("a0=\"m\" a1=\"n\" a2=\"x\" a3=\"true\""));
    assert!(xml.contains("2*FDistribution(m,n,x, true)"));
    assert!(xml.contains("a1=\"FDistribution(m,n,x, true)\""));
    assert!(xml.contains("a0=\"m\" a1=\"n\" a2=\"x\" a3=\"false\""));
    assert!(!xml.contains("+x"));
    let (_, reopened) = round_trip("FDistribution functions", &wb, None);
    for label in ["a", "b", "c", "d", "e", "r"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_eq!(value(&reopened), value(&wb), "{label}");
    }
}

#[test]
fn values_of_kept_distributions_reload_undefined() {
    // After a refused build the commands show the distribution they kept.
    // The pinned reference loads the saved file with new algorithms, which
    // keep none, so every one of them reloads undefined.
    let mut wb = Workbench::from_script(
        "k = 2\nl = 3\nt = 1\np = 0.5\na = Weibull(k,l,t)\nc = Gamma(k,l,t,false)\nq = InverseWeibull(k,l,p)\nb = a + 1\nm = 0\ns = 1\nn = Normal(m,s,t)",
    )
    .unwrap();
    for (label, value) in [("l", -1.0), ("s", -1.0), ("t", 2.0), ("p", 0.25)] {
        let id = wb.construction().id(label).unwrap();
        assert!(wb.set_number(id, value), "{label}");
    }
    let value = |w: &Workbench, label: &str| {
        let c = w.construction();
        c.value(c.id(label).unwrap())
    };
    for label in ["a", "c", "q", "b", "n"] {
        assert!(value(&wb, label).is_defined(), "{label}");
    }
    let (_, reopened) = round_trip("kept distributions", &wb, None);
    for label in ["a", "c", "q", "b", "n"] {
        assert!(!value(&reopened, label).is_defined(), "{label}");
    }
}

#[test]
fn reloaded_fit_lines_follow_point_edits() {
    let wb = Workbench::from_script(
        "A = (1, 2)\nB = (3, 4)\nC = (5, 1)\nL = {A, B, C}\ng = FitLine(L)\nh = FitLineX({A, B, C})",
    )
    .unwrap();
    let (_, mut reloaded) = round_trip("fit lines", &wb, None);
    let original = Workbench::from_script(
        "A = (1, 7)\nB = (3, 4)\nC = (5, 1)\nL = {A, B, C}\ng = FitLine(L)\nh = FitLineX({A, B, C})",
    )
    .unwrap();
    assert!(reloaded.move_point(reloaded.construction().id("A").unwrap(), 1.0, 7.0));
    for label in ["g", "h"] {
        let value = |w: &Workbench| {
            let c = w.construction();
            c.value(c.id(label).unwrap())
        };
        assert_ne!(value(&wb), value(&original));
        assert_eq!(value(&reloaded), value(&original), "{label}");
    }
}

#[test]
fn reloaded_line_calls_follow_point_edits() {
    let wb = Workbench::from_script(
        "A = (0, 1)\nB = (2, 5)\ng = Line(A, B)\na = g(3)\nf(x) = 1 + g(x)\nb = f(3)",
    )
    .unwrap();
    let (_, mut reloaded) = round_trip("a line applied as a function", &wb, None);
    let values = |w: &Workbench| {
        let c = w.construction();
        ["a", "b"].map(|label| c.value(c.id(label).unwrap()))
    };
    let point = reloaded.construction().id("B").unwrap();
    let number = geo_kernel::Value::Number;
    assert_eq!(values(&reloaded), [number(7.0), number(8.0)]);
    assert!(reloaded.move_point(point, 0.0, 5.0));
    assert!(values(&reloaded).iter().all(|v| !v.is_defined()));
    assert!(reloaded.move_point(point, 2.0, 3.0));
    assert_eq!(values(&reloaded), [number(4.0), number(5.0)]);
}

#[test]
fn reloaded_line_expansion_keeps_the_typed_equation() {
    let wb = Workbench::from_script("g: y = (x + 1)/3\nf(x) = g(x)\na = 1/(f(5)-2)").unwrap();
    let (_, reloaded) = round_trip("a line with a typed right-hand side", &wb, None);
    let construction = reloaded.construction();
    assert_eq!(
        construction.value(construction.id("a").unwrap()),
        geo_kernel::Value::Number(f64::INFINITY)
    );
}

#[test]
fn reloaded_typed_line_calls_keep_infinite_coefficients() {
    let wb = Workbench::from_script("n = 0\ng: y = 1/n\nh: y = x/n\na = g(0)\nb = h(1)").unwrap();
    let (_, mut reloaded) = round_trip("typed lines with infinite coefficients", &wb, None);
    let [n, a, b] = ["n", "a", "b"].map(|label| reloaded.construction().id(label).unwrap());
    let outputs = |w: &Workbench| [a, b].map(|id| w.construction().value(id));
    let number = geo_kernel::Value::Number;
    assert_eq!(outputs(&reloaded), [number(f64::INFINITY); 2]);
    assert!(reloaded.set_number(n, -2.0));
    assert_eq!(outputs(&reloaded), [number(-0.5); 2]);
    assert!(reloaded.set_number(n, 0.0));
    assert_eq!(outputs(&reloaded), [number(f64::INFINITY); 2]);
}

#[test]
fn fit_line_archive_checks_definedness_before_the_coefficient_tolerance() {
    for (x, defined, replacement) in [
        ("0.00007", false, "-1.02e-8"),
        ("0.0000715", true, "-9.8e-9"),
    ] {
        let wb = Workbench::from_script(&format!("g = FitLine({{(-{x},0),({x},0)}})")).unwrap();
        let (bytes, reloaded) = round_trip("fit near the definedness threshold", &wb, None);
        let construction = reloaded.construction();
        let value = construction.stored_value(construction.id("g").unwrap());
        assert_eq!(value.is_defined(), defined);
        let (geo_kernel::Value::Line { b, .. } | geo_kernel::Value::UndefinedLine { b, .. }) =
            value
        else {
            panic!("expected fit coefficients");
        };
        let xml = geo_import::archive::extract_xml(&bytes).unwrap();
        let coords = format!(r#"x="0" y="{b}" z="0""#);
        assert!(xml.contains(&coords));
        let changed = xml.replace(&coords, &format!(r#"x="0" y="{replacement}" z="0""#));
        let result = geo_import::import_for_replay(changed.as_bytes()).unwrap();
        assert_eq!(result.mismatched.len(), 1);
        assert_eq!(result.mismatched[0].label, "g");
    }
}

#[test]
fn the_equation_form_of_an_arc_and_a_random_slider_survive_a_round_trip() {
    use geo_app_core::properties::Field;
    let mut wb = Workbench::from_script(
        "A = (0,0)\nB = (2,0)\nC = (0,2)\nc = CircularArc(A,B,C)\nd = CircularSector(A,B,C)\na = Slider(0,5,1)",
    )
    .unwrap();
    for (label, field, value) in [
        ("c", Field::ConicEquation, "2"),
        ("d", Field::ConicEquation, "1"),
        ("a", Field::SliderRandom, "true"),
    ] {
        wb.edit_property(&[label.to_owned()], field, value, None)
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
    }
    let (bytes, reloaded) = round_trip("forms of conic parts", &wb, None);
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(r#"<eqnStyle style="parametric" parameter="t"/>"#));
    assert!(xml.contains(r#"<eqnStyle style="specific"/>"#));
    let c = reloaded.construction();
    use geo_kernel::kernel::EquationForm;
    assert_eq!(
        c.equation_form(c.id("c").unwrap()),
        Some(&EquationForm::Parametric("t".to_owned()))
    );
    assert_eq!(
        c.equation_form(c.id("d").unwrap()),
        Some(&EquationForm::Specific)
    );
    assert!(c.is_random_slider(c.id("a").unwrap()));
}

#[test]
fn reloaded_fit_lines_keep_their_infinite_intercepts() {
    let wb = Workbench::from_script(
        "t = 2^341\ng = FitLine({(0,4*t),(t,5*t)})\nh = FitLineX({(4*t,0),(5*t,t)})",
    )
    .unwrap();
    let (bytes, reloaded) = round_trip("fit lines with infinite intercepts", &wb, None);
    let c = reloaded.construction();
    for (label, a, b, equation) in [("g", 1.0, -1.0, "y = x + ∞"), ("h", -1.0, 1.0, "y = x - ∞")]
    {
        let id = c.id(label).unwrap();
        assert_eq!(geo_app_core::describe::object_text(c, id), equation);
        assert_eq!(
            c.value(id),
            geo_kernel::Value::Line {
                a,
                b,
                c: f64::INFINITY
            }
        );
    }
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let explicit = r#"<eqnStyle style="explicit"/>"#;
    assert_eq!(xml.matches(explicit).count(), 2);
    let implicit = r#"<eqnStyle style="implicit"/>"#;
    let restyled = xml.replacen(explicit, implicit, 1);
    let mut changed = Workbench::default();
    changed
        .load_for_export(restyled.as_bytes(), "restyled fit")
        .unwrap();
    let c = changed.construction();
    assert_eq!(
        c.equation_form(c.id("g").unwrap()),
        Some(&geo_kernel::kernel::EquationForm::Implicit)
    );
    let again = exported_xml(&changed);
    assert_eq!(again.matches(implicit).count(), 1);
    assert_eq!(again.matches(explicit).count(), 1);
    let rescaled = xml.replace(
        r#"x="1" y="-1" z="Infinity""#,
        r#"x="2" y="-2" z="Infinity""#,
    );
    assert!(geo_import::import_for_replay(rescaled.as_bytes())
        .unwrap()
        .mismatched
        .is_empty());
    let wrong_sign = xml.replace(r#"z="Infinity""#, r#"z="-Infinity""#);
    let imported = geo_import::import_for_replay(wrong_sign.as_bytes()).unwrap();
    let labels: Vec<_> = imported
        .mismatched
        .iter()
        .map(|m| m.label.as_str())
        .collect();
    assert_eq!(labels, ["g", "h"]);
    let wrong_normal = xml.replace(
        r#"x="1" y="-1" z="Infinity""#,
        r#"x="2" y="-1" z="Infinity""#,
    );
    let imported = geo_import::import_for_replay(wrong_normal.as_bytes()).unwrap();
    assert_eq!(imported.mismatched.len(), 1);
    assert_eq!(imported.mismatched[0].label, "g");
}

#[test]
fn archive_checks_infinite_components_of_fit_line_directions() {
    let wb = Workbench::from_script(
        "A = (1,-10^308)\nB = (2,10^308)\ng = FitLine({A,B})\nv = Direction(g)",
    )
    .unwrap();
    let (bytes, reloaded) = round_trip("infinite normal", &wb, None);
    let c = reloaded.construction();
    assert_eq!(
        c.value(c.id("v").unwrap()),
        geo_kernel::Value::Vector {
            x: -0.5,
            y: f64::NEG_INFINITY
        }
    );
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    let wrong = xml.replace(
        r#"x="-0.5" y="-Infinity" z="0""#,
        r#"x="-0.5" y="Infinity" z="0""#,
    );
    let imported = geo_import::import_for_replay(wrong.as_bytes()).unwrap();
    assert_eq!(imported.mismatched.len(), 1);
    assert_eq!(imported.mismatched[0].label, "v");
}

#[test]
fn reloaded_undefined_fit_keeps_its_direction_through_edits() {
    let wb = Workbench::from_script(
        "n = 342\nt = 2^n\nL = {(t,t),(2*t,2*t)}\ng = FitLine(L)\nv = Direction(g)",
    )
    .unwrap();
    let (_, mut again) = round_trip("fit with undefined intercept", &wb, None);
    for n in [342, 343, 2] {
        let id = again.construction().id("n").unwrap();
        again.set_number(id, f64::from(n));
        let c = again.construction();
        assert_eq!(c.value(c.id("g").unwrap()).is_defined(), n == 2);
        let component = -2.0_f64.powi(2 * n - 1);
        assert_eq!(
            c.value(c.id("v").unwrap()),
            geo_kernel::Value::Vector {
                x: component,
                y: component
            }
        );
    }
}

#[test]
fn export_keeps_live_slider_endpoints_with_a_colon_label() {
    let mut wb = Workbench::default();
    wb.run_line("b = 36").unwrap();
    wb.run_line("a: Slider(0, If(b == 36, 6, 2))").unwrap();
    let xml = exported_xml(&wb);
    // Desktop 112919f writes both colon and equals assignments using
    // the XML template. Its equality operator must survive another read.
    assert!(xml.contains("max=\"If[b ≟ 36, 6, 2]\""), "{xml}");

    let mut reloaded = Workbench::default();
    reloaded.load_for_export(xml.as_bytes(), "slider").unwrap();
    let c = reloaded.construction();
    assert_eq!(c.slider_interval(c.id("a").unwrap()), Some((0.0, 6.0)));
    for (value, high) in [(4., 2.), (36., 6.)] {
        let b = reloaded.construction().id("b").unwrap();
        assert!(reloaded.set_number(b, value));
        let xml = exported_xml(&reloaded);
        assert!(xml.contains("max=\"If[b ≟ 36, 6, 2]\""), "{xml}");
        reloaded.load_for_export(xml.as_bytes(), "slider").unwrap();
        let c = reloaded.construction();
        assert_eq!(c.slider_interval(c.id("a").unwrap()), Some((0., high)));
    }
}

#[test]
fn reloaded_slider_responds_to_an_edit_of_its_expression_endpoint() {
    let cases = load_all(&repo_root()).unwrap();
    let name = "optimizerreview-reload-001";
    let case = cases.iter().find(|case| case.id == name).unwrap();
    let mut wb = Workbench::from_script(&case.script.join("\n")).unwrap();
    let set = |wb: &mut Workbench, step: &Step| {
        let Step::SetNumber { label, value, .. } = step else {
            panic!("expected a numeric edit");
        };
        assert!(wb.set_number(wb.construction().id(label).unwrap(), *value));
    };
    set(&mut wb, &case.steps[1]);
    let (_, mut reloaded) = round_trip(name, &wb, None);
    set(&mut reloaded, &case.steps[2]);
    let c = reloaded.construction();
    for (label, expected) in &case.snapshots[2] {
        compare_construction_object(expected, c, c.id(label).unwrap())
            .unwrap_or_else(|why| panic!("{label}: {why}"));
    }
}

fn hostile_export() -> (Workbench, String) {
    let mut wb = Workbench::default();
    wb.load_for_export(HOSTILE_FILE, "hostile").unwrap();
    let xml = exported_xml(&wb);
    (wb, xml)
}

#[test]
fn export_writes_no_expression_the_kernel_has_not_evaluated() {
    let (mut wb, xml) = hostile_export();
    for command in ["Execute", "RunClickScript", "SetValue", "Delete"] {
        assert!(!xml.contains(command), "{command} in\n{xml}");
    }
    // Arithmetic over the construction is kept, in the kernel's syntax.
    assert!(
        xml.contains(r#"dynamicr="r" dynamicg="1 - r" dynamicb="r""#),
        "{xml}"
    );
    assert_eq!(xml.matches("dynamicr").count(), 1, "{xml}");
    // The colour follows a number only while the number exists.
    let r = wb.construction().id("r").unwrap();
    assert!(wb.delete(r));
    let xml = exported_xml(&wb);
    assert!(!xml.contains("dynamic"), "{xml}");
    assert!(xml.contains(r#"<objColor r="10" g="20" b="30""#), "{xml}");
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_runs_nothing_from_the_export_of_a_hostile_file() {
    let dir = Scratch::new("hostile");
    let (wb, _) = hostile_export();
    fs::write(dir.0.join("hostile.ggb"), wb.export_ggb(None).unwrap()).unwrap();
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snap: Value =
        serde_json::from_slice(&fs::read(dir.0.join("hostile.ggb.snapshot")).unwrap()).unwrap();
    let styles = snap["styles"].as_object().unwrap();
    // Nothing was deleted and nothing was added.
    let labels: BTreeSet<&str> = styles.keys().map(String::as_str).collect();
    assert_eq!(labels, BTreeSet::from(["A", "B", "C", "a", "r"]));
    assert_eq!(styles["A"]["dynamic_color"], Value::Null);
    assert_eq!(styles["C"]["dynamic_color"], json!(["r", "1 - r", "r"]));
    assert_eq!(styles["a"]["animation"]["speed"], json!(1.0));
    assert_eq!(snap["objects"]["r"]["value"], json!(0.5));
}

#[test]
fn an_undefined_object_keeps_its_saved_style_and_recovers_after_export() {
    let source = fs::read(repo_root().join("golden/ggb/saved/saved-styles-009.xml")).unwrap();
    let mut wb = Workbench::default();
    wb.load_for_export(&source, "undefined").unwrap();
    let undefined = ["Q", "s", "M"];
    for label in undefined {
        let id = wb.construction().id(label).unwrap();
        assert!(!wb.construction().value(id).is_defined(), "{label}");
    }
    let (_, mut again) = round_trip("undefined", &wb, None);
    // The circle comes back onto the line in both documents.
    for document in [&mut wb, &mut again] {
        let center = document.construction().id("C").unwrap();
        assert!(document.move_point(center, 2.0, 0.5));
    }
    for label in undefined {
        let (before, after) = (wb.construction(), again.construction());
        let value = before.value(before.id(label).unwrap());
        assert!(value.is_defined(), "{label}");
        assert_eq!(value, after.value(after.id(label).unwrap()), "{label}");
    }
    // The style written for the undefined point is still written for the
    // defined one.
    let xml = exported_xml(&again);
    let element = &xml[xml.find(r#"label="Q""#).unwrap()..];
    let element = &element[..element.find("</element>").unwrap()];
    for tag in [
        r#"<pointSize val="9"/>"#,
        r#"<pointStyle val="9"/>"#,
        r#"<trace val="true"/>"#,
        r#"<fixed val="true"/>"#,
        r#"dynamicr="r""#,
        r#"<condition showObject="show"/>"#,
    ] {
        assert!(element.contains(tag), "{tag} in\n{element}");
    }
    assert!(!element.contains("NaN"), "{element}");
}

#[test]
fn saved_style_expressions_use_the_xml_template() {
    let mut wb = Workbench::default();
    wb.load_for_export(
        r#"<geogebra format="5.0"><construction>
            <element type="numeric" label="d"><value val="3"/></element>
            <element type="numeric" label="s">
                <value val="1"/>
                <slider min="0 * pi" max="3 * d" width="100" fixed="false" horizontal="true"/>
                <show object="true" label="true"/>
                <animation speed="10.0 * d" step="d / 10" type="0" playing="false"/>
            </element>
            <expression label="t" exp="&quot;hi&quot;" type="text"/>
            <element type="text" label="t"/>
            <element type="button" label="ctrl">
                <show object="true" label="true"/>
                <condition showObject="(t ≠ &quot;&quot;) ∧ (s ≤ 2.0)"/>
            </element>
        </construction></geogebra>"#
            .as_bytes(),
        "style expressions",
    )
    .unwrap();
    let xml = exported_xml(&wb);
    for attribute in [
        r#"min="(0 * pi)""#,
        r#"max="(3 * d)""#,
        r#"step="d / 10""#,
        r#"speed="(10.0 * d)""#,
        r#"showObject="t ≠ &quot;&quot; ∧ s ≤ 2.0""#,
    ] {
        assert!(xml.contains(attribute), "{attribute} in {xml}");
    }
    let mut reopened = Workbench::default();
    reopened
        .load_for_export(xml.as_bytes(), "style expressions")
        .unwrap();
    let c = reopened.construction();
    assert_eq!(c.slider_interval(c.id("s").unwrap()), Some((0.0, 9.0)));
}

#[test]
fn missing_numeric_tags_follow_the_saved_definition() {
    let wb = review_workbench(
        br#"<geogebra format="5.0"><construction>
            <element type="numeric" label="d">
                <value val="3"/><show object="false" label="true"/><layer val="7"/>
            </element>
            <element type="numeric" label="empty">
                <value val="NaN"/><show object="false" label="true"/><labelMode val="1"/>
            </element>
            <expression label="literal" exp="5" type="numeric"/>
            <element type="numeric" label="literal">
                <value val="NaN"/><show object="false" label="true"/><layer val="6"/>
                <labelMode val="1"/>
            </element>
            <element type="numeric" label="s">
                <value val="1"/>
                <slider min="0" max="3" width="100" fixed="false" horizontal="true"/>
                <show object="true" label="true"/>
            </element>
            <expression label="copy" exp="s" type="numeric"/>
            <element type="numeric" label="copy"><value val="1"/></element>
        </construction></geogebra>"#,
    );
    let xml = exported_xml(&wb);
    let element = |label: &str| {
        let (_, start) = xml
            .split_once(&format!(r#"<element type="numeric" label="{label}">"#))
            .unwrap_or_else(|| panic!("missing {label} in {xml}"));
        start.split_once("</element>").unwrap().0
    };
    assert!(element("empty").contains(r#"<layer val="7"/>"#), "{xml}");
    assert!(
        element("empty").contains(r#"<labelMode val="1"/>"#),
        "{xml}"
    );
    assert!(!element("literal").contains("<layer"), "{xml}");
    assert!(!element("literal").contains("<labelMode"), "{xml}");
    assert!(
        element("copy").contains(r#"<show object="false" label="true"/>"#),
        "{xml}"
    );
    assert!(
        element("copy")
            .contains(r#"<lineStyle type="0" thickness="4" typeHidden="1" opacity="255"/>"#),
        "{xml}"
    );
}

#[test]
fn image_fills_keep_the_imported_archive_name() {
    use std::io::{Cursor, Write};

    let name = r"textures\sample.png";
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
            <command name="Polygon">
                <input a0="(0,0)" a1="(3,0)" a2="(0,4)"/><output a0="region"/>
            </command>
            <element type="polygon" label="region">
                <objColor r="0" g="0" b="0" alpha="1" image="{name}"/>
            </element>
        </construction></geogebra>"#
    );
    let png = geo_kernel::kernel::image::encode_png(1, 1, &[0, 100, 200]).unwrap();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.start_file(name, options).unwrap();
    zip.write_all(&png).unwrap();
    let wb = review_workbench(&zip.finish().unwrap().into_inner());
    let saved = wb.export_ggb(None).unwrap();
    assert_eq!(archive_entry(&saved, name), png);
    let xml = geo_import::archive::extract_xml(&saved).unwrap();
    assert!(xml.contains(&format!(r#"image="{name}""#)), "{xml}");
}

#[test]
fn a_style_expression_over_undefined_inputs_is_imported_and_written() {
    let source = fs::read(repo_root().join("golden/ggb/saved/saved-styles-012.xml")).unwrap();
    let notes = geo_import::import(&source).unwrap().notes;
    assert!(
        !notes
            .iter()
            .any(|note| note.contains("dynamic colour") || note.contains("animation")),
        "{notes:?}"
    );
    let mut wb = Workbench::default();
    wb.load_for_export(&source, "undefined-inputs").unwrap();
    let written = [
        r#"dynamicr="x(Q) / 10" dynamicg="sqrt(a)" dynamicb="b""#,
        r#"speed="x(Q) + 1""#,
    ];
    let check = |wb: &Workbench, state: &str| {
        let xml = exported_xml(wb);
        for attribute in written {
            assert!(xml.contains(attribute), "{state}: {attribute} in\n{xml}");
        }
        let number = xml
            .split_once(r#"label="n">"#)
            .unwrap()
            .1
            .split_once("</element>")
            .unwrap()
            .0;
        assert!(
            number.contains("<animation ") && !number.contains(" step="),
            "{state}: {number}"
        );
    };
    check(&wb, "as saved");
    // ConsElementXMLHandler.processAnimationStepList marks a NaN
    // increment automatic on load. SetValue does not make it fixed.
    let id = |wb: &Workbench, label: &str| wb.construction().id(label).unwrap();
    let (center, a, q) = (id(&wb, "C"), id(&wb, "a"), id(&wb, "Q"));
    assert!(wb.move_point(center, 2.0, 0.5));
    assert!(wb.set_number(a, 4.0));
    assert!(wb.construction().value(q).is_defined());
    check(&wb, "defined");
    assert!(wb.move_point(center, 2.0, 5.0));
    assert!(wb.set_number(a, -1.0));
    assert!(!wb.construction().value(q).is_defined());
    check(&wb, "undefined again");
}

#[test]
fn saved_style_expressions_use_the_xml_template_and_remain_live() {
    let source = r#"<geogebra format="5.0"><construction>
      <expression label="a" exp="30°" type="angle"/>
      <element type="angle" label="a"><value val="0.5235987755982988"/></element>
      <element type="point" label="P"><coords x="1" y="2" z="1"/>
        <condition showObject="If[a &gt; (0)°, true, false]"/>
        <objColor r="0" g="0" b="0" alpha="0" dynamicr="sin(a) * 100" dynamicg="a / 2" dynamicb="0"/>
      </element>
      <element type="point" label="Q"><coords x="2" y="3" z="1"/>
        <condition showObject="!Defined(P) ∧ (a &lt; π / 2)"/>
      </element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_for_export(source.as_bytes(), "style-source")
        .unwrap();
    let saved = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&saved).unwrap();
    assert!(
        xml.contains(r#"showObject="If[a &gt; 0°, true, false]""#),
        "{xml}"
    );
    assert!(xml.contains(r#"dynamicr="(sin(a) * 100)""#), "{xml}");
    assert!(
        xml.contains(r#"showObject="(¬Defined[P]) ∧ a &lt; pi / 2""#),
        "{xml}"
    );
    wb.load_for_export(&saved, "style-export").unwrap();
    let point = wb.construction().id("P").unwrap();
    let angle = wb.construction().id("a").unwrap();
    assert!(wb.is_visible(point));
    assert!(wb.set_number(angle, 0.0));
    assert!(!wb.is_visible(point));
}

/// Without the Java reader: the import refuses the files of
/// `HAND_GIVEN_UP`, at which the reference gives up, and reads the others.
#[test]
fn a_file_the_reference_gives_up_is_refused() {
    for (name, source) in hand_written() {
        let refused = geo_import::import(&source).is_err();
        assert_eq!(refused, HAND_GIVEN_UP.contains(&name.as_str()), "{name}");
    }
}

/// The reference gives up exactly the hand-written files the import refuses.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_gives_up_the_files_the_import_refuses() {
    let scratch = Scratch::new("given-up");
    let files = hand_written();
    for (name, source) in &files {
        fs::write(scratch.0.join(format!("{name}.ggb")), archive(source, None)).unwrap();
    }
    let output = lenient_java_snapshots(&scratch.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (name, source) in &files {
        let snapshot: Value = serde_json::from_slice(
            &fs::read(scratch.0.join(format!("{name}.ggb.snapshot"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            snapshot.get("failed").is_some(),
            geo_import::import(source).is_err(),
            "{name}: {snapshot}"
        );
    }
}

#[test]
fn a_document_opened_with_skips_saves_what_it_holds() {
    // `MyXMLHandler.endDocument` reports the elements it could not read and
    // keeps the others, which the document then saves.
    let source = br#"<geogebra><construction>
      <element type="point" label="A"><coords x="1" y="2" z="1"/></element>
      <element type="unsupported" label="B"/>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_bytes(source, "partial.ggb").unwrap();
    assert_eq!(wb.file_import_losses(), (1, 0));
    let saved = wb.export_ggb(None).unwrap();
    let mut again = Workbench::default();
    again.load_for_export(&saved, "saved.ggb").unwrap();
    let c = again.construction();
    assert_eq!(
        c.value(c.id("A").unwrap()),
        geo_kernel::Value::Point { x: 1.0, y: 2.0 }
    );
    assert_eq!(labelled(c).len(), 1);
}

#[test]
fn newly_drawn_objects_save_their_default_appearance() {
    let wb = Workbench::from_script(
        "A = (0, 0)\nB = (1, 0)\nC = (0, 1)\nM = Midpoint(A, B)\ns = Segment(A, B)\n\
        a = Angle(B, A, C)\nl = {(0, 0), (1, 2)}",
    )
    .unwrap();
    let (bytes, _) = round_trip("new-default-appearance", &wb, None);
    let imported = geo_import::import(&bytes).unwrap();
    let saved = &imported.object_styles;
    for (name, radius) in [("A", 5), ("M", 4), ("l", 5)] {
        assert_eq!(saved[name].point_size, Some(radius), "{name}");
        assert_eq!(saved[name].point_style, Some(0), "{name}");
    }
    assert_eq!(saved["s"].line.unwrap().opacity, Some(178));
    assert_eq!(saved["a"].arc_size, Some(30), "{}", exported_xml(&wb));
}

#[test]
fn newly_entered_objects_save_the_reference_class_defaults() {
    let path = repo_root().join("golden/ggb/saved/saved-class-defaults-001");
    let witness: Value =
        serde_json::from_slice(&fs::read(path.with_extension("snapshot")).unwrap()).unwrap();
    let native = geo_import::import(&fs::read(path.with_extension("xml")).unwrap()).unwrap();
    let mut wb = Workbench::default();
    for line in witness["script"].as_array().unwrap() {
        wb.run_line(line.as_str().unwrap()).unwrap();
    }

    let saved = geo_import::import(&wb.export_ggb(None).unwrap()).unwrap();
    for label in [
        "A", "P", "Q", "l", "s", "p", "points", "shapes", "empty", "angle", "f", "g", "curve1",
        "curve2", "h", "v", "surface", "slider", "bars", "chart", "go", "field",
    ] {
        let expected = &native.object_styles[label];
        let actual = saved
            .object_styles
            .get(label)
            .unwrap_or_else(|| panic!("missing {label}: {:?}", saved.skipped));
        assert_eq!(actual.color, expected.color, "{label} color");
        assert!(
            (actual.alpha.unwrap_or(0.0) - expected.alpha.unwrap_or(0.0)).abs() < 1e-8,
            "{label} alpha: {:?} vs {:?}",
            actual.alpha,
            expected.alpha
        );
        assert_eq!(actual.line, expected.line, "{label} line");
        assert_eq!(actual.fixed, expected.fixed, "{label} fixed");
        assert_eq!(actual.background, expected.background, "{label} background");
        assert_eq!(actual.auxiliary, expected.auxiliary, "{label} auxiliary");
    }
}

#[test]
fn newly_entered_rays_vectors_and_conics_save_the_reference_defaults() {
    let path = repo_root().join("golden/ggb/saved/saved-class-defaults-003");
    let witness: Value =
        serde_json::from_slice(&fs::read(path.with_extension("snapshot")).unwrap()).unwrap();
    let reference_bytes = fs::read(path.with_extension("xml")).unwrap();
    let reference = geo_import::import(&reference_bytes).unwrap();
    let mut wb = Workbench::default();
    for line in witness["script"].as_array().unwrap() {
        wb.run_line(line.as_str().unwrap()).unwrap();
    }

    let bytes = wb.export_ggb(None).unwrap();
    let saved = geo_import::import(&bytes).unwrap();
    let mut reference_workbench = Workbench::default();
    reference_workbench
        .load_for_export(&reference_bytes, "classic-defaults.ggb")
        .unwrap();
    let mut reopened = Workbench::default();
    reopened
        .load_for_export(&bytes, "exported-defaults.ggb")
        .unwrap();
    let expected = reference.object_styles;
    let actual = saved.object_styles;
    for label in ["r", "u", "c", "e"] {
        assert_eq!(actual[label].color, expected[label].color, "{label}");
        assert_eq!(actual[label].alpha, expected[label].alpha, "{label}");
        assert_eq!(actual[label].line, expected[label].line, "{label}");
        assert_eq!(
            actual[label].show_label, expected[label].show_label,
            "{label}"
        );
        let expected = reference_workbench.construction();
        let expected = expected.equation_form(expected.id(label).unwrap());
        for construction in [wb.construction(), reopened.construction()] {
            assert_eq!(
                construction.equation_form(construction.id(label).unwrap()),
                expected,
                "{label}"
            );
        }
    }
}

#[test]
fn omitted_colors_take_the_reference_construction_palette() {
    let root = repo_root();
    let cases: Value =
        serde_json::from_slice(&fs::read(root.join("tools/ggb-harness/saved/saved.json")).unwrap())
            .unwrap();
    let case = |id| {
        cases["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["id"] == id)
            .unwrap()
    };
    let mut wb = Workbench::default();
    for line in case("saved-class-defaults-001")["script"]
        .as_array()
        .unwrap()
    {
        wb.run_line(line.as_str().unwrap()).unwrap();
    }
    let xml = case("saved-class-defaults-002")["steps"][0]["xml"]
        .as_str()
        .unwrap();
    wb.load_bytes(xml.as_bytes(), "missing-colors.xml").unwrap();

    let native = geo_import::import(
        &fs::read(root.join("golden/ggb/saved/saved-class-defaults-002.xml")).unwrap(),
    )
    .unwrap();
    for label in ["A", "f", "g", "h"] {
        let id = wb.construction().id(label).unwrap();
        let color = wb.palette().static_color(id);
        assert_eq!(
            Some([color.r, color.g, color.b]),
            native.object_styles[label].color,
            "{label}"
        );
    }
}

const RETAINED_SLOTS: &[(&str, &str, &str)] = &[
    (
        "regular-polygon",
        "A = (0, 0)\nB = (2, 0)\nn = 3\np = Polygon(A, B, n)",
        "n",
    ),
    (
        "polygon-boundary",
        "A = (-1, -1)\nB = (1, -1)\nC = (1, 1)\nD = (-1, 1)\n\
        p = Polygon(A, B, C, D)\nn = 3\ng: y = n\nR = Intersect(g, p)\nQ = $boundarySlot(R_{1}, 2)",
        "n",
    ),
];

#[test]
fn the_file_keeps_inactive_polygon_output_slots() {
    for &(name, script, parameter) in RETAINED_SLOTS {
        let mut wb = Workbench::from_script(script).unwrap();
        let initial = if name == "regular-polygon" { 3.0 } else { 4.0 };
        let number = wb.construction().id(parameter).unwrap();
        if name == "regular-polygon" {
            assert!(wb.set_number(number, 5.0));
        }
        assert!(wb.set_number(number, initial));
        let (_, mut reopened) = round_trip(name, &wb, None);
        let reopened_number = reopened.construction().id(parameter).unwrap();
        for update in [initial, if name == "regular-polygon" { 5.0 } else { 0.0 }] {
            if update != initial {
                assert!(wb.set_number(number, update));
                assert!(reopened.set_number(reopened_number, update));
            }
            let original = wb.construction();
            let reloaded = reopened.construction();
            assert_eq!(
                labelled(original).keys().collect::<Vec<_>>(),
                labelled(reloaded).keys().collect::<Vec<_>>()
            );
            for (label, id) in labelled(original) {
                assert_eq!(
                    original.value(id),
                    reloaded.value(reloaded.id(label).unwrap()),
                    "{name}: {label} at {update}"
                );
            }
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_inactive_polygon_output_slots() {
    let dir = Scratch::new("polygon-slots");
    let mut cases = Vec::new();
    for &(name, script, parameter) in RETAINED_SLOTS {
        let mut wb = Workbench::from_script(script).unwrap();
        if name == "regular-polygon" {
            let number = wb.construction().id(parameter).unwrap();
            assert!(wb.set_number(number, 5.0));
            assert!(wb.set_number(number, 3.0));
        }
        fs::write(
            dir.0.join(format!("{name}.ggb")),
            wb.export_ggb(None).unwrap(),
        )
        .unwrap();
        cases.push((name, wb));
    }
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for (name, wb) in cases {
        let c = wb.construction();
        let native: Value =
            serde_json::from_slice(&fs::read(dir.0.join(format!("{name}.ggb.snapshot"))).unwrap())
                .unwrap();
        for (label, id) in labelled(c) {
            let expected = expected_from_json(&native["objects"][label]).unwrap();
            compare_construction_object(&expected, c, id)
                .unwrap_or_else(|error| panic!("{name}: {label}: {error}"));
        }
    }
}

const CURVE_INTERSECTION_HOLES: &[(&str, &str, &[&str])] = &[
    (
        "first-slot-empty",
        "c = Curve(t, t^2, t, -2, 2)\ng: y = 1\n{, P} = Intersect(g, c)\nA = (9, 9)",
        &["P", "A"],
    ),
    (
        "saved-third-slot",
        "c = Curve(t, t^2, t, -2, 2)\ng: y = 0\nP = Intersect(g, c)\nQ = $boundarySlot(P_{1}, 3)",
        &["P_{1}", "Q"],
    ),
];

const INFINITE_CIRCLE_CENTER: &str = "f(x) = ln(x)\nA = Point(f)\nB = (0, 0)\nC = (3, 0)\ns = Segment(B, C)\nk = Circle(A, s)\nc = Circle(A, 2)\nd = Circle(A, B)\nK = Center(k)\nM = Center(c)\nN = Center(d)\nr = Radius(k)";

#[test]
fn cartesian_infinite_circle_centres_survive_reopening() {
    let wb = Workbench::from_script(INFINITE_CIRCLE_CENTER).unwrap();
    let (_, reopened) = round_trip("infinite-circle-centres", &wb, None);
    let c = reopened.construction();
    for label in ["K", "M", "N"] {
        assert_eq!(
            c.value(c.id(label).unwrap()),
            geo_kernel::Value::Point {
                x: 0.0,
                y: f64::NEG_INFINITY,
            },
            "{label}",
        );
    }
    assert_eq!(c.value(c.id("r").unwrap()), geo_kernel::Value::Number(3.0));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_cartesian_infinite_circle_centres() {
    let wb = Workbench::from_script(INFINITE_CIRCLE_CENTER).unwrap();
    let dir = Scratch::new("infinite-circle-centres");
    fs::write(dir.0.join("circle.ggb"), wb.export_ggb(None).unwrap()).unwrap();
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let native: Value =
        serde_json::from_slice(&fs::read(dir.0.join("circle.ggb.snapshot")).unwrap()).unwrap();
    let c = wb.construction();
    for label in ["K", "M", "N", "r"] {
        let expected = expected_from_json(&native["objects"][label]).unwrap();
        compare_construction_object(&expected, c, c.id(label).unwrap())
            .unwrap_or_else(|error| panic!("{label}: {error}"));
    }
}

#[test]
fn surviving_point_list_outputs_are_saved_in_their_new_order() {
    let mut wb =
        Workbench::from_script("m = 1\nl = If(m == 1, {{1, 2}}, {{m, 2}, {3, 4}})\nP = Point(l)")
            .unwrap();
    let id = |wb: &Workbench, label| wb.construction().id(label).unwrap();
    assert!(wb.set_number(id(&wb, "m"), 2.0));
    assert!(wb.delete(id(&wb, "P")));
    assert!(wb.set_number(id(&wb, "m"), 3.0));
    let (_, mut reopened) = round_trip("point-list-after-deletion", &wb, None);
    assert!(reopened.set_number(id(&reopened, "m"), 4.0));
    let c = reopened.construction();
    assert!(c.id("P").is_none());
    assert_eq!(c.point(id(&reopened, "A")), Some((4.0, 2.0)));
    assert_eq!(c.point(id(&reopened, "B")), Some((3.0, 4.0)));
}

#[test]
fn curve_intersection_slots_are_retained_when_the_file_is_reopened() {
    for &(name, script, labels) in CURVE_INTERSECTION_HOLES {
        let wb = Workbench::from_script(script).unwrap();
        let (_, again) = round_trip(name, &wb, None);
        let original = wb.construction();
        let restored = again.construction();
        assert_eq!(
            labelled(original).keys().collect::<Vec<_>>(),
            labelled(restored).keys().collect::<Vec<_>>()
        );
        for &label in labels {
            assert_eq!(
                original.value(original.id(label).unwrap()),
                restored.value(restored.id(label).unwrap())
            );
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_curve_intersections_with_unlabelled_slots() {
    let dir = Scratch::new("intersection-slots");
    for &(name, script, _) in CURVE_INTERSECTION_HOLES {
        let wb = Workbench::from_script(script).unwrap();
        fs::write(
            dir.0.join(format!("{name}.ggb")),
            wb.export_ggb(None).unwrap(),
        )
        .unwrap();
    }
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    for &(name, script, labels) in CURVE_INTERSECTION_HOLES {
        let wb = Workbench::from_script(script).unwrap();
        let c = wb.construction();
        let snap: Value =
            serde_json::from_slice(&fs::read(dir.0.join(format!("{name}.ggb.snapshot"))).unwrap())
                .unwrap();
        for &label in labels {
            let expected = expected_from_json(&snap["objects"][label]).unwrap();
            compare_construction_object(&expected, c, c.id(label).unwrap())
                .unwrap_or_else(|e| panic!("{name} {label}: {e}"));
        }
        let hidden = snap["styles"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(label, _)| label.starts_with("ggbExport_"));
        assert_eq!(hidden.count(), 1);
        for (label, style) in snap["styles"].as_object().unwrap() {
            if label.starts_with("ggbExport_") {
                assert_eq!(style["shown"], false);
                assert_eq!(style["auxiliary"], true);
            }
        }
    }
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_session_control_positions_and_values() {
    use geo_app_core::app::App;
    use geo_app_core::tools::Tool;

    let mut app = App::new(Workbench::default(), None);
    app.select_tool(Tool::Slider);
    app.tool.begin_control((124.0, 88.0));
    let slider = app.tool.finish_slider(-5.0, 5.0, 0.25, |_| false);
    app.apply_outcome(slider);
    let a = app.wb.construction().id("a").unwrap();
    app.wb.set_label_offset(a, (17.0, -8.0));
    app.select_tool(Tool::Checkbox);
    app.tool.begin_control((51.0, 73.0));
    let checkbox = app.tool.finish_checkbox("Show", |label| label == "a");
    app.apply_outcome(checkbox);
    let b = app.wb.construction().id("b").unwrap();
    assert!(app.wb.set_boolean(b, false));

    let dir = Scratch::new("session-controls");
    fs::write(dir.0.join("controls.ggb"), app.wb.export_ggb(None).unwrap()).unwrap();
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snap: Value =
        serde_json::from_slice(&fs::read(dir.0.join("controls.ggb.snapshot")).unwrap()).unwrap();
    assert_eq!(
        snap["styles"]["a"]["slider"]["position"],
        json!([124.0, 88.0])
    );
    assert_eq!(snap["styles"]["a"]["slider"]["width"], json!(200.0));
    assert_eq!(snap["styles"]["a"]["label_mode"], json!(1));
    assert_eq!(snap["styles"]["a"]["label_offset"], json!([17, -8]));
    assert_eq!(snap["styles"]["a"]["animation"]["step"], json!(0.25));
    assert_eq!(snap["objects"]["a"]["value"], json!(1.0));
    assert_eq!(snap["styles"]["b"]["label_offset"], json!([51, 73]));
    assert_eq!(snap["styles"]["b"]["caption"], json!("Show"));
    assert_eq!(snap["objects"]["b"]["value"], json!(false));
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reloads_a_slider_with_an_undefined_endpoint() {
    let wb = Workbench::from_script("limit = 2\ns = Slider((?), limit, 0.5)").unwrap();
    let archive = wb.export_ggb(None).unwrap();
    let xml = geo_import::archive::extract_xml(&archive).unwrap();
    assert!(xml.contains(r#"min="NaN" max="limit""#));
    let dir = Scratch::new("undefined-slider");
    fs::write(dir.0.join("slider.ggb"), &archive).unwrap();
    let output = java_snapshots(&dir.0);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let snap: Value =
        serde_json::from_slice(&fs::read(dir.0.join("slider.ggb.snapshot")).unwrap()).unwrap();
    let saved_slider = &snap["styles"]["s"]["slider"];
    assert_eq!(saved_slider["min"], Value::Null);
    assert_eq!(saved_slider["max"], json!(2.0));
    assert_eq!(saved_slider["position"], json!([38.0, 58.0]));
    assert_eq!(snap["styles"]["s"]["label_mode"], json!(1));
    assert_eq!(snap["styles"]["s"]["animation"]["step"], json!(0.5));
    assert_eq!(snap["objects"]["s"]["value"], json!(0.0));

    let mut reloaded = Workbench::default();
    reloaded.load_bytes(&archive, "slider.ggb").unwrap();
    let limit = reloaded.construction().id("limit").unwrap();
    let s = reloaded.construction().id("s").unwrap();
    assert!(reloaded.set_number(limit, 4.0));
    assert_eq!(reloaded.construction().slider_bounds(s), [None, Some(4.0)]);
}

const CAS_EXPORT_CASE: &str = "casview-rows-002";

fn cas_export_case() -> geo_golden::model::Case {
    load_all(&repo_root())
        .unwrap()
        .into_iter()
        .find(|case| case.id == CAS_EXPORT_CASE)
        .unwrap()
}

fn check_cas_export(wb: &Workbench, expected: &[geo_golden::model::CasViewRow]) {
    assert_eq!(wb.cas_rows().len(), expected.len());
    for (actual, expected) in wb.cas_rows().iter().zip(expected) {
        assert_eq!(actual.input, expected.input);
        assert_eq!(actual.output.text, expected.output);
        assert_eq!(actual.output.latex, expected.latex);
    }
}

#[test]
fn reopens_the_reference_cas_table_and_a_new_export() {
    let case = cas_export_case();
    let rows = &case.casview.as_ref().unwrap().last().unwrap().rows;
    let mut wb = Workbench::default();
    wb.load_for_export(
        include_bytes!("../../../golden/ggb/casview/casview-rows-002.xml"),
        CAS_EXPORT_CASE,
    )
    .unwrap();
    check_cas_export(&wb, rows);
    let export = wb.export_ggb(None).unwrap();
    wb.load_for_export(&export, CAS_EXPORT_CASE).unwrap();
    check_cas_export(&wb, rows);
}

fn cas_export_witness() -> Value {
    let case = cas_export_case();
    let actions = case.casview.as_ref().unwrap();
    let expected = &actions.last().unwrap().rows;
    let mut authored = Workbench::from_script(&case.script.join("\n")).unwrap();
    for step in actions {
        assert!(authored.submit_cas(step.row - 1, step.input.as_deref().unwrap()));
    }
    check_cas_export(&authored, expected);
    let mut imported = Workbench::default();
    imported
        .load_for_export(
            include_bytes!("../../../golden/ggb/casview/casview-rows-002.xml"),
            CAS_EXPORT_CASE,
        )
        .unwrap();
    let dir = Scratch::new("cas");
    for (name, wb, visible) in [("authored", authored, true), ("imported", imported, false)] {
        fs::write(
            dir.0.join(format!("{name}.ggb")),
            wb.export_ggb_with_cas_visibility(None, visible).unwrap(),
        )
        .unwrap();
    }
    let output = oracle_command(&[], &dir.0)
        .env("GGB_HARNESS_CAS", "1")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "CAS export oracle failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let read = |name| -> Value {
        let snapshot: Value =
            serde_json::from_slice(&fs::read(dir.0.join(format!("{name}.ggb.snapshot"))).unwrap())
                .unwrap();
        snapshot["casRows"].clone()
    };
    let saved = read("authored");
    assert_eq!(saved, read("imported"));
    let actual = saved
        .as_array()
        .expect("reference did not reload the CAS table");
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual["input"], expected.input);
        assert_eq!(actual["output"], expected.output);
        assert_eq!(actual["latex"], expected.latex);
        if let Some(number) = expected.number {
            assert!(numbers_agree(actual["number"].as_f64().unwrap(), number));
        }
    }
    json!({ "fixture": CAS_EXPORT_CASE, "saved": saved })
}

#[test]
fn input_box_export_keeps_the_link_and_widget_geometry() {
    let source = include_bytes!("../../../golden/ggb/saved/saved-input-box-001.xml");
    let mut wb = Workbench::default();
    wb.load_for_export(source, "input-box-widget").unwrap();
    let (_, again) = round_trip("input-box-widget", &wb, None);
    let xml = exported_xml(&again);
    assert!(xml.contains(r#"<labelOffset x="124" y="88""#));
    assert!(xml.contains(r#"<length val="12""#));
}

#[test]
fn input_box_export_keeps_both_rounding_modes() {
    let source = include_bytes!("../../../golden/ggb/saved/saved-input-rounding-001.xml");
    let mut wb = Workbench::default();
    wb.load_for_export(source, "input-box-rounding").unwrap();
    let (_, again) = round_trip("input-box-rounding", &wb, None);
    let xml = exported_xml(&again);
    assert!(xml.contains(r#"<decimals val="4""#));
    assert!(xml.contains(r#"<significantfigures val="5""#));
    for mut book in [wb, again] {
        let a = book.construction().id("a").unwrap();
        assert!(book.set_number(a, 0.123456));
        let c = book.construction();
        assert_eq!(c.input_box_text(c.id("fixedPlaces").unwrap()), "0.1235");
        assert_eq!(
            c.input_box_edit_text(c.id("fixedPlaces").unwrap()),
            "0.1235"
        );
        assert_eq!(
            c.input_box_text(c.id("significantDigits").unwrap()),
            "0.12346"
        );
    }
}

const SPREADSHEET_EXPORT_CASE: &str = "spreadsheet-files-001";

fn spreadsheet_export_case() -> geo_golden::model::Case {
    load_all(&repo_root())
        .unwrap()
        .into_iter()
        .find(|case| case.id == SPREADSHEET_EXPORT_CASE)
        .unwrap()
}

fn spreadsheet_export_source() -> &'static [u8] {
    include_bytes!("../../../golden/ggb/spreadsheet/spreadsheet-files-001.xml")
}

fn spreadsheet_cells(wb: &Workbench) -> BTreeMap<String, String> {
    let c = wb.construction();
    c.spreadsheet_cells()
        .map(|(address, _)| (address.label(), c.spreadsheet_display(address)))
        .collect()
}

fn authored_spreadsheet(case: &geo_golden::model::Case) -> Workbench {
    let mut authored = Workbench::default();
    for step in case.spreadsheet.as_ref().unwrap() {
        let input = step.input.as_deref().unwrap();
        let line = match &step.cell {
            Some(cell) => geo_kernel::spreadsheet::edit_line(
                geo_kernel::spreadsheet::Address::parse(cell).unwrap(),
                input,
            ),
            None => input.into(),
        };
        authored.run_line(&line).unwrap();
    }
    authored
}

#[test]
fn reopens_reference_spreadsheet_settings_and_authored_cells() {
    use geo_kernel::spreadsheet::Address;
    let case = spreadsheet_export_case();
    let expected = &case.spreadsheet.as_ref().unwrap().last().unwrap().cells;
    let mut imported = Workbench::default();
    imported
        .load_for_export(spreadsheet_export_source(), SPREADSHEET_EXPORT_CASE)
        .unwrap();
    assert_eq!(&spreadsheet_cells(&imported), expected);
    assert!(imported.spreadsheet_view().is_some());
    let bytes = imported.export_ggb(None).unwrap();
    let again = geo_import::import(&bytes).unwrap();
    assert_eq!(again.spreadsheet_view.as_ref(), imported.spreadsheet_view());

    let authored = authored_spreadsheet(&case);
    let address = Address::parse("B1").unwrap();
    let export = authored
        .export_ggb_with_spreadsheet(None, false, true, Some(address), [0, 0], None)
        .unwrap();
    imported
        .load_for_export(&export, SPREADSHEET_EXPORT_CASE)
        .unwrap();
    assert_eq!(&spreadsheet_cells(&imported), expected);
    assert_eq!(
        imported.spreadsheet_view().unwrap().selected(),
        Some(address)
    );
    assert!(imported.spreadsheet_view().unwrap().visible.unwrap());
    let c = imported.construction();
    assert_eq!(
        c.spreadsheet_input(Address::parse("A1").unwrap())
            .as_deref(),
        Some("1.250")
    );
    assert_eq!(c.spreadsheet_input(address).as_deref(), Some("=$A$1 * 2"));
}

fn spreadsheet_export_witness() -> Value {
    let case = spreadsheet_export_case();
    let expected = &case.spreadsheet.as_ref().unwrap().last().unwrap().cells;
    let authored = authored_spreadsheet(&case);
    let mut imported = Workbench::default();
    imported
        .load_for_export(spreadsheet_export_source(), SPREADSHEET_EXPORT_CASE)
        .unwrap();
    let container = std::env::var_os("GEOKERNEL_EXPORT_SPREADSHEET_CONTAINER").is_some();
    let root = repo_root();
    let dir = if container {
        let dir = root
            .join("tools/ggb-harness/build")
            .join(format!("spreadsheet-export-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Scratch(dir)
    } else {
        Scratch::new("spreadsheet")
    };
    for (name, wb) in [("authored", authored), ("imported", imported)] {
        assert_eq!(&spreadsheet_cells(&wb), expected);
        fs::write(
            dir.0.join(format!("{name}.ggb")),
            wb.export_ggb(None).unwrap(),
        )
        .unwrap();
    }
    let output = if container {
        Command::new(root.join("tools/ggb-harness/linux-x86_64.sh"))
            .arg("export-snapshot")
            .arg(dir.0.strip_prefix(&root).unwrap())
            .output()
            .unwrap()
    } else {
        java_snapshots(&dir.0)
    };
    assert!(
        output.status.success(),
        "spreadsheet export oracle failed:
{}
{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let read = |name| -> Value {
        let snapshot: Value =
            serde_json::from_slice(&fs::read(dir.0.join(format!("{name}.ggb.snapshot"))).unwrap())
                .unwrap();
        snapshot["spreadsheetCells"].clone()
    };
    let saved = read("authored");
    assert_eq!(saved, read("imported"));
    assert_eq!(saved, json!(expected));
    json!({ "fixture": SPREADSHEET_EXPORT_CASE, "saved": saved })
}

#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn reloads_spreadsheet_exports_in_geogebra() {
    let witness = spreadsheet_export_witness();
    let path = proof_path();
    let mut proof: BTreeMap<String, BTreeMap<String, Value>> =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    if std::env::var_os("GEOKERNEL_EXPORT_BLESS").is_some() {
        proof
            .entry("Spreadsheet".into())
            .or_default()
            .insert("cells".into(), witness);
        fs::write(path, serde_json::to_string_pretty(&proof).unwrap() + "\n").unwrap();
    } else {
        assert_eq!(proof["Spreadsheet"]["cells"], witness);
    }
}

#[test]
fn saved_widget_and_list_properties_round_trip() {
    let file = br#"<geogebra format="5.0"><construction>
      <element type="numeric" label="a"><value val="2"/></element>
      <command name="InputBox"><input a0="a"/><output a0="box"/></command>
      <element type="textfield" label="box">
        <font serif="true" sizeM="1.75" style="1"/>
        <decimals val="3"/>
        <contentSerif val="true"/>
        <symbolic val="true"/>
        <textAlign val="right"/>
        <tempUserInput eval="a&amp;b" display="a &lt; b"/>
      </element>
      <expression label="u" exp="sqrt(-1)"/>
      <element type="numeric" label="u"><value val="NaN"/></element>
      <command name="InputBox"><input a0="u"/><output a0="pending"/></command>
      <element type="textfield" label="pending">
        <tempUserInput eval="c&amp;d" display="c &lt; d"/>
      </element>
      <expression label="L" exp="{1, 2, 3}"/>
      <element type="list" label="L">
        <comboBox val="true"/>
        <selectedIndex val="2"/>
        <font serif="false" sizeM="1.25" style="2"/>
        <decimals val="4"/>
      </element>
    </construction></geogebra>"#;
    let load = |bytes| {
        let mut wb = Workbench::default();
        wb.load_for_export(bytes, "saved widgets").unwrap();
        wb
    };
    let original = export_widget_xml(&load(file));
    for tag in [
        // in the order of `GeoInputBox.getStyleXML`
        "<font serif=\"true\" sizeM=\"1.75\" style=\"1\"/>\n<decimals val=\"3\"/>\n\
         <symbolic val=\"true\"/>\n<contentSerif val=\"true\"/>",
        r#"<textAlign val="right"/>"#,
        r#"<tempUserInput eval="c&amp;d" display="c &lt; d"/>"#,
        r#"<comboBox val="true"/>"#,
        r#"<selectedIndex val="2"/>"#,
        r#"<font serif="false" sizeM="1.25" style="2"/>"#,
        r#"<decimals val="4"/>"#,
    ] {
        assert!(original.contains(tag), "{tag}: {original}");
    }
    // The field linked to a defined number loses its pending input.
    assert!(!original.contains("a&amp;b"), "{original}");
    assert_eq!(export_widget_xml(&load(original.as_bytes())), original);
}

fn export_widget_xml(wb: &Workbench) -> String {
    let bytes = wb.export_ggb(wb.file_view()).unwrap();
    geo_import::archive::extract_xml(&bytes)
        .unwrap()
        .into_owned()
}

#[test]
fn the_coordinate_style_of_dependent_points_survives_a_round_trip() {
    use geo_app_core::properties::Field;
    use geo_kernel::algo::point::CoordMode;
    let mut wb = Workbench::from_script(
        "A = (1,2)\nB = (3,4)\nM = Midpoint(A,B)\nk = Circle(A,B)\nP = Point(k)\nv = Vector(A,B)",
    )
    .unwrap();
    for (label, value) in [("A", "2"), ("M", "2"), ("P", "1"), ("v", "1")] {
        wb.edit_property(&[label.to_owned()], Field::CoordStyle, value, None)
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
    }
    let (_, reloaded) = round_trip("styles of dependent points", &wb, None);
    for wb in [&wb, &reloaded] {
        let c = wb.construction();
        for (label, mode) in [
            ("A", Some(CoordMode::Complex)),
            ("B", None),
            ("M", Some(CoordMode::Complex)),
            ("P", Some(CoordMode::Polar)),
            ("v", Some(CoordMode::Polar)),
        ] {
            assert_eq!(c.coordinate_mode(c.id(label).unwrap()), mode, "{label}");
        }
        let text = geo_app_core::describe::object_text(c, c.id("M").unwrap());
        assert_eq!(text, "2 + 3\u{3af}");
    }
}

#[test]
fn track_colours_line_types_and_vector_heads_survive_a_round_trip() {
    use geo_app_core::properties::Field;
    let wb = {
        let mut wb = Workbench::from_script(
            "A = (1,2)\nB = (3,4)\na = Slider(0,5,1)\nk = Circle(A,B)\nv = Vector(A,B)",
        )
        .unwrap();
        for (label, field, value) in [
            ("a", Field::SliderTrackColor, "#0A0B0C"),
            ("k", Field::LineType, "2"),
            ("v", Field::VectorArrow, "1"),
        ] {
            wb.edit_property(&[label.to_owned()], field, value, None)
                .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        }
        wb
    };
    let (bytes, reloaded) = round_trip("painted styles", &wb, None);
    let xml = geo_import::archive::extract_xml(&bytes).unwrap();
    assert!(xml.contains(r#"<bgColor r="10" g="11" b="12" alpha="255"/>"#));
    assert!(xml.contains(r#"<headStyle val="1"/>"#));
    for (label, field) in [
        ("a", Field::SliderTrackColor),
        ("k", Field::LineType),
        ("v", Field::VectorArrow),
    ] {
        let value = |wb: &Workbench| wb.property_value(wb.construction().id(label).unwrap(), field);
        assert_eq!(value(&wb), value(&reloaded), "{label}");
    }
}

#[test]
fn saved_geometry_and_display_flags_round_trip() {
    let file = br#"<geogebra format="5.0"><construction>
      <element type="point" label="P"><coords x="2" y="3" z="1"/><coordStyle style="polar"/><incrementY val="0.250"/></element>
      <element type="vector" label="v"><coords x="1" y="0" z="0"/><startPoint exp="P"/><coordStyle style="polar"/></element>
      <element type="numeric" label="n"><value val="2"/><slopeTriangleSize val="3"/><symbolic val="false"/></element>
      <expression label="f" exp="x^2"/>
      <element type="function" label="f"><tableview column="2" points="false"/><simplifyCoefficients val="false"/></element>
      <element type="button" label="b"><dimensions width="135.0" height="42"/><absoluteScreenLocation x="18" y="29"/></element>
      <expression label="t" exp="&quot;Formula&quot;"/>
      <element type="text" label="t"><isLaTeX val="true"/><symbolic val="true"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_for_export(file, "presentation flags").unwrap();
    let xml = export_widget_xml(&wb);
    // the saved coordinate style is read into the construction: both
    // objects print in it, and the file keeps it
    {
        let c = wb.construction();
        use geo_kernel::algo::point::CoordMode;
        assert_eq!(
            c.coordinate_mode(c.id("P").unwrap()),
            Some(CoordMode::Polar)
        );
        assert_eq!(
            c.coordinate_mode(c.id("v").unwrap()),
            Some(CoordMode::Polar)
        );
    }
    assert_eq!(
        xml.matches("<coordStyle style=\"polar\"/>").count(),
        2,
        "{xml}"
    );
    for tag in [
        r#"<coordStyle style="polar"/>"#,
        r#"<incrementY val="0.250"/>"#,
        r#"<startPoint exp="P"/>"#,
        r#"<slopeTriangleSize val="3"/>"#,
        r#"<tableview column="2" points="false"/>"#,
        r#"<simplifyCoefficients val="false"/>"#,
        r#"<dimensions width="135.0" height="42"/>"#,
        r#"<absoluteScreenLocation x="18" y="29"/>"#,
        r#"<isLaTeX val="true"/>"#,
        r#"<symbolic val="true"/>"#,
    ] {
        assert!(xml.contains(tag), "{tag}: {xml}");
    }
    // XMLBuilder.appendSymbolicMode writes a number's flag only when it is on
    assert!(!xml.contains(r#"<symbolic val="false"/>"#), "{xml}");
}

#[test]
fn saved_properties_obey_document_and_archive_limits() {
    let wrap = |tag: &str| {
        format!(
            "<geogebra><construction><element type=\"point\" label=\"P\"><coords x=\"0\" y=\"0\" z=\"1\"/>{tag}</element></construction></geogebra>"
        )
    };
    let oversized = wrap(&format!(
        "<coordStyle style=\"{}\"/>",
        "x".repeat(geo_import::xml::MAX_ATTRIBUTE_BYTES + 1)
    ));
    let many = wrap(&r#"<coordStyle style="polar"/>"#.repeat(geo_import::xml::MAX_ITEMS));
    for archived in [false, true] {
        let bytes = |xml: &str| {
            if archived {
                archive(xml.as_bytes(), None)
            } else {
                xml.as_bytes().to_vec()
            }
        };
        assert!(matches!(
            geo_import::import(&bytes(&oversized)),
            Err(geo_import::ImportError::AttributeTooLong)
        ));
        assert!(matches!(
            geo_import::import(&bytes(&many)),
            Err(geo_import::ImportError::TooManyItems)
        ));
    }
}

#[test]
fn saved_properties_do_not_reintroduce_unchecked_expressions_or_nested_tags() {
    let file = br#"<geogebra format="5.0"><construction>
      <element type="point" label="P">
        <coords x="1" y="0" z="1"/>
        <incrementY val="Execute({&quot;n = 7&quot;})"/>
        <unknown><coords x="20" y="30" z="1"/><coordStyle style="polar"/></unknown>
      </element>
      <element type="vector" label="v"><coords x="1" y="0" z="0"/><startPoint exp="Execute({})"/></element>
    </construction></geogebra>"#;
    let mut wb = Workbench::default();
    wb.load_for_export(file, "nested properties").unwrap();
    let xml = export_widget_xml(&wb);
    assert!(!xml.contains("Execute"), "{xml}");
    // the nested tag is not reintroduced; the vector writes the Cartesian
    // style of the construction, as the reference writer does
    assert!(!xml.contains("<coordStyle style=\"polar\"/>"), "{xml}");
    assert_eq!(
        xml.matches("<coordStyle style=\"cartesian\"/>").count(),
        1,
        "{xml}"
    );
    let c = wb.construction();
    assert_eq!(
        c.value(c.id("P").unwrap()),
        geo_kernel::Value::Point { x: 1.0, y: 0.0 }
    );
    assert_eq!(c.coordinate_mode(c.id("P").unwrap()), None);
}

/// An object without a `<layer>` tag goes on the highest layer used before
/// it, in the reference reader and in the import; the export writes it.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn untagged_layers_follow_the_reference_reader() {
    let point = |label: &str, x: u8| {
        format!(r#"<element type="point" label="{label}"><coords x="{x}" y="0" z="1"/></element>"#)
    };
    let input = format!(
        r#"<geogebra format="5.0"><construction>{}{}<command name="Segment"><input a0="A" a1="B"/><output a0="s"/></command><element type="segment" label="s"><layer val="3"/></element>{}<command name="Segment"><input a0="A" a1="C"/><output a0="t"/></command><element type="segment" label="t"><layer val="1"/></element>{}<command name="Segment"><input a0="A" a1="D"/><output a0="u"/></command><element type="segment" label="u"><layer val="9"/></element>{}</construction></geogebra>"#,
        point("A", 0),
        point("B", 1),
        point("C", 2),
        point("D", 3),
        point("E", 4),
    );
    let wb = review_workbench(input.as_bytes());
    let output = wb.export_ggb(None).unwrap();
    let (source, exported) = review_oracle_with(input.as_bytes(), &output, &[]);
    let c = wb.construction();
    for label in ["A", "B", "s", "C", "t", "D", "u", "E"] {
        let layer = &source["styles"][label]["layer"];
        assert_eq!(layer, &exported["styles"][label]["layer"], "{label}");
        let kernel = c.drawing_style(c.id(label).unwrap()).layer;
        assert_eq!(layer, &json!(kernel), "{label}");
    }
    assert_eq!(source["styles"]["D"]["layer"], json!(3));
    assert_eq!(source["styles"]["E"]["layer"], json!(8));
}

#[test]
fn svg_widget_icons_keep_their_source_after_button_tint_and_archive_reload() {
    use std::io::{Cursor, Write};
    let xml = br#"<geogebra format="5.0"><construction>
        <element type="numeric" label="n"><value val="3"/></element>
        <element type="textfield" label="field"><linkedGeo exp="n"/><file name="icon.svg"/></element>
        <element type="button" label="btn"><file name="icon.svg"/></element>
    </construction></geogebra>"#;
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="2" height="2"/></svg>"#;
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("geogebra.xml", options).unwrap();
    zip.write_all(xml).unwrap();
    zip.start_file("icon.svg", options).unwrap();
    zip.write_all(svg).unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    for _ in 0..2 {
        let w = review_workbench(&bytes);
        for label in ["field", "btn"] {
            let (_, asset) = w.saved_style(label).unwrap().widget_icon.as_ref().unwrap();
            assert!(asset.is_svg());
            if label == "btn" {
                assert_eq!(
                    &asset.button_svg_pixels([0, 255, 0]).unwrap()[..4],
                    &[0, 255, 0, 255]
                );
            }
            assert_eq!(asset.bytes(), svg);
            assert_eq!(&asset.rgba()[..4], &[0, 0, 0, 255]);
        }
        bytes = w.export_ggb(None).unwrap();
        assert_eq!(archive_entry(&bytes, "images/image1.svg"), svg);
    }
}
