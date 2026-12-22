package space.vortexmc.client.hud;

import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import com.mojang.blaze3d.platform.InputConstants;
import net.minecraft.client.gui.components.toasts.SystemToast;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import space.vortexmc.client.VortexClient;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.hud.HudPlacement.Box;
import space.vortexmc.client.speedtest.SpeedTestFeature;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * Drag editor for the HUD. Does not pause the game: over a world it shows the world under a light dim, without
 * a world it shows the wallpaper. Drag to move (snapping unless Shift is held), scroll over a part to resize it,
 * arrow keys nudge the selected part by 1 px. The layout is saved whenever the editor is left, by Done, Escape or
 * the Speed test button, from {@link #removed()}.
 */
public final class HudEditorScreen extends Screen {
    private static final Logger LOGGER = LoggerFactory.getLogger("VortexClient/HudEditor");
    private static final SystemToast.SystemToastId SAVE_FAILED = new SystemToast.SystemToastId();

    private static final float DISABLED_OPACITY = 0.35F;
    private static final int ROW_HEIGHT = 20;
    private static final int ROW_GAP = 4;
    private static final int SECTION_GAP = 10;
    private static final int TOOLBAR_MARGIN = 10;
    private static final int TOOLBAR_PAD = 6;
    private static final int MIN_BUTTON_WIDTH = 56;
    private static final int TAG_HEIGHT = 11;

    private final Screen parent;
    private final List<HudElement> elements = HudElements.all();
    private HudElement selected;
    private HudElement dragging;
    private double grabX;
    private double grabY;
    private List<HudSnap.Guide> guides = List.of();
    private int toolbarX;
    private int toolbarY;
    private int toolbarW;
    private int toolbarH;
    private String hint = "";

    public HudEditorScreen(Screen parent) {
        super(Component.translatable("vortexclient.hud.editor.title"));
        this.parent = parent;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    protected void init() {
        int accent = HudStyle.accent();
        hint = Component.translatable("vortexclient.hud.editor.hint").getString();

        int n = elements.size();
        String[] chipLabels = new String[n];
        int[] chipWidths = new int[n];
        int row1 = 0;
        for (int i = 0; i < n; i++) {
            chipLabels[i] = elements.get(i).displayName().getString();
            chipWidths[i] = VxDraw.width(chipLabels[i]) + 18;
            row1 += chipWidths[i];
        }
        row1 += ROW_GAP * (n - 1);

        String resetLabel = Component.translatable("vortexclient.button.reset").getString();
        String speedLabel = Component.translatable("vortexclient.hud.editor.speedtest").getString();
        String doneLabel = Component.translatable("vortexclient.button.done").getString();
        int resetW = Math.max(MIN_BUTTON_WIDTH, VxDraw.width(resetLabel) + 20);
        int speedW = Math.max(MIN_BUTTON_WIDTH, VxDraw.width(speedLabel) + 20);
        int doneW = Math.max(MIN_BUTTON_WIDTH, VxDraw.width(doneLabel) + 20);
        int row2 = resetW + speedW + doneW + ROW_GAP * 2;

        int singleRow = row1 + SECTION_GAP + row2;
        boolean oneRow = singleRow <= width - TOOLBAR_MARGIN * 2 - TOOLBAR_PAD * 2;
        int contentW = oneRow ? singleRow : Math.max(row1, row2);
        int rows = oneRow ? 1 : 2;
        toolbarW = contentW + TOOLBAR_PAD * 2;
        toolbarH = rows * ROW_HEIGHT + (rows - 1) * ROW_GAP + TOOLBAR_PAD * 2;
        toolbarX = (width - toolbarW) / 2;
        toolbarY = height - TOOLBAR_MARGIN - toolbarH;

        int left = toolbarX + TOOLBAR_PAD;
        int chipY = toolbarY + TOOLBAR_PAD;
        int chipX = oneRow ? left : left + (contentW - row1) / 2;
        for (int i = 0; i < n; i++) {
            HudElement element = elements.get(i);
            addRenderableWidget(new HudChip(chipX, chipY, chipWidths[i], ROW_HEIGHT, Component.literal(chipLabels[i]), accent,
                () -> HudElements.settings(element).enabled,
                () -> {
                    HudElementSettings s = HudElements.settings(element);
                    s.enabled = !s.enabled;
                }));
            chipX += chipWidths[i] + ROW_GAP;
        }

        int actionY = oneRow ? chipY : chipY + ROW_HEIGHT + ROW_GAP;
        int actionX = oneRow ? chipX - ROW_GAP + SECTION_GAP : left + (contentW - row2) / 2;
        addRenderableWidget(new VxButton(actionX, actionY, resetW, ROW_HEIGHT, Component.translatable("vortexclient.button.reset"),
            VxButton.Style.GLASS, accent, button -> resetAll()));
        actionX += resetW + ROW_GAP;
        addRenderableWidget(new VxButton(actionX, actionY, speedW, ROW_HEIGHT, Component.translatable("vortexclient.hud.editor.speedtest"),
            VxButton.Style.GLASS, accent, button -> SpeedTestFeature.open(this)));
        actionX += speedW + ROW_GAP;
        addRenderableWidget(new VxButton(actionX, actionY, doneW, ROW_HEIGHT, Component.translatable("vortexclient.button.done"),
            VxButton.Style.PRIMARY, accent, button -> onClose()));
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g) {
        if (minecraft.level != null) {
            g.fill(0, 0, width, height, VxDraw.withAlpha(VxTheme.DEEP, 0.40F));
        } else {
            VxDraw.wallpaper(g, width, height, 1F, 0F, 0F);
        }
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g) {
        int accent = HudStyle.accent();
        for (HudElement element : elements) {
            HudElementSettings s = HudElements.settings(element);
            float opacity = s.enabled && !element.hiddenByGame() ? 1F : DISABLED_OPACITY;
            HudRenderer.drawAt(element, s, g, opacity);
        }

        HudElement hovered = elementAt(g.mouseX(), g.mouseY());
        for (HudElement element : elements) {
            boolean isSelected = element == selected;
            boolean isHovered = element == hovered;
            if (!isSelected && !isHovered) {
                continue;
            }
            Box b = HudRenderer.boxOf(element, HudElements.settings(element), width, height);
            if (isSelected) {
                VxDraw.outline(g, b.x() - 2, b.y() - 2, b.width() + 4, b.height() + 4, VxDraw.withAlpha(accent, 0.9F));
                VxDraw.outline(g, b.x() - 1, b.y() - 1, b.width() + 2, b.height() + 2, accent);
            } else {
                VxDraw.outline(g, b.x() - 1, b.y() - 1, b.width() + 2, b.height() + 2, VxDraw.withAlpha(VxTheme.INK, 0.45F));
            }
            drawName(g, element.displayName().getString(), b, isSelected ? accent : VxTheme.INK);
        }

        int guideColor = VxDraw.withAlpha(accent, 0.9F);
        for (HudSnap.Guide guide : guides) {
            if (guide.vertical()) {
                g.verticalLine(guide.position(), guide.from(), guide.to(), guideColor);
            } else {
                g.horizontalLine(guide.from(), guide.to(), guide.position(), guideColor);
            }
        }

        VxDraw.panel(g, toolbarX, toolbarY, toolbarW, toolbarH, VxDraw.withAlpha(VxTheme.DEEP, 0.94F));
        VxDraw.outline(g, toolbarX, toolbarY, toolbarW, toolbarH, VxDraw.withAlpha(VxTheme.INK, 0.12F));
        VxDraw.centered(g, hint, width / 2, toolbarY - 13, VxDraw.withAlpha(VxTheme.MUTED, 0.9F));
        super.extractRenderState(g);
    }

    private void drawName(GuiGraphicsExtractor g, String name, Box b, int color) {
        int w = VxDraw.width(name) + 8;
        int x = b.x();
        int y = b.y() - TAG_HEIGHT - 3;
        if (y < 2) {
            y = b.bottom() + 3;
        }
        HudStyle.panel(g, x, y, w, TAG_HEIGHT, 1F);
        VxDraw.text(g, name, x + 4, y + 1, color);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        if (super.mouseClicked(event, doubleClick)) {
            return true;
        }
        if (!event.isLeftMouse()) {
            return false;
        }
        HudElement element = elementAt(event.x(), event.y());
        selected = element;
        if (element == null) {
            return false;
        }
        Box b = HudRenderer.boxOf(element, HudElements.settings(element), width, height);
        dragging = element;
        grabX = event.x() - b.x();
        grabY = event.y() - b.y();
        return true;
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        if (dragging == null || !event.isLeftMouse()) {
            return super.mouseDragged(event, dx, dy);
        }
        HudElementSettings s = HudElements.settings(dragging);
        int sw = HudPlacement.scaled(dragging.width(), s.scale);
        int sh = HudPlacement.scaled(dragging.height(), s.scale);
        List<Box> others = new ArrayList<>();
        for (HudElement element : elements) {
            if (element != dragging) {
                others.add(HudRenderer.boxOf(element, HudElements.settings(element), width, height));
            }
        }
        int nx = (int) Math.round(event.x() - grabX);
        int ny = (int) Math.round(event.y() - grabY);
        HudSnap.Result result = HudSnap.snap(new Box(nx, ny, sw, sh), others, width, height, !event.hasShiftDown());
        guides = result.guides();
        HudPlacement.place(s, new Box(result.x(), result.y(), sw, sh), width, height);
        return true;
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        if (dragging != null) {
            dragging = null;
            guides = List.of();
            return true;
        }
        return super.mouseReleased(event);
    }

    @Override
    public boolean mouseScrolled(double x, double y, double scrollX, double scrollY) {
        HudElement element = elementAt(x, y);
        if (element == null) {
            return super.mouseScrolled(x, y, scrollX, scrollY);
        }
        int direction = scrollY > 0 ? 1 : scrollY < 0 ? -1 : 0;
        if (direction != 0) {
            HudElementSettings s = HudElements.settings(element);
            s.scale = HudPlacement.stepScale(s.scale, direction);
        }
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (HudFeature.editorKey().matches(event)) {
            onClose();
            return true;
        }
        if (selected != null) {
            int dx = 0;
            int dy = 0;
            switch (event.key()) {
                case InputConstants.KEY_LEFT -> dx = -1;
                case InputConstants.KEY_RIGHT -> dx = 1;
                case InputConstants.KEY_UP -> dy = -1;
                case InputConstants.KEY_DOWN -> dy = 1;
                default -> {
                }
            }
            if (dx != 0 || dy != 0) {
                Box b = HudRenderer.boxOf(selected, HudElements.settings(selected), width, height);
                HudPlacement.place(HudElements.settings(selected), new Box(b.x() + dx, b.y() + dy, b.width(), b.height()), width, height);
                return true;
            }
        }
        return super.keyPressed(event);
    }

    /** Returns to the parent screen. The layout is saved in {@link #removed()}, once, however the editor is left. */
    @Override
    public void onClose() {
        minecraft.gui.setScreen(parent);
    }

    /** Called whenever the editor leaves the screen: saves the layout once. A failed save is logged and shown as a toast. */
    @Override
    public void removed() {
        try {
            VortexClient.config().save();
        } catch (IOException | RuntimeException e) {
            LOGGER.warn("Could not save the HUD layout", e);
            SystemToast.addOrUpdate(minecraft.gui.toastManager(), SAVE_FAILED,
                Component.translatable("vortexclient.hud.editor.save_failed"), null);
        }
        super.removed();
    }

    private void resetAll() {
        for (HudElement element : elements) {
            HudElementSettings target = HudElements.settings(element);
            HudElementSettings d = element.defaultPlacement();
            target.enabled = d.enabled;
            target.anchorX = d.anchorX;
            target.anchorY = d.anchorY;
            target.offsetX = d.offsetX;
            target.offsetY = d.offsetY;
            target.scale = d.scale;
        }
        guides = List.of();
    }

    /** The topmost element under a GUI point, or null. */
    private HudElement elementAt(double x, double y) {
        for (int i = elements.size() - 1; i >= 0; i--) {
            HudElement element = elements.get(i);
            Box b = HudRenderer.boxOf(element, HudElements.settings(element), width, height);
            if (b.contains(x, y)) {
                return element;
            }
        }
        return null;
    }
}
