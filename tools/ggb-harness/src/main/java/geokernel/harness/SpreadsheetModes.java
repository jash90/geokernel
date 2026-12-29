package geokernel.harness;

import java.lang.reflect.Proxy;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.function.BooleanSupplier;

import org.geogebra.common.euclidian.EuclidianConstants;
import org.geogebra.common.gui.view.spreadsheet.CellRangeProcessor;
import org.geogebra.common.gui.view.spreadsheet.CellRangeUtil;
import org.geogebra.common.gui.view.spreadsheet.CopyPasteCut;
import org.geogebra.common.gui.view.spreadsheet.CreateObjectModel;
import org.geogebra.common.gui.view.spreadsheet.DataImport;
import org.geogebra.common.gui.view.spreadsheet.MyTable;
import org.geogebra.common.gui.view.spreadsheet.RelativeCopy;
import org.geogebra.common.gui.view.spreadsheet.SpreadsheetContextMenu;
import org.geogebra.common.gui.view.spreadsheet.SpreadsheetModeProcessor;
import org.geogebra.common.gui.view.spreadsheet.SpreadsheetToolProcessor;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoElementSpreadsheet;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.main.App;
import org.geogebra.common.main.MyError;
import org.geogebra.common.spreadsheet.core.SelectionType;
import org.geogebra.common.spreadsheet.core.TabularRange;
import org.geogebra.common.spreadsheet.style.CellFormatInterface;
import org.geogebra.common.util.debug.Log;

/**
 * The modes of the spreadsheet toolbar and the block edits of the grid, run
 * on the shared processors of the reference without its desktop table.
 */
final class SpreadsheetModes {
    private final App app;
    private final MyTable table;
    private final CellFormatInterface format;
    private final Clipboard clipboard;
    private final CellRangeProcessor ranges;
    private SelectionType selection = SelectionType.CELLS;
    private TabularRange selected;
    private boolean copied;

    SpreadsheetModes(App app) {
        this.app = app;
        this.table = (MyTable) Proxy.newProxyInstance(MyTable.class.getClassLoader(),
                new Class<?>[] {MyTable.class}, (proxy, method, args) -> switch (method.getName()) {
                    case "getSelectionType" -> selection;
                    case "getApplication" -> app;
                    case "getFirstSelection" -> selected;
                    case "getSelectedRanges" -> List.of(selected);
                    case "getCellRangeProcessor" -> ranges();
                    case "getCopyPasteCut" -> clipboard();
                    case "getCellFormatHandler" -> format();
                    case "repaint", "selectionChanged", "setTableMode", "changeSelection" -> null;
                    case "setSelection" -> true;
                    case "hashCode" -> System.identityHashCode(proxy);
                    case "equals" -> proxy == args[0];
                    default -> throw new UnsupportedOperationException(method.getName());
                });
        this.format = app.getSpreadsheetTableModel().getCellFormat(table);
        this.clipboard = new Clipboard(app, table);
        this.ranges = new CellRangeProcessor(table, app.getSpreadsheetTableModel());
    }

    private CopyPasteCut clipboard() {
        return clipboard;
    }

    private CellRangeProcessor ranges() {
        return ranges;
    }

    private CellFormatInterface format() {
        return format;
    }

