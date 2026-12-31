package space.vortexmc.android;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.regex.Pattern;

/** Strict parsing helpers for Fabric and Quilt Meta loader records and installer profiles. */
public final class FabricProfile {
    private static final Pattern VERSION = Pattern.compile("[A-Za-z0-9][A-Za-z0-9._+\\-]{0,63}");
    private static final Pattern MAIN_CLASS = Pattern.compile("[A-Za-z_$][A-Za-z0-9_$]*(\\.[A-Za-z_$][A-Za-z0-9_$]*)+");
    private static final Pattern COORDINATE = Pattern.compile("[A-Za-z0-9_-]+(?:\\.[A-Za-z0-9_-]+)*:[A-Za-z0-9_.-]+:[A-Za-z0-9_.+\\-]+(?::[A-Za-z0-9_.-]+)*(?:@[A-Za-z0-9]+)?");

    private FabricProfile() {}

    /** Returns the first stable Fabric or Quilt loader version in Meta response order. */
    public static String stableLoader(String gameVersion, JSONArray versions) {
        requireVersion(gameVersion, "game version");
        if (versions == null) throw new IllegalArgumentException("Missing loader versions");
        String firstRelease = null;
        String firstValid = null;
        for (int i = 0; i < versions.length(); i++) {
            JSONObject item = versions.optJSONObject(i);
            JSONObject loader = item == null ? null : item.optJSONObject("loader");
            if (loader == null) continue;
            String version = loader.optString("version", "");
            if (!isVersion(version)) continue;
            if (loader.optBoolean("stable", false)) return version;
            String lower = version.toLowerCase(java.util.Locale.ROOT);
            if (firstRelease == null && !lower.contains("beta") && !lower.contains("alpha")) {
                firstRelease = version;
            }
            if (firstValid == null) firstValid = version;
        }
        if (firstRelease != null) return firstRelease;
        if (firstValid != null) return firstValid;
        throw new IllegalArgumentException("No stable loader for Minecraft " + gameVersion);
    }

    /** Validates and returns a defensive copy of a Fabric installer profile. */
    public static JSONObject validate(String gameVersion, String loader, JSONObject profile) {
        return validateLoader("fabric", gameVersion, loader, profile);
    }

    /** Validates and returns a defensive copy of a Fabric or Quilt installer profile. */
    public static JSONObject validateLoader(String loaderKind, String gameVersion, String loaderVersion, JSONObject profile) {
        requireVersion(gameVersion, "game version");
        requireVersion(loaderVersion, "loader version");
        if (profile == null) throw new IllegalArgumentException("Missing loader profile");
        try {
            String prefix = "quilt".equalsIgnoreCase(loaderKind) ? "quilt-loader-" : "fabric-loader-";
            String expectedId = prefix + loaderVersion + "-" + gameVersion;
            if (!expectedId.equals(profile.optString("id", ""))) throw new IllegalArgumentException("Loader profile id mismatch");
            if (!gameVersion.equals(profile.optString("inheritsFrom", ""))) throw new IllegalArgumentException("Loader profile game version mismatch");
            String mainClass = profile.optString("mainClass", "");
            if (!MAIN_CLASS.matcher(mainClass).matches()) throw new IllegalArgumentException("Invalid loader main class");
            JSONArray libraries = profile.optJSONArray("libraries");
            if (libraries == null || libraries.length() == 0) throw new IllegalArgumentException("Missing loader libraries");
            for (int i = 0; i < libraries.length(); i++) {
                JSONObject library = libraries.optJSONObject(i);
                String name = library == null ? "" : library.optString("name", "");
                if (!COORDINATE.matcher(name).matches()) throw new IllegalArgumentException("Invalid loader library coordinate");
                if (library.has("url") && !library.isNull("url")) {
                    String url = library.optString("url", "");
                    if (!url.isEmpty() && !url.startsWith("https://")) {
                        throw new IllegalArgumentException("Library URL must use HTTPS");
                    }
                }
            }
            return new JSONObject(profile.toString());
        } catch (JSONException e) {
            throw new IllegalArgumentException("Malformed loader profile", e);
        }
    }

    private static boolean isVersion(String value) {
        return value != null && VERSION.matcher(value).matches() && !value.contains("..") && !value.endsWith(".");
    }

    private static void requireVersion(String value, String label) {
        if (!isVersion(value)) throw new IllegalArgumentException("Invalid " + label);
    }
}
