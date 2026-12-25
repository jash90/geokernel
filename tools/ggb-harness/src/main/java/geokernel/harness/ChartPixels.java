package geokernel.harness;

import java.awt.Graphics2D;
import java.awt.Image;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.zip.ZipFile;
import javax.imageio.ImageIO;

import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.awt.GGraphics2D;
import org.geogebra.common.awt.MyImage;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.jre.io.MyXMLioJre;
import org.geogebra.common.kernel.geos.GeoElementGraphicsAdapter;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.desktop.awt.AwtFactoryD;
import org.geogebra.desktop.awt.GBufferedImageD;
import org.geogebra.desktop.awt.ImageD;

/**
 * The colours the reference view paints at named pixels of saved files, drawn
 * by the desktop AWT factory without axes and grid.
 *
 * <p>Usage: {@code ChartPixels <inputs.json> <saved dir> <out.txt> <revision>
 * [picture dir]}. With a picture directory the whole views are written too.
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
            BufferedImage image = draw(Path.of(args[1]).resolve(name));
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
        }
        Files.writeString(Path.of(args[2]), String.join("\n", lines) + "\n");
    }

    private static BufferedImage draw(Path file) throws Exception {
        if (!file.toString().endsWith(".ggb")) {
            AppCommon app = app(null);
            app.getXMLio().processXMLString(Files.readString(file), true, false);
            return draw(app);
        }
        try (var archive = new ZipFile(file.toFile()); var input = Files.newInputStream(file)) {
            AppCommon app = app(archive);
            ((MyXMLioJre) app.getXMLio()).readZipFromInputStream(input, false);
            return draw(app);
        }
    }

    private static BufferedImage draw(AppCommon app) {
        var view = app.getActiveEuclidianView();
        view.setPreferredSize(AwtFactory.getPrototype().newDimension(SIZE, SIZE));
        view.setCoordSystem(SIZE / 2.0, SIZE / 2.0, 50, 50);
        view.setShowAxes(false, false);
        view.showGrid(false);
        view.updateAllDrawables(true);
        return GBufferedImageD.getAwtBufferedImage(view.getExportImage(1));
    }

    private static AppCommon app(ZipFile archive) {
        AppCommon app = new AppCommon(new LocalizationCommon(2), new AwtFactoryD(),
                new AppConfigDefault()) {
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
                var entry = archive == null || name == null ? null : archive.getEntry(name);
                if (entry == null) {
                    return null;
                }
                if (name.endsWith(".svg")) {
                    return new Picture(null);
                }
                try (var input = archive.getInputStream(entry)) {
                    return new Picture(ImageIO.read(input));
                } catch (IOException error) {
                    throw new UncheckedIOException(error);
                }
            }
        };
        app.setAppletFlag(false);
        return app;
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
