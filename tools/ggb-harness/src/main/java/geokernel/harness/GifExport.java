package geokernel.harness;

import java.nio.file.Files;
import java.nio.file.Path;
import javax.imageio.ImageIO;

import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.kernel.geos.GeoNumeric;
import org.geogebra.desktop.awt.AwtFactoryD;
import org.geogebra.desktop.awt.GBufferedImageD;
import org.geogebra.desktop.gui.util.AnimatedGifEncoder;

/** Records the same view before and after the desktop GIF encoder. */
public final class GifExport {
    private GifExport() {
    }

    public static void main(String[] args) throws Exception {
        Path fixture = Path.of(args[0]);
        AppCommon app = new AppCommon(new LocalizationCommon(2), new AwtFactoryD());
        app.setAppletFlag(false);
        var kernel = app.getKernel();
        var view = app.getActiveEuclidianView();
        view.setPreferredSize(AwtFactory.getPrototype().newDimension(160, 120));
        view.setCoordSystem(80, 60, 50, 50);
        view.setShowAxes(false, false);
        view.showGrid(false);
        for (String line : Files.readAllLines(fixture.resolve("construction.txt"))) {
            if (kernel.getAlgebraProcessor().processAlgebraCommand(line, false) == null) {
                throw new IllegalArgumentException(line);
            }
        }
        var slider = (GeoNumeric) kernel.lookupLabel("a");
        double step = slider.getAnimationStep();

        var gif = new AnimatedGifEncoder();
        gif.setQuality(1);
        gif.setDelay(50);
        gif.setRepeat(0);
        if (!gif.start(fixture.resolve("reference.gif").toFile())) {
            throw new IllegalStateException("opening GIF");
        }
        for (int i = 0; i <= 2; i++) {
            slider.setValue(slider.getIntervalMin() + i * step);
            slider.updateRepaint();
            var frame = GBufferedImageD.getAwtBufferedImage(view.getExportImage(1));
            ImageIO.write(frame, "png", fixture.resolve("reference-" + i + ".png").toFile());
            if (!gif.addFrame(frame)) {
                throw new IllegalStateException("encoding frame " + i);
            }
        }
        if (!gif.finish()) {
            throw new IllegalStateException("closing GIF");
        }
    }
}
