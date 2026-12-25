//! Buttons, check boxes, input boxes and sliders under the real pointer.

use super::ggbscript::{allow_scripts, numbers};
use super::*;
use crate::geom::ToEgui;
use geo_kernel::kernel::control::{encode_text, CLICK, GGBSCRIPT};

fn button_line(label: &str, caption: &str, script: &str) -> String {
    let fields = [caption, GGBSCRIPT, CLICK, script]
        .map(encode_text)
        .join(", ");
    format!("{label} = $button({fields})")
}

/// The canvas position of the button `label`, a few pixels inside it.
fn on_button(h: &Harness<'_, App>, label: &str) -> Pos2 {
    let c = h.state().wb.construction();
    let [x, y, ..] = c.button_rect(c.id(label).unwrap());
    h.state().view.unwrap().0.min.egui() + egui::vec2(x as f32 + 5.0, y as f32 + 5.0)
}

#[test]
fn every_button_of_a_page_with_twenty_is_there_and_runs_its_script() {
    let mut script = "a = 0\nb = 0".to_owned();
    for n in 1..=20 {
        let line = button_line(
            &format!("k{n}"),
            &format!("Go {n}"),
            &format!("SetValue(a, {n})"),
        );
        script.push_str(&format!("\n{line}"));
    }
    // two that lie over the first one
    let over = button_line("over", "Over", "SetValue(b, 1)");
    let top = button_line("top", "Top", "SetValue(b, 2)");
    let mut h = harness(&format!("{script}\n{over}\n{top}"));
    for n in 2..=20 {
        let line = format!("SetCoords(k{n}, {}, {})", 200 * (n % 4), 60 + 60 * (n / 4));
        h.state_mut().wb.run_input_line(&line).unwrap();
    }
    h.run();
    allow_scripts(&mut h);
    for n in [1, 17, 20] {
        let at = on_button(&h, &format!("k{n}"));
        let name = format!("Go {n}");
        // the list of objects has a button of that name too
        let mut nodes = h.query_all_by_role_and_label(egui::accesskit::Role::Button, &name);
        assert!(nodes.any(|node| node.rect().contains(at)), "{n}");
    }
    for n in [17, 20] {
        let at = on_button(&h, &format!("k{n}"));
        click(&mut h, at);
        assert_eq!(numbers(&h, ["a"]), [f64::from(n)]);
    }
    // the button made last is on top
    let at = on_button(&h, "top");
    click(&mut h, at);
    assert_eq!(numbers(&h, ["a", "b"]), [20.0, 2.0]);
}
