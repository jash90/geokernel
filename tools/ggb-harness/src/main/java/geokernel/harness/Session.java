package geokernel.harness;

import java.awt.GraphicsEnvironment;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.HashSet;
import java.util.List;
import java.util.TreeSet;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.function.Supplier;
import javax.imageio.ImageIO;

import org.geogebra.common.cas.view.CASCellProcessor;
import org.geogebra.common.cas.view.CASInputHandler;
import org.geogebra.common.cas.view.CASTable;
import org.geogebra.common.cas.view.CASTableCellEditor;
import org.geogebra.common.cas.view.CASView;
import org.geogebra.common.awt.GColor;
import org.geogebra.common.io.XMLStringBuilder;
import org.geogebra.common.io.layout.DockPanelData;
import org.geogebra.common.plugin.Event;
import org.geogebra.common.plugin.EventType;
import org.geogebra.common.plugin.ScriptType;
import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.gui.view.data.DataAnalysisModel;
import org.geogebra.common.gui.view.data.DataItem;
import org.geogebra.common.gui.view.data.DataSource;
import org.geogebra.common.gui.view.data.DataVariable.GroupType;
import org.geogebra.common.gui.view.data.StatTableModel;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.kernel.RelationNumerical;
import org.geogebra.common.kernel.Construction;
import org.geogebra.common.kernel.Kernel;
import org.geogebra.common.kernel.advanced.AlgoLeftRightSide;
import org.geogebra.common.kernel.algos.AlgoListElement;
import org.geogebra.common.kernel.algos.AlgoAttachCopyToView;
import org.geogebra.common.kernel.algos.AlgoConicPartCircle;
import org.geogebra.common.kernel.algos.AlgoConicPartCircumcircle;
import org.geogebra.common.kernel.algos.AlgoConicPartConicPoints;
import org.geogebra.common.kernel.MyPoint;
import org.geogebra.common.kernel.algos.AlgoElement;
import org.geogebra.common.kernel.algos.AlgoIntersectCurveCurve;
import org.geogebra.common.kernel.algos.AlgoIntersectLineCurve;
import org.geogebra.common.kernel.algos.AlgoIntersectLinePolyLine;
import org.geogebra.common.kernel.algos.AlgoIntersectPolyLines;
import org.geogebra.common.kernel.algos.AlgoJoinPointsRay;
import org.geogebra.common.kernel.algos.AlgoPointsFromList;
import org.geogebra.common.kernel.algos.AlgoPointOnPath;
import org.geogebra.common.kernel.algos.AlgoPointInRegion;
import org.geogebra.common.kernel.algos.AlgoRayPointVector;
import org.geogebra.common.kernel.algos.AlgoRoots;
import org.geogebra.common.kernel.algos.AlgoSemicircle;
import org.geogebra.common.kernel.algos.AlgoVertexIneq;
import org.geogebra.common.kernel.commands.AlgebraProcessor;
import org.geogebra.common.kernel.geos.GeoCasCell;
import org.geogebra.common.kernel.geos.GeoConic;
import org.geogebra.common.kernel.geos.GeoConicPart;
import org.geogebra.common.kernel.geos.GeoCurveCartesian;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoElementSpreadsheet;
import org.geogebra.common.gui.view.spreadsheet.RelativeCopy;
import org.geogebra.common.spreadsheet.kernel.KernelTabularDataAdapter;
import org.geogebra.common.spreadsheet.core.TabularRange;
import org.geogebra.common.kernel.geos.GeoFunction;
import org.geogebra.common.kernel.geos.GeoFunctionNVar;
import org.geogebra.common.kernel.geos.GeoImage;
import org.geogebra.common.kernel.geos.GeoText;
import org.geogebra.common.kernel.geos.GeoTurtle;
import org.geogebra.common.kernel.geos.AbsoluteScreenLocateable;
import org.geogebra.common.kernel.geos.GeoInputBox;
import org.geogebra.common.kernel.geos.inputbox.EditorContent;
import org.geogebra.common.kernel.geos.GeoLine;
import org.geogebra.common.kernel.geos.LimitedPath;
import org.geogebra.common.kernel.geos.GeoList;
import org.geogebra.common.kernel.geos.GeoLocus;
import org.geogebra.common.kernel.geos.GeoLocusStroke;
import org.geogebra.common.kernel.geos.GeoBoolean;
import org.geogebra.common.kernel.geos.GeoButton;
import org.geogebra.common.kernel.geos.GeoAngle;
import org.geogebra.common.kernel.statistics.GeoPieChart;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.statistics.Regression;
import org.geogebra.common.kernel.statistics.Statistic;
import org.geogebra.common.kernel.arithmetic.NumberValue;
import org.geogebra.common.kernel.geos.Animatable;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.kernel.geos.GeoPolyLine;
import org.geogebra.common.kernel.geos.GeoPolygon;
import org.geogebra.common.kernel.geos.GeoRay;
import org.geogebra.common.kernel.geos.GeoSegment;
import org.geogebra.common.kernel.geos.GeoVector;
import org.geogebra.common.kernel.geos.GeoCurveCartesian;
import org.geogebra.common.kernel.implicit.GeoImplicitCurve;
import org.geogebra.common.kernel.implicit.AlgoIntersectImplicitpolyParametric;
import org.geogebra.common.kernel.implicit.AlgoIntersectImplicitpolyPolyLine;
import org.geogebra.common.kernel.implicit.AlgoIntersectImplicitPolynomials;
import org.geogebra.common.kernel.implicit.AlgoTangentImplicitpoly;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.kernelND.GeoConicND;
import org.geogebra.common.kernel.kernelND.GeoConicNDConstants;
import org.geogebra.common.kernel.kernelND.GeoElementND;
import org.geogebra.common.kernel.kernelND.GeoPointND;
import org.geogebra.common.kernel.matrix.Coords;
import org.geogebra.common.main.App;
import org.geogebra.common.main.error.ErrorHandler;
import org.geogebra.common.util.debug.Log;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.main.undo.UndoManager;
import org.geogebra.common.util.AsyncOperation;
import org.geogebra.common.util.StringUtil;

/**
 * One fresh headless GeoGebra app (Classic configuration) that runs script
 * lines, applies steps and records snapshots in the golden-data format.
 * Every surprise (an unexpected label, class or conic type) is an error.
 */
final class Session {

    private final Map<String, BufferedImage> fixtureImages = new LinkedHashMap<>();

    private static final Pattern LINE =
            Pattern.compile("^(\\p{L}[\\p{L}0-9']*(?:_(?:\\{[A-Za-z0-9]+\\}|[A-Za-z0-9]))?)"
                    + "(\\(\\p{L}[A-Za-z0-9]*(?:, *\\p{L}[A-Za-z0-9]*)*\\))? = (.+)$");
    /** `label: definition`, where a comparison or equation belongs to the definition. */
    private static final Pattern EQUATION =
            Pattern.compile("^(\\p{L}+(?:_\\{[A-Za-z0-9]+\\})?): (.+)$");
    /** A scripting command line, which assigns nothing. */
    private static final Pattern SCRIPTING =
            Pattern.compile("^(SetConstructionStep|ZoomIn|ZoomOut|SetActiveView)"
                    + "(?:\\([A-Za-z0-9_{}',.^/ ()+*-]*\\))?$");
    /** A label as the script lines write it, to find the objects an expression reads. */
    private static final Pattern LABEL = Pattern.compile("\\p{L}+(?:_\\{[A-Za-z0-9]+\\})?");
    /** Where a function is sampled, in this order (see golden/SCHEMA.md). */
    static final double[] SAMPLES = {-8, -4, -2, -1, -0.5, 0, 0.5, 1, 2, 4, 8};
    /**
     * The window of the graphics view a locus is sampled in: xmin, xmax,
     * ymin, ymax and the pixels per unit on both axes. A locus depends on it
     * (see golden/SCHEMA.md), so the harness checks that GeoGebra still uses
     * it whenever it records one.
     */
    static final double[] LOCUS_VIEW = {-4.3, 11.700000000000001, -5.7, 6.3, 50, 50};
    private static final Pattern NUMBER = Pattern.compile("^-?\\d+(\\.\\d+)?$");
    private static final Pattern POINT =
            Pattern.compile("^\\(-?\\d+(\\.\\d+)?, -?\\d+(\\.\\d+)?\\)$");
    private static final Pattern CALL = Pattern.compile(
            "(?<![A-Za-z0-9_])([A-Z][A-Za-z0-9]*|mean|mad|stdevp?|mod|div|gcd|lcm|max|min)\\s*\\(");
    /**
     * Capitalized names of the parser's function table, and `nCr` and `nPr`
     * in any case (the command of that name makes the same operation).
     * Unlike a command, an operation of constants is an independent number
     * (`Dirac(0)`).
     */
    private static final Set<String> OPERATIONS =
            Set.of("Dirac", "Heaviside", "LambertW", "NRoot", "atan2d", "arctan2d");
    private static final Pattern COMMAND = Pattern.compile("^([A-Za-z]+)\\[?\\(.*\\)$");
    /** The variable `x` of a function: not part of a longer name, not a call. */
    private static final Pattern VARIABLE_X = Pattern.compile("(?<![A-Za-z0-9_])x(?![A-Za-z0-9_(])");

    private final AppCommon app;
    private final Kernel kernel;
    private final AlgebraProcessor processor;
    /**
     * Scripted objects by label. GeoGebra gives an object that is undefined
     * when it is created no label until it becomes defined, so snapshots hold
     * on to the objects themselves instead of looking labels up.
     */
    private final Map<String, GeoElement> objects = new LinkedHashMap<>();
    /** Labels of objects a command made besides its output (a `SlowPlot` slider). */
    private final Set<String> generated = new HashSet<>();
    private final Map<String, List<GeoElement>> relations = new LinkedHashMap<>();
    /**
     * The scripted objects recorded as general conics (type `conic`): those
     * made by `Conic`, `Ellipse`, `Hyperbola` or `Parabola`, and the images
     * of such objects under a transformation. Every other `GeoConic` is a
     * `circle`.
     */
    private final Set<GeoElement> namedMultivariate = Collections.newSetFromMap(new IdentityHashMap<>());
    private final Set<GeoElement> solutionSets = Collections.newSetFromMap(new IdentityHashMap<>());
    private final Set<GeoElement> circles = Collections.newSetFromMap(new IdentityHashMap<>());
    private final Set<GeoElement> conics = Collections.newSetFromMap(new IdentityHashMap<>());
    private final boolean trackBoundaryGrowth;
    private final boolean trackPointListGrowth;
    private final boolean trackRootGrowth;
    /** The errors the scripts of a step report (`App.getDefaultErrorHandler`). */
    private final ScriptErrors scriptErrors = new ScriptErrors();
    /** Whether a step attached a script; objects a script makes are recorded then. */
    private boolean scripted;
    private final Map<AlgoElement, String> growingPoints = new LinkedHashMap<>();
    private double[] locusView = LOCUS_VIEW;

    Session() {
        this(false, false, false);
    }

    Session(boolean trackBoundaryGrowth, boolean trackPointListGrowth, boolean trackRootGrowth) {
        this.trackBoundaryGrowth = trackBoundaryGrowth;
        this.trackPointListGrowth = trackPointListGrowth;
        this.trackRootGrowth = trackRootGrowth;
        LocalizationCommon loc = new LocalizationCommon(2);
        loc.setResourceBundleControl(new Utf8Control());
        app = new AppCommon(loc, new AwtFactoryCommon(), new AppConfigDefault()) {
            @Override
            public ErrorHandler getDefaultErrorHandler() {
                return scriptErrors;
            }

            @Override
            public UndoManager getUndoManager(Construction construction) {
                return Boolean.getBoolean("ggbHarness.desktopHistory")
                        ? HistoryApp.desktopHistory(construction)
                        : super.getUndoManager(construction);
            }
        };
        GiacOracle.configure(app);
        kernel = app.getKernel();
        processor = kernel.getAlgebraProcessor();
    }

    Kernel kernel() {
        return kernel;
    }

    Map<String, Object> casCell(String input) {
        GeoCasCell cell = new GeoCasCell(kernel.getConstruction());
        evaluateCasCell(cell, input, true);
        return casCellSnapshot(cell, input);
    }

    private void evaluateCasCell(GeoCasCell cell, String input, boolean last) {
        String oldXml = app.getXML();
        String fixed = new CASCellProcessor(app.getLocalization()).fixInputErrors(input);
        cell.setInput(fixed);
        cell.setProcessingInformation("", fixed, "");
        cell.setEvalCommand("Evaluate");
        processor.processCasCell(cell, last, oldXml);
    }

    List<Object> casView(List<?> actions) {
        boolean undo = actions.stream().anyMatch(value ->
                "undo".equals(((Map<?, ?>) value).get("action")));
        if (undo) {
            kernel.setUndoActive(true);
            kernel.initUndoInfo();
        }
        List<Object> steps = new ArrayList<>();
        for (Object value : actions) {
            Map<?, ?> action = (Map<?, ?>) value;
            String kind = (String) action.get("action");
            int row = Math.toIntExact((Long) action.get("row"));
            String input = (String) action.get("input");
            Construction construction = kernel.getConstruction();
            GeoCasCell cell = construction.getCasCell(row - 1);
            Map<Object, Object> step = new LinkedHashMap<>(action);
            switch (kind) {
                case "undo", "redo":
                    restoreStep(kind);
                    break;
                case "load":
                    String cells = (String) action.get("xml");
                    if (action.get("repeat") instanceof Long repeat) {
                        cells = cells.repeat(Math.toIntExact(repeat));
                    }
                    String xml = app.getXML().replace("</construction>", cells + "</construction>");
                    try {
                        app.getXMLio().processXMLString(xml, true, false);
                    } catch (org.geogebra.common.io.XMLParseException error) {
                        throw new IllegalStateException(error);
                    }
                    break;
                case "visibility":
                    DockPanelData panel = new DockPanelData(App.VIEW_CAS, null,
                            (Boolean) action.get("visible"), false, false,
                            new AwtFactoryCommon().newRectangle(0, 0, 640, 480), "3", 300);
                    XMLStringBuilder viewXml = new XMLStringBuilder();
                    panel.getXml(viewXml);
                    step.put("view_xml", viewXml.toString().trim());
                    break;
                case "enter", "static_edit":
                    processCasViewInput(row - 1, input == null ? "" : input);
                    break;
                case "evaluate":
                    if (row < 1 || cell != null || row > 1 && construction.getCasCell(row - 2) == null) {
                        throw new IllegalArgumentException("evaluate must append a row");
                    }
                    evaluateCasCell(new GeoCasCell(construction), input, true);
                    break;
                case "edit":
                    evaluateCasCell(java.util.Objects.requireNonNull(cell), input,
                            construction.getCasCell(row) == null);
                    break;
                case "delete":
                    java.util.Objects.requireNonNull(cell).remove();
                    construction.updateCasCells();
                    break;
                default:
                    throw new IllegalArgumentException("unknown CAS view action: " + kind);
            }
            if (undo && ("evaluate".equals(kind) || "edit".equals(kind) || "delete".equals(kind))) {
                kernel.storeUndoInfo();
            }
            step.put("rows", casRows(kernel.getConstruction()));
            steps.add(step);
        }
        return steps;
    }

    /** Binds the reference's input controller to the selected cell without a GUI. */
    private void processCasViewInput(int selected, String input) {
        Construction construction = kernel.getConstruction();
        GeoCasCell existing = construction.getCasCell(selected);
        GeoCasCell cell = existing == null ? new GeoCasCell(construction) : existing;
        CASTableCellEditor editor = (CASTableCellEditor) java.lang.reflect.Proxy.newProxyInstance(
                CASTableCellEditor.class.getClassLoader(), new Class<?>[] { CASTableCellEditor.class },
                (proxy, method, args) -> switch (method.getName()) {
                    case "getInput" -> input;
                    case "getInputSelectedText" -> "";
                    case "getInputSelectionStart", "getInputSelectionEnd" -> 0;
                    case "setInputSelectionStart", "setInputSelectionEnd" -> null;
                    default -> throw new UnsupportedOperationException(method.getName());
                });
        int count = casRows(construction).size();
        CASTable table = (CASTable) java.lang.reflect.Proxy.newProxyInstance(
                CASTable.class.getClassLoader(), new Class<?>[] { CASTable.class },
                (proxy, method, args) -> switch (method.getName()) {
                    case "getSelectedRow" -> selected;
                    case "getSelectedRows" -> new int[] { selected };
                    case "getEditor" -> editor;
                    case "getGeoCasCell" -> (Integer) args[0] == selected
                            ? cell : construction.getCasCell((Integer) args[0]);
                    case "getRowCount" -> count + 1;
                    case "getApplication" -> app;
                    case "startEditingRow", "stopEditing" -> null;
                    case "keepEditing" -> false;
                    default -> throw new UnsupportedOperationException(method.getName());
                });
        CASView view = new CASView(kernel) {
            @Override public App getApp() { return app; }
            @Override public CASTable getConsoleTable() { return table; }
            @Override public void repaintView() { }
            @Override public boolean suggestRepaint() { return false; }
            @Override public boolean hasFocus() { return false; }
            @Override public void showSubstituteDialog(String a, String b, String c, int row) {
                throw new UnsupportedOperationException();
            }
        };
        new CASInputHandler(view).processCurrentRow("Evaluate", false, app.getXML());
    }

