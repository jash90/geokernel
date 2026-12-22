// Parts of this file are translated from GeoGebra (https://github.com/geogebra/geogebra),
// commit 112919f2d450ec7430a5cd3b65dba226fdc43b74:
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/DockManagerD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/DockPanelD.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/DockSplitPane.java
//   source/desktop/desktop/src/main/java/org/geogebra/desktop/gui/layout/DockGlassPane.java
// Copyright (c) GeoGebra GmbH, Altenbergerstr. 69, 4040 Linz, Austria.
// Licensed by GeoGebra GmbH under the EUPL 1.2.

//! The panels of the window: a tree of splits with the panels as its leaves,
//! made from a perspective and written back to it.

use crate::geom::{Point, Rect};
use geo_import::layout::{Layout, Pane, Panel};

pub mod perspective;

/// The extent of an area.
pub type Size = Point;

fn pos2(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn rect_at(min: Point, size: Size) -> Rect {
    Rect::from_min_max(min, pos2(min.x + size.x, min.y + size.y))
}

fn size_of(rect: Rect) -> Size {
    pos2(rect.width(), rect.height())
}

/// The ids of the panels (`App.VIEW_...`).
pub const GRAPHICS: i32 = 1;
pub const ALGEBRA: i32 = 2;
pub const SPREADSHEET: i32 = 4;
pub const CAS: i32 = 8;
pub const GRAPHICS_2: i32 = 16;
pub const PROTOCOL: i32 = 32;

/// The panels that can be drawn. The others of a file keep their place in
/// what is saved.
pub const PANELS: [i32; 6] = [ALGEBRA, CAS, SPREADSHEET, GRAPHICS, GRAPHICS_2, PROTOCOL];

/// The smallest extent a split leaves a panel (`DockComponent.MIN_SIZE`).
const MIN_SIZE: f32 = 100.0;
/// The space between the two halves of a split.
pub const DIVIDER: f32 = 6.0;

/// A side of a panel to dock another one at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    fn of(step: u8) -> Self {
        match step {
            0 => Side::Top,
            1 => Side::Right,
            2 => Side::Bottom,
            _ => Side::Left,
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }

    fn second(self) -> bool {
        matches!(self, Side::Right | Side::Bottom)
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Panel(i32),
    Split(Box<Split>),
    /// A place of a split that no panel fills.
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
struct Split {
    vertical: bool,
    /// The place of the divider as a part of the window.
    divider: f64,
    children: [Node; 2],
}

/// Where a split divides its area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    /// The index of its pane in the layout.
    pub pane: usize,
    pub rect: Rect,
    pub vertical: bool,
    /// The area of its split.
    pub area: Rect,
}

/// The places of the drawn panels and the dividers between them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    pub panels: Vec<(i32, Rect)>,
    pub dividers: Vec<Divider>,
}

impl Places {
    pub fn panel(&self, id: i32) -> Option<Rect> {
        self.panels
            .iter()
            .find(|(panel, _)| *panel == id)
            .map(|(_, rect)| *rect)
    }
}

impl Node {
    fn drawn(&self) -> bool {
        match self {
            Node::Panel(id) => PANELS.contains(id),
            Node::Split(split) => split.children.iter().any(Node::drawn),
            Node::Empty => false,
        }
    }

    fn contains(&self, id: i32) -> bool {
        match self {
            Node::Panel(panel) => *panel == id,
            Node::Split(split) => split.children.iter().any(|child| child.contains(id)),
            Node::Empty => false,
        }
    }

    /// The node without the panel; a split that loses a half is the other.
    fn without(self, id: i32) -> Node {
        match self {
            Node::Panel(panel) if panel == id => Node::Empty,
            Node::Split(split) => {
                let Split {
                    vertical,
                    divider,
                    children: [first, second],
                } = *split;
                match (first.without(id), second.without(id)) {
                    (Node::Empty, other) | (other, Node::Empty) => other,
                    (first, second) => Node::split(vertical, divider, first, second),
                }
            }
            node => node,
        }
    }

