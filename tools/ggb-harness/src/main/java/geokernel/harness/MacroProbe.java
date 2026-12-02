package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.gui.dialog.ToolCreationDialogModel;
import org.geogebra.common.gui.dialog.ToolManagerDialogModel;
import org.geogebra.common.io.XMLStringBuilder;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.kernel.Macro;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.MyError;
import org.geogebra.common.main.UndoRedoMode;
import org.geogebra.common.main.settings.config.AppConfigDefault;

/** Records custom tools: how they are made, what their commands do and what they save. */
public final class MacroProbe {
    private MacroProbe() {
    }

    private static final class Probe extends AppCommon {
        private final List<Object> shown = new ArrayList<>();

        Probe() {
            super(localization(), new AwtFactoryCommon(), new AppConfigDefault());
            setUndoRedoMode(UndoRedoMode.GUI);
            setUndoActive(true);
        }

        private static LocalizationCommon localization() {
            var loc = new LocalizationCommon(2);
            loc.setResourceBundleControl(new Utf8Control());
            return loc;
        }

        @Override
        public void showError(String message) {
            shown.add(message);
        }

        @Override
        public void showError(String message, String detail) {
            shown.add(message + ": " + detail);
        }

        @Override
        protected void showErrorDialog(String message) {
            shown.add(message);
        }
    }

    public static void main(String[] args) throws Exception {
        Session.recordInfinity = true;
        if (args[0].equals("--open")) {
            open(Path.of(args[1]));
            return;
        }
        var cases = new ArrayList<Map<String, Object>>();
        for (Object entry : (List<?>) Json.parse(Files.readString(Path.of(args[0])))) {
            var spec = (Map<?, ?>) entry;
            try {
                cases.add(record(spec));
            } catch (Exception | AssertionError error) {
                throw new IllegalStateException("case " + spec.get("id"), error);
            }
        }
        var output = new LinkedHashMap<String, Object>();
        output.put("commit", args[2]);
        output.put("cases", cases);
        Files.writeString(Path.of(args[1]), Json.write(output));
    }

    /** Opens every saved file, runs the lines beside it and writes the state. */
    private static void open(Path directory) throws Exception {
        List<Path> files;
        try (var listed = Files.list(directory)) {
            files = listed.filter(path -> path.toString().matches(".*\\.gg[bt]")).sorted().toList();
        }
        for (Path file : files) {
            var app = new Probe();
            var problems = new ArrayList<Object>();
            Map<String, Object> state;
            try (var input = Files.newInputStream(file)) {
                var io = (org.geogebra.common.jre.io.MyXMLioJre) app.getXMLio();
                io.readZipFromInputStream(input, file.toString().endsWith(".ggt"));
                if (file.toString().endsWith(".ggt")) {
                    try (var output = Files.newOutputStream(Path.of(file + ".saved"))) {
                        io.writeMacroStream(output, app.getKernel().getAllMacros());
                    }
                }
                Path lines = Path.of(file + ".txt");
                if (Files.exists(lines)) {
                    for (String line : Files.readAllLines(lines)) {
                        String problem = step(app, List.of("run", line));
                        if (problem != null) {
                            problems.add(line + ": " + problem);
                        }
                    }
                }
                state = state(app);
            } catch (Exception | AssertionError error) {
                problems.add(error.toString());
                state = new LinkedHashMap<>();
                state.put("objects", Map.of());
                state.put("tools", List.of());
            }
            problems.addAll(app.shown);
            state.put("after", 0);
            if (!problems.isEmpty()) {
                state.put("error", problems.toString());
            }
            Files.writeString(Path.of(file + ".state"), Json.write(state));
        }
    }

    private static Object run(Probe app, String line) throws Exception {
        return app.getKernel().getAlgebraProcessor().processAlgebraCommandNoExceptionHandling(
                line, false, app.getDefaultErrorHandler(), false, null);
    }

    private static List<String> strings(Object list) {
        var result = new ArrayList<String>();
        if (list != null) {
            for (Object item : (List<?>) list) {
                result.add(item.toString());
            }
        }
        return result;
    }

