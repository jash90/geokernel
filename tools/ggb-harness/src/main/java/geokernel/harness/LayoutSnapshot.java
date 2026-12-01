package geokernel.harness;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.gui.Layout;
import org.geogebra.common.gui.layout.DockManager;
import org.geogebra.common.io.XMLStringBuilder;
import org.geogebra.common.io.layout.Perspective;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.main.settings.LayoutSettings;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.util.debug.Log;

/**
 * Reads every .xml of a directory and writes beside it what the reader took
 * of the window: the perspective, the settings of the layout, and what it
 * hands to the application. Then it writes the layout as preferences do,
 * reads that, and writes the result once more.
 */
public final class LayoutSnapshot {

    private LayoutSnapshot() {
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("usage: LayoutSnapshot <directory of .xml files>");
        }
        try (var files = Files.list(Path.of(args[0]))) {
            for (Path file : files.filter(p -> p.getFileName().toString().endsWith(".xml")).sorted().toList()) {
                WindowApp app = read(Files.readString(file, StandardCharsets.UTF_8));
                Map<String, Object> result = app.window();
                String saved = app.saved();
                result.put("saved", saved);
                result.put("reloaded", read("<geogebra format=\"5.0\" version=\"5.0.507.0\"><gui>"
                        + saved + "</gui><construction/></geogebra>").window());
                Files.writeString(file.resolveSibling(file.getFileName() + ".snapshot"),
                        Json.write(result), StandardCharsets.UTF_8);
            }
        }
    }

    private static WindowApp read(String xml) throws Exception {
        LocalizationCommon loc = new LocalizationCommon(2);
        loc.setResourceBundleControl(new Utf8Control());
        WindowApp app = new WindowApp(loc);
        // the logger of AppCommon stops at what the program only notes
        Log.setLogger(null);
        app.getXMLio().processXMLString(xml, true, false);
        return app;
    }

    /** The application of AppCommon, which notes what a window would do. */
    private static final class WindowApp extends AppCommon {
        private Map<String, String> keyboard;
        private final List<Object> navigation = new ArrayList<>();
        private Object tooltipLanguage;
        private Object tooltipTimeout;

        WindowApp(LocalizationCommon loc) {
            super(loc, new AwtFactoryCommon(), new AppConfigDefault());
        }

        Map<String, Object> window() {
            Map<String, Object> out = new LinkedHashMap<>();
            Perspective perspective = getTmpPerspective();
            if (perspective == null) {
                out.put("layout", null);
            } else {
                out.put("layout", perspective.getXml());
                Map<String, Object> bars = new LinkedHashMap<>();
                bars.put("toolbar", perspective.getShowToolBar());
                bars.put("toolbarPosition", perspective.getToolBarPosition());
                bars.put("toolbarHelp", perspective.getShowToolBarHelp());
                bars.put("toolbarItems", perspective.getToolbarDefinition());
                bars.put("input", perspective.getShowInputPanel());
                bars.put("inputCommands", perspective.getShowInputPanelCommands());
                bars.put("inputPosition", perspective.getInputPosition().name());
                bars.put("dockBar", perspective.getShowDockBar());
                bars.put("dockBarEast", perspective.isDockBarEast());
                out.put("bars", bars);
            }
            LayoutSettings layout = getSettings().getLayout();
            out.put("ignoreDocument", layout.isIgnoringDocumentLayout());
            out.put("showTitleBar", layout.showTitleBar());
            out.put("allowStyleBar", layout.isAllowingStyleBar());
            out.put("menuFont", getSettings().getFontSettings().getGuiFontSize());
            out.put("font", getSettings().getFontSettings().getAppFontSize());
            out.put("tooltipLanguage", tooltipLanguage);
            out.put("tooltipTimeout", tooltipTimeout);
            out.put("viewTooltips", getActiveEuclidianView().getAllowToolTips());
            out.put("algebraStyle", getAlgebraStyle().getNumericValue());
            out.put("cellStyle", getKernel().getAlgebraStyleSpreadsheet().getNumericValue());
            boolean[] columns = getSettings().getConstructionProtocol().getColsVisibility();
            List<Object> shown = new ArrayList<>();
            if (columns != null) {
                for (boolean column : columns) {
                    shown.add(column);
                }
            }
            out.put("protocolColumns", shown);
            out.put("onlyBreakpoints", getKernel().getConstruction().showOnlyBreakpoints());
            out.put("navigation", new ArrayList<>(navigation));
            out.put("keyboard", keyboard);
            return out;
        }

        String saved() {
            XMLStringBuilder sb = new XMLStringBuilder();
            new WindowLayout(this).getXml(sb, true);
            return sb.toString();
        }

        @Override
        public void updateKeyboardSettings(Map<String, String> attrs) {
            keyboard = new TreeMap<>(attrs);
        }

        @Override
        public void setTooltipLanguage(String language) {
            tooltipLanguage = language == null ? "" : language;
        }

        @Override
        public void setTooltipTimeout(int seconds) {
            tooltipTimeout = seconds;
        }

        @Override
        public void setShowConstructionProtocolNavigation(boolean show, int id,
                boolean playButton, double playDelay, boolean showProtButton) {
            navigation.add(List.of(show, id, playButton, playDelay, showProtButton));
        }
    }

    /** What writes the layout, without a window. */
    private static final class WindowLayout extends Layout {
        private final WindowApp app;

        WindowLayout(WindowApp app) {
            this.app = app;
            initializeCommon(app);
        }

        @Override
        public void settingsChanged(LayoutSettings settings) {
            // no window
        }

        @Override
        public Perspective createPerspective() {
            return app.getTmpPerspective();
        }

        @Override
        public boolean applyPerspective(Perspective perspective) {
            return false;
        }

        @Override
        public boolean isOnlyVisible(int viewID) {
            return false;
        }

        @Override
        public DockManager getDockManager() {
            return null;
        }
    }
}
