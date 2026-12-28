package space.vortexmc.android;

import static org.junit.Assert.*;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import org.json.*;
import org.junit.*;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35)
public final class OfflineAccessTest {
    private final android.content.Context context = org.robolectric.RuntimeEnvironment.getApplication();

    @Before public void setup() {
        MinecraftSession.initialize(context);
        MinecraftSession.signOut();
    }

    @After public void reset() { MinecraftSession.signOut(); }

    @Test public void restartRestoresOnlyOfflineIdentityAndLogoutRemovesIt() throws Exception {
        android.content.SharedPreferences prefs = context.getSharedPreferences("vortex_offline", android.content.Context.MODE_PRIVATE);
        assertFalse(OfflineAccess.isOwner());
        assertFalse(prefs.getBoolean("M_OWNER", true));
        MinecraftSession first = response(begin(), true, "PlayerOne");
        assertTrue(OfflineAccess.isOwner());
        assertTrue(prefs.getBoolean("M_OWNER", false));
        assertTrue(MinecraftSession.canPlayOffline(first));

        simulateColdRestart();
        MinecraftSession offline = MinecraftSession.forPlay();
        assertNotNull(offline);
        assertTrue(OfflineAccess.isOwner());
        assertTrue(offline.offlineOnly());
        assertTrue(MinecraftSession.canPlayOffline(offline));
        assertNull(MinecraftSession.current());
        assertNull(offline.token);
        assertFalse(MinecraftSession.canPlayOffline(first));

        MinecraftSession.signOut();
        assertFalse(OfflineAccess.isOwner());
        assertFalse(prefs.getBoolean("M_OWNER", true));
        simulateColdRestart();
        assertFalse(OfflineAccess.isOwner());
        assertNull(MinecraftSession.forPlay());
    }

    @Test public void mOwnerSurvivesRestartAndControlsOfflineSessionLifecycle() throws Exception {
        android.content.SharedPreferences prefs = context.getSharedPreferences("vortex_offline", android.content.Context.MODE_PRIVATE);
        assertFalse(OfflineAccess.isOwner());
        assertNull(MinecraftSession.forPlay());

        OfflineAccess.setOwner(true);
        assertTrue(prefs.getBoolean("M_OWNER", false));
        MinecraftSession proxyOffline = MinecraftSession.forPlay();
        assertNotNull(proxyOffline);
        assertTrue(proxyOffline.offlineOnly());
        assertTrue(MinecraftSession.canPlayOffline(proxyOffline));

        simulateColdRestart();
        assertTrue(OfflineAccess.isOwner());
        MinecraftSession afterRestart = MinecraftSession.forPlay();
        assertNotNull(afterRestart);
        assertTrue(afterRestart.offlineOnly());
        assertTrue(MinecraftSession.canPlayOffline(afterRestart));

        MinecraftSession.signOut();
        assertFalse(OfflineAccess.isOwner());
        assertFalse(prefs.getBoolean("M_OWNER", true));
        simulateColdRestart();
        assertFalse(OfflineAccess.isOwner());
        assertNull(MinecraftSession.forPlay());

        MinecraftSession signedInAgain = response(begin(), true, "PlayerOne");
        assertTrue(OfflineAccess.isOwner());
        assertTrue(prefs.getBoolean("M_OWNER", false));
        assertTrue(MinecraftSession.canPlayOffline(signedInAgain));
        simulateColdRestart();
        assertTrue(OfflineAccess.isOwner());
        assertNotNull(MinecraftSession.forPlay());
        assertTrue(MinecraftSession.canPlayOffline(MinecraftSession.forPlay()));
    }

    @Test public void firstLaunchPreservesBundledMOwnerState() throws Exception {
        android.content.SharedPreferences prefs = context.getSharedPreferences("vortex_offline", android.content.Context.MODE_PRIVATE);
        java.lang.reflect.Field ownerField = OfflineAccess.class.getDeclaredField("M_OWNER");
        ownerField.setAccessible(true);

        prefs.edit().clear().commit();
        ownerField.setBoolean(null, false);
        MinecraftSession.initialize(context);
        assertFalse(OfflineAccess.isOwner());
        assertFalse(prefs.getBoolean("M_OWNER", true));
        assertNull(MinecraftSession.forPlay());

        prefs.edit().clear().commit();
        ownerField.setBoolean(null, true);
        MinecraftSession.initialize(context);
        assertTrue(OfflineAccess.isOwner());
        assertTrue(prefs.getBoolean("M_OWNER", false));
        MinecraftSession session = MinecraftSession.forPlay();
        assertNotNull(session);
        assertTrue(session.offlineOnly());
        assertTrue(MinecraftSession.canPlayOffline(session));
    }

