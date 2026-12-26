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
 *
 * <p>A case may also have `scale` (pixels a unit on the x and the y axis),
 * `thickness`, `line_type` and `opacity` of its object, `window` (x, y, width
 * and height of the only part probed, every pixel of it) and `then`: lines
 * run one after another, each with a measurement of its own.
 */
public final class KindHits {
    /** View size in pixels; the origin is at the centre, 50 pixels a unit. */
    static final int SIZE = 400;
    /** Distance between two probed pixels. */
    static final int STEP = 5;
    /** The capturing threshold of a mouse pointer. */
    static final int THRESHOLD = 3;
    /** Keys of a case that are written back only where it has them. */
    private static final List<String> OPTIONS =
            List.of("scale", "thickness", "line_type", "opacity", "window");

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

    private static void style(GeoElement geo, Map<?, ?> entry) {
        if (entry.get("thickness") instanceof Number thickness) {
            geo.setLineThickness(thickness.intValue());
        }
        if (entry.get("line_type") instanceof Number type) {
            geo.setLineType(type.intValue());
        }
        if (entry.get("opacity") instanceof Number opacity) {
            geo.setAlphaValue(opacity.doubleValue());
        }
    }

    /** Runs of hit pixels per probed row: [y, first x, last x]. */
    private static List<Object> hits(Drawable drawable, List<?> window) {
        int[] area = {0, 0, SIZE, SIZE};
        for (int i = 0; window != null && i < area.length; i++) {
            area[i] = ((Number) window.get(i)).intValue();
        }
        int step = window == null ? STEP : 1;
        int right = area[0] + area[2];
        List<Object> runs = new ArrayList<>();
        for (int y = area[1]; y <= area[1] + area[3]; y += step) {
            int start = -1;
            for (int x = area[0]; x <= right + step; x += step) {
                boolean hit = x <= right && drawable.hit(x, y, THRESHOLD);
                if (hit && start < 0) {
                    start = x;
                } else if (!hit && start >= 0) {
                    runs.add(List.of(y, start, x - step));
                    start = -1;
                }
            }
        }
        return runs;
    }

    private static Map<String, Object> record(Map<?, ?> entry) {
        Session session = new Session();
        EuclidianView view = view(session, SIZE);
        if (entry.get("scale") instanceof List<?> scale) {
            view.setCoordSystem(SIZE / 2.0, SIZE / 2.0,
                    ((Number) scale.get(0)).doubleValue(), ((Number) scale.get(1)).doubleValue());
        }
        run(session, entry);
        String target = (String) entry.get("target");
        GeoElement geo = session.kernel().lookupLabel(target);
        if (geo != null) {
            style(geo, entry);
        }
        view.updateAllDrawables(true);
        Map<String, Object> result = new LinkedHashMap<>();
        result.put("id", entry.get("id"));
        result.put("script", entry.get("script"));
        result.put("target", target);
        for (String key : OPTIONS) {
            if (entry.containsKey(key)) {
                result.put(key, entry.get(key));
            }
        }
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
        List<?> window = (List<?>) entry.get("window");
        result.put("hits", shown ? hits(drawable, window) : List.of());
        if (entry.get("then") instanceof List<?> lines) {
            List<Object> later = new ArrayList<>();
            for (Object line : lines) {
                run(session, Map.of("script", List.of(line)));
                view.updateAllDrawables(true);
                geo = session.kernel().lookupLabel(target);
                drawable = (Drawable) view.getDrawableFor(geo);
                shown = drawable != null && drawable.isEuclidianVisible();
                Map<String, Object> state = new LinkedHashMap<>();
                state.put("line", line);
                state.put("shown", shown);
                state.put("hits", shown ? hits(drawable, window) : List.of());
                later.add(state);
            }
            result.put("then", later);
        }
        return result;
    }
}
