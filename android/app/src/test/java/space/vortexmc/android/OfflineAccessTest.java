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
    private File directory;
    private javax.crypto.SecretKey key;
    private OwnerRecord record;

    private void setRecord(OwnerRecord value) throws Exception {
        java.lang.reflect.Field field = OfflineAccess.class.getDeclaredField("record");
        field.setAccessible(true);
        field.set(null, value);
    }

    @Before public void setup() throws Exception {
        directory = Files.createTempDirectory("owner-profile").toFile();
        key = javax.crypto.KeyGenerator.getInstance("HmacSHA256").generateKey();
        record = new OwnerRecord(directory, create -> key);
        setRecord(record);
        MinecraftSession.signOut();
    }

    @After public void reset() throws Exception {
        MinecraftSession.signOut();
        setRecord(null);
    }

    @Test public void restartRecoversOnlyOfflineIdentityAndLogoutRemovesIt() throws Exception {
        MinecraftSession first = response(begin(), true, "PlayerOne");
        assertTrue(MinecraftSession.canPlayOffline(first));
        // Drop in-memory state without invoking sign-out on the saved record.
        setRecord(null);
        MinecraftSession.signOut();
        OwnerRecord reopened = new OwnerRecord(directory, create -> key);
        setRecord(reopened);
        String[] profile = reopened.read();
        assertArrayEquals(new String[]{first.uuid, first.name}, profile);
        Method restore = MinecraftSession.class.getDeclaredMethod("restore", String[].class);
        restore.setAccessible(true);
        restore.invoke(null, (Object) profile);
        MinecraftSession offline = MinecraftSession.forPlay();
        assertTrue(MinecraftSession.canPlayOffline(offline));
        assertNull(MinecraftSession.current());
        assertNull(offline.token);
        assertNull(offline.xuid);
        assertNull(offline.clientId);
        assertEquals(first.uuid, offline.uuid);
        assertFalse(MinecraftSession.canPlayOffline(first));
        MinecraftSession.signOut();
        assertNull(reopened.read());
        assertNull(MinecraftSession.forPlay());
    }

    @Test public void changedRecordOrAnotherDeviceCannotRestoreOwnership() throws Exception {
        response(begin(), true, "Player");
        assertNull(new OwnerRecord(directory, create ->
                javax.crypto.KeyGenerator.getInstance("HmacSHA256").generateKey()).read());
        File saved = directory.listFiles()[0];
        byte[] bytes = Files.readAllBytes(saved.toPath());
        bytes[bytes.length - 1] ^= 1;
        Files.write(saved.toPath(), bytes);
        assertNull(record.read());
    }

    // Exercise the private response parser without a network or an enrollment hook in the APK.
    private long begin() throws Exception {
        Method method = MinecraftSession.class.getDeclaredMethod("beginVerification");
        method.setAccessible(true);
        return (Long) method.invoke(null);
    }

    private MinecraftSession response(long attempt, boolean owned, String name) throws Exception {
        Method method = MinecraftSession.class.getDeclaredMethod("accept", long.class, String.class,
                String.class, String.class, JSONObject.class, JSONObject.class);
        method.setAccessible(true);
        JSONArray items = new JSONArray().put(new JSONObject().put("name", "product_minecraft"));
        if (owned) items.put(new JSONObject().put("name", "game_minecraft"));
        JSONObject profile = new JSONObject().put("id","1234567890abcdef1234567890abcdef").put("name",name);
        try {
            return (MinecraftSession) method.invoke(null, attempt, "test-only", "123", "test",
                    new JSONObject().put("items", items), profile);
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
