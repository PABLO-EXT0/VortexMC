package space.vortexmc.client.ui;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;

/**
 * A rounded Vortex button. The hover state eases over about 120 ms of real time and lifts the button 2 px.
 * Clicks, keyboard activation, the vanilla click sound and narration all come from {@link AbstractButton}.
 */
public final class VxButton extends AbstractButton {
    /** Visual weight of the button. */
    public enum Style {
        /** Accent fill with ink text: the main action on a screen. */
        PRIMARY,
        /** Translucent deep fill with ink text: secondary actions. */
        GLASS,
        /** Text only: tertiary actions and links. */
        QUIET
    }

    /** Receives the button when it is pressed. */
    @FunctionalInterface
    public interface OnPress {
        void onPress(VxButton button);
    }

    private static final float HOVER_MILLIS = 120F;
    private static final int LIFT_PX = 2;
    private static final int PAD_X = 10;
    private static final int FOCUS_GAP = 2;
    private static final float QUIET_INK_ALPHA = 0.85F;

    private final Style style;
    private final OnPress action;
    private final int accent;
    private boolean leftAligned;
    private float hover;
    private long lastNanos;

    public VxButton(int x, int y, int width, int height, Component message, Style style, int accent, OnPress action) {
        super(x, y, width, height, message);
        this.style = style;
        this.accent = accent;
        this.action = action;
    }

    /** A primary button in the accent of today's wallpaper. */
    public static VxButton primary(int x, int y, int width, int height, Component message, OnPress action) {
        return new VxButton(x, y, width, height, message, Style.PRIMARY, VxTheme.today().accent(), action);
    }

    /** Aligns the label to the left edge instead of centring it. Returns this. */
    public VxButton leftAligned(boolean leftAligned) {
        this.leftAligned = leftAligned;
        return this;
    }

    public Style style() {
        return style;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        action.onPress(this);
    }

    @Override
    protected void extractContents(GuiGraphicsExtractor g) {
        float eased = VxDraw.smoothstep(updateHover());
        int lift = this.active ? Math.round(eased * LIFT_PX) : 0;
        int x = getX();
        int y = getY() - lift;
        int w = getWidth();
        int h = getHeight();

        int fill;
        int text;
        switch (style) {
            case PRIMARY -> {
                fill = this.active
                    ? VxDraw.mix(accent, 0xFFFFFFFF, 0.10F * eased)
                    : VxDraw.withAlpha(accent, 0.35F);
                text = VxTheme.accentInk(accent);
                VxDraw.panel(g, x, y, w, h, VxDraw.scaleAlpha(fill, this.alpha));
            }
            case GLASS -> {
                fill = VxDraw.mix(VxDraw.withAlpha(VxTheme.DEEP, 0.55F), VxDraw.withAlpha(VxTheme.LIFT, 0.85F), eased);
                text = this.active ? VxTheme.INK : VxTheme.MUTED;
                VxDraw.panel(g, x, y, w, h, VxDraw.scaleAlpha(fill, this.alpha));
                VxDraw.outline(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.INK, 0.10F + 0.10F * eased), this.alpha));
            }
            default -> {
                // Ink at 85% so the text reads on bright wallpapers; full ink on hover.
                text = VxDraw.mix(VxDraw.withAlpha(VxTheme.INK, QUIET_INK_ALPHA), VxTheme.INK, this.active ? eased : 0F);
            }
        }

        if (isFocused()) {
            // Two 1 px rings, 2 px outside the button, so the focus is obvious on any background.
            int inset = FOCUS_GAP;
            VxDraw.outline(g, x - inset, y - inset, w + inset * 2, h + inset * 2, VxDraw.scaleAlpha(VxTheme.INK, this.alpha));
            VxDraw.outline(g, x - inset - 1, y - inset - 1, w + (inset + 1) * 2, h + (inset + 1) * 2, VxDraw.scaleAlpha(accent, this.alpha));
        }

        String label = getMessage().getString();
        int labelWidth = VxDraw.width(label);
        int labelX = leftAligned ? x + PAD_X : x + (w - labelWidth) / 2;
        int labelY = y + (h - VxDraw.UI_LINE_HEIGHT) / 2 + 1;
        VxDraw.text(g, label, labelX, labelY, VxDraw.scaleAlpha(text, this.alpha));
    }

    /** Moves the hover progress toward the target by real time. Returns progress from 0 to 1. */
    private float updateHover() {
        long now = System.nanoTime();
        float elapsedMillis = lastNanos == 0L ? 0F : (now - lastNanos) / 1_000_000F;
        lastNanos = now;
        float target = this.active && isHovered() ? 1F : 0F;
        float step = elapsedMillis / HOVER_MILLIS;
        if (hover < target) {
            hover = Math.min(target, hover + step);
        } else {
            hover = Math.max(target, hover - step);
        }
        return hover;
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
