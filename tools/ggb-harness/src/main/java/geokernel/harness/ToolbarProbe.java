package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.cas.view.CASView;
import org.geogebra.common.euclidian.EuclidianConstants;
import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.gui.CustomizeToolbarModel;
import org.geogebra.common.gui.GuiManager;
import org.geogebra.common.gui.Layout;
import org.geogebra.common.gui.toolbar.ToolBar;
import org.geogebra.common.gui.toolbar.ToolbarItem;
import org.geogebra.common.io.layout.DockPanelData;
import org.geogebra.common.io.layout.Perspective;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.Macro;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.util.debug.Log;
import org.mockito.Mockito;

/** Records the definitions of toolbars: what they parse to, the defaults, and what files keep of them. */
public final class ToolbarProbe {
    private ToolbarProbe() {
    }

    private static final class Probe extends AppCommon {
        Probe() {
            super(localization(), new AwtFactoryCommon(), new AppConfigDefault());
            // a logged exception ends the headless program, not the desktop one
            Log.setLogger(new Log() {
                @Override
                public void print(Level level, Object entry) {
                    // nothing is shown
                }
            });
        }

        private static LocalizationCommon localization() {
            var loc = new LocalizationCommon(2);
            loc.setResourceBundleControl(new Utf8Control());
            return loc;
        }

        /** The desktop has the tools that the web has not. */
        @Override
        public boolean isHTML5Applet() {
            return false;
        }
    }

    public static void main(String[] args) throws Exception {
        if (args[0].equals("--open")) {
            open(Path.of(args[1]));
            return;
        }
        var input = (Map<?, ?>) Json.parse(Files.readString(Path.of(args[0])));
        var output = new LinkedHashMap<String, Object>();
        output.put("commit", args[2]);
        output.put("defaults", defaults());
        output.put("names", names());
        var definitions = new ArrayList<Object>();
        for (Object text : (List<?>) input.get("definitions")) {
            definitions.add(definition(text.toString()));
        }
        output.put("definitions", definitions);
        var refreshed = new ArrayList<Object>();
        for (Object entry : (List<?>) input.get("refreshed")) {
            refreshed.add(refreshed((Map<?, ?>) entry));
        }
        output.put("refreshed", refreshed);
        var files = new ArrayList<Object>();
        for (Object entry : (List<?>) input.get("files")) {
            files.add(file((Map<?, ?>) entry));
        }
        output.put("files", files);
        Files.writeString(Path.of(args[1]), Json.write(output));
    }

    /** Opens every .ggb of a directory and writes what it keeps of the toolbars. */
    private static void open(Path directory) throws Exception {
        List<Path> files;
        try (var listed = Files.list(directory)) {
            files = listed.filter(path -> path.toString().endsWith(".ggb")).sorted().toList();
        }
        for (Path file : files) {
            var app = new Probe();
            try (var input = Files.newInputStream(file)) {
                ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(input, false);
            }
            Files.writeString(Path.of(file + ".toolbars"), Json.write(perspective(app)));
        }
    }

    private static Map<String, Object> defaults() {
        var app = new Probe();
        var result = new LinkedHashMap<String, Object>();
        result.put("general", ToolBar.getAllToolsNoMacros(false, false, false));
        result.put("plane", ToolBar.getAllToolsNoMacrosForPlane());
        result.put("space", ToolBar.getAllToolsNoMacros3D(app));
        result.put("cas", CASView.TOOLBAR_DEFINITION_D);
        Layout layout = Mockito.mock(Layout.class, Mockito.CALLS_REAL_METHODS);
        layout.initializeDefaultPerspectives(app, 0.25);
        var perspectives = new ArrayList<Object>();
        for (int i = 0; i < layout.getDefaultPerspectivesLength(); i++) {
            Perspective perspective = layout.getDefaultPerspectives(i);
            if (perspective != null) {
                perspectives.add(of(perspective));
            }
        }
        result.put("perspectives", perspectives);
        return result;
    }

