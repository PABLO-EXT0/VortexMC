package space.vortexmc.android;

import static org.junit.Assert.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.Shadows;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class LauncherEntryTest {
    @Test public void requiresDebugAndExplicitOptInForSignedOutAccess() {
        assertFalse(LauncherEntry.allowed(false, true, false));
        assertFalse(LauncherEntry.allowed(false, false, false));
        assertFalse(LauncherEntry.allowed(true, false, false));
        assertTrue(LauncherEntry.allowed(true, true, false));
        assertTrue(LauncherEntry.allowed(false, false, true));
    }

    @Test public void signInOnlyEnabledForExplicitDebugOptIn() {
        assertFalse(MicrosoftSignIn.enabled(false, true));
        assertFalse(MicrosoftSignIn.enabled(true, false));
        assertTrue(MicrosoftSignIn.enabled(true, true));
    }

    @Test public void launcherIconUsesTheBuildSettingWithoutCreatingAnAccount() {
        try (org.robolectric.android.controller.ActivityController<LauncherEntry> controller =
                Robolectric.buildActivity(LauncherEntry.class)) {
            LauncherEntry entry = controller.create().get();
            android.content.Intent next = Shadows.shadowOf(entry).getNextStartedActivity();
            if (BuildConfig.DEBUG && BuildConfig.ALLOW_SIGNED_OUT_TESTING && !MicrosoftSignIn.enabled()) {
                assertNotNull(next);
                assertEquals(VortexActivity.class.getName(), next.getComponent().getClassName());
            } else {
                assertNull(next);
            }
            assertNull(MinecraftSession.current());
        }
    }
}