    /** Runs the action, or returns false if it is not one of these. */
    boolean apply(Map<?, ?> action) {
        String name = (String) action.get("action");
        TabularRange range = range(action);
        copied = name.equals("copy") || name.equals("cut");
        switch (name) {
            case "create" -> create(action, range);
            case "auto" -> {
                app.setMode(mode(action));
                new SpreadsheetModeProcessor(app, null)
                        .performAutoFunctionCreation(range, flag(action, "shift"));
                app.storeUndoInfo();
            }
            case "auto_target" -> {
                // MyTableD.initAutoFunction with a single selected cell, then
                // the release of the drag that selects the range.
                app.setMode(mode(action));
                var at = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel((String) action.get("at"));
                clipboard.delete(at.column, at.row, at.column, at.row);
                GeoElement target = new GeoNumeric(app.getKernel().getConstruction(), 0);
                target.setLabel((String) action.get("at"));
                ((GeoNumeric) target).setUndefined();
                if (!new SpreadsheetModeProcessor(app, null).createAutoFunctionCell(target, range)) {
                    app.setMoveMode();
                }
                app.storeUndoInfo();
            }
            case "delete" -> {
                selection = selection(action);
                stored(clipboard.delete(range.getMinColumn(), range.getMinRow(),
                        range.getMaxColumn(), range.getMaxRow()));
            }
            case "cut" -> stored(clipboard.cut(range.getMinColumn(), range.getMinRow(),
                    range.getMaxColumn(), range.getMaxRow()));
            case "copy" -> clipboard.copy(range.getMinColumn(), range.getMinRow(),
                    range.getMaxColumn(), range.getMaxRow(), false);
            case "paste" -> {
                if (action.get("input") != null) {
                    clipboard.text = (String) action.get("input");
                }
                stored(replaced(() -> clipboard.paste(range)));
            }
            case "import" -> {
                // CopyPasteCutD.pasteFromURL
                String[][] data = DataImport.parseExternalData(app, (String) action.get("input"),
                        flag(action, "csv"));
                var model = app.getSpreadsheetTableModel();
                clipboard.delete(0, 0, model.getColumnCount() - 1, model.getRowCount() - 1);
                clipboard.external(data, new TabularRange(0, 0, 0, 0));
                app.storeUndoInfo();
            }
            case "fill" -> {
                TabularRange to = range((String) action.get("at"), (String) action.get("at_end"));
                stored(replaced(() -> new RelativeCopy(app.getKernel()).doDragCopy(
                        range.getMinColumn(), range.getMinRow(), range.getMaxColumn(), range.getMaxRow(),
                        to.getMinColumn(), to.getMinRow(), to.getMaxColumn(), to.getMaxRow())));
            }
            case "insert_left" -> stored(ranges.insertColumn(
                    range.getMinColumn(), range.getMaxColumn(), true));
            case "insert_right" -> stored(ranges.insertColumn(
                    range.getMinColumn(), range.getMaxColumn(), false));
            case "insert_above" -> stored(ranges.insertRow(range.getMinRow(), range.getMaxRow(), true));
            case "insert_below" -> stored(ranges.insertRow(range.getMinRow(), range.getMaxRow(), false));
            case "delete_columns" -> {
                selection = SelectionType.COLUMNS;
                ranges.deleteColumns(range.getMinColumn(), range.getMaxColumn());
                selection = SelectionType.CELLS;
                app.storeUndoInfo();
            }
            case "delete_rows" -> {
                selection = SelectionType.ROWS;
                ranges.deleteRows(range.getMinRow(), range.getMaxRow());
                selection = SelectionType.CELLS;
                app.storeUndoInfo();
            }
            case "show_object" -> menu(range).cmdShowObject();
            case "show_label" -> menu(range).cmdShowLabel();
            case "fix" -> app.getKernel().lookupLabel((String) action.get("cell")).setFixed(true);
            default -> {
                return false;
            }
        }
        selection = SelectionType.CELLS;
        return true;
    }

    /**
     * A copy over used cells. When a reader of such a cell cannot follow, the
     * redefinition fails with an error that nothing on the way catches: it
     * ends the mouse or key event of the desktop sheet
     * (SpreadsheetMouseListenerD.mouseReleased) before its undo point. Any
     * other exception ends the copy where it is (RelativeCopy.doDragCopy):
     * AppCommon's debug logger would throw on it.
     */
    static boolean replaced(BooleanSupplier copy) {
        Log logger = Log.getLogger();
        Log.Level level = logger.getLogLevel();
        logger.setLogLevel(Log.Level.ERROR);
        try {
            return copy.getAsBoolean();
        } catch (MyError error) {
            return false;
        } finally {
            logger.setLogLevel(level);
        }
    }

    private void stored(boolean modified) {
        if (modified) {
            app.storeUndoInfo();
        }
    }

    /** The context menu of the selected cells, without its items. */
    private SpreadsheetContextMenu<Object> menu(TabularRange range) {
        selected = range;
        app.getSelectionManager().setSelectedGeos(
                CellRangeUtil.toGeoList(range, app.getSpreadsheetTableModel()));
        return new SpreadsheetContextMenu<>(table, new SpreadsheetToolProcessor(app, format)) {
            @Override public void setTitle(String title) {
                // no window
            }

            @Override public void addMenuItem(MenuCommand command, String text, boolean enabled) {
                // no window
            }

            @Override public void addCheckBoxMenuItem(MenuCommand command, String text,
                    boolean isSelected) {
                // no window
            }

            @Override public Object addSubMenu(String text, MenuCommand command) {
                return this;
            }

            @Override public void addSubMenuItem(Object menu, MenuCommand cmdString, String text,
                    boolean enabled) {
                // no window
            }
        };
    }

