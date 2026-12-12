//! Command-line arguments and script file loading.

use crate::gif_export::CommandLine;
use crate::workbench::Workbench;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "usage: geokernel-app [--touch] [--preferences directory] [script.geo | file.ggb]... | --version\n  --touch  larger hit areas and buttons, as on a touch screen\n  --preferences  where the settings of the program are kept (~/.geokernel/prefs by default)\n  --exportAnimation=file.gif --slider=name [--delay=ms] [--loop=false]  write an animated GIF of the file and exit";

/// What the command line asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Open the window, optionally loading a script.
    Run {
        script: Option<PathBuf>,
        /// More files, each in a window of its own.
        more: Vec<PathBuf>,
        /// Use the touch profile (larger targets) instead of the mouse one.
        touch: bool,
        /// The directory with the preferences.
        preferences: Option<PathBuf>,
    },
    /// Write an animated GIF of the file, with no window.
    ExportAnimation {
        script: PathBuf,
        export: CommandLine,
    },
    Help,
    Version,
}

/// The time between frames where the command line gives none, in
/// milliseconds.
const DEFAULT_DELAY: u32 = 10;

/// Parses the arguments after the program name. A path need not be valid
/// Unicode.
pub fn parse_args<I: IntoIterator<Item = OsString>>(args: I) -> Result<Command, String> {
    let mut script = None;
    let mut more = Vec::new();
    let mut touch = false;
    let mut preferences = None;
    let mut options = ExportOptions::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("-h" | "--help") => return Ok(Command::Help),
            Some("--version") => return Ok(Command::Version),
            Some("--touch") => touch = true,
            Some("--preferences") => {
                let directory = args.next().ok_or("expected a directory")?;
                preferences = Some(PathBuf::from(directory));
            }
            Some(a) if options.take(a)? => {}
            Some(a) if a.starts_with('-') && a.len() > 1 => {
                return Err(format!("unknown option `{a}`"));
            }
            _ if script.is_some() => more.push(PathBuf::from(arg)),
            _ => script = Some(PathBuf::from(arg)),
        }
    }
    // without both options the window opens (`checkCommandLineExport`)
    if let (Some(target), Some(slider)) = (options.target, options.slider) {
        let script = script.ok_or("--exportAnimation needs a file to open")?;
        if !more.is_empty() {
            return Err("--exportAnimation takes one file".into());
        }
        let target = PathBuf::from(target);
        let gif = |e: &std::ffi::OsStr| e.eq_ignore_ascii_case("gif");
        if !target.extension().is_some_and(gif) {
            return Err("--exportAnimation writes .gif files only".into());
        }
        let export = CommandLine {
            target,
            slider,
            delay: options.delay.unwrap_or(DEFAULT_DELAY),
            repeat: options.repeat.unwrap_or(true),
        };
        return Ok(Command::ExportAnimation { script, export });
    }
    Ok(Command::Run {
        script,
        more,
        touch,
        preferences,
    })
}

/// The options of the export of an animation (`GeoGebraFrame`).
#[derive(Default)]
struct ExportOptions {
    target: Option<String>,
    slider: Option<String>,
    delay: Option<u32>,
    repeat: Option<bool>,
}