    fn split(vertical: bool, divider: f64, first: Node, second: Node) -> Node {
        Node::Split(Box::new(Split {
            vertical,
            divider,
            children: [first, second],
        }))
    }

    /// The node with `id` docked at `side` of the panel `target`.
    fn docked(self, target: i32, id: i32, side: Side, divider: f64) -> Node {
        match self {
            Node::Panel(panel) if panel == target => beside(Node::Panel(panel), id, side, divider),
            Node::Split(split) => {
                let Split {
                    vertical,
                    divider: own,
                    children: [first, second],
                } = *split;
                Node::split(
                    vertical,
                    own,
                    first.docked(target, id, side, divider),
                    second.docked(target, id, side, divider),
                )
            }
            node => node,
        }
    }

    fn at(&mut self, location: &[bool]) -> Option<&mut Node> {
        let mut node = self;
        for &second in location {
            match node {
                Node::Split(split) => node = &mut split.children[usize::from(second)],
                _ => return None,
            }
        }
        Some(node)
    }

    fn write(&self, way: &mut Vec<bool>, steps: &mut Vec<u8>, out: &mut Layout) {
        match self {
            Node::Panel(id) => {
                if let Some(panel) = out.panels.iter_mut().find(|panel| panel.id == *id) {
                    // calculateEmbeddedDef
                    panel.location.clone_from(steps);
                }
            }
            Node::Split(split) => {
                out.panes.push(Pane {
                    location: way.clone(),
                    divider: split.divider,
                    vertical: split.vertical,
                });
                for (second, child) in split.children.iter().enumerate() {
                    way.push(second == 1);
                    steps.push(match (split.vertical, second) {
                        (true, 0) => 0,
                        (true, _) => 2,
                        (false, 0) => 3,
                        (false, _) => 1,
                    });
                    child.write(way, steps, out);
                    way.pop();
                    steps.pop();
                }
            }
            Node::Empty => {}
        }
    }

    /// The tree of splits that `write` numbers in the same order.
    fn place(&self, area: Rect, window: Size, pane: &mut usize, out: &mut Places) {
        match self {
            Node::Panel(id) => {
                if PANELS.contains(id) {
                    out.panels.push((*id, area));
                }
            }
            Node::Split(split) => {
                let index = *pane;
                *pane += 1;
                let [first, second] = &split.children;
                if !first.drawn() || !second.drawn() {
                    first.place(area, window, pane, out);
                    second.place(area, window, pane, out);
                    return;
                }
                let (extent, whole) = if split.vertical {
                    (area.height(), window.y)
                } else {
                    (area.width(), window.x)
                };
                let first_size = divided(split.divider, whole, extent);
                let (a, b, divider) = cut(area, split.vertical, first_size);
                out.dividers.push(Divider {
                    pane: index,
                    rect: divider,
                    vertical: split.vertical,
                    area,
                });
                first.place(a, window, pane, out);
                second.place(b, window, pane, out);
            }
            Node::Empty => {}
        }
    }
}

fn beside(node: Node, id: i32, side: Side, divider: f64) -> Node {
    if side.second() {
        Node::split(side.vertical(), divider, node, Node::Panel(id))
    } else {
        Node::split(side.vertical(), divider, Node::Panel(id), node)
    }
}

/// The extent of the first half of a split of `extent`, with its divider at
/// `part` of `whole` (`checkLocation`).
fn divided(part: f64, whole: f32, extent: f32) -> f32 {
    let min = MIN_SIZE.min(0.5 * extent);
    let at = part as f32 * whole;
    if at.is_finite() {
        at.clamp(min, (extent - min).max(min))
    } else {
        0.5 * extent
    }
}

fn cut(area: Rect, vertical: bool, first: f32) -> (Rect, Rect, Rect) {
    let half = 0.5 * DIVIDER;
    if vertical {
        let y = area.top() + first;
        (
            Rect::from_min_max(area.min, pos2(area.right(), y - half)),
            Rect::from_min_max(pos2(area.left(), y + half), area.max),
            Rect::from_min_max(pos2(area.left(), y - half), pos2(area.right(), y + half)),
        )
    } else {
        let x = area.left() + first;
        (
            Rect::from_min_max(area.min, pos2(x - half, area.bottom())),
            Rect::from_min_max(pos2(x + half, area.top()), area.max),
            Rect::from_min_max(pos2(x - half, area.top()), pos2(x + half, area.bottom())),
        )
    }
}