    @Test public void offlineAccountAllowsDownloadsWhenOnlineAndUsesCacheWhenDeviceOffline() {
        OfflineAccess.setOwner(true);
        MinecraftSession session = MinecraftSession.forPlay();
        assertNotNull(session);
        assertTrue(session.offlineOnly());
        assertFalse(MinecraftSession.shouldUseCacheOnly(session, false));
        assertTrue(MinecraftSession.shouldUseCacheOnly(session, true));
    }

    private void simulateColdRestart() throws Exception {
        java.lang.reflect.Field activeField = MinecraftSession.class.getDeclaredField("active");
        activeField.setAccessible(true);
        activeField.set(null, null);
        java.lang.reflect.Field rememberedField = MinecraftSession.class.getDeclaredField("remembered");
        rememberedField.setAccessible(true);
        rememberedField.set(null, null);
        java.lang.reflect.Field ownerField = OfflineAccess.class.getDeclaredField("M_OWNER");
        ownerField.setAccessible(true);
        ownerField.setBoolean(null, false);
        MinecraftSession.initialize(context);
    }

    // Exercise the private response parser without a network or an enrollment hook in the APK.
    private long begin() throws Exception {
        Method method = MinecraftSession.class.getDeclaredMethod("beginVerification");
        method.setAccessible(true);
        return (Long) method.invoke(null);
    }

    private MinecraftSession response(long attempt, boolean owned, String name) throws Exception {
        return response(attempt, owned, name, () -> true);
    }

    private MinecraftSession response(long attempt, boolean owned, String name, java.util.function.BooleanSupplier valid) throws Exception {
        Method method = MinecraftSession.class.getDeclaredMethod("accept", long.class, String.class,
                String.class, String.class, JSONObject.class, JSONObject.class, java.util.function.BooleanSupplier.class);
        method.setAccessible(true);
        JSONArray items = new JSONArray().put(new JSONObject().put("name", "product_minecraft"));
        if (owned) items.put(new JSONObject().put("name", "game_minecraft"));
        JSONObject profile = new JSONObject().put("id","1234567890abcdef1234567890abcdef").put("name",name);
        try {
            return (MinecraftSession) method.invoke(null, attempt, "test-only", "123", "test",
                    new JSONObject().put("items", items), profile, valid);
        } catch (InvocationTargetException e) { throw (Exception)e.getCause(); }
    }

    @Test public void signedOutLauncherDoesNotGrantOwnership() throws Exception {
        assertFalse(MinecraftSession.canPlayOffline(null));
        assertNull(MinecraftSession.current());
        assertThrows(SecurityException.class, () -> MinecraftFiles.cached(null, null));
    }

    @Test public void grantsOnlyTheActiveVerifiedSession() throws Exception {
        MinecraftSession first = response(begin(), true, "PlayerOne");
        assertTrue(MinecraftSession.canPlayOffline(first));
        long next = begin();
        assertFalse(MinecraftSession.canPlayOffline(first));
        MinecraftSession second = response(next, true, "PlayerTwo");
        assertTrue(MinecraftSession.canPlayOffline(second));
        assertFalse(MinecraftSession.canPlayOffline(first));
        MinecraftSession.signOut();
        assertFalse(MinecraftSession.canPlayOffline(second));
    }

    @Test public void rejectsMissingEntitlementsBadProfilesAndLateResponses() throws Exception {
        assertThrows(IOException.class, () -> response(begin(), false, "User"));
        assertThrows(IOException.class, () -> response(begin(), true, "Bad name"));
        assertThrows(IOException.class, () -> response(begin(), true, "User", () -> false));
        long attempt = begin();
        MinecraftSession.signOut();
        assertThrows(IOException.class, () -> response(attempt, true, "User"));
        assertNull(MinecraftSession.current());
    }

    @Test public void missingFilesRequireReconnect() throws Exception {
        MinecraftSession owner = response(begin(), true, "Player");
        File root = Files.createTempDirectory("offline-cache").toFile();
        assertThrows(IOException.class, () -> MinecraftFiles.cached(root, owner));
        JSONObject cmd = new JSONObject().put("version","1.21.4").put("loader","vanilla");
        assertThrows(IOException.class, () -> JavaSetup.prepare(root, cmd, false, true));
        cmd.put("loader","fabric");
        assertThrows(IOException.class, () -> JavaSetup.prepare(root, cmd, false, true));
        assertEquals(0, root.list().length);
    }
}
