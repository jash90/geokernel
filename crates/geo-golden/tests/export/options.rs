//! The options and the default styles of a document through the application
//! and through the reference.

use super::*;
use geo_app_core::options::Opt;
use geo_app_core::properties::Field;
use std::io::Read as _;

/// Every option of a document, none with the value the program would give it.
const EVERY: &str = r##"<geogebra format="5.0" app="classic"><gui>
<window width="900" height="700"/>
<show algebraView="true" spreadsheetView="false" auxiliaryObjects="true" algebraInput="true" cmdList="false"/>
<labelingStyle val="2"/><font size="20"/><graphicsSettings javaLatexFonts="false"/>
<consProtColumns col0="true" col1="true" col2="false" col3="true" col4="false" col5="true" col6="false" col7="true"/>
<consProtocol useColors="false" addIcons="true" showOnlyBreakpoints="true"/>
<consProtNavigationBar id="1" playButton="false" playDelay="3.5" protButton="false" consStep="-1"/>
</gui><euclidianView><size width="640" height="480"/>
<coordSystem xZero="200" yZero="300" scale="40" yscale="40"/>
<evSettings axes="true" grid="true" gridIsBold="true" pointCapturing="1" rightAngleStyle="2" checkboxSize="26" gridType="2" pointStyle="4"/>
<eraserSize val="30"/><penSize val="7"/><penColor r="10" g="20" b="30"/>
<highlighterSize val="25"/><highlighterColor r="40" g="50" b="60" alpha="0.5"/>
<rulerType val="1" bold="true"/><rulerColor r="1" g="2" b="3"/>
<bgColor r="250" g="240" b="230"/><axesColor r="200" g="0" b="10"/><gridColor r="0" g="150" b="10"/>
<lineStyle axes="3" grid="10" ruler="20"/><labelStyle axes="3" serif="true"/>
<axis id="0" show="true" label="$t$" unitLabel="cm" tickStyle="0" showNumbers="false" tickDistance="2" tickExpression="2" axisCross="1.5" positiveAxis="true" selectionAllowed="false"/>
<axis id="1" show="false" label="y &lt;&amp;" unitLabel="π" tickStyle="2" showNumbers="true" axisCrossEdge="true"/>
<grid distX="2" distY="3" distTheta="0.7853981633974483"/></euclidianView>
<euclidianView><viewNumber viewNo="2"/><size width="300" height="200"/>
<coordSystem xZero="20" yZero="30" scale="10" yscale="20"/>
<evSettings axes="true" grid="true" gridIsBold="false" pointCapturing="0" rightAngleStyle="2" gridType="1"/>
<bgColor r="1" g="2" b="4"/><axis id="0" show="false" label="u" unitLabel="" tickStyle="2" showNumbers="true"/>
</euclidianView><algebraView><mode val="1"/><auxiliary show="true"/><collapsed val="0,2"/></algebraView>
<kernel><continuous val="true"/><usePathAndRegionParameters val="false"/><significantfigures val="5"/>
<angleUnit val="radiant"/><algebraStyle val="1" spreadsheet="2"/><coordStyle val="2"/>
<angleFromInvTrig val="true"/><casSettings timeout="12" expRoots="false"/></kernel><construction/></geogebra>"##;

/// The attributes of the option sections, with their place as the name.
fn options(xml: &str) -> BTreeMap<String, String> {
    let mut values = BTreeMap::new();
    let end = xml.find("<construction").unwrap();
    let mut section = String::new();
    let mut depth = 0;
    for part in xml[..end].split('<').skip(1) {
        let Some(tag) = part.split('>').next() else {
            continue;
        };
        if tag.starts_with(['?', '!']) {
            continue;
        }
        if tag.starts_with('/') {
            depth -= 1;
            continue;
        }
        let closed = tag.ends_with('/');
        let name = tag.split([' ', '/']).next().unwrap();
        let mut attributes: BTreeMap<&str, &str> = BTreeMap::new();
        let mut rest = &tag[name.len()..];
        while let Some((key, after)) = rest.split_once("=\"") {
            let (value, after) = after.split_once('"').unwrap();
            attributes.insert(key.trim(), value);
            rest = after;
        }
        if depth == 1 {
            section = name.into();
        }
        if name == "viewNumber" {
            if attributes["viewNo"] != "1" {
                section.push_str(attributes["viewNo"]);
            }
        } else if depth == 2 {
            let id = match name {
                "axis" => attributes["id"],
                _ => "",
            };
            for (key, value) in attributes {
                values.insert(format!("{section}.{name}{id}.{key}"), value.into());
            }
        }
        if !closed {
            depth += 1;
        }
    }
    values.retain(|name, _| {
        ["gui.", "euclidianView", "algebraView.", "kernel."]
            .iter()
            .any(|start| name.starts_with(start))
    });
    // what the axes say themselves
    values.remove("euclidianView.evSettings.axes");
    values.remove("euclidianView2.evSettings.axes");
    values
}

