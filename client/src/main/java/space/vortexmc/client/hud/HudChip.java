package space.vortexmc.client.hud;

import java.util.function.BooleanSupplier;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * An on/off toggle in the editor. On: an accent outline over a light accent fill, with ink text. Off: the glass
 * fill of a secondary button, with muted text. The solid accent is kept for the one primary button, Done.
 */
public final class HudChip extends AbstractButton {
    /** Share of the accent in the fill of an on chip. */
    public static final float LIT_FILL_ALPHA = 0.22F;

    private final int accent;
    private final BooleanSupplier on;
    private final Runnable toggle;

    /** A chip that is lit while {@code on} is true, and runs {@code toggle} when pressed. */
    public HudChip(int x, int y, int width, int height, Component message, int accent, BooleanSupplier on, Runnable toggle) {
        super(x, y, width, height, message);
        this.accent = accent;
        this.on = on;
        this.toggle = toggle;
    }

    @Override
    public void onPress(InputWithModifiers input) {
        toggle.run();
    }

    @Override
    protected void extractContents(GuiGraphicsExtractor g) {
        boolean lit = on.getAsBoolean();
        int x = getX();
        int y = getY();
        int w = getWidth();
        int h = getHeight();
        int text;
        if (lit) {
            VxDraw.panel(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(accent, LIT_FILL_ALPHA), this.alpha));
            VxDraw.outline(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(accent, 0.9F), this.alpha));
            text = VxTheme.INK;
        } else {
            VxDraw.panel(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.DEEP, this.active ? 0.70F : 0.55F), this.alpha));
            VxDraw.outline(g, x, y, w, h, VxDraw.scaleAlpha(VxDraw.withAlpha(VxTheme.INK, 0.10F), this.alpha));
            text = VxTheme.MUTED;
        }
        String label = getMessage().getString();
        int labelX = x + (w - VxDraw.width(label)) / 2;
        int labelY = y + (h - VxDraw.UI_LINE_HEIGHT) / 2 + 1;
        VxDraw.text(g, label, labelX, labelY, VxDraw.scaleAlpha(text, this.alpha));
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
