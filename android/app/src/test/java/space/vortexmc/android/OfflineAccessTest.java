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
        android.content.SharedPreferences prefs = context.getSharedPreferences("developer_offline", android.content.Context.MODE_PRIVATE);
        assertTrue(prefs.contains("M_OWNER"));
        assertFalse(prefs.getBoolean("M_OWNER", true));
        MinecraftSession first = response(begin(), true, "PlayerOne");
        assertTrue(prefs.getBoolean("M_OWNER", false));
        assertTrue(MinecraftSession.canPlayOffline(first));
        java.lang.reflect.Field field = MinecraftSession.class.getDeclaredField("active");
        field.setAccessible(true);
        field.set(null, null);
        MinecraftSession.initialize(context);
        MinecraftSession offline = MinecraftSession.forPlay();
        assertTrue(MinecraftSession.canPlayOffline(offline));
        assertNull(MinecraftSession.current());
        assertNull(offline.token);
        assertEquals(first.uuid, offline.uuid);
        assertFalse(MinecraftSession.canPlayOffline(first));
        MinecraftSession.signOut();
        assertTrue(prefs.contains("M_OWNER"));
        assertFalse(prefs.getBoolean("M_OWNER", true));
        assertFalse(prefs.contains("uuid"));
        MinecraftSession.initialize(context);
        assertNull(MinecraftSession.forPlay());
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
