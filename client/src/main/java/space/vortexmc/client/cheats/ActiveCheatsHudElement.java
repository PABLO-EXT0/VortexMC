package space.vortexmc.client.cheats;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.hud.HudDefaults;
import space.vortexmc.client.hud.HudElement;
import space.vortexmc.client.hud.HudEditorScreen;
import space.vortexmc.client.hud.HudMetrics;
import space.vortexmc.client.hud.HudStyle;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * The list of cheats that are on, one per line, so the player always sees what is switched on. Draws nothing in the
 * game when no cheat is on. In the HUD editor it always shows a sample, so the part can be placed.
 */
public final class ActiveCheatsHudElement implements HudElement {
    /** Space between two lines, below the line height. */
    private static final int LINE_GAP = 3;
    private static final int LINE_STEP = HudMetrics.LINE_HEIGHT + LINE_GAP;

    @Override
    public String id() {
        return HudDefaults.CHEATS;
    }

    @Override
    public Component displayName() {
        return Component.translatable("vortexclient.hud.cheats.name");
    }

    @Override
    public FeatureGroup group() {
        return FeatureGroup.SOLO_WORLD_ONLY;
    }

    @Override
    public HudElementSettings defaultPlacement() {
        return HudDefaults.cheats();
    }

    @Override
    public int width() {
        int widest = 0;
        for (String line : lines()) {
            widest = Math.max(widest, VxDraw.width(line));
        }
        return HudMetrics.PAD_X * 2 + widest;
    }

    @Override
    public int height() {
        int count = Math.max(1, lines().size());
        return HudMetrics.PAD_Y * 2 + count * HudMetrics.LINE_HEIGHT + (count - 1) * LINE_GAP;
    }

    @Override
    public void draw(GuiGraphicsExtractor g, float opacity) {
        List<String> lines = lines();
        if (lines.isEmpty()) {
            return;
        }
        HudStyle.panel(g, 0, 0, width(), height(), opacity);
        for (int i = 0; i < lines.size(); i++) {
            int y = HudMetrics.PAD_Y + i * LINE_STEP;
            VxDraw.text(g, lines.get(i), HudMetrics.PAD_X, y, VxDraw.scaleAlpha(VxTheme.INK, opacity));
        }
    }

    /** The lines to show: the sample in the editor, otherwise the cheats that are on. */
    private static List<String> lines() {
        if (Minecraft.getInstance().gui.screen() instanceof HudEditorScreen) {
            return List.of(Cheat.FLY.displayName().getString(), Cheat.XRAY.displayName().getString());
        }
        List<String> lines = new ArrayList<>();
        for (Cheat cheat : Cheats.active()) {
            lines.add(label(cheat));
        }
        return lines;
    }

    private static String label(Cheat cheat) {
        if (cheat == Cheat.SPEED) {
            return Component.translatable("vortexclient.cheat.speed_level", Cheats.speedLevel()).getString();
        }
        return cheat.displayName().getString();
    }
}
