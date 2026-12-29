package geokernel.harness;

import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.kernel.Kernel;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.View;
import org.geogebra.common.kernel.arithmetic.FunctionalNVar;
import org.geogebra.common.kernel.commands.EvalInfo;
import org.geogebra.common.kernel.geos.GeoBoolean;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.kernelND.GeoPointND;
import org.geogebra.common.main.error.ErrorHandler;
import org.geogebra.common.util.AsyncOperation;
import org.geogebra.common.util.debug.Log;

/**
 * Records what a new definition of an object does to a construction: the
 * message of a refusal, the objects in construction order with their values,
 * and the rows of the algebra view, also after undo, redo and a reopened file.
 */
public final class Redefinitions {
    private Redefinitions() {
    }

    /** The last message, as the dialog of the window shows it. */
    private static final class Messages implements ErrorHandler {
        private String last;

        @Override
        public void showError(String message) {
            if (message != null) {
                last = message;
            }
        }

        @Override
        public void showCommandError(String command, String message) {
            last = message;
        }

        @Override
        public String getCurrentCommand() {
            return null;
        }

        @Override
        public boolean onUndefinedVariables(String names, AsyncOperation<String[]> callback) {
            last = "undefined " + names;
            return false;
        }

        @Override
        public void resetError() {
            last = null;
        }
    }

    /** The nodes of {@code AlgebraTree} in the construction order of {@code SortMode.ORDER}. */
    private static final class Rows {
        private final List<GeoElement> nodes = new ArrayList<>();

        View view() {
            return (View) Proxy.newProxyInstance(View.class.getClassLoader(), new Class<?>[] {View.class},
                    (proxy, method, args) -> {
                        switch (method.getName()) {
                            case "add" -> add((GeoElement) args[0]);
                            case "remove" -> nodes.remove(args[0]);
                            case "rename", "updateAuxiliaryObject" -> {
                                nodes.remove(args[0]);
                                add((GeoElement) args[0]);
                            }
                            case "clearView" -> nodes.clear();
                            case "equals" -> {
                                return proxy == args[0];
                            }
                            case "hashCode" -> {
                                return System.identityHashCode(proxy);
                            }
                            case "toString" -> {
                                return "rows";
                            }
                            default -> {
                                // changes no node
                            }
                        }
                        Class<?> type = method.getReturnType();
                        return type == boolean.class ? (Object) false : type == int.class ? (Object) 4242 : null;
                    });
        }

        private void add(GeoElement geo) {
            if (nodes.contains(geo) || !geo.isLabelSet() || !geo.showInAlgebraView() || !geo.isSetAlgebraVisible()) {
                return;
            }
            // `AlgebraTree.getInsertPosition`
            int index = geo.getConstructionIndex();
            int left = 0;
            int right = nodes.size();
            if (right > 0 && index > nodes.get(right - 1).getConstructionIndex()) {
                left = right;
            }
            while (left < right) {
                int middle = (left + right) / 2;
                if (index > nodes.get(middle).getConstructionIndex()) {
                    left = middle + 1;
                } else {
                    right = middle;
                }
            }
            nodes.add(right, geo);
        }
    }

