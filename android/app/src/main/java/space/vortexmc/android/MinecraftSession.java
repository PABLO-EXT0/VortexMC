package space.vortexmc.android;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Locale;

/** In-memory, service-verified Minecraft Java account session. Never persists credentials. */
final class MinecraftSession {
    private static final String ENTITLEMENTS = "https://api.minecraftservices.com/entitlements/mcstore";
    private static final String PROFILE = "https://api.minecraftservices.com/minecraft/profile";
    private static final int MAX_RESPONSE_BYTES = 1024 * 1024;

    final String token;
    final String xuid;
    final String clientId;
    final String name;
    final String uuid;

    private MinecraftSession(String token, String xuid, String clientId, String name, String uuid) {
        this.token = token;
        this.xuid = xuid;
        this.clientId = clientId;
        this.name = name;
        this.uuid = uuid;
    }

    private static MinecraftSession active;
    private static boolean preferOffline;
    private static long generation;
    private static MinecraftSession remembered;
    private static final MinecraftSession OFFLINE_SESSION =
            new MinecraftSession(null, null, null, "Player", "00000000000000000000000000000000");

    static synchronized void initialize(android.content.Context context) {
        OfflineAccess.initialize(context);
    }

    static synchronized MinecraftSession microsoftAccount() { return active; }

    static synchronized void useOffline() { preferOffline = true; }

    static synchronized void useMicrosoft() { if (active != null) preferOffline = false; }

    static synchronized MinecraftSession forPlay() {
        if (active != null && !preferOffline) return active;
        if (!OfflineAccess.isOwner()) return null;
        return OFFLINE_SESSION;
    }

    boolean offlineOnly() { return token == null; }

    static synchronized MinecraftSession current() { return active; }

    static synchronized void signOut() {
        generation++;
        active = null;
        remembered = null;
        preferOffline = true;
    }

    static synchronized boolean canPlayOffline(MinecraftSession session) {
        return session != null && forPlay() == session && OfflineAccess.allows(session);
    }

    static boolean shouldUseCacheOnly(MinecraftSession session, boolean deviceOffline) {
        return session != null && deviceOffline;
    }

    private static synchronized long beginVerification() {
        active = null;
        remembered = null;
        generation++;
        return generation;
    }

    /** Confirms Java entitlement and profile with Minecraft Services using the supplied bearer token. */
    static MinecraftSession verify(String token, String xuid, String clientId) throws Exception {
        return verify(token, xuid, clientId, () -> true);
    }

    static MinecraftSession verify(String token, String xuid, String clientId, java.util.function.BooleanSupplier valid) throws Exception {
        if (!valid.getAsBoolean()) throw new IOException("Sign-in was cancelled.");
        long attempt = beginVerification();
        validateInputs(token, xuid, clientId);
        return accept(attempt, token, xuid, clientId, get(ENTITLEMENTS, token), get(PROFILE, token), valid);
    }

    private static MinecraftSession accept(long attempt, String token, String xuid, String clientId,
                                           JSONObject entitlements, JSONObject profile, java.util.function.BooleanSupplier valid) throws IOException {
        JSONArray items = entitlements.optJSONArray("items");
        boolean javaProduct = false;
        boolean javaGame = false;
        if (items != null) {
            for (int i = 0; i < items.length(); i++) {
                JSONObject item = items.optJSONObject(i);
                if (item == null) continue;
                String name = item.optString("name", "");
                if ("product_minecraft".equals(name)) javaProduct = true;
                if ("game_minecraft".equals(name)) javaGame = true;
            }
        }
        if (!javaProduct || !javaGame) throw new IOException("This Microsoft account has no verified Minecraft Java entitlement.");

        String uuid = profile.optString("id", "").toLowerCase(Locale.ROOT);
        String name = profile.optString("name", "");
        if (!uuid.matches("[0-9a-f]{32}")) throw new IOException("Minecraft Services returned an invalid player UUID.");
        if (!name.matches("[A-Za-z0-9_]{1,16}")) throw new IOException("Minecraft Services returned an invalid player name.");
        synchronized (MinecraftSession.class) {
            if (attempt != generation || !valid.getAsBoolean()) throw new IOException("Sign-in was cancelled.");
            MinecraftSession verified = new MinecraftSession(token, xuid, clientId, name, uuid);
            remembered = new MinecraftSession(null, null, null, name, uuid);
            preferOffline = false;
            OfflineAccess.setOwner(true);
            active = verified;
            return active;
        }
    }

    private static void validateInputs(String token, String xuid, String clientId) {
        if (token == null || token.length() < 16 || token.length() > 16384 || containsHeaderBreak(token))
            throw new IllegalArgumentException("A valid Minecraft access token is required.");
        if (xuid == null || !xuid.matches("[0-9]{1,20}"))
            throw new IllegalArgumentException("A numeric Xbox user ID is required.");
        if (clientId == null || clientId.length() < 1 || clientId.length() > 256 || containsHeaderBreak(clientId))
            throw new IllegalArgumentException("A valid OAuth client ID is required.");
    }

    private static boolean containsHeaderBreak(String value) {
        return value.indexOf('\r') >= 0 || value.indexOf('\n') >= 0;
    }

    private static JSONObject get(String address, String token) throws Exception {
        URL url = new URL(address);
        if (!"https".equalsIgnoreCase(url.getProtocol()) || !"api.minecraftservices.com".equalsIgnoreCase(url.getHost()))
            throw new IOException("Minecraft Services URL is not approved.");
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setRequestMethod("GET");
        connection.setConnectTimeout(15000);
        connection.setReadTimeout(20000);
        connection.setInstanceFollowRedirects(false);
        connection.setRequestProperty("Authorization", "Bearer " + token);
        connection.setRequestProperty("Accept", "application/json");
        try {
            int status = connection.getResponseCode();
            if (status != HttpURLConnection.HTTP_OK) {
                if (status == HttpURLConnection.HTTP_UNAUTHORIZED) throw new IOException("Minecraft access token was rejected or expired.");
                if (status == HttpURLConnection.HTTP_FORBIDDEN) throw new IOException("Minecraft Services denied this account request.");
                if (status >= 300 && status < 400) throw new IOException("Minecraft Services redirect was refused.");
                throw new IOException("Minecraft Services request failed with HTTP " + status + ".");
            }
            byte[] body;
            try (InputStream input = connection.getInputStream(); ByteArrayOutputStream output = new ByteArrayOutputStream()) {
                byte[] buffer = new byte[8192];
                int read;
                int total = 0;
                while ((read = input.read(buffer)) != -1) {
                    total += read;
                    if (total > MAX_RESPONSE_BYTES) throw new IOException("Minecraft Services response was too large.");
                    output.write(buffer, 0, read);
                }
                body = output.toByteArray();
            }
            return new JSONObject(new String(body, StandardCharsets.UTF_8));
        } finally {
            connection.disconnect();
        }
    }
}
