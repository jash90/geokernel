package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.UndoRedoMode;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.util.CopyPaste;

/**
 * Records the desktop object clipboard and the selection commands: the state
 * of the document after each step of a case. {@code CopyPasteD} is compiled
 * from the GeoGebra checkout for the run.
 */
public final class ClipboardProbe {
    private ClipboardProbe() {
    }

    private static final class Probe extends AppCommon {
        private CopyPaste copyPaste;

        Probe() {
            super(new LocalizationCommon(2), new AwtFactoryCommon(), new AppConfigDefault());
            setUndoRedoMode(UndoRedoMode.GUI);
            setUndoActive(true);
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

    private static Probe app(Object script, CopyPaste copyPaste) throws Exception {
        var app = new Probe();
        app.copyPaste = copyPaste;
        for (Object line : (List<?>) script) {
            run(app, line.toString());
        }
        app.storeUndoInfo();
        return app;
    }

    private static void run(Probe app, String line) throws Exception {
        var made = app.getKernel().getAlgebraProcessor()
                .processAlgebraCommandNoExceptionHandling(line, false,
                        app.getDefaultErrorHandler(), false, null);
        if (made == null && !line.startsWith("Set")) {
            throw new IllegalStateException(line);
        }
    }

    private static Map<String, Object> record(Map<?, ?> spec) throws Exception {
        // The clipboard of the window, which opens several documents.
        var copyPaste = (CopyPaste) Class.forName("org.geogebra.desktop.util.CopyPasteD")
                .getDeclaredConstructor().newInstance();
        var app = app(spec.get("script"), copyPaste);
        var first = app;
        Probe other = null;
        var states = new ArrayList<Map<String, Object>>();
        states.add(state(app));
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
                case "run" -> {
                    run(app, step.get(1).toString());
                    app.storeUndoInfo();
                }
                case "hide" -> {
                    for (Object label : step.subList(1, step.size())) {
                        geo(app, label).setEuclidianVisible(false);
                    }
                    app.storeUndoInfo();
                }
                case "layer" -> {
                    geo(app, step.get(1)).setLayer(((Number) step.get(2)).intValue());
                    app.storeUndoInfo();
                }
                case "other" -> {
                    if (other == null) {
                        other = app(spec.get("other"), copyPaste);
                    }
                    app = other;
                }
                case "back" -> app = first;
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
            states.add(state(app));
        }
        var result = new LinkedHashMap<String, Object>();
        result.put("id", spec.get("id"));
        result.put("script", spec.get("script"));
        if (spec.get("other") != null) {
            result.put("other", spec.get("other"));
        }
        result.put("steps", spec.get("steps"));
        result.put("states", states);
        return result;
    }

    private static GeoElement geo(Probe app, Object label) {
        GeoElement geo = app.getKernel().lookupLabel(label.toString());
        if (geo == null) {
            throw new IllegalArgumentException("no " + label);
        }
        return geo;
    }

    private static Map<String, Object> state(Probe app) {
        var objects = new ArrayList<Object>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            var object = new LinkedHashMap<String, Object>();
            object.put("label", geo.getLabelSimple());
            object.put("type", geo.getXMLTypeString());
            object.put("visible", geo.isSetEuclidianVisible());
            object.put("label_visible", geo.isLabelVisible());
            object.put("layer", geo.getLayer());
            if (geo instanceof GeoPoint point && geo.isDefined()) {
                object.put("x", point.getInhomX());
                object.put("y", point.getInhomY());
            } else if (geo instanceof GeoNumeric number && geo.isDefined()) {
                object.put("value", number.getValue());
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
        return result;
    }
}
