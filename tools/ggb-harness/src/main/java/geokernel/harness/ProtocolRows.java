package geokernel.harness;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.gui.view.consprotocol.ConstructionProtocolView;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.kernel.Kernel;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.kernelND.GeoElementND;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.main.App;
import org.geogebra.common.util.debug.Log;

/** Records the rows of the construction protocol while a construction is built and stepped through. */
public final class ProtocolRows {
    private ProtocolRows() {
    }

    private static final class Table extends ConstructionProtocolView {
        Table(App app) {
            super(app);
            data = new ConstructionTableData(null) {
                @Override
                protected void fireTableRowsInserted(int first, int last) {
                    // no table model listens
                }

                @Override
                protected void fireTableRowsDeleted(int first, int last) {
                    // no table model listens
                }

                @Override
                protected void fireTableRowsUpdated(int first, int last) {
                    // no table model listens
                }
            };
        }
    }

    private static Map<String, Object> snapshot(Kernel kernel) {
        Table fresh = new Table(kernel.getApplication());
        fresh.getData().initView();
        List<Object> rows = new ArrayList<>();
        for (ConstructionProtocolView.RowData row : fresh.getData().getrowList()) {
            GeoElement geo = row.getGeo();
            Map<String, Object> entry = new LinkedHashMap<>();
            entry.put("label", geo.getLabelSimple());
            entry.put("number", (long) row.getIndex());
            entry.put("index", (long) geo.getConstructionIndex());
            entry.put("min", (long) geo.getMinConstructionIndex());
            entry.put("max", (long) geo.getMaxConstructionIndex());
            entry.put("definition", geo.getParentAlgorithm() == null ? ""
                    : geo.getParentAlgorithm().getDefinition(StringTemplate.defaultTemplate));
            entry.put("breakpoint", geo.isConsProtocolBreakpoint());
            rows.add(entry);
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("step", (long) kernel.getConstructionStep());
        out.put("last", (long) kernel.getLastConstructionStep());
        out.put("current", (long) fresh.getData().getCurrentStepNumber());
        out.put("count", (long) fresh.getData().getLastStepNumber());
        out.put("rows", rows);
        return out;
    }

    private static Object run(App app, Table live, Map<?, ?> action) {
        Kernel kernel = app.getKernel();
        String kind = (String) action.get("do");
        String label = (String) action.get("label");
        GeoElement geo = label == null ? null : find(kernel, label);
        switch (kind) {
            case "exec" -> {
                try {
                    GeoElementND[] out = kernel.getAlgebraProcessor()
                            .processAlgebraCommandNoExceptionHandling((String) action.get("line"),
                                    false, app.getDefaultErrorHandler(), false, null);
                    app.storeUndoInfo();
                    return out == null ? "refused" : "done";
                } catch (Exception e) {
                    return "refused";
                }
            }
            case "first" -> live.firstStep();
            case "next" -> live.nextStep();
            case "previous" -> live.previousStep();
            case "last" -> live.lastStep();
            case "step" -> live.setConstructionStep(((Long) action.get("to")).intValue());
            case "row" -> live.getData().setConstructionStepForRow(((Long) action.get("to")).intValue());
            case "breakpoint" -> geo.setConsProtocolBreakpoint((Boolean) action.get("on"));
            case "only_breakpoints" -> {
                kernel.getConstruction().setShowOnlyBreakpoints((Boolean) action.get("on"));
                live.getData().initView();
            }
            case "move" -> {
                boolean moved = kernel.moveInConstructionList(geo.getConstructionIndex(),
                        ((Long) action.get("to")).intValue());
                if (moved) {
                    app.storeUndoInfo();
                }
                live.getData().initView();
                return moved ? "moved" : "refused";
            }
            case "delete" -> {
                geo.remove();
                app.storeUndoInfo();
            }
            case "open" -> {
                app.setXML((String) action.get("xml"), true);
                List<Object> columns = new ArrayList<>();
                for (boolean shown : app.getSettings().getConstructionProtocol().getColsVisibility()) {
                    columns.add(shown);
                }
                Map<String, Object> settings = new LinkedHashMap<>();
                settings.put("columns", columns);
                settings.put("only_breakpoints", kernel.getConstruction().showOnlyBreakpoints());
                return settings;
            }
            case "undo" -> kernel.undo();
            case "redo" -> kernel.redo();
            default -> throw new IllegalArgumentException(kind);
        }
        return "done";
    }

    /** Finds an object even when the step hides it. */
    private static GeoElement find(Kernel kernel, String label) {
        for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
            if (label.equals(geo.getLabelSimple())) {
                return geo;
            }
        }
        throw new IllegalArgumentException("no object " + label);
    }

    public static void main(String[] args) throws Exception {
        Log.setLogger(null);
        List<?> inputs = (List<?>) Json.parse(Files.readString(Path.of(args[0])));
        List<Object> recorded = new ArrayList<>();
        for (Object value : inputs) {
            Map<?, ?> input = (Map<?, ?>) value;
            LocalizationCommon loc = new LocalizationCommon(2);
            loc.setResourceBundleControl(new Utf8Control());
            AppCommon app = new AppCommon(loc, new AwtFactoryCommon(), new AppConfigDefault());
            app.getKernel().setUndoActive(true);
            app.getKernel().initUndoInfo();
            Table live = new Table(app);
            live.getData().attachView();
            List<Object> steps = new ArrayList<>();
            for (Object action : (List<?>) input.get("actions")) {
                Object result = run(app, live, (Map<?, ?>) action);
                Map<String, Object> step = new LinkedHashMap<>();
                step.put("action", action);
                step.put("result", result);
                step.put("after", snapshot(app.getKernel()));
                steps.add(step);
            }
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("id", input.get("id"));
            out.put("steps", steps);
            recorded.add(out);
        }
        Files.writeString(Path.of(args[1]), Json.write(recorded) + "\n", StandardCharsets.UTF_8);
    }
}
