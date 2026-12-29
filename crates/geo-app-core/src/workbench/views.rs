//! The two graphics views and the panels of the window, as the document
//! holds them.
//!
//! The camera, the axes and grid, the size and the options of the document
//! are those of one view at a time, the view the document is *at*; those of
//! the other wait in `Side`. A document is at its active view, but for the
//! time the window draws the other one (`turn_to`).

use super::script::view::ViewSide;
use super::*;
use crate::app::Decor;
use crate::dock;
use crate::scriptlog::views::Members;
use crate::views::{view_window, ViewId};
use geo_import::export::View;
use geo_import::layout::Layout;
use geo_import::options::{Options, Section};
use geo_import::toolbar::Toolbars;

/// What waits of the view the document is not at.
#[derive(Default)]
struct Side {
    file_view: Option<View>,
    camera: Option<Camera>,
    restored: Option<Camera>,
    script: ViewSide,
}

#[derive(Default)]
pub(crate) struct Views {
    active: ViewId,
    at: ViewId,
    parked: Side,
    /// The options with those of the second view in place of the first.
    second_options: Option<Arc<Options>>,
    layout: Option<Arc<Layout>>,
    toolbars: Toolbars,
    /// The panels are not those of the default window.
    arranged: bool,
    layout_changes: u64,
    /// The panels before the document was replaced, for a window that
    /// ignores those of files.
    kept: Option<(Option<Arc<Layout>>, bool)>,
    /// The area the panels share, as the window reports it.
    area: Option<dock::Size>,
}

impl Workbench {
    /// The view that new objects and commands go to
    /// (`getActiveEuclidianView`).
    pub fn active_view(&self) -> ViewId {
        self.views.active
    }

    pub(crate) fn view_at(&self) -> ViewId {
        self.views.at
    }

    /// Whether the window shows the view.
    pub fn shows_view(&self, view: ViewId) -> bool {
        match &self.views.layout {
            Some(layout) => layout.is_visible(view.panel()),
            None => view == ViewId::First,
        }
    }

    /// Makes a view that is shown the active one; tells whether it is.
    pub fn set_active_view(&mut self, view: ViewId) -> bool {
        if !self.shows_view(view) {
            return false;
        }
        self.views.active = view;
        self.turn_to(view);
        true
    }

    /// Brings the camera, the decor and the options of `view` in; the
    /// window does so around the drawing of the view that is not active.
    /// Returns the view they were of.
    pub fn turn_to(&mut self, view: ViewId) -> ViewId {
        let before = self.views.at;
        if before != view {
            self.views.at = view;
            let side = &mut self.views.parked;
            std::mem::swap(&mut self.file_view, &mut side.file_view);
            std::mem::swap(&mut self.camera, &mut side.camera);
            std::mem::swap(&mut self.restored_view, &mut side.restored);
            self.script_view.swap(&mut side.script);
            self.project_options();
        }
        before
    }

    pub(super) fn with_view<T>(&mut self, view: ViewId, run: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.turn_to(view);
        let result = run(self);
        self.turn_to(before);
        result
    }

    /// What a script or an undo changed of the view that is not active, for
    /// the window to draw it again.
    pub(crate) fn other_view_waits(&self) -> bool {
        let side = &self.views.parked;
        self.shows_view(self.views.at.other()) && (side.restored.is_some() || side.script.waits())
    }

    pub(super) fn other_camera(&self) -> Option<Camera> {
        self.views.parked.camera
    }

    /// The views of a new document.
    pub(super) fn reset_views(&mut self) {
        let Views {
            layout,
            arranged,
            area,
            ..
        } = std::mem::take(&mut self.views);
        self.views.area = area;
        self.views.kept = Some((layout, arranged));
    }

    /// The panels and bars of the window before the new document came:
    /// back with "Ignore document layout", as the options of the new
    /// document (its file's, or the program's) have it. A script and File >
    /// New keep them as much as a file does.
    pub(super) fn settle_kept_views(&mut self) {
        if let Some((layout, arranged)) = self.views.kept.take() {
            if self.ignores_layout() {
                self.views.layout = layout;
                self.views.arranged = arranged;
                self.views.layout_changes += 1;
            }
        }
    }