/// The tree of a perspective (`applyPerspective`). Panels whose place is not
/// there or taken go beside the rest.
fn tree(layout: &Layout) -> Node {
    let mut root = Node::Empty;
    for pane in &layout.panes {
        let split = Node::split(pane.vertical, pane.divider, Node::Empty, Node::Empty);
        if let Some(node) = root.at(&pane.location) {
            if *node == Node::Empty {
                *node = split;
            }
        }
    }
    let mut homeless = Vec::new();
    for panel in &layout.panels {
        // a view of a plane and a panel in a window of its own have no place
        if !panel.visible || panel.in_frame || root.contains(panel.id) {
            continue;
        }
        let way: Vec<bool> = panel
            .location
            .iter()
            .map(|step| !matches!(step, 0 | 3))
            .collect();
        match root.at(&way) {
            Some(node) if *node == Node::Empty && !layout.panes.is_empty() => {
                *node = Node::Panel(panel.id);
            }
            _ => homeless.push((panel.id, panel.location.last().copied().unwrap_or(3))),
        }
    }
    root = compact(root);
    for (id, step) in homeless {
        root = match root {
            Node::Empty => Node::Panel(id),
            root => beside(root, id, Side::of(step), 0.5),
        };
    }
    root
}

/// The tree without its empty places.
fn compact(node: Node) -> Node {
    match node {
        Node::Split(split) => {
            let Split {
                vertical,
                divider,
                children: [first, second],
            } = *split;
            match (compact(first), compact(second)) {
                (Node::Empty, other) | (other, Node::Empty) => other,
                (first, second) => Node::split(vertical, divider, first, second),
            }
        }
        node => node,
    }
}

fn store(root: &Node, layout: &mut Layout) {
    layout.panes.clear();
    root.write(&mut Vec::new(), &mut Vec::new(), layout);
    if layout.panes.is_empty() {
        // the reference needs a root split to put the panel into
        layout.panes.push(Pane {
            location: Vec::new(),
            divider: 1.0,
            vertical: false,
        });
        for panel in layout
            .panels
            .iter_mut()
            .filter(|panel| panel.visible && !panel.in_frame)
        {
            panel.location = vec![1];
        }
    }
    sort(layout);
}

/// The panels with the longest way first (`createPerspective`).
fn sort(layout: &mut Layout) {
    let length = |panel: &Panel| (2 * panel.location.len()).saturating_sub(1);
    layout
        .panels
        .sort_by_key(|panel| std::cmp::Reverse(length(panel)));
}

/// The places of the panels of `layout` in `area`.
pub fn places(layout: &Layout, area: Rect) -> Places {
    let mut out = Places::default();
    let root = tree(layout);
    root.place(area, size_of(area), &mut 0, &mut out);
    out
}

/// Whether the panel is the only one drawn (`markAlonePanel`).
pub fn is_alone(layout: &Layout) -> bool {
    drawn(layout) < 2
}

fn drawn(layout: &Layout) -> usize {
    layout
        .panels
        .iter()
        .filter(|panel| panel.visible && PANELS.contains(&panel.id))
        .count()
}

/// The size and the place a panel has before it was first shown
/// (`Layout.initialize`).
fn default_place(id: i32) -> (Vec<u8>, i32) {
    match id {
        GRAPHICS => (vec![1], 500),
        ALGEBRA => (vec![3], 250),
        CAS => (vec![3, 1], 300),
        SPREADSHEET => (vec![1, 1], 300),
        GRAPHICS_2 => (vec![1, 1], 300),
        _ => (vec![1, 1, 1], 300),
    }
}

fn panel_mut(layout: &mut Layout, id: i32) -> &mut Panel {
    if let Some(at) = layout.panels.iter().position(|panel| panel.id == id) {
        return &mut layout.panels[at];
    }
    let (location, size) = default_place(id);
    layout.panels.push(Panel::new(id, false, &location, size));
    layout.panels.last_mut().expect("pushed above")
}

