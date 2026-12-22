use geo_import::import;
use geo_kernel::{script, Construction, Kind, Value};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;

const INITIAL: &[u8] = include_bytes!("../../../golden/ggb/saved/saved-images-001.ggb");
const MOVED: &[u8] = include_bytes!("../../../golden/ggb/saved/saved-images-002.ggb");
const INITIAL_VALUES: &str = include_str!("../../../golden/ggb/saved/saved-images-001.snapshot");
const MOVED_VALUES: &str = include_str!("../../../golden/ggb/saved/saved-images-002.snapshot");

#[derive(Deserialize)]
struct Snapshot {
    objects: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct Image {
    defined: bool,
    file: String,
    size: [u32; 2],
    background: bool,
    alpha: f32,
    screen: Option<[f64; 2]>,
    corners: Option<[[f64; 2]; 4]>,
    crop: Option<[f64; 4]>,
}

fn load(bytes: &[u8]) -> Construction {
    let imported = import(bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    script::load(&imported.script.join("\n")).unwrap()
}

fn check_images(c: &Construction, source: &str) {
    let snapshot: Snapshot = serde_json::from_str(source).unwrap();
    for (label, expected) in snapshot.objects {
        if expected["type"] != "image" {
            continue;
        }
        let expected: Image = serde_json::from_value(expected).unwrap();
        let id = c.id(&label).unwrap();
        let image = c.image(id).unwrap();
        assert_eq!(c.kind(id), Kind::Image);
        assert_eq!(c.value(id).is_defined(), expected.defined);
        assert_eq!(&*image.name, expected.file);
        assert_eq!(image.asset.size(), expected.size);
        assert_eq!(image.style.background, expected.background);
        assert_eq!(image.style.alpha, expected.alpha);
        assert_eq!(image.style.crop, expected.crop);
        assert_eq!(image.placement.is_screen(), expected.screen.is_some());
        let expected_quad = expected.corners.unwrap_or_else(|| {
            let [x, y] = expected.screen.unwrap();
            let [w, h] = expected.size.map(f64::from);
            [[x, y - h], [x + w, y - h], [x + w, y], [x, y]]
        });
        for (actual, expected) in c
            .image_quad(id, 50.0)
            .unwrap()
            .into_iter()
            .flatten()
            .zip(expected_quad.into_iter().flatten())
        {
            assert!(
                (actual - expected).abs() <= 1e-9,
                "{label}: {actual} != {expected}"
            );
        }
    }
}

#[test]
fn saved_raster_images_import_and_replay() {
    let mut c = load(INITIAL);
    check_images(&c, INITIAL_VALUES);
    check_images(&load(MOVED), MOVED_VALUES);
    let image = |label| c.image(c.id(label).unwrap()).unwrap();
    let png = &image("fixedImage").asset;
    assert!(Arc::ptr_eq(png, &image("anchoredImage").asset));
    assert_eq!(&png.rgba()[..4], &[255, 0, 0, 255]);
    assert_eq!(&png.rgba()[24..28], &[0, 255, 0, 128]);
    let gif = &image("animatedImage").asset;
    assert_eq!(&gif.rgba()[..4], &[255, 0, 0, 255]);
    assert_eq!(&gif.rgba()[24..28], &[0, 255, 0, 255]);
    let jpg = &image("backImage").asset;
    assert!(jpg.rgba()[0] > 200 && jpg.rgba()[1] < 30 && jpg.rgba()[3] == 255);
    for label in ["A", "D"] {
        let moved = load(MOVED);
        let Value::Point { x, y } = moved.value(moved.id(label).unwrap()) else {
            panic!("{label}")
        };
        c.move_point(c.id(label).unwrap(), x, y).unwrap();
    }
    check_images(&c, MOVED_VALUES);
}

#[test]
fn image_vertices_agree_after_import_and_anchor_edits() {
    use geo_golden::{compare::compare, model::Expected, repo_root};

    let directory = repo_root().join("golden/ggb/saved");
    let mut live = None;
    for index in 1..=3 {
        let fixture = directory.join(format!("saved-vertex-image-{index:03}"));
        let archive = std::fs::read(fixture.with_extension("ggb")).unwrap();
        let saved = load(&archive);
        let snapshot: Snapshot =
            serde_json::from_slice(&std::fs::read(fixture.with_extension("snapshot")).unwrap())
                .unwrap();
        let c: &mut Construction = live.get_or_insert_with(|| load(&archive));
        for label in ["A", "B", "D"] {
            let id = saved.id(label).unwrap();
            let Value::Point { x, y } = saved.value(id) else {
                panic!("missing anchor {label}");
            };
            c.move_point(c.id(label).unwrap(), x, y).unwrap();
        }
        let Value::Number(n) = saved.value(saved.id("n").unwrap()) else {
            panic!("missing corner index");
        };
        c.set_number(c.id("n").unwrap(), n).unwrap();
        for label in ["P", "Q", "R", "S", "T", "U"] {
            let expected: Expected =
                serde_json::from_value(snapshot.objects[label].clone()).unwrap();
            for construction in [&saved, &*c] {
                let id = construction
                    .id(label)
                    .unwrap_or_else(|| panic!("missing {label}"));
                compare(&expected, construction.kind(id), &construction.value(id))
                    .unwrap_or_else(|why| panic!("{label}: {why}"));
            }
        }
    }
}

#[test]
fn an_absent_or_unusable_asset_leaves_other_objects_available() {
    let xml = r#"<geogebra><construction>
      <element type="image" label="picture"><file name="missing.png"/></element>
      <element type="point" label="P"><coords x="1" y="2" z="1"/></element>
    </construction></geogebra>"#;
    let imported = import(xml.as_bytes()).unwrap();
    assert_eq!(imported.skipped.len(), 1);
    assert_eq!(imported.skipped[0].label, "picture");
    assert_eq!(imported.script, ["P = (1, 2)"]);
}

#[test]
fn an_image_with_an_empty_filename_keeps_its_anchor_without_a_raster() {
    let source = r#"<geogebra><construction>
        <element type="image" label="picture">
            <file name=""/><startPoint number="0" x="1" y="2" z="1"/>
        </element>
    </construction></geogebra>"#;
    let imported = import(source.as_bytes()).unwrap();
    assert!(imported.skipped.is_empty());
    assert!(imported.image_assets.is_empty());
    let c = script::load(&imported.script.join("\n")).unwrap();
    let picture = c.id("picture").unwrap();
    assert_eq!(c.value(picture), Value::Image);
    assert!(c.image_quad(picture, 50.0).is_none());
    let outputs = vec!["picture".to_owned()];
    let definitions = [geo_import::export::Definition {
        line: &imported.script[0],
        outputs: &outputs,
    }];
    let bytes = geo_import::export::ggb(&c, definitions, &Default::default()).unwrap();
    let copy = load(&bytes);
    let image = copy.image(copy.id("picture").unwrap()).unwrap();
    assert!(image.name.is_empty());
    assert_eq!(image.placement, c.image(picture).unwrap().placement);
}

#[test]
fn saved_image_corner_order_and_screen_coordinates() {
    use std::io::{Cursor, Read, Write};

    let mut fixture = zip::ZipArchive::new(Cursor::new(INITIAL)).unwrap();
    let file = load(INITIAL)
        .images()
        .find(|(_, image)| image.name.ends_with(".png"))
        .unwrap()
        .1
        .name
        .clone();
    let mut png = Vec::new();
    fixture
        .by_name(&file)
        .unwrap()
        .read_to_end(&mut png)
        .unwrap();
    let element = |label, placement| {
        format!(
            r#"<element type="image" label="{label}"><file name="{file}"/>{placement}</element>"#
        )
    };
    let mut xml = String::from("<geogebra><construction>");
    xml += r#"<element type="numeric" label="a"><value val="3"/></element>"#;
    xml += &element("ignored", r#"<startPoint number="2" x="0" y="20" z="1"/>"#);
    xml += &element(
        "last",
        r#"<startPoint number="0" x="1" y="2" z="1" absolute="true"/><startPoint number="1" x="3" y="2" z="1"/>"#,
    );
    xml += &element(
        "center",
        r#"<startPoint number="0" x="1" y="2" z="1"/><startPoint number="2" exp="(a+1, 5)"/><centered val="true"/>"#,
    );
    xml += &element("screen", r#"<absoluteScreenLocation x="12.9" y="-7.9"/>"#);
    xml += &element(
        "unusable",
        r#"<startPoint exp="missingPoint"/><file name="unused.png"/>"#,
    );
    xml += &element("forward", r#"<startPoint number="0" exp="P"/>"#);
    xml += r#"<command name="Vertex"><input a0="forward" a1="1"/><output a0="Q"/></command>
      <element type="point" label="Q"><coords x="4" y="6" z="1"/></element>
      <command name="Midpoint"><input a0="Q" a1="(0,0)"/><output a0="M"/></command>
      <element type="point" label="M"><coords x="2" y="3" z="1"/></element>
      <element type="point" label="P"><coords x="4" y="6" z="1"/></element>"#;
    xml += "</construction></geogebra>";

    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("geogebra.xml", xml.as_bytes()),
        (&file, &png),
        ("unused.png", &png),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    let archive = writer.finish().unwrap().into_inner();
    let imported = import(&archive).unwrap();
    assert_eq!(imported.skipped.len(), 1, "{:?}", imported.skipped);
    assert!(imported.mismatched.is_empty(), "{:?}", imported.mismatched);
    assert_eq!(
        imported
            .script
            .iter()
            .filter(|s| s.starts_with("$imageAsset("))
            .count(),
        1
    );
    let mut c = script::load(&imported.script.join("\n")).unwrap();
    let quad = |c: &Construction, label| c.image_quad(c.id(label).unwrap(), 50.0).unwrap();
    assert_eq!(quad(&c, "ignored")[3], [0.0, 0.0]);
    assert_eq!(quad(&c, "last")[2], [3.0, 2.0]);
    assert_eq!(quad(&c, "screen")[3], [12.0, -7.0]);
    let center = |c: &Construction| {
        let [a, _, b, _] = quad(c, "center");
        [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
    };
    assert_eq!(center(&c), [4.0, 5.0]);
    c.set_number(c.id("a").unwrap(), 5.0).unwrap();
    assert_eq!(center(&c), [6.0, 5.0]);
    let q = c.id("Q").unwrap();
    let m = c.id("M").unwrap();
    assert_eq!(c.point(q), Some((4.0, 6.0)));
    assert_eq!(c.point(m), Some((2.0, 3.0)));
    c.move_point(c.id("P").unwrap(), 2.0, 3.0).unwrap();
    assert_eq!(c.point(q), Some((2.0, 3.0)));
    assert_eq!(c.point(m), Some((1.0, 1.5)));
}

#[test]
fn replay_shares_decoded_assets_and_svg_embeds_each_source_once() {
    let imported = geo_import::import_for_replay(INITIAL).unwrap();
    assert_eq!(imported.image_assets.len(), 3);
    assert!(imported
        .script
        .iter()
        .all(|line| !line.starts_with("$imageAsset(")));
    let source = imported.script.join("\n");
    let c = script::load_with_assets(&source, &imported.image_assets).unwrap();
    for property in &imported.image_assets {
        let script::saved::Property::ImageAsset { name, asset } = property else {
            unreachable!()
        };
        for (_, image) in c.images().filter(|(_, image)| &image.name == name) {
            assert!(Arc::ptr_eq(asset, &image.asset));
        }
    }
    let svg = geo_kernel::svg::render(&c, geo_kernel::svg::View::fit(&c), 800, 600);
    assert_eq!(svg.matches("href=\"data:image/").count(), 3);
    assert_eq!(svg.matches("<use href=\"#raster-").count(), 5);
    assert!(svg.contains("viewBox=\"2 1 8 6\""), "{svg}");
    assert!(
        svg.find("data-label=\"backImage\"").unwrap()
            < svg.find("data-label=\"fixedImage\"").unwrap()
    );
}

/// An archive picture may be an SVG document (`MyImageD(String)`); texts
/// and files it names are not drawn.
#[test]
fn an_svg_picture_of_an_archive_opens() {
    use std::io::{Cursor, Write};

    let svg =
        br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="20" height="10">
        <rect width="20" height="10" fill="#0000ff"/><image href="other.png" width="5" height="5"/>
        <text x="2" y="8">label</text></svg>"##;
    let xml = r#"<geogebra format="5.0"><construction>
      <element type="image" label="drawing"><file name="4f/drawing.svg"/>
        <startPoint number="0" x="1" y="2" z="1"/></element>
    </construction></geogebra>"#;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("geogebra.xml", xml.as_bytes()),
        ("4f/drawing.svg", svg.as_slice()),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    let c = load(&writer.finish().unwrap().into_inner());
    let image = c.image(c.id("drawing").unwrap()).unwrap();
    assert!(image.asset.is_svg());
    assert_eq!(image.asset.size(), [20, 10]);
    assert_eq!(&image.asset.rgba()[..4], &[0, 0, 255, 255]);
    assert_eq!(image.asset.bytes(), svg);
    assert_eq!(&*image.name, "4f/drawing.svg");
    let drawn = geo_kernel::svg::render(&c, geo_kernel::svg::View::fit(&c), 400, 300);
    assert_eq!(
        drawn.matches("href=\"data:image/svg+xml;base64,").count(),
        1
    );
}

#[test]
fn legacy_rasters_save_and_reopen_with_the_same_pixels() {
    use geo_import::export::{ggb, Definition, Presentation};
    use std::io::{Cursor, Write};

    // One red pixel, with a BITMAPINFOHEADER and a padded BGR row.
    let bmp = [
        b'B', b'M', 58, 0, 0, 0, 0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1,
        0, 24, 0, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        255, 0,
    ];
    // Two padded nine-pixel rows, each with a white pixel at a different end.
    let wbmp = [0, 0, 9, 2, 0x80, 0, 0, 0x80];
    let mut tiff = b"II\x2a\0\x08\0\0\0".to_vec();
    let entries: [(u16, u32); 9] = [
        (256, 1),   // ImageWidth
        (257, 1),   // ImageLength
        (258, 8),   // BitsPerSample
        (259, 1),   // Compression (none)
        (262, 1),   // PhotometricInterpretation (black is zero)
        (273, 122), // StripOffsets (immediately after the directory)
        (277, 1),   // SamplesPerPixel
        (278, 1),   // RowsPerStrip
        (279, 1),   // StripByteCounts
    ];
    tiff.extend((entries.len() as u16).to_le_bytes());
    for (tag, value) in entries {
        tiff.extend(tag.to_le_bytes());
        tiff.extend(3u16.to_le_bytes()); // SHORT
        tiff.extend(1u32.to_le_bytes()); // one value
        tiff.extend(value.to_le_bytes());
    }
    tiff.extend(0u32.to_le_bytes()); // no subsequent image
    tiff.push(42);
    let xml = r#"<geogebra format="5.0"><construction>
      <element type="image" label="bmp"><file name="image.bmp"/></element>
      <element type="image" label="wbmp"><file name="image.wbmp"/></element>
      <element type="image" label="tiff"><file name="image.tiff"/></element>
    </construction></geogebra>"#;
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("geogebra.xml", xml.as_bytes()),
        ("image.bmp", bmp.as_slice()),
        ("image.wbmp", wbmp.as_slice()),
        ("image.tiff", tiff.as_slice()),
    ] {
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(data).unwrap();
    }
    let archive = writer.finish().unwrap().into_inner();
    let c = load(&archive);
    let labels = ["bmp", "wbmp", "tiff"].map(|label| [label.to_owned()]);
    let imported = import(&archive).unwrap();
    let definitions = labels.iter().map(|outputs| Definition {
        line: imported
            .script
            .iter()
            .find(|line| {
                line.split_once(" = ")
                    .is_some_and(|(label, _)| label == outputs[0])
            })
            .unwrap(),
        outputs,
    });
    let reopened = load(&ggb(&c, definitions, &Presentation::default()).unwrap());
    for (label, size, bytes, color) in [
        ("bmp", [1, 1], bmp.as_slice(), [255, 0, 0, 255]),
        ("wbmp", [9, 2], wbmp.as_slice(), [255, 255, 255, 255]),
        ("tiff", [1, 1], tiff.as_slice(), [42, 42, 42, 255]),
    ] {
        for construction in [&c, &reopened] {
            let image = construction.image(construction.id(label).unwrap()).unwrap();
            assert_eq!(image.asset.extension(), label);
            assert_eq!(image.asset.size(), size);
            assert_eq!(image.asset.bytes(), bytes);
            assert_eq!(&image.asset.rgba()[..4], &color);
            if label == "wbmp" {
                assert_eq!(&image.asset.rgba()[4..8], &[0, 0, 0, 255]);
                assert_eq!(&image.asset.rgba()[68..72], &color);
            }
        }
    }
}