    /// The view of a file that the document is not at.
    pub(super) fn load_views(
        &mut self,
        second: Option<View>,
        layout: Option<Layout>,
        toolbars: Toolbars,
        styles: &FileObjectStyles,
    ) {
        let first = self.file_view;
        self.views.toolbars = toolbars;
        self.views.parked.file_view = second;
        if self.ignores_layout() {
            self.settle_kept_views();
        } else {
            self.views.kept = None;
            self.views.arranged = layout.as_ref().is_some_and(|layout| !is_default(layout));
            self.views.layout = layout.map(Arc::new);
        }
        self.views.layout_changes += 1;
        let mut members = Members::default();
        for (label, style) in styles.iter() {
            // bit 0 leaves the first view, bit 1 joins the second
            let ev = style.views.unwrap_or(0);
            let views = u8::from(ev & 1 == 0) | (u8::from(ev & 2 != 0) << 1);
            members.set(label, views);
        }
        members.retain(|label| self.construction.id(label).is_some());
        self.log.views = members;
        if !self.shows_view(ViewId::First) {
            self.set_active_view(ViewId::Second);
        }
        // The XML reader has a graphics window before it updates Corner
        // and its dependents, even when the document is opened headlessly.
        let limits = self.scale_limits;
        let transform = |view: View| {
            let [width, height] = view.size.map(f64::from);
            Camera::from_file(view, limits).map(|camera| camera.transform(width, height))
        };
        if let Some(view) = first.and_then(transform) {
            self.set_locus_view(view);
            // The journal of the file can have set this view before its
            // objects: the roots that it does not show still lose their labels.
            self.grow_after_sampling_view();
        }
        if self.shows_view(ViewId::Second) {
            self.publish_views(second.and_then(transform));
        }
        // Only now it is known which views draw a turtle.
        self.reset_undrawn_turtles();
        self.sync_density_plot_views();
    }

    // objects

    /// Whether the object belongs to the view, shown or hidden.
    pub fn in_view(&self, id: Id, view: ViewId) -> bool {
        id.index() >= self.construction.len() || self.log.in_view(&self.construction, id, view)
    }

    /// Whether the object is drawn in the view the document is at.
    pub fn is_drawn(&self, id: Id) -> bool {
        self.in_view(id, self.views.at) && self.is_visible(id)
    }

    /// Whether a graphics view of the window draws the object.
    pub(crate) fn is_seen(&self, id: Id) -> bool {
        self.is_visible(id) && ViewId::ALL.iter().any(|&view| self.is_member(id, view))
    }

    /// Whether the object belongs to the view the document is at.
    pub fn in_current_view(&self, id: Id) -> bool {
        self.in_view(id, self.views.at)
    }

    /// Whether the dialog offers the field: the views of an object matter
    /// only where there are two.
    pub(crate) fn offers(&self, field: crate::properties::Field, ids: &[Id]) -> bool {
        use crate::properties::Field;
        // the name and the definition of one object at a time
        if matches!(field, Field::Name | Field::Definition | Field::TextContent) {
            return ids.len() == 1;
        }
        !field.is_location()
            || self.shows_view(ViewId::Second)
            || ids
                .iter()
                .any(|&id| ViewId::ALL.map(|view| self.in_view(id, view)) != [true, false])
    }

    /// `addView` and `removeView`; returns whether it changed.
    pub(super) fn put_in_view(&mut self, id: Id, view: ViewId, member: bool) -> bool {
        let label = self.construction.label(id).to_owned();
        let fresh = self.fresh_in_first_view.contains(&label);
        let now = !fresh && self.log.views.get(&label) & view.bit() != 0;
        if now == member && !fresh {
            return false;
        }
        self.note_change();
        self.fresh_in_first_view.remove(&label);
        self.log.set_in_view(&label, view, member, fresh);
        self.update_density_plot_membership(id, view, member);
        self.refresh_dot_plot_membership();
        self.version += 1;
        true
    }

    /// Puts objects into a view or takes them out, as one undo step (the
    /// "Location" of the dialog).
    pub fn set_in_view(&mut self, ids: &[Id], view: ViewId, member: bool) {
        self.finish_style_edits();
        let before = self.state(self.copy(&self.log));
        let mut changed = false;
        for &id in ids {
            if id.index() >= self.construction.len() {
                continue;
            }
            let label = self.construction.label(id).to_owned();
            let fresh = self.fresh_in_first_view.remove(&label);
            if self.log.set_in_view(&label, view, member, fresh) {
                self.update_density_plot_membership(id, view, member);
                if member && self.shows_view(view) {
                    self.initialise_slider_drawing(id);
                }
                changed = true;
            }
        }
        if changed {
            self.record_undo(before);
            self.refresh_dot_plot_membership();
            self.version += 1;
        }
    }

