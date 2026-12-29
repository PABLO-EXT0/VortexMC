package space.vortexmc.android;

import static org.junit.Assert.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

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
}