/// Shows the panel at the place it had (`DockManagerD.show`). `area` is the
/// area of all panels.
pub fn show(layout: &mut Layout, id: i32, area: Size) {
    if layout.is_visible(id) {
        return;
    }
    let mut root = tree(layout);
    let panel = panel_mut(layout, id);
    panel.visible = true;
    if panel.in_frame {
        return;
    }
    let way = panel.location.clone();
    let size = panel.size.max(0) as f32;
    let last = way.last().copied().unwrap_or(3);
    // follow the way as far as the splits agree with it
    let mut path: Vec<bool> = Vec::new();
    let mut found = false;
    for &step in &way[..way.len().saturating_sub(1)] {
        let side = Side::of(step);
        let Some(Node::Split(split)) = root.at(&path) else {
            break;
        };
        if split.vertical != side.vertical() {
            continue;
        }
        path.push(side.second());
        if !matches!(root.at(&path), Some(Node::Split(_))) {
            found = true;
            break;
        }
    }
    if !found {
        path.clear();
    }
    let side = Side::of(last);
    let window = if side.vertical() { area.y } else { area.x };
    let extent = extent_at(&root, &path, area, side.vertical());
    let size = if size + MIN_SIZE > extent {
        0.5 * extent
    } else {
        size
    };
    let half = 0.5 * DIVIDER;
    let first = if side.second() {
        extent - size - half
    } else {
        size + half
    };
    let divider = if window > 0.0 {
        f64::from(first / window)
    } else {
        0.5
    };
    if let Some(node) = root.at(&path) {
        let old = std::mem::replace(node, Node::Empty);
        *node = match old {
            Node::Empty => Node::Panel(id),
            old => beside(old, id, side, divider),
        };
    }
    store(&root, layout);
}

/// The extent of the node at `path`, across or down.
fn extent_at(root: &Node, path: &[bool], area: Size, vertical: bool) -> f32 {
    let mut size = area;
    let mut node = root;
    for &second in path {
        let Node::Split(split) = node else { break };
        let (extent, whole) = if split.vertical {
            (&mut size.y, area.y)
        } else {
            (&mut size.x, area.x)
        };
        let first = divided(split.divider, whole, *extent);
        let side = if second { *extent - first } else { first };
        *extent = (side - 0.5 * DIVIDER).max(0.0);
        node = &split.children[usize::from(second)];
    }
    if vertical {
        size.y
    } else {
        size.x
    }
}

/// Hides the panel; the last one stays (`DockManagerD.hide`). Returns
/// whether it was hidden.
pub fn hide(layout: &mut Layout, id: i32, area: Size) -> bool {
    if !layout.is_visible(id) || drawn(layout) < 2 && PANELS.contains(&id) {
        return false;
    }
    let rect = places(layout, rect_at(pos2(0.0, 0.0), area)).panel(id);
    let root = tree(layout);
    let way = way_to(&root, id);
    let panel = panel_mut(layout, id);
    panel.visible = false;
    if let (Some(rect), Some(&step)) = (rect, way.as_ref().and_then(|way| way.last())) {
        let size = if Side::of(step).vertical() {
            rect.height()
        } else {
            rect.width()
        };
        panel.size = size.round() as i32;
    }
    let location = way
        .filter(|way| !way.is_empty())
        .unwrap_or_else(|| panel.location.clone());
    store(&root.without(id), layout);
    panel_mut(layout, id).location = location;
    sort(layout);
    true
}

/// Moves a panel between the split tree and its own window.
pub fn set_in_frame(layout: &mut Layout, id: i32, in_frame: bool, area: Size) -> bool {
    if !layout
        .panel(id)
        .is_some_and(|panel| panel.visible && panel.in_frame != in_frame)
    {
        return false;
    }
    if in_frame && tree(layout).without(id) == Node::Empty {
        return false;
    }
    if in_frame {
        if !hide(layout, id, area) {
            return false;
        }
        let panel = panel_mut(layout, id);
        panel.visible = true;
        panel.in_frame = true;
    } else {
        let panel = panel_mut(layout, id);
        panel.visible = false;
        panel.in_frame = false;
        show(layout, id, area);
    }
    true
}

