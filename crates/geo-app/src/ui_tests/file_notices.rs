//! What the window tells of a file that could not be read or written.

use super::*;
use crate::geom::ToEgui;
use geo_app_core::dock::{ALGEBRA, SPREADSHEET};
use geo_app_core::text::{label, Label};

/// The message is there once whatever views are open, and goes with its
/// button.
#[test]
fn errors_of_files_show_over_the_drawing_when_it_is_alone() {
    let mut h = harness("A = (1, 1)");
    for shown in [&[ALGEBRA][..], &[], &[SPREADSHEET]] {
        for panel in [ALGEBRA, SPREADSHEET] {
            h.state_mut().show_panel(panel, shown.contains(&panel));
        }
        h.state_mut().save_error = Some("not written".into());
        h.state_mut().load_error = Some("not read".into());
        h.run();
        let failed = format!("{}: not read", label(Label::OpenFailed));
        let drawing = h.state().view.unwrap().0.egui();
        for message in ["not written", &failed] {
            let found: Vec<_> = h.query_all_by_label(message).map(|n| n.rect()).collect();
            assert_eq!(found.len(), 1, "{message} with {shown:?}");
            let over = drawing.contains_rect(found[0]);
            assert_eq!(over, shown.is_empty(), "{message} with {shown:?}");
        }
        for left in [1, 0] {
            let close = h.query_all_by_label(label(Label::Close)).next().unwrap();
            close.click();
            h.run();
            let app = h.state();
            let errors = [&app.save_error, &app.load_error];
            assert_eq!(errors.into_iter().flatten().count(), left);
        }
        assert!(h.query_by_label(&failed).is_none());
    }
}
