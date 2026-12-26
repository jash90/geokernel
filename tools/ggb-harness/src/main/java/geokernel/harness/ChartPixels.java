package geokernel.harness;

import java.awt.Graphics2D;
import java.awt.Image;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipFile;
import javax.imageio.ImageIO;

import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.awt.GBasicStroke;
import org.geogebra.common.awt.GColor;
import org.geogebra.common.awt.GDimension;
import org.geogebra.common.awt.GFont;
import org.geogebra.common.awt.GGraphics2D;
import org.geogebra.common.awt.GRectangle;
import org.geogebra.common.awt.MyImage;
import org.geogebra.common.euclidian.DrawEquation;
import org.geogebra.common.euclidian.EuclidianStatic;
import org.geogebra.common.euclidian.EuclidianView;
import org.geogebra.common.euclidian.ViewTextField;
import org.geogebra.common.euclidian.draw.DrawInputBox;
import org.geogebra.common.gui.inputfield.AutoCompleteTextField;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.DrawEquationStub;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.geos.GeoElementGraphicsAdapter;
import org.geogebra.common.kernel.kernelND.GeoElementND;
import org.geogebra.common.main.App;
import org.geogebra.common.main.GeoGebraColorConstants;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.plugin.EuclidianStyleConstants;
import org.geogebra.desktop.awt.AwtFactoryD;
import org.geogebra.desktop.awt.GBufferedImageD;
import org.geogebra.desktop.awt.ImageD;

/**
 * The colours the reference view paints at named pixels of saved files, drawn
 * by the desktop AWT factory without axes and grid.
 *
 * <p>Usage: {@code ChartPixels <inputs.json> <saved dir> <out.txt> <revision>
 * [picture dir]}. With a picture directory the whole views are written too.
 *
 * <p>An entry with {@code boxes} gets a line {@code box LABEL left top right
 * bottom} for each of these input boxes: the pixels that hit the painted box.
 * Its {@code formula} is the size every formula is said to have, since the
 * formula renderer is not part of this program; a formula is a green block,
 * and {@code formula LABEL left top} is its corner.
 */
public final class ChartPixels {
    /** View size in pixels; the origin is at the centre, 50 pixels a unit. */
    private static final int SIZE = 600;

    private ChartPixels() {
    }

    public static void main(String[] args) throws Exception {
        Map<?, ?> input = (Map<?, ?>) Json.parse(Files.readString(Path.of(args[0])));
        List<String> lines = new ArrayList<>();
        lines.add("GeoGebra " + args[3] + ", a view of " + SIZE + " pixels");
        for (Object item : (List<?>) input.get("cases")) {
            Map<?, ?> entry = (Map<?, ?>) item;
            String name = (String) entry.get("file");
            Formulas formulas = new Formulas((List<?>) entry.get("formula"));
            EuclidianView view = open(Path.of(args[1]).resolve(name), formulas);
            BufferedImage image = draw(view);
            if (args.length > 4) {
                ImageIO.write(image, "png", Path.of(args[4]).resolve(name + ".png").toFile());
            }
            lines.add("file " + name);
            for (Map.Entry<?, ?> point : ((Map<?, ?>) entry.get("points")).entrySet()) {
                List<?> at = (List<?>) point.getValue();
                int x = ((Number) at.get(0)).intValue();
                int y = ((Number) at.get(1)).intValue();
                lines.add(String.format("%d %d %06x %s", x, y, image.getRGB(x, y) & 0xffffff,
                        point.getKey()));
            }
            if (entry.get("boxes") instanceof List<?> labels) {
                for (Object label : labels) {
                    addBox(view, (String) label, formulas, lines);
                }
            }
        }
        Files.writeString(Path.of(args[2]), String.join("\n", lines) + "\n");
    }

