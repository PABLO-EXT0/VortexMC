package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import org.junit.Test;

import java.io.File;
import java.io.FileOutputStream;
import java.net.URL;
import java.security.MessageDigest;

/** Offline validation and verified-cache tests for the pinned runtime downloader. */
public final class VerifiedDownloadTest {
    @Test
    public void verifiedExistingFileIsReusedWithoutNetwork() throws Exception {
        File directory = temporaryDirectory();
        File destination = new File(directory, "runtime.zip");
        byte[] content = "already verified archive".getBytes("UTF-8");
        write(destination, content);

        VerifiedDownload.fetch(new URL("https://github.com/example/runtime/releases/download/v1/runtime.zip"),
                destination, content.length, sha256(content));

        assertEquals(content.length, destination.length());
        assertEquals(1, directory.listFiles().length);
    }

    @Test
    public void rejectsNonGithubHttpsUrlBeforeOpeningConnection() throws Exception {
        File directory = temporaryDirectory();
        File destination = new File(directory, "runtime.zip");
        try {
            VerifiedDownload.fetch(new URL("https://github.com.attacker.invalid/runtime.zip"), destination, 4,
                    "0".repeat(64));
            fail("Expected URL to be rejected");
        } catch (java.io.IOException expected) {
            assertTrue(expected.getMessage().contains("permitted HTTPS"));
        }
        assertFalse(destination.exists());
    }

    @Test
    public void rejectsHttpUrlAndMalformedDigest() throws Exception {
        File destination = new File(temporaryDirectory(), "runtime.zip");
        try {
            VerifiedDownload.fetch(new URL("http://github.com/example/runtime.zip"), destination, 4,
                    "0".repeat(64));
            fail("Expected HTTP URL to be rejected");
        } catch (java.io.IOException expected) { }
        try {
            VerifiedDownload.fetch(new URL("https://github.com/example/runtime.zip"), destination, 4, "bad");
            fail("Expected malformed digest to be rejected");
        } catch (IllegalArgumentException expected) { }
        assertFalse(destination.exists());
    }

    @Test
    public void refusesInvalidExpectedSize() throws Exception {
        try {
            VerifiedDownload.fetch(new URL("https://github.com/example/runtime.zip"),
                    new File(temporaryDirectory(), "runtime.zip"), 0, "0".repeat(64));
            fail("Expected non-positive size to be rejected");
        } catch (IllegalArgumentException expected) { }
    }

    private static File temporaryDirectory() throws Exception {
        File dir = File.createTempFile("verified-download-test-", "");
        assertTrue(dir.delete());
        assertTrue(dir.mkdir());
        dir.deleteOnExit();
        return dir;
    }

    private static void write(File file, byte[] content) throws Exception {
        try (FileOutputStream output = new FileOutputStream(file)) { output.write(content); }
        file.deleteOnExit();
    }

    private static String sha256(byte[] content) throws Exception {
        byte[] hash = MessageDigest.getInstance("SHA-256").digest(content);
        StringBuilder result = new StringBuilder();
        for (byte value : hash) result.append(String.format("%02x", value & 0xff));
        return result.toString();
    }
}
