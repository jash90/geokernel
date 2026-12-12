//! `SetImage`: what it changes, and what undo, a deletion and a file keep.

use crate::fill::FillImage;
use crate::hatching::Pattern;
use crate::workbench::Workbench;

const PICTURES: &str = "$imageAsset(_66697273742e706e67, _89504e470d0a1a0a0000000d494844520000000c000000080802000000428689a60000001149444154789c63102c9f4910318c2a0200794a6c61e52114330000000049454e44ae426082)\n\
$imageAsset(_7365636f6e642e706e67, _89504e470d0a1a0a0000000d49484452000000050000000708020000004fc510b90000001149444154789c6358a520808c1868cc07009ae81dcfb73ed2710000000049454e44ae426082)\n\
pic = $image(_66697273742e706e67, 1, false, true, _, screen(10, 40))\n\
pic2 = $image(_7365636f6e642e706e67, 1, false, true, _, screen(60, 40))\n";

fn document() -> Workbench {
    let mut wb = Workbench::default();
    wb.load_script(&format!(
        "{PICTURES}A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)\ns = Segment(A, B)\nt = \"pause\""
    ))
    .unwrap();
    wb.set_scripts_allowed(true);
    wb
}

fn fill(wb: &Workbench, label: &str) -> crate::fill::Fill {
    let c = wb.construction();
    crate::fill::fill(c, wb.saved_style(label), c.id(label).unwrap()).unwrap()
}

/// The width of the picture that fills `label`.
fn width(wb: &Workbench, label: &str) -> Option<u32> {
    match fill(wb, label).image {
        Some(FillImage::Raster(asset)) => Some(asset.size()[0]),
        _ => None,
    }
}

#[test]
fn a_picture_stays_with_its_fill_when_its_object_is_deleted() {
    let mut wb = document();
    wb.run_command("SetImage(q, pic)").unwrap();
    assert_eq!(width(&wb, "q"), Some(12));
    let pic = wb.construction().id("pic").unwrap();
    assert!(wb.delete(pic));
    assert_eq!(width(&wb, "q"), Some(12));
    // a change of the construction that replays the journal
    wb.run_command("SetImage(q, pic2)").unwrap();
    assert!(wb.undo());
    assert_eq!(width(&wb, "q"), Some(12));
    let mut copy = Workbench::default();
    copy.restore_text(&wb.snapshot_text()).unwrap();
    assert_eq!(width(&copy, "q"), Some(12));
    let file = wb.export_ggb(None).unwrap();
    let mut read = Workbench::default();
    read.load_bytes(&file, "file").unwrap();
    assert_eq!(width(&read, "q"), Some(12));
    assert_eq!(fill(&read, "q").pattern, Pattern::Image);
    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(fill(&wb, "q").pattern, Pattern::Standard);
    assert_eq!(width(&wb, "q"), None);
}

#[test]
fn an_image_shows_another_picture_and_keeps_its_line() {
    let mut wb = document();
    let width = |wb: &Workbench| {
        let c = wb.construction();
        c.image(c.id("pic").unwrap()).unwrap().asset.size()[0]
    };
    wb.run_command("SetImage(pic, pic2)").unwrap();
    assert_eq!(width(&wb), 5);
    // the name a fill takes from it is the one of the new picture
    wb.run_command("SetImage(q, pic)").unwrap();
    assert_eq!(self::width(&wb, "q"), Some(5));
    let mut copy = Workbench::default();
    copy.restore_text(&wb.snapshot_text()).unwrap();
    assert_eq!(width(&copy), 5);
    let file = wb.export_ggb(None).unwrap();
    let mut read = Workbench::default();
    read.load_bytes(&file, "file").unwrap();
    assert_eq!(width(&read), 5);
    assert!(wb.undo());
    assert!(wb.undo());
    assert_eq!(width(&wb), 12);
    assert!(wb.redo());
    assert_eq!(width(&wb), 5);
}

#[test]
fn a_text_names_a_picture_of_the_application_only() {
    let mut wb = document();
    let depth = wb.undo_depth();
    for text in [
        "\"first.png\"",
        "\"https://example.org/a.png\"",
        "\"file:///etc/passwd\"",
        "\"PAUSE\"",
        "\"\"",
    ] {
        wb.run_command(&format!("SetImage(q, {text})")).unwrap();
        assert_eq!(fill(&wb, "q").image, None, "{text}");
    }
    assert_eq!(wb.undo_depth(), depth);
    for (line, file) in [
        ("SetImage(q, t)", "svg/common/pause.svg"),
        ("SetImage(q, \"arrow_up\")", "svg/common/arrow_upward.svg"),
    ] {
        wb.run_command(line).unwrap();
        let filled = fill(&wb, "q");
        let path = format!("/org/geogebra/common/icons/{file}");
        assert_eq!(filled.image, Some(FillImage::Internal(path)));
        assert_eq!(filled.pattern, Pattern::Standard);
        let q = wb.construction().id("q").unwrap();
        assert_eq!(wb.construction().appearance(q).fill_opacity, Some(1.0));
    }
    assert!(wb.run_command("SetImage(s, \"pause\")").is_err());
    assert!(wb.run_command("SetImage(q, A)").is_err());
}

#[test]
fn a_dialog_edit_of_the_fill_keeps_the_picture() {
    use crate::properties::Field;
    let mut wb = document();
    wb.run_command("SetImage(q, pic)").unwrap();
    let q = ["q".to_owned()];
    wb.edit_property(&q, Field::FillType, "1", None).unwrap();
    assert_eq!(fill(&wb, "q").pattern, Pattern::Hatch);
    wb.edit_property(&q, Field::FillType, "9", None).unwrap();
    assert_eq!(fill(&wb, "q").pattern, Pattern::Image);
    assert_eq!(width(&wb, "q"), Some(12));
}

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 9.6 4.5\">\
<rect width=\"9.6\" height=\"4.5\" fill=\"#00ff00\"/></svg>";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `MyImageD` reads an SVG picture of the archive, and the file written
/// again holds the same document under an `.svg` name.
#[test]
fn an_svg_picture_is_saved_as_itself_and_reopened() {
    let mut wb = Workbench::default();
    wb.load_script(&format!(
        "$imageAsset(_{}, _{})\n\
         logo = $image(_{}, 1, false, true, _, screen(10, 40))\n\
         A = (0, 0)\nB = (4, 0)\nC = (1, 3)\nq = Polygon(A, B, C)",
        hex(b"logo.svg"),
        hex(SVG.as_bytes()),
        hex(b"logo.svg"),
    ))
    .unwrap();
    wb.set_scripts_allowed(true);
    wb.run_command("SetImage(q, logo)").unwrap();
    let picture = |wb: &Workbench| {
        let c = wb.construction();
        let asset = c.image(c.id("logo").unwrap()).unwrap().asset.clone();
        assert!(asset.is_svg());
        assert_eq!(asset.size(), [9, 5]);
        assert_eq!(&asset.rgba()[..4], &[0, 255, 0, 255]);
        assert_eq!(asset.bytes(), SVG.as_bytes());
    };
    picture(&wb);
    assert_eq!(width(&wb, "q"), Some(9));
    let file = wb.export_ggb(None).unwrap();
    let names = String::from_utf8_lossy(&file);
    assert!(names.contains("images/image1.svg"), "{names}");
    assert!(!names.contains("images/image2."));
    let mut read = Workbench::default();
    read.load_bytes(&file, "file").unwrap();
    picture(&read);
    assert_eq!(width(&read, "q"), Some(9));
    assert_eq!(fill(&read, "q").pattern, Pattern::Image);
}