    /** Makes one tool and gives its saved form, or the error. */
    private static Map<String, Object> tool(Probe app, Map<?, ?> spec, List<String> earlier) {
        var result = new LinkedHashMap<String, Object>();
        for (var entry : spec.entrySet()) {
            result.put(entry.getKey().toString(), entry.getValue());
        }
        if (spec.get("xml") instanceof String xml) {
            app.shown.clear();
            boolean ok = app.addMacroXML(xml);
            result.put("accepted", ok);
            if (!app.shown.isEmpty()) {
                result.put("shown", new ArrayList<>(app.shown));
            }
            earlier.add(xml);
            return result;
        }
        try {
            // A document of its own, with the tools made before it.
            var source = new Probe();
            for (String xml : earlier) {
                if (!source.addMacroXML(xml)) {
                    throw new IllegalStateException("earlier tool");
                }
            }
            for (String line : strings(spec.get("build"))) {
                if (run(source, line) == null) {
                    throw new IllegalStateException(line);
                }
            }
            for (String label : strings(spec.get("hide"))) {
                geo(source, label).setEuclidianVisible(false);
            }
            if (spec.get("captions") instanceof Map<?, ?> captions) {
                for (var entry : captions.entrySet()) {
                    geo(source, entry.getKey()).setCaption(entry.getValue().toString());
                }
            }
            var model = new ToolCreationDialogModel(source, () -> { });
            model.initAddLists();
            result.put("offered_inputs", labels(model.getInputAddList()));
            result.put("offered_outputs", labels(model.getOutputAddList()));
            for (String label : strings(spec.get("outputs"))) {
                model.addToOutput(geo(source, label));
            }
            if (spec.get("inputs") == null) {
                model.updateInputList();
            }
            for (String label : strings(spec.get("inputs"))) {
                model.addToInput(geo(source, label));
            }
            result.put("chosen_inputs", labels(model.getInputList()));
            result.put("chosen_outputs", labels(model.getOutputList()));
            if (!model.createTool()) {
                result.put("failed", new ArrayList<>(source.shown));
                return result;
            }
            var name = spec.get("name").toString();
            var toolName = Objects.toString(spec.get("tool_name"), name);
            var made = model.getNewTool();
            made.setCommandName(name);
            made.setToolName(toolName);
            made.setToolHelp(Objects.toString(spec.get("help"), ""));
            made.setShowInToolBar(!Boolean.FALSE.equals(spec.get("show")));
            made.setIconFileName("");
            var buffer = new StringBuilder();
            made.getXML(new XMLStringBuilder(buffer));
            var xml = buffer.toString();
            result.put("needed", made.getNeededTypesString());
            result.put("text", made.toString());
            result.put("saved", xml);
            result.put("accepted", app.addMacroXML(xml));
            earlier.add(xml);
        } catch (Exception | AssertionError error) {
            result.put("failed", List.of(error.toString()));
        }
        return result;
    }

    private static List<Object> labels(GeoElement[] geos) {
        var result = new ArrayList<Object>();
        for (GeoElement geo : geos) {
            result.add(geo.getLabelSimple());
        }
        return result;
    }

    private static GeoElement geo(Probe app, Object label) {
        GeoElement geo = app.getKernel().lookupLabel(label.toString());
        if (geo == null) {
            throw new IllegalArgumentException("no " + label);
        }
        return geo;
    }

    private static Map<String, Object> record(Map<?, ?> spec) throws Exception {
        var app = new Probe();
        var earlier = new ArrayList<String>();
        var tools = new ArrayList<Object>();
        for (Object entry : (List<?>) spec.get("tools")) {
            tools.add(tool(app, (Map<?, ?>) entry, earlier));
        }
        var states = new ArrayList<Map<String, Object>>();
        app.getKernel().initUndoInfo();
        var steps = new ArrayList<Object>();
        for (String line : strings(spec.get("script"))) {
            var step = new ArrayList<Object>();
            step.add("run");
            step.add(line);
            steps.add(step);
        }
        int scripted = steps.size();
        steps.addAll(spec.get("steps") == null ? List.of() : (List<?>) spec.get("steps"));
        for (int i = 0; i < steps.size(); i++) {
            var step = (List<?>) steps.get(i);
            String problem;
            try {
                problem = step(app, step);
            } catch (IllegalArgumentException | IllegalStateException error) {
                problem = "harness: " + error.getMessage();
            }
            if (i + 1 >= scripted || problem != null) {
                var state = state(app);
                if (problem != null) {
                    state.put("error", problem);
                }
                state.put("after", i);
                states.add(state);
            }
        }
        var result = new LinkedHashMap<String, Object>();
        result.put("id", spec.get("id"));
        result.put("tools", tools);
        result.put("steps", steps);
        result.put("states", states);
        if (Boolean.TRUE.equals(spec.get("save"))) {
            result.put("macro_xml", app.getAllMacrosXML());
            result.put("xml", app.getXML());
        }
        return result;
    }