    /** The modes that have a name, which a toolbar draws. */
    private static Map<String, Object> names() {
        var result = new LinkedHashMap<String, Object>();
        for (int mode = 0; mode < EuclidianConstants.MACRO_MODE_ID_OFFSET; mode++) {
            String name = EuclidianConstants.getModeText(mode);
            if (!name.isEmpty()) {
                result.put(Integer.toString(mode), name);
            }
        }
        return result;
    }

    private static Map<String, Object> definition(String text) {
        var result = new LinkedHashMap<String, Object>();
        result.put("text", text);
        try {
            var menus = new ArrayList<Object>();
            for (ToolbarItem item : ToolBar.parseToolbarString(text)) {
                menus.add(new ArrayList<Object>(item.getMenu()));
            }
            result.put("menus", menus);
        } catch (NumberFormatException error) {
            result.put("menus", null);
        }
        result.put("tools", new ArrayList<Object>(CustomizeToolbarModel.generateToolsVector(text)));
        result.put("default", ToolBar.isDefaultToolbar(text));
        result.put("added", ToolBar.addMode(text, EuclidianConstants.MACRO_MODE_ID_OFFSET + 1));
        return result;
    }

    /** The definition after the custom tools were put into it. */
    private static Map<String, Object> refreshed(Map<?, ?> spec) {
        var app = new Probe();
        var kernel = app.getKernel();
        int made = 0;
        for (Object entry : (List<?>) spec.get("tools")) {
            var tool = (Map<?, ?>) entry;
            var macro = new Macro(kernel, "Tool" + ++made);
            macro.setShowInToolBar(Boolean.TRUE.equals(tool.get("shown")));
            if (tool.get("view") != null) {
                macro.setViewId(((Number) tool.get("view")).intValue());
            }
            kernel.addMacro(macro);
        }
        var gui = Mockito.mock(GuiManager.class,
                Mockito.withSettings().useConstructor(app).defaultAnswer(Mockito.CALLS_REAL_METHODS));
        int active = ((Number) spec.get("active")).intValue();
        Mockito.doReturn(active).when(gui).getActiveToolbarId();
        String text = spec.get("text").toString();
        var result = new LinkedHashMap<String, Object>();
        result.put("text", text);
        result.put("active", active);
        result.put("tools", spec.get("tools"));
        result.put("result", gui.refreshCustomToolsInToolBar(text));
        result.put("all", ToolBar.getAllTools(app));
        return result;
    }

    private static Map<String, Object> file(Map<?, ?> spec) throws Exception {
        var app = new Probe();
        String xml = spec.get("xml").toString();
        app.getXMLio().processXMLString(xml, true, false);
        var result = new LinkedHashMap<String, Object>();
        result.put("id", spec.get("id"));
        result.put("xml", xml);
        result.put("read", perspective(app));
        // once more, from what was written
        Perspective written = app.getTmpPerspective();
        if (written != null) {
            String again = "<geogebra format=\"5.0\"><gui><perspectives>" + written.getXml()
                    + "</perspectives></gui><construction/></geogebra>";
            var other = new Probe();
            other.getXMLio().processXMLString(again, true, false);
            result.put("reloaded", perspective(other));
        }
        return result;
    }

    private static Map<String, Object> perspective(Probe app) {
        Perspective perspective = app.getTmpPerspective();
        return perspective == null ? null : of(perspective);
    }

    private static Map<String, Object> of(Perspective perspective) {
        var result = new LinkedHashMap<String, Object>();
        result.put("items", perspective.getToolbarDefinition());
        result.put("show", perspective.getShowToolBar());
        result.put("position", perspective.getToolBarPosition());
        result.put("help", perspective.getShowToolBarHelp());
        var views = new LinkedHashMap<String, Object>();
        if (perspective.getDockPanelData() != null) {
            for (DockPanelData panel : perspective.getDockPanelData()) {
                views.put(Integer.toString(panel.getViewId()), panel.getToolbarString());
            }
        }
        result.put("views", views);
        for (String line : perspective.getXml().split("\n")) {
            if (line.trim().startsWith("<toolbar")) {
                result.put("xml", line.trim());
            }
        }
        return result;
    }
}
