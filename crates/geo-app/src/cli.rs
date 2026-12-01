//! Command-line arguments and script file loading.

use crate::workbench::Workbench;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "usage: geokernel-app [--touch] [--preferences directory] [script.geo | file.ggb] | --version\n  --touch  larger hit areas and buttons, as on a touch screen\n  --preferences  where the settings of the program are kept";

/// What the command line asked for.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    /// Open the window, optionally loading a script.
    Run {
        script: Option<PathBuf>,
        /// Use the touch profile (larger targets) instead of the mouse one.
        touch: bool,
        /// The directory with the preferences.
        preferences: Option<PathBuf>,
    },
    Help,
    Version,
}

/// Parses the arguments after the program name. A path need not be valid
/// Unicode.
pub fn parse_args<I: IntoIterator<Item = OsString>>(args: I) -> Result<Command, String> {
    let mut script = None;
    let mut touch = false;
    let mut preferences = None;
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
            Some(a) if a.starts_with('-') && a.len() > 1 => {
                return Err(format!("unknown option `{a}`"));
            }
            _ if script.is_some() => return Err("expected at most one script path".into()),
            _ => script = Some(PathBuf::from(arg)),
        }
    }
    Ok(Command::Run {
        script,
        touch,
        preferences,
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Reads a script file, or a construction file saved by GeoGebra, into the
/// workbench. A construction file is recognised by its content (a zip archive,
/// or XML whose root is `geogebra`), not by its name (see
/// `Workbench::load_bytes`). Errors name the file.
pub fn load_into(wb: &mut Workbench, path: &Path) -> Result<(), String> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    wb.load_bytes(&bytes, &name)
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
                touch: true,
                preferences: None,
            })
        );
        assert_eq!(
            parse(&["--touch"]),
            Ok(Command::Run {
                script: None,
                touch: true,
                preferences: None,
            })
        );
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
    fn extra_paths_and_unknown_options_are_errors() {
        assert!(parse(&["a.geo", "b.geo"]).is_err());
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
            <element type=\"point\" label=\"B\"><coords x=\"3\" y=\"4\" z=\"1\"/></element>\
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
        load_into(&mut wb, &file).unwrap();
        assert!(wb.construction().id("P").is_some());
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