    fn update_density_plot_membership(&mut self, id: Id, view: ViewId, member: bool) {
        self.sync_density_plot_view(id);
        self.construction
            .change_density_plot_visibility(id, member.then_some(view == ViewId::Second));
    }

    /// A new object belongs to the view it was made in (the constructor of
    /// `GeoElement`).
    pub(super) fn put_new_objects_in_view(&mut self, from: usize) {
        let ids: Vec<Id> = self.construction.ids().skip(from).collect();
        self.put_in_active_view(&ids);
    }

    pub(super) fn put_in_active_view(&mut self, ids: &[Id]) {
        let first = self.views.active == ViewId::First;
        for &id in ids {
            let label = self.construction.label(id);
            if label.starts_with('\0') {
                continue;
            }
            if first {
                self.fresh_in_first_view.insert(label.to_owned());
            } else {
                self.fresh_in_first_view.remove(label);
                self.log.views.set(label, ViewId::Second.bit());
            }
        }
        self.sync_density_plot_views();
        if !first {
            self.refresh_dot_plot_membership();
        }
    }

    /// `<show ev>`: the other bits stay as the file had them.
    pub(super) fn saved_views(&self, label: &str) -> Option<i32> {
        let saved = self
            .file_object_styles
            .get(label)
            .and_then(|style| style.views);
        let views = self.log.views.get(label);
        let first = i32::from(views & ViewId::First.bit() == 0);
        let second = i32::from(views & ViewId::Second.bit() != 0) << 1;
        let all = saved.unwrap_or(0) & !3 | first | second;
        (all != 0 || saved.is_some()).then_some(all)
    }

    /// Tells the kernel which window the second view has and which loci it
    /// shows; the window calls it before it draws.
    pub fn publish_views(&mut self, second: Option<crate::interact::ViewTransform>) {
        let window = second.as_ref().map(view_window);
        self.sync_density_plot_views();
        if window.is_none() && self.construction.second_view().is_none() {
            return;
        }
        let dot_plots = self.dot_plot_membership();
        if self
            .construction
            .set_second_view_and_dot_plots(window, dot_plots)
        {
            self.settle_output_labels();
            self.version += 1;
        }
        if self.construction.has_loci() {
            let loci: Vec<_> = self
                .construction
                .ids()
                .filter(|&id| self.construction.locus(id).is_some())
                .map(|id| (id, ViewId::ALL.map(|view| self.is_member(id, view))))
                .collect();
            for (id, shown) in loci {
                self.construction.set_locus_shown(id, shown);
            }
        }
    }

    pub(super) fn sync_density_plot_views(&mut self) {
        let plots: Vec<_> = self.construction.density_plot_ids().collect();
        for id in plots {
            self.sync_density_plot_view(id);
        }
    }

    pub(super) fn sync_density_plot_view(&mut self, id: Id) {
        if self.construction.chart(id).is_some() {
            let shown = self.is_visible(id);
            let views = ViewId::ALL.map(|view| shown && self.is_member(id, view));
            self.construction.set_density_plot_views(id, views);
        }
    }

    fn dot_plot_membership(&self) -> std::collections::BTreeMap<Id, bool> {
        self.construction
            .stacked_dot_plots()
            .filter(|&id| self.is_member(id, ViewId::Second))
            .map(|id| (id, self.is_member(id, ViewId::First)))
            .collect()
    }

    fn refresh_dot_plot_membership(&mut self) {
        if let Some(window) = self.construction.second_view() {
            let dot_plots = self.dot_plot_membership();
            self.construction
                .set_second_view_and_dot_plots(Some(window), dot_plots);
        }
    }

    /// `isVisibleInEV`.
    fn is_member(&self, id: Id, view: ViewId) -> bool {
        self.shows_view(view) && self.in_view(id, view)
    }

    // undo

    /// The axes and the grid of both views now.
    pub(super) fn decors_now(&mut self) -> [(ViewId, Decor); 2] {
        ViewId::ALL.map(|view| (view, self.with_view(view, |wb| wb.decor())))
    }

