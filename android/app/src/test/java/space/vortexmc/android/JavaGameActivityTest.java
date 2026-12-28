package space.vortexmc.android;

import static org.junit.Assert.*;

import android.view.SurfaceView;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class JavaGameActivityTest {
    @Test public void createsGameContentBeforeAnyInsetsControllerUse() {
        try (org.robolectric.android.controller.ActivityController<JavaGameActivity> controller =
                Robolectric.buildActivity(JavaGameActivity.class)) {
            JavaGameActivity activity = controller.create().get();
            assertNotNull(activity.getWindow());
            android.view.ViewGroup content = activity.findViewById(android.R.id.content);
            assertNotNull(content);
            assertTrue(content.getChildAt(0) instanceof SurfaceView);
        }
    }

    @Test public void resumeAndRepeatedFocusChangesSafelyReapplyImmersiveMode() {
        try (org.robolectric.android.controller.ActivityController<JavaGameActivity> controller =
                Robolectric.buildActivity(JavaGameActivity.class)) {
            JavaGameActivity activity = controller.create().start().resume().get();
            activity.onWindowFocusChanged(true);
            activity.onWindowFocusChanged(false);
            controller.pause().resume();
            activity.onWindowFocusChanged(true);
            assertNotNull(activity.getWindow().getDecorView());
        }
    }
}
