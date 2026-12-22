package space.vortexmc.client.hud;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.core.BlockPos;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/** "X 128  Y 64  Z -36  NE": block position and compass facing. Hidden when reduced debug info is on, as F3 hides it. */
final class CoordinatesHudElement implements HudElement {
    private static final int LABEL_GAP = HudMetrics.UNIT_GAP;
    private static final int GROUP_GAP = 8;

    private record Part(String text, boolean label, int x) {
    }

    private Part[] parts = new Part[0];
    private int width;
    private int shownX = Integer.MIN_VALUE;
    private int shownY = Integer.MIN_VALUE;
    private int shownZ = Integer.MIN_VALUE;
    private int shownFacing = -1;
    private String labelX;
    private String labelY;
    private String labelZ;

    @Override
    public String id() {
        return HudDefaults.COORDINATES;
    }

    @Override
    public Component displayName() {
        return Component.translatable("vortexclient.hud.coords.name");
    }

    @Override
    public FeatureGroup group() {
        return FeatureGroup.EVERYWHERE;
    }

    @Override
    public HudElementSettings defaultPlacement() {
        return HudDefaults.coordinates();
    }

    @Override
    public int width() {
        refresh();
        return width;
    }

    @Override
    public int height() {
        return HudMetrics.PANEL_HEIGHT;
    }

    @Override
    public boolean hiddenByGame() {
        Minecraft mc = Minecraft.getInstance();
        return mc.showOnlyReducedInfo();
    }

    @Override
    public void draw(GuiGraphicsExtractor g, float opacity) {
        refresh();
        int h = height();
        HudStyle.panel(g, 0, 0, width, h, opacity);
        int y = HudStyle.textY(h);
        for (Part part : parts) {
            int color = part.label() ? VxTheme.MUTED : VxTheme.INK;
            VxDraw.text(g, part.text(), HudMetrics.PAD_X + part.x(), y, VxDraw.scaleAlpha(color, opacity));
        }
    }

    /** Rebuilds the laid-out text only when a coordinate or the facing changes. */
    private void refresh() {
        if (labelX == null) {
            labelX = Component.translatable("vortexclient.hud.coords.x").getString();
            labelY = Component.translatable("vortexclient.hud.coords.y").getString();
            labelZ = Component.translatable("vortexclient.hud.coords.z").getString();
        }
        Minecraft mc = Minecraft.getInstance();
        int x;
        int y;
        int z;
        float yaw;
        if (mc.level != null && mc.player != null) {
            BlockPos pos = mc.player.blockPosition();
            x = pos.getX();
            y = pos.getY();
            z = pos.getZ();
            yaw = mc.player.getYRot();
        } else {
            x = HudMetrics.SAMPLE_X;
            y = HudMetrics.SAMPLE_Y;
            z = HudMetrics.SAMPLE_Z;
            yaw = HudMetrics.SAMPLE_YAW;
        }
        int facing = HudFacing.index(yaw);
        if (x == shownX && y == shownY && z == shownZ && facing == shownFacing) {
            return;
        }
        shownX = x;
        shownY = y;
        shownZ = z;
        shownFacing = facing;

        String[] texts = {labelX, Integer.toString(x), labelY, Integer.toString(y), labelZ, Integer.toString(z), HudFacing.name(yaw)};
        boolean[] isLabel = {true, false, true, false, true, false, false};
        Part[] built = new Part[texts.length];
        int cursor = 0;
        for (int i = 0; i < texts.length; i++) {
            built[i] = new Part(texts[i], isLabel[i], cursor);
            cursor += VxDraw.width(texts[i]);
            if (i + 1 < texts.length) {
                cursor += isLabel[i] ? LABEL_GAP : GROUP_GAP;
            }
        }
        parts = built;
        width = HudMetrics.PAD_X * 2 + cursor;
    }
}