pub(super) fn entry(archive: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive)).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

fn reference_files() -> Vec<(String, Vec<u8>)> {
    let directory = repo_root().join("crates/geo-golden/tests/options");
    let mut files: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "ggb"))
        .map(|path| {
            let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
            (name, fs::read(path).unwrap())
        })
        .collect();
    files.push(("every".into(), archive(EVERY.as_bytes(), None)));
    files.sort();
    files
}

fn exported(name: &str, bytes: &[u8]) -> Vec<u8> {
    let mut wb = Workbench::default();
    wb.load_for_export(bytes, name).unwrap();
    wb.export_ggb(None).unwrap()
}

#[test]
fn every_option_of_a_file_is_written_back() {
    for (name, bytes) in reference_files() {
        let before = options(&entry(&bytes, "geogebra.xml"));
        let after = options(&entry(&exported(&name, &bytes), "geogebra.xml"));
        assert!(before.len() > 30, "{name}: {}", before.len());
        for (option, value) in &before {
            // MyXMLHandler ignores this attribute. A fresh desktop view
            // writes its default even when the file had another value.
            let value = if option == "gui.consProtocol.useColors" {
                "true"
            } else {
                value.as_str()
            };
            // numbers may be spelled otherwise
            let same = after.get(option).is_some_and(|after| {
                after == value
                    || matches!((after.parse::<f64>(), value.parse::<f64>()), (Ok(a), Ok(b)) if a == b)
            });
            assert!(same, "{name}: {option}={value}: {:?}", after.get(option));
        }
    }
}

/// The options of the program stay out of the document, whether a file or
/// the dialog set them.
#[test]
fn options_of_the_program_are_in_no_document() {
    let xml = EVERY
        .replace(
            "<labelingStyle",
            r#"<menuFont size="24"/><tooltipSettings language="pl" timeout="5"/><settings ignoreDocument="true" showTitleBar="false" allowStyleBar="false"/><labelingStyle"#,
        )
        .replace(
            "<construction/>",
            r#"<keyboard width="500" height="200" opacity="0.5" show="true"/><construction/>"#,
        )
        .replace(
            "rightAngleStyle",
            r#"allowShowMouseCoords="true" allowToolTips="2" rightAngleStyle"#,
        )
        .replace(
            "<coordStyle",
            r#"<localization digits="true" labels="false"/><coordStyle"#,
        );
    let mut wb = Workbench::default();
    wb.load_for_export(&archive(xml.as_bytes(), None), "program")
        .unwrap();
    assert_eq!(wb.option_value(Opt::MouseCoordinates), "true");
    let brought = wb.export_ggb(None).unwrap();
    for &option in Opt::ALL.iter().filter(|option| option.is_of_program()) {
        wb.set_option(option, other_value(option)).unwrap();
    }
    for export in [brought, wb.export_ggb(None).unwrap()] {
        let text = entry(&export, "geogebra.xml");
        assert!(text.contains("rightAngleStyle"));
        for name in [
            "menuFont",
            "tooltipSettings",
            "allowShowMouseCoords",
            "allowToolTips",
            "localization",
            "<settings",
            "keyboard",
        ] {
            assert!(!text.contains(name), "{name}");
        }
    }
}