    /// Gives `state` the axes and the grid of the views as they were when
    /// the last undo state was stored, where it holds none of its own.
    pub(super) fn stamp_decor(&mut self, state: &mut UndoState) {
        let kept = match self.step_decor {
            Some(kept) => kept,
            None => self.decors_now(),
        };
        for (view, decor) in kept {
            if state.decor_of(view).is_none() {
                state.set_decor_of(view, decor);
            }
        }
    }

    /// Gives a state that is stored within a script the axes and the grid
    /// that the script has left so far.
    pub(super) fn write_decor(&mut self, state: &mut UndoState) {
        for (view, decor) in self.decors_now() {
            state.set_decor_of(view, decor);
        }
    }

    /// Keeps the axes and the grid for the way back over a step that changed
    /// them.
    pub(super) fn keep_decor(
        &mut self,
        state: &mut UndoState,
        step_has: impl Fn(&Undo<UndoState>, &dyn Fn(&UndoState) -> bool) -> bool,
    ) {
        for view in ViewId::ALL {
            if step_has(&self.undo, &|step| step.decor_of(view).is_some()) {
                let decor = self.with_view(view, |wb| wb.decor());
                state.set_decor_of(view, decor);
            }
        }
    }

    /// Brings back the cameras and the decor of both views. The file of a
    /// step has only the bounds of a view whose bounds follow numbers: when
    /// they give no view, the view stays where it is.
    pub(super) fn restore_views(
        &mut self,
        view: ViewId,
        of_view: (Option<Camera>, Option<Decor>),
        of_other: (Option<Camera>, Option<Decor>),
    ) {
        for (view, (camera, decor)) in [(view, of_view), (view.other(), of_other)] {
            self.with_view(view, |wb| {
                let camera =
                    camera.filter(|_| wb.view_bounds().is_none() || wb.followed_view().is_some());
                wb.restored_view = camera.filter(|c| Some(*c) != wb.camera);
                wb.camera = camera.or(wb.camera);
                wb.restore_decor(decor);
            });
        }
    }

    // options

    pub(super) fn take_options(&mut self, options: Arc<Options>) {
        self.options = options;
        self.project_options();
    }

    /// The options of the document, seen from the view it is at.
    pub(super) fn options_at(&self) -> &Arc<Options> {
        self.views.second_options.as_ref().unwrap_or(&self.options)
    }

    fn project_options(&mut self) {
        self.views.second_options =
            (self.views.at == ViewId::Second).then(|| Arc::new(seen_from_second(&self.options)));
    }

    /// Takes options that were changed as seen from the view the document
    /// is at.
    pub(super) fn take_options_at(&mut self, options: Options) {
        let options = match self.views.at {
            ViewId::First => options,
            ViewId::Second => put_back(&self.options, options),
        };
        self.take_options(Arc::new(options));
        let options = self.options_at().clone();
        for bound in options.view_bounds(Section::View).iter().flatten() {
            self.construction.show_named_outputs(bound);
        }
        self.settle_output_labels();
    }

    // panels

    /// The panels of the window, when it is not the default one: the algebra
    /// view or another one, and to its right the first graphics view.
    pub fn arranged(&self) -> Option<&Layout> {
        self.layout().filter(|_| self.views.arranged)
    }

    pub fn panels_area(&self) -> dock::Size {
        self.views.area.unwrap_or(PANELS_AREA)
    }

    /// The area the panels share, as the window reports it.
    pub fn set_panels_area(&mut self, area: crate::geom::Rect) {
        self.views.area = Some(crate::geom::Point::new(area.width(), area.height()));
    }

    /// The layout to save with a window that shows these panels: that of the
    /// file while the default window still shows its panels.
    pub(super) fn saved_layout(
        &self,
        cas: Option<bool>,
        spreadsheet: Option<bool>,
    ) -> Option<Layout> {
        if let Some(layout) = self.arranged() {
            return Some(dock::measured(layout, self.panels_area()));
        }
        let protocol = self.protocol_settings().visible;
        let switches = [
            (dock::CAS, cas),
            (dock::SPREADSHEET, spreadsheet),
            (dock::PROTOCOL, protocol),
        ];
        let layout = self.layout()?;
        if switches
            .iter()
            .all(|&(panel, shown)| shown.is_none_or(|on| layout.is_visible(panel) == on))
        {
            return Some(layout.clone());
        }
        // the bars stay with the panels of the window
        let left = [dock::PROTOCOL, dock::SPREADSHEET, dock::CAS]
            .into_iter()
            .find(|panel| switches.contains(&(*panel, Some(true))))
            .unwrap_or(dock::ALGEBRA);
        let shown = dock::initial(Some(left), INITIAL_ALGEBRA, self.panels_area());
        (!layout.bars.is_empty()).then(|| dock::perspective::apply(Some(layout), shown))
    }

