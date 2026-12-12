// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/shared/common/src/main/java/org/geogebra/common/gui/Layout.java
//   source/shared/common/src/main/java/org/geogebra/common/gui/layout/PerspectiveDecoder.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The perspectives of the program and those that a text describes.

use super::{sort, ALGEBRA, CAS, GRAPHICS, GRAPHICS_2, PROTOCOL, SPREADSHEET};
use geo_import::layout::{Layout, Pane, Panel};

/// The longest text that is read.
const MAX_CODE: usize = 64;
pub(crate) const PROPERTIES: i32 = 4097;

/// A perspective of the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perspective {
    Graphing,
    Geometry,
    Spreadsheet,
    Cas,
}

/// What a perspective of the program sets of the active view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ViewSettings {
    pub axes: bool,
    pub grid: bool,
    /// Only new points get a label, and the axes have one scale.
    pub geometry: bool,
}

impl Perspective {
    pub const ALL: [Perspective; 4] = [
        Perspective::Graphing,
        Perspective::Geometry,
        Perspective::Spreadsheet,
        Perspective::Cas,
    ];

    /// `Perspective.getDefaultID` in text.
    pub fn code(self) -> &'static str {
        match self {
            Perspective::Graphing => "1",
            Perspective::Geometry => "2",
            Perspective::Spreadsheet => "3",
            Perspective::Cas => "4",
        }
    }

    pub fn settings(self) -> ViewSettings {
        let (axes, grid) = match self {
            Perspective::Graphing => (true, true),
            Perspective::Geometry => (false, false),
            Perspective::Spreadsheet | Perspective::Cas => (true, false),
        };
        ViewSettings {
            axes,
            grid,
            geometry: self == Perspective::Geometry,
        }
    }

    fn layout(self) -> Layout {
        let panels: &[(i32, bool, &[u8], i32)] = match self {
            Perspective::Graphing => &[
                (GRAPHICS, true, &[1], 500),
                (ALGEBRA, true, &[3], 200),
                (SPREADSHEET, false, &[1, 1], 300),
                (CAS, false, &[1, 3], 300),
            ],
            Perspective::Geometry => &[
                (GRAPHICS, true, &[1], 500),
                (ALGEBRA, false, &[3], 200),
                (SPREADSHEET, false, &[1, 1], 300),
                (CAS, false, &[1, 3], 300),
            ],
            Perspective::Spreadsheet => &[
                (GRAPHICS, true, &[1], 500),
                (ALGEBRA, false, &[3, 3], 200),
                (SPREADSHEET, true, &[3], 300),
                (CAS, false, &[3, 1], 300),
            ],
            Perspective::Cas => &[
                (GRAPHICS, true, &[1], 500),
                (ALGEBRA, false, &[3, 3], 200),
                (SPREADSHEET, false, &[3, 1], 300),
                (CAS, true, &[3], 300),
            ],
        };
        let divider = match self {
            Perspective::Spreadsheet => 0.45,
            _ => ALGEBRA_PART,
        };
        Layout {
            panes: vec![Pane {
                location: Vec::new(),
                divider,
                vertical: false,
            }],
            panels: panels
                .iter()
                .map(|&(id, visible, location, size)| Panel::new(id, visible, location, size))
                .collect(),
            bars: Vec::new(),
        }
    }
}

/// The part of the window the algebra view has in them (`LayoutD`).
const ALGEBRA_PART: f64 = 0.25;

/// What the text of `SetPerspective` asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// `+S`, `-A`.
    Panel(i32, bool),
    Layout(Layout, Option<ViewSettings>),
    /// `<perspective>`.
    Xml,
    /// The dialog that changes the toolbar (`AppD.showCustomizeToolbarGUI`).
    Toolbar,
    /// The search, which only the web app opens.
    Other,
    /// A text that names a panel the application does not have, or no
    /// panel at all.
    Nothing,
}

fn panel_of(code: &str) -> Option<i32> {
    Some(match code {
        "G" => GRAPHICS,
        "A" | "Algebra" => ALGEBRA,
        "S" => SPREADSHEET,
        "C" => CAS,
        "L" => PROTOCOL,
        "D" => GRAPHICS_2,
        "P" => PROPERTIES,
        "T" => 512,
        "B" => 64,
        "R" => 70,
        "F" => 128,
        _ => return None,
    })
}

