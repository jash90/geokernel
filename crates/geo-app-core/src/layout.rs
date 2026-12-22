//! Where the regions of the window go: the toolbar across the top, the
//! algebra view on the left, the graphics view on the right and, when open,
//! the on-screen keyboard across the bottom. A window narrower than the
//! profile's `portrait_below` puts the algebra view under the graphics view
//! instead. Pure geometry, used by the window and by the tests.

use crate::geom::{Point, Rect};
use crate::metrics::Metrics;
use crate::window::{Bars, Edge, InputPlace};

fn pos2(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

/// The bar between the algebra and the graphics view.
pub const SPLITTER: f32 = 8.0;

/// The share of the height under the toolbar the algebra view takes in the
/// portrait layout.
const PORTRAIT_ALGEBRA_SHARE: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regions {
    pub toolbar: Rect,
    pub menu_bar: Option<Rect>,
    pub algebra: Rect,
    pub splitter: Rect,
    pub graphics: Rect,
    pub keyboard: Option<Rect>,
    /// The strip that describes the active tool.
    pub help: Option<Rect>,
    /// The input bar across the window.
    pub input: Option<Rect>,
    /// The bar that opens the list of perspectives.
    pub sidebar: Option<Rect>,
    /// The algebra view is under the graphics view, and the splitter is a
    /// horizontal bar.
    pub portrait: bool,
}

/// The height of the strip that describes the active tool.
const HELP: f32 = 28.0;
/// The height of the input bar across the window, and what an error under
/// the input adds to it.
const INPUT: f32 = 44.0;
const INPUT_ERROR: f32 = 26.0;
/// The width of the sidebar.
const SIDEBAR: f32 = 12.0;
/// The height of the standalone menu bar.
const MENU_BAR: f32 = 28.0;

/// The bars around the views.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub toolbar: Edge,
    pub toolbar_hidden: bool,
    pub help: bool,
    /// The input bar across the window: above the views, or under them.
    pub input_top: Option<bool>,
    /// The input bar has an error to show.
    pub input_error: bool,
    /// The sidebar: on the right, or on the left.
    pub sidebar_east: Option<bool>,
}

impl Frame {
    pub fn new(bars: &Bars, input_error: bool) -> Frame {
        Frame {
            toolbar: match bars.toolbar {
                true => Edge::of(bars.toolbar_position),
                false => Edge::Top,
            },
            toolbar_hidden: !bars.toolbar,
            help: bars.toolbar && bars.toolbar_help,
            input_top: match bars.input_place {
                _ if !bars.input => None,
                InputPlace::Algebra => None,
                InputPlace::Top => Some(true),
                InputPlace::Bottom => Some(false),
            },
            input_error,
            sidebar_east: bars.sidebar.then_some(bars.sidebar_east),
        }
    }
}

/// Cuts a strip of at most `size` off the side `edge` of `rest`, which keeps
/// at least half of what it had.
fn cut(rest: &mut Rect, edge: Edge, size: f32) -> Rect {
    let mut strip = *rest;
    match edge {
        Edge::Top | Edge::Bottom => {
            let size = size.min(rest.height() * 0.5).max(0.0);
            if edge == Edge::Top {
                strip.max.y = rest.min.y + size;
                rest.min.y = strip.max.y;
            } else {
                strip.min.y = rest.max.y - size;
                rest.max.y = strip.min.y;
            }
        }
        Edge::Left | Edge::Right => {
            let size = size.min(rest.width() * 0.5).max(0.0);
            if edge == Edge::Left {
                strip.max.x = rest.min.x + size;
                rest.min.x = strip.max.x;
            } else {
                strip.min.x = rest.max.x - size;
                rest.max.x = strip.min.x;
            }
        }
    }
    strip
}

impl Regions {
    pub fn new(window: Rect, keyboard_open: bool, m: &Metrics) -> Regions {
        Regions::framed(window, keyboard_open, m, &Frame::default())
    }