#[test]
fn options_out_of_range_do_no_harm() {
    let values = [
        "",
        "-1",
        "4294967295",
        "99999999999999999999",
        "NaN",
        "1e400",
        "-1e-400",
        "true",
    ];
    for value in values {
        let xml = EVERY
            .split('"')
            .enumerate()
            .map(|(i, part)| match i % 2 {
                // the sections need their numbers
                1 if !["5.0", "classic", "0", "1", "2"].contains(&part) => value,
                _ => part,
            })
            .collect::<Vec<_>>()
            .join("\"");
        let mut wb = Workbench::default();
        if wb.load_bytes(xml.as_bytes(), "bad.xml").is_err() {
            continue;
        }
        for &option in Opt::ALL {
            let shown = wb.option_value(option);
            assert!(shown.len() < 100, "{option:?}: {shown}");
        }
        wb.run_line("A = (1/3, sqrt(2))").unwrap();
        wb.run_line("al = Angle((1, 0), (0, 0), (1, 1))").unwrap();
        let _ = wb.export_ggb(None);
    }
}

fn reference_options(name: &str, files: &[(String, Vec<u8>)]) -> Vec<Value> {
    let scratch = Scratch::new(name);
    for (file, bytes) in files {
        fs::write(scratch.0.join(format!("{file}.ggb")), bytes).unwrap();
    }
    let root = repo_root();
    let (script, path) = if std::env::var_os("GEOKERNEL_EXPORT_CONTAINER").is_some() {
        (
            "linux-x86_64.sh",
            PathBuf::from("/geokernel").join(scratch.0.strip_prefix(&root).unwrap()),
        )
    } else {
        ("harness.sh", scratch.0.clone())
    };
    let result = Command::new(root.join("tools/ggb-harness").join(script))
        .arg("options-snapshot")
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    files
        .iter()
        .map(|(file, _)| {
            let path = scratch.0.join(format!("{file}.ggb.snapshot"));
            serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
        })
        .collect()
}

/// What the reference has of a file and of its export.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_same_options_from_an_export() {
    let sources = reference_files();
    let mut files = sources.clone();
    for (name, bytes) in &sources {
        files.push((format!("{name}-export"), exported(name, bytes)));
    }
    let snapshots = reference_options("options", &files);
    let mut differences = Vec::new();
    for (i, (name, _)) in sources.iter().enumerate() {
        let (source, export) = (&snapshots[i], &snapshots[i + sources.len()]);
        let options = |snapshot: &Value| options(snapshot["document"].as_str().unwrap());
        let (before, after) = (options(source), options(export));
        for option in before.keys().chain(after.keys()).collect::<BTreeSet<_>>() {
            if before.get(option) != after.get(option) {
                differences.push(format!(
                    "{name}: {option}: {:?} -> {:?}",
                    before.get(option),
                    after.get(option)
                ));
            }
        }
        if source["defaults"] != export["defaults"] {
            differences.push(format!(
                "{name}: defaults\n{}\n{}",
                source["defaults"].as_str().unwrap(),
                export["defaults"].as_str().unwrap()
            ));
        }
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// The reader takes no style of the cells without one of the algebra view.
#[test]
fn the_descriptions_of_the_cells_bring_those_of_the_algebra_view() {
    let mut wb = Workbench::default();
    wb.set_option(Opt::SpreadsheetStyle, "2").unwrap();
    let written = options(&entry(&wb.export_ggb(None).unwrap(), "geogebra.xml"));
    let style = |name: &str| written[&format!("kernel.algebraStyle.{name}")].clone();
    assert_eq!(
        (style("val"), style("spreadsheet")),
        ("3".into(), "2".into())
    );
}

/// Another value than the one a new document has.
fn other_value(option: Opt) -> &'static str {
    use Opt::*;
    match option {
        PointCapturing | AngleUnit | Coordinates | AlgebraStyle | SpreadsheetStyle | AxesLine
        | GridLine => "2",
        Rounding => "11",
        Labeling | RightAngle | FontSize => "3",
        GridType | AlgebraSort | XTicks | Tooltips | TooltipTimeout | GuiFontSize => "0",
        YTicks => "2",
        AxesRatio => "2",
        AxesColor | Background | GridColor => "#0A141E",
        XLabel | YLabel => "t < 1",
        XUnit | YUnit => "cm",
        XDistance | YDistance | GridX | GridY => "2.5",
        XCross | YCross => "1.5",
        GridAngle => "45",
        Continuity | AxesBold | LabelSerif | LabelBold | LabelItalic | XPositive | XStick
        | YPositive | YStick | GridBold | Auxiliary | MouseCoordinates | LocalizedDigits
        | SheetFormulaBar | SheetAutocomplete | SheetSpecialEditor | SheetEquals => "true",
        PathParameters | XShow | XNumbers | XSelectable | YShow | YNumbers | YSelectable
        | LocalizedLabels | TitleBar | StyleBar | SheetGrid | SheetColumns | SheetRows
        | SheetVerticalBar | SheetHorizontalBar | SheetTooltips => "false",
        IgnoreDocument | KeyboardShow => "true",
        KeyboardLanguage => "3",
        KeyboardWidth | KeyboardHeight => "321",
        KeyboardOpacity => "0.5",
    }
}

