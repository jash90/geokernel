package geokernel.harness;

import com.himamis.retex.renderer.share.platform.FactoryProvider;
import org.geogebra.common.awt.GGraphics2D;
import org.geogebra.common.awt.GPoint;
import org.geogebra.common.awt.GRectangle;
import org.geogebra.common.euclidian.SymbolicEditor;
import org.geogebra.common.euclidian.TextRendererSettings;
import org.geogebra.common.euclidian.draw.DrawInputBox;
import org.geogebra.common.io.FactoryProviderCommon;
import org.geogebra.common.io.MathFieldCommon;
import org.geogebra.common.jre.headless.EuclidianViewNoGui;
import org.geogebra.common.kernel.geos.GeoInputBox;
import org.geogebra.common.main.App;
import org.geogebra.editor.share.catalog.TemplateCatalog;
import org.geogebra.editor.share.editor.MathFieldInternal;
import org.geogebra.editor.share.event.KeyEvent;
import org.geogebra.editor.share.util.JavaKeyCodes;

/** Run the shared Desktop editor callbacks without a Swing widget. */
final class EditorProbe extends SymbolicEditor implements AutoCloseable {
    private final MathFieldInternal field;
    private final EuclidianViewNoGui headless;
    private String validated;
    private boolean valid;

    EditorProbe(App app, GeoInputBox box, String text) {
        super(app, app.getActiveEuclidianView());
        if (!box.isSymbolicMode()) {
            throw new IllegalArgumentException("expected a symbolic input box");
        }
        if (FactoryProvider.getInstance() == null) {
            FactoryProvider.setInstance(new FactoryProviderCommon());
        }
        field = new MathFieldCommon(new TemplateCatalog(), null).getInternal();
        headless = (EuclidianViewNoGui) app.getActiveEuclidianView();
        setInputBox(box);
        resetChanges();
        if (text == null) {
            // Simulate selecting the original value before the first key.
            field.getEditorState().selectAll();
        } else {
            // A prepared formula for serializer and validation cases.
            if (isTextMode()) {
                field.setPlainText(text);
            } else {
                field.parse(text);
            }
            setProtection();
        }
        headless.setSymbolicEditor(this);
        field.addMathFieldListener(this);
    }

    /** Serialize the display formula as well as the submitted value.
     * GeoInputBox writes a draft to XML only when it has both. */
    void submit() {
        applyChanges();
    }

    @Override public void close() {
        field.removeMathFieldListener(this);
        headless.setSymbolicEditor(null);
    }

    boolean edits(GeoInputBox box) {
        return getGeoInputBox() == box;
    }

    private void validateDraft() {
        StringBuilder text = new StringBuilder();
        valid = getGeoInputBox().validate(getEditorStateWithQuestionMarks(), text);
        validated = text.toString();
    }

    void press(String key, java.util.Map<String, Object> output) {
        validated = null;
        if (!handleKey(key)) {
            throw new IllegalArgumentException("unhandled editor key " + key);
        }
        if (validated == null) {
            // A cursor key has no onKeyTyped callback.
            validateDraft();
        }
        output.put("content", validated);
        output.put("valid", valid);
    }

    private boolean handleKey(String key) {
        if (key.length() == 1) {
            return field.onKeyTyped(new KeyEvent(0, 0, key.charAt(0), KeyEvent.KeyboardType.EXTERNAL));
        }
        int code = switch (key) {
        case "Backspace" -> JavaKeyCodes.VK_BACK_SPACE;
        case "Delete" -> JavaKeyCodes.VK_DELETE;
        case "Left" -> JavaKeyCodes.VK_LEFT;
        case "Right" -> JavaKeyCodes.VK_RIGHT;
        default -> throw new IllegalArgumentException("unknown editor key " + key);
        };
        return field.onKeyPressed(new KeyEvent(code, KeyEvent.KeyboardType.EXTERNAL));
    }

    @Override public void onKeyTyped(String key) {
        // SymbolicEditorD adjusts a numeric angle before notifying scripts.
        addDegree(key, field);
        validateDraft();
        dispatchKeyTypeEvent(key);
    }

    @Override protected MathFieldInternal getMathFieldInternal() {
        return field;
    }

    @Override public void attach(GeoInputBox box, GRectangle bounds, TextRendererSettings settings) {
        setInputBox(box);
    }

    @Override public boolean onArrowKeyPressed(int keyCode) { return false; }
    @Override public boolean onTab(boolean shiftDown) { return false; }
    // Desktop schedules a Swing repaint for a newly defined box here.
    // The headless view has no text widget to display after submission.
    @Override protected void showRedefinedBox(DrawInputBox drawable) { }
    @Override protected void hide() { }
    @Override public boolean isClicked(GPoint point) { return false; }
    @Override protected void selectEntryAt(int x, int y) { }
    @Override public void repaintBox(GGraphics2D graphics) { }
    @Override public String getDescription() { return ""; }
}