    /// The regions with the bars of `frame` around the views: the sidebar
    /// outermost, then a toolbar at the side, and the toolbar above or under
    /// with its help and the input bar next to the views
    /// (`AppD.updateApplicationLayout`).
    pub fn framed(window: Rect, keyboard_open: bool, m: &Metrics, frame: &Frame) -> Regions {
        // A small window keeps the toolbar and at least a sliver of each view.
        let keyboard_height = m
            .keyboard_height
            .min((window.height() - m.toolbar_height) * 0.5);
        let keyboard = (keyboard_open && keyboard_height > 0.0).then(|| {
            Rect::from_min_max(
                pos2(window.left(), window.bottom() - keyboard_height),
                window.max,
            )
        });
        let mut inner = window;
        inner.max.y = keyboard.map_or(window.bottom(), |k| k.top());
        let portrait = window.width() < m.portrait_below;
        let menu_bar = frame
            .toolbar_hidden
            .then(|| cut(&mut inner, Edge::Top, MENU_BAR));
        let sidebar = frame.sidebar_east.map(|east| {
            let edge = if east { Edge::Right } else { Edge::Left };
            cut(&mut inner, edge, SIDEBAR)
        });
        let size = m.toolbar_height;
        let mut toolbar = match (frame.toolbar_hidden, frame.toolbar) {
            (true, _) | (_, Edge::Bottom) => Rect::ZERO,
            (_, Edge::Top) => {
                let mut bar = inner;
                bar.max.y = inner.min.y + size;
                inner.min.y = bar.max.y;
                bar
            }
            (_, edge @ (Edge::Left | Edge::Right)) => cut(&mut inner, edge, size),
        };
        let input_height = INPUT + if frame.input_error { INPUT_ERROR } else { 0.0 };
        let mut input = None;
        if frame.input_top == Some(false) {
            input = Some(cut(&mut inner, Edge::Bottom, input_height));
        }
        if !frame.toolbar_hidden && frame.toolbar == Edge::Bottom {
            toolbar = cut(&mut inner, Edge::Bottom, size);
        }
        let help_edge = match frame.toolbar {
            Edge::Bottom => Edge::Bottom,
            _ => Edge::Top,
        };
        let help = frame.help.then(|| cut(&mut inner, help_edge, HELP));
        if frame.input_top == Some(true) {
            input = Some(cut(&mut inner, Edge::Top, input_height));
        }
        let (algebra, splitter, graphics) = match portrait {
            true => Regions::portrait(inner, m),
            false => Regions::side_by_side(inner, m),
        };
        Regions {
            toolbar,
            menu_bar,
            algebra,
            splitter,
            graphics,
            keyboard,
            help,
            input,
            sidebar,
            portrait,
        }
    }

    /// The algebra view, the splitter and the graphics view.
    fn side_by_side(inner: Rect, m: &Metrics) -> (Rect, Rect, Rect) {
        let bottom = inner.bottom();
        let algebra_width = m.algebra_width.min((inner.width() - SPLITTER) * 0.5);
        let algebra = Rect::from_min_max(inner.min, pos2(inner.left() + algebra_width, bottom));
        let splitter = Rect::from_min_max(
            pos2(algebra.right(), inner.top()),
            pos2(algebra.right() + SPLITTER, bottom),
        );
        let graphics = Rect::from_min_max(pos2(splitter.right(), inner.top()), inner.max);
        (algebra, splitter, graphics)
    }

