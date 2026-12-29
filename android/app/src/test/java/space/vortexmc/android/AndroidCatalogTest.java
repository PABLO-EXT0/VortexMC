package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Test;

import java.io.File;
import java.nio.file.Files;
import java.util.UUID;

@org.junit.runner.RunWith(org.robolectric.RobolectricTestRunner.class)
@org.robolectric.annotation.Config(sdk=35)
public class AndroidCatalogTest {
    @Test public void curseForgeBrowsePreservesPaginationAndRestrictsProjectLinks() throws Exception {
        JSONObject item=new JSONObject().put("slug","sodium").put("name","Sodium")
                .put("authors",new JSONArray().put(new JSONObject().put("name","Team")))
                .put("downloadCount",1200);
        JSONObject response=new JSONObject().put("data",new JSONArray().put(item)
                .put(new JSONObject().put("slug","../unsafe")))
                .put("pagination",new JSONObject().put("totalCount",25));
        JSONObject result=AndroidCatalog.curseRows(response,20);
        assertEquals(22,result.getInt("next"));
        assertTrue(result.getBoolean("more"));
        assertEquals(1,result.getJSONArray("hits").length());
        JSONObject hit=result.getJSONArray("hits").getJSONObject(0);
        assertFalse(hit.getBoolean("can_install"));
        assertEquals("Team",hit.getString("author"));
        assertEquals("https://www.curseforge.com/minecraft/mc-mods/sodium",
                AndroidCatalog.curseProject(hit.getString("id"),"Mods","").toString());
        assertEquals("www.curseforge.com",AndroidCatalog.curseProject("cf:../unsafe","Mods","").getHost());
    }

    @Test public void normalizesSearchHitsAndPaginationWithoutNetwork() throws Exception {
        JSONObject response = new JSONObject()
                .put("total_hits", 25)
                .put("hits", new JSONArray().put(new JSONObject()
                        .put("project_id", "abc123")
                        .put("title", "Example")
                        .put("author", "Maker")
                        .put("project_type", "mod")
                        .put("categories", new JSONArray().put("fabric").put("technology"))
                        .put("date_modified", "2025-01-02T03:04:05Z")
                        .put("description", "A useful mod")
                        .put("downloads", 1200)
                        .put("follows", 42)));
        JSONObject result = AndroidCatalog.normalizeSearch(response, 20);
        JSONObject hit = result.getJSONArray("hits").getJSONObject(0);
        assertEquals("abc123", hit.getString("id"));
        assertEquals("Example", hit.getString("title"));
        assertEquals("technology", hit.getString("category"));
        assertEquals("1.2K downloads", hit.getString("downloads"));
        assertEquals("1.2K", hit.getString("count"));
        assertEquals("309.4M",AndroidCatalog.compactDownloads(309417129));
        assertTrue(hit.getBoolean("can_install"));
        assertFalse(hit.getBoolean("modpack"));
        assertTrue(result.getBoolean("more"));
    }

    @Test public void identifiesFabricModpacksForInstaller() throws Exception {
        JSONObject response = new JSONObject().put("total_hits", 1).put("hits", new JSONArray().put(
                new JSONObject().put("project_id", "pack123").put("project_type", "modpack")));
        JSONObject hit = AndroidCatalog.normalizeSearch(response, 0).getJSONArray("hits").getJSONObject(0);
        assertTrue(hit.getBoolean("modpack"));
        assertTrue(hit.getBoolean("can_install"));
    }

    @Test public void choosesLatestReleaseBeforePrereleaseFallback() throws Exception {
        JSONObject chosen = AndroidCatalog.chooseVersion(new JSONArray()
                .put(new JSONObject().put("id", "beta").put("version_type", "beta"))
                .put(new JSONObject().put("id", "release").put("version_type", "release")));
        assertEquals("release", chosen.getString("id"));
    }

    @Test public void rejectsUnsupportedProjectIdAndBadModpackTargetBeforeNetwork() throws Exception {
        File home = Files.createTempDirectory("catalog-test-" + UUID.randomUUID()).toFile();
        try {
            try {
                AndroidCatalog.install(null, home, new JSONObject().put("project", "../escape"));
                fail("expected missing context validation");
            } catch (IllegalArgumentException expected) { }
            try {
                AndroidCatalog.install(org.robolectric.RuntimeEnvironment.getApplication(), home,
                        new JSONObject().put("project", "../escape"));
                fail("expected malformed project id rejection");
            } catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("Invalid Modrinth project id")); }
            try {
                AndroidCatalog.install(org.robolectric.RuntimeEnvironment.getApplication(), home,
                        new JSONObject().put("project", "valid123").put("content", "Modpacks").put("loader", "unsupported-loader"));
                fail("expected unsupported modpack rejection");
            } catch (java.io.IOException expected) { assertTrue(expected.getMessage().contains("Unsupported mod loader")); }
        } finally {
            Files.deleteIfExists(home.toPath());
        }
    }
}
