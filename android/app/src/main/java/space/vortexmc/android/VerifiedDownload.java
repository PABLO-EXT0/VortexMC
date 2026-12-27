package space.vortexmc.android;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;

/** Downloads a pinned runtime or Fabric artifact and only exposes it after verification. */
public final class VerifiedDownload {
    private static final int CONNECT_TIMEOUT_MS = 15_000;
    private static final int READ_TIMEOUT_MS = 30_000;
    private static final int MAX_REDIRECTS = 5;
    private static final int BUFFER_SIZE = 32 * 1024;
    private static final String[] HOSTS = {
            "maven.fabricmc.net", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"
    };

    private VerifiedDownload() {}

    /** Fetches an exact-size archive with the supplied SHA-256, reusing an already verified destination. */
    public static void fetch(URL url, File destination, long size, String sha256) throws IOException {
        if (url == null || destination == null) throw new IllegalArgumentException("URL and destination are required");
        if (size <= 0) throw new IllegalArgumentException("Expected size must be positive");
        String expectedHash = normalizeHash(sha256);
        validateUrl(url);
        if (!"github.com".equalsIgnoreCase(url.getHost()) && !"maven.fabricmc.net".equalsIgnoreCase(url.getHost())) {
            throw new IOException("Unsupported download source");
        }
        if (destination.exists() && destination.isFile() && destination.length() == size
                && expectedHash.equals(hashFile(destination))) return;

        File parent = destination.getAbsoluteFile().getParentFile();
        if (parent == null || (!parent.isDirectory() && !parent.mkdirs())) {
            throw new IOException("Cannot create download directory");
        }
        File temporary = File.createTempFile(".vortex-download-", ".part", parent);
        boolean installed = false;
        try {
            String actualHash = download(url, temporary, size);
            if (!expectedHash.equals(actualHash)) throw new IOException("Downloaded archive SHA-256 mismatch");
            try {
                java.nio.file.Files.move(temporary.toPath(), destination.toPath(),
                        java.nio.file.StandardCopyOption.ATOMIC_MOVE,
                        java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                throw new IOException("Atomic replacement is not supported for destination", e);
            }
            installed = true;
        } finally {
            if (!installed && temporary.exists()) temporary.delete();
        }
    }

    private static String download(URL initial, File temporary, long expectedSize) throws IOException {
        URL current = initial;
        for (int redirects = 0; ; redirects++) {
            validateUrl(current);
            HttpURLConnection connection = (HttpURLConnection) current.openConnection();
            connection.setInstanceFollowRedirects(false);
            connection.setConnectTimeout(CONNECT_TIMEOUT_MS);
            connection.setReadTimeout(READ_TIMEOUT_MS);
            connection.setRequestProperty("User-Agent", "VortexMC-Android");
            try {
                int status = connection.getResponseCode();
                if (status == HttpURLConnection.HTTP_MOVED_PERM || status == HttpURLConnection.HTTP_MOVED_TEMP
                        || status == HttpURLConnection.HTTP_SEE_OTHER || status == 307 || status == 308) {
                    if (redirects >= MAX_REDIRECTS) throw new IOException("Too many download redirects");
                    String location = connection.getHeaderField("Location");
                    if (location == null || location.trim().isEmpty()) throw new IOException("Redirect without location");
                    if ("maven.fabricmc.net".equals(initial.getHost())) throw new IOException("Unexpected Maven redirect");
                    current = new URL(current, location);
                    if ("maven.fabricmc.net".equals(current.getHost())) throw new IOException("Unexpected release redirect");
                    validateUrl(current);
                    continue;
                }
                if (status != HttpURLConnection.HTTP_OK) throw new IOException("Download failed with HTTP " + status);
                MessageDigest digest = sha256Digest();
                long count = 0;
                try (InputStream input = new BufferedInputStream(connection.getInputStream());
                     BufferedOutputStream output = new BufferedOutputStream(new FileOutputStream(temporary))) {
                    byte[] buffer = new byte[BUFFER_SIZE];
                    int read;
                    while ((read = input.read(buffer)) != -1) {
                        count += read;
                        if (count > expectedSize) throw new IOException("Downloaded archive exceeds expected size");
                        digest.update(buffer, 0, read);
                        output.write(buffer, 0, read);
                    }
                }
                if (count != expectedSize) throw new IOException("Downloaded archive size mismatch");
                return hex(digest.digest());
            } finally {
                connection.disconnect();
            }
        }
    }

    private static void validateUrl(URL url) throws IOException {
        String host = url.getHost() == null ? "" : url.getHost().toLowerCase(Locale.ROOT);
        if (!"https".equalsIgnoreCase(url.getProtocol()) || !allowedHost(host)
                || url.getUserInfo() != null || (url.getPort() != -1 && url.getPort() != 443)) {
            throw new IOException("Download URL is not an permitted HTTPS URL");
        }
    }

    private static boolean allowedHost(String host) {
        for (String allowed : HOSTS) if (allowed.equals(host)) return true;
        return false;
    }

    private static String normalizeHash(String hash) {
        if (hash == null || !hash.matches("(?i)[0-9a-f]{64}")) {
            throw new IllegalArgumentException("SHA-256 must contain 64 hexadecimal characters");
        }
        return hash.toLowerCase(Locale.ROOT);
    }

    private static String hashFile(File file) throws IOException {
        MessageDigest digest = sha256Digest();
        try (InputStream input = new BufferedInputStream(new FileInputStream(file))) {
            byte[] buffer = new byte[BUFFER_SIZE];
            int read;
            while ((read = input.read(buffer)) != -1) digest.update(buffer, 0, read);
        }
        return hex(digest.digest());
    }

    private static MessageDigest sha256Digest() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException e) { throw new AssertionError("SHA-256 unavailable", e); }
    }

    private static String hex(byte[] bytes) {
        StringBuilder out = new StringBuilder(bytes.length * 2);
        for (byte value : bytes) out.append(String.format(Locale.ROOT, "%02x", value & 0xff));
        return out.toString();
    }
}
