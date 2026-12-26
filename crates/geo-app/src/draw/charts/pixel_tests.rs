//! The colours of charts at the pixels `ChartPixels` recorded of the
//! reference view (`tools/ggb-harness/harness.sh chart-pixels`).

use crate::gif_export::{area, ViewRenderer};
use crate::workbench::Workbench;
use geo_app_core::app::App;
use geo_app_core::options::Opt;
use geo_app_core::properties::Field;

pub(crate) const RECORDED: &str = include_str!("../../../tests/fixtures/chart_pixels.txt");
pub(crate) const SIZE: usize = 600;

/// `wb` without its axes and grid, 50 pixels a unit around the origin.
pub(crate) fn app(wb: Workbench) -> App {
    let mut app = App::new(wb, None);
    app.camera = Some(geo_app_core::view::Camera::STANDARD);
    app.decor.axes = false;
    app.decor.grid = false;
    app
}

/// The picture of the view of `wb` as it is exported.
pub(crate) fn picture(wb: Workbench) -> Vec<[u8; 3]> {
    let mut app = app(wb);
    let view = (SIZE as f32, SIZE as f32);
    let area = area(&app, view);
    let mut renderer = ViewRenderer::scaled(view, area, 1.0, (SIZE, SIZE));
    renderer.render(&mut app).pixels.clone()
}

pub(crate) fn open(name: &str) -> Workbench {
    let saved = concat!(env!("CARGO_MANIFEST_DIR"), "/../../golden/ggb/saved");
    let mut wb = Workbench::default();
    let bytes = std::fs::read(format!("{saved}/{name}")).unwrap();
    wb.load_bytes(&bytes, name).unwrap();
    // the recorder draws every file at the font size of the desktop program
    wb.set_option(Opt::FontSize, "2").unwrap();
    assert_eq!(wb.font_size(), 16);
    wb
}

/// The recorded pixels `pixels` disagrees with by more than two levels, and at
/// the edge of a dot, where each rasteriser covers a pixel by its own rule, by
/// more than an eighth.
pub(crate) fn differences(pixels: &[[u8; 3]], recorded: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for line in recorded {
        let mut words = line.splitn(4, ' ');
        let mut word = || words.next().unwrap();
        let [x, y] = [word(), word()].map(|n| n.parse::<usize>().unwrap());
        let rgb = u32::from_str_radix(word(), 16).unwrap();
        let [_, want @ ..] = rgb.to_be_bytes();
        let got = pixels[y * SIZE + x];
        let allowed = if line.ends_with(", edge") { 32 } else { 2 };
        if got.iter().zip(want).any(|(a, b)| a.abs_diff(b) > allowed) {
            let [r, g, b] = got;
            found.push(format!("{line}: {r:02x}{g:02x}{b:02x}"));
        }
    }
    found
}

/// The files of the recording with their pixels, the places of input boxes
/// left out.
pub(crate) fn recorded_pixels() -> impl Iterator<Item = (&'static str, Vec<&'static str>)> {
    RECORDED.split("\nfile ").skip(1).filter_map(|case| {
        // a checkout on Windows ends the lines with "\r\n", and `lines` keeps
        // the "\r" of a last line
        let mut lines = case.lines().map(str::trim_end);
        let name = lines.next()?;
        let is_place = |line: &&str| line.starts_with("box ") || line.starts_with("formula ");
        let (places, pixels): (Vec<_>, Vec<_>) = lines.partition(is_place);
        assert!(places.len() + pixels.len() > 0, "{name}");
        (!pixels.is_empty()).then_some((name, pixels))
    })
}