    private static void addBox(EuclidianView view, String label, Formulas formulas,
            List<String> lines) {
        var geo = view.getApplication().getKernel().lookupLabel(label);
        var box = (DrawInputBox) view.getDrawableFor(geo);
        int left = SIZE;
        int top = SIZE;
        int right = 0;
        int bottom = 0;
        for (int y = 0; y < SIZE; y++) {
            for (int x = 0; x < SIZE; x++) {
                if (box.hit(x, y, 3)) {
                    left = Math.min(left, x);
                    top = Math.min(top, y);
                    right = Math.max(right, x + 1);
                    bottom = Math.max(bottom, y + 1);
                }
            }
        }
        lines.add(String.format("box %s %d %d %d %d", label, left, top, right, bottom));
        int[] corner = formulas.corners.get(label);
        if (corner != null) {
            lines.add(String.format("formula %s %d %d", label, corner[0], corner[1]));
        }
    }

    private static EuclidianView open(Path file, Formulas formulas) throws Exception {
        if (!file.toString().endsWith(".ggb")) {
            AppCommon app = app(null, formulas);
            app.getXMLio().processXMLString(Files.readString(file), true, false);
            return app.getActiveEuclidianView();
        }
        try (var input = Files.newInputStream(file)) {
            AppCommon app = app(file, formulas);
            ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(input, false);
            return app.getActiveEuclidianView();
        }
    }

    private static BufferedImage draw(EuclidianView view) {
        // the size of the desktop program, which the headless one saves as 12
        view.getApplication().setFontSize(16, true);
        view.setPreferredSize(AwtFactory.getPrototype().newDimension(SIZE, SIZE));
        view.setCoordSystem(SIZE / 2.0, SIZE / 2.0, 50, 50);
        view.setShowAxes(false, false);
        view.showGrid(false);
        view.updateAllDrawables(true);
        return GBufferedImageD.getAwtBufferedImage(view.getExportImage(1));
    }

    private static AppCommon app(Path archive, Formulas formulas) {
        AppCommon app = new AppCommon(new LocalizationCommon(2), new AwtFactoryD(),
                new AppConfigDefault()) {
            @Override
            public DrawEquation getDrawEquation() {
                return formulas;
            }

            /** The picture of a fill is read when it is first drawn, as `GeoElementGraphicsAdapterD` does. */
            @Override
            public GeoElementGraphicsAdapter newGeoElementGraphicsAdapter() {
                return new GeoElementGraphicsAdapter() {
                    @Override
                    public MyImage getFillImage() {
                        if (image == null && !imageFileName.isEmpty()) {
                            image = getExternalImageAdapter(imageFileName, 0, 0);
                        }
                        return image;
                    }

                    @Override
                    public void setImageFileName(String name) {
                        setFillImage(name);
                    }

                    @Override
                    public void convertToSaveableFormat() {
                        // nothing is saved
                    }
                };
            }

            @Override
            public MyImage getExternalImageAdapter(String name, int width, int height) {
                if (archive == null || name == null) {
                    return null;
                }
                try (var zip = new ZipFile(archive.toFile())) {
                    var entry = zip.getEntry(name);
                    if (entry == null) {
                        return null;
                    }
                    return new Picture(name.endsWith(".svg") ? null
                            : ImageIO.read(zip.getInputStream(entry)));
                } catch (IOException error) {
                    throw new UncheckedIOException(error);
                }
            }
        };
        app.setAppletFlag(false);
        app.getActiveEuclidianView().setViewTextField(new Fields());
        return app;
    }

    /** Formulas of one declared size, painted as blocks. */
    private static final class Formulas extends DrawEquationStub {
        private final int width;
        private final int height;
        private final Map<String, int[]> corners = new HashMap<>();

        Formulas(List<?> size) {
            width = size == null ? 0 : ((Number) size.get(0)).intValue();
            height = size == null ? 0 : ((Number) size.get(1)).intValue();
        }

        @Override
        public GDimension measureEquation(App app, String text, GFont font, boolean serif) {
            return AwtFactory.getPrototype().newDimension(width, height);
        }