/// Every option the dialog sets, as the reference reads it.
#[test]
#[ignore = "requires the GeoGebra Java harness"]
fn geogebra_reads_the_options_the_application_sets() {
    let mut files = vec![(
        "factory".to_owned(),
        Workbench::default().export_ggb(None).unwrap(),
    )];
    for &option in Opt::ALL {
        if option.is_of_program() {
            continue;
        }
        let mut wb = Workbench::default();
        let before = wb.option_value(option);
        wb.set_option(option, other_value(option)).unwrap();
        assert_ne!(wb.option_value(option), before, "{option:?}");
        files.push((format!("{option:?}"), wb.export_ggb(None).unwrap()));
    }
    let mut wb = Workbench::default();
    wb.set_default(geo_app_core::defaults::LINE, Field::Thickness, "8")
        .unwrap();
    files.push(("default".to_owned(), wb.export_ggb(None).unwrap()));
    let snapshots = reference_options("set-options", &files);
    let text = |i: usize, key: &str| snapshots[i][key].as_str().unwrap().to_owned();
    for (hidden, visible) in [
        (Opt::SheetVerticalBar, Opt::SheetHorizontalBar),
        (Opt::SheetHorizontalBar, Opt::SheetVerticalBar),
    ] {
        let name = format!("{hidden:?}");
        let i = files.iter().position(|(file, _)| file == &name).unwrap();
        let mut read = Workbench::default();
        read.load_bytes(text(i, "document").as_bytes(), "reference.ggb")
            .unwrap();
        assert_eq!(read.option_value(hidden), "false");
        assert_eq!(read.option_value(visible), "true");
    }
    let program = options(&entry(&files[0].1, "geogebra.xml"));
    let factory = options(&text(0, "document"));
    let mut lost = Vec::new();
    for (i, (name, bytes)) in files.iter().enumerate().skip(1) {
        let made = options(&text(i, "document"));
        let written = options(&entry(bytes, "geogebra.xml"));
        let set: BTreeMap<_, _> = written
            .iter()
            .filter(|(key, value)| program.get(*key) != Some(value))
            .collect();
        for (key, value) in set {
            let read = made.get(key);
            let same = read == Some(value)
                || read.is_some_and(|read| {
                    matches!((read.parse::<f64>(), value.parse::<f64>()), (Ok(a), Ok(b)) if a == b)
                });
            if !same {
                lost.push(format!("{name}: {key}={value}: {read:?}"));
            }
        }
        for (key, value) in &factory {
            if made.get(key) != Some(value) && written.get(key) == program.get(key) {
                lost.push(format!("{name}: {key}={value} became {:?}", made.get(key)));
            }
        }
    }
    assert_eq!(
        lost,
        [
            // the reader makes the view fit
            "AxesRatio: euclidianView.coordSystem.scale=50 became Some(\"25\")",
            "AxesRatio: euclidianView.coordSystem.xZero=215 became Some(\"307.5\")",
            // only the window of the algebra view writes it
            "Auxiliary: algebraView.auxiliary.show=true: None",
        ]
    );
    // a document nobody changed is the factory document of the reference
    for (key, value) in [
        ("euclidianView.evSettings.gridType", "3"),
        ("euclidianView.evSettings.rightAngleStyle", "1"),
        ("euclidianView.axis0.tickStyle", "1"),
    ] {
        assert_eq!(factory.get(key).map(String::as_str), Some(value), "{key}");
    }
    let thick = |i: usize| {
        text(i, "defaults")
            .split("<element ")
            .filter(|element| element.contains("thickness=\"8\""))
            .count()
    };
    assert_eq!((thick(0), thick(files.len() - 1)), (0, 1));
}