    /** The labels that are not cells, and the definitions of all objects. */
    void record(Map<Object, Object> step) {
        Map<String, Object> definitions = new LinkedHashMap<>();
        List<String> labels = new java.util.ArrayList<>();
        Map<String, Boolean> visible = new LinkedHashMap<>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            if (!geo.isLabelSet() || geo.isEmptySpreadsheetCell()) {
                continue;
            }
            String label = geo.getLabelSimple();
            if (!GeoElementSpreadsheet.hasSpreadsheetLabel(geo)) {
                labels.add(label);
                visible.put(label, geo.isEuclidianVisible());
            }
            if (!geo.isIndependent()) {
                definitions.put(label, geo.getDefinition(StringTemplate.defaultTemplate));
            }
        }
        step.put("labels", labels);
        step.put("definitions", definitions);
        step.put("shown", visible);
        if (copied) {
            step.put("clipboard", clipboard.text);
            copied = false;
        }
    }

    private void create(Map<?, ?> action, TabularRange range) {
        CreateObjectModel model = new CreateObjectModel(app, switch ((String) action.get("mode")) {
            case "list" -> CreateObjectModel.TYPE_LIST;
            case "matrix" -> CreateObjectModel.TYPE_MATRIX;
            case "list_of_points" -> CreateObjectModel.TYPE_LISTOFPOINTS;
            case "table_text" -> CreateObjectModel.TYPE_TABLETEXT;
            case "polyline" -> CreateObjectModel.TYPE_POLYLINE;
            default -> throw new IllegalArgumentException("unknown object type");
        }, new Options(action));
        SpreadsheetToolProcessor tools = new SpreadsheetToolProcessor(app, format);
        model.setToolProcessor(tools);
        model.setSelectedRanges(List.of(range));
        model.createNewGeo("");
        model.ok();
        model.cleanUp();
    }

    private static int mode(Map<?, ?> action) {
        return switch ((String) action.get("mode")) {
            case "sum" -> EuclidianConstants.MODE_SPREADSHEET_SUM;
            case "mean" -> EuclidianConstants.MODE_SPREADSHEET_AVERAGE;
            case "count" -> EuclidianConstants.MODE_SPREADSHEET_COUNT;
            case "min" -> EuclidianConstants.MODE_SPREADSHEET_MIN;
            case "max" -> EuclidianConstants.MODE_SPREADSHEET_MAX;
            default -> throw new IllegalArgumentException("unknown mode");
        };
    }

    private static boolean flag(Map<?, ?> action, String name) {
        return Boolean.TRUE.equals(action.get(name));
    }

    private static SelectionType selection(Map<?, ?> action) {
        return flag(action, "columns") ? SelectionType.COLUMNS : SelectionType.CELLS;
    }

    private static TabularRange range(Map<?, ?> action) {
        return action.get("cell") == null ? null
                : range((String) action.get("cell"), (String) action.get("target"));
    }

    private static TabularRange range(String first, String last) {
        var from = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(first);
        var to = last == null ? from : GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(last);
        return from == null ? null : new TabularRange(from.row, from.column, to.row, to.column);
    }

    /** The choices of the dialog. */
    private record Options(Map<?, ?> action) implements CreateObjectModel.ICreateObjectListener {
        @Override public void setName(String name) {
            // no window
        }

        @Override public boolean isVisible() {
            return true;
        }

        @Override public void setVisible(boolean value) {
            // no window
        }

        @Override public void setSortVisible(boolean isVisible) {
            // no window
        }

        @Override public boolean isCopiedByValue() {
            return flag(action, "by_value");
        }

        @Override public boolean isScannedByColumn() {
            return flag(action, "by_column");
        }

        @Override public boolean isLeftToRight() {
            return !flag(action, "right_to_left");
        }

        @Override public boolean isTranspose() {
            return flag(action, "transpose");
        }

        @Override public void updatePreview(String latex, boolean drawable) {
            // no window
        }
    }

    /** CopyPasteCutD with a string in place of the system clipboard. */
    private static final class Clipboard extends CopyPasteCut {
        private String text;

        Clipboard(App app, MyTable table) {
            super(app, table);
        }

        @Override public void copy(int column1, int row1, int column2, int row2, boolean skip) {
            text = copyStringToBuffer(column1, row1, column2, row2);
            sourceColumn1 = column1;
            sourceRow1 = row1;
            setCellBufferGeo(RelativeCopy.getValues(tableModel, column1, row1, column2, row2));
        }

        @Override public boolean paste(int column1, int row1, int column2, int row2) {
            if (isCellBuffer(text) && getCellBufferGeo() != null) {
                return pasteInternalMultiple(column1, row1, column2, row2);
            }
            return external(DataImport.parseExternalData(app, text, false),
                    new TabularRange(row1, column1, row2, column2));
        }

        boolean external(String[][] data, TabularRange destination) {
            return pasteExternalMultiple(data, destination);
        }
    }
}
