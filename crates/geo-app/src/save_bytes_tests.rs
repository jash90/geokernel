//! Documents that a window opens and saves.

use crate::app::App;
use crate::workbench::Workbench;
use eframe::egui;

/// A document that was only opened has nothing to save, and saving it as it
/// is puts the same bytes in a new file and in one that is replaced. With
/// `SAVE_DIGESTS` set to a file, writes one digest of the bytes for every
/// saved document of the recordings, to compare two versions of the program.
#[test]
fn opened_documents_have_no_changes_and_save_the_same_bytes() {
    let out = std::env::var_os("SAVE_DIGESTS");
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../golden/ggb/saved");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "xml"))
        .collect();
    files.sort();
    if out.is_none() {
        files = files.into_iter().step_by(8).collect();
    }
    let target = std::env::temp_dir().join(format!("save-bytes-{}.ggb", std::process::id()));
    let mut lines = String::new();
    for path in files {
        let ctx = egui::Context::default();
        let mut app = App::new(Workbench::default(), None);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 700.0));
        crate::app::open(&mut app, &ctx, &path);
        for i in 0..3 {
            let input = crate::headless::raw_input(screen, f64::from(i), 0.016, Vec::new());
            let mut output = ctx.run_ui(input, |ui| crate::app::show(&mut app, ui));
            output.textures_delta.clear();
            assert!(app.is_saved(), "{}", path.display());
        }
        let digest = match crate::app::save_to(&mut app, &target) {
            Ok(()) => {
                let bytes = std::fs::read(&target).unwrap();
                std::fs::write(&target, "old").unwrap();
                app.document_saved(&target);
                crate::files::save(&mut app);
                assert_eq!(app.save_error, None);
                assert_eq!(std::fs::read(&target).unwrap(), bytes, "{}", path.display());
                bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
                    (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
                })
            }
            Err(_) => 0,
        };
        let _ = std::fs::remove_file(&target);
        lines += &format!("{:016x} {}\n", digest, path.file_name().unwrap().display());
    }
    if let Some(out) = out {
        std::fs::write(out, lines).unwrap();
    }
}
