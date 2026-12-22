package space.vortexmc.client.hud;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/** "144 FPS": the number in ink, the unit muted. */
final class FpsHudElement implements HudElement {
    private int shownFps = Integer.MIN_VALUE;
    private String number = "";
    private int numberWidth;
    private String unit;
    private int unitWidth;

    @Override
    public String id() {
        return HudDefaults.FPS;
    }

    @Override
    public Component displayName() {
        return Component.translatable("vortexclient.hud.fps.name");
    }

    @Override
    public FeatureGroup group() {
        return FeatureGroup.EVERYWHERE;
    }

    @Override
    public HudElementSettings defaultPlacement() {
        return HudDefaults.fps();
    }

    @Override
    public int width() {
        refresh();
        return HudMetrics.PAD_X * 2 + numberWidth + HudMetrics.UNIT_GAP + unitWidth;
    }

    @Override
    public int height() {
        return HudMetrics.PANEL_HEIGHT;
    }

    @Override
    public void draw(GuiGraphicsExtractor g, float opacity) {
        refresh();
        int w = width();
        int h = height();
        HudStyle.panel(g, 0, 0, w, h, opacity);
        int y = HudStyle.textY(h);
        VxDraw.text(g, number, HudMetrics.PAD_X, y, VxDraw.scaleAlpha(VxTheme.INK, opacity));
        VxDraw.text(g, unit, HudMetrics.PAD_X + numberWidth + HudMetrics.UNIT_GAP, y, VxDraw.scaleAlpha(VxTheme.MUTED, opacity));
    }

    /** Rebuilds the cached strings only when the frame rate changes. */
    private void refresh() {
        Minecraft mc = Minecraft.getInstance();
        int fps = mc.level == null ? HudMetrics.SAMPLE_FPS : mc.getFps();
        if (fps != shownFps) {
            shownFps = fps;
            number = Integer.toString(fps);
            numberWidth = VxDraw.width(number);
        }
        if (unit == null) {
            unit = Component.translatable("vortexclient.hud.fps.unit").getString();
            unitWidth = VxDraw.width(unit);
        }
    }
}
