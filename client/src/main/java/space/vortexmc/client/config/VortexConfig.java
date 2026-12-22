package space.vortexmc.client.config;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.AtomicMoveNotSupportedException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Map;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

/**
 * The client's JSON settings file (config/vortexclient.json).
 *
 * <p>Loading never fails: a missing file gives defaults, a corrupt file is moved to {@code .broken} and gives
 * defaults, and bad or missing values inside a valid file are replaced by defaults. Saving writes a temp file and
 * then moves it over the real one.
 */
public final class VortexConfig {
    public static final int SCHEMA_VERSION = 1;
    public static final String FILE_NAME = "vortexclient.json";

    private static final Logger LOGGER = LoggerFactory.getLogger("VortexClient/Config");
    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    private final Path file;
    private final Map<String, HudElementSettings> hud = new LinkedHashMap<>();

    private VortexConfig(Path file) {
        this.file = file;
    }

    /** Loads settings from {@code file}. Never throws; see the class javadoc for the fallbacks. */
    public static VortexConfig load(Path file) {
        VortexConfig config = new VortexConfig(file);
        if (!Files.exists(file)) {
            return config;
        }
        try {
            String text = Files.readString(file, StandardCharsets.UTF_8);
            JsonElement root = JsonParser.parseString(text);
            if (!root.isJsonObject()) {
                throw new IllegalArgumentException("root is not a JSON object");
            }
            config.readRoot(root.getAsJsonObject());
        } catch (IOException e) {
            LOGGER.warn("Could not read {}, using defaults", file, e);
            config.hud.clear();
        } catch (RuntimeException e) {
            LOGGER.warn("{} is corrupt, moving it aside and using defaults", file, e);
            config.hud.clear();
            quarantine(file);
        }
        return config;
    }

    /** The file this configuration reads from and saves to. */
    public Path file() {
        return file;
    }

    /** All HUD element settings by element id. The map is a read-only view; use {@link #element(String)} to change one. */
    public Map<String, HudElementSettings> hud() {
        return Collections.unmodifiableMap(hud);
    }

    /** Settings for one HUD element, creating default settings the first time an id is asked for. */
    public HudElementSettings element(String id) {
        return hud.computeIfAbsent(id, key -> new HudElementSettings());
    }

    /** Writes the settings to the file through a temp file, so a crash never leaves a half-written config. */
    public void save() throws IOException {
        JsonObject hudJson = new JsonObject();
        for (Map.Entry<String, HudElementSettings> entry : hud.entrySet()) {
            hudJson.add(entry.getKey(), GSON.toJsonTree(entry.getValue().sanitize()));
        }
        JsonObject root = new JsonObject();
        root.addProperty("version", SCHEMA_VERSION);
        root.add("hud", hudJson);

        Path parent = file.toAbsolutePath().getParent();
        if (parent != null) {
            Files.createDirectories(parent);
        }
        Path temp = file.resolveSibling(file.getFileName() + ".tmp");
        Files.writeString(temp, GSON.toJson(root) + "\n", StandardCharsets.UTF_8);
        try {
            Files.move(temp, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } catch (AtomicMoveNotSupportedException e) {
            Files.move(temp, file, StandardCopyOption.REPLACE_EXISTING);
        }
    }

    private void readRoot(JsonObject root) {
        JsonElement hudJson = root.get("hud");
        if (hudJson == null || !hudJson.isJsonObject()) {
            return;
        }
        for (Map.Entry<String, JsonElement> entry : hudJson.getAsJsonObject().entrySet()) {
            String id = entry.getKey();
            if (id == null || id.isBlank()) {
                continue;
            }
            hud.put(id, readElement(entry.getValue()));
        }
    }

    private static HudElementSettings readElement(JsonElement json) {
        if (json == null || !json.isJsonObject()) {
            return new HudElementSettings();
        }
        JsonObject obj = json.getAsJsonObject();
        HudElementSettings defaults = new HudElementSettings();
        return new HudElementSettings(
            readBoolean(obj, "enabled", defaults.enabled),
            readEnum(obj, "anchorX", HorizontalAnchor.class, defaults.anchorX),
            readEnum(obj, "anchorY", VerticalAnchor.class, defaults.anchorY),
            readInt(obj, "offsetX", defaults.offsetX),
            readInt(obj, "offsetY", defaults.offsetY),
            readFloat(obj, "scale", defaults.scale)
        ).sanitize();
    }

    private static boolean readBoolean(JsonObject obj, String key, boolean fallback) {
        JsonElement value = obj.get(key);
        return value != null && value.isJsonPrimitive() && value.getAsJsonPrimitive().isBoolean()
            ? value.getAsBoolean()
            : fallback;
    }

    private static int readInt(JsonObject obj, String key, int fallback) {
        JsonElement value = obj.get(key);
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isNumber()) {
            return fallback;
        }
        double number = value.getAsDouble();
        if (Double.isNaN(number)) {
            return fallback;
        }
        return (int) Math.max(Integer.MIN_VALUE, Math.min(Integer.MAX_VALUE, Math.round(number)));
    }

    private static float readFloat(JsonObject obj, String key, float fallback) {
        JsonElement value = obj.get(key);
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isNumber()) {
            return fallback;
        }
        return value.getAsFloat();
    }

    private static <E extends Enum<E>> E readEnum(JsonObject obj, String key, Class<E> type, E fallback) {
        JsonElement value = obj.get(key);
        if (value == null || !value.isJsonPrimitive() || !value.getAsJsonPrimitive().isString()) {
            return fallback;
        }
        try {
            return Enum.valueOf(type, value.getAsString().trim().toUpperCase(Locale.ROOT));
        } catch (IllegalArgumentException e) {
            return fallback;
        }
    }

    private static void quarantine(Path file) {
        Path broken = file.resolveSibling(file.getFileName() + ".broken");
        try {
            Files.move(file, broken, StandardCopyOption.REPLACE_EXISTING);
            LOGGER.warn("Corrupt config saved as {}", broken);
        } catch (IOException e) {
            LOGGER.warn("Could not move corrupt config {} aside", file, e);
        }
    }
}
