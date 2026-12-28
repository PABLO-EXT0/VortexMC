package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Rule;
import org.junit.Test;
import org.junit.rules.TemporaryFolder;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;

@org.junit.runner.RunWith(org.robolectric.RobolectricTestRunner.class)
@org.robolectric.annotation.Config(sdk=35)
public class SessionHistoryTest {
    @Rule public TemporaryFolder temp = new TemporaryFolder();

    @Test public void recordsTotalsAndReopensFromSameInstanceHome() throws Exception {
        File home = temp.newFolder("instance");
        SessionHistory.record(home, 65, 0);
        SessionHistory.record(home, 120, 7);

        JSONObject stats = SessionHistory.read(home);
        assertEquals(185, stats.getLong("playtime_s"));
        assertEquals(2, stats.getLong("sessions"));
        assertEquals(120, stats.getLong("longest_session_s"));
        assertTrue(stats.getLong("last_played") > 0);
        JSONArray recent = stats.getJSONArray("recent");
        assertEquals(2, recent.length());
        assertEquals("Session ended unexpectedly · 2m", recent.getString(0));
        assertEquals("Session completed · 1m", recent.getString(1));
    }

    @Test public void keepsOnlyTwentySafeRecentLines() throws Exception {
        File home = temp.newFolder("instance");
        for (int i = 0; i < 25; i++) SessionHistory.record(home, i, i == 4 ? 1 : 0);
        JSONArray recent = SessionHistory.read(home).getJSONArray("recent");
        assertEquals(20, recent.length());
        for (int i = 0; i < recent.length(); i++) {
            String line = recent.getString(i);
            assertTrue(line.startsWith("Session completed · ") || line.startsWith("Session ended unexpectedly · "));
            assertFalse(line.contains("/"));
        }
    }

    @Test public void rejectsStatsSymlinkWithoutFollowingIt() throws Exception {
        File home = temp.newFolder("instance");
        Path outside = temp.newFile("outside.json").toPath();
        Files.write(outside, "{\"playtime_s\":999}".getBytes(java.nio.charset.StandardCharsets.UTF_8));
        Path stats = home.toPath().resolve(".vortex-play-stats.json");
        try {
            Files.createSymbolicLink(stats, outside);
        } catch (UnsupportedOperationException | SecurityException | java.io.IOException unavailable) {
            return;
        }
        SessionHistory.record(home, 10, 0);
        assertEquals(0, SessionHistory.read(home).getLong("playtime_s"));
        assertEquals("{\"playtime_s\":999}", new String(Files.readAllBytes(outside), java.nio.charset.StandardCharsets.UTF_8));
        assertTrue(Files.isSymbolicLink(stats));
    }

    @Test public void missingOrInvalidHomeReturnsEmptyStats() throws Exception {
        assertEquals(0, SessionHistory.read(null).getLong("sessions"));
        File notDirectory = temp.newFile("not-a-home");
        assertEquals(0, SessionHistory.read(notDirectory).getLong("sessions"));
    }

    @Test public void reportsOnlyBoundedExitMetadataAcrossSuccessfulSessions() throws Exception {
        File home=temp.newFolder("instance");
        for (int i=0;i<25;i++) SessionHistory.record(home,1,-112,false,0);
        SessionHistory.record(home,2,Integer.MIN_VALUE,true,android.app.ApplicationExitInfo.REASON_CRASH_NATIVE);
        SessionHistory.record(home,3,0);
        JSONArray failures=SessionHistory.read(home).getJSONArray("failures");
        assertEquals(20,failures.length());
        JSONObject latest=failures.getJSONObject(0);
        assertEquals(4,latest.length());
        assertTrue(latest.getBoolean("horizon"));
        assertEquals("Native crash",SessionHistory.describe(latest.getInt("code"),latest.getInt("reason")));
        assertEquals("Java networking library loading failed",SessionHistory.describe(failures.getJSONObject(1).getInt("code"),0));
    }
}