    /// The panels of the document.
    pub fn layout(&self) -> Option<&Layout> {
        self.views.layout.as_deref()
    }

    /// The style bar toggle belongs to the panel, including in the default
    /// layout (`DockPanelD.setShowStyleBar`).
    pub fn set_view_style_bar(&mut self, shown: bool) {
        self.set_panel_style_bar(self.view_at().panel(), shown);
    }

    /// Whether a panel shows its style bar.
    pub fn panel_style_bar(&self, id: i32) -> bool {
        self.layout_or_initial()
            .panel(id)
            .is_some_and(|panel| panel.style_bar)
    }

    /// Sets the style bar of one panel.
    pub fn set_panel_style_bar(&mut self, id: i32, shown: bool) {
        let mut layout = self.layout_or_initial();
        let Some(panel) = layout.panels.iter_mut().find(|panel| panel.id == id) else {
            return;
        };
        if panel.style_bar != shown {
            panel.style_bar = shown;
            self.views.layout = Some(Arc::new(layout));
            self.version += 1;
        }
    }

    /// The bounds the view follows when they are fixed
    /// (`EuclidianView.isZoomable` is false then), in xMin, yMin, xMax, yMax
    /// order.
    pub fn view_bounds(&self) -> Option<[&str; 4]> {
        self.options().view_bounds(Section::View)
    }

    /// Stores the bounds of the active view as the options dialog does
    /// (`EuclidianView.setXminObject`): they are saved only while one of
    /// them follows an object, otherwise the view is zoomable again.
    pub fn store_view_bounds(&mut self, sources: [String; 4]) {
        let dynamic = sources
            .iter()
            .any(|source| !self.construction.constant_numeric_argument(source));
        let mut options = self.options().clone();
        for (key, source) in ["xMin", "yMin", "xMax", "yMax"].into_iter().zip(sources) {
            options.set(
                Section::View,
                "coordSystem",
                None,
                key,
                dynamic.then_some(source),
            );
        }
        self.take_options_at(options);
        self.version += 1;
    }

    /// The definitions of the toolbars.
    pub fn toolbars(&self) -> &Toolbars {
        &self.views.toolbars
    }

    pub fn set_toolbars(&mut self, toolbars: Toolbars) {
        if self.views.toolbars != toolbars {
            self.views.toolbars = toolbars;
            self.version += 1;
        }
    }

    /// Counts the changes of `layout`.
    pub fn layout_changes(&self) -> u64 {
        self.views.layout_changes
    }

    /// Sets the panels of the window. The active view is one that is shown.
    pub fn set_layout(&mut self, layout: Option<Layout>) {
        let previous = ViewId::ALL.map(|view| self.shows_view(view));
        self.views.arranged = layout.is_some();
        self.views.layout = layout.map(Arc::new);
        self.views.layout_changes += 1;
        // EuclidianViewCompanion.attachView adds the existing objects
        // to the newly opened view. A panel resize adds no objects.
        for (view, was_open) in ViewId::ALL.into_iter().zip(previous) {
            if was_open || !self.shows_view(view) || self.file_object_styles.is_empty() {
                continue;
            }
            let sliders: Vec<_> = self
                .file_object_styles
                .keys()
                .filter_map(|label| self.construction.id(label))
                .filter(|&id| self.in_view(id, view) && self.has_uncoloured_slider(id))
                .collect();
            for id in sliders {
                self.initialise_slider_drawing(id);
            }
        }
        if !self.shows_view(self.views.active) {
            let other = self.views.active.other();
            if !self.set_active_view(other) {
                self.views.active = ViewId::First;
                self.turn_to(ViewId::First);
            }
        }
        self.version += 1;
    }

