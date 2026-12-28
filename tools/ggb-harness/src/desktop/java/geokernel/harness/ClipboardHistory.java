package geokernel.harness;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.zip.ZipFile;

import org.geogebra.common.kernel.Construction;
import org.geogebra.common.main.undo.AppState;
import org.geogebra.common.main.undo.DefaultUndoManager;
import org.geogebra.common.main.undo.UndoCommand;
import org.geogebra.desktop.main.undo.FileAppState;

/**
 * File-backed checkpoints for the synchronous headless probe. AppD chooses
 * UndoManagerD, whose FileAppState keeps successive writes even when their
 * XML is identical. AppCommon's StringAppState would collapse them.
 */
public final class ClipboardHistory extends DefaultUndoManager {
    public ClipboardHistory(Construction construction) {
        super(construction);
    }

    @Override
    protected UndoCommand createUndoCommand(AppState state) {
        try {
            var file = new FileAppState(new StringBuilder(state.getXml())) {
                // DefaultUndoManager restores from XML. Read it from the
                // actual desktop checkpoint without loading the Swing UI.
                @Override
                public String getXml() {
                    try (var zip = new ZipFile(getFile())) {
                        var entry = zip.getEntry("geogebra.xml");
                        if (entry == null) {
                            throw new IOException("missing construction in desktop checkpoint");
                        }
                        try (var stream = zip.getInputStream(entry)) {
                            return new String(stream.readAllBytes(), StandardCharsets.UTF_8);
                        }
                    } catch (IOException e) {
                        throw new UncheckedIOException(e);
                    }
                }
            };
            return new UndoCommand(file);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
