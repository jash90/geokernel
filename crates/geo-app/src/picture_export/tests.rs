//! The files `ExportImage` writes are read back.

use crate::draw::charts::pixel_tests::{self, differences, RECORDED, SIZE};
use crate::headless::{Headless, Profile};
use geo_app_core::app::App;
use geo_app_core::geom::{Point, Rect};
use geo_app_core::workbench::Workbench;
use geo_kernel::kernel::image::RasterAsset;
use std::path::PathBuf;

const DT: f64 = 1.0 / 30.0;

struct Png {
    width: u32,
    height: u32,
    per_metre: Option<u32>,
    pixels: Vec<u8>,
}

fn read(path: &PathBuf) -> Png {
    decode(&std::fs::read(path).unwrap())
}

fn decode(bytes: &[u8]) -> Png {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(info.color_type, png::ColorType::Rgba);
    let per_metre = reader.info().pixel_dims.map(|dims| dims.xppu);
    Png {
        width: info.width,
        height: info.height,
        per_metre,
        pixels,
    }
}

/// Runs `line` as a script and draws the next frame.
fn export(line: &str, name: &str) -> (Png, (f32, f32, f64)) {
    let path = std::env::temp_dir().join(format!(
        "geokernel-picture-{}-{name}.png",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let wb = Workbench::from_script("A = (1, 1)\nc = Circle(A, 2)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.app.wb.set_scripts_allowed(true);
    h.frame(DT, vec![]);
    let (rect, transform) = h.app.view.unwrap();
    let line = line.replace("FILE", &path.display().to_string());
    h.app.wb.run_command(&line).unwrap();
    h.frame(DT, vec![]);
    assert_eq!(h.app.load_error, None);
    let png = read(&path);
    std::fs::remove_file(&path).unwrap();
    (png, (rect.width(), rect.height(), transform.xscale()))
}

#[test]
fn the_size_follows_width_height_and_scale() {
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"width\", 300)",
        "width",
    );
    assert_eq!(png.width, 300);
    assert_eq!(
        png.height,
        (f64::from(h) * 300.0 / f64::from(w)).floor() as u32
    );
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"height\", 200)",
        "height",
    );
    assert_eq!(png.height, 200);
    assert_eq!(
        png.width,
        (f64::from(w) * 200.0 / f64::from(h)).floor() as u32
    );
    let (png, (w, h, _)) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 0.5)",
        "scale",
    );
    assert_eq!(
        (png.width, png.height),
        ((w * 0.5).floor() as u32, (h * 0.5).floor() as u32)
    );
    // `writePNGtoFile` writes 72 dpi when none is given
    assert_eq!(png.per_metre, Some(2835));
}

#[test]
fn one_centimetre_a_unit_at_a_resolution() {
    // the default: 1 cm a unit at 300 dpi
    let (png, (w, _, xscale)) = export("ExportImage(\"filename\", \"FILE\")", "default");
    let pixels = (300.0 / 2.54 * f64::from(w) / xscale + 0.5).floor();
    let scale = pixels / f64::from(w);
    assert_eq!(png.width, (f64::from(w) * scale).floor() as u32);
    assert_eq!(png.per_metre, Some((300.0f64 / 0.0254).round() as u32));
    let (png, (w, _, xscale)) = export(
        "ExportImage(\"filename\", \"FILE\", \"dpi\", 72, \"scalecm\", 2)",
        "scalecm",
    );
    let pixels = (72.0 / 2.54 * f64::from(w) / xscale * 2.0 + 0.5).floor();
    assert_eq!(
        png.width,
        (f64::from(w) * pixels / f64::from(w)).floor() as u32
    );
    assert_eq!(png.per_metre, Some(2835));
}

#[test]
fn a_transparent_picture_lets_the_background_through() {
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1)",
        "opaque",
    );
    assert!(png.pixels.chunks(4).all(|p| p[3] == 255));
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1, \"transparent\", true)",
        "transparent",
    );
    // near the corner nothing is drawn, and the circle is
    let at = ((5 * png.width + 5) * 4 + 3) as usize;
    assert_eq!(png.pixels[at], 0);
    assert!(png.pixels.chunks(4).any(|p| p[3] == 255));
    let (png, _) = export(
        "ExportImage(\"filename\", \"FILE\", \"scale\", 1, \"greyscale\", true)",
        "grey",
    );
    assert!(png.pixels.chunks(4).all(|p| p[0] == p[1] && p[1] == p[2]));
}

