package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.fail;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;

@org.junit.runner.RunWith(org.robolectric.RobolectricTestRunner.class)
@org.robolectric.annotation.Config(sdk = 35)
public class FabricProfileTest {
    @Test public void selectsFirstStableLoader() throws Exception {
        JSONArray versions = new JSONArray()
                .put(new JSONObject().put("loader", new JSONObject().put("version", "0.17.2-beta").put("stable", false)))
                .put(new JSONObject().put("loader", new JSONObject().put("version", "0.16.14").put("stable", true)))
                .put(new JSONObject().put("loader", new JSONObject().put("version", "0.16.13").put("stable", true)));
        assertEquals("0.16.14", FabricProfile.stableLoader("1.21.1", versions));
    }

    @Test public void validatesFabricProfileAndCoordinates() throws Exception {
        JSONObject profile = validProfile();
        assertEquals(profile.toString(), FabricProfile.validate("1.21.1", "0.16.14", profile).toString());
    }

    @Test public void rejectsWrongIdentityMainClassAndUnsafeLibraryEntries() throws Exception {
        JSONObject wrongId = validProfile(); wrongId.put("id", "fabric-loader-0.16.13-1.21.1");
        rejects("wrong profile id", () -> FabricProfile.validate("1.21.1", "0.16.14", wrongId));
        JSONObject badMainClass = validProfile(); badMainClass.put("mainClass", "../evil.Main");
        rejects("malicious main class", () -> FabricProfile.validate("1.21.1", "0.16.14", badMainClass));
        JSONObject badLibrary = validProfile(); badLibrary.put("libraries", new JSONArray().put(new JSONObject().put("name", "../../evil.jar")));
        rejects("malicious library coordinate", () -> FabricProfile.validate("1.21.1", "0.16.14", badLibrary));
    }

    @Test public void rejectsWhenNoStableLoaderExists() throws Exception {
        JSONArray versions = new JSONArray().put(new JSONObject().put("loader", new JSONObject().put("version", "0.17.0-beta").put("stable", false)));
        rejects("no stable version", () -> FabricProfile.stableLoader("1.21.1", versions));
    }

    private static JSONObject validProfile() throws Exception {
        return new JSONObject().put("id", "fabric-loader-0.16.14-1.21.1")
                .put("inheritsFrom", "1.21.1").put("mainClass", "net.fabricmc.loader.impl.launch.knot.KnotClient")
                .put("libraries", new JSONArray().put(new JSONObject().put("name", "net.fabricmc:fabric-loader:0.16.14")));
    }

    private static void rejects(String label, Throwing action) throws Exception {
        try { action.run(); fail("Expected rejection: " + label); }
        catch (IllegalArgumentException expected) { /* expected */ }
    }

    private interface Throwing { void run() throws Exception; }
}
