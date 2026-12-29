package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Pattern;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.kernel.Construction;
import org.geogebra.common.kernel.geos.GeoBoolean;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoLine;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.UndoRedoMode;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.main.undo.UndoManager;

/**
 * Records the outputs of the commands that lose and regain points (Roots,
 * Extremum and Intersect on an interval) while the document is edited, saved,
 * opened again, undone and redone. {@code ClipboardHistory} keeps the undo
 * states as the desktop does.
 *
 * <p>A step is a line of the input bar, {@code reopen}, {@code undo},
 * {@code redo}, {@code delete LABEL} or {@code move FROM TO} (positions in the
 * construction protocol). A state has the saved output slots of each such
 * command, every labelled object in construction order with its numbers (none
 * when it is undefined), the saved ends, step and speed of the sliders that
 * read a point, and whether the line of the step was refused.
 */
public final class SlotProbe {
    private static final Pattern COMMAND = Pattern.compile(
            "<command name=\"(?:Roots|Root|Extremum|Intersect)\"[^>]*>.*?<output ([^>]*)/>",
            Pattern.DOTALL);
    private static final Pattern SLOT = Pattern.compile("a\\d+=\"([^\"]*)\"");
    private static final Pattern INPUT = Pattern.compile("\\b(min|max|step|speed)=\"([^\"]*)\"");

    private SlotProbe() {
    }

    private static final class Probe extends AppCommon {
        Probe() {
            super(new LocalizationCommon(2), new AwtFactoryCommon(), new AppConfigDefault());
            setUndoRedoMode(UndoRedoMode.GUI);
            setUndoActive(true);
        }

        @Override
        public UndoManager getUndoManager(Construction construction) {
            try {
                return Class.forName("geokernel.harness.ClipboardHistory")
                        .asSubclass(UndoManager.class).getConstructor(Construction.class)
                        .newInstance(construction);
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException("missing desktop history", e);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        // One case and one state in each line keep the recording readable.
        var out = new StringBuilder("{\"commit\":").append(Json.writeLine(args[2]))
                .append(",\"cases\":[");
        String separator = "\n";
        for (Object entry : (List<?>) Json.parse(Files.readString(Path.of(args[0])))) {
            var spec = (Map<?, ?>) entry;
            out.append(separator).append("{\"id\":").append(Json.writeLine(spec.get("id")))
                    .append(",\"script\":").append(Json.writeLine(spec.get("script")))
                    .append(",\"steps\":").append(Json.writeLine(spec.get("steps")))
                    .append(",\"states\":[");
            try {
                String between = "\n";
                for (Map<String, Object> state : record(spec)) {
                    out.append(between).append(Json.writeLine(state));
                    between = ",\n";
                }
            } catch (RuntimeException e) {
                throw new IllegalStateException(spec.get("id").toString(), e);
            }
            out.append("]}");
            separator = ",\n";
        }
        Files.writeString(Path.of(args[1]), out.append("\n]}\n").toString());
    }

    private static List<Map<String, Object>> record(Map<?, ?> spec) throws Exception {
        var app = new Probe();
        for (Object line : (List<?>) spec.get("script")) {
            if (refused(app, line.toString(), false)) {
                throw new IllegalStateException(line.toString());
            }
        }
        app.getKernel().initUndoInfo();
        var states = new ArrayList<Map<String, Object>>();
        states.add(state(app, false));
        for (Object entry : (List<?>) spec.get("steps")) {
            String[] step = entry.toString().split(" ");
            boolean refused = false;
            switch (step[0]) {
                // GFileHandler.loadXML starts a new history behind the read.
                case "reopen" -> {
                    app.setXML(app.getXML(), true);
                    app.getKernel().initUndoInfo();
                }
                case "undo" -> app.getKernel().undo();
                case "redo" -> app.getKernel().redo();
                case "delete" -> {
                    app.getKernel().lookupLabel(step[1]).removeOrSetUndefinedIfHasFixedDescendent();
                    app.storeUndoInfo();
                }
                case "move" -> {
                    refused = !app.getKernel().getConstruction().moveInConstructionList(
                            Integer.parseInt(step[1]), Integer.parseInt(step[2]));
                    app.storeUndoInfo();
                }
                default -> refused = refused(app, entry.toString(), true);
            }
            states.add(state(app, refused));
        }
        return states;
    }

    private static boolean refused(Probe app, String line, boolean storeUndo) {
        var made = app.getKernel().getAlgebraProcessor().processAlgebraCommand(line, storeUndo);
        // A scripting command makes no object.
        return made == null && !line.matches("(SetValue|Rename|UpdateConstruction)\\(.*");
    }

    private static Map<String, Object> state(Probe app, boolean refused) {
        var result = new LinkedHashMap<String, Object>();
        var slots = new ArrayList<Object>();
        var commands = COMMAND.matcher(app.getXML());
        while (commands.find()) {
            var names = new ArrayList<Object>();
            var slot = SLOT.matcher(commands.group(1));
            while (slot.find()) {
                names.add(slot.group(1));
            }
            slots.add(names);
        }
        result.put("slots", slots);
        var objects = new ArrayList<Object>();
        var inputs = new ArrayList<Object>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            objects.add(object(geo));
            if (geo instanceof GeoNumeric number && number.isIndependent()) {
                var texts = new ArrayList<Object>();
                texts.add(geo.getLabelSimple());
                var input = INPUT.matcher(geo.getXML());
                while (input.find()) {
                    if (input.group(2).contains("(")) {
                        texts.add(input.group(1));
                        texts.add(input.group(2));
                    }
                }
                if (texts.size() > 1) {
                    inputs.add(texts);
                }
            }
        }
        result.put("objects", objects);
        if (!inputs.isEmpty()) {
            result.put("inputs", inputs);
        }
        if (refused) {
            result.put("refused", true);
        }
        return result;
    }

    /** The label and the numbers of the object, or the label alone. */
    private static List<Object> object(GeoElement geo) {
        var result = new ArrayList<Object>();
        result.add(geo.getLabelSimple());
        if (!geo.isDefined()) {
            return result;
        }
        if (geo instanceof GeoPoint point) {
            result.add(point.getInhomX());
            result.add(point.getInhomY());
        } else if (geo instanceof GeoNumeric number) {
            result.add(number.getDouble());
        } else if (geo instanceof GeoLine line) {
            result.addAll(List.of(line.getX(), line.getY(), line.getZ()));
        } else if (geo instanceof GeoBoolean bool) {
            result.add(bool.getBoolean());
        } else {
            result.add(geo.getTypeString());
        }
        return result;
    }
}