/// The sides that lead to a panel (`calculateEmbeddedDef`).
fn way_to(root: &Node, id: i32) -> Option<Vec<u8>> {
    let mut path = Vec::new();
    if !find(root, id, &mut path) {
        return None;
    }
    let mut node = root;
    let mut way = Vec::new();
    for second in path {
        let Node::Split(split) = node else { break };
        way.push(match (split.vertical, second) {
            (true, false) => 0,
            (false, true) => 1,
            (true, true) => 2,
            (false, false) => 3,
        });
        node = &split.children[usize::from(second)];
    }
    Some(way)
}

/// Docks the panel `id` at a side of the panel `target`
/// (`DockManagerD.drop`).
pub fn dock(layout: &mut Layout, id: i32, target: i32, side: Side, area: Size) {
    if id == target || !layout.is_visible(id) || !layout.is_visible(target) {
        return;
    }
    let root = tree(layout).without(id);
    if !root.contains(target) {
        return;
    }
    // `setDividerLocation(0.4)` is a part of the new split
    let mut path = Vec::new();
    find(&root, target, &mut path);
    let extent = extent_at(&root, &path, area, side.vertical());
    let whole = if side.vertical() { area.y } else { area.x };
    let part = if side.second() { 0.6 } else { 0.4 };
    let divider = if whole > 0.0 {
        part * f64::from(extent / whole)
    } else {
        part
    };
    let root = root.docked(target, id, side, divider);
    store(&root, layout);
}

fn find(node: &Node, id: i32, path: &mut Vec<bool>) -> bool {
    match node {
        Node::Panel(panel) => *panel == id,
        Node::Split(split) => (0..2).any(|half| {
            path.push(half == 1);
            let found = find(&split.children[half], id, path);
            if !found {
                path.pop();
            }
            found
        }),
        Node::Empty => false,
    }
}

/// Moves the divider of a pane to a distance from the start of its split.
pub fn set_divider(layout: &mut Layout, pane: usize, first: f32, area: Size) {
    if layout.panes.is_empty() {
        return;
    }
    let root = tree(layout);
    store(&root, layout);
    if let Some(pane) = layout.panes.get_mut(pane) {
        let whole = if pane.vertical { area.y } else { area.x };
        if whole > 0.0 {
            pane.divider = f64::from(first / whole);
        }
    }
}

/// The side a panel dropped at `at` of a panel goes to: the quarter of the
/// panel it lies in (`DockGlassPane`).
pub fn side_at(rect: Rect, at: Point) -> Side {
    let x = (at.x - rect.left()) / rect.width().max(1.0);
    let y = (at.y - rect.top()) / rect.height().max(1.0);
    let sides = [
        (x, Side::Left),
        (1.0 - x, Side::Right),
        (y, Side::Top),
        (1.0 - y, Side::Bottom),
    ];
    let mut best = sides[0];
    for side in sides {
        if side.0 < best.0 {
            best = side;
        }
    }
    best.1
}

/// The half of a panel that a panel docked at `side` takes.
pub fn half(rect: Rect, side: Side) -> Rect {
    let size = size_of(rect);
    let part = if side.vertical() {
        pos2(size.x, 0.4 * size.y)
    } else {
        pos2(0.4 * size.x, size.y)
    };
    let min = if side.second() {
        pos2(rect.right() - part.x, rect.bottom() - part.y)
    } else {
        rect.min
    };
    rect_at(min, part)
}

/// The layout of a window that shows the drawing and, left of it, one panel.
pub fn initial(left: Option<i32>, left_width: f32, area: Size) -> Layout {
    let mut layout = Layout::default();
    for id in PANELS {
        let (location, size) = default_place(id);
        layout.panels.push(Panel::new(id, false, &location, size));
    }
    let mut root = Node::Panel(GRAPHICS);
    panel_mut(&mut layout, GRAPHICS).visible = true;
    if let Some(left) = left {
        panel_mut(&mut layout, left).visible = true;
        let part = if area.x > 0.0 {
            f64::from(left_width / area.x)
        } else {
            0.3
        };
        root = beside(root, left, Side::Left, part);
    }
    store(&root, &mut layout);
    layout
}