    static List<Object> casRows(Construction construction) {
        List<Object> rows = new ArrayList<>();
        for (int i = 0; ; i++) {
            GeoCasCell cell = construction.getCasCell(i);
            if (cell == null) {
                return rows;
            }
            Map<String, Object> snapshot = casCellSnapshot(cell, cell.getLocalizedInput());
            String[] parts = ((String) snapshot.get("output")).split(" / ", -1);
            if (parts.length <= 2 && Arrays.stream(parts).allMatch(part -> NUMBER.matcher(part).matches())) {
                double number = Double.parseDouble(parts[0]);
                if (parts.length == 2) {
                    number /= Double.parseDouble(parts[1]);
                }
                if (Double.isFinite(number)) {
                    snapshot.put("number", number);
                }
            }
            rows.add(snapshot);
        }
    }

    private static Map<String, Object> casCellSnapshot(GeoCasCell cell, String input) {
        Map<String, Object> row = new LinkedHashMap<>();
        row.put("input", input);
        row.put("output", cell.getOutput(StringTemplate.defaultTemplate));
        row.put("latex", cell.getLaTeXOutput());
        return row;
    }

    List<Object> spreadsheet(List<?> actions) {
        KernelTabularDataAdapter data = new KernelTabularDataAdapter(app);
        kernel.attach(data);
        app.setUndoActive(true);
        kernel.initUndoInfo();
        List<Object> steps = new ArrayList<>();
        Set<String> observed = new TreeSet<>();
        Set<String> observedVisibility = new TreeSet<>();
        TabularRange analysisRange = null;
        SpreadsheetModes modes = null;
        SpreadsheetTraces traces = null;
        boolean observesFlags = false;
        boolean observesOrder = false;
        try {
            for (Object entry : actions) {
                Map<?, ?> action = (Map<?, ?>) entry;
                String source = (String) action.get("input");
                switch ((String) action.get("action")) {
                    case "edit" -> {
                        String label = (String) action.get("cell");
                        var coords = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(label);
                        // MyCellEditorSpreadsheet.processGeo of the desktop sheet.
                        GeoElementND value = kernel.lookupLabel(label);
                        if (source.isEmpty()) {
                            if (value != null) {
                                ((GeoElement) value).removeOrSetUndefinedIfHasFixedDescendent();
                            }
                            value = null;
                        } else {
                            value = new RelativeCopy(kernel)
                                    .prepareAddingValueToTableNoStoringUndoInfo(
                                            source, value, coords.column, coords.row, false);
                        }
                        if (value != null) {
                            app.storeUndoInfo();
                        }
                    }
                    case "command" -> {
                        processor.processAlgebraCommandNoExceptionHandling(
                                source, false, new CommandErrorHandler(source, false), false, null);
                        for (Object label : (List<?>) action.get("observe")) {
                            observed.add((String) label);
                        }
                    }
                    case "drag" -> {
                        var from = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(
                                (String) action.get("cell"));
                        var to = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(
                                (String) action.get("target"));
                        // The fill handle of the desktop sheet (MyTableD) copies the
                        // cell over the cells it was dragged across.
                        boolean down = to.row != from.row;
                        new RelativeCopy(kernel).doDragCopy(from.column, from.row, from.column,
                                from.row, down ? from.column : from.column + 1,
                                down ? from.row + 1 : from.row, to.column, to.row);
                        app.storeUndoInfo();
                    }
                    case "visibility", "show" -> {
                        String label = (String) action.get("cell");
                        GeoElement geo = kernel.lookupLabel(label);
                        geo.setEuclidianVisible("show".equals(action.get("action")));
                        geo.updateRepaint();
                        observedVisibility.add(label);
                    }
                    case "observe_flags" -> observesFlags = true;
                    case "observe_order" -> observesOrder = true;
                    case "reload" -> {
                        reloadGgb();
                        analysisRange = null;
                    }
                    case "degree_mode" -> kernel.setAngleUnit(Kernel.ANGLE_DEGREE);
                    case "equals_required" -> app.getSettings().getSpreadsheet()
                            .setEqualsRequired(true);
                    case "load" -> {
                        try {
                            app.getXMLio().processXMLString(source, true, false);
                            analysisRange = null;
                        } catch (org.geogebra.common.io.XMLParseException error) {
                            throw new IllegalArgumentException(error);
                        }
                    }
                    case "undo" -> kernel.undo();
                    case "redo" -> kernel.redo();
                    case "analyze_one_variable" -> {
                        var from = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(
                                (String) action.get("cell"));
                        var to = GeoElementSpreadsheet.getSpreadsheetCoordsForLabel(
                                (String) action.get("target"));
                        analysisRange = new TabularRange(from.row, from.column, to.row, to.column);
                        if (!analysisRange.isFinite() || !analysisRange.is1D()
                                || Math.max(analysisRange.getWidth(), analysisRange.getHeight()) > 256) {
                            throw new IllegalArgumentException("expected a finite row or column of at most 256 cells");
                        }
                    }
                    default -> {
                        if (((String) action.get("action")).startsWith("trace")) {
                            traces = traces == null ? new SpreadsheetTraces(app) : traces;
                            if (traces.apply(action)) {
                                break;
                            }
                        }
                        if (modes == null) {
                            modes = new SpreadsheetModes(app);
                        }
                        if (!modes.apply(action)) {
                            throw new IllegalArgumentException("unknown spreadsheet action: " + action);
                        }
                    }
                }
                Map<String, Object> outputs = new LinkedHashMap<>();
                for (String label : observed) {
                    GeoElement geo = kernel.lookupLabel(label);
                    if (geo == null) {
                        throw new IllegalStateException("missing spreadsheet command output " + label);
                    }
                    outputs.put(label, describe(geo, schemaType(geo)));
                }
                Map<Object, Object> step = new LinkedHashMap<>(action);
                if (analysisRange != null) {
                    step.put("analysis", oneVariableSummary(analysisRange));
                }
                if ("load".equals(action.get("action"))) {
                    var view = app.getSettings().getSpreadsheet();
                    Map<String, Object> settings = new LinkedHashMap<>();
                    settings.put("show_grid", view.showGrid());
                    settings.put("first_column_width", view.getColumnWidths().get(0));
                    step.put("view", settings);
                }
                if (!observedVisibility.isEmpty()) {
                    Map<String, Boolean> visible = new LinkedHashMap<>();
                    for (String label : observedVisibility) {
                        visible.put(label, kernel.lookupLabel(label).isEuclidianVisible());
                    }
                    step.put("visible", visible);
                }
                if (traces != null) {
                    traces.record(step);
                }
                if (modes != null) {
                    modes.record(step);
                    for (Object label : (List<?>) step.get("labels")) {
                        GeoElement geo = kernel.lookupLabel((String) label);
                        outputs.put((String) label, describe(geo, schemaType(geo)));
                    }
                }
                step.put("cells", spreadsheetCells(kernel.getConstruction()));
                if (observesFlags) {
                    step.put("flags", objectFlags(kernel.getConstruction()));
                }
                if (observesOrder) {
                    step.put("order", cellOrder(kernel.getConstruction()));
                }
                step.put("outputs", outputs);
                steps.add(step);
            }
            return steps;
        } finally {
            kernel.detach(data);
        }
    }

    // Capture the shared data-analysis model without opening the desktop dialog.
    private Map<String, Object> oneVariableSummary(TabularRange range) {
        if (!GraphicsEnvironment.isHeadless() || !"Linux".equals(System.getProperty("os.name"))
                || !"amd64".equals(System.getProperty("os.arch"))) {
            throw new IllegalStateException("expected a headless Linux x86_64 JVM");
        }

        var table = app.getSpreadsheetTableModel();
        List<Double> tableValues = new ArrayList<>();
        for (var cell : range.toCellList(true)) {
            if (!(table.getValueAt(cell.row, cell.column) instanceof GeoNumeric number)
                    || !Double.isFinite(number.getDouble())) {
                throw new IllegalArgumentException("expected a finite numeric cell: " + cell);
            }
            tableValues.add(number.getDouble());
        }

        int mode = DataAnalysisModel.MODE_ONEVAR;
        DataSource source = new DataSource(app, () -> List.of(range));
        source.setDataListFromSelection(mode);
        DataItem item = source.getSelectedDataVariable().getValues().get(0);
        if (item.getType() != DataItem.SourceType.SPREADSHEET
                || !item.getRangeList().equals(List.of(range))
                || item.getGeoCount() != tableValues.size()) {
            throw new IllegalStateException("unexpected spreadsheet data item");
        }

        Construction construction = kernel.getConstruction();
        int stepsBefore = construction.steps();
        var labelsBefore = List.copyOf(construction.getGeoSetLabelOrder());
        var algorithmsBefore = List.copyOf(construction.getAlgoList());
        GeoList values = source.toGeoList(mode, true, true).get(0);
        try {
            List<Double> rawValues = Arrays.stream(values.toDouble(0)).boxed().toList();
            if (!rawValues.equals(tableValues)) {
                throw new IllegalStateException("DataSource and table disagree");
            }

            List<Double> stats = new ArrayList<>();
            StatTableModel model = new StatTableModel(app, new StatTableModel.StatTableListener() {
                @Override public GeoList getDataSelected() {
                    return values;
                }

                @Override public GeoElement getRegressionModel() {
                    return null;
                }

                @Override public Regression getRegressionMode() {
                    return Regression.NONE;
                }

                @Override public boolean isValidData() {
                    return true;
                }

                // getStatList() at this revision returns an empty list for true.
                @Override public boolean isViewValid() {
                    return false;
                }

                @Override public int getMode() {
                    return mode;
                }

                @Override public GroupType groupType() {
                    return source.getGroupType();
                }

                @Override public boolean isNumericData() {
                    return source.isNumericData();
                }

                @Override public void setValueAt(double value, int row, int column) {
                    if (column != 0 || row != stats.size()) {
                        throw new IllegalStateException("unexpected statistic at row " + row);
                    }
                    stats.add(value);
                }
            });
            List<Statistic> ids = model.getStatList();
            model.updatePanel();
            if (ids.isEmpty() || ids.size() != stats.size()) {
                throw new IllegalStateException("incomplete statistic table");
            }

            List<Object> rows = new ArrayList<>();
            for (int i = 0; i < ids.size(); i++) {
                Statistic stat = ids.get(i);
                Map<String, Object> row = new LinkedHashMap<>();
                row.put("id", stat.name());
                row.put("command", stat.getCommandName());
                double value = stats.get(i);
                row.put("value", Double.isFinite(value) ? value : null);
                if (!Double.isFinite(value)) {
                    row.put("non_finite", Double.toString(value));
                }
                rows.add(row);
            }
            Map<String, Object> result = new LinkedHashMap<>();
            result.put("group_type", source.getGroupType().name());
            result.put("values", rawValues);
            result.put("rows", rows);
            return result;
        } finally {
            values.remove();
            if (construction.steps() != stepsBefore
                    || !List.copyOf(construction.getGeoSetLabelOrder()).equals(labelsBefore)
                    || !construction.getAlgoList().equals(algorithmsBefore)) {
                throw new IllegalStateException("statistics left construction entries behind");
            }
        }
    }

    static Map<String, Object> spreadsheetCells(Construction construction) {
        Map<String, Object> cells = new java.util.TreeMap<>();
        for (GeoElement geo : construction.getGeoSetConstructionOrder()) {
            if (GeoElementSpreadsheet.hasSpreadsheetLabel(geo) && !geo.isEmptySpreadsheetCell()) {
                cells.put(geo.getLabelSimple(), geo.toValueString(StringTemplate.defaultTemplate));
            }
        }
        return cells;
    }

    /**
     * What each labelled object shows: whether its show flag is set, whether
     * the graphics view draws it, whether its label flag is set, whether it
     * is auxiliary and whether it is locked.
     */
    private static Map<String, Object> objectFlags(Construction construction) {
        Map<String, Object> flags = new java.util.TreeMap<>();
        for (GeoElement geo : construction.getGeoSetConstructionOrder()) {
            if (!geo.isLabelSet() || geo.isEmptySpreadsheetCell()) {
                continue;
            }
            List<String> set = new ArrayList<>();
            if (geo.isSetEuclidianVisible()) {
                set.add("show");
            }
            if (geo.isEuclidianVisible()) {
                set.add("drawn");
            }
            if (geo.isLabelVisible()) {
                set.add("label");
            }
            if (geo.isAuxiliaryObject()) {
                set.add("auxiliary");
            }
            if (geo.isLocked()) {
                set.add("locked");
            }
            flags.put(geo.getLabelSimple(), String.join(" ", set));
        }
        return flags;
    }

    /** The labels of the cells in construction order. */
    private static List<String> cellOrder(Construction construction) {
        List<String> order = new ArrayList<>();
        for (GeoElement geo : construction.getGeoSetConstructionOrder()) {
            if (GeoElementSpreadsheet.hasSpreadsheetLabel(geo) && !geo.isEmptySpreadsheetCell()) {
                order.add(geo.getLabelSimple());
            }
        }
        return order;
    }

    void setView(double[] view) {
        if (!Arrays.stream(view).allMatch(Double::isFinite)
                || view[0] > view[1] || view[2] >= view[3] || view[4] <= 0 || view[5] <= 0) {
            throw new IllegalArgumentException("invalid sampling view");
        }
        app.getEuclidianView1().setCoordSystem(-view[0] * view[4], view[3] * view[5], view[4], view[5]);
        kernel.setEuclidianViewBounds(1, view[0], view[1], view[2], view[3], view[4], view[5]);
        locusView = view;
    }

    /** Checks that GeoGebra reports an error and creates no output. */
    void reject(String line) {
        Matcher matcher = LINE.matcher(line);
        if (!matcher.matches()) {
            throw new IllegalArgumentException("expected an assignment: " + line);
        }
        GeoElement original = kernel.lookupLabel(matcher.group(1));
        CommandErrorHandler errors = new CommandErrorHandler(line, true);
        GeoElementND[] out = reportingExceptions(
                () -> processor.processAlgebraCommandNoExceptionHandling(line, false, errors, false, null));
        if (!errors.reported || (out != null && out.length != 0)
                || kernel.lookupLabel(matcher.group(1)) != original) {
            throw new IllegalStateException("expected rejection with an unchanged label: " + line);
        }
    }

    /** Runs a command whose runtime exceptions the error handler is to report. AppCommon's
     * debug logger throws on them before the command dispatcher can turn them into errors. */
    private static GeoElementND[] reportingExceptions(Supplier<GeoElementND[]> command) {
        Log logger = Log.getLogger();
        Log.Level level = logger.getLogLevel();
        logger.setLogLevel(Log.Level.ERROR);
        try {
            return command.get();
        } finally {
            logger.setLogLevel(level);
        }
    }

    /** Applies an assignment to a label already in the snapshot. */
    void redefine(String line) {
        Matcher matcher = LINE.matcher(line);
        if (!matcher.matches() || kernel.lookupLabel(matcher.group(1)) == null) {
            throw new IllegalArgumentException("expected an assignment to an existing label: " + line);
        }
        GeoElementND[] out = processor.processAlgebraCommandNoExceptionHandling(
                line, false, new CommandErrorHandler(line, false), false, null);
        GeoElement replacement = kernel.lookupLabel(matcher.group(1));
        if (out == null || out.length != 1 || replacement != out[0]) {
            throw new IllegalStateException("expected one replacement from: " + line);
        }
        refreshObjects();
        Map<AlgoElement, String> liveGroups = new LinkedHashMap<>();
        growingPoints.forEach((algo, prefix) -> {
            AlgoElement live = algo;
            for (GeoElement old : algo.getOutput()) {
                String name = old.getLabelSimple();
                if (name == null || !name.startsWith(prefix)) {
                    continue;
                }
                GeoElement current = kernel.lookupLabel(name);
                if (current != null && current.getParentAlgorithm() != null) {
                    live = current.getParentAlgorithm();
                    break;
                }
            }
            liveGroups.put(live, prefix);
        });
        growingPoints.clear();
        growingPoints.putAll(liveGroups);
    }