    /// The graphics view, then the splitter, then the algebra view, all
    /// across the full width.
    fn portrait(inner: Rect, m: &Metrics) -> (Rect, Rect, Rect) {
        let free = (inner.height() - SPLITTER).max(0.0);
        let algebra_height = if m.algebra_height > 0.0 {
            m.algebra_height.min(free)
        } else {
            free * PORTRAIT_ALGEBRA_SHARE
        };
        let algebra_top = inner.bottom() - algebra_height;
        let algebra = Rect::from_min_max(pos2(inner.left(), algebra_top), inner.max);
        let splitter = Rect::from_min_max(
            pos2(inner.left(), algebra_top - SPLITTER),
            pos2(inner.right(), algebra_top),
        );
        let graphics = Rect::from_min_max(inner.min, pos2(inner.right(), splitter.top()));
        (algebra, splitter, graphics)
    }
}

/// The widgets drawn over the graphics view (the round and square buttons,
/// the notice, the tool hint and its close button, the error pill), as they
/// were last painted: a press or a finger that lands on one of them belongs
/// to the widget, never to the drawing. Each widget adds its rectangle when
/// it is painted, into a fixed array, so keeping it costs a few stores a
/// frame and nothing is allocated.
#[derive(Clone, Copy, Debug)]
pub struct Overlays {
    rects: [Rect; Overlays::MAX],
    len: usize,
}

impl Overlays {
    /// Room for every widget over the drawing (eleven at most today).
    pub const MAX: usize = 16;

    pub const fn new() -> Overlays {
        Overlays {
            rects: [Rect::ZERO; Overlays::MAX],
            len: 0,
        }
    }

    /// Starts a new frame of widgets.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    pub fn add(&mut self, rect: Rect) {
        debug_assert!(
            self.len < Self::MAX,
            "more widgets over the drawing than room"
        );
        if let Some(slot) = self.rects.get_mut(self.len) {
            *slot = rect;
            self.len += 1;
        }
    }

    /// Whether `p` is on one of the widgets.
    pub fn contains(&self, p: Point) -> bool {
        self.rects[..self.len].iter().any(|r| r.contains(p))
    }
}

