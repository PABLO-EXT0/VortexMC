package space.vortexmc.client.hud;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import org.junit.jupiter.api.Test;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.hud.HudPlacement.Box;

class HudDefaultsTest {
    private static final int W = 320;
    private static final int H = 240;

    @Test
    void defaultPartsDoNotOverlapAtTheSmallestGuiSize() {
        Box fps = HudPlacement.resolve(HudDefaults.fps(), W, H, 60, HudMetrics.PANEL_HEIGHT);
        Box coords = HudPlacement.resolve(HudDefaults.coordinates(), W, H, 120, HudMetrics.PANEL_HEIGHT);
        Box keys = HudPlacement.resolve(HudDefaults.keystrokes(), W, H, HudMetrics.KEYS_WIDTH, HudMetrics.KEYS_HEIGHT);
        assertFalse(overlaps(fps, coords));
        assertFalse(overlaps(fps, keys));
        assertFalse(overlaps(coords, keys));
    }

    @Test
    void activeCheatsListSitsTopRightAwayFromTheFpsPanel() {
        Box fps = HudPlacement.resolve(HudDefaults.fps(), W, H, 60, HudMetrics.PANEL_HEIGHT);
        Box coords = HudPlacement.resolve(HudDefaults.coordinates(), W, H, 120, HudMetrics.PANEL_HEIGHT);
        int widest = 120;
        int tallest = HudMetrics.PANEL_HEIGHT * 4;
        Box cheats = HudPlacement.resolve(HudDefaults.cheats(), W, H, widest, tallest);
        assertEquals(W - HudMetrics.MARGIN, cheats.right());
        assertEquals(HudMetrics.MARGIN, cheats.y());
        assertFalse(overlaps(cheats, fps));
        assertFalse(overlaps(cheats, coords));
    }

    @Test
    void coordinatesSitUnderTheFpsPanel() {
        Box fps = HudPlacement.resolve(HudDefaults.fps(), W, H, 60, HudMetrics.PANEL_HEIGHT);
        Box coords = HudPlacement.resolve(HudDefaults.coordinates(), W, H, 120, HudMetrics.PANEL_HEIGHT);
        assertFalse(coords.y() < fps.bottom());
        assertFalse(coords.y() - fps.bottom() > HudMetrics.MARGIN);
    }

    @Test
    void defaultsAreEnabledAtFullScale() {
        for (HudElementSettings s : List.of(HudDefaults.fps(), HudDefaults.coordinates(), HudDefaults.keystrokes(), HudDefaults.cheats())) {
            assertTrue(s.enabled);
            assertEquals(1F, s.scale);
        }
    }

    private static boolean overlaps(Box a, Box b) {
        return a.x() < b.right() && b.x() < a.right() && a.y() < b.bottom() && b.y() < a.bottom();
    }
}