/// `GgbAPI.setPerspective` and `PerspectiveDecoder.decode`.
pub fn read(code: &str) -> Request {
    if code.starts_with("customize:") {
        return Request::Toolbar;
    }
    if code.starts_with("search:") {
        return Request::Other;
    }
    // the welcome of the exam mode is shown by the web app only
    if code == "exam" {
        return Request::Nothing;
    }
    if let Some(name) = code.strip_prefix(['+', '-']) {
        return match panel_of(name).filter(|id| super::PANELS.contains(id) || *id == PROPERTIES) {
            Some(id) => Request::Panel(id, code.starts_with('+')),
            None => Request::Nothing,
        };
    }
    if code.starts_with('<') {
        return Request::Xml;
    }
    if let Some(perspective) = Perspective::ALL.into_iter().find(|p| p.code() == code) {
        return Request::Layout(perspective.layout(), Some(perspective.settings()));
    }
    match decode(code) {
        Some(layout) => Request::Layout(layout, None),
        None => Request::Nothing,
    }
}

/// The views of a text: side by side as a product, above each other as a sum.
enum Views {
    Panel(char),
    Split(bool, Box<[Views; 2]>),
}

struct Reader<'a> {
    rest: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Reader<'_> {
    fn next_is(&mut self, c: char) -> bool {
        while self.rest.next_if(|c| c.is_whitespace()).is_some() {}
        self.rest.next_if_eq(&c).is_some()
    }

    fn sum(&mut self) -> Option<Views> {
        let mut left = self.product()?;
        while self.next_is('+') {
            let right = self.product()?;
            left = Views::Split(false, Box::new([left, right]));
        }
        Some(left)
    }

    fn product(&mut self) -> Option<Views> {
        let mut left = self.factor()?;
        loop {
            let times = self.next_is('*');
            let more = self
                .rest
                .peek()
                .is_some_and(|c| *c == '(' || c.is_ascii_alphabetic());
            if !times && !more {
                return Some(left);
            }
            let right = self.factor()?;
            left = Views::Split(true, Box::new([left, right]));
        }
    }

    fn factor(&mut self) -> Option<Views> {
        if self.next_is('(') {
            let inner = self.sum()?;
            return self.next_is(')').then_some(inner);
        }
        let c = self.rest.next_if(char::is_ascii_alphabetic)?;
        Some(Views::Panel(c))
    }
}

fn decode(code: &str) -> Option<Layout> {
    if code.is_empty() || code.len() > MAX_CODE {
        return None;
    }
    let mut reader = Reader {
        rest: code.chars().peekable(),
    };
    let views = reader.sum()?;
    while reader.rest.next_if(|c| c.is_whitespace()).is_some() {}
    if reader.rest.peek().is_some() {
        return None;
    }
    let mut layout = Layout::default();
    build(
        &views,
        &mut Vec::new(),
        &mut Vec::new(),
        [1.0, 0.8],
        &mut layout,
    );
    // the whole text is ignored when a view of it is not there
    if layout
        .panels
        .iter()
        .any(|panel| !super::PANELS.contains(&panel.id) && panel.id != PROPERTIES)
        || layout.panels.is_empty()
    {
        return None;
    }
    if layout.panes.is_empty() {
        layout.panes.push(Pane {
            location: Vec::new(),
            divider: 1.0,
            vertical: false,
        });
        layout.panels[0].location = vec![1];
    }
    sort(&mut layout);
    Some(layout)
}