/// The layout as it is saved: the sizes of the panels that are drawn.
pub fn measured(layout: &Layout, area: Size) -> Layout {
    let mut out = layout.clone();
    for (id, rect) in places(layout, rect_at(pos2(0.0, 0.0), area)).panels {
        let panel = panel_mut(&mut out, id);
        if let Some(&step) = panel.location.last() {
            let size = if Side::of(step).vertical() {
                rect.height()
            } else {
                rect.width()
            };
            panel.size = size.round() as i32;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Size = Point::new(1000.0, 800.0);

    fn area() -> Rect {
        rect_at(pos2(0.0, 0.0), AREA)
    }

    #[test]
    fn a_panel_comes_back_where_it_was() {
        let mut layout = initial(Some(ALGEBRA), 300.0, AREA);
        assert_eq!(places(&layout, area()).panels.len(), 2);
        show(&mut layout, GRAPHICS_2, AREA);
        let with = places(&layout, area());
        assert_eq!(with.panels.len(), 3);
        let second = with.panel(GRAPHICS_2).unwrap();
        assert_eq!(second.right(), 1000.0);
        assert!((second.width() - 300.0).abs() < 4.0, "{second:?}");
        assert!(hide(&mut layout, GRAPHICS_2, AREA));
        assert!(!layout.is_visible(GRAPHICS_2));
        show(&mut layout, GRAPHICS_2, AREA);
        let again = places(&layout, area()).panel(GRAPHICS_2).unwrap();
        assert!((again.width() - second.width()).abs() < 2.0);
    }

    #[test]
    fn the_last_panel_stays() {
        let mut layout = initial(None, 0.0, AREA);
        assert!(is_alone(&layout));
        assert!(!hide(&mut layout, GRAPHICS, AREA));
        assert_eq!(places(&layout, area()).panel(GRAPHICS), Some(area()));
    }

    #[test]
    fn a_panel_docks_at_every_side() {
        for side in [Side::Top, Side::Right, Side::Bottom, Side::Left] {
            let mut layout = initial(Some(ALGEBRA), 300.0, AREA);
            dock(&mut layout, ALGEBRA, GRAPHICS, side, AREA);
            let places = places(&layout, area());
            let (a, g) = (
                places.panel(ALGEBRA).unwrap(),
                places.panel(GRAPHICS).unwrap(),
            );
            let there = match side {
                Side::Top => a.bottom() <= g.top(),
                Side::Right => a.left() >= g.right(),
                Side::Bottom => a.top() >= g.bottom(),
                Side::Left => a.right() <= g.left(),
            };
            assert!(there, "{side:?}: {a:?} {g:?}");
            assert_eq!(places.dividers.len(), 1);
        }
    }

    #[test]
    fn dividers_move_and_stay_inside() {
        let mut layout = initial(Some(ALGEBRA), 300.0, AREA);
        set_divider(&mut layout, 0, 450.0, AREA);
        let a = places(&layout, area()).panel(ALGEBRA).unwrap();
        assert_eq!(a.width(), 450.0 - 0.5 * DIVIDER);
        set_divider(&mut layout, 0, -50.0, AREA);
        let a = places(&layout, area()).panel(ALGEBRA).unwrap();
        assert_eq!(a.width(), 100.0 - 0.5 * DIVIDER);
    }

    #[test]
    fn a_layout_without_sense_still_shows_its_panels() {
        let mut layout = Layout::default();
        for id in [GRAPHICS, GRAPHICS_2, 512] {
            layout.panels.push(Panel::new(id, true, &[3, 0, 2], 10));
        }
        layout.panes.push(Pane {
            location: vec![true, true],
            divider: f64::MAX,
            vertical: true,
        });
        let shown = places(&layout, area());
        assert_eq!(shown.panels.len(), 2);
        show(&mut layout, CAS, AREA);
        assert_eq!(places(&layout, area()).panels.len(), 3);
    }
}
