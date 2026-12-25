//! Many regions and long lists in one frame.

use super::*;

/// The frames of `script`, and of it with `labels` hidden.
fn drawn_and_hidden(script: &str, labels: &[String]) -> (Window, Counts, Counts) {
    let mut w = Window::with(script, String::new());
    let drawn = w.settled(2);
    let mut hiding = script.to_owned();
    for label in labels {
        hiding.push_str(&format!("\nSetVisibleInView({label}, 1, false)"));
    }
    let hidden = Window::with(&hiding, String::new()).settled(2);
    (w, drawn, hidden)
}

/// The milliseconds of a middle frame, each after a step of `dx` pixels.
fn frame_ms(w: &mut Window, dx: f64) -> f64 {
    let mut elapsed = [0.0_f64; 21];
    for (i, ms) in elapsed.iter_mut().enumerate() {
        let step = if i % 2 == 0 { dx } else { -dx };
        w.app.camera.as_mut().unwrap().pan_pixels(step, 0.0);
        let start = std::time::Instant::now();
        w.step(Vec::new());
        *ms = start.elapsed().as_secs_f64() * 1000.0;
    }
    elapsed.sort_by(f64::total_cmp);
    elapsed[10]
}

fn assert_holds(w: &mut Window, name: &str) {
    let (idle, pan) = (frame_ms(w, 0.0), frame_ms(w, 6.0));
    println!("{name}: idle {idle:.2} ms, pan {pan:.2} ms");
    if !cfg!(debug_assertions) {
        assert!(idle <= 4.0 && pan <= 4.0, "{name}: {idle:.2} {pan:.2} ms");
    }
}

#[test]
fn eight_regions_fit_the_frame_budget() {
    let labels: Vec<_> = (0..8).map(|i| format!("r{i}")).collect();
    let script: Vec<_> = (0..8)
        .map(|i| format!("r{i}(x, y) = y > sin(x) + {i} / 5 && y < cos(x) + {i} / 5"))
        .collect();
    let (mut w, drawn, hidden) = drawn_and_hidden(&script.join("\n"), &labels);
    println!("eight regions: hidden {hidden:?}, drawn {drawn:?}");
    assert!(!drawn.immediate);
    assert!(drawn.vertices <= hidden.vertices + 40_000, "{drawn:?}");
    assert!(drawn.allocs <= hidden.allocs + 8 * 300, "{drawn:?}");
    assert_holds(&mut w, "eight regions");
}

#[test]
fn a_list_of_300_points_fits_the_frame_budget() {
    let script = "l = Sequence((k / 100, 1 + k / 300), k, 1, 300)";
    let (mut w, drawn, hidden) = drawn_and_hidden(script, &["l".into()]);
    println!("300 points: hidden {hidden:?}, drawn {drawn:?}");
    assert!(drawn.shapes >= hidden.shapes + 300, "{drawn:?}");
    assert!(drawn.vertices <= hidden.vertices + 40_000, "{drawn:?}");
    assert!(drawn.allocs <= hidden.allocs + 16, "{drawn:?}");
    assert_holds(&mut w, "300 points");
}