    void reloadGgb() {
        try {
            app.getXMLio().processXMLString(app.getXML(), true, false);
        } catch (org.geogebra.common.io.XMLParseException error) {
            throw new IllegalStateException("cannot reload the saved construction", error);
        }
        refreshObjects();
        growingPoints.clear();
    }

    Map<String, String> sliderAnimation(String label) {
        if (!(lookup(label) instanceof GeoNumeric slider)) {
            throw new IllegalArgumentException(label + " is not a number");
        }
        Matcher animation = Pattern.compile("<animation\\s+([^>]*)>").matcher(slider.getXML());
        if (!animation.find()) {
            throw new IllegalStateException("no saved animation for " + label);
        }
        Map<String, String> options = new LinkedHashMap<>();
        Matcher attribute = Pattern.compile("(step|speed)=\"([^\"]*)\"").matcher(animation.group(1));
        while (attribute.find()) {
            options.put(attribute.group(1), attribute.group(2));
        }
        return options;
    }

    /**
     * Sets whether intersections with a segment, ray, arc or sector may lie
     * outside it, as the properties dialog does (OutlyingIntersectionsModel).
     */
    void setOutlyingIntersections(String label, boolean allowed) {
        if (!(lookup(label) instanceof LimitedPath path)) {
            throw new IllegalArgumentException(label + " is not a limited path");
        }
        path.setAllowOutlyingIntersections(allowed);
        path.toGeoElement().updateRepaint();
    }

    void anchorText(String label, String point) {
        try {
            ((GeoText) lookup(label)).setStartPoint((GeoPoint) lookup(point));
        } catch (org.geogebra.common.kernel.CircularDefinitionException error) {
            throw new IllegalArgumentException(error);
        }
    }

    void restoreStep(String action) {
        switch (action) {
            case "undo": kernel.undo(); break;
            case "redo": kernel.redo(); break;
            case "reload":
                try {
                    app.getXMLio().processXMLString(app.getXML(), true, false);
                } catch (Exception error) {
                    throw new IllegalStateException(error);
                }
                break;
            default: throw new IllegalArgumentException(action);
        }
        refreshObjects();
        growingPoints.clear();
    }

    private void refreshObjects() {
        objects.replaceAll((label, old) -> {
            GeoElement live = kernel.lookupLabel(label);
            if (live instanceof GeoFunctionNVar && namedMultivariate.contains(old)) {
                namedMultivariate.add(live);
            }
            return live;
        });
        objects.values().removeIf(java.util.Objects::isNull);
    }

    void delete(String label) {
        lookup(label).remove();
        objects.entrySet().removeIf(entry -> kernel.lookupLabel(entry.getKey()) == null);
    }

    /** Makes an input box plain or symbolic, as the properties dialog does (`SymbolicModel`). */
    void setSymbolicInput(String label, boolean on) {
        if (!(lookup(label) instanceof GeoInputBox box)) {
            throw new IllegalArgumentException(label + " is not an input box");
        }
        box.setSymbolicMode(on);
        box.updateRepaint();
    }

    /** Attaches a GGB script to an object for an event (`GeoElement.setScript`). */
    void setScript(String label, String event, String text) {
        GeoElement geo = lookup(label);
        EventType type;
        if ("click".equals(event)) {
            type = EventType.CLICK;
        } else if ("update".equals(event)) {
            type = EventType.UPDATE;
        } else if ("dragEnd".equals(event)) {
            type = EventType.DRAG_END;
        } else if ("change".equals(event)) {
            type = EventType.EDITOR_KEY_TYPED;
        } else {
            throw new IllegalArgumentException("unknown script event " + event);
        }
        geo.setScript(app.createScript(ScriptType.GGBSCRIPT, text, false), type);
        if (geo.getScript(type) == null) {
            throw new IllegalArgumentException(label + " takes no " + event + " script");
        }
        scripted = true;
    }

    /** A click on the object (`GeoElement.runClickScripts`; an input box submits its text).
     * @return whether its script reported an error */
    boolean click(String label) {
        GeoElement geo = lookup(label);
        scripted = true;
        scriptErrors.reset();
        if (geo instanceof GeoInputBox box) {
            box.textSubmitted();
        } else {
            geo.runClickScripts(null);
        }
        return scriptErrors.reported;
    }

    private EditorProbe typing;

    void closeEditor() {
        if (typing != null) {
            typing.close();
            typing = null;
        }
    }

    /** Keep the same editor and cursor for the keys of a typing sequence.
     * Each case has a fresh Session. */
    void typeKey(String label, String key, Map<String, Object> output) {
        GeoInputBox box = (GeoInputBox) lookup(label);
        scripted = true;
        if (typing == null || !typing.edits(box)) {
            closeEditor();
            typing = new EditorProbe(app, box, null);
        }
        scriptErrors.reset();
        typing.press(key, output);
        output.put("reported", scriptErrors.reported);
        output.put("message", scriptErrors.reported ? scriptMessage() : null);
    }

    /** Check the serialized draft using GeoInputBox.validate. Dispatch
     * from the active editor so GgbScript reads %1 and %2 from it too. */
    void editorKey(String label, String text, Map<String, Object> output) {
        GeoInputBox box = (GeoInputBox) lookup(label);
        if (!box.isSymbolicMode()) {
            throw new IllegalArgumentException("expected a symbolic input box");
        }
        scripted = true;
        try (EditorProbe probe = new EditorProbe(app, box, text)) {
            EditorContent editor = probe.getEditorStateWithQuestionMarks();
            StringBuilder content = new StringBuilder();
            boolean valid = box.validate(editor, content);
            output.put("content", content.toString());
            output.put("valid", valid);
            scriptErrors.reset();
            probe.onKeyTyped("");
        }
        output.put("reported", scriptErrors.reported);
        output.put("message", scriptErrors.reported ? scriptMessage() : null);
    }

    /** SymbolicEditor.applyChanges (single serialized formula). */
    boolean submitEditor(String label, String text) {
        GeoInputBox box = (GeoInputBox) lookup(label);
        if (!box.isSymbolicMode()) {
            throw new IllegalArgumentException("expected a symbolic input box");
        }
        scripted = true;
        if (typing != null) {
            if (!typing.edits(box)) {
                throw new IllegalArgumentException("submit on a different box");
            }
            typing.onEnter();
            closeEditor();
        } else {
            try (EditorProbe probe = new EditorProbe(app, box, text)) {
                probe.submit();
            }
        }
        // A definition such as b + 3 may replace the linked object.
        refreshObjects();
        return !((GeoInputBox) lookup(label)).hasError();
    }

    /** The end of a drag of the object (`EuclidianController.wrapMouseReleasedND`).
     * @return whether its script reported an error */
    boolean dragEnd(String label) {
        GeoElement geo = lookup(label);
        scripted = true;
        scriptErrors.reset();
        app.getEventDispatcher().dispatchEvent(new Event(EventType.DRAG_END, geo));
        return scriptErrors.reported;
    }

    /** Runs one command as a script of the document runs it.
     * @return whether an error was reported */
    boolean runScriptLine(String line) {
        scripted = true;
        scriptErrors.reset();
        reportingExceptions(() -> processor.processAlgebraCommandNoExceptionHandling(
                line, false, scriptErrors, false, null));
        return scriptErrors.reported;
    }

    /** The named presentation fields of an object (`ExportSnapshot.describeStyle`), or of
     * the first view when `label` is null. */
    Map<String, Object> look(String label, List<?> names) {
        Map<String, Object> all = label == null ? lookAtView() : lookAtObject(lookup(label));
        Map<String, Object> seen = new LinkedHashMap<>();
        for (Object name : names) {
            if (!all.containsKey(name)) {
                throw new IllegalArgumentException("no field " + name + " of " + label);
            }
            seen.put((String) name, all.get(name));
        }
        return seen;
    }

    private static Map<String, Object> lookAtObject(GeoElement geo) {
        Map<String, Object> all = new LinkedHashMap<>(ExportSnapshot.describeStyle(geo));
        all.put("visible", geo.isEuclidianVisible());
        all.put("in_view", geo.isVisibleInView(App.VIEW_EUCLIDIAN));
        all.put("position", geo instanceof AbsoluteScreenLocateable located
                ? List.of((double) located.getAbsoluteScreenLocX(),
                        (double) located.getAbsoluteScreenLocY()) : null);
        all.put("thickness", geo.getLineThickness());
        all.put("line_type", geo.getLineType());
        all.put("line_opacity", geo.getLineOpacity());
        all.put("knob_size", geo instanceof GeoNumeric number ? number.getSliderBlobSize() : null);
        all.put("animating", geo.isAnimating());
        all.put("fill_type", geo.getFillType().name());
        all.put("fill_image", geo.getImageFileName());
        all.put("fillable", geo.isFillable());
        all.put("selected_index", geo instanceof GeoList list ? list.getSelectedIndex() : null);
        all.put("selectable", geo.isSelectionAllowed(null));
        all.put("random", geo instanceof GeoNumeric number ? number.isRandom() : null);
        boolean slider = geo instanceof GeoNumeric number && number.isIntervalMinActive();
        all.put("slider_width", slider ? ((GeoNumeric) geo).getSliderWidth() : null);
        all.put("horizontal", slider ? ((GeoNumeric) geo).isSliderHorizontal() : null);
        all.put("interval", slider ? List.of(((GeoNumeric) geo).getIntervalMin(),
                ((GeoNumeric) geo).getIntervalMax(), ((GeoNumeric) geo).getAnimationStep(),
                ((GeoNumeric) geo).getAnimationSpeed()) : null);
        all.put("input_link", geo instanceof GeoInputBox box && box.getLinkedGeo() != null
                ? box.getLinkedGeo().getLabelSimple() : null);
        if (geo instanceof GeoTurtle turtle) {
            TurtleRecorder recorder = new TurtleRecorder();
            for (GeoTurtle.TurtleCommand command : turtle.getTurtleCommandList()) {
                command.draw(recorder);
            }
            all.put("turtle_commands", recorder.commands);
            all.put("turtle_completed", (double) turtle.getNumberOfCompletedCommands());
            all.put("turtle_progress", finiteOrName(turtle.getCurrentCommandProgress()));
            all.put("turtle_angle", finiteOrName(turtle.getTurnAngle()));
            all.put("turtle_pen", turtle.getPenDown());
            all.put("turtle_speed", turtle.getSpeed());
        }
        return all;
    }

    /** A number JSON can hold, or the name of one it cannot. */
    private static Object finiteOrName(double value) {
        return Double.isFinite(value) ? (Object) value : Double.toString(value);
    }

    /** The commands of a turtle as the drawing sees them. */
    private static final class TurtleRecorder implements GeoTurtle.DrawState {
        final List<Object> commands = new ArrayList<>();

        @Override
        public void setPen(boolean down) {
            commands.add(List.of("pen", down));
        }

        @Override
        public void setColor(GColor color) {
            commands.add(List.of("color", color.toString()));
        }

        @Override
        public void setThickness(int thickness) {
            commands.add(List.of("thickness", (double) thickness));
        }

        @Override
        public void move(GeoPointND point) {
            commands.add(List.of("move", finiteOrName(point.getInhomX()),
                    finiteOrName(point.getInhomY())));
        }

        @Override
        public void partialMove(GeoPointND point, double progress) {
            throw new IllegalStateException("a whole command is drawn");
        }

        @Override
        public void turn(double angle) {
            commands.add(List.of("turn", finiteOrName(angle)));
        }

        @Override
        public void partialTurn(double angle, double progress) {
            throw new IllegalStateException("a whole command is drawn");
        }
    }

    private Map<String, Object> lookAtView() {
        var view = app.getActiveEuclidianView();
        var settings = view.getSettings();
        var background = view.getBackgroundCommon();
        Map<String, Object> all = new LinkedHashMap<>();
        all.put("origin", List.of(view.getXZero(), view.getYZero()));
        all.put("scale", List.of(view.getXscale(), view.getYscale()));
        all.put("axes", List.of(view.getShowXaxis(), view.getShowYaxis()));
        all.put("grid", view.getShowGrid());
        all.put("saved_grid", settings.getShowGrid());
        all.put("background", List.of(background.getRed(), background.getGreen(),
                background.getBlue()));
        List<Object> selected = new ArrayList<>();
        for (GeoElement geo : app.getSelectionManager().getSelectedGeos()) {
            selected.add(geo.getLabelSimple());
        }
        all.put("selected", selected);
        return all;
    }

    /** The first error a script of this step reported, for the record. */
    String scriptMessage() {
        return scriptErrors.message;
    }

    /** Records the labelled objects a script made, in construction order, and
     * follows a renamed or removed one. */
    void trackScriptedObjects() {
        if (!scripted) {
            return;
        }
        collectLabelledObjects();
    }

    void trackLiveObjects() {
        refreshObjects();
        collectLabelledObjects();
    }

