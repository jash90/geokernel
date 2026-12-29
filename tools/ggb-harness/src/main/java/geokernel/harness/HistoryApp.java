package geokernel.harness;

import java.util.ArrayList;
import java.util.List;

import org.geogebra.common.awt.AwtFactory;
import org.geogebra.common.euclidian.CoordSystemAnimation;
import org.geogebra.common.euclidian.EuclidianView;
import org.geogebra.common.factories.AwtFactoryCommon;
import org.geogebra.common.jre.headless.AppCommon;
import org.geogebra.common.jre.headless.EuclidianViewNoGui;
import org.geogebra.common.jre.headless.LocalizationCommon;
import org.geogebra.common.kernel.Construction;
import org.geogebra.common.kernel.geos.GeoElement;
import org.geogebra.common.kernel.kernelND.GeoElementND;
import org.geogebra.common.main.UndoRedoMode;
import org.geogebra.common.main.settings.config.AppConfigDefault;
import org.geogebra.common.main.undo.UndoManager;

/**
 * A headless window with the desktop's file-backed undo checkpoints and the
 * desktop's order of a zoom and the line that starts it.
 */
class HistoryApp extends AppCommon {
    private final List<Animation> animations = new ArrayList<>();

    HistoryApp(LocalizationCommon loc) {
        super(loc, new AwtFactoryCommon(), new AppConfigDefault());
        setUndoRedoMode(UndoRedoMode.GUI);
        setUndoActive(true);
    }

    /** Runs a line as {@code AlgebraInputD.onEnterPressed} does if it stores undo. */
    GeoElementND[] evaluate(String line, boolean storeUndo) throws Exception {
        try {
            return getKernel().getAlgebraProcessor().processAlgebraCommandNoExceptionHandling(
                    line, storeUndo, getDefaultErrorHandler(), false, null);
        } finally {
            finishAnimations();
        }
    }

    // Only the commands of the history probes compile the desktop source files.
    @Override
    public UndoManager getUndoManager(Construction construction) {
        return desktopHistory(construction);
    }

    static UndoManager desktopHistory(Construction construction) {
        try {
            return Class.forName("geokernel.harness.DesktopHistory")
                    .asSubclass(UndoManager.class).getConstructor(Construction.class)
                    .newInstance(construction);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException("missing desktop history", e);
        }
    }

    @Override
    protected EuclidianView newEuclidianView(boolean[] showAxes, boolean showGrid) {
        var settings = getSettings().getEuclidian(1);
        settings.setPreferredSize(AwtFactory.getPrototype().newDimension(800, 600));
        return new EuclidianViewNoGui(getEuclidianController(), 1, settings, createGraphics()) {
            @Override
            protected CoordSystemAnimation newZoomer() {
                return zoomer(this);
            }
        };
    }

    /**
     * {@code CoordSystemAnimationD} steps on a Swing timer, whose first event
     * comes after the event that started it. The headless view would run the
     * whole animation, with the undo point at its end, inside that event.
     */
    final CoordSystemAnimation zoomer(EuclidianView view) {
        return new Animation(view);
    }

    // The dialog needs a window and changes no object.
    @Override
    public void showRelation(GeoElement a, GeoElement b, GeoElement c, GeoElement d) {
    }

    /** What the timers do once the event that started them is over. */
    final void finishAnimations() {
        while (!animations.isEmpty()) {
            List.copyOf(animations).forEach(Animation::tick);
        }
    }

    private final class Animation extends CoordSystemAnimation {
        Animation(EuclidianView view) {
            super(view);
        }

        void tick() {
            step();
        }

        @Override
        protected void startTimer() {
            if (!animations.contains(this)) {
                animations.add(this);
            }
        }

        @Override
        protected void stopTimer() {
            animations.remove(this);
        }

        @Override
        protected boolean hasTimer() {
            return true;
        }
    }
}
