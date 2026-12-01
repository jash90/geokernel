package geokernel.harness;

import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.io.XMLStringBuilder;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.headless.Utf8Control;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.main.settings.config.AppConfigDefault;

/**
 * Loads every .ggb of a directory into a fresh GeoGebra, runs the lines of a
 * text file of the same name with the ending {@code .txt} (if there is one)
 * and writes beside it what the application would save now: the document with
 * its options, the default styles, and the elements the lines made.
 */
public final class OptionsSnapshot {

    private OptionsSnapshot() {
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            throw new IllegalArgumentException("usage: OptionsSnapshot <directory of .ggb files>");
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
        AppCommon app = new AppCommon(loc, new AwtFactoryCommon(), new AppConfigDefault());
        GiacOracle.configure(app);
        // the reader reads the default styles of the archive with this flag
        app.getKernel().setElementDefaultAllowed(true);
        try (InputStream in = Files.newInputStream(file)) {
            ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(in, false);
        }
        app.setUndoActive(true);
        List<Object> made = new ArrayList<>();
        Path lines = file.resolveSibling(file.getFileName().toString().replaceAll("\\.ggb$", ".txt"));
        if (Files.exists(lines)) {
            for (String line : Files.readAllLines(lines, StandardCharsets.UTF_8)) {
                var out = app.getKernel().getAlgebraProcessor()
                        .processAlgebraCommandNoExceptionsOrErrors(line, true);
                if (out == null || out.length == 0) {
                    throw new IllegalStateException(line);
                }
                for (var geo : out) {
                    made.add(element((GeoElement) geo));
                }
            }
        }
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("document", app.getXMLio().getFullXML());
        var defaults = new XMLStringBuilder();
        app.getKernel().getConstruction().getConstructionDefaults().getDefaultsXML(defaults);
        result.put("defaults", defaults.toString());
        result.put("made", made);
        return result;
    }

    private static Map<String, Object> element(GeoElement geo) {
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("label", geo.getLabelSimple());
        out.put("type", geo.getGeoClassType().xmlName);
        out.put("xml", geo.getStyleXML());
        out.put("autoColor", geo.isAutoColor());
        out.put("labelVisible", geo.isLabelVisible());
        return out;
    }
}