        @Override
        public GDimension drawEquation(App app, GeoElementND geo, GGraphics2D g2, int x, int y,
                String text, GFont font, boolean serif, GColor fgColor, GColor bgColor,
                boolean useCache, boolean updateAgain, Runnable callback) {
            g2.setPaint(GColor.newColor(0, 128, 0));
            g2.fillRect(x, y, width, height);
            corners.put(geo.getLabelSimple(), new int[] {x, y});
            return measureEquation(app, text, font, serif);
        }
    }

    /**
     * The text field of a view, which paints the bounds of its input boxes as
     * {@code AutoCompleteTextFieldD.drawBounds} does; that class needs the
     * whole desktop program.
     */
    private static final class Fields extends ViewTextField {
        private DrawInputBox box;
        private final AutoCompleteTextField field = (AutoCompleteTextField) Proxy.newProxyInstance(
                ChartPixels.class.getClassLoader(), new Class<?>[] {AutoCompleteTextField.class},
                (proxy, method, args) -> {
                    if (method.getName().equals("drawBounds") && args.length == 3) {
                        paint((GGraphics2D) args[0], (GColor) args[1], (GRectangle) args[2]);
                    }
                    Class<?> type = method.getReturnType();
                    if (type == boolean.class) {
                        return false;
                    }
                    return type == int.class ? (Object) 0 : type == String.class ? "" : null;
                });

        private void paint(GGraphics2D g2, GColor background, GRectangle bounds) {
            GColor color = box.hasError() ? GColor.ERROR_RED_BACKGROUND : background;
            int left = (int) bounds.getX();
            int top = (int) bounds.getY();
            int width = (int) bounds.getWidth();
            int height = (int) bounds.getHeight();
            g2.setPaint(color);
            g2.fillRect(left, top, width, height);
            if (box.usesDisabledStyle()) {
                g2.setColor(GeoGebraColorConstants.NEUTRAL_300);
            } else if (color == GColor.WHITE) {
                g2.setColor(GeoGebraColorConstants.NEUTRAL_500);
            } else {
                g2.setColor(GColor.getBorderColorFrom(color));
            }
            g2.setStroke(EuclidianStatic.getStroke(1,
                    box.hasError() ? EuclidianStyleConstants.LINE_TYPE_DASHED_SHORT
                            : EuclidianStyleConstants.LINE_TYPE_FULL,
                    GBasicStroke.JOIN_ROUND));
            g2.drawRect(left, top, width, height);
        }

        @Override
        public AutoCompleteTextField getTextField() {
            return field;
        }

        @Override
        protected AutoCompleteTextField getTextField(int length, DrawInputBox drawInputBox) {
            box = drawInputBox;
            return field;
        }

        @Override
        public void setBoxVisible(boolean visible) {
            // no box to show
        }

        @Override
        public void setBoxBounds(GRectangle bounds) {
            // no box to place
        }

        @Override
        public void remove() {
            // nothing to remove
        }
    }

    /** What `MyImageD` is to a fill: a bitmap, or an SVG picture without one. */
    private record Picture(BufferedImage bitmap) implements ImageD {
        @Override
        public void render(Graphics2D graphics, int x, int y) {
            graphics.drawImage(bitmap, x, y, null);
        }

        @Override
        public void render(Graphics2D graphics, int sx, int sy, int sw, int sh, int dx, int dy,
                int dw, int dh) {
            graphics.drawImage(bitmap, dx, dy, dx + dw, dy + dh, sx, sy, sx + sw, sy + sh, null);
        }

        @Override
        public Image getImage() {
            return bitmap;
        }

        @Override
        public int getWidth() {
            return bitmap == null ? 1 : bitmap.getWidth();
        }

        @Override
        public int getHeight() {
            return bitmap == null ? 1 : bitmap.getHeight();
        }

        @Override
        public boolean isSVG() {
            return bitmap == null;
        }

        @Override
        public boolean hasNonNullImplementation() {
            return bitmap != null;
        }

        @Override
        public GGraphics2D createGraphics() {
            throw new UnsupportedOperationException();
        }

        @Override
        public String getSVG() {
            throw new UnsupportedOperationException();
        }

        @Override
        public String toLaTeXStringBase64() {
            throw new UnsupportedOperationException();
        }
    }
}
