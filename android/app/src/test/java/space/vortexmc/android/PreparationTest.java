package space.vortexmc.android;

import static org.junit.Assert.*;
import android.app.Activity;
import android.app.AlertDialog;
import java.util.concurrent.CancellationException;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.shadows.ShadowAlertDialog;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class PreparationTest {
    @Test public void reportsActualTotalsAndKeepsCancelledDialogUntilStopped() {
        try (org.robolectric.android.controller.ActivityController<Activity> host =
                Robolectric.buildActivity(Activity.class).setup()) {
            Preparation p = new Preparation(host.get());
            p.update("Preparing assets", 401, 4000, 1572864, 3145728);
            String label = Preparation.describe("Preparing assets",401,4000,1572864,3145728);
            assertTrue(label.contains("401 / 4,000 files"));
            assertTrue(label.contains("1.5 / 3.0 MiB"));
            AlertDialog dialog = ShadowAlertDialog.getLatestAlertDialog();
            assertTrue(dialog.isShowing());
            dialog.getButton(AlertDialog.BUTTON_NEGATIVE).performClick();
            assertTrue(p.cancelled());
            assertThrows(CancellationException.class, p::check);
            assertTrue(dialog.isShowing());
            p.close();
            assertFalse(dialog.isShowing());
        }
    }
}
