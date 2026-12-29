package geokernel.harness;

import java.lang.reflect.InvocationTargetException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;

import org.geogebra.common.euclidian.Hits;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.App;
import org.geogebra.common.plugin.EventType;
import org.geogebra.common.plugin.ScriptType;
import org.geogebra.common.util.CopyPaste;

/**
 * Records the desktop object clipboard and the selection commands: the state
 * of the document after each step of a case. {@code CopyPasteD} is compiled
 * from the GeoGebra checkout for the run.
 */
public final class ClipboardProbe {
    private ClipboardProbe() {
    }

    private static final class Probe extends HistoryApp {
        private CopyPaste copyPaste;

        Probe() {
            super(new LocalizationCommon(2));
        }

        @Override
        public CopyPaste getCopyPaste() {
            return copyPaste;
        }
    }

    public static void main(String[] args) throws Exception {
        var cases = new ArrayList<Map<String, Object>>();
        for (Object entry : (List<?>) Json.parse(Files.readString(Path.of(args[0])))) {
            cases.add(record((Map<?, ?>) entry));
        }
        var output = new LinkedHashMap<String, Object>();
        output.put("commit", args[2]);
        output.put("cases", cases);
        Files.writeString(Path.of(args[1]), Json.write(output));
    }

    private static Probe app(Object script, CopyPaste copyPaste, Map<?, ?> plane)
            throws Exception {
        var app = new Probe();
        app.copyPaste = copyPaste;
        // The choices of the page "Graphics" of the options that lock the ratio of the axes.
        var settings = app.getSettings().getEuclidian(1);
        if (plane != null && plane.get("grid") instanceof Number grid) {
            settings.setGridType(grid.intValue());
        }
        if (plane != null && plane.get("ratio") instanceof Number ratio) {
            settings.setLockedAxesRatio(ratio.doubleValue());
        }
        for (Object line : (List<?>) script) {
            run(app, line.toString(), false);
        }
        app.storeUndoInfo();
        return app;
    }

    private static void run(Probe app, String line, boolean storeUndo) throws Exception {
        if (app.evaluate(line, storeUndo) == null && !line.startsWith("Set")) {
            throw new IllegalStateException(line);
        }
    }