impl Default for Overlays {
    fn default() -> Self {
        Overlays::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: Metrics = Metrics::desktop();

    #[test]
    fn regions_tile_the_window() {
        let w = Rect::from_min_max(pos2(0.0, 0.0), pos2(1728.0, 1050.0));
        let r = Regions::new(w, false, &DESKTOP);
        assert_eq!(r.toolbar.height(), DESKTOP.toolbar_height);
        assert_eq!(r.algebra.width(), DESKTOP.algebra_width);
        assert_eq!(r.graphics.left(), DESKTOP.algebra_width + SPLITTER);
        assert_eq!(r.graphics.bottom(), 1050.0);
        assert_eq!(r.keyboard, None);
        assert!(!r.portrait);
        let k = Regions::new(w, true, &DESKTOP);
        assert_eq!(k.keyboard.unwrap().height(), DESKTOP.keyboard_height);
        assert_eq!(k.graphics.bottom(), 1050.0 - DESKTOP.keyboard_height);
        assert_eq!(k.algebra.bottom(), k.graphics.bottom());
    }

    #[test]
    fn a_small_window_keeps_both_views() {
        let w = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 200.0));
        let r = Regions::new(w, true, &DESKTOP);
        assert!(r.graphics.width() > 0.0 && r.algebra.width() > 0.0);
        assert!(r.graphics.height() > 0.0);
        assert!(!r.portrait, "the desktop profile never turns portrait");
    }

    #[test]
    fn a_narrow_touch_window_puts_the_algebra_view_under_the_graphics_view() {
        let touch = Metrics::touch();
        let w = Rect::from_min_max(pos2(0.0, 0.0), pos2(400.0, 800.0));
        let r = Regions::new(w, false, &touch);
        assert!(r.portrait);
        assert_eq!(r.graphics.width(), 400.0);
        assert_eq!(r.algebra.width(), 400.0);
        assert_eq!(r.graphics.top(), touch.toolbar_height);
        assert_eq!(r.splitter.top(), r.graphics.bottom());
        assert_eq!(r.algebra.top(), r.splitter.bottom());
        assert_eq!(r.algebra.bottom(), 800.0);
        assert!(r.graphics.height() > r.algebra.height());
        // With the keyboard open both views end above it.
        let k = Regions::new(w, true, &touch);
        assert_eq!(k.algebra.bottom(), k.keyboard.unwrap().top());
        // A wide touch window keeps the side-by-side layout.
        let wide = Rect::from_min_max(pos2(0.0, 0.0), pos2(1200.0, 800.0));
        assert!(!Regions::new(wide, false, &touch).portrait);
    }

    #[test]
    fn the_bars_go_around_the_views() {
        let w = Rect::from_min_max(pos2(0.0, 0.0), pos2(1600.0, 1000.0));
        let framed = |change: &dyn Fn(&mut Bars)| {
            let mut bars = Bars::default();
            change(&mut bars);
            Regions::framed(w, false, &DESKTOP, &Frame::new(&bars, false))
        };
        assert_eq!(
            framed(&|bars| bars.sidebar = false),
            Regions::new(w, false, &DESKTOP)
        );
        // A new window has the sidebar on the east.
        let sidebar = framed(&|_| {}).sidebar.unwrap();
        assert_eq!((sidebar.right(), sidebar.width()), (1600.0, SIDEBAR));
        let hidden = framed(&|bars| bars.toolbar = false);
        assert_eq!(hidden.toolbar, Rect::ZERO);
        assert_eq!(hidden.menu_bar.unwrap().height(), MENU_BAR);
        assert_eq!(hidden.graphics.top(), MENU_BAR);
        for edge in Edge::ALL {
            let r = framed(&|bars| {
                bars.toolbar_position = edge.code();
                bars.toolbar_help = true;
                bars.sidebar = true;
                bars.sidebar_east = false;
                bars.input_place = InputPlace::Bottom;
            });
            let sidebar = r.sidebar.unwrap();
            assert_eq!((sidebar.left(), sidebar.width()), (0.0, SIDEBAR));
            assert_eq!(sidebar.height(), 1000.0);
            let input = r.input.unwrap();
            assert_eq!(input.bottom(), 1000.0);
            let across = match edge {
                Edge::Top | Edge::Bottom => r.toolbar.height(),
                Edge::Left | Edge::Right => r.toolbar.width(),
            };
            assert_eq!(across, DESKTOP.toolbar_height);
            let help = r.help.unwrap();
            let (top, bottom) = match edge {
                Edge::Bottom => (0.0, help.top()),
                _ => (help.bottom(), input.top()),
            };
            assert_eq!((r.graphics.top(), r.graphics.bottom()), (top, bottom));
            let (left, right) = match edge {
                Edge::Left => (r.toolbar.right(), 1600.0),
                Edge::Right => (SIDEBAR, r.toolbar.left()),
                _ => (SIDEBAR, 1600.0),
            };
            assert_eq!((r.algebra.left(), r.graphics.right()), (left, right));
        }
        let top = framed(&|bars| bars.input_place = InputPlace::Top);
        assert_eq!(top.input.unwrap().top(), top.toolbar.bottom());
        assert_eq!(top.graphics.top(), top.input.unwrap().bottom());
        let none = framed(&|bars| {
            bars.input = false;
            bars.input_place = InputPlace::Top;
        });
        assert_eq!(none.input, None);
    }

    #[test]
    fn overlays_hold_the_widgets_of_one_frame() {
        let mut o = Overlays::new();
        let r = |x: f32| Rect::from_min_max(pos2(x, 0.0), pos2(x + 10.0, 10.0));
        o.add(r(0.0));
        o.add(r(50.0));
        assert!(o.contains(pos2(5.0, 5.0)) && o.contains(pos2(60.0, 10.0)));
        assert!(!o.contains(pos2(30.0, 5.0)) && !o.contains(pos2(61.0, 11.0)));
        o.clear();
        assert!(!o.contains(pos2(5.0, 5.0)));
    }
}