    /// Persists the rectangle reported by the native panel window.
    pub(crate) fn update_panel_window(&mut self, id: i32, bounds: [Option<i32>; 4]) {
        let Some(layout) = &mut self.views.layout else {
            return;
        };
        let Some(panel) = layout.panel(id) else {
            return;
        };
        let window = std::array::from_fn(|i| bounds[i].unwrap_or(panel.window[i]));
        if window != panel.window {
            if let Some(panel) = Arc::make_mut(layout)
                .panels
                .iter_mut()
                .find(|panel| panel.id == id)
            {
                panel.window = window;
                self.version += 1;
            }
        }
    }

    /// Changes the panels of the window.
    pub fn change_layout(&mut self, change: impl FnOnce(&mut Layout)) {
        if let Some(layout) = &self.views.layout {
            let mut layout = (**layout).clone();
            change(&mut layout);
            if Some(&layout) != self.layout() {
                self.set_layout(Some(layout));
            }
        }
    }

    /// Changes the bars. The panels stay those of the default window if
    /// they are.
    pub(super) fn set_layout_bars(&mut self, change: impl FnOnce(&mut Layout)) {
        let mut layout = self.layout_or_initial();
        change(&mut layout);
        if self.views.layout.is_some() || !layout.bars.is_empty() {
            self.views.layout = Some(Arc::new(layout));
        }
    }

    /// `SetPerspective` with a text. A window is needed for the dialogs the
    /// text can ask for.
    pub fn set_perspective(&mut self, code: &str) -> Result<(), String> {
        use dock::perspective::{apply, read, Request, PROPERTIES};
        match read(code) {
            Request::Panel(PROPERTIES, shown) => self.script_view.properties = Some(shown),
            Request::Panel(id, shown) => {
                let mut layout = self.layout_or_initial();
                let area = self.panels_area();
                if shown {
                    dock::show(&mut layout, id, area);
                } else {
                    dock::hide(&mut layout, id, area);
                }
                self.set_layout(Some(layout));
            }
            Request::Layout(mut asked, settings) => {
                if asked.is_visible(PROPERTIES) {
                    self.script_view.properties = Some(true);
                    dock::hide(&mut asked, PROPERTIES, self.panels_area());
                    if !asked.panels.iter().any(|panel| panel.visible) {
                        return Ok(());
                    }
                }
                let now = self.layout_or_initial();
                self.views.toolbars.apply(&asked);
                self.set_layout(Some(apply(Some(&now), asked)));
                if let Some(settings) = settings {
                    self.set_script_decor(Decor {
                        axes: settings.axes,
                        grid: settings.grid,
                    });
                }
            }
            Request::Xml => {
                let layout = geo_import::layout::read_perspective(code)
                    .map_err(|_| "the perspective cannot be read".to_owned())?;
                if let Some(layout) = layout {
                    let now = self.layout_or_initial();
                    self.views.toolbars.apply(&layout);
                    self.set_layout(Some(apply(Some(&now), layout)));
                }
            }
            Request::Toolbar => self.toolbar_dialog_asked = true,
            Request::Other => return Err("no window opens for this text".into()),
            Request::Nothing => {}
        }
        Ok(())
    }

    /// Whether a script asked for the dialog that changes the toolbar since
    /// the last call; the window opens it.
    pub fn take_toolbar_dialog_request(&mut self) -> bool {
        std::mem::take(&mut self.toolbar_dialog_asked)
    }

    fn layout_or_initial(&self) -> Layout {
        self.layout().cloned().unwrap_or_else(|| {
            let mut layout =
                dock::initial(Some(dock::ALGEBRA), INITIAL_ALGEBRA, self.panels_area());
            // A perspective without the tag of a bar hides the bar, so the
            // window's own layout has them all.
            let bars = self.bars();
            for bar in [
                crate::window::Bar::Input,
                crate::window::Bar::Toolbar,
                crate::window::Bar::Sidebar,
            ] {
                crate::window::store(&mut layout, bar, &bars);
            }
            layout
        })
    }

    // saving

    /// The views before the scripts of the open step changed them.
    pub(super) fn take_views_before(
        &mut self,
    ) -> impl Iterator<Item = (ViewId, (Camera, Option<Decor>))> {
        let (at, other) = (self.views.at, self.views.at.other());
        let here = self.script_view.take_before().map(|before| (at, before));
        let there = self.views.parked.script.take_before();
        here.into_iter().chain(there.map(|before| (other, before)))
    }

    pub(super) fn other_view_touched(&self) -> bool {
        self.views.parked.script.touched()
    }

