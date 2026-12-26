package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.euclidian.Drawable;
import org.geogebra.common.euclidian.EuclidianView;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.kernel.StringTemplate;
import org.geogebra.common.kernel.geos.GeoElement;

/**
 * Whether the graphics view shows an object, the pixels that hit it and its
 * texts, for the kind cells of docs/kinds.csv; and the labels in the view.
 */
public final class KindHits {
    /** View size in pixels; the origin is at the centre, 50 pixels a unit. */
    static final int SIZE = 400;
    /** Distance between two probed pixels. */
    static final int STEP = 5;
    /** The capturing threshold of a mouse pointer. */
    static final int THRESHOLD = 3;

    private KindHits() {
    }

    public static void main(String[] args) throws Exception {
        Map<?, ?> input = (Map<?, ?>) Json.parse(Files.readString(Path.of(args[0])));
        List<Object> cases = new ArrayList<>();
        for (Object item : (List<?>) input.get("cases")) {
            cases.add(record((Map<?, ?>) item));
        }
        Map<String, Object> output = new LinkedHashMap<>();
        output.put("geogebra", args[2]);
        output.put("size", SIZE);
        output.put("step", STEP);
        output.put("threshold", THRESHOLD);
        output.put("cases", cases);
        List<Object> labels = new ArrayList<>();
        for (Object item : (List<?>) input.get("labels")) {
            labels.add(recordLabel((Map<?, ?>) item));
        }
        output.put("labels", labels);
        Files.writeString(Path.of(args[1]), Json.write(output));
    }

    private static EuclidianView view(Session session, int width) {
        AppCommon app = (AppCommon) session.kernel().getApplication();
        app.setAppletFlag(false);
        EuclidianView view = app.getActiveEuclidianView();
        view.setPreferredSize(AwtFactory.getPrototype().newDimension(width, SIZE));
        view.setCoordSystem(SIZE / 2.0, SIZE / 2.0, 50, 50);
        return view;
    }

    /** The algebra input, without the corpus checks of Session.run. */
    private static void run(Session session, Map<?, ?> entry) {
        for (Object line : (List<?>) entry.get("script")) {
            if (session.kernel().getAlgebraProcessor().processAlgebraCommand((String) line, false)
                    == null) {
                throw new IllegalArgumentException("Could not run " + line);
            }
        }
    }

    /** The text of the label of an object whose label is on, and its place. */
    private static Map<String, Object> recordLabel(Map<?, ?> entry) {
        Session session = new Session();
        int width = ((Number) entry.get("width")).intValue();
        EuclidianView view = view(session, width);
        run(session, entry);
        GeoElement geo = session.kernel().lookupLabel((String) entry.get("target"));
        boolean shown = geo.isLabelVisible();
        geo.setLabelVisible(true);
        List<?> offset = (List<?>) entry.get("offset");
        if (offset != null) {
            geo.labelOffsetX = ((Number) offset.get(0)).intValue();
            geo.labelOffsetY = ((Number) offset.get(1)).intValue();
        }
        view.updateAllDrawables(true);
        Drawable drawable = (Drawable) view.getDrawableFor(geo);
        Map<String, Object> result = new LinkedHashMap<>();
        for (Map.Entry<?, ?> part : entry.entrySet()) {
            result.put((String) part.getKey(), part.getValue());
        }
        result.put("label_shown", shown);
        result.put("drawn", drawable.isEuclidianVisible());
        result.put("font_size", view.getFontSize());
        result.put("x_label", drawable.xLabel);
        result.put("y_label", drawable.yLabel);
        result.put("label_desc", drawable.labelDesc);
        return result;
    }

    private static Map<String, Object> record(Map<?, ?> entry) {
        Session session = new Session();
        EuclidianView view = view(session, SIZE);
        run(session, entry);
        view.updateAllDrawables(true);
        String target = (String) entry.get("target");
        GeoElement geo = session.kernel().lookupLabel(target);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("id", entry.get("id"));
        result.put("script", entry.get("script"));
        result.put("target", target);
        if (geo == null) {
            result.put("missing", true);
            return result;
        }
        Drawable drawable = (Drawable) view.getDrawableFor(geo);
        boolean shown = drawable != null && drawable.isEuclidianVisible();
        result.put("class", geo.getGeoClassType().name());
        result.put("defined", geo.isDefined());
        result.put("euclidian_visible", geo.isEuclidianVisible());
        result.put("drawable", drawable != null);
        result.put("shown", shown);
        result.put("value", geo.toValueString(StringTemplate.defaultTemplate));
        result.put("algebra", geo.getAlgebraDescriptionDefault());
        // Runs of hit pixels per probed row: [y, first x, last x].
        List<Object> runs = new ArrayList<>();
        if (shown) {
            for (int y = 0; y <= SIZE; y += STEP) {
                int start = -1;
                for (int x = 0; x <= SIZE + STEP; x += STEP) {
                    boolean hit = x <= SIZE && drawable.hit(x, y, THRESHOLD);
                    if (hit && start < 0) {
                        start = x;
                    } else if (!hit && start >= 0) {
                        runs.add(List.of(y, start, x - STEP));
                        start = -1;
                    }
                }
            }
        }
        result.put("hits", runs);
        return result;
    }
}