    private static Map<String, Object> record(Map<?, ?> spec) throws Exception {
        // The clipboard of the window, which opens several documents.
        var copyPaste = (CopyPaste) Class.forName("org.geogebra.desktop.util.CopyPasteD")
                .getDeclaredConstructor().newInstance();
        var app = app(spec.get("script"), copyPaste, (Map<?, ?>) spec.get("plane"));
        var first = app;
        Probe other = null;
        String error = null;
        var states = new ArrayList<Map<String, Object>>();
        boolean withView = ((List<?>) spec.get("steps")).stream()
                .map(step -> ((List<?>) step).get(0))
                .anyMatch(step -> step.equals("pan") || step.equals("axes"));
        // What a typed command can change apart from the objects.
        boolean look = Boolean.TRUE.equals(spec.get("look"));
        boolean opened = false;
        states.add(state(app, withView, look, opened));
        for (Object entry : (List<?>) spec.get("steps")) {
            var step = (List<?>) entry;
            var selection = app.getSelectionManager();
            String name = step.get(0).toString();
            switch (name) {
                case "select" -> {
                    selection.clearSelectedGeos(false);
                    for (Object label : step.subList(1, step.size())) {
                        selection.addSelectedGeo(geo(app, label), false, false);
                    }
                }
                case "run" -> run(app, step.get(1).toString(), true);
                case "hide" -> {
                    for (Object label : step.subList(1, step.size())) {
                        geo(app, label).setEuclidianVisible(false);
                    }
                    app.storeUndoInfo();
                }
                case "vertical" -> {
                    var point = (GeoPoint) geo(app, step.get(1));
                    var increment = app.getKernel().getAlgebraProcessor()
                            .evaluateToNumeric(step.get(2).toString(), true);
                    if (increment == null) {
                        throw new IllegalArgumentException(step.get(2).toString());
                    }
                    point.setVerticalIncrement(increment);
                    app.storeUndoInfo();
                }
                case "layer" -> {
                    geo(app, step.get(1)).setLayer(((Number) step.get(2)).intValue());
                    app.storeUndoInfo();
                }
                case "other" -> {
                    if (other == null) {
                        other = app(spec.get("other"), copyPaste, null);
                    }
                    app = other;
                }
                case "back" -> app = first;
                // GFileHandler.loadXML and AppD.loadXML initialize the undo
                // history at the end of reading the construction. With
                // opened, read the XML first, just as the test app does.
                case "opened" -> {
                    app.setXML(app.getXML(), true);
                    app.getKernel().initUndoInfo();
                    app.setSaved();
                    opened = true;
                }
                case "insert" -> {
                    if (other == null) {
                        other = app(spec.get("other"), copyPaste, null);
                    }
                    try {
                        insert(other, app, "overwrite".equals(step.get(1)));
                    } catch (InvocationTargetException e) {
                        // the document stays half changed: the case ends here
                        error = e.getCause().toString();
                    }
                }
                case "store" -> app.storeUndoInfo();
                case "undo" -> app.getKernel().undo();
                case "redo" -> app.getKernel().redo();
                case "mode" -> app.setMode(((Number) step.get(1)).intValue());
                case "tool-click" -> {
                    // a click on an object with the active tool
                    var hits = new Hits();
                    hits.add(geo(app, step.get(1)));
                    app.getActiveEuclidianView().getEuclidianController()
                            .processMode(hits, false, false, null);
                }
                case "pan" -> {
                    // `EuclidianController` at the press and the release of a drag of the view
                    var view = app.getActiveEuclidianView();
                    app.maySetCoordSystem();
                    view.setCoordSystem(view.getXZero() + 50, view.getYZero(),
                            view.getXscale(), view.getYscale());
                    app.storeUndoInfoIfSetCoordSystemOccurred();
                }
                case "axes" -> {
                    // `GuiManager.showAxesCmd`
                    app.getSettings().getEuclidian(1).setShowAxes(false, false);
                    app.storeUndoInfo();
                }
                case "scripts" -> {
                    for (Object item : step.subList(1, step.size())) {
                        var fields = (List<?>) item;
                        var script = app.createScript(ScriptType.valueOf(fields.get(2).toString()),
                                fields.get(3).toString(), false);
                        geo(app, fields.get(0)).setScript(script, event(fields.get(1).toString()));
                    }
                    app.storeUndoInfo();
                }
                case "click" -> geo(app, step.get(1)).runClickScripts(null);
                case "copy" -> CopyPaste.handleCutCopy(app, false);
                case "cut" -> CopyPaste.handleCutCopy(app, true);
                case "paste" -> app.getCopyPaste().pasteFromXML(app);
                case "duplicate" ->
                        app.getCopyPaste().duplicate(app, selection.getSelectedGeos());
                case "delete" -> app.deleteSelectedObjects(false);
                case "all" -> selection.selectAll(-1);
                case "layer-of-selection" -> selection.selectAll(selection.getSelectedLayer());
                case "invert" -> selection.invertSelection();
                case "ancestors" -> selection.selectAllPredecessors();
                case "descendants" -> selection.selectAllDescendants();
                case "show-hide" -> selection.showHideSelection();
                case "show-hide-labels" -> selection.showHideSelectionLabels();
                default -> throw new IllegalArgumentException(name);
            }
            states.add(state(app, withView, look, opened));
            if (error != null) {
                states.get(states.size() - 1).put("error", error);
                break;
            }
        }
        var result = new LinkedHashMap<String, Object>();
        result.put("id", spec.get("id"));
        result.put("script", spec.get("script"));
        if (spec.get("other") != null) {
            result.put("other", spec.get("other"));
        }
        for (String key : List.of("look", "plane")) {
            if (spec.get(key) != null) {
                result.put(key, spec.get(key));
            }
        }
        result.put("steps", spec.get("steps"));
        result.put("states", states);
        return result;
    }

    /** Inserts a document as `AppD.insertFile` does once the question is answered. */
    private static void insert(Probe from, Probe to, boolean overwrite) throws Exception {
        to.getXMLio().processXMLString(from.getAllMacrosXML(), false, true);
        Set<String> existing = to.getKernel().getConstruction().getAllLabels();
        Set<String> duplicates = from.getKernel().getConstruction()
                .getGeoSetWithCasCellsConstructionOrder().stream()
                .map(GeoElement::getLabelSimple)
                .filter(existing::contains)
                .collect(Collectors.toSet());
        to.copyPaste.getClass()
                .getMethod("insertFrom", App.class, App.class, Set.class, boolean.class)
                .invoke(to.copyPaste, from, to, duplicates, overwrite);
    }

