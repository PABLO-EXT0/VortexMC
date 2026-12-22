package space.vortexmc.client.hud;

import com.mojang.blaze3d.platform.InputConstants;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * Keycaps for the movement keys, the mouse buttons and the jump key. Labels follow the player's bindings. A pressed
 * key fills with the day's accent, easing in fast and out over about 120 ms of real time.
 */
final class KeystrokesHudElement implements HudElement {
    private static final int W = 0;
    private static final int A = 1;
    private static final int S = 2;
    private static final int D = 3;
    private static final int LMB = 4;
    private static final int RMB = 5;
    private static final int SPACE = 6;
    private static final int COUNT = 7;

    private static final int K = HudMetrics.KEYCAP;
    private static final int G = HudMetrics.KEY_GAP;
    private static final int P = HudMetrics.KEYS_PAD;
    private static final int WIDE = HudMetrics.WIDE_KEYCAP;
    /** Keycap boxes, {x, y, w, h}, inside the panel. */
    private static final int[][] BOXES = {
        {P + K + G, P, K, K},
        {P, P + K + G, K, K},
        {P + K + G, P + K + G, K, K},
        {P + (K + G) * 2, P + K + G, K, K},
        {P, P + (K + G) * 2, WIDE, K},
        {P + WIDE + G, P + (K + G) * 2, WIDE, K},
        {P, P + (K + G) * 3, K * 3 + G * 2, K},
    };

    private final float[] progress = new float[COUNT];
    private final InputConstants.Key[] boundKeys = new InputConstants.Key[COUNT];
    private final String[] labels = new String[COUNT];
    private final int[] labelWidths = new int[COUNT];
    private long lastNanos;
    private String lmbLabel;
    private String rmbLabel;

    @Override
    public String id() {
        return HudDefaults.KEYSTROKES;
    }

    @Override
    public Component displayName() {
        return Component.translatable("vortexclient.hud.keystrokes.name");
    }

    @Override
    public FeatureGroup group() {
        return FeatureGroup.EVERYWHERE;
    }

    @Override
    public HudElementSettings defaultPlacement() {
        return HudDefaults.keystrokes();
    }

    @Override
    public int width() {
        return HudMetrics.KEYS_WIDTH;
    }

    @Override
    public int height() {
        return HudMetrics.KEYS_HEIGHT;
    }

    @Override
    public void draw(GuiGraphicsExtractor g, float opacity) {
        Minecraft mc = Minecraft.getInstance();
        long now = System.nanoTime();
        float elapsedMillis = lastNanos == 0L ? 0F : (now - lastNanos) / 1_000_000F;
        lastNanos = now;

        HudStyle.panel(g, 0, 0, width(), height(), opacity);
        if (lmbLabel == null) {
            lmbLabel = Component.translatable("vortexclient.hud.keystrokes.lmb").getString();
            rmbLabel = Component.translatable("vortexclient.hud.keystrokes.rmb").getString();
            labels[LMB] = lmbLabel;
            labels[RMB] = rmbLabel;
            labelWidths[LMB] = VxDraw.width(lmbLabel);
            labelWidths[RMB] = VxDraw.width(rmbLabel);
        }

        KeyMapping[] mappings = {
            mc.options.keyUp, mc.options.keyLeft, mc.options.keyDown, mc.options.keyRight,
            mc.options.keyAttack, mc.options.keyUse, mc.options.keyJump,
        };
        int accent = HudStyle.accent();
        int accentInk = HudStyle.accentInk();
        for (int i = 0; i < COUNT; i++) {
            boolean down = mappings[i].isDown();
            progress[i] = HudEase.advance(progress[i], down, elapsedMillis);
            float p = HudEase.curve(progress[i]);
            int[] box = BOXES[i];
            int fill = VxDraw.mix(VxDraw.withAlpha(VxTheme.LIFT, 0.80F), accent, p);
            VxDraw.panel(g, box[0], box[1], box[2], box[3], VxDraw.scaleAlpha(fill, opacity));
            VxDraw.outline(g, box[0], box[1], box[2], box[3], VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.INK, 0.14F), opacity));
            String label = labelFor(i, mappings[i]);
            int textColor = VxDraw.mix(VxTheme.INK, accentInk, p);
            int tx = box[0] + (box[2] - labelWidths[i]) / 2;
            int ty = box[1] + HudStyle.textY(box[3]);
            VxDraw.text(g, label, tx, ty, VxDraw.scaleAlpha(textColor, opacity));
        }
    }

    /** The short label of a key, recomputed only when its binding changes. */
    private String labelFor(int index, KeyMapping mapping) {
        if (index == LMB || index == RMB) {
            return labels[index];
        }
        InputConstants.Key key = KeyMappingHelper.getBoundKeyOf(mapping);
        if (!key.equals(boundKeys[index])) {
            boundKeys[index] = key;
            int maxWidth = BOXES[index][2] - 4;
            String text = shorten(mapping.getTranslatedKeyMessage().getString(), maxWidth);
            labels[index] = text;
            labelWidths[index] = VxDraw.width(text);
        }
        return labels[index];
    }

    /** Keeps a label inside its keycap: the last word of a long name first, then characters. */
    static String shorten(String text, int maxWidth) {
        String out = text;
        if (VxDraw.width(out) > maxWidth && out.contains(" ")) {
            out = out.substring(out.lastIndexOf(' ') + 1);
        }
        while (VxDraw.width(out) > maxWidth && out.length() > 1) {
            out = out.substring(0, out.length() - 1);
        }
        return out;
    }
}