    /// The view as it is saved: what the window reports of it, or the file.
    pub(super) fn saved_view(&self, view: ViewId) -> Option<View> {
        let side = &self.views.parked;
        let (file, camera, script) = if view == self.views.at {
            (self.file_view, self.camera, self.script_view.side())
        } else {
            (side.file_view, side.camera, &side.script)
        };
        let live = camera.zip(script.size()).map(|(camera, (width, height))| {
            let decor = script.decor().unwrap_or(Decor {
                grid: file.is_none_or(|view| view.grid),
                axes: file.is_none_or(|view| view.axes.into_iter().any(|axis| axis)),
            });
            let options = match view {
                ViewId::First => self.options.clone(),
                ViewId::Second => Arc::new(seen_from_second(&self.options)),
            };
            View {
                size: [width, height].map(|n| (n.round() as u32).max(1)),
                origin: [
                    0.5 * width - camera.cx * camera.xscale,
                    0.5 * height + camera.cy * camera.yscale,
                ],
                scale: [camera.xscale, camera.yscale],
                axes: match decor.axes {
                    true => crate::options::Plane::of(&options).shown_axes(),
                    false => [false; 2],
                },
                grid: decor.grid,
            }
        });
        live.or(file)
    }
}

/// The area the panels share before a window reports one, and the width of
/// the algebra view in it.
const PANELS_AREA: dock::Size = crate::geom::Point::new(1200.0, 800.0);
const INITIAL_ALGEBRA: f32 = 300.0;

/// Whether the default window shows the panels: the first graphics view
/// and, left of it, one other.
fn is_default(layout: &Layout) -> bool {
    if layout
        .panels
        .iter()
        .any(|panel| panel.visible && panel.in_frame)
    {
        return false;
    }
    let area = crate::geom::Rect::from_min_max(crate::geom::Point::new(0.0, 0.0), PANELS_AREA);
    let places = dock::places(layout, area);
    let [(a, at), (b, bt)] = places.panels[..] else {
        return false;
    };
    let (other, left, right) = match (a, b) {
        (dock::GRAPHICS, other) => (other, bt, at),
        (other, dock::GRAPHICS) => (other, at, bt),
        _ => return false,
    };
    other != dock::GRAPHICS_2 && left.right() <= right.left()
}

impl UndoState {
    fn decor_of(&self, view: ViewId) -> Option<Decor> {
        if view == self.view {
            self.decor
        } else {
            self.other.1
        }
    }

    fn set_decor_of(&mut self, view: ViewId, decor: Decor) {
        *if view == self.view {
            &mut self.decor
        } else {
            &mut self.other.1
        } = Some(decor);
    }

    pub(super) fn camera_of(&self, view: ViewId) -> Option<Camera> {
        if view == self.view {
            self.camera
        } else {
            self.other.0
        }
    }

    pub(super) fn set_camera_of(&mut self, view: ViewId, camera: Camera) {
        *if view == self.view {
            &mut self.camera
        } else {
            &mut self.other.0
        } = Some(camera);
    }

    /// Keeps what a view was before a step, unless the step knows it.
    pub(super) fn keep_view(&mut self, view: ViewId, camera: Camera, decor: Option<Decor>) {
        let (kept_camera, kept_decor) = if view == self.view {
            (&mut self.camera, &mut self.decor)
        } else {
            (&mut self.other.0, &mut self.other.1)
        };
        kept_camera.get_or_insert(camera);
        if let Some(decor) = decor {
            kept_decor.get_or_insert(decor);
        }
    }
}

/// The angle style of the right angle is one for all views.
const RIGHT_ANGLE: (&str, &str) = ("evSettings", "rightAngleStyle");

fn seen_from_second(options: &Options) -> Options {
    let mut out = options.clone();
    out.copy_section(options, Section::SecondView, Section::View);
    let (tag, key) = RIGHT_ANGLE;
    let style = options.get(Section::View, tag, None, key);
    out.set(Section::View, tag, None, key, style.map(str::to_owned));
    out
}

fn put_back(options: &Options, seen: Options) -> Options {
    let mut out = seen.clone();
    out.copy_section(&seen, Section::View, Section::SecondView);
    out.copy_section(options, Section::View, Section::View);
    let (tag, key) = RIGHT_ANGLE;
    let style = seen.get(Section::View, tag, None, key);
    out.set(Section::View, tag, None, key, style.map(str::to_owned));
    out
}
