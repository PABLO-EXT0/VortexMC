package space.vortexmc.client.hud;

import java.util.function.BooleanSupplier;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractButton;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/** A pill toggle: accent fill when on, dim glass when off. */
final class HudChip extends AbstractButton {
    private final int accent;
    private final BooleanSupplier on;
    private final Runnable toggle;

    HudChip(int x, int y, int width, int height, Component message, int accent, BooleanSupplier on, Runnable toggle) {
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
        int fill = lit
            ? VxDraw.withAlpha(accent, this.active ? 0.95F : 0.85F)
            : VxDraw.withAlpha(VxTheme.DEEP, this.active ? 0.70F : 0.55F);
        int text = lit ? VxTheme.accentInk(accent) : VxTheme.MUTED;
        VxDraw.pill(g, getX(), getY(), getWidth(), getHeight(), VxDraw.scaleAlpha(fill, this.alpha));
        String label = getMessage().getString();
        int labelX = getX() + (getWidth() - VxDraw.width(label)) / 2;
        int labelY = getY() + (getHeight() - VxDraw.UI_LINE_HEIGHT) / 2 + 1;
        VxDraw.text(g, label, labelX, labelY, VxDraw.scaleAlpha(text, this.alpha));
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        defaultButtonNarrationText(output);
    }
}
