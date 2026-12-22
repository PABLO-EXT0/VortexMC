package space.vortexmc.client.hud;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;

/**
 * One part of the HUD: a panel with its own id, default placement and drawing. The renderer places it at its
 * configured anchor, offset and scale, so {@link #draw} works in its own coordinates from (0, 0).
 */
public interface HudElement {
    /** Stable id, also the key in the settings file, such as {@code hud.fps}. */
    String id();

    /** Translated name, shown in the editor and on the toggle chips. */
    Component displayName();

    /** Where this element may run. */
    FeatureGroup group();

    /** Placement used by the first launch and by the editor's Reset. */
    HudElementSettings defaultPlacement();

    /** Unscaled width in GUI pixels, from the current contents. */
    int width();

    /** Unscaled height in GUI pixels. */
    int height();

    /** True when the game's own settings hide this element, such as the reducedDebugInfo game rule. */
    default boolean hiddenByGame() {
        return false;
    }

    /** Draws the element with its top-left corner at (0, 0). {@code opacity} from 0 to 1 scales every colour. */
    void draw(GuiGraphicsExtractor g, float opacity);
}