/// Runs `lines` as script lines, each followed by a frame.
fn window(lines: &[&str]) -> Headless {
    let wb = Workbench::from_script("A = (1, 1)\nc = Circle(A, 2)").unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 600.0), 1.0);
    h.app.wb.set_scripts_allowed(true);
    h.frame(DT, vec![]);
    for line in lines {
        h.app.wb.run_command(line).unwrap();
        h.frame(DT, vec![]);
        assert_eq!(h.app.load_error, None, "{line}");
    }
    h
}

fn temporary(name: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("geokernel-picture-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn an_existing_file_is_refused_and_kept() {
    for format in ["png", "svg", "pdf"] {
        let path = temporary(&format!("existing.{format}"));
        std::fs::write(&path, b"kept").unwrap();
        let mut h = window(&[]);
        h.app
            .wb
            .run_command(&format!(
                "ExportImage(\"type\", \"{format}\", \"filename\", \"{}\")",
                path.display()
            ))
            .unwrap();
        h.frame(DT, vec![]);
        assert!(
            h.app.load_error.is_some(),
            "the {format} export reported nothing"
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"kept");
        assert!(!path.with_extension(format!("{format}.part")).exists());
        std::fs::remove_file(&path).unwrap();
    }
}

#[test]
fn a_picture_export_keeps_another_writers_part_file() {
    let path = temporary("busy.png");
    let part = path.with_extension("png.part");
    std::fs::write(&part, b"busy").unwrap();
    assert!(super::write_picture(path.to_str().unwrap(), b"new").is_err());
    assert_eq!(std::fs::read(&part).unwrap(), b"busy");
    assert!(!path.exists());
    std::fs::remove_file(&part).unwrap();
}

#[test]
fn an_svg_file_repeats_a_hatch_inside_the_drawn_region() {
    let path = temporary("hatched.svg");
    let line = format!(
        "ExportImage(\"type\", \"svg\", \"filename\", \"{}\")",
        path.display()
    );
    let mut h = window(&["p = Polygon((-3, -2), (3, -2), (1, 3))"]);
    h.app
        .wb
        .edit_property(
            &["p".into()],
            geo_app_core::properties::Field::FillType,
            "1",
            None,
        )
        .unwrap();
    h.app.wb.run_command(&line).unwrap();
    h.frame(DT, vec![]);
    let svg = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(svg.contains(r#"patternUnits="userSpaceOnUse""#));
    assert!(svg.contains(r##"fill="url(#tile"##));
}

/// The SVG file of the document `bytes`.
fn svg_file(bytes: &[u8], name: &str) -> String {
    let mut wb = Workbench::default();
    wb.load_bytes(bytes, name).unwrap();
    let mut h = Headless::new(wb, None, Profile::Desktop, (900.0, 700.0), 1.0);
    h.app.wb.set_scripts_allowed(true);
    h.frame(DT, vec![]);
    let path = temporary(&format!("{name}.svg"));
    let line = format!(
        "ExportImage(\"type\", \"svg\", \"filename\", \"{}\")",
        path.display()
    );
    h.app.wb.run_command(&line).unwrap();
    h.frame(DT, vec![]);
    let svg = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    svg
}

/// The first of the least transparent pixels of every repeated picture in the
/// SVG file of the document `bytes`.
fn pattern_colours(bytes: &[u8], name: &str) -> Vec<[u8; 4]> {
    svg_file(bytes, name)
        .split("<pattern")
        .skip(1)
        .map(|pattern| {
            let (_, data) = pattern.split_once("base64,").unwrap();
            let data = data.split('"').next().unwrap();
            let png = decode(&geo_app_core::files::html::decode(data).unwrap());
            let pixels = png.pixels.as_chunks::<4>().0;
            *pixels.iter().rev().max_by_key(|px| px[3]).unwrap()
        })
        .collect()
}

#[test]
fn bars_that_share_a_pattern_keep_their_opacity_and_colour_in_an_svg_file() {
    // two bars with a picture, opaque and at 0.4
    let file = include_bytes!("../../../../golden/ggb/saved/saved-chart-pixels-008.ggb");
    let colours = pattern_colours(file, "pictures");
    assert_eq!(colours, [[255, 0, 0, 255], [255, 0, 0, 102]]);
    // two bars with a chessboard, in the colour of the chart and in green
    let file = r#"<geogebra format="5.0"><construction>
<command name="BarChart"><input a0="0" a1="2" a2="{2, 2}"/><output a0="bars"/></command>
<element type="numeric" label="bars"><value val="4"/><show object="true" label="false"/>
<objColor r="153" g="51" b="0" alpha="0.1"/><tags>
<tag key="barFillType" barNumber="1" value="3"/>
<tag key="barFillType" barNumber="2" value="3"/>
<tag key="barColor" barNumber="2" value="rgba(0,160,0,1)"/>
</tags></element></construction></geogebra>"#;
    let colours = pattern_colours(file.as_bytes(), "hatches");
    assert_eq!(colours, [[153, 51, 0, 255], [0, 160, 0, 255]]);
}

#[test]
fn the_dots_of_a_step_graph_cover_all_its_lines_in_an_svg_file() {
    // the first line in the colour of the dots, the second one in blue
    let file = include_str!("../../../../golden/ggb/saved/saved-chart-pixels-009.xml");
    // without the letters of the label
    let file = file.replace("label=\"true\"", "label=\"false\"");
    let svg = svg_file(file.as_bytes(), "steps");
    let paths: Vec<&str> = svg.split("<path ").collect();
    let line = |path: &&str| path.contains("fill=\"#0000ff\"");
    let after = &paths[paths.iter().rposition(line).unwrap()..];
    let dots = after
        .iter()
        .filter(|path| path.contains("fill=\"#993300\""));
    // both, each a loop of its own
    let loops: usize = dots.map(|path| path.matches('M').count()).sum();
    assert_eq!(loops, 2, "{svg}");
}

/// The view of `wb` as the pixels of charts are recorded, and a request for a
/// picture of it.
fn chart_view(wb: Workbench) -> (App, super::PictureRequest) {
    let mut app = pixel_tests::app(wb);
    let side = SIZE as f32;
    let canvas = Rect::from_min_max(Point::new(0.0, 0.0), Point::new(side, side));
    let transform = app.camera.unwrap().transform(SIZE as f64, SIZE as f64);
    app.view = Some((canvas, transform));
    let request = super::view_for_clipboard(&app).unwrap();
    (app, request)
}

/// The points that a picture or a hatch fills, which the reader of an SVG file
/// leaves out, and a line that only a window moves to whole pixels.
const NOT_IN_A_FILE: [&str; 10] = [
    "half",
    "mark",
    "paper",
    ", background",
    "beside the later bar",
    "slice 2",
    "their outline",
    "these bars",
    "default outline",
    ", picture",
];

#[test]
fn charts_have_the_recorded_colours_in_an_svg_file() {
    let mut found = Vec::new();
    for case in RECORDED.split("\nfile ").skip(1) {
        // a checkout on Windows ends the lines with "\r\n", and `lines` keeps
        // the "\r" of a last line
        let mut lines = case.lines().map(str::trim_end);
        let name = lines.next().unwrap();
        let recorded: Vec<&str> = lines
            .filter(|line| !NOT_IN_A_FILE.iter().any(|end| line.ends_with(end)))
            .collect();
        let (mut app, request) = chart_view(pixel_tests::open(name));
        let svg = super::svg(&mut app, &request).unwrap();
        let drawn = RasterAsset::decode(svg.into_bytes()).unwrap();
        assert_eq!(drawn.size(), [SIZE as u32; 2]);
        let on_white = |&[r, g, b, a]: &[u8; 4]| {
            [r, g, b].map(|c| 255 - ((255 - u32::from(c)) * u32::from(a) / 255) as u8)
        };
        let pixels: Vec<_> = drawn.rgba().as_chunks().0.iter().map(on_white).collect();
        let different = differences(&pixels, &recorded);
        found.extend(different.into_iter().map(|line| format!("{name} {line}")));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn an_svg_file_draws_the_objects_of_the_view() {
    let path = temporary("view.svg");
    let line = format!(
        "ExportImage(\"type\", \"svg\", \"filename\", \"{}\")",
        path.display()
    );
    let h = window(&[&line]);
    let svg = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let (rect, _) = h.app.view.unwrap();
    // the view at its own size, whatever the scale
    let size = format!(
        "width=\"{}\" height=\"{}\"",
        rect.width() as u32,
        rect.height() as u32
    );
    assert!(svg.starts_with("<svg") && svg.contains(&size), "{svg}");
    // what the view paints, as paths: the grid, the axes, their numbers and
    // the labels as the outlines of their glyphs (text as shapes)
    assert!(svg.matches("<path").count() > 20, "{svg}");
    assert!(!svg.contains("<text"), "{svg}");
    // transparent, as `GgbAPID.exportSVG` asks for it: no background
    let (width, height) = (rect.width() as u32, rect.height() as u32);
    let background = format!("M0 0L{width} 0L{width} {height}L0 {height}Z");
    assert!(!svg.contains(&background), "{svg}");
    // the circle of radius 2 about (1, 1), stroked, and the point A, a disc
    let arcs = |l: &&str| l.matches('C').count() == 4;
    assert!(
        svg.lines()
            .filter(arcs)
            .any(|l| l.contains("fill=\"none\"") && l.contains("stroke=")),
        "{svg}"
    );
    assert!(
        svg.lines()
            .filter(arcs)
            .any(|l| !l.contains("fill=\"none\"")),
        "{svg}"
    );
}

#[test]
fn a_pdf_file_is_a_page_of_vector_paths_at_the_printing_scale() {
    let path = temporary("view.pdf");
    // the scale of the command does not reach the page
    let line = format!(
        "ExportImage(\"type\", \"pdf\", \"filename\", \"{}\", \"scale\", 0.5)",
        path.display()
    );
    let h = window(&[&line]);
    let pdf = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let (rect, t) = h.app.view.unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&pdf);
    // a unit is a power of ten of centimetres (`calcPrintingScale`)
    let unit_per_cm = 72.0 / 2.54 / t.xscale();
    let printing = 10f64.powf(-(unit_per_cm.log10() + 0.5).floor());
    let scale = printing / (t.xscale() * 2.54 / 72.0);
    let media = format!(
        "/MediaBox [0 0 {} {}]",
        (f64::from(rect.width()) * scale).trunc(),
        (f64::from(rect.height()) * scale).trunc()
    );
    assert!(text.contains(&media), "{media}");
    // paths and no picture: the grid, the axes, the circle and the numbers
    assert!(!text.contains("/Subtype /Image"));
    assert!(text.matches(" l ").count() > 20);
    assert!(text.contains(" c "));
    // the cross-reference table points at the objects
    let marker = b"startxref\n";
    let at = pdf
        .windows(marker.len())
        .rposition(|w| w == marker)
        .unwrap()
        + marker.len();
    let line = pdf[at..].split(|&b| b == b'\n').next().unwrap();
    let offset: usize = std::str::from_utf8(line).unwrap().parse().unwrap();
    assert!(pdf[offset..].starts_with(b"xref\n0 5\n"));
}

/// The objects of a PDF file, each at its place in the cross-reference table.
fn pdf_objects(pdf: &[u8]) -> Vec<String> {
    let text = |from: usize| String::from_utf8_lossy(&pdf[from..]);
    let marker = b"startxref\n";
    let at = pdf.windows(marker.len()).rposition(|w| w == marker);
    let at = text(at.unwrap() + marker.len());
    let table = text(at.lines().next().unwrap().parse().unwrap());
    assert!(table.starts_with("xref\n0 "), "{table}");
    let used = table
        .lines()
        .filter_map(|line| line.strip_suffix(" 00000 n "));
    used.enumerate()
        .map(|(i, offset)| {
            let object = text(offset.parse().unwrap());
            let body = object.strip_prefix(&format!("{} 0 obj\n", i + 1));
            let body = body.unwrap_or_else(|| panic!("object {}", i + 1));
            body.split("\nendobj").next().unwrap().to_owned()
        })
        .collect()
}

/// The opacity of every hatch that a PDF file of the view shows, in the order
/// in which it paints them.
fn hatch_opacities(wb: Workbench) -> Vec<f64> {
    let (mut app, request) = chart_view(wb);
    let (_, content) = super::of_view(&mut app, &request, super::page).unwrap();
    let opacity = |&(_, image): &([f32; 6], usize)| {
        let pixels = content.images[image].pixels.iter();
        f64::from(pixels.map(|pixel| pixel.a()).max().unwrap()) / 255.0
    };
    content.patterns.iter().map(opacity).collect()
}

#[test]
fn a_pdf_file_has_the_hatches_and_pictures_that_the_reference_shows() {
    // what GeoGebra writes for the same views: the opacity (`ca`) of every
    // fill with a texture, without those at 0, as all pictures are
    let written: [(&str, &[f64]); 10] = [
        ("saved-chart-pixels-001.ggb", &[]),
        // the hatched bar comes after a bar with a picture
        ("saved-chart-pixels-004.ggb", &[]),
        // two bars and a histogram
        ("saved-chart-pixels-005.ggb", &[1.0, 1.0, 0.498]),
        ("saved-chart-pixels-007.ggb", &[1.0, 1.0]),
        // The second hatched bar comes after a plain one. The pie has a line
        // of no width: the reference draws hairlines in its slices at 1, the
        // port no marks.
        ("saved-chart-parts-005.xml", &[1.0, 0.098, 0.0, 0.0]),
        ("saved-canvas-sector-001.xml", &[]),
        ("saved-painting-002.xml", &[0.498]),
        ("saved-painting-004.xml", &[0.498, 0.4]),
        // dynamic colours in the HSV space, which have no opacity
        ("saved-styles-002.xml", &[1.0, 1.0, 1.0]),
        ("saved-styles-005.xml", &[0.588, 0.588, 0.588]),
    ];
    let mut different = Vec::new();
    for (name, expected) in written {
        let found = hatch_opacities(pixel_tests::open(name));
        let pairs = || found.iter().zip(expected);
        if found.len() != expected.len() || pairs().any(|(a, b)| (a - b).abs() > 0.001) {
            different.push(format!("{name}: {found:.3?}, not {expected:?}"));
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

/// A hatched histogram with a dynamic colour.
fn hatched_histogram(space: &str, alpha: &str) -> Workbench {
    let xml = format!(
        r#"<geogebra format="5.0"><construction>
        <command name="Histogram"><input a0="{{1, 2, 3}}" a1="{{3, 2}}"/><output a0="h"/></command>
        <element type="numeric" label="h"><value val="5"/>
          <lineStyle thickness="5" type="0" typeHidden="1"/><show object="true" label="false"/>
          <objColor r="0" g="0" b="0" alpha="{alpha}" dynamicr="0.3" dynamicg="1" dynamicb="1"
            colorSpace="{space}" fillType="1" hatchAngle="45" hatchDistance="10"/>
        </element></construction></geogebra>"#
    );
    let mut wb = Workbench::default();
    wb.load_bytes(xml.as_bytes(), "histogram.xml").unwrap();
    wb
}

#[test]
fn a_histogram_with_a_dynamic_hsv_colour_has_an_opaque_hatch_in_a_pdf_file() {
    let opacity = |space| hatch_opacities(hatched_histogram(space, "0.5"));
    assert_eq!(opacity("0"), [127.0 / 255.0]);
    assert_eq!(opacity("1"), [1.0]);
}

/// The reference cuts the opacity to whole steps before it paints the paper.
#[test]
fn a_hatch_below_one_step_of_opacity_has_black_paper_in_a_pdf_file() {
    let black = |alpha| {
        let (mut app, request) = chart_view(hatched_histogram("1", alpha));
        let (_, content) = super::of_view(&mut app, &request, super::page).unwrap();
        assert_eq!(content.patterns.len(), 1);
        content.operators.matches(" 0 0 0 rg ").count()
    };
    assert_eq!(black("0.001"), black("0.5") + 1);
}

#[test]
fn hatched_slices_have_the_line_opacity_of_their_pie_in_a_pdf_file() {
    use geo_app_core::properties::Field;
    let mut wb = Workbench::from_script("p = PieChart({1, 1})").unwrap();
    let edits = [
        (Field::FillType, "1"),
        (Field::FillOpacity, "80"),
        (Field::Thickness, "5"),
        (Field::LineOpacity, "40"),
    ];
    for (field, value) in edits {
        wb.edit_property(&["p".into()], field, value, None).unwrap();
    }
    assert_eq!(hatch_opacities(wb), [0.4, 0.4]);
}

#[test]
fn a_hatch_that_nothing_is_under_has_black_paper_in_a_pdf_file() {
    let black = |opacity| {
        let mut wb = pixel_tests::open("saved-styles-002.xml");
        let field = geo_app_core::properties::Field::FillOpacity;
        wb.edit_property(&["k".into()], field, opacity, None)
            .unwrap();
        let (mut app, request) = chart_view(wb);
        let (_, content) = super::of_view(&mut app, &request, super::page).unwrap();
        assert_eq!(content.patterns.len(), 3);
        content.operators.matches(" 0 0 0 rg ").count()
    };
    // its trace, which the reference copies from the window, has none
    assert_eq!(black("0"), black("71") + 1);
}

#[test]
fn a_pdf_file_repeats_the_hatches_of_a_view() {
    let hatched = "p = Polygon((-3, -2), (3, -2), (1, 3))\nbars = BarChart({4}, {2})";
    let mut hatched = Workbench::from_script(hatched).unwrap();
    let both = ["p".into(), "bars".into()];
    let field = geo_app_core::properties::Field::FillType;
    hatched.edit_property(&both, field, "1", None).unwrap();
    let (mut app, request) = chart_view(hatched);
    let pdf = super::pdf(&mut app, &request).unwrap();
    let (_, content) = super::of_view(&mut app, &request, super::page).unwrap();
    let objects = pdf_objects(&pdf);
    let page = &objects[2];
    // the object that `text` names after `name`
    let object = |text: &str, name: &str| {
        let (_, number) = text.split_once(name).unwrap();
        let number: usize = number.split(' ').next().unwrap().parse().unwrap();
        objects[number - 1].clone()
    };
    let painted: Vec<_> = objects[3].match_indices("/Pattern cs /P").collect();
    assert_eq!(painted.len(), 2, "{page}");
    for (i, ([a, b, c, d, e, f], _)) in content.patterns.iter().enumerate() {
        assert!(objects[3].contains(&format!("/Pattern cs /P{i} scn ")));
        let pattern = object(page, &format!("/P{i} "));
        assert!(pattern.contains("/PatternType 1"), "{pattern}");
        let matrix = format!("/Matrix [{a} {b} {c} {d} {e} {f}]");
        assert!(pattern.contains(&matrix), "{pattern}: {matrix}");
        // the marks, and a mask that leaves the rest of the tile open
        let marks = object(&pattern, "/Im ");
        assert!(marks.contains("/Subtype /Image"), "{marks}");
        let mask = object(&marks, "/SMask ");
        assert!(mask.contains("/ColorSpace /DeviceGray"), "{mask}");
    }
}

#[test]
fn a_label_makes_an_image_of_the_view() {
    let mut h = window(&[
        "img = ExportImage(\"scale\", 0.5)",
        "B = (2, 3)",
        "pic = ExportImage(\"type\", \"svg\", \"corner\", B)",
    ]);
    let c = h.app.wb.construction();
    let img = c.id("img").expect("the image object");
    assert_eq!(c.kind(img), geo_kernel::Kind::Image);
    let (rect, _) = h.app.view.unwrap();
    let [width, height] = c.image(img).unwrap().asset.size();
    assert_eq!(
        (width as f32, height as f32),
        ((rect.width() * 0.5).floor(), (rect.height() * 0.5).floor())
    );
    // the image of an SVG picture is the view at its size, at the corner
    let pic = c.image(c.id("pic").unwrap()).unwrap();
    assert_eq!(
        pic.asset.size(),
        [rect.width() as u32, rect.height() as u32]
    );
    // a second picture of that label replaces the image; a label of another
    // object gives the image one of its own
    h.app
        .wb
        .run_command("img = ExportImage(\"scale\", 0.25)")
        .unwrap();
    h.app
        .wb
        .run_command("A = ExportImage(\"scale\", 0.25)")
        .unwrap();
    h.frame(DT, vec![]);
    assert_eq!(h.app.load_error, None);
    let c = h.app.wb.construction();
    assert_eq!(c.images().len(), 3);
    assert_eq!(c.kind(c.id("A").unwrap()), geo_kernel::Kind::Point);
    let [width, _] = c.image(c.id("img").unwrap()).unwrap().asset.size();
    assert_eq!(width as f32, (rect.width() * 0.25).floor());
    // one undo step takes the last image away
    assert!(h.app.wb.undo());
    assert_eq!(h.app.wb.construction().images().len(), 2);
}
