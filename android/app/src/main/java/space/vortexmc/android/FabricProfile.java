package space.vortexmc.android;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.util.regex.Pattern;

/** Strict parsing helpers for Fabric Meta loader records and installer profiles. */
public final class FabricProfile {
    private static final Pattern VERSION = Pattern.compile("[A-Za-z0-9][A-Za-z0-9._+\\-]{0,63}");
    private static final Pattern MAIN_CLASS = Pattern.compile("[A-Za-z_$][A-Za-z0-9_$]*(\\.[A-Za-z_$][A-Za-z0-9_$]*)+");
    private static final Pattern COORDINATE = Pattern.compile("[A-Za-z0-9_-]+(?:\\.[A-Za-z0-9_-]+)*:[A-Za-z0-9_.-]+:[A-Za-z0-9_.+\\-]+(?::[A-Za-z0-9_.-]+)?");

    private FabricProfile() {}

    /** Returns the first stable Fabric loader version in Fabric Meta's response order. */
    public static String stableLoader(String gameVersion, JSONArray versions) {
        requireVersion(gameVersion, "game version");
        if (versions == null) throw new IllegalArgumentException("Missing Fabric loader versions");
        for (int i = 0; i < versions.length(); i++) {
            JSONObject item = versions.optJSONObject(i);
            JSONObject loader = item == null ? null : item.optJSONObject("loader");
            if (loader == null || !loader.optBoolean("stable", false)) continue;
            String version = loader.optString("version", "");
            if (isVersion(version)) return version;
        }
        throw new IllegalArgumentException("No stable Fabric loader for Minecraft " + gameVersion);
    }

    /** Validates and returns a defensive copy of a Fabric installer profile. */
    public static JSONObject validate(String gameVersion, String loader, JSONObject profile) {
        requireVersion(gameVersion, "game version");
        requireVersion(loader, "loader version");
        if (profile == null) throw new IllegalArgumentException("Missing Fabric profile");
        try {
            String expectedId = "fabric-loader-" + loader + "-" + gameVersion;
            if (!expectedId.equals(profile.optString("id", ""))) throw new IllegalArgumentException("Fabric profile id mismatch");
            if (!gameVersion.equals(profile.optString("inheritsFrom", ""))) throw new IllegalArgumentException("Fabric profile game version mismatch");
            String mainClass = profile.optString("mainClass", "");
            if (!MAIN_CLASS.matcher(mainClass).matches()) throw new IllegalArgumentException("Invalid Fabric main class");
            JSONArray libraries = profile.optJSONArray("libraries");
            if (libraries == null || libraries.length() == 0) throw new IllegalArgumentException("Missing Fabric libraries");
            for (int i = 0; i < libraries.length(); i++) {
                JSONObject library = libraries.optJSONObject(i);
                String name = library == null ? "" : library.optString("name", "");
                if (!COORDINATE.matcher(name).matches()) throw new IllegalArgumentException("Invalid Fabric library coordinate");
            }
            return new JSONObject(profile.toString());
        } catch (JSONException e) {
            throw new IllegalArgumentException("Malformed Fabric profile", e);
        }
    }

    private static boolean isVersion(String value) {
        return value != null && VERSION.matcher(value).matches() && !value.contains("..") && !value.endsWith(".");
    }

    private static void requireVersion(String value, String label) {
        if (!isVersion(value)) throw new IllegalArgumentException("Invalid " + label);
    }
}