#[test]
fn charts_have_the_recorded_colours() {
    let mut found = Vec::new();
    for (name, recorded) in recorded_pixels() {
        let pixels = picture(open(name));
        let different = differences(&pixels, &recorded);
        found.extend(different.into_iter().map(|line| format!("{name} {line}")));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The rim and the rays of a pie have its line opacity with every line type.
#[test]
fn a_dashed_pie_has_the_line_opacity_of_a_solid_one() {
    for kind in ["0", "2"] {
        let mut wb = Workbench::from_script("p = PieChart({1, 1})").unwrap();
        for (field, value) in [
            (Field::Color, "#000000"),
            (Field::FillOpacity, "0"),
            (Field::Thickness, "6"),
            (Field::LineOpacity, "40"),
            (Field::LineType, kind),
        ] {
            wb.edit_property(&["p".to_owned()], field, value, None)
                .unwrap();
        }
        // black at 102 of 255, darker only where the lines meet
        let pixels = picture(wb);
        let has = |level: u8| {
            pixels
                .iter()
                .filter(|px| px[0].abs_diff(level) <= 2)
                .count()
        };
        assert!(has(153) > 500, "{kind}: {}", has(153));
        assert_eq!(has(0), 0, "{kind}");
    }
}

/// A chart made here has the fill `saved-chart-pixels-003` records of a bar
/// with the default colour, and keeps it when its file is opened.
#[test]
fn a_new_chart_is_as_faint_as_a_saved_one() {
    let mut recorded = RECORDED.lines();
    assert!(recorded.any(|line| line == "450 250 f5ebe6 plain bar at 64"));
    for line in [
        "bars = BarChart({3}, {2}, 1)",
        "bars = Histogram({2.5, 3.5}, {2})",
        "bars = BoxPlot(1, 1, {1, 2, 3, 4, 5})",
        "bars = PieChart({1, 2})",
    ] {
        let wb = Workbench::from_script(line).unwrap();
        let mut reopened = Workbench::default();
        reopened
            .load_bytes(&wb.export_ggb(None).unwrap(), "bars.ggb")
            .unwrap();
        let [new, reopened] = [wb, reopened].map(picture);
        if !line.contains("Pie") {
            assert_eq!(differences(&new, &["440 230 f5ebe6"]), [""; 0], "{line}");
        }
        assert!(new == reopened, "{line}");
    }
}

/// A stick has no interior, so a hatch saved for it makes no tile.
#[test]
fn a_hatched_stick_keeps_its_outline_and_makes_no_pattern() {
    use super::{looks, Parent};
    use eframe::egui::Color32;
    let saved = include_str!("../../../../../golden/ggb/saved/saved-chart-pixels-002.xml");
    let stick = r#"key="barColor" barNumber="3""#;
    let hatch = r#"<tag key="barFillType" barNumber="3" value="1"/>"#;
    assert!(saved.contains(stick));
    let saved = saved.replacen("<tags>", &format!("<tags>{hatch}"), 1);
    let mut wb = Workbench::default();
    wb.load_bytes(saved.as_bytes(), "stick.xml").unwrap();
    let c = wb.construction();
    let id = c.id("stick").unwrap();
    let parts = geo_app_core::chart_parts::Parts::of(c, wb.palette().imported_style(id), id);
    assert_eq!(parts.get(3).unwrap().style.fill, Some(1));
    let parent = Parent {
        color: Color32::BLACK,
        opacity: 0.1,
        fill: None,
        background: None,
        pdf: None,
    };
    let looks = looks(
        c.chart(id).unwrap(),
        &parts,
        &parent,
        |color| color,
        |_| panic!("a stick made a tile"),
        |_, _| panic!("a stick asked for a picture"),
    );
    let outlines: Vec<Color32> = looks.iter().map(|look| look.outline).collect();
    assert_eq!(outlines, [Color32::RED, Color32::BLACK, Color32::BLUE]);
    assert!(looks.iter().all(|look| look.plain == Color32::TRANSPARENT));
}

/// The first and the last column and row of the dark pixels inside
/// `left..right` and `top..bottom`.
fn ink(pixels: &[[u8; 3]], [left, right, top, bottom]: [usize; 4]) -> [usize; 4] {
    let mut found = [usize::MAX, 0, usize::MAX, 0];
    for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
        if pixels[y * SIZE + x][0] < 100 {
            found[0] = found[0].min(x);
            found[1] = found[1].max(x);
            found[2] = found[2].min(y);
            found[3] = found[3].max(y);
        }
    }
    found
}

/// In the picture `ChartPixels` makes, the digit of the first box is there.
#[test]
fn the_text_of_an_input_box_starts_where_the_reference_puts_it() {
    let pixels = picture(open("saved-box-pixels-001.xml"));
    let found = ink(&pixels, [43, 70, 42, 69]);
    let recorded = [45, 52, 49, 60];
    let near = found.iter().zip(recorded).all(|(a, b)| a.abs_diff(b) <= 1);
    assert!(near, "{found:?}");
}

/// A formula is painted at the size its field is measured for.
#[test]
fn a_formula_fills_the_height_of_its_input_box() {
    let pixels = picture(open("saved-box-pixels-003.xml"));
    let [_, _, top, bottom] = ink(&pixels, [26, 150, 226, 281]);
    assert!((48..56).contains(&(bottom - top)), "{top} {bottom}");
}
