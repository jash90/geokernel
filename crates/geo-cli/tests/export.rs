use std::fs;
use std::process::Command;

#[test]
fn exports_the_upstream_midpoint_and_segment_forms() {
    // CommandsTest.cmdMidpoint and cmdSegment (verified t-pairs).
    let dir = std::env::temp_dir().join(format!("geokernel-export-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("in.geo");
    let output = dir.join("out.ggb");
    fs::write(
        &input,
        "A = (0,0)\nB = (2,2)\nM = Midpoint(A,B)\nC = (1,1)\nD = (2,0.5)\ns = Segment(C,D)\n",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
        .arg("export")
        .arg(input)
        .arg(&output)
        .output()
        .unwrap();
    let bytes = fs::read(output);
    fs::remove_dir_all(dir).unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let bytes = bytes.unwrap();
    let imported = geo_import::import(&bytes).unwrap();
    assert!(imported.skipped.is_empty(), "{:?}", imported.skipped);
    let c = geo_kernel::script::load(&imported.script.join("\n")).unwrap();
    assert_eq!(
        c.value(c.id("M").unwrap()),
        geo_kernel::Value::Point { x: 1.0, y: 1.0 }
    );
    assert_eq!(
        c.value(c.id("s").unwrap()),
        geo_kernel::Value::Segment {
            x1: 1.0,
            y1: 1.0,
            x2: 2.0,
            y2: 0.5
        }
    );
}

#[test]
fn export_refuses_to_replace_its_input() {
    let path = std::env::temp_dir().join(format!(
        "geokernel-export-source-{}.ggb",
        std::process::id()
    ));
    let source = br#"<geogebra><construction><element type="point" label="A"><coords x="1" y="2" z="1"/></element></construction></geogebra>"#;
    fs::write(&path, source).unwrap();
    let alias = path.with_extension("alias.ggb");
    fs::hard_link(&path, &alias).unwrap();
    for destination in [&path, &alias] {
        let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
            .arg("export")
            .arg(&path)
            .arg(destination)
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert_eq!(fs::read(destination).unwrap(), source);
    }
    fs::remove_file(alias).unwrap();
    fs::remove_file(path).unwrap();
}

#[test]
fn svg_uses_the_imported_widget_anchor_instead_of_the_label_offset() {
    let dir = std::env::temp_dir().join(format!("geokernel-widget-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("button.xml");
    let output = dir.join("button.svg");
    fs::write(
        &input,
        r#"<geogebra format="5.0"><construction>
        <element type="button" label="b">
            <show object="true" label="true"/>
            <labelOffset x="300" y="100"/>
            <caption val="Go"/>
            <startPoint x="72" y="48" z="1" absolute="true"/>
        </element>
    </construction></geogebra>"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
        .arg("run")
        .arg(input)
        .arg(&output)
        .output()
        .unwrap();
    let svg = fs::read_to_string(output);
    fs::remove_dir_all(dir).unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(svg.unwrap().contains(r#"<rect x="72.00" y="48.00""#));
}

#[test]
fn svg_reads_a_saved_vector_start_before_fitting_the_view() {
    let dir = std::env::temp_dir().join(format!("geokernel-vector-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let input = dir.join("vector.xml");
    let output = dir.join("vector.svg");
    fs::write(
        &input,
        r#"<geogebra format="5.0"><construction>
        <element type="point" label="A"><show object="true" label="false"/><coords x="0" y="0" z="1"/></element>
        <element type="vector" label="u">
            <show object="false" label="false"/>
            <coords x="2" y="0" z="0"/>
            <startPoint x="1000000" y="0" z="1"/>
        </element>
        <element type="vector" label="v">
            <show object="true" label="false"/>
            <coords x="2" y="0" z="0"/>
            <headStyle val="1"/>
            <lineStyle thickness="8" type="0"/>
            <startPoint x="8" y="0" z="1"/>
        </element>
    </construction></geogebra>"#,
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
        .arg("run")
        .arg(input)
        .arg(&output)
        .output()
        .unwrap();
    let svg = fs::read_to_string(output);
    fs::remove_dir_all(dir).unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    // The hidden vector must not affect fitting. The visible span [0,10] gets an eight percent margin on each side.
    let svg = svg.unwrap();
    assert!(
        svg.contains(r#"<line x1="606.90" y1="300.00" x2="744.83" y2="300.00""#),
        "{svg}"
    );
    assert!(
        svg.contains(r#"<polyline points="736.83,308.00 744.83,300.00 736.83,292.00""#),
        "{svg}"
    );
    assert!(!svg.contains("<polygon "));
}

#[test]
fn a_construction_becomes_a_script_that_runs_and_exports_again() {
    let dir = std::env::temp_dir().join(format!("geokernel-script-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let file = |name: &str| dir.join(name);
    fs::write(
        file("in.xml"),
        r#"<geogebra><construction>
            <element type="point" label="A"><show object="true" label="true"/>
                <pointSize val="8"/><coords x="1" y="2" z="1"/></element>
            <element type="point" label="B"><show object="false" label="false"/>
                <coords x="3" y="2" z="1"/></element>
        </construction></geogebra>"#,
    )
    .unwrap();
    let geokernel = |arguments: &[&std::path::Path]| {
        let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
            .args(arguments)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(result.status.success(), "{error}");
        String::from_utf8(result.stdout).unwrap()
    };
    let [export, run] = ["export", "run"].map(std::path::Path::new);
    geokernel(&[export, &file("in.xml"), &file("a.geo")]);
    let text = fs::read_to_string(file("a.geo")).unwrap();
    assert!(text.contains("A = (1, 2)\nB = (3, 2)\n"), "{text}");
    let printed = geokernel(&[run, &file("a.geo"), &file("a.svg")]);
    assert!(printed.contains('A') && printed.contains('B'), "{printed}");
    let svg = fs::read_to_string(file("a.svg")).unwrap();
    assert!(svg.contains(">A<") && !svg.contains(">B<"), "{svg}");
    geokernel(&[export, &file("a.geo"), &file("a.ggb")]);
    let imported = geo_import::import(&fs::read(file("a.ggb")).unwrap()).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(imported.object_styles["A"].point_size, Some(8));
    assert_eq!(imported.hidden, ["B"]);
}

#[test]
fn a_script_names_the_traces_it_leaves_out() {
    let dir = std::env::temp_dir().join(format!("geokernel-trace-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let trace = r#"<spreadsheetTrace val="true" traceColumn1="0" traceColumn2="1" traceRow1="0" traceRow2="9" tracingRow="1" numRows="10" headerOffset="1" doColumnReset="false" doRowLimit="false" showLabel="true" showTraceList="false" doTraceGeoCopy="false" pause="false"/>"#;
    let mut notes = Vec::new();
    for tag in ["", trace] {
        let input = dir.join("in.xml");
        let point = format!(
            r#"<geogebra><construction><element type="point" label="A">
                <coords x="1" y="2" z="1"/>{tag}</element></construction></geogebra>"#
        );
        fs::write(&input, point).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_geokernel"))
            .arg("export")
            .args([&input, &dir.join("out.geo")])
            .output()
            .unwrap();
        let error = String::from_utf8(result.stderr).unwrap();
        assert!(result.status.success(), "{error}");
        notes.push(error);
    }
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(notes[0], "");
    assert_eq!(
        notes[1],
        "note: a script has no traces to the spreadsheet\n"
    );
}