impl ExportOptions {
    /// Whether `arg` is one of the options.
    fn take(&mut self, arg: &str) -> Result<bool, String> {
        let Some((name, value)) = arg.split_once('=') else {
            return Ok(false);
        };
        match name {
            "--exportAnimation" => self.target = Some(value.to_owned()),
            "--slider" => self.slider = Some(value.to_owned()),
            "--delay" => {
                let delay = geo_app_core::animation_export::delay(value)
                    .ok_or_else(|| format!("`{value}` is not a delay"))?;
                self.delay = Some(delay);
            }
            "--loop" => self.repeat = Some(value != "false"),
            // a GIF has no resolution
            "--dpi" => {
                value
                    .parse::<i32>()
                    .map_err(|_| format!("`{value}` is not a resolution"))?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Desktop Open and startup import CSV/DAT into the sheet. A construction
/// with a table extension still goes to the document reader.
pub fn opens_as_table(path: &Path) -> bool {
    use std::io::Read;
    if !geo_app_core::spreadsheet::is_table_file(path) {
        return false;
    }
    let mut prefix = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(4096).read_to_end(&mut prefix))
        .is_ok()
        && !geo_app_core::files::is_construction(&prefix)
}

/// Reads a script file, or a construction file saved by GeoGebra, into the
/// workbench. A construction file is recognised by its content (a zip archive,
/// or XML whose root is `geogebra`), not by its name (see
/// `Workbench::load_bytes`). Errors name the file.
/// A web page loads its construction (`loadBase64File`). The window handles
/// tables separately so their contents cannot be interpreted as scripts.
pub fn load_into(wb: &mut Workbench, path: &Path) -> Result<(), String> {
    let name = file_name(path);
    if geo_app_core::files::is_web_page(path) {
        return load_page(wb, path).map(|_| ());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    if geo_app_core::spreadsheet::is_table_file(path)
        && !geo_app_core::files::is_construction(&bytes)
    {
        return Err(format!("{name}: {LOAD_FAILED}"));
    }
    wb.load_bytes(&bytes, &name)
}

pub const LOAD_FAILED: &str = "nie udało się otworzyć pliku";

/// Loads the construction of a web page (`AppD.loadFromHtml`); `Ok(false)`
/// when the page has none, and the document stays.
pub fn load_page(wb: &mut Workbench, path: &Path) -> Result<bool, String> {
    use geo_app_core::files::html::{embedded, Embedded, MAX_PAGE_BYTES};
    use std::io::Read;
    let name = file_name(path);
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_PAGE_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > MAX_PAGE_BYTES {
        return Err(format!("{name}: {LOAD_FAILED}"));
    }
    let page = String::from_utf8_lossy(&bytes);
    match embedded(&page, path) {
        None => Ok(false),
        Some(Err(_)) => Err(format!("{name}: {LOAD_FAILED}")),
        Some(Ok(Embedded::Archive(archive))) => {
            wb.load_bytes(&archive, &name)
                .map_err(|_| format!("{name}: {LOAD_FAILED}"))?;
            Ok(true)
        }
        Some(Ok(Embedded::File(file))) => {
            let bytes = std::fs::read(&file).map_err(|_| format!("{name}: {LOAD_FAILED}"))?;
            wb.load_bytes(&bytes, &file_name(&file))?;
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn no_arguments_means_the_built_in_example() {
        assert_eq!(
            parse(&[]),
            Ok(Command::Run {
                script: None,
                more: Vec::new(),
                touch: false,
                preferences: None,
            })
        );
    }

    #[test]
    fn one_path_is_taken() {
        assert_eq!(
            parse(&["a.geo"]),
            Ok(Command::Run {
                script: Some(PathBuf::from("a.geo")),
                more: Vec::new(),
                touch: false,
                preferences: None,
            })
        );
    }

    #[cfg(unix)]
    #[test]
    fn non_utf8_path_is_accepted() {
        use std::os::unix::ffi::OsStringExt;
        let raw = OsString::from_vec(vec![b'a', 0xff, b'.', b'g', b'e', b'o']);
        assert_eq!(
            parse_args([raw.clone()]),
            Ok(Command::Run {
                script: Some(PathBuf::from(raw)),
                more: Vec::new(),
                touch: false,
                preferences: None,
            })
        );
    }

    #[test]
    fn the_preferences_have_a_directory() {
        assert_eq!(
            parse(&["--preferences", "dir", "a.geo"]),
            Ok(Command::Run {
                script: Some(PathBuf::from("a.geo")),
                more: Vec::new(),
                touch: false,
                preferences: Some(PathBuf::from("dir")),
            })
        );
        assert!(parse(&["--preferences"]).is_err());
    }

    #[test]
    fn the_touch_flag_goes_with_or_without_a_path() {
        assert_eq!(
            parse(&["--touch", "a.geo"]),
            Ok(Command::Run {
                script: Some(PathBuf::from("a.geo")),
                more: Vec::new(),
                touch: true,
                preferences: None,
            })
        );
        assert_eq!(
            parse(&["--touch"]),
            Ok(Command::Run {
                script: None,
                more: Vec::new(),
                touch: true,
                preferences: None,
            })
        );
    }

    #[test]
    fn the_export_options_need_each_other_and_a_file() {
        let full = parse(&["--exportAnimation=out.gif", "--slider=a", "in.ggb"]);
        assert_eq!(
            full,
            Ok(Command::ExportAnimation {
                script: PathBuf::from("in.ggb"),
                export: CommandLine {
                    target: PathBuf::from("out.gif"),
                    slider: "a".into(),
                    delay: 10,
                    repeat: true,
                },
            })
        );
        let args = ["--delay=40", "--loop=false", "--dpi=300", "in.ggb"];
        let options = [&["--exportAnimation=o.GIF", "--slider=b"], &args[..]].concat();
        match parse(&options) {
            Ok(Command::ExportAnimation { export, .. }) => {
                assert_eq!((export.delay, export.repeat), (40, false));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse(&["--exportAnimation=out.gif", "in.ggb"]),
            Ok(Command::Run { .. })
        ));
        for bad in [
            &["--exportAnimation=out.gif", "--slider=a"][..],
            &["--exportAnimation=out.png", "--slider=a", "in.ggb"],
            &["--delay=0", "in.ggb"],
            &["--dpi=x", "in.ggb"],
            &["--other=1", "in.ggb"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn help_flags() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["a.geo", "-h"]), Ok(Command::Help));
    }

    #[test]
    fn version_is_a_separate_command() {
        assert_eq!(parse(&["--version"]), Ok(Command::Version));
    }

    #[test]
    fn more_paths_open_more_windows() {
        let more = vec![PathBuf::from("b.geo"), PathBuf::from("c.ggb")];
        assert_eq!(
            parse(&["a.geo", "b.geo", "--touch", "c.ggb"]),
            Ok(Command::Run {
                script: Some(PathBuf::from("a.geo")),
                more,
                touch: true,
                preferences: None,
            })
        );
        let export = ["--exportAnimation=a.gif", "--slider=a", "a.geo", "b.geo"];
        assert!(parse(&export).is_err(), "one file");
    }

    #[test]
    fn unknown_options_are_errors() {
        assert!(parse(&["--nope"]).unwrap_err().contains("--nope"));
    }

    #[test]
    fn load_into_names_the_file_on_failure() {
        let mut wb = Workbench::default();
        let err = load_into(&mut wb, Path::new("definitely/missing/none.geo")).unwrap_err();
        assert!(err.starts_with("none.geo: "), "{err}");
    }

    #[test]
    fn load_into_reads_a_construction_file() {
        let dir = std::env::temp_dir().join(format!("geo-app-ggb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let xml = "<geogebra><construction>\
            <element type=\"point\" label=\"A\"><show object=\"false\"/><coords x=\"1\" y=\"2\" z=\"1\"/></element>\
            <element type=\"point\" label=\"B\"><show object=\"true\"/><coords x=\"3\" y=\"4\" z=\"1\"/></element>\
            <element type=\"text\" label=\"T\"/>\
            </construction></geogebra>";
        let path = dir.join("a.xml");
        std::fs::write(&path, xml).unwrap();
        let mut wb = Workbench::default();
        load_into(&mut wb, &path).unwrap();
        assert_eq!(wb.construction().len(), 2);
        let a = wb.construction().id("A").unwrap();
        let b = wb.construction().id("B").unwrap();
        assert!(!wb.is_visible(a) && wb.is_visible(b));
        assert!(wb
            .notice
            .as_deref()
            .unwrap()
            .contains("Pominięte obiekty: 1 (jądro ich nie obsługuje)"));
        // a damaged file leaves the document alone and names the file
        std::fs::write(&path, "<geogebra>").unwrap();
        let err = load_into(&mut wb, &path).unwrap_err();
        assert!(err.starts_with("a.xml: "), "{err}");
        assert_eq!(wb.construction().len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_script_named_xml_is_still_a_script_and_a_construction_needs_no_extension() {
        let dir = std::env::temp_dir().join(format!("geo-app-kind-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut wb = Workbench::default();
        let script = dir.join("x.xml");
        std::fs::write(&script, "A = (1, 2)\nB = (3, 4)\n").unwrap();
        load_into(&mut wb, &script).unwrap();
        assert_eq!(wb.construction().len(), 2);
        let file = dir.join("saved.dat");
        std::fs::write(
            &file,
            "<geogebra><construction><element type=\"point\" label=\"P\">\
             <coords x=\"1\" y=\"1\" z=\"1\"/></element></construction></geogebra>",
        )
        .unwrap();
        assert!(!opens_as_table(&file));
        load_into(&mut wb, &file).unwrap();
        assert!(wb.construction().id("P").is_some());
        // a table that is no construction is not read as a script
        let table = dir.join("t.csv");
        std::fs::write(&table, "A = (1, 2)\n").unwrap();
        let error = load_into(&mut wb, &table).unwrap_err();
        assert_eq!(error, format!("t.csv: {LOAD_FAILED}"));
        assert!(wb.construction().id("P").is_some(), "the document stays");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_web_page_loads_its_construction() {
        let dir = std::env::temp_dir().join(format!("geo-app-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let xml = "<geogebra><construction><element type=\"point\" label=\"P\">\
             <coords x=\"1\" y=\"1\" z=\"1\"/></element></construction></geogebra>";
        let encoded = geo_kernel::base64::encode(xml.as_bytes());
        let page = dir.join("p.html");
        std::fs::write(
            &page,
            format!("<applet>\n<param name=\"ggbBase64\" value=\"{encoded}\">"),
        )
        .unwrap();
        let mut wb = Workbench::default();
        assert_eq!(load_page(&mut wb, &page), Ok(true));
        assert!(wb.construction().id("P").is_some());
        // a file next to the page
        std::fs::write(dir.join("Q.ggb"), xml.replace("\"P\"", "\"Q\"")).unwrap();
        let named = dir.join("named.HTM");
        std::fs::write(&named, "<article data-param-filename='Q.ggb'>").unwrap();
        load_into(&mut wb, &named).unwrap();
        assert!(wb.construction().id("Q").is_some());
        // nothing to load leaves the document
        let empty = dir.join("empty.html");
        std::fs::write(&empty, "<p>no applet</p>").unwrap();
        assert_eq!(load_page(&mut wb, &empty), Ok(false));
        assert!(wb.construction().id("Q").is_some());
        let bad = dir.join("bad.html");
        std::fs::write(&bad, "<x data-param-ggbbase64='UEs'>").unwrap();
        assert_eq!(
            load_page(&mut wb, &bad),
            Err(format!("bad.html: {LOAD_FAILED}"))
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_into_reads_a_script() {
        let dir = std::env::temp_dir().join(format!("geo-app-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut wb = Workbench::default();
        let ok = dir.join("ok.geo");
        std::fs::write(&ok, "A = (1, 2)\nB = (3, 4)\n").unwrap();
        load_into(&mut wb, &ok).unwrap();
        assert_eq!(wb.construction().len(), 2);
        let bad = dir.join("bad.geo");
        std::fs::write(&bad, "A = (1, 2)\nQ = Nope(A)\n").unwrap();
        let err = load_into(&mut wb, &bad).unwrap_err();
        assert!(err.starts_with("bad.geo: line 2:"), "{err}");
        // A failed load leaves the previous document alone.
        assert_eq!(wb.construction().len(), 2);
        std::fs::remove_dir_all(&dir).ok();
    }
}