    private static String step(Probe app, List<?> step) throws Exception {
        String label = step.size() > 1 ? step.get(1).toString() : "";
        boolean undoPoint = true;
        String problem = null;
        app.shown.clear();
        switch (step.get(0).toString()) {
            case "run" -> {
                try {
                    var made = run(app, label);
                    if (made == null) {
                        problem = "no object";
                    }
                } catch (Exception | Error error) {
                    problem = error instanceof MyError my ? my.getLocalizedMessage() : error.toString();
                }
            }
            case "move" -> {
                var point = (GeoPoint) geo(app, label);
                point.setCoords(number(step.get(2)), number(step.get(3)), 1);
                point.updateCascade();
            }
            case "set" -> {
                var value = (GeoNumeric) geo(app, label);
                value.setValue(number(step.get(2)));
                value.updateCascade();
            }
            case "undefine" -> {
                geo(app, label).setUndefined();
                geo(app, label).updateCascade();
            }
            case "delete" -> geo(app, label).remove();
            case "update" -> app.getKernel().updateConstruction();
            case "undo" -> {
                app.getKernel().undo();
                undoPoint = false;
            }
            case "redo" -> {
                app.getKernel().redo();
                undoPoint = false;
            }
            case "reload" -> {
                undoPoint = false;
                String macros = app.getAllMacrosXMLOrEmpty();
                String xml = app.getXML();
                app.getKernel().removeAllMacros();
                if (!macros.isEmpty()) {
                    app.getXMLio().processXMLString(macros, true, false);
                }
                app.getXMLio().processXMLString(xml, macros.isEmpty(), false);
                app.getKernel().initUndoInfo();
            }
            case "tool-delete" -> {
                var model = new ToolManagerDialogModel(app, new ToolManagerDialogModel.ToolManagerDialogListener() {
                    @Override
                    public void removeMacroFromToolbar(int mode) {
                        // no toolbar
                    }

                    @Override
                    public void refreshCustomToolsInToolBar() {
                        // no toolbar
                    }
                });
                model.deleteTools(new ArrayList<>(List.of(macro(app, label))));
                undoPoint = false;
            }
            case "tool-rename" -> {
                if (!app.getKernel().setMacroCommandName(macro(app, label), step.get(2).toString())) {
                    problem = "the name is taken";
                }
            }
            default -> throw new IllegalArgumentException(step.toString());
        }
        if (problem == null && !app.shown.isEmpty()) {
            problem = app.shown.get(0).toString();
        }
        if (undoPoint && problem == null) {
            app.storeUndoInfo();
        }
        return problem;
    }

    private static Macro macro(Probe app, String name) {
        return Objects.requireNonNull(app.getKernel().getMacro(name), name);
    }

    private static double number(Object value) {
        return ((Number) value).doubleValue();
    }

    private static Map<String, Object> state(Probe app) {
        var objects = new LinkedHashMap<String, Object>();
        var kernel = app.getKernel();
        for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
            if (!geo.isLabelSet()) {
                continue;
            }
            var object = new LinkedHashMap<String, Object>();
            try {
                object.put("value", ExportSnapshot.describe(geo));
            } catch (Exception | AssertionError error) {
                object.put("value", Map.of("type", geo.getXMLTypeString(), "defined", geo.isDefined()));
                object.put("unrecorded", true);
            }
            object.put("visible", geo.isSetEuclidianVisible());
            object.put("caption", geo.getRawCaption());
            object.put("layer", geo.getLayer());
            object.put("free", geo.isIndependent());
            object.put("changeable", geo.isPointerChangeable());
            object.put("definition", geo.getDefinition(StringTemplate.defaultTemplate));
            var styled = new ArrayList<String>();
            for (String tag : geo.getXML().split("\n")) {
                if (tag.contains("<condition ") || tag.contains(" dynamic")) {
                    styled.add(tag.trim());
                }
            }
            if (!styled.isEmpty()) {
                object.put("styled", styled);
                object.put("shown", geo.isEuclidianVisible());
                object.put("color", geo.getObjectColor().toString());
            }
            objects.put(geo.getLabelSimple(), object);
        }
        var result = new LinkedHashMap<String, Object>();
        result.put("objects", objects);
        var names = new ArrayList<Object>();
        if (kernel.hasMacros()) {
            for (Macro macro : kernel.getAllMacros()) {
                names.add(macro.getCommandName());
            }
        }
        result.put("tools", names);
        return result;
    }
}