/// `buildPerspective`.
fn build(
    views: &Views,
    steps: &mut Vec<u8>,
    way: &mut Vec<bool>,
    [width, height]: [f64; 2],
    out: &mut Layout,
) {
    match views {
        Views::Panel(code) => {
            let Some(id) = panel_of(code.encode_utf8(&mut [0; 4])) else {
                return;
            };
            let size = match id {
                GRAPHICS => 500,
                ALGEBRA => 200,
                SPREADSHEET | CAS => 300,
                _ => 400,
            };
            out.panels.retain(|panel| panel.id != id);
            out.panels.push(Panel::new(id, true, steps, size));
        }
        Views::Split(horizontal, halves) => {
            let [left, right] = &**halves;
            let ratio = size(left, *horizontal) / size(views, *horizontal);
            let (first, second) = if *horizontal {
                ([width * ratio, height], [width * (1.0 - ratio), height])
            } else {
                ([width, height * ratio], [width, height * (1.0 - ratio)])
            };
            out.panes.push(Pane {
                location: way.clone(),
                divider: first[usize::from(!*horizontal)],
                vertical: !*horizontal,
            });
            for (half, size, second) in [(right, second, true), (left, first, false)] {
                steps.push(match (*horizontal, second) {
                    (true, true) => 1,
                    (true, false) => 3,
                    (false, true) => 2,
                    (false, false) => 0,
                });
                way.push(second);
                build(half, steps, way, size, out);
                way.pop();
                steps.pop();
            }
        }
    }
}

fn size(views: &Views, horizontal: bool) -> f64 {
    match views {
        Views::Panel('A' | 'C') if horizontal => 0.5,
        Views::Panel(_) => 1.0,
        Views::Split(_, halves) => halves.iter().map(|half| size(half, horizontal)).sum(),
    }
}

/// The layout after `asked` took over from `now`: the panels it does not
/// name are hidden and keep their places (`DockManagerD.applyPerspective`).
pub fn apply(now: Option<&Layout>, mut asked: Layout) -> Layout {
    if let Some(now) = now {
        for panel in &now.panels {
            if asked.panel(panel.id).is_none() {
                let mut panel = panel.clone();
                panel.visible = false;
                asked.panels.push(panel);
            }
        }
        if asked.bars.is_empty() {
            asked.bars.clone_from(&now.bars);
        }
    }
    sort(&mut asked);
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(code: &str) -> Layout {
        match read(code) {
            Request::Layout(layout, _) => layout,
            other => panic!("{code}: {other:?}"),
        }
    }

    #[test]
    fn letters_side_by_side_and_above_each_other() {
        let l = layout("AG");
        assert_eq!(l.panes.len(), 1);
        assert!(!l.panes[0].vertical);
        assert_eq!(l.panes[0].divider, 0.5 / 1.5);
        assert_eq!(l.panel(ALGEBRA).unwrap().location, [3]);
        assert_eq!(l.panel(GRAPHICS).unwrap().location, [1]);

        let l = layout("G + D");
        assert!(l.panes[0].vertical);
        assert_eq!(l.panes[0].divider, 0.4);
        assert_eq!(l.panel(GRAPHICS).unwrap().location, [0]);
        assert_eq!(l.panel(GRAPHICS_2).unwrap().location, [2]);

        let l = layout("S(G+D)");
        assert_eq!(l.panes.len(), 2);
        assert_eq!(l.panes[1].location, [true]);
        assert_eq!(l.panel(GRAPHICS_2).unwrap().location, [1, 2]);

        let l = layout("G");
        assert_eq!(l.panes[0].divider, 1.0);
        assert!(l.is_visible(GRAPHICS));
    }

    #[test]
    fn a_text_with_a_missing_view_changes_nothing() {
        for code in ["GT", "A/G", "", "G+", "(G", "12", "#"] {
            assert_eq!(read(code), Request::Nothing, "{code}");
        }
        assert_eq!(read("+D"), Request::Panel(GRAPHICS_2, true));
        assert_eq!(read("-A"), Request::Panel(ALGEBRA, false));
        assert_eq!(read("+T"), Request::Nothing);
        assert_eq!(read("exam"), Request::Nothing);
        assert_eq!(read("customize:"), Request::Toolbar);
        assert_eq!(read("search:circle"), Request::Other);
        let deep = "(".repeat(5000);
        assert_eq!(read(&deep), Request::Nothing);
    }

    #[test]
    fn the_program_has_its_own() {
        let l = layout("3");
        assert!(l.is_visible(SPREADSHEET) && l.is_visible(GRAPHICS));
        assert!(!l.is_visible(ALGEBRA));
        assert_eq!(l.panes[0].divider, 0.45);
        let now = layout("GD");
        let next = apply(Some(&now), layout("2"));
        assert!(!next.is_visible(GRAPHICS_2) && next.panel(GRAPHICS_2).is_some());
    }
}