    private static final Map<String, EventType> EVENTS = Map.of("click", EventType.CLICK,
            "update", EventType.UPDATE, "dragEnd", EventType.DRAG_END,
            "change", EventType.EDITOR_KEY_TYPED);

    private static EventType event(String name) {
        EventType type = EVENTS.get(name);
        if (type == null) {
            throw new IllegalArgumentException(name);
        }
        return type;
    }

    private static List<Object> scripts(GeoElement geo) {
        var scripts = new ArrayList<Object>();
        for (String event : List.of("click", "update", "dragEnd", "change")) {
            var script = geo.getScript(event(event));
            if (script != null) {
                scripts.add(List.of(event, script.getXMLName(), script.getInternalText()));
            }
        }
        return scripts;
    }

    private static GeoElement geo(Probe app, Object label) {
        GeoElement geo = app.getKernel().lookupLabel(label.toString());
        if (geo == null) {
            throw new IllegalArgumentException("no " + label);
        }
        return geo;
    }

    private static Map<String, Object> state(
            Probe app, boolean withView, boolean look, boolean opened) {
        var objects = new ArrayList<Object>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            var object = new LinkedHashMap<String, Object>();
            object.put("label", geo.getLabelSimple());
            object.put("type", geo.getXMLTypeString());
            object.put("visible", geo.isSetEuclidianVisible());
            object.put("label_visible", geo.isLabelVisible());
            object.put("layer", geo.getLayer());
            if (geo.getShowObjectCondition() != null) {
                object.put("conditional", geo.isEuclidianVisible());
            }
            if (geo.getColorFunction() != null) {
                var rgb = geo.getObjectColor();
                object.put("dynamic", List.of(rgb.getRed(), rgb.getGreen(), rgb.getBlue()));
            }
            if (geo instanceof GeoPoint point && point.getVerticalIncrement() != null) {
                double stepY = point.getVerticalIncrement().getDouble();
                object.put("vertical", Double.isFinite(stepY) ? stepY : "?");
            }
            if (geo instanceof GeoPoint point && geo.isDefined()) {
                object.put("x", point.getInhomX());
                object.put("y", point.getInhomY());
            } else if (geo instanceof GeoNumeric number && geo.isDefined()) {
                object.put("value", number.getValue());
            }
            if (geo instanceof GeoNumeric number && number.isIndependent()) {
                double min = number.getIntervalMin();
                double max = number.getIntervalMax();
                if (Double.isFinite(min)) {
                    object.put("min", min);
                }
                if (Double.isFinite(max)) {
                    object.put("max", max);
                }
            }
            var scripts = scripts(geo);
            if (!scripts.isEmpty()) {
                object.put("scripts", scripts);
            }
            objects.add(object);
        }
        var selected = new ArrayList<Object>();
        for (GeoElement geo : app.getSelectionManager().getSelectedGeos()) {
            if (app.getKernel().lookupLabel(geo.getLabelSimple()) == geo) {
                selected.add(geo.getLabelSimple());
            }
        }
        var result = new LinkedHashMap<String, Object>();
        result.put("objects", objects);
        result.put("selected", selected);
        result.put("mode", app.getMode());
        if (withView) {
            result.put("x_zero", app.getActiveEuclidianView().getXZero());
            result.put("axes", app.getActiveEuclidianView().getShowXaxis());
        }
        if (look) {
            var kernel = app.getKernel();
            var view = app.getActiveEuclidianView();
            result.put("step", kernel.getConstructionStep());
            result.put("undo", kernel.undoPossible());
            result.put("redo", kernel.redoPossible());
            result.put("view", List.of(view.getXZero(), view.getYZero(),
                    view.getXscale(), view.getYscale()));
            result.put("shown", List.of(view.getShowXaxis(), view.getShowYaxis(),
                    view.getShowGrid()));
        }
        if (opened) {
            result.put("saved", app.isSaved());
        }
        return result;
    }
}
