package space.vortexmc.client.config;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class VortexConfigTest {
    @TempDir
    Path dir;

    @Test
    void missingFileGivesDefaults() {
        VortexConfig config = VortexConfig.load(dir.resolve("vortexclient.json"));
        assertTrue(config.hud().isEmpty());
        assertEquals(new HudElementSettings(), config.element("hud.fps"));
    }

    @Test
    void saveAndLoadRoundTrip() throws IOException {
        Path file = dir.resolve("config").resolve("vortexclient.json");
        VortexConfig config = VortexConfig.load(file);
        config.element("hud.fps").enabled = false;
        config.element("hud.fps").anchorX = HorizontalAnchor.RIGHT;
        config.element("hud.fps").anchorY = VerticalAnchor.BOTTOM;
        config.element("hud.fps").offsetX = -12;
        config.element("hud.fps").offsetY = 34;
        config.element("hud.fps").scale = 1.5F;
        config.element("hud.coords");
        config.save();

        assertFalse(Files.exists(file.resolveSibling("vortexclient.json.tmp")), "temp file must be moved away");
        VortexConfig loaded = VortexConfig.load(file);
        assertEquals(config.hud(), loaded.hud());
        assertEquals(1.5F, loaded.element("hud.fps").scale);
        assertEquals(HorizontalAnchor.RIGHT, loaded.element("hud.fps").anchorX);
    }

    @Test
    void corruptFileIsMovedAsideAndDefaultsUsed() throws IOException {
        Path file = dir.resolve("vortexclient.json");
        Files.writeString(file, "{ \"hud\": { \"hud.fps\": ", StandardCharsets.UTF_8);

        VortexConfig config = VortexConfig.load(file);

        assertTrue(config.hud().isEmpty());
        assertFalse(Files.exists(file));
        assertTrue(Files.exists(dir.resolve("vortexclient.json.broken")));
    }

    @Test
    void nonObjectRootIsTreatedAsCorrupt() throws IOException {
        Path file = dir.resolve("vortexclient.json");
        Files.writeString(file, "[1, 2, 3]", StandardCharsets.UTF_8);

        VortexConfig config = VortexConfig.load(file);

        assertTrue(config.hud().isEmpty());
        assertTrue(Files.exists(dir.resolve("vortexclient.json.broken")));
    }

    @Test
    void badValuesAreReplacedOrClamped() throws IOException {
        Path file = dir.resolve("vortexclient.json");
        Files.writeString(file, """
            {
              "version": 1,
              "hud": {
                "hud.fps": {
                  "enabled": "yes",
                  "anchorX": "SIDEWAYS",
                  "anchorY": null,
                  "offsetX": "far",
                  "offsetY": 999999,
                  "scale": -3
                },
                "hud.coords": {
                  "anchorX": "center",
                  "scale": 1000,
                  "offsetX": -50000
                },
                "hud.broken": 42,
                "": {},
                "hud.null": null
              }
            }
            """, StandardCharsets.UTF_8);

        VortexConfig config = VortexConfig.load(file);

        HudElementSettings fps = config.element("hud.fps");
        assertTrue(fps.enabled, "non-boolean enabled falls back to default");
        assertEquals(HorizontalAnchor.LEFT, fps.anchorX, "unknown enum falls back to default");
        assertEquals(VerticalAnchor.TOP, fps.anchorY, "null enum falls back to default");
        assertEquals(0, fps.offsetX, "non-number offset falls back to default");
        assertEquals(HudElementSettings.MAX_OFFSET, fps.offsetY, "large offset is clamped");
        assertEquals(1.0F, fps.scale, "negative scale falls back to default");

        HudElementSettings coords = config.element("hud.coords");
        assertEquals(HorizontalAnchor.CENTER, coords.anchorX, "enum names are case-insensitive");
        assertEquals(HudElementSettings.MAX_SCALE, coords.scale, "large scale is clamped");
        assertEquals(-HudElementSettings.MAX_OFFSET, coords.offsetX, "negative offset is clamped");
        assertTrue(coords.enabled);

        assertEquals(new HudElementSettings(), config.element("hud.broken"));
        assertEquals(new HudElementSettings(), config.element("hud.null"));
        assertFalse(config.hud().containsKey(""), "blank ids are ignored");
    }

    @Test
    void saveNeverLeavesInvalidValuesOnDisk() throws IOException {
        Path file = dir.resolve("vortexclient.json");
        VortexConfig config = VortexConfig.load(file);
        HudElementSettings bad = config.element("hud.fps");
        bad.scale = Float.NaN;
        bad.offsetX = Integer.MAX_VALUE;
        bad.anchorX = null;
        config.save();

        HudElementSettings saved = VortexConfig.load(file).element("hud.fps");
        assertEquals(1.0F, saved.scale);
        assertEquals(HudElementSettings.MAX_OFFSET, saved.offsetX);
        assertEquals(HorizontalAnchor.LEFT, saved.anchorX);
    }
}
