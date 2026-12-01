package geokernel.harness;

import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.App;
import org.geogebra.common.main.SpreadsheetTraceManager;
import org.geogebra.common.util.SpreadsheetTraceSettings;

/** Tracing to the spreadsheet, as the trace dialog and a drag drive it. */
final class SpreadsheetTraces {
    private final App app;
    private final SpreadsheetTraceManager traces;

    SpreadsheetTraces(App app) {
        this.app = app;
        // Only the full window writes the traces into its file and undo states.
        app.enableUseFullGui();
        // The table model is the view that traces.
        app.getSpreadsheetTableModel();
        this.traces = app.getTraceManager();
    }

    /** Runs the action, or returns false if it is not one of these. */
    boolean apply(Map<?, ?> action) {
        GeoElement geo = action.get("object") == null ? null
                : app.getKernel().lookupLabel((String) action.get("object"));
        switch ((String) action.get("action")) {
            case "trace" -> {
                // TraceDialog.addTrace
                SpreadsheetTraceSettings t = geo.getTraceSettings();
                if (action.get("start_column") instanceof Number column) {
                    t.traceColumn1 = column.intValue() - 1;
                    t.traceRow1 = ((Number) action.get("start_row")).intValue() - 1;
                }
                traces.addSpreadsheetTraceGeo(geo);
                app.storeUndoInfo();
            }
            case "trace_option" -> {
                option(geo, (String) action.get("mode"), action.get("value"));
                app.storeUndoInfo();
            }
            case "trace_erase" -> {
                traces.clearGeoTrace(geo);
                app.storeUndoInfo();
            }
            case "trace_remove" -> {
                traces.removeSpreadsheetTraceGeo(geo);
                geo.setTraceSettings(null);
                app.storeUndoInfo();
            }
            case "trace_pause" -> {
                traces.pauseAllTraces(Boolean.TRUE.equals(action.get("value")));
                app.storeUndoInfo();
            }
            case "trace_move" -> {
                for (Object sample : (List<?>) action.get("samples")) {
                    move(geo, (List<?>) sample);
                }
                // The release, EuclidianController.processReleaseForMovedGeoPoint.
                traces.setNeedsColumnReset(geo, true);
                app.storeUndoInfo();
            }
            case "trace_animate" -> {
                // Frames: no release and no undo step.
                for (Object sample : (List<?>) action.get("samples")) {
                    move(geo, (List<?>) sample);
                }
            }
            default -> {
                return false;
            }
        }
        return true;
    }

    private static void move(GeoElement geo, List<?> sample) {
        double x = ((Number) sample.get(0)).doubleValue();
        if (geo instanceof GeoPoint point) {
            point.setCoords(x, ((Number) sample.get(1)).doubleValue(), 1);
        } else {
            ((GeoNumeric) geo).setValue(x);
        }
        geo.updateCascade();
    }

    // TraceDialog.doActionPerformed and doTextFieldActionPerformed
    private void option(GeoElement geo, String name, Object value) {
        SpreadsheetTraceSettings t = geo.getTraceSettings();
        boolean on = Boolean.TRUE.equals(value);
        switch (name) {
            case "column_reset" -> t.doColumnReset = on;
            case "row_limit" -> t.doRowLimit = on;
            case "show_label" -> t.showLabel = on;
            case "trace_list" -> t.showTraceList = on;
            case "copy" -> t.doTraceGeoCopy = on;
            case "start_row" -> {
                traces.clearGeoTraceColumns(geo);
                t.traceRow1 = ((Number) value).intValue() - 1;
            }
            case "rows" -> t.numRows = ((Number) value).intValue();
            default -> throw new IllegalArgumentException("unknown trace option " + name);
        }
        traces.updateTraceSettings(geo);
    }

    void record(Map<Object, Object> step) {
        Map<String, Object> all = new TreeMap<>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            if (geo.isLabelSet() && geo.getSpreadsheetTrace()) {
                SpreadsheetTraceSettings t = geo.getTraceSettings();
                Map<String, Object> settings = new LinkedHashMap<>();
                settings.put("column1", t.traceColumn1);
                settings.put("column2", t.traceColumn2);
                settings.put("row1", t.traceRow1);
                settings.put("row2", t.traceRow2);
                settings.put("tracing_row", t.tracingRow);
                settings.put("rows", t.numRows);
                settings.put("header", t.headerOffset);
                settings.put("column_reset", t.doColumnReset);
                settings.put("row_limit", t.doRowLimit);
                settings.put("show_label", t.showLabel);
                settings.put("trace_list", t.showTraceList);
                settings.put("copy", t.doTraceGeoCopy);
                settings.put("pause", t.pause);
                all.put(geo.getLabelSimple(), settings);
            }
        }
        step.put("traces", all);
    }
}
