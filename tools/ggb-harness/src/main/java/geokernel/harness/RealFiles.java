package geokernel.harness;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.math.BigDecimal;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Objects;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.ZipFile;

import javax.imageio.ImageIO;

import org.geogebra.common.awt.MyImage;
import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.geos.GeoInputBox;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.common.main.App;
import org.geogebra.common.main.error.ErrorHandler;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.plugin.EventType;
import org.geogebra.common.plugin.ScriptType;
import org.geogebra.common.util.AsyncOperation;
import org.geogebra.common.util.debug.Log;

/**
 * Opens every .ggb of a directory tree in a fresh headless app and records, per file, what the
 * reference makes of it: every labelled object (kind, definition, values, presentation and the
 * XML it saves back), then the state after deterministic steps that stand in for animation
 * (each slider set across its range with SetValue and set back) and after each click script.
 * Nothing runs on the wall clock: the headless timer only fires when flushed.
 */
public final class RealFiles {
    /** The fractions of a slider's range that the steps set. */
    private static final double[] FRACTIONS = {0, 0.37, 1};

    private RealFiles() {
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 3) {
            throw new IllegalArgumentException("usage: RealFiles <corpus> <recordings> <commit>");
        }
        Path corpus = Path.of(args[0]).toAbsolutePath().normalize();
        Path out = Path.of(args[1]).toAbsolutePath().normalize();
        String commit = args[2];
        // An infinite sample is recorded as such, not as an undefined one.
        Session.recordInfinity = true;
        List<Path> files;
        try (var walk = Files.walk(corpus)) {
            files = walk.filter(p -> p.getFileName().toString().endsWith(".ggb"))
                    .filter(p -> !p.toAbsolutePath().normalize().startsWith(out)).sorted().toList();
        }
        for (Path file : files) {
            String relative = corpus.relativize(file).toString().replace('\\', '/');
            Path target = out.resolve(relative + ".json");
            Files.createDirectories(target.getParent());
            Map<String, Object> recording;
            try {
                recording = record(file);
            } catch (Exception | AssertionError | StackOverflowError error) {
                recording = new LinkedHashMap<>();
                recording.put("status", "failed");
                recording.put("error", error.toString());
            }
            recording.put("file", relative);
            recording.put("commit", commit);
            // the encoding of the snapshots: infinite samples are signed
            recording.put("schema", 5L);
            Files.writeString(target, Json.write(recording), StandardCharsets.UTF_8);
            System.out.println(relative + ": " + recording.get("status"));
        }
    }

    /** Collects what GeoGebra reports while loading and while a step runs. */
    private static final class Reports implements ErrorHandler {
        final List<Object> all = new ArrayList<>();

        void add(String message) {
            all.add(message);
        }

        @Override
        public void showError(String msg) {
            add(Objects.toString(msg));
        }

        @Override
        public void showCommandError(String command, String message) {
            add(command + ": " + message);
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

    private static Map<String, Object> record(Path file) throws Exception {
        try (var archive = new ZipFile(file.toFile())) {
            return record(file, archive);
        }
    }

    private static Map<String, Object> record(Path file, ZipFile archive) throws Exception {
        Reports reports = new Reports();
        LocalizationCommon loc = new LocalizationCommon(2);
        loc.setResourceBundleControl(new Utf8Control());
        AppCommon app = new AppCommon(loc, new AwtFactoryCommon(), new AppConfigDefault()) {
            @Override
            public MyImage getExternalImageAdapter(String name, int width, int height) {
                var entry = name == null || name.isEmpty() ? null : archive.getEntry(name);
                if (entry == null) {
                    return super.getExternalImageAdapter(name, width, height);
                }
                try (var input = archive.getInputStream(entry)) {
                    var bitmap = ImageIO.read(input);
                    return bitmap == null ? super.getExternalImageAdapter(name, width, height)
                            : super.getExternalImageAdapter(name, bitmap.getWidth(), bitmap.getHeight());
                } catch (IOException error) {
                    throw new UncheckedIOException(error);
                }
            }

            @Override
            protected void showErrorDialog(String message) {
                reports.add(message);
            }

            @Override
            public void showError(String message) {
                reports.add(message);
            }

            @Override
            public void showError(String message, String detail) {
                reports.add(message + ": " + detail);
            }
        };
        Log.setLogger(new Log() {
            @Override
            public void print(Level level, Object message) {
                String text = Objects.toString(message);
                if (level.compareTo(Level.WARN) <= 0 || message instanceof Throwable
                        || text.toLowerCase(Locale.ROOT).contains("unknown tag")) {
                    reports.add(level + ": " + text);
                }
            }
        });
        GiacOracle.configure(app);
        // Random numbers drawn on loading and by scripts repeat from run to run.
        app.setRandomSeed(1);
        String xml;
        try (var input = archive.getInputStream(Objects.requireNonNull(
                archive.getEntry("geogebra.xml"), "no geogebra.xml"))) {
            xml = new String(input.readAllBytes(), StandardCharsets.UTF_8);
        }
        try (InputStream in = Files.newInputStream(file)) {
            ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(in, false);
        }
        var kernel = app.getKernel();
        var construction = kernel.getConstruction();

        Map<String, Object> recording = new LinkedHashMap<>();
        recording.put("version", attribute(xml, "<geogebra\\b[^>]*\\bversion=\"([^\"]*)\""));
        recording.put("reported_loading", new ArrayList<>(reports.all));
        reports.all.clear();

        List<GeoElement> labelled = new ArrayList<>();
        for (GeoElement geo : construction.getGeoSetConstructionOrder()) {
            if (geo.isLabelSet()) {
                labelled.add(geo);
            }
        }
        // What the file holds beside the 2D construction.
        Map<String, Object> content = new LinkedHashMap<>();
        content.put("elements_3d", count(xml, "<element type=\"[a-z]*3d\"")
                + count(xml, "<element type=\"(plane|quadric|quadricpart|quadriclimited|polyhedron|net|surfacecartesian|implicitsurface)\""));
        content.put("cas_cells", count(xml, "<cascell\\b"));
        long shown2d = labelled.stream()
                .filter(geo -> geo.isEuclidianVisible() && geo.isVisibleInView(App.VIEW_EUCLIDIAN)).count();
        content.put("shown_in_graphics", shown2d);
        recording.put("content", content);
        boolean otherViews = (long) content.get("elements_3d") > 0 || (long) content.get("cas_cells") > 0;
        recording.put("status", otherViews && shown2d == 0 ? "3d-cas" : "ok");

        Map<String, Object> objects = new LinkedHashMap<>();
        List<String> javascript = new ArrayList<>();
        List<String> clicks = new ArrayList<>();
        for (GeoElement geo : labelled) {
            String label = geo.getLabelSimple();
            Map<String, Object> object = new LinkedHashMap<>();
            object.put("class", geo.getTypeString());
            object.put("random", isRandom(geo) || geo.getAllPredecessors().stream().anyMatch(RealFiles::isRandom));
            object.put("definition", guarded(() -> geo.getDefinition(StringTemplate.defaultTemplate)));
            // Reading the style sets the animation speed of a number that has none
            // (GeoNumeric.getAnimationSpeed), and getXML then writes an animation tag.
            var savedXml = guarded(geo::getXML);
            object.put("style", guarded(() -> ExportSnapshot.describeStyle(geo)));
            object.put("xml", savedXml);
            objects.put(label, object);
            for (EventType type : new EventType[] {EventType.CLICK, EventType.UPDATE}) {
                var script = geo.getScript(type);
                if (script != null && script.getType() == ScriptType.JAVASCRIPT) {
                    javascript.add(label);
                }
            }
            var click = geo.getScript(EventType.CLICK);
            if (click != null && click.getType() == ScriptType.GGBSCRIPT) {
                clicks.add(label);
            }
        }
        recording.put("objects", objects);
        recording.put("javascript", javascript);

        List<Object> steps = new ArrayList<>();
        List<Object> states = new ArrayList<>();
        states.add(state(construction.getGeoSetConstructionOrder(), reports));
        for (GeoElement geo : labelled) {
            if (!(geo instanceof GeoNumeric number) || !number.isIndependent()
                    || !number.isIntervalMinActive() || !number.isIntervalMaxActive()) {
                continue;
            }
            double original = number.getValue();
            double min = number.getIntervalMin();
            double max = number.getIntervalMax();
            if (!Double.isFinite(original) || !Double.isFinite(min) || !Double.isFinite(max)) {
                continue;
            }
            String label = geo.getLabelSimple();
            List<Double> values = new ArrayList<>();
            for (double fraction : FRACTIONS) {
                values.add(min + fraction * (max - min));
            }
            values.add(original);
            for (double value : values) {
                String line = "SetValue(" + label + ", " + plain(value) + ")";
                Map<String, Object> step = new LinkedHashMap<>();
                step.put("line", line);
                reports.all.clear();
                app.getKernel().getAlgebraProcessor()
                        .processAlgebraCommandNoExceptionHandling(line, false, reports, false, null);
                step.put("reported", new ArrayList<>(reports.all));
                steps.add(step);
                states.add(state(construction.getGeoSetConstructionOrder(), reports));
            }
        }
        for (String label : clicks) {
            GeoElement geo = kernel.lookupLabel(label);
            Map<String, Object> step = new LinkedHashMap<>();
            step.put("click", label);
            reports.all.clear();
            if (geo != null) {
                if (geo instanceof GeoInputBox box) {
                    box.textSubmitted();
                } else {
                    geo.runClickScripts(null);
                }
            }
            step.put("reported", new ArrayList<>(reports.all));
            steps.add(step);
            states.add(state(construction.getGeoSetConstructionOrder(), reports));
        }
        recording.put("steps", steps);
        recording.put("states", states);
        return recording;
    }

    /** The values and drawn presentation of every labelled object. */
    private static Map<String, Object> state(Iterable<GeoElement> geos, Reports reports) {
        Map<String, Object> state = new LinkedHashMap<>();
        for (GeoElement geo : geos) {
            if (!geo.isLabelSet()) {
                continue;
            }
            Map<String, Object> fields = new LinkedHashMap<>();
            fields.put("value", guarded(() -> ExportSnapshot.describe(geo)));
            fields.put("defined", geo.isDefined());
            fields.put("visible", geo.isEuclidianVisible());
            fields.put("value_string", guarded(() -> geo.toValueString(StringTemplate.defaultTemplate)));
            fields.put("caption", geo.getRawCaption() == null ? null
                    : guarded(() -> geo.getCaption(StringTemplate.defaultTemplate)));
            state.put(geo.getLabelSimple(), fields);
        }
        return state;
    }

    private static boolean isRandom(GeoElement geo) {
        return geo.isRandomGeo() || geo instanceof GeoNumeric number && number.isRandom();
    }

    private interface Getter {
        Object get() throws Exception;
    }

    /** A getter's result, or what it threw: one object must not stop the file. */
    private static Object guarded(Getter getter) {
        try {
            return stable(getter.get());
        } catch (Exception | AssertionError | StackOverflowError error) {
            return Map.of("error", error.toString());
        }
    }

    /** The value with every map that has no order of its own sorted by key (`Map.of` iterates
     * in an order that changes from run to run). */
    private static Object stable(Object value) {
        if (value instanceof Map<?, ?> map) {
            Map<Object, Object> copy = map instanceof LinkedHashMap ? new LinkedHashMap<>()
                    : new java.util.TreeMap<>();
            map.forEach((key, item) -> copy.put(key, stable(item)));
            return copy;
        }
        if (value instanceof List<?> list) {
            List<Object> copy = new ArrayList<>();
            list.forEach(item -> copy.add(stable(item)));
            return copy;
        }
        return value;
    }

    /** A decimal the parser reads back as the same double, without an exponent. */
    static String plain(double value) {
        return new BigDecimal(Double.toString(value)).toPlainString();
    }

    private static long count(String xml, String regex) {
        Matcher matcher = Pattern.compile(regex).matcher(xml);
        long n = 0;
        while (matcher.find()) {
            n++;
        }
        return n;
    }

    private static String attribute(String xml, String regex) {
        Matcher matcher = Pattern.compile(regex).matcher(xml);
        return matcher.find() ? matcher.group(1) : null;
    }
}
