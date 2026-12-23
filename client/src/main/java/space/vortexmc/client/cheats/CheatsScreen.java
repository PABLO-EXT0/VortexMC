package space.vortexmc.client.cheats;

import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.hud.HudChip;
import space.vortexmc.client.hud.HudMetrics;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * The cheats menu: twelve switches in three groups, the speed stepper and the buttons. It does not pause the game,
 * and it closes by Done, Escape, the cheats menu key, or when cheats stop being allowed.
 *
 * <p>The layout is built from the text in {@link #init}: the subtitle wraps to as many lines as it needs, and the
 * panel height follows from the lines, so it fits a 427 by 240 GUI.
 */
public final class CheatsScreen extends Screen {
    private static final int PANEL_MAX_W = 400;
    private static final int SCREEN_SIDE_MARGIN = 12;
    private static final int PAD = 14;
    /** Distance from the panel top to the title's text origin; the title glyphs rise above it. */
    private static final int TOP_PAD = 19;
    private static final int BOTTOM_PAD = 10;
    private static final int TITLE_BLOCK = 16;
    private static final int SUBTITLE_STEP = 11;
    private static final int SECTION_GAP = 8;
    private static final int HEADER_H = HudMetrics.LINE_HEIGHT;
    private static final int HEADER_GAP = 5;
    private static final int CHIP_H = 18;
    private static final int CHIP_GAP = 4;
    private static final int COLUMN_GAP = 8;
    private static final int ROW_H = 20;
    private static final int SMALL_BUTTON = 20;
    private static final int VALUE_W = 34;
    private static final int LABEL_W = 40;
    private static final int BUTTON_GAP = 6;
    private static final int MIN_BUTTON_W = 56;
    private static final int BUTTON_TEXT_PAD = 20;

    /** The three groups, left to right. Each lists its cheats top to bottom. */
    private static final List<Group> GROUPS = List.of(
        new Group("vortexclient.cheats.group.move", List.of(Cheat.FLY, Cheat.SPEED, Cheat.HIGH_JUMP, Cheat.STEP)),
        new Group("vortexclient.cheats.group.survive", List.of(Cheat.GOD, Cheat.NO_FALL, Cheat.NO_HUNGER, Cheat.REACH)),
        new Group("vortexclient.cheats.group.see", List.of(Cheat.XRAY, Cheat.FULL_BRIGHT, Cheat.MOB_FINDER, Cheat.FAST_MINE))
    );

    private record Group(String headerKey, List<Cheat> cheats) {
    }

    private final Screen parent;
    private final List<HudChip> chips = new ArrayList<>();
    private final List<Cheat> chipCheats = new ArrayList<>();
    private final List<Component> groupHeaders = new ArrayList<>();
    private final List<Integer> headerX = new ArrayList<>();
    private List<String> subtitle = List.of();
    private int panelX;
    private int panelY;
    private int panelW;
    private int panelH;
    private int chipsTop;
    private int columnW;
    private int descY;
    private int speedY;

    /** Opens over {@code parent}, which is where Done and Escape return to. Null returns to the game. */
    public CheatsScreen(Screen parent) {
        super(Component.translatable("vortexclient.cheats.title"));
        this.parent = parent;
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }

    @Override
    protected void init() {
        chips.clear();
        chipCheats.clear();
        groupHeaders.clear();
        headerX.clear();

        panelW = Math.min(PANEL_MAX_W, width - SCREEN_SIDE_MARGIN * 2);
        int textW = panelW - PAD * 2;
        subtitle = wrap(Component.translatable("vortexclient.cheats.subtitle").getString(), textW);

        int y = TOP_PAD + TITLE_BLOCK + subtitle.size() * SUBTITLE_STEP + SECTION_GAP;
        y += HEADER_H + HEADER_GAP;
        chipsTop = y;
        y += 4 * CHIP_H + 3 * CHIP_GAP;
        descY = y + SECTION_GAP;
        speedY = descY + HEADER_H + SECTION_GAP;
        int bottomY = speedY + ROW_H;
        panelH = bottomY + BOTTOM_PAD;
        panelX = width / 2 - panelW / 2;
        panelY = Math.max(4, height / 2 - panelH / 2);

        columnW = (textW - COLUMN_GAP * 2) / 3;
        int accent = VxTheme.today().accent();
        for (int col = 0; col < GROUPS.size(); col++) {
            Group group = GROUPS.get(col);
            int colX = panelX + PAD + col * (columnW + COLUMN_GAP);
            groupHeaders.add(Component.translatable(group.headerKey()));
            headerX.add(colX + columnW / 2);
            for (int row = 0; row < group.cheats().size(); row++) {
                Cheat cheat = group.cheats().get(row);
                HudChip chip = new HudChip(colX, panelY + chipsTop + row * (CHIP_H + CHIP_GAP), columnW, CHIP_H,
                    cheat.displayName(), accent,
                    () -> Cheats.isOn(cheat),
                    () -> Cheats.toggle(cheat));
                chips.add(chip);
                chipCheats.add(cheat);
                addRenderableWidget(chip);
            }
        }

        int rowY = panelY + speedY;
        int stepperX = panelX + PAD + LABEL_W;
        addRenderableWidget(new VxButton(stepperX, rowY, SMALL_BUTTON, ROW_H, Component.literal("-"),
            VxButton.Style.GLASS, accent, b -> Cheats.setSpeedLevel(Cheats.speedLevel() - 1)));
        addRenderableWidget(new VxButton(stepperX + SMALL_BUTTON + VALUE_W, rowY, SMALL_BUTTON, ROW_H, Component.literal("+"),
            VxButton.Style.GLASS, accent, b -> Cheats.setSpeedLevel(Cheats.speedLevel() + 1)));

        int doneW = Math.max(MIN_BUTTON_W, VxDraw.width(Component.translatable("vortexclient.button.done").getString()) + BUTTON_TEXT_PAD);
        int offW = Math.max(MIN_BUTTON_W, VxDraw.width(Component.translatable("vortexclient.cheats.turn_all_off").getString()) + BUTTON_TEXT_PAD);
        int doneX = panelX + panelW - PAD - doneW;
        int offX = doneX - BUTTON_GAP - offW;
        addRenderableWidget(new VxButton(offX, rowY, offW, ROW_H, Component.translatable("vortexclient.cheats.turn_all_off"),
            VxButton.Style.GLASS, accent, b -> turnAllOff()));
        addRenderableWidget(new VxButton(doneX, rowY, doneW, ROW_H, Component.translatable("vortexclient.button.done"),
            VxButton.Style.PRIMARY, accent, b -> onClose()));
    }

    @Override
    public void extractBackground(GuiGraphicsExtractor g) {
        g.fill(0, 0, width, height, VxDraw.withAlpha(VxTheme.DEEP, 0.45F));
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor g) {
        VxDraw.panel(g, panelX, panelY, panelW, panelH, VxDraw.withAlpha(VxTheme.DEEP, 0.94F));
        VxDraw.outline(g, panelX, panelY, panelW, panelH, VxDraw.withAlpha(VxTheme.INK, 0.12F));

        int cx = panelX + panelW / 2;
        VxDraw.centeredTitle(g, Component.translatable("vortexclient.cheats.title").getString(), cx, panelY + TOP_PAD, VxTheme.INK);
        for (int i = 0; i < subtitle.size(); i++) {
            VxDraw.centered(g, subtitle.get(i), cx, panelY + TOP_PAD + TITLE_BLOCK + i * SUBTITLE_STEP, VxTheme.MUTED);
        }
        int headersY = panelY + chipsTop - HEADER_GAP - HEADER_H;
        for (int col = 0; col < groupHeaders.size(); col++) {
            VxDraw.centered(g, groupHeaders.get(col).getString(), headerX.get(col), headersY, VxTheme.INK);
        }

        String description = hoveredDescription();
        if (description == null) {
            description = Component.translatable("vortexclient.cheats.hint").getString();
        }
        VxDraw.centered(g, description, cx, panelY + descY, VxTheme.MUTED);

        int textY = panelY + speedY + (ROW_H - VxDraw.UI_LINE_HEIGHT) / 2 + 1;
        int labelX = panelX + PAD;
        VxDraw.text(g, Component.translatable("vortexclient.cheats.speed").getString(), labelX, textY, VxTheme.INK);
        int valueCx = panelX + PAD + LABEL_W + SMALL_BUTTON + VALUE_W / 2;
        VxDraw.centered(g, Component.translatable("vortexclient.cheat.speed_value", Cheats.speedLevel()).getString(),
            valueCx, textY, VxTheme.INK);

        super.extractRenderState(g);
    }

    @Override
    public void tick() {
        if (!Cheats.allowed()) {
            minecraft.gui.setScreen(parent);
        }
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (CheatKeys.isMenuKey(event)) {
            onClose();
            return true;
        }
        return super.keyPressed(event);
    }

    /** Returns to the parent screen, or to the game when there is none. */
    @Override
    public void onClose() {
        minecraft.gui.setScreen(parent);
    }

    /**
     * Description of the toggle under the mouse, or else the one with keyboard focus, or null when neither. The hovered
     * toggle wins, because a clicked chip keeps the focus and would otherwise hide the one under the mouse.
     */
    private String hoveredDescription() {
        for (int i = 0; i < chips.size(); i++) {
            if (chips.get(i).isHovered()) {
                return chipCheats.get(i).description().getString();
            }
        }
        for (int i = 0; i < chips.size(); i++) {
            if (chips.get(i).isFocused()) {
                return chipCheats.get(i).description().getString();
            }
        }
        return null;
    }

    private void turnAllOff() {
        for (Cheat cheat : Cheats.active()) {
            Cheats.toggle(cheat);
        }
    }

    /** Splits {@code text} at spaces into lines no wider than {@code maxW} pixels. */
    private static List<String> wrap(String text, int maxW) {
        List<String> lines = new ArrayList<>();
        StringBuilder line = new StringBuilder();
        for (String word : text.split(" ")) {
            String candidate = line.isEmpty() ? word : line + " " + word;
            if (!line.isEmpty() && VxDraw.width(candidate) > maxW) {
                lines.add(line.toString());
                line = new StringBuilder(word);
            } else {
                line = new StringBuilder(candidate);
            }
        }
        if (!line.isEmpty()) {
            lines.add(line.toString());
        }
        return lines;
    }
}