    private void collectLabelledObjects() {
        objects.entrySet().removeIf(entry -> !entry.getValue().isLabelSet()
                || !entry.getKey().equals(entry.getValue().getLabelSimple()));
        for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
            String label = geo.getLabelSimple();
            if (geo.isLabelSet() && label != null && !objects.containsKey(label)
                    && !GeoElementSpreadsheet.hasSpreadsheetLabel(geo)) {
                objects.put(label, geo);
            }
        }
    }

    /** Runs a scripting command that creates no object of its own, such as
     * `SetConstructionStep`, and checks that it stayed silent. */
    private GeoElement runScriptingCommand(String line) {
        GeoElementND[] out = processor.processAlgebraCommandNoExceptionHandling(
                line, false, new CommandErrorHandler(line, false), false, null);
        if (out != null && out.length != 0) {
            throw new IllegalArgumentException(
                    "a scripting command created output: " + line);
        }
        return null;
    }

    /** Runs one `label = definition` or `label: equation` line and checks
     * what GeoGebra created. */
    GeoElement run(String line) {
        if (line.startsWith("$imageAsset(")) {
            List<String> args = arguments(line);
            try {
                fixtureImages.put(fixtureText(args.get(0)),
                        ImageIO.read(new ByteArrayInputStream(fixtureBytes(args.get(1).trim()))));
            } catch (IOException ex) {
                throw new IllegalArgumentException("invalid raster fixture", ex);
            }
            return null;
        }
        Matcher m = LINE.matcher(line);
        boolean equationLine = false;
        if (!m.matches()) {
            m = EQUATION.matcher(line);
            if (m.matches() && (m.group(2).contains("=") || m.group(2).contains("<")
                    || m.group(2).contains(">"))) {
                equationLine = true;
            } else if (SCRIPTING.matcher(line).matches()) {
                return runScriptingCommand(line);
            } else {
                throw new IllegalArgumentException(
                        "not of the form 'label = definition': " + line);
            }
        }
        String label = m.group(1);
        boolean functionLine = !equationLine && m.group(2) != null;
        String definition = m.group(equationLine ? 2 : 3).trim();
        // The shared replay form is what the construction reader produces.
        if (definition.startsWith("$inputBox(") && definition.endsWith(", _)")) {
            definition = "InputBox(" + definition.substring(10, definition.length() - 4) + ")";
            line = label + " = " + definition;
        }
        Matcher references = LABEL.matcher(definition);
        while (references.find()) {
            String reference = references.group();
            if (reference.equals("xAxis") || reference.equals("yAxis")) {
                objects.putIfAbsent(reference, kernel.lookupLabel(reference));
            }
        }
        String transformed = functionLine ? null : transformedType(definition);
        String expected = functionLine ? (m.group(2).contains(",") ? "function_nvar" : "function")
                : transformed != null ? transformed : expectedType(label, definition);
        // FunctionParser may turn a function assignment containing just
        // one command into that command with the assigned label. Check
        // its normal schema here, including non-function outputs.
        if (functionLine && isSingleCall(definition)) {
            Matcher call = COMMAND.matcher(definition);
            if (call.matches() && !objects.containsKey(call.group(1))) {
                switch (call.group(1)) {
                    case "Length", "Area", "Distance", "Slope", "Midpoint", "Line",
                         "Spline", "FitLine", "Segment", "Circle", "Tangent", "Point",
                         "Root", "Roots", "Element", "First", "Last", "If", "Sum",
                         "Derivative", "NDerivative", "Function", "ParametricDerivative" ->
                        expected = expectedType(label, definition);
                    case "Integral", "NIntegral", "IntegralBetween" -> {
                        List<String> args = arguments(definition);
                        // CmdIntegral's numeric interval form returns a
                        // function. A final boolean requests a number.
                        boolean interval = "NIntegral".equals(call.group(1)) && args.size() == 4
                                && !List.of("true", "false").contains(args.get(3).trim())
                                && !(objects.get(args.get(3).trim()) instanceof GeoBoolean);
                        expected = interval || args.size() < 3 ? "function" : "number";
                    }
                    case "Sequence" -> expected = "list";
                    case "Min", "Max", "Mod", "GCD", "min", "max", "mod" -> expected = "number";
                    default -> { }
                }
            }
        }
        GeoElement existing = kernel.lookupLabel(label);
        // A command can create a slider that a later assignment names explicitly.
        if (objects.containsKey(label) || (existing != null
                && (!(existing instanceof GeoNumeric n) || !n.isIndependent()))) {
            throw new IllegalArgumentException("label used twice: " + label);
        }
        if (definition.startsWith("$image(")) {
            return addFixtureImage(label, definition);
        }
        if (definition.startsWith("Relation(")) {
            List<String> args = arguments(definition);
            if (args.size() == 1 && args.get(0).startsWith("{")) {
                String list = args.get(0);
                args = arguments("Relation(" + list.substring(1, list.length() - 1) + ")");
            }
            List<GeoElement> items = new ArrayList<>();
            for (String arg : args) {
                GeoElement geo = kernel.lookupLabel(arg);
                if (geo == null) {
                    throw new IllegalArgumentException("unknown relation input: " + arg);
                }
                items.add(geo);
            }
            if (items.size() < 2 || items.size() > 4) {
                throw new IllegalArgumentException("a relation needs two to four inputs");
            }
            // Relation is a dialog command and creates no output object.
            // Record the numerical reports directly, without localized text.
            relations.put(label, items);
            return null;
        }
        GeoElementND[] out = processor.processAlgebraCommandNoExceptionHandling(
                line, false, new CommandErrorHandler(line, false), false, null);
        if ((trackBoundaryGrowth || trackPointListGrowth || trackRootGrowth)
                && out != null && out.length > 0) {
            GeoElement first = out[0].toGeoElement();
            AlgoElement parent = first.getParentAlgorithm();
            if ((trackPointListGrowth && parent instanceof AlgoPointsFromList)
                    || (trackRootGrowth && parent instanceof AlgoRoots)) {
                growingPoints.put(parent, "");
            }
            if (trackBoundaryGrowth && (parent instanceof AlgoIntersectLineCurve
                    || parent instanceof AlgoIntersectCurveCurve
                    || parent instanceof AlgoIntersectLinePolyLine
                    || parent instanceof AlgoIntersectPolyLines
                    || parent instanceof AlgoVertexIneq
                    || parent instanceof AlgoIntersectImplicitpolyParametric
                    || parent instanceof AlgoIntersectImplicitpolyPolyLine
                    || parent instanceof AlgoIntersectImplicitPolynomials
                    || parent instanceof AlgoTangentImplicitpoly)) {
                growingPoints.put(parent, label.split("_", 2)[0] + "_{");
                recordGrowingPoints();
                return first;
            }
        }
        if ((out == null || out.length == 0) && definition.startsWith("Segment(")
                && definition.chars().filter(ch -> ch == ',').count() == 2) {
            return null;
        }
        if (out != null && out.length == 0 && definition.startsWith("Intersect(")) {
            List<String> inputs = arguments(definition);
            if (inputs.size() == 2 && inputs.stream().anyMatch(a -> objects.get(a) instanceof GeoImplicitCurve)) {
                return null;
            }
        }
        if (out != null && out.length == 2 && definition.startsWith("Segment(")) {
            return runFixedSegment(line, label, out);
        }
        if (out != null && out.length == 4
                && (definition.startsWith("OrthogonalLine(")
                || definition.startsWith("PerpendicularLine("))) {
            return runOrthogonalLine(line, label, out);
        }
        if (out != null && out.length > 0
                && (definition.startsWith("Difference(")
                || definition.startsWith("IntersectPath(")
                || definition.startsWith("IntersectRegion(")
                || definition.startsWith("IntersectionPaths(")
                // `Union(p, q)` of two polygons clips like the others; the
                // union of two lists is one list and takes the plain path
                || definition.startsWith("Union(")
                    && out[0].toGeoElement() instanceof GeoPolygon)) {
            return runClipping(line, label, out);
        }
        if (out != null && out.length == 2 && definition.startsWith("Angle(")
                && out[1].toGeoElement() instanceof GeoPoint) {
            return runFixedAngle(line, label, out);
        }
        if (out != null && out.length > 0 && definition.startsWith("Tangent(")
                && out[0].toGeoElement().getParentAlgorithm() instanceof AlgoTangentImplicitpoly
                && (out.length > 1 || !label.equals(out[0].getLabelSimple()))) {
            return runMulti(line, expected, out);
        }
        if (out != null && ((out.length == 2 && isMultiOutput(definition))
                || (out.length == 4 && definition.startsWith("Tangent(")))) {
            return runMulti(line, expected, out);
        }
        if (out != null && out.length > 0 && definition.startsWith("Intersect(")
                && (out.length > 1 || (out[0].isLabelSet()
                && !label.equals(out[0].getLabelSimple())))) {
            return runMulti(line, expected, out);
        }
        if (out != null && out.length > 0 && isAnalysisPointCommand(definition)
                && (out.length > 1 || (out[0].isLabelSet()
                && !label.equals(out[0].getLabelSimple()))
                || (!out[0].isLabelSet() && !out[0].isDefined()))) {
            if (Arrays.stream(out).noneMatch(GeoElementND::isLabelSet)) {
                GeoElement first = out[0].toGeoElement();
                objects.put(label, first);
                return first;
            }
            return runMulti(line, "point", out);
        }
        if (out != null && out.length > 1 && definition.startsWith("NSolveODE(")) {
            checkLocusView();
            return runMulti(line, "locus", out);
        }
        if (out != null && out.length > 1 && definition.startsWith("Point(")) {
            return runMulti(line, expected, out);
        }
        if (out != null && out.length >= 1 && isPerVertex(definition)) {
            return runMulti(line, expected, out);
        }
        if (out != null && out.length >= 1 && (definition.startsWith("Polygon(")
                || definition.startsWith("RigidPolygon("))) {
            if (definition.startsWith("RigidPolygon(")) {
                // Construction.replace may rebuild every live object.
                refreshObjects();
            }
            return runPolygon(line, label, out);
        }
        // A transformed polygon creates its sides as well, like `Polygon`
        // (the images of its vertices are helper objects without an output
        // slot, so they are not recorded).
        if (out != null && out.length >= 1 && isTransformedPoly(definition)) {
            return runPolygon(line, label, out);
        }
        if (out != null && out.length == 0 && definition.startsWith("SlowPlot(")
                && kernel.lookupLabel(label) instanceof GeoFunction plotted) {
            out = new GeoElementND[] {plotted};
            // the labelled slider the command made can be read by later lines
            for (GeoElement input : plotted.getParentAlgorithm().getInput()) {
                if (input instanceof GeoNumeric n && n.isLabelSet() && n.isIndependent()) {
                    generated.add(n.getLabelSimple());
                }
            }
        }
        // the arbitrary constants of a general solution (`c_1`, ...) are
        // labelled numbers later lines can read (`ArbitraryConstantRegistry`)
        if (definition.startsWith("SolveODE(")) {
            for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
                if (geo instanceof GeoNumeric n && n.isLabelSet()
                        && n.getLabelSimple().matches("c_\\{?[0-9]+}?")) {
                    String simple = n.getLabelSimple();
                    generated.add(simple);
                    // a line may write the index with or without braces
                    generated.add(simple.replaceAll("^c_\\{?([0-9]+)}?$", "c_{$1}"));
                    generated.add(simple.replaceAll("^c_\\{?([0-9]+)}?$", "c_$1"));
                }
            }
        }
        // A transformed segment or ray with labelled end points also creates
        // the image points (see `transformedOutputs`); the segment or ray is
        // the first output. Any other object gives exactly one output.
        if (out == null || out.length != transformedOutputs(definition)) {
            throw new IllegalStateException("unexpected number of objects from: " + line
                    + " (got " + (out == null ? "none" : String.valueOf(out.length)) + ")");
        }
        GeoElement geo = out[0].toGeoElement();
        if (geo instanceof GeoAngle && definition.startsWith("Angle(")
                && objects.containsValue(geo)) {
            return geo;
        }
        boolean labelled = kernel.lookupLabel(label) == geo;
        boolean waiting = !geo.isLabelSet() && !geo.isDefined()
                && label.equals(geo.getLabelSimple());
        if (!labelled && !waiting) {
            throw new IllegalStateException("GeoGebra labelled '" + line + "' as "
                    + geo.getLabelSimple());
        }
        if ("conditional".equals(expected)) {
            expected = schemaType(geo);
        }
        boolean expression = expected == null;
        boolean planeInequality = geo instanceof GeoFunctionNVar f && f.isBooleanFunction()
                && f.getFunctionVariables().length == 2;
        if (equationLine) {
            // Every conic defined by an equation is recorded as a general conic.
            String type = geo instanceof GeoConic && !(geo instanceof GeoConicPart)
                    ? "conic" : typeOf(geo);
            if (!Set.of("line", "conic", "function", "implicit").contains(type)
                    && !planeInequality) {
                throw new IllegalStateException("expected a planar equation from '"
                        + line + "', got " + geo.getClass().getSimpleName());
            }
            expected = type;
        }
        boolean nativeCas = GiacOracle.enabled();
        if (nativeCas && geo instanceof GeoList && definition.matches("(N?Solve|N?Solutions)\\(.*")) {
            solutionSets.add(geo);
        }
        if (planeInequality && !functionLine) {
            expected = "function_nvar";
        }
        if ("function_nvar".equals(expected)
                || nativeCas && geo instanceof GeoFunctionNVar f && f.getFunctionVariables().length > 1
                        && definition.matches("(Expand|Factor|IFactor|Simplify|Numerator|Denominator)\\(.*")) {
            namedMultivariate.add(geo);
        }
        // An undefined circle command can retain finite half-axes and the
        // generic conic type. Its declared output kind is still a circle.
        if ("circle".equals(expected) && geo instanceof GeoConic && !(geo instanceof GeoConicPart)) {
            circles.add(geo);
        }
        String actual = "conic".equals(expected) && geo instanceof GeoConic ? "conic" : schemaType(geo);
        if (COORDINATES.equals(expected)) {
            // the class of the folded expression decides, not the label; the
            // image of a list written as an expression is a list
            expected = actual.equals("vector") ? "vector"
                    : actual.equals("list") && transformCommand(definition) != null ? "list" : "point";
        }
        if (FOLDED.equals(expected)) {
            // a sum of an expression: numbers, points or vectors, or a
            // function when the expression has a free variable (`Sum(t^k, k, 1, n)`)
            expected = List.of("number", "point", "vector", "function").contains(actual) ? actual : "number";
        }
        if (expression && !equationLine && !planeInequality) {
            expected = expressionType(label, actual, definition);
        }
        if (!expected.equals(actual)) {
            throw new IllegalStateException("expected a " + expected + " from '" + line
                    + "', got " + geo.getClass().getSimpleName());
        }
        // An expression can shadow an existing slider with its
        // formal parameter. A command reads the actual object.
        String formals = functionLine ? m.group(2) : null;
        boolean free = expression || equationLine || functionLine
                ? !readsObjects(definition, formals) && !callsCommand(definition)
                : (expected.equals("point") || expected.equals("vector"))
                        && POINT.matcher(definition).matches()
                        || definition.startsWith("Vector($vector(") && geo instanceof GeoVector
                        || expected.equals("number") && (NUMBER.matcher(definition).matches()
                                || definition.startsWith("Slider("))
                        || expected.equals("angle") && definition.startsWith("Angle(")
                                && definition.endsWith("°)");
        // Restrictions with literal bounds can be independent conditional
        // functions; live bounds can keep the same operation dependent.
        // A button reads its caption once and a data function has no parent.
        boolean parentless = actual.equals("button") || definition.startsWith("DataFunction(");
        if (!definition.startsWith("Function(") && !parentless && free != geo.isIndependent()) {
            throw new IllegalStateException("unexpected dependency state for: " + line);
        }
        if (actual.equals("locus")) {
            checkLocusView();
        }
        objects.put(label, geo);
        if ("conic".equals(actual)) {
            conics.add(geo);
        }
        return geo;
    }

    private static byte[] fixtureBytes(String field) {
        if (!field.startsWith("_")) {
            throw new IllegalArgumentException("invalid encoded fixture field");
        }
        return HexFormat.of().parseHex(field.substring(1));
    }

    private static String fixtureText(String field) {
        return new String(fixtureBytes(field), StandardCharsets.UTF_8);
    }

    private GeoImage addFixtureImage(String label, String definition) {
        List<String> args = arguments(definition).stream().map(String::trim).toList();
        String file = fixtureText(args.get(0));
        BufferedImage raster = fixtureImages.get(file);
        if (raster == null || args.size() != 6 || !args.get(4).equals("_")) {
            throw new IllegalArgumentException("invalid raster fixture placement");
        }
        var image = new GeoImage(kernel.getConstruction());
        image.setImageFileName(file, raster.getWidth(), raster.getHeight());
        image.setAlphaValue(Float.parseFloat(args.get(1)));
        image.setInBackground(Boolean.parseBoolean(args.get(2)));
        image.setInterpolate(Boolean.parseBoolean(args.get(3)));
        String placement = args.get(5);
        List<String> coordinates = arguments(placement).stream().map(String::trim).toList();
        if (placement.startsWith("screen(")) {
            image.setAbsoluteScreenLocActive(true);
            image.setAbsoluteScreenLoc(Integer.parseInt(coordinates.get(0)),
                    Integer.parseInt(coordinates.get(1)));
        } else if (placement.startsWith("world(") && coordinates.get(1).equals("false")) {
            for (int i = 0; i < 3; i++) {
                String corner = coordinates.get(i + 2);
                if (corner.startsWith("point(")) {
                    String point = fixtureText(arguments(corner).get(0));
                    image.setCorner((GeoPoint) kernel.lookupLabel(point), i);
                } else if (corner.startsWith("xy(")) {
                    List<String> xy = arguments(corner);
                    image.setRealWorldCoord(Double.parseDouble(xy.get(0)),
                            Double.parseDouble(xy.get(1)), i);
                } else if (!corner.equals("_")) {
                    throw new IllegalArgumentException("invalid raster fixture corner");
                }
            }
            if (Boolean.parseBoolean(coordinates.get(0))) {
                image.setCentered(true);
            }
        } else {
            throw new IllegalArgumentException("invalid raster fixture placement");
        }
        image.setLabel(label);
        image.setEuclidianVisible(true);
        image.updateCascade();
        objects.put(label, image);
        return image;
    }

    /**
     * Checks the requested sampling window, which defaults to {@link #LOCUS_VIEW}.
     * The harness uses one graphics view and a noncontinuous construction.
     */
    private void checkLocusView() {
        double[] view = {kernel.getXmin(0), kernel.getXmax(0), kernel.getYmin(0),
                kernel.getYmax(0), kernel.getXscale(0), kernel.getYscale(0)};
        if (!Arrays.equals(view, locusView) || !app.showView(App.VIEW_EUCLIDIAN)
                || app.hasEuclidianView2(1)
                || app.isEuclidianView3Dinited() || kernel.isContinuous()) {
            throw new IllegalStateException("a locus is sampled in an unexpected view: "
                    + Arrays.toString(view));
        }
    }

    private GeoElement runFixedAngle(String line, String label, GeoElementND[] out) {
        GeoElement angle = out[0].toGeoElement();
        GeoElement point = out[1].toGeoElement();
        if (!(angle instanceof GeoAngle) || !label.equals(angle.getLabelSimple())) {
            throw new IllegalStateException("unexpected outputs from: " + line);
        }
        if (point.isLabelSet()) {
            String name = point.getLabelSimple();
            if (kernel.lookupLabel(name) != point || objects.putIfAbsent(name, point) != null) {
                throw new IllegalStateException("unexpected rotated point " + name + ": " + line);
            }
        }
        objects.put(label, angle);
        return angle;
    }

    /**
     * Measures selected slots of a large clip. Suppressing labels keeps the
     * recording of its segment coordinates independent of label allocation.
     */
    void sampleClip(String line, List<?> observe) {
        Matcher matcher = LINE.matcher(line);
        if (!matcher.matches() || !matcher.group(3).startsWith("IntersectPath(")) {
            throw new IllegalArgumentException("expected a clipping assignment: " + line);
        }
        String prefix = matcher.group(1);
        Construction cons = kernel.getConstruction();
        boolean suppressed = cons.isSuppressLabelsActive();
        Log logger = Log.getLogger();
        Log.Level level = logger.getLogLevel();
        cons.setSuppressLabelCreation(true);
        logger.setLogLevel(Log.Level.ERROR);
        GeoElementND[] out;
        try {
            out = processor.processAlgebraCommandNoExceptionHandling(
                    line, false, new CommandErrorHandler(line, false), false, null);
        } finally {
            cons.setSuppressLabelCreation(suppressed);
            logger.setLogLevel(level);
        }
        if (out == null || out.length == 0 || !(out[0] instanceof GeoSegment)) {
            throw new IllegalStateException("expected clipped segments from: " + line);
        }
        for (int i : new int[] {0, out.length - 1}) {
            String label = prefix + "_{" + (i + 1) + "}";
            if (observe.contains(label)) {
                objects.put(label, out[i].toGeoElement());
            }
        }
        System.out.printf("%d clipped segments from %s%n", out.length, line);
    }

    private GeoElement runClipping(String line, String label, GeoElementND[] out) {
        GeoElement first = out[0].toGeoElement();
        if (!(first instanceof GeoPolygon) && !(first instanceof GeoSegment)) {
            throw new IllegalStateException("unexpected clipping result from: " + line);
        }
        for (GeoElementND element : out) {
            GeoElement geo = element.toGeoElement();
            if (geo.isLabelSet()) {
                String name = geo.getLabelSimple();
                if (kernel.lookupLabel(name) != geo || objects.putIfAbsent(name, geo) != null) {
                    throw new IllegalStateException("unexpected output label " + name + " from: " + line);
                }
            }
        }
        if (!first.isLabelSet()) {
            objects.put(label, first);
        }
        return first;
    }

    private GeoElement runFixedSegment(String line, String label, GeoElementND[] out) {
        GeoElement segment = out[0].toGeoElement();
        GeoElement endpoint = out[1].toGeoElement();
        if (!(segment instanceof GeoSegment) || !(endpoint instanceof GeoPoint)
                || !label.equals(segment.getLabelSimple())) {
            throw new IllegalStateException("unexpected outputs from: " + line);
        }
        objects.put(label, segment);
        if (endpoint.isLabelSet()) {
            objects.put(endpoint.getLabelSimple(), endpoint);
        }
        return segment;
    }

    private GeoElement runOrthogonalLine(String line, String label, GeoElementND[] out) {
        GeoElement first = out[0].toGeoElement();
        if (!(first instanceof GeoLine) || !label.equals(first.getLabelSimple())) {
            throw new IllegalStateException("unexpected conic normal from: " + line);
        }
        objects.put(label, first);
        return first;
    }

    /**
     * Records the objects of a command that creates several (for example
     * the two tangents of `Tangent(P, c)`) under the labels GeoGebra gave
     * them. GeoGebra labels only the outputs that are defined when the line
     * runs (two or more get indexed labels such as `t_{1}`, a single one the
     * plain label); the others stay unlabelled and are not recorded. At least
     * one output must be labelled.
     */
    private GeoElement runMulti(String line, String expected, GeoElementND[] out) {
        GeoElement first = null;
        for (GeoElementND nd : out) {
            GeoElement geo = nd.toGeoElement();
            if (!geo.isLabelSet()) {
                continue;
            }
            String label = geo.getLabelSimple();
            if (kernel.lookupLabel(label) != geo) {
                throw new IllegalStateException("GeoGebra labelled an object of '" + line
                        + "' as " + label + " but cannot look it up");
            }
            if (objects.containsKey(label)) {
                throw new IllegalArgumentException("label used twice: " + label);
            }
            String actual = schemaType(geo);
            if (!expected.equals(actual)) {
                throw new IllegalStateException("expected a " + expected + " from '" + line
                        + "', got " + geo.getClass().getSimpleName());
            }
            objects.put(label, geo);
            if (first == null) {
                first = geo;
            }
        }
        if (first == null) {
            throw new IllegalStateException("no object of '" + line
                    + "' is labelled; at least one output must be defined when it is created");
        }
        return first;
    }

    /**
     * Records a polygon and the objects `Polygon` creates with it: its sides
     * and, for a regular polygon, its new vertices, under the labels GeoGebra
     * gave them. The polygon must get the script label, or be undefined and
     * wait for it like any other object (see `run`). Outputs GeoGebra left
     * unlabelled are not recorded; every labelled one must be a segment or a
     * point.
     */
    private GeoElement runPolygon(String line, String label, GeoElementND[] out) {
        GeoElement poly = out[0].toGeoElement();
        boolean labelled = kernel.lookupLabel(label) == poly;
        boolean waiting = !poly.isLabelSet() && !poly.isDefined()
                && label.equals(poly.getLabelSimple());
        if (!(poly instanceof GeoPolygon) || !labelled && !waiting) {
            throw new IllegalStateException("'" + line + "' did not create polygon " + label);
        }
        objects.put(label, poly);
        for (int i = 1; i < out.length; i++) {
            GeoElement geo = out[i].toGeoElement();
            if (!geo.isLabelSet()) {
                continue;
            }
            String name = geo.getLabelSimple();
            if (kernel.lookupLabel(name) != geo) {
                throw new IllegalStateException("GeoGebra labelled an object of '" + line
                        + "' as " + name + " but cannot look it up");
            }
            if (objects.containsKey(name)) {
                throw new IllegalArgumentException("label used twice: " + name);
            }
            String type = typeOf(geo);
            if (!type.equals("segment") && !type.equals("point")) {
                throw new IllegalStateException("'" + line + "' created a " + type);
            }
            objects.put(name, geo);
        }
        return poly;
    }

    /**
     * Moves a free point or a free vector and updates everything that depends
     * on it. A point on a path made by `Point(path)` (without a parameter) is
     * moved the same way: `setCoords` projects it onto its path and stores its
     * path parameter (`GeoPoint.setCoords` calls `Path.pointChanged`).
     */
    void move(String label, double x, double y) {
        GeoElement geo = lookup(label);
        if (isMovableOnPath(geo)) {
            GeoPoint p = (GeoPoint) geo;
            p.setCoords(x, y, 1.0);
            p.updateCascade();
            return;
        }
        if (geo instanceof GeoVector && geo.isIndependent()) {
            GeoVector v = (GeoVector) geo;
            v.setCoords(x, y, 0.0);
            v.updateCascade();
            return;
        }
        if (!(geo instanceof GeoPoint) || !geo.isIndependent()) {
            throw new IllegalArgumentException(label + " is not a free point");
        }
        GeoPoint p = (GeoPoint) geo;
        p.setCoords(x, y, 1.0);
        p.updateCascade();
    }

    /** Whether `geo` is a point on a path that the user can drag: `Point(path)`. */
    private static boolean isMovableOnPath(GeoElement geo) {
        AlgoElement parent = geo.getParentAlgorithm();
        return geo instanceof GeoPoint && (parent instanceof AlgoPointInRegion
                || parent instanceof AlgoPointOnPath
                && ((AlgoPointOnPath) parent).isChangeable(geo));
    }

    /** Sets a free number and updates everything that depends on it. */
    void setNumber(String label, double value) {
        GeoElement geo = kernel.lookupLabel(label);
        if (!(geo instanceof GeoNumeric) || !geo.isIndependent()) {
            throw new IllegalArgumentException(label + " is not a free number");
        }
        GeoNumeric n = (GeoNumeric) geo;
        n.setValue(value);
        if (Double.doubleToRawLongBits(n.getDouble()) != Double.doubleToRawLongBits(value)) {
            throw new IllegalStateException("GeoGebra stored " + n.getDouble()
                    + " instead of " + value + " in " + label);
        }
        n.updateCascade();
    }

    /**
     * The animating objects in the order the animation manager lists them:
     * one that starts animating is appended and one that stops is dropped
     * (`AnimationManager.addAnimatedGeo` and `removeAnimatedGeo`).
     */
    private final ArrayList<GeoElement> animatedOrder = new ArrayList<>();

    /**
     * Brings {@link #animatedOrder} in line with the objects that animate
     * now. An object a command started animating is appended in construction
     * order, as the manager did when the command ran.
     */
    private void syncAnimatedOrder() {
        animatedOrder.removeIf(geo -> !((Animatable) geo).isAnimating());
        for (GeoElement geo : kernel.getConstruction().getGeoSetConstructionOrder()) {
            if (geo instanceof Animatable && ((Animatable) geo).isAnimating()
                    && !animatedOrder.contains(geo)) {
                animatedOrder.add(geo);
            }
        }
    }

    private static double number(Object value) {
        if (value instanceof Long) {
            return ((Long) value).doubleValue();
        }
        if (value instanceof Double) {
            return (Double) value;
        }
        throw new IllegalArgumentException("not a number: " + value);
    }

    /**
     * Sets animation properties of an object, as its properties dialog and
     * the reader of a saved file do. Every field is optional.
     */
    void setAnimation(String label, Map<?, ?> step) {
        GeoElement geo = lookup(label);
        if (step.containsKey("type")) {
            geo.setAnimationType((int) number(step.get("type")));
        }
        if (step.containsKey("speed")) {
            // the reader of a saved speed expression (`processAnimationSpeedList`)
            geo.setAnimationSpeedObject(processor.evaluateToNumeric((String) step.get("speed"), null));
        }
        if (step.containsKey("step")) {
            NumberValue num = processor.evaluateToNumeric((String) step.get("step"), null);
            if (geo instanceof GeoNumeric n && num != null) {
                n.setAutoStep(Double.isNaN(num.getDouble()));
            }
            geo.setAnimationStep(num);
        }
        if (step.containsKey("random")) {
            ((GeoNumeric) geo).setRandom(Boolean.TRUE.equals(step.get("random")));
        }
        if (step.containsKey("seed")) {
            app.randomNumberGenerator.setRandomSeed((int) number(step.get("seed")));
        }
        if (step.containsKey("playing")) {
            geo.setAnimating(Boolean.TRUE.equals(step.get("playing")));
            // the Animation On menu item starts the timer
            if (Boolean.TRUE.equals(step.get("playing"))) {
                kernel.getAnimationManager().startAnimation();
            }
        }
        syncAnimatedOrder();
    }

    /**
     * Runs animation frames at `frameRate` frames per second (the highest
     * rate, as the animation manager's timer uses on its first frame, by
     * default): every animating object makes one step, the last started
     * first, then everything that depends on the changed ones is updated once.
     */
    void animate(int frames, double frameRate) {
        for (int frame = 0; frame < frames; frame++) {
            syncAnimatedOrder();
            ArrayList<GeoElementND> changed = new ArrayList<>();
            for (int i = animatedOrder.size() - 1; i >= 0; i--) {
                GeoElementND step = ((Animatable) animatedOrder.get(i)).doAnimationStep(frameRate, null);
                if (step != null) {
                    changed.add(step);
                }
            }
            if (!changed.isEmpty()) {
                GeoElement.updateCascade(changed, new TreeSet<>(), false);
            }
        }
    }

    /** Edits the lower and upper endpoints of an independent number. */
    void setSliderBounds(String label, double min, double max) {
        if (!(lookup(label) instanceof GeoNumeric n) || !n.isIndependent()) {
            throw new IllegalArgumentException(label + " is not a free number");
        }
        n.setIntervalMin(min);
        n.setIntervalMax(max);
        n.updateCascade();
    }

    /** Records every scripted object, in script order. */
    Map<String, Object> snapshot() {
        return snapshot(false);
    }

    Map<String, Object> snapshot(boolean sampleCurves) {
        return snapshot(sampleCurves, null);
    }

    Map<String, Object> snapshot(boolean sampleCurves, List<?> observe) {
        recordGrowingPoints();
        Map<String, Object> snap = new LinkedHashMap<>();
        for (Map.Entry<String, GeoElement> e : objects.entrySet()) {
            if (observe != null && !observe.contains(e.getKey())) {
                continue;
            }
            GeoElement geo = e.getValue();
            GeoElement replacement = kernel.lookupLabel(e.getKey());
            if (replacement != null && schemaType(geo).equals("implicit") && replacement != geo) {
                geo = replacement;
            }
            String type = replacement != null && replacement != e.getValue() && geo instanceof GeoConic
                    ? "conic" : schemaType(geo);
            Map<String, Object> object = solutionSets.contains(geo) && geo instanceof GeoList list
                    ? describeSolutions(list) : describe(geo, type, sampleCurves);
            snap.put(e.getKey(), object);
        }
        for (Map.Entry<String, List<GeoElement>> e : relations.entrySet()) {
            List<GeoElement> args = e.getValue();
            GeoElement third = args.size() >= 3 ? args.get(2) : null;
            GeoElement fourth = args.size() == 4 ? args.get(3) : null;
            List<String> facts = new ArrayList<>();
            GeoElement first = args.get(0);
            GeoElement second = args.get(1);
            RelationNumerical relation = new RelationNumerical(kernel);
            for (RelationNumerical.Report report
                    : relation.relation(first, second, third, fourth)) {
                String kind = third == null && first instanceof GeoConic && second instanceof GeoConic
                        ? conicRelationKind(relation, first, second, report) : "";
                facts.add(report.symbolicCheck + "=" + report.boolResult + kind);
            }
            facts.sort(String::compareTo);
            Map<String, Object> result = new LinkedHashMap<>();
            result.put("type", "relation");
            result.put("defined", true);
            result.put("reports", facts);
            snap.put(e.getKey(), result);
        }
        return snap;
    }

    /** Conic intersection reports share the same outcome, including disjointness. */
    private String conicRelationKind(RelationNumerical relation, GeoElement first, GeoElement second,
            RelationNumerical.Report report) {
        if (report.stringResult.equals(relation.touchString(first, second, true, app.getLocalization()))) {
            return "/touch";
        }
        if (report.stringResult.equals(relation.intersectString(first, second, true, app.getLocalization()))) {
            return "/intersect";
        }
        if (report.stringResult.equals(relation.intersectString(first, second, false, app.getLocalization()))) {
            return "/disjoint";
        }
        return "";
    }

    private void recordGrowingPoints() {
        for (Map.Entry<AlgoElement, String> entry : growingPoints.entrySet()) {
            for (GeoElement geo : entry.getKey().getOutput()) {
                String label = geo.getLabelSimple();
                if (!geo.isLabelSet() || label == null || !label.startsWith(entry.getValue())) {
                    continue;
                }
                if (!(geo instanceof GeoPoint)
                        && !(entry.getKey() instanceof AlgoTangentImplicitpoly && geo instanceof GeoLine)) {
                    throw new IllegalStateException("unexpected growing output: " + label);
                }
                GeoElement previous = objects.putIfAbsent(label, geo);
                if (previous != null && previous != geo) {
                    // A removed output frees its label, which a new output can take.
                    if (previous.isLabelSet() && label.equals(previous.getLabelSimple())) {
                        throw new IllegalStateException("label used twice: " + label);
                    }
                    objects.put(label, geo);
                }
            }
        }
    }

    private GeoElement lookup(String label) {
        GeoElement geo = objects.get(label);
        // a slider a command made (`SlowPlot`) can be edited too
        if (geo == null && generated.contains(label)) {
            geo = kernel.lookupLabel(label);
        }
        if (geo == null) {
            throw new IllegalArgumentException("unknown label " + label);
        }
        return geo;
    }

    /**
     * The schema type an arithmetic expression must produce: a number, a
     * function (it reads `x`), a boolean, a button, or a point or vector, which
     * GeoGebra decides by the label (`AlgebraProcessor.isVectorLabel`) and
     * not by the operands. A list selection takes the class of the element
     * it copies.
     */
    private static String expressionType(String label, String actual, String definition) {
        switch (actual) {
            case "number":
            case "angle":
            case "function":
            case "function_nvar":
            case "text":
            case "boolean":
            case "list":
            case "button":
                return actual;
            case "point":
            case "vector":
                return StringUtil.isLowerCase(label.charAt(0)) ? "vector" : "point";
            default:
                if (selectsListElement(definition)) {
                    return actual;
                }
                throw new IllegalStateException(
                        "an expression made a " + actual + ": " + definition);
        }
    }

    /**
     * Whether the definition is an element access `l(n)` or one call of a
     * command that returns elements of a list. Such an object is a copy of
     * the element it selects and has its class (`AlgoListElement`), so a
     * curve, a polygon or another geometry can come out of it.
     */
    private static boolean selectsListElement(String definition) {
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches()) {
            return false;
        }
        switch (m.group(1)) {
            case "Element":
            case "First":
            case "Last":
            case "Take":
            case "Reverse":
            case "Sort":
            case "Append":
            case "Join":
            case "Flatten":
            case "RemoveUndefined":
            case "Unique":
            case "Insert":
            case "Zip":
                return true;
            default:
                // `l(n)`: a lower-case name is a list or a function
                return Character.isLowerCase(m.group(1).charAt(0));
        }
    }

    /** Whether a definition names a scripted object (then GeoGebra makes it dependent). */
    /**
     * Whether the definition calls a command such as {@code Mod(7, 3)}: a
     * command name before a bracket that is not an object. The command
     * makes a helper object, so the result is dependent even on constants.
     */
    private boolean callsCommand(String definition) {
        Matcher m = CALL.matcher(definition);
        while (m.find()) {
            if (objects.containsKey(m.group(1))) {
                continue;
            }
            String name = m.group(1);
            if (OPERATIONS.contains(name) || name.equalsIgnoreCase("nCr") || name.equalsIgnoreCase("nPr")) {
                // An operation of the parser's function table, not a command.
                continue;
            }
            if (m.group(1).equals("Dot") || m.group(1).equals("Cross")) {
                // The command processor rewrites these calls to arithmetic operations.
                continue;
            }
            if (m.group(1).equals("If") && conditionsReadX(definition, m.end())) {
                // `CmdIf.specialFunction`: an operation of the function
                continue;
            }
            return true;
        }
        return false;
    }

    /**
     * Whether a condition of the `If` whose arguments start at `open` (the
     * index after its bracket) reads the variable `x`: its arguments at
     * even positions, except a trailing else branch.
     */
    private static boolean conditionsReadX(String definition, int open) {
        List<String> args = new ArrayList<>();
        int depth = 0;
        int start = open;
        for (int i = open; i < definition.length(); i++) {
            char ch = definition.charAt(i);
            if (ch == '(' || ch == '{' || ch == '[') {
                depth++;
            } else if (ch == ')' || ch == '}' || ch == ']') {
                if (depth == 0) {
                    args.add(definition.substring(start, i));
                    break;
                }
                depth--;
            } else if (ch == ',' && depth == 0) {
                args.add(definition.substring(start, i));
                start = i + 1;
            }
        }
        for (int k = 0; k + 1 < args.size(); k += 2) {
            if (VARIABLE_X.matcher(args.get(k)).find()) {
                return true;
            }
        }
        return false;
    }

    private boolean readsObjects(String definition, String formals) {
        List<String> bound = formals == null ? List.of()
                : List.of(formals.substring(1, formals.length() - 1).split(", *"));
        Matcher m = LABEL.matcher(definition);
        while (m.find()) {
            if (!bound.contains(m.group())
                    && (objects.containsKey(m.group()) || generated.contains(m.group()))) {
                return true;
            }
        }
        return false;
    }

    /**
     * Whether the definition is exactly one call `Name(...)`: the bracket
     * after the name closes at the end. `Distance(A, B) / (2)` is not.
     */
    private static boolean isSingleCall(String definition) {
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches()) {
            return false;
        }
        int depth = 0;
        for (int i = m.group(1).length(); i < definition.length(); i++) {
            char ch = definition.charAt(i);
            if (ch == '(' || ch == '[') {
                depth++;
            } else if (ch == ')' || ch == ']') {
                depth--;
                if (depth == 0) {
                    return i == definition.length() - 1;
                }
            }
        }
        return false;
    }

    /** Stands for a point or a vector where the script cannot tell which. */
    private static final String COORDINATES = "point or vector";

    /** Stands for the value of a sum of an expression: a number, a point or a vector. */
    private static final String FOLDED = "folded sum";

    /**
     * What `Sum` of the list `expression` (a literal such as `{A, B}`, or the
     * list object `lead`) gives when the list holds points (a point),
     * vectors (a vector) or functions (a function); null for any other list.
     */
    private String foldedListType(String expression, GeoElement lead) {
        GeoElement element = null;
        String first = null;
        if (lead instanceof GeoList list) {
            element = list.size() > 0 ? list.get(0) : null;
        } else if (expression.startsWith("{") && expression.endsWith("}")) {
            List<String> elements =
                    arguments("f(" + expression.substring(1, expression.length() - 1) + ")");
            if (!elements.isEmpty()) {
                first = elements.get(0).trim();
                element = objects.get(first);
            }
        }
        if (element instanceof GeoVector) {
            return "vector";
        }
        if (element instanceof GeoFunction) {
            return "function";
        }
        // A numeric member becomes a constant function if another
        // member of the literal uses x, including a later one.
        if (first != null && !expression.contains("\"") && !foldsCoordinates(first)
                && VARIABLE_X.matcher(expression).find()) {
            return "function";
        }
        return element instanceof GeoPoint || first != null && POINT.matcher(first).matches()
                ? "point" : null;
    }

    /**
     * Whether the expression of a four-argument `Sum` or `Product` is a
     * point or a vector: it holds a coordinate pair or names such an object.
     */
    private boolean foldsCoordinates(String expression) {
        int depth = 0;
        for (int i = 0; i < expression.length(); i++) {
            char ch = expression.charAt(i);
            if (ch == '(') {
                depth++;
            } else if (ch == ')') {
                depth--;
            } else if ((ch == ',' || ch == ';') && depth > 0
                    && !isCallArgument(expression, i)) {
                return true;
            }
        }
        Matcher m = LABEL.matcher(expression);
        while (m.find()) {
            GeoElement named = objects.get(m.group());
            if (named instanceof GeoPoint || named instanceof GeoVector) {
                return true;
            }
        }
        return false;
    }

    /** Whether the separator at `at` splits the arguments of a call, not a pair. */
    private static boolean isCallArgument(String expression, int at) {
        int depth = 0;
        for (int i = at - 1; i >= 0; i--) {
            char ch = expression.charAt(i);
            if (ch == ')') {
                depth++;
            } else if (ch == '(') {
                if (depth == 0) {
                    return i > 0 && (Character.isLetterOrDigit(expression.charAt(i - 1))
                            || expression.charAt(i - 1) == '_');
                }
                depth--;
            }
        }
        return false;
    }

    /** The schema type of a scripted object, including two-variable slopes. */
    private String schemaType(GeoElement geo) {
        // An Element copies the actual class, even when its source is
        // empty and its definition has no parameter list.
        if (geo instanceof GeoFunctionNVar
                && !(geo.getParentAlgorithm() instanceof AlgoListElement)
                && !(geo.getParentAlgorithm() instanceof AlgoLeftRightSide) && !namedMultivariate.contains(geo)) {
            return "function";
        }
        if (circles.contains(geo) && !geo.isDefined()) {
            return "circle";
        }
        // the copy of a circle is a circle or an ellipse as the window wants
        if (geo instanceof GeoConic && !(geo instanceof GeoConicPart)
                && geo.getParentAlgorithm() instanceof AlgoAttachCopyToView) {
            return "conic";
        }
        return conics.contains(geo) ? "conic" : typeOf(geo);
    }

    /** The schema type of a GeoGebra object; the class decides, not the state. */
    static String typeOf(GeoElement geo) {
        if (geo instanceof GeoInputBox) {
            return "input_box";
        }
        if (geo instanceof GeoButton) {
            return "button";
        }
        if (geo instanceof GeoPieChart) {
            return "piechart";
        }
        if (geo instanceof GeoList) {
            return "list";
        }
        if (geo instanceof GeoPolygon) {
            return "polygon";
        }
        if (geo instanceof GeoPolyLine) {
            return "polyline";
        }
        if (geo instanceof GeoSegment) {
            return "segment";
        }
        if (geo instanceof GeoRay) {
            return "ray";
        }
        if (geo instanceof GeoLine) {
            return "line";
        }
        // an arc or sector is a GeoConic too
        if (geo instanceof GeoConicPart) {
            return ((GeoConicPart) geo).getConicPartType()
                    == GeoConicNDConstants.CONIC_PART_SECTOR ? "sector" : "arc";
        }
        if (geo instanceof GeoConic conic) {
            return isCircleType(conic) || !Double.isFinite(conic.getHalfAxis(0))
                    ? "circle" : "conic";
        }
        if (geo instanceof GeoPoint) {
            return "point";
        }
        if (geo instanceof GeoAngle) {
            return "angle";
        }
        if (geo instanceof GeoNumeric) {
            return "number";
        }
        if (geo instanceof GeoBoolean) {
            return "boolean";
        }
        if (geo instanceof GeoVector) {
            return "vector";
        }
        if (geo instanceof GeoFunction) {
            return "function";
        }
        if (geo instanceof GeoImplicitCurve) {
            return "implicit";
        }
        if (geo instanceof GeoCurveCartesian) {
            return "curve";
        }
        if (geo instanceof GeoFunctionNVar) {
            return "function_nvar";
        }
        if (geo instanceof GeoText) {
            return "text";
        }
        if (geo instanceof GeoImage) {
            return "image";
        }
        // a pen stroke is a locus with cubic control points
        if (geo instanceof GeoLocusStroke) {
            return "stroke";
        }
        if (geo instanceof GeoLocus) {
            return "locus";
        }
        throw new IllegalStateException("unsupported object " + geo.getClass().getSimpleName());
    }

    /**
     * The schema type of a transformation (the image has the kind of the
     * transformed object); null when the definition is not a transformation.
     * An inversion in a circle changes the kind: a line becomes a conic, and
     * a segment, a ray or a part of a conic becomes an arc.
     */
    private String transformedType(String definition) {
        if (transformCommand(definition) == null) {
            return null;
        }
        GeoElement source = transformedSource(definition);
        if (source == null) {
            // a list literal: the image is a list (`transformList`); a point
            // or a vector written as an expression (`Translate(2A, u + v)`)
            // is evaluated first and keeps its kind
            return arguments(definition).get(0).trim().startsWith("{") ? "list" : COORDINATES;
        }
        String cmd = transformCommand(definition);
        // Shear and Stretch of a circle give a general conic (an ellipse
        // usually), which is recorded like one
        if (("Shear".equals(cmd) || "Stretch".equals(cmd))
                && source instanceof GeoConic && !(source instanceof GeoConicPart)
                && isCircleType((GeoConic) source)) {
            return "conic";
        }
        if (isInverse(definition)) {
            if (source.isGeoList()) {
                // the image is a list whose elements take the class of
                // their inversion one by one (`getResultTemplate`)
                return "list";
            }
            switch (schemaType(source)) {
                case "point":
                    return "point";
                case "line":
                    // a circle through the centre of the mirror
                    return "conic";
                case "circle":
                    // the kernel keeps the image a circle (GeoGebra holds a
                    // GeoConic that is one)
                    return "circle";
                case "segment":
                case "ray":
                case "arc":
                    return "arc";
                case "sector":
                    return "sector";
                // a polygon, a polyline, a function and a curve give a
                // curve; a vector is not ConicMirrorable and stays an
                // undefined vector (AlgoMirror)
                case "polygon":
                case "polyline":
                case "function":
                case "curve":
                    return "curve";
                case "vector":
                    return "vector";
                case "implicit":
                    return "implicit";
                default:
                    throw new IllegalStateException("inversion of a "
                            + schemaType(source) + " is not recorded: " + definition);
            }
        }
        // a function stays a function under a translation, a dilation and
        // a mirror in a point; otherwise the image is the curve of its
        // graph (AlgoTransformation.getResultTemplate)
        if (source instanceof GeoFunction && !(source instanceof GeoFunctionNVar)) {
            List<String> args = arguments(definition);
            GeoElement by = args.size() > 1 ? objects.get(args.get(1).trim()) : null;
            boolean keeps = "Translate".equals(cmd) || "Dilate".equals(cmd)
                    || ("Mirror".equals(cmd) || "Reflect".equals(cmd)) && by instanceof GeoPoint;
            if (!keeps) {
                return "curve";
            }
        }
        return schemaType(source);
    }

    /** Whether the conic is a circle or a single point (recorded as a circle). */
    private static boolean isCircleType(GeoConic c) {
        int t = c.getType();
        return t == GeoConic.CONIC_CIRCLE || t == GeoConic.CONIC_SINGLE_POINT;
    }

    /**
     * The name of the transformation command of the definition, or null when
     * the definition is not one call of such a command.
     */
    private static String transformCommand(String definition) {
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches()) {
            return null;
        }
        switch (m.group(1)) {
            case "Mirror":
            case "Reflect":
            case "Rotate":
            case "Dilate":
            case "Shear":
            case "Stretch":
            case "Translate":
                return m.group(1);
            default:
                return null;
        }
    }

    /** Whether the definition mirrors in a circle (an inversion). */
    private boolean isInverse(String definition) {
        if (!"Mirror".equals(transformCommand(definition))
                && !"Reflect".equals(transformCommand(definition))) {
            return false;
        }
        List<String> args = arguments(definition);
        GeoElement mirror = args.size() > 1 ? objects.get(args.get(1).trim()) : null;
        return mirror instanceof GeoConic && !(mirror instanceof GeoConicPart);
    }

    /** Whether the definition transforms a polygon (it creates the sides too). */
    private boolean isTransformedPoly(String definition) {
        if (definition.startsWith("ApplyMatrix(")) {
            List<String> args = arguments(definition);
            return args.size() == 2 && objects.get(args.get(1).trim()) instanceof GeoPolygon;
        }
        if (transformCommand(definition) == null
                || !(transformedSource(definition) instanceof GeoPolygon)) {
            return false;
        }
        // an inverted polygon is one curve
        return !isInverse(definition);
    }

    /**
     * The arguments of the call the definition is, split at the commas of
     * depth 0, without the surrounding brackets.
     */
    private static List<String> arguments(String definition) {
        List<String> args = new ArrayList<>();
        int depth = 0;
        int start = definition.indexOf('(') + 1;
        for (int i = start; i < definition.length(); i++) {
            char ch = definition.charAt(i);
            if (ch == '(' || ch == '{' || ch == '[') {
                depth++;
            } else if (ch == ')' || ch == '}' || ch == ']') {
                if (depth == 0) {
                    if (i > start) {
                        args.add(definition.substring(start, i));
                    }
                    return args;
                }
                depth--;
            } else if (ch == ',' && depth == 0) {
                args.add(definition.substring(start, i));
                start = i + 1;
            }
        }
        return args;
    }

    /** The object a transformation command transforms: its first argument;
     * null when that is a list literal or an expression, which is evaluated
     * to an object without a label. */
    private GeoElement transformedSource(String definition) {
        List<String> args = arguments(definition);
        String first = args.isEmpty() ? "" : args.get(0).trim();
        return objects.get(first);
    }

    /**
     * How many objects a definition creates, counted by its transformed
     * source. A transformed segment creates the images of its two end points
     * too; a transformed ray creates the images of the points it was made
     * from: two for `Ray(A, B)`, one (the start point) for `Ray(A, v)`; a
     * transformed part of a conic creates the images of the points it was
     * made from as well. An inverted segment stands alone. Everything else
     * creates one object.
     */
    private int transformedOutputs(String definition) {
        if (transformCommand(definition) == null) {
            return 1;
        }
        boolean inverse = isInverse(definition);
        GeoElement transformed = transformedSource(definition);
        if (transformed == null) {
            return 1;
        }
        String source = schemaType(transformed);
        if ("segment".equals(source)) {
            return inverse ? 1 : 3;
        }
        if ("ray".equals(source)) {
            AlgoElement parent = transformedSource(definition).getParentAlgorithm();
            // the images of the points only when both have names
            // (Transform.transform, isAllEndpointsLabelsSet)
            if (parent instanceof AlgoJoinPointsRay
                    && ((GeoRay) transformed).isAllEndpointsLabelsSet()) {
                return 3;
            }
            if (parent instanceof AlgoRayPointVector) {
                return 2;
            }
        }
        if ("arc".equals(source) || "sector".equals(source)) {
            // only the parts whose end points carry labels are rebuilt from
            // the images of those points; the others are transformed as a
            // whole (GeoConicPart.isAllEndpointsLabelsSet)
            GeoConicPart part = (GeoConicPart) transformedSource(definition);
            if (!part.isAllEndpointsLabelsSet()) {
                return 1;
            }
            AlgoElement parent = part.getParentAlgorithm();
            if (parent instanceof AlgoConicPartCircle
                    || parent instanceof AlgoConicPartCircumcircle) {
                return 4;
            }
            if (parent instanceof AlgoConicPartConicPoints
                    || parent instanceof AlgoSemicircle) {
                return 3;
            }
        }
        return 1;
    }

    /**
     * Whether the definition is a command that creates two objects by design:
     * `Tangent` and `AngularBisector` (`AngleBisector`) of two lines, and
     * `Focus`, `Axes`, `Directrix` and `Asymptote` of a conic. Any other command must
     * create exactly one object (see `run`).
     */
    private static boolean isMultiOutput(String definition) {
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches()) {
            return false;
        }
        switch (m.group(1)) {
            case "Tangent":
            case "AngularBisector":
            case "AngleBisector":
            case "Focus":
            case "Axes":
            case "Directrix":
            case "Asymptote":
                return true;
            default:
                return false;
        }
    }

    private static boolean isAnalysisPointCommand(String definition) {
        return definition.startsWith("Root(") || definition.startsWith("Roots(")
                || definition.startsWith("Extremum(") || definition.startsWith("TurningPoint(")
                || definition.startsWith("ComplexRoot(")
                || definition.startsWith("RemovableDiscontinuity(");
    }

    /**
     * Whether the definition creates one object per vertex of a polygon or
     * polyline: `Vertex(p)`, `InteriorAngles(p)` and `Angle(p)` (one argument
     * without a comma, a polygon for `Angle`). They are labelled like the
     * outputs of `runMulti`.
     */
    private boolean isPerVertex(String definition) {
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches() || definition.contains(",")) {
            return false;
        }
        switch (m.group(1)) {
            case "Corner":
                return !(objects.get(arguments(definition).get(0)) instanceof GeoNumeric)
                        && !NUMBER.matcher(arguments(definition).get(0)).matches();
            case "Vertex":
            case "InteriorAngles":
                return true;
            case "Angle":
                return objects.get(definition.substring(definition.indexOf('(') + 1,
                        definition.length() - 1).trim()) instanceof GeoPolygon;
            default:
                return false;
        }
    }

    /**
     * The schema type a definition must produce; rejects unsupported input.
     * A coordinate pair is a vector when the first character of the label is
     * lower case by `StringUtil.isLowerCase` and a point otherwise
     * (`AlgebraProcessor.isVectorLabel`). Null for an arithmetic expression
     * (anything that is not a literal or one call of a known command); its
     * type is checked by `expressionType`.
     */
    private String expectedType(String label, String definition) {
        if (POINT.matcher(definition).matches()) {
            return StringUtil.isLowerCase(label.charAt(0)) ? "vector" : "point";
        }
        if (NUMBER.matcher(definition).matches()) {
            return "number";
        }
        if (!isSingleCall(definition)) {
            return null;
        }
        Matcher m = COMMAND.matcher(definition);
        if (!m.matches()) {
            throw new IllegalStateException("not a call: " + definition);
        }
        String command = m.group(1);
        String arguments = definition.substring(definition.indexOf('(') + 1, definition.length() - 1);
        GeoElement first = objects.get(arguments.split(",", 2)[0].trim());
        switch (command) {
            case "If":
                List<String> ifArgs = arguments(definition);
                GeoElement branch = ifArgs.size() > 1 ? objects.get(ifArgs.get(1).trim()) : null;
                if (branch instanceof GeoLine || branch instanceof GeoConic) {
                    return schemaType(branch);
                }
                return "conditional";
            case "ApplyMatrix":
                List<String> args = arguments(definition);
                GeoElement target = args.size() == 2 ? objects.get(args.get(1).trim()) : null;
                if (target instanceof GeoFunction) {
                    return "curve";
                }
                if (target instanceof GeoConicPart) {
                    return typeOf(target);
                }
                return target instanceof GeoConic ? "conic"
                        : target == null ? null : schemaType(target);
            case "Polar":
                return first instanceof GeoLine ? "point" : "line";
            case "Center":
            case "Midpoint":
                return (VARIABLE_X.matcher(arguments).find()
                        && arguments.matches(".*([<>\u2264\u2265\u2260]|==|!=).*")
                        || first instanceof GeoFunction && ((GeoFunction) first).isBooleanFunction())
                        ? "number" : "point";
            case "Line":
            case "PerpendicularLine":
            case "Diameter":
            case "ConjugateDiameter":
            case "OrthogonalLine":
            case "LineBisector":
            case "PerpendicularBisector":
            case "AngularBisector":
            case "AngleBisector":
            case "Tangent":
            case "Axes":
            case "MajorAxis":
            case "firstaxis":
            case "FirstAxis":
            case "MinorAxis":
            case "SecondAxis":
            case "Directrix":
            case "FitLine":
            case "FitLineX":
            case "FitLineY":
                return "line";
            case "ImplicitCurve":
            case "Cubic":
            case "TriangleCurve":
            case "LocusEquation":
            case "Envelope":
                return "implicit";
            case "Asymptote":
                return first instanceof GeoFunction || first instanceof GeoImplicitCurve ? "list" : "line";
            case "Segment":
                return "segment";
            case "PenStroke":
                return "stroke";
            case "ConvexHull":
            case "Hull":
            case "DelauneyTriangulation":
            case "DelaunayTriangulation":
            case "MinimumSpanningTree":
            case "ShortestDistance":
            case "TravelingSalesman":
            case "Voronoi":
            case "Locus":
            case "SlopeField":
            case "NSolveODE":
                return "locus";
            case "SolveODE":
                // the one- and two-argument symbolic forms make a function
                // (undefined without a CAS), the numeric forms a locus
                return arguments(definition).size() < 3 ? "function" : "locus";
            case "Curve":
            case "CurveCartesian":
            case "Spline":
            case "BezierCurve":
            case "ParametricDerivative":
                return "curve";
            case "OsculatingCircle":
                return "circle";
            case "Curvature":
                return "number";
            case "CurvatureVector":
                return "vector";
            case "Function":
            case "NInvert":
                return "function";
            case "Derivative":
            case "NDerivative":
                // a curve input differentiates componentwise to a curve
                return first instanceof GeoCurveCartesian
                        || arguments(definition).get(0).trim().startsWith("Curve(")
                        ? "curve" : "function";
            case "LineGraph":
                return "function";
            case "DotPlot":
            case "NormalQuantilePlot":
            case "ResidualPlot":
                return "list";
            case "PieChart":
                return "piechart";
            case "FrequencyPolygon":
                return "polyline";
            case "BarChart":
            case "BoxPlot":
            case "Histogram":
            case "HistogramRight":
            case "StickGraph":
            case "StepGraph":
            case "Slider":
                return "number";
            case "InputBox":
                return "input_box";
            case "Intersect":
            case "ClosestPoint":
            case "Trilinear":
            case "Centroid":
            case "Vertex":
            case "Focus":
            case "Point":
            case "PointIn":
            case "Root":
            case "Roots":
            case "ComplexRoot":
            case "Extremum":
            case "TurningPoint":
            case "RemovableDiscontinuity":
            case "TriangleCenter":
            case "Barycenter":
            case "Corner":
            case "DynamicCoordinates":
                return "point";
            case "ToComplex":
            case "ToPolar":
            case "ToPoint":
                return first instanceof GeoVector ? "vector" : "point";
            case "Polygon":
            case "RigidPolygon":
                return "polygon";
            case "PolyLine":
                return "polyline";
            case "AreCollinear":
            case "AreParallel":
            case "ArePerpendicular":
            case "AreConcurrent":
            case "AreConcyclic":
            case "AreEqual":
            case "AreCongruent":
            case "IsTangent":
                return "boolean";
            case "Distance":
            case "Length":
            case "Radius":
            case "Circumference":
            case "Perimeter":
            case "Area":
            case "Slope":
            case "AffineRatio":
            case "CrossRatio":
            case "FirstAxisLength":
            case "SemiMajorAxisLength":
            case "SecondAxisLength":
            case "SemiMinorAxisLength":
            case "Eccentricity":
            case "LinearEccentricity":
            case "Excentricity":
            case "Parameter":
            case "PathParameter":
            case "Rate":
            case "Periods":
            case "Payment":
            case "FutureValue":
            case "PresentValue":
            case "AxisStepX":
            case "AxisStepY":
            case "ConstructionStep":
                return "number";
            case "Maximize":
            case "Minimize":
                // the result is a copy of the independent object
                List<String> optimizerArgs = arguments(definition);
                GeoElement independent = optimizerArgs.size() > 1
                        ? objects.get(optimizerArgs.get(1).trim()) : null;
                return independent instanceof GeoPoint ? "point" : "number";
            case "SVD":
            case "Normalize":
                return "list";
            case "IsVertexForm":
                return "boolean";
            case "Sum":
                // folding point arguments sums to a point (`CmdSum` wraps
                // them in a list of points), a list of points to a point and
                // a list of vectors to a vector, functions to a function,
                // texts to a text; the four-argument fold over the function
                // variable itself stays a function
                List<String> folded = arguments(definition);
                GeoElement lead = folded.isEmpty() ? null
                        : objects.get(folded.get(0).trim());
                if (folded.size() == 4 && "x".equals(folded.get(1).trim())
                        && VARIABLE_X.matcher(folded.get(0).trim()).find()) {
                    return "function";
                }
                if (folded.size() == 4 && foldsCoordinates(folded.get(0))) {
                    return COORDINATES;
                }
                String listed = folded.isEmpty() ? null
                        : foldedListType(folded.get(0).trim(), lead);
                if (listed != null) {
                    return listed;
                }
                return !folded.isEmpty()
                        && (POINT.matcher(folded.get(0).trim()).matches()
                                || lead instanceof GeoPoint
                                || lead instanceof GeoVector)
                                ? "point"
                        : !folded.isEmpty()
                                && (folded.get(0).trim().startsWith("\"")
                                        || folded.get(0).trim().startsWith("{\"")
                                        || lead instanceof GeoText)
                                ? "text"
                        : lead instanceof GeoFunction ? "function"
                        // an expression argument (`Sum(If(a > 0, m, {A}))`)
                        // folds to whatever its value holds
                        : lead == null && !folded.isEmpty()
                                && !folded.get(0).trim().startsWith("{") ? FOLDED : "number";
            case "Angle":
            case "InteriorAngles":
                return "angle";
            case "Circle":
            case "Incircle":
                return "circle";
            case "Conic":
            case "Ellipse":
            case "Hyperbola":
            case "Parabola":
                return "conic";
            case "Vector":
            case "Direction":
            case "UnitVector":
            case "OrthogonalVector":
            case "PerpendicularVector":
            case "UnitOrthogonalVector":
            case "UnitPerpendicularVector":
                return "vector";
            case "Ray":
                return "ray";
            case "CircularArc":
            case "CircleArc":
            case "CircumcircularArc":
            case "CircumcircleArc":
            case "Semicircle":
            case "Arc":
                return "arc";
            case "CircularSector":
            case "CircleSector":
            case "CircumcircularSector":
            case "CircumcircleSector":
            case "Sector":
                return "sector";
            case "Name":
                return "text";
            case "SlowPlot":
                return "function";
            case "Object":
                GeoElement resolved = arguments.startsWith("\"")
                        ? kernel.lookupLabel(arguments.substring(1, arguments.length() - 1))
                        : first;
                return resolved == null ? null : schemaType(resolved);
            case "IntersectRegion":
            case "IntersectionPaths":
                return "polygon";
            case "Expand":
            case "Factor":
            case "IFactor":
            case "Simplify":
                // The CAS commands rewrite the coordinates of a curve and
                // the polynomial of an implicit curve.
                return first instanceof GeoCurveCartesian ? "curve"
                        : first instanceof GeoImplicitCurve ? "implicit" : null;
            case "Product":
                // like `Sum`: the fold of points or vectors is one of them;
                // every other product is typed like an expression
                List<String> factors = arguments(definition);
                return factors.size() == 4 && foldsCoordinates(factors.get(0))
                        ? COORDINATES : null;
            default:
                // a mathematical function such as `sqrt(a)` or `x(A)`
                return null;
        }
    }

    private static Map<String, Object> describeSolutions(GeoList list) {
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("type", "list");
        result.put("defined", list.isDefined());
        if (!list.isDefined()) {
            return result;
        }
        List<Object> elements = new ArrayList<>();
        for (int i = 0; i < list.size(); i++) {
            GeoElement e = list.get(i);
            // For a system in a single variable Solve nests all assignments
            // in one list. Describe that nested list without reordering it,
            // exactly as the outer one: the recorded order is the order
            // GeoGebra answers, which `Element(Solutions(...), k)` reads.
            if (e instanceof GeoList row && sameCoordinateAssignments(row)) {
                elements.add(describeSolutions(row));
            } else if (e instanceof GeoConic && !(e instanceof GeoConicPart)) {
                // An assignment of degree two, such as `y = x^2 + x`.
                elements.add(describe(e, "conic"));
            } else {
                elements.add(describe(e, typeOf(e)));
            }
        }
        result.put("elements", elements);
        return result;
    }

    private static boolean sameCoordinateAssignments(GeoList list) {
        if (list.size() < 2 || !(list.get(0) instanceof GeoLine first)) {
            return false;
        }
        boolean vertical = first.getY() == 0 && first.getX() != 0;
        boolean horizontal = first.getX() == 0 && first.getY() != 0;
        if (!vertical && !horizontal) {
            return false;
        }
        for (int i = 0; i < list.size(); i++) {
            if (!(list.get(i) instanceof GeoLine line) || !line.isDefined()
                    || vertical && (line.getY() != 0 || line.getX() == 0)
                    || horizontal && (line.getX() != 0 || line.getY() == 0)) {
                return false;
            }
        }
        return true;
    }

    /**
     * Whether infinities are recorded with their sign (schema 4, the golden
     * files): an infinite number in place of its value, and an infinite
     * sample, pie fraction or locus coordinate in place of the null that
     * then means NaN only. Otherwise every value that is not finite is
     * undefined or null (schema 2, which the export snapshot writer produces).
     */
    static boolean recordInfinity;

    /**
     * A sampled value: the number when finite; with {@link #recordInfinity}
     * the sign of an infinity as {@code {"infinity": 1}} or {@code -1} and
     * null for NaN; otherwise null for every value that is not finite.
     */
    static Object sample(double v) {
        if (Double.isFinite(v)) {
            return v;
        }
        if (recordInfinity && Double.isInfinite(v)) {
            Map<String, Object> infinity = new LinkedHashMap<>();
            infinity.put("infinity", v > 0 ? 1L : -1L);
            return infinity;
        }
        return null;
    }

    static Map<String, Object> describe(GeoElement geo, String type, boolean sampleCurves) {
        Map<String, Object> object = describe(geo, type);
        if (sampleCurves && geo instanceof GeoCurveCartesian curve && curve.isDefined()) {
            List<Object> samples = new ArrayList<>();
            double start = curve.getMinParameter();
            double end = curve.getMaxParameter();
            for (double fraction : new double[] {0, 0.125, 0.25, 0.5, 0.75, 0.875, 1}) {
                double t = start + (end - start) * fraction;
                double[] xy = new double[2];
                curve.evaluateCurve(t, xy);
                // schema 4 records each coordinate like a sample; before,
                // the pair was null when either coordinate was not finite
                Object point = recordInfinity ? Arrays.asList(sample(xy[0]), sample(xy[1]))
                        : Double.isFinite(xy[0]) && Double.isFinite(xy[1])
                        ? pair(xy[0], xy[1]) : null;
                samples.add(Arrays.asList(t, point));
            }
            object.put("samples_curve", samples);
        }
        return object;
    }

    static Map<String, Object> describe(GeoElement geo, String type) {
        Map<String, Object> obj = new LinkedHashMap<>();
        obj.put("type", type);
        if (geo instanceof GeoPieChart pie) {
            obj.put("defined", pie.isDefined());
            if (pie.isDefined()) {
                obj.put("center", List.of(pie.getCenter().getX(), pie.getCenter().getY()));
                obj.put("radius", pie.getRadius());
                List<Object> fractions = new ArrayList<>();
                for (double fraction : pie.getData()) {
                    fractions.add(sample(fraction));
                }
                obj.put("fractions", fractions);
            }
            return obj;
        }
        if (geo instanceof GeoBoolean) {
            // GeoBoolean.isDefined is false only for the prover's "unknown"
            // answer of AreCongruent; a boolean has no numeric fields.
            if (geo.isDefined()) {
                obj.put("defined", true);
                obj.put("value", ((GeoBoolean) geo).getBoolean());
            } else {
                obj.put("defined", false);
            }
            return obj;
        }
        if (geo instanceof GeoList) {
            // the elements in order, each described like an object
            GeoList list = (GeoList) geo;
            obj.put("defined", list.isDefined());
            if (list.isDefined()) {
                List<Object> elements = new ArrayList<>();
                for (int i = 0; i < list.size(); i++) {
                    elements.add(describe(list.get(i), typeOf(list.get(i))));
                }
                obj.put("elements", elements);
            }
            return obj;
        }
        if (type.equals("function")) {
            obj.put("defined", geo.isDefined());
            if (geo.isDefined()) {
                List<Object> samples = new ArrayList<>();
                for (double x : SAMPLES) {
                    double v = sampleFunction(geo, x);
                    samples.add(Arrays.asList(x, sample(v)));
                }
                obj.put("samples", samples);
            }
            return obj;
        }
        if (type.equals("function_nvar")) {
            GeoFunctionNVar f = (GeoFunctionNVar) geo;
            obj.put("defined", f.isDefined());
            if (f.isDefined()) {
                List<Object> samples = new ArrayList<>();
                for (double x : SAMPLES) {
                    double y = 1 - 2 * x;
                    double[] argument = new double[f.getFunctionVariables().length];
                    argument[0] = x;
                    argument[1] = y;
                    double v = f.evaluate(argument);
                    samples.add(Arrays.asList(x, y, sample(v)));
                }
                obj.put("samples_xy", samples);
            }
            return obj;
        }
        if (recordInfinity && type.equals("number") && geo.isDefined()
                && Double.isInfinite(((GeoNumeric) geo).getDouble())) {
            // GeoGebra keeps an infinite number defined; schema 3 and later record
            // which infinity it holds in place of a value
            obj.put("defined", true);
            obj.put("infinity", ((GeoNumeric) geo).getDouble() > 0 ? 1L : -1L);
            return obj;
        }
        Map<String, Object> fields = geo.isDefined() ? fields(geo, type) : null;
        if (fields != null && fields.values().stream().allMatch(Session::finite)) {
            obj.put("defined", true);
            obj.putAll(fields);
        } else {
            obj.put("defined", false);
        }
        return obj;
    }

    private static double sampleFunction(GeoElement geo, double argument) {
        if (geo instanceof GeoFunction f) {
            return f.isBooleanFunction() ? (f.evaluateBoolean(argument) ? 1.0 : 0.0)
                    : f.value(argument);
        }
        return ((GeoFunctionNVar) geo).evaluate(argument, 0);
    }

    /**
     * Whether a field is finite: a number, or a list of finite fields, nulls
     * or recorded infinities; a name is.
     */
    private static boolean finite(Object v) {
        if (v == null || v instanceof String || v instanceof Boolean || v instanceof Integer
                || v instanceof Map) {
            return true;
        }
        if (v instanceof List) {
            return ((List<?>) v).stream().allMatch(Session::finite);
        }
        return Double.isFinite((Double) v);
    }

    /** A vertex `[x, y]`; null for an undefined point or a point at infinity. */
    private static List<Object> vertex(GeoPointND p) {
        GeoPoint q = (GeoPoint) p;
        if (!q.isDefined() || q.isInfinite()) {
            return null;
        }
        List<Object> v = new ArrayList<>();
        v.add(q.getInhomX());
        v.add(q.getInhomY());
        return v;
    }

    /** Numeric fields of a defined object; null when GeoGebra has none. */
    private static Map<String, Object> fields(GeoElement geo, String type) {
        Map<String, Object> f = new LinkedHashMap<>();
        switch (type) {
            case "point": {
                GeoPoint p = (GeoPoint) geo;
                if (p.isInfinite()) {
                    return null;
                }
                f.put("x", p.getInhomX());
                f.put("y", p.getInhomY());
                return f;
            }
            case "line": {
                GeoLine l = (GeoLine) geo;
                // GeoGebra keeps a line with an infinite coefficient defined
                // (`y = c x` with c = 1 / 0); schema 5 records the sign of each
                // infinite coefficient in place of its value
                boolean infinite = recordInfinity
                        && !Double.isNaN(l.x) && !Double.isNaN(l.y) && !Double.isNaN(l.z)
                        && (Double.isInfinite(l.x) || Double.isInfinite(l.y)
                                || Double.isInfinite(l.z));
                f.put("a", infinite ? sample(l.x) : l.x);
                f.put("b", infinite ? sample(l.y) : l.y);
                f.put("c", infinite ? sample(l.z) : l.z);
                return f;
            }
            case "segment": {
                GeoSegment s = (GeoSegment) geo;
                GeoPoint p = s.getStartPoint();
                GeoPoint q = s.getEndPoint();
                if (p.isInfinite() || q.isInfinite()) {
                    return null;
                }
                f.put("x1", p.getInhomX());
                f.put("y1", p.getInhomY());
                f.put("x2", q.getInhomX());
                f.put("y2", q.getInhomY());
                return f;
            }
            case "circle": {
                GeoConic c = (GeoConic) geo;
                int t = c.getType();
                // A circle whose centre is a point at infinity becomes a pair
                // of parallel lines with infinite half-axes; the infinite
                // radius makes it `defined: false` like any non-finite value.
                boolean infinite = !Double.isFinite(c.getHalfAxis(0));
                if (t != GeoConic.CONIC_CIRCLE && t != GeoConic.CONIC_SINGLE_POINT
                        && !infinite) {
                    throw new IllegalStateException("circle " + geo.getLabelSimple()
                            + " became a conic of type " + t);
                }
                Coords mid = c.getMidpoint2D();
                f.put("cx", mid.getX());
                f.put("cy", mid.getY());
                f.put("r", c.getHalfAxis(0));
                return f;
            }
            case "conic":
                return conicFields((GeoConicND) geo);
            case "arc":
            case "sector":
                return arcFields((GeoConicPart) geo);
            case "input_box":
                f.put("text", geo.toValueString(StringTemplate.editTemplate));
                return f;
            case "text":
                f.put("text", ((GeoText) geo).getTextString());
                return f;
            case "button":
            case "image":
                return f;
            case "angle":
            case "number":
                f.put("value", ((GeoNumeric) geo).getDouble());
                return f;
            case "vector": {
                GeoVector v = (GeoVector) geo;
                f.put("x", v.getX());
                f.put("y", v.getY());
                return f;
            }
            case "ray": {
                GeoRay r = (GeoRay) geo;
                GeoPoint p = r.getStartPoint();
                if (p == null || p.isInfinite()) {
                    return null;
                }
                f.put("x", p.getInhomX());
                f.put("y", p.getInhomY());
                f.put("a", r.x);
                f.put("b", r.y);
                f.put("c", r.z);
                return f;
            }
            case "polygon": {
                GeoPolygon poly = (GeoPolygon) geo;
                List<Object> vertices = new ArrayList<>();
                for (GeoPointND p : poly.getPoints()) {
                    List<Object> v = vertex(p);
                    if (v == null) {
                        return null;
                    }
                    vertices.add(v);
                }
                f.put("vertices", vertices);
                f.put("area", poly.getArea());
                f.put("signed_area", poly.getAreaWithSign());
                return f;
            }
            case "polyline": {
                GeoPolyLine poly = (GeoPolyLine) geo;
                List<Object> vertices = new ArrayList<>();
                for (GeoPointND p : poly.getPointsND()) {
                    vertices.add(vertex(p));
                }
                f.put("vertices", vertices);
                f.put("length", poly.getLength());
                return f;
            }
            case "implicit": {
                GeoImplicitCurve curve = (GeoImplicitCurve) geo;
                double[][] coefficients = curve.getCoeff();
                if (coefficients == null) {
                    // A non-polynomial equation can still be defined.
                    // Preserve both its display string and its residual.
                    List<Object> residual = new ArrayList<>();
                    for (double[] xy : new double[][] {{-1, 0}, {0, 0}, {1, 1}, {2.25, -1}, {4, 2}}) {
                        residual.add(sample(curve.evaluateImplicitCurve(xy[0], xy[1])));
                    }
                    f.put("residual", residual);
                } else {
                    List<List<Double>> rows = new ArrayList<>();
                    for (double[] row : coefficients) {
                        rows.add(Arrays.stream(row).boxed().toList());
                    }
                    f.put("coefficients", rows);
                }
                f.put("equation", curve.toValueString(curve.isInputForm()
                        ? StringTemplate.xmlTemplate : StringTemplate.defaultTemplate));
                f.put("input_form", curve.isInputForm());
                return f;
            }
            case "curve": {
                GeoCurveCartesian curve = (GeoCurveCartesian) geo;
                f.put("start", curve.getMinParameter());
                f.put("end", curve.getMaxParameter());
                return f;
            }
            case "locus": {
                // every point with its flag: drawn with a line from the
                // point before it, or starting a new piece; an undefined
                // point (upstream can append one at the end) has null
                // coordinates
                List<Object> points = new ArrayList<>();
                for (MyPoint p : ((GeoLocus) geo).getPoints()) {
                    points.add(Arrays.asList(sample(p.x), sample(p.y), p.getLineTo()));
                }
                f.put("points", points);
                return f;
            }
            case "stroke": {
                // every point with its segment code (0 line, 1 move, 3 curve
                // end, 4 control point); a subpath break has null coordinates
                List<Object> points = new ArrayList<>();
                for (MyPoint p : ((GeoLocus) geo).getPoints()) {
                    boolean defined = p.isDefined();
                    points.add(Arrays.asList(defined ? (Object) p.x : null,
                            defined && Double.isFinite(p.y) ? (Object) p.y : null,
                            defined ? p.getSegmentType().code : 0));
                }
                f.put("points", points);
                return f;
            }
            default:
                throw new IllegalStateException(type);
        }
    }

    /** `[x, y]`. */
    private static List<Object> pair(double x, double y) {
        return Arrays.asList(x, y);
    }

    /**
     * The fields of a general conic: its type, its raw matrix as GeoGebra
     * holds it, and the parts its type has (see golden/SCHEMA.md).
     */
    private static Map<String, Object> conicFields(GeoConicND c) {
        Map<String, Object> f = new LinkedHashMap<>();
        int t = c.getType();
        String name;
        switch (t) {
            case GeoConicNDConstants.CONIC_SINGLE_POINT: name = "single_point"; break;
            case GeoConicNDConstants.CONIC_INTERSECTING_LINES: name = "intersecting_lines"; break;
            case GeoConicNDConstants.CONIC_ELLIPSE: name = "ellipse"; break;
            case GeoConicNDConstants.CONIC_CIRCLE: name = "circle"; break;
            case GeoConicNDConstants.CONIC_HYPERBOLA: name = "hyperbola"; break;
            case GeoConicNDConstants.CONIC_EMPTY: name = "empty"; break;
            case GeoConicNDConstants.CONIC_DOUBLE_LINE: name = "double_line"; break;
            case GeoConicNDConstants.CONIC_PARALLEL_LINES: name = "parallel_lines"; break;
            case GeoConicNDConstants.CONIC_PARABOLA: name = "parabola"; break;
            default:
                throw new IllegalStateException("conic of unsupported type " + t);
        }
        f.put("conic_type", name);
        List<Object> matrix = new ArrayList<>();
        for (double v : c.getMatrix()) {
            matrix.add(v);
        }
        f.put("matrix", matrix);
        Coords mid = c.getMidpoint2D();
        List<Object> eigenvectors = Arrays.asList(
                pair(c.getEigenvec(0).getX(), c.getEigenvec(0).getY()),
                pair(c.getEigenvec(1).getX(), c.getEigenvec(1).getY()));
        switch (t) {
            case GeoConicNDConstants.CONIC_CIRCLE:
            case GeoConicNDConstants.CONIC_ELLIPSE:
            case GeoConicNDConstants.CONIC_HYPERBOLA:
                f.put("midpoint", pair(mid.getX(), mid.getY()));
                f.put("half_axes", pair(c.getHalfAxis(0), c.getHalfAxis(1)));
                f.put("eigenvectors", eigenvectors);
                break;
            case GeoConicNDConstants.CONIC_PARABOLA:
                f.put("vertex", pair(mid.getX(), mid.getY()));
                f.put("p", c.p);
                f.put("eigenvectors", eigenvectors);
                break;
            case GeoConicNDConstants.CONIC_SINGLE_POINT:
                f.put("point", pair(mid.getX(), mid.getY()));
                break;
            case GeoConicNDConstants.CONIC_INTERSECTING_LINES:
            case GeoConicNDConstants.CONIC_PARALLEL_LINES:
            case GeoConicNDConstants.CONIC_DOUBLE_LINE: {
                List<Object> lines = new ArrayList<>();
                for (GeoLine l : c.getLines()) {
                    lines.add(Arrays.asList(l.x, l.y, l.z));
                }
                f.put("lines", lines);
                break;
            }
            default:
                break;
        }
        return f;
    }

    /**
     * The fields of an arc or sector (see golden/SCHEMA.md): its value (arc
     * length or area) and the type of its conic; for a part of a circle or
     * an ellipse also its orientation, its start and end parameter, its arc
     * length and area and the parts of the conic; for a part that
     * degenerated to a segment or two rays its orientation. GeoGebra keeps
     * the other numbers of a degenerate part from earlier updates, so they
     * are not recorded.
     */
    private static Map<String, Object> arcFields(GeoConicPart p) {
        Map<String, Object> f = new LinkedHashMap<>();
        f.put("value", p.getValue());
        String orientation = p.positiveOrientation() ? "positive" : "negative";
        int t = p.getType();
        switch (t) {
            case GeoConicNDConstants.CONIC_CIRCLE:
            case GeoConicNDConstants.CONIC_ELLIPSE: {
                f.put("conic_type", t == GeoConicNDConstants.CONIC_CIRCLE ? "circle" : "ellipse");
                f.put("orientation", orientation);
                f.put("start", p.getParameterStart());
                f.put("end", p.getParameterEnd());
                f.put("arc_length", p.getArcLength());
                f.put("area", p.getArea());
                Coords mid = p.getMidpoint2D();
                f.put("midpoint", pair(mid.getX(), mid.getY()));
                f.put("half_axes", pair(p.getHalfAxis(0), p.getHalfAxis(1)));
                f.put("eigenvectors", Arrays.asList(
                        pair(p.getEigenvec(0).getX(), p.getEigenvec(0).getY()),
                        pair(p.getEigenvec(1).getX(), p.getEigenvec(1).getY())));
                break;
            }
            case GeoConicNDConstants.CONIC_PARALLEL_LINES:
                f.put("conic_type", "parallel_lines");
                f.put("orientation", orientation);
                break;
            case GeoConicNDConstants.CONIC_SINGLE_POINT:
                f.put("conic_type", "single_point");
                break;
            default:
                throw new IllegalStateException("part of a conic of unsupported type " + t);
        }
        return f;
    }

    /** Counts the errors a script of a step reports; the headless app shows none. */
    private static final class ScriptErrors implements ErrorHandler {
        private boolean reported;
        private String message;

        void reset() {
            reported = false;
            message = null;
        }

        @Override
        public void showError(String msg) {
            reported = true;
            if (message == null) {
                message = msg;
            }
        }

        @Override
        public void showCommandError(String command, String message) {
            showError(message);
        }

        @Override
        public String getCurrentCommand() {
            return null;
        }

        @Override
        public boolean onUndefinedVariables(String string, AsyncOperation<String[]> callback) {
            return false;
        }

        @Override
        public void resetError() {
            // nothing to reset
        }
    }

    /** Captures expected command errors and throws on unexpected ones. */
    private static final class CommandErrorHandler implements ErrorHandler {
        private final String line;
        private final boolean expectError;
        private boolean reported;

        CommandErrorHandler(String line, boolean expectError) {
            this.line = line;
            this.expectError = expectError;
        }

        @Override
        public void showError(String msg) {
            if (!expectError) {
                throw new IllegalStateException("GeoGebra error in '" + line + "': " + msg);
            }
            reported = true;
        }

        @Override
        public void showCommandError(String command, String message) {
            showError(message);
        }

        @Override
        public String getCurrentCommand() {
            return line;
        }

        @Override
        public boolean onUndefinedVariables(String string, AsyncOperation<String[]> callback) {
            throw new IllegalStateException("undefined variables in '" + line + "': " + string);
        }

        @Override
        public void resetError() {
            // nothing to reset
        }
    }
}
