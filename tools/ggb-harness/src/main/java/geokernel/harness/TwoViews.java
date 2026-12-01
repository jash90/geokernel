package geokernel.harness;

import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.awt.GGraphics2D;
import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.euclidian.EuclidianView;
import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.io.layout.Perspective;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.EuclidianViewNoGui;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.kernel.geos.GeoPoint;
import org.geogebra.common.main.App;
import org.geogebra.common.main.settings.config.AppConfigDefault;

/**
 * Loads every .ggb of a directory into a GeoGebra with two graphics views,
 * runs the lines of the .txt of the same name (if there is one) and writes
 * the views, the objects in them and the window layout beside it.
 */
public final class TwoViews {

    private TwoViews() {
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("usage: TwoViews <directory of .ggb files>");
        }
        try (var files = Files.list(Path.of(args[0]))) {
            for (Path file : files.filter(p -> p.getFileName().toString().endsWith(".ggb")).sorted().toList()) {
                Path target = file.resolveSibling(file.getFileName() + ".snapshot");
                Files.writeString(target, Json.write(snapshot(file)), StandardCharsets.UTF_8);
            }
        }
    }

    private static Map<String, Object> snapshot(Path file) throws Exception {
        LocalizationCommon loc = new LocalizationCommon(2);
        loc.setResourceBundleControl(new Utf8Control());
        TwoViewApp app = new TwoViewApp(loc);
        GiacOracle.configure(app);
        try (InputStream in = Files.newInputStream(file)) {
            ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(in, false);
        }
        app.setUndoActive(true);
        Path lines = file.resolveSibling(file.getFileName().toString().replaceAll("\\.ggb$", ".txt"));
        if (Files.exists(lines)) {
            for (String line : Files.readAllLines(lines, StandardCharsets.UTF_8)) {
                var out = app.getKernel().getAlgebraProcessor()
                        .processAlgebraCommandNoExceptionsOrErrors(line, true);
                if (out == null) {
                    throw new IllegalStateException(line);
                }
            }
        }
        Map<String, Object> objects = new LinkedHashMap<>();
        for (GeoElement geo : app.getKernel().getConstruction().getGeoSetConstructionOrder()) {
            if (geo.isLabelSet()) {
                objects.put(geo.getLabelSimple(), object(geo));
            }
        }
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("objects", objects);
        result.put("active", app.getActiveEuclidianView().getViewID());
        result.put("views", List.of(view(app.getEuclidianView1()), view(app.second)));
        Perspective perspective = app.getTmpPerspective();
        result.put("layout", perspective == null ? null : perspective.getXml());
        return result;
    }

    private static Map<String, Object> object(GeoElement geo) {
        List<Object> numbers = new ArrayList<>();
        if (geo instanceof GeoPoint point) {
            numbers.add(point.getInhomX());
            numbers.add(point.getInhomY());
        } else if (geo instanceof GeoNumeric number) {
            numbers.add(number.getDouble());
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("numbers", numbers);
        out.put("views", List.of(geo.isVisibleInView(App.VIEW_EUCLIDIAN),
                geo.isVisibleInView(App.VIEW_EUCLIDIAN2)));
        return out;
    }

    private static Map<String, Object> view(EuclidianView view) {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("window", List.of(view.getXZero(), view.getYZero(), view.getXscale(), view.getYscale()));
        out.put("axes", List.of(view.getShowAxis(0), view.getShowAxis(1)));
        out.put("grid", view.getShowGrid());
        return out;
    }

    /** The application of AppCommon with the second graphics view shown. */
    private static final class TwoViewApp extends AppCommon {
        private final EuclidianView second;
        private EuclidianView active;

        TwoViewApp(LocalizationCommon loc) {
            super(loc, new AwtFactoryCommon(), new AppConfigDefault());
            var settings = getSettings().getEuclidian(2);
            settings.setPreferredSize(AwtFactory.getPrototype().newDimension(800, 600));
            GGraphics2D graphics = createGraphics();
            second = new EuclidianViewNoGui(newEuclidianController(getKernel()), 2, settings, graphics);
            active = getEuclidianView1();
        }

        @Override
        public EuclidianView getActiveEuclidianView() {
            return active == null ? getEuclidianView1() : active;
        }

        /** Commands change the active view only in a program with a window. */
        @Override
        public boolean isUsingFullGui() {
            return true;
        }

        @Override
        public void setActiveView(int id) {
            if (id == App.VIEW_EUCLIDIAN) {
                active = getEuclidianView1();
            } else if (id == App.VIEW_EUCLIDIAN2) {
                active = second;
            }
        }

        @Override
        public boolean hasEuclidianView2(int index) {
            return second != null && index == 1;
        }

        @Override
        public boolean hasEuclidianView2EitherShowingOrNot(int index) {
            return hasEuclidianView2(index);
        }

        @Override
        public boolean isShowingEuclidianView2(int index) {
            return hasEuclidianView2(index);
        }

        @Override
        public EuclidianView getEuclidianView2(int index) {
            return second;
        }
    }
}