    private static Map<String, Object> state(Kernel kernel, Rows rows) {
        List<Object> objects = new ArrayList<>();
        for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
            Map<String, Object> object = new LinkedHashMap<>();
            object.put("label", geo.getLabelSimple());
            object.put("index", (long) geo.getConstructionIndex());
            object.put("free", geo.isIndependent());
            object.put("definition", geo.getDefinition(StringTemplate.defaultTemplate));
            try {
                object.put("value", Session.describe(geo, Session.typeOf(geo)));
            } catch (RuntimeException e) {
                object.put("value", Map.of("type", geo.getXMLTypeString(), "defined", geo.isDefined()));
            }
            objects.add(object);
        }
        List<Object> labels = new ArrayList<>();
        rows.nodes.forEach(geo -> labels.add(geo.getLabelSimple()));
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("objects", objects);
        out.put("rows", labels);
        out.put("undo", kernel.undoPossible());
        out.put("redo", kernel.redoPossible());
        return out;
    }

    private static GeoElement geo(Kernel kernel, Object label) {
        GeoElement geo = kernel.lookupLabel(label.toString());
        if (geo == null) {
            throw new IllegalArgumentException("no object " + label);
        }
        return geo;
    }

    /** {@code RedefineInputHandler.processInput} with the text that {@code DialogManagerD} starts from. */
    private static void edit(GeoElement geo, String text, Messages messages) {
        if (text.equals(geo.getRedefineString(false, true))) {
            return;
        }
        String input = text;
        if (geo instanceof FunctionalNVar function && geo.getLabelSimple() != null) {
            input = geo.getLabelSimple() + "(" + function.getVarString(StringTemplate.defaultTemplate) + ")=" + input;
        }
        geo.getKernel().getAlgebraProcessor().changeGeoElement(geo, input, true, true, messages, null);
    }

    /** Runs one step and returns the message of a refusal. */
    private static String run(HistoryApp app, List<?> step) throws Exception {
        Kernel kernel = app.getKernel();
        Messages messages = new Messages();
        switch (step.get(0).toString()) {
            // `AlgebraInputD.onEnterPressed`
            case "type" -> {
                EvalInfo info = new EvalInfo(true, true)
                        .withSliders(true)
                        .addDegree(kernel.getAngleUnitUsesDegrees())
                        .withSymbolic(true);
                kernel.getAlgebraProcessor().processAlgebraCommandNoExceptionHandling(
                        step.get(1).toString(), true, messages, info, null);
            }
            case "edit" -> edit(geo(kernel, step.get(1)), step.get(2).toString(), messages);
            case "number" -> {
                ((GeoNumeric) geo(kernel, step.get(1))).setValue(((Number) step.get(2)).doubleValue());
                geo(kernel, step.get(1)).updateCascade();
            }
            case "point" -> {
                ((GeoPointND) geo(kernel, step.get(1))).setCoords(((Number) step.get(2)).doubleValue(),
                        ((Number) step.get(3)).doubleValue(), 1);
                geo(kernel, step.get(1)).updateCascade();
            }
            case "boolean" -> {
                ((GeoBoolean) geo(kernel, step.get(1))).setValue((Boolean) step.get(2));
                geo(kernel, step.get(1)).updateCascade();
            }
            case "undo" -> kernel.undo();
            case "redo" -> kernel.redo();
            case "reopen" -> {
                app.setXML(app.getXML(), true);
                kernel.initUndoInfo();
            }
            default -> throw new IllegalArgumentException(step.toString());
        }
        return messages.last;
    }

    private static Map<String, Object> record(Map<?, ?> input) throws Exception {
        LocalizationCommon loc = new LocalizationCommon(2);
        loc.setResourceBundleControl(new Utf8Control());
        HistoryApp app = new HistoryApp(loc);
        // the logger of the headless application turns a logged exception into an error
        Log.setLogger(null);
        Kernel kernel = app.getKernel();
        kernel.initUndoInfo();
        Rows rows = new Rows();
        kernel.attach(rows.view());
        for (Object line : (List<?>) input.get("script")) {
            String message = run(app, List.of("type", line));
            if (message != null) {
                throw new IllegalStateException(input.get("id") + ": " + line + ": " + message);
            }
        }
        List<Map<String, Object>> states = new ArrayList<>();
        states.add(state(kernel, rows));
        List<Object> after = new ArrayList<>();
        after.add(states.get(0));
        for (Object step : (List<?>) input.get("steps")) {
            String message;
            try {
                message = run(app, (List<?>) step);
            } catch (IllegalArgumentException e) {
                throw e;
            } catch (RuntimeException e) {
                message = "exception " + e.getClass().getSimpleName();
            }
            Map<String, Object> state = state(kernel, rows);
            int same = states.indexOf(state);
            states.add(state);
            Map<String, Object> entry = new LinkedHashMap<>();
            if (message != null) {
                entry.put("message", message);
            }
            if (same >= 0) {
                entry.put("same", (long) same);
            } else {
                entry.putAll(state);
            }
            after.add(entry);
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("id", input.get("id"));
        out.put("script", input.get("script"));
        out.put("steps", input.get("steps"));
        out.put("states", after);
        return out;
    }

    public static void main(String[] args) throws Exception {
        Session.recordInfinity = true;
        List<?> inputs = (List<?>) Json.parse(Files.readString(Path.of(args[0])));
        List<String> lines = new ArrayList<>();
        for (Object input : inputs) {
            lines.add(Json.writeLine(record((Map<?, ?>) input)));
        }
        Files.writeString(Path.of(args[1]), "[\n" + String.join(",\n", lines) + "\n]\n", StandardCharsets.UTF_8);
    }
}
