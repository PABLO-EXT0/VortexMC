package space.vortexmc.client.hud;

import space.vortexmc.client.config.HorizontalAnchor;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.config.VerticalAnchor;

/** Ids and default placement of the HUD elements. Pure, no game classes. */
public final class HudDefaults {
    public static final String FPS = "hud.fps";
    public static final String KEYSTROKES = "hud.keystrokes";
    public static final String COORDINATES = "hud.coords";
    public static final String CHEATS = "hud.cheats";

    private HudDefaults() {
    }

    /** Copies every field of {@code source} into {@code target}. */
    public static void copyInto(HudElementSettings target, HudElementSettings source) {
        target.enabled = source.enabled;
        target.anchorX = source.anchorX;
        target.anchorY = source.anchorY;
        target.offsetX = source.offsetX;
        target.offsetY = source.offsetY;
        target.scale = source.scale;
    }

    /** Top left. */
    public static HudElementSettings fps() {
        return new HudElementSettings(true, HorizontalAnchor.LEFT, VerticalAnchor.TOP, HudMetrics.MARGIN, HudMetrics.MARGIN, 1F);
    }

    /** Top left, directly under the FPS panel. */
    public static HudElementSettings coordinates() {
        return new HudElementSettings(true, HorizontalAnchor.LEFT, VerticalAnchor.TOP, HudMetrics.MARGIN, HudMetrics.COORDINATES_DEFAULT_Y, 1F);
    }

    /** Top right: the list of cheats that are on. */
    public static HudElementSettings cheats() {
        return new HudElementSettings(true, HorizontalAnchor.RIGHT, VerticalAnchor.TOP, HudMetrics.MARGIN, HudMetrics.MARGIN, 1F);
    }

    /** Bottom left. */
    public static HudElementSettings keystrokes() {
        return new HudElementSettings(true, HorizontalAnchor.LEFT, VerticalAnchor.BOTTOM, HudMetrics.MARGIN, HudMetrics.MARGIN, 1F);
    }
}
