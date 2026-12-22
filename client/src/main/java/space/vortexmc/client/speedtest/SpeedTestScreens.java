package space.vortexmc.client.speedtest;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.speedtest.SpeedTestSequence.Outcome;
import space.vortexmc.client.speedtest.SpeedTestSequence.Result;
import space.vortexmc.client.speedtest.SpeedTestSequence.StopReason;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxDraw;
import space.vortexmc.client.ui.VxTheme;

/**
 * The speed test's three screens: the intro, the running panel and the result.
 *
 * <p>The intro and the result panels are laid out from their content. Each one first builds the list of its text
 * lines with their positions, then the panel height follows from the last line, and the buttons sit inside the panel
 * below the text. Nothing is positioned from a fixed height, so long text, a small GUI or eight changes never push a
 * button outside its panel.
 */
final class SpeedTestScreens {
    static final int TEXT_LINE = 12;
    /** Distance from the y a title-font line is drawn at to the top of its glyphs. */
    static final int TITLE_ASCENT = 13;
    private static final int PANEL_FILL = 0xE6120D17;
    private static final int PANEL_MAX_W = 440;
    private static final int PANEL_SIDE_PAD = 20;
    private static final int TITLE_LINE = 14;
    private static final int BUTTON_H = 24;
    private static final int BUTTON_MAX_W = 150;
    private static final int BUTTON_GAP = 8;
    private static final int COLUMN_GAP = 12;
    /** Keep this much space between the panel and the GUI edges when the panel is tall. */
    private static final int SCREEN_MARGIN = 8;

    private SpeedTestScreens() {
    }

    static int accent() {
        return VxTheme.today().accent();
    }

    static String reasonText(StopReason reason) {
        return Text.tr("vortexclient.speedtest.stop." + reason.name().toLowerCase(Locale.ROOT));
    }

    /** One line of text inside a panel, placed at {@code y} from the panel's top. {@code x} is the centre or the left edge. */
    record Placed(String text, int color, int x, int y, boolean centered, boolean title) {
    }

    /** The positions of everything in one panel, from {@link #build}. */
    record Layout(int panelW, int panelH, List<Placed> lines, int buttonY) {
    }

    /**
     * Builds the text lines of a panel from the top down. The cursor is the top of each line's glyphs: the title font
     * is drawn about {@link #TITLE_ASCENT} px above its y, so title lines are offset down by that much.
     */
    private static final class Stack {
        final List<Placed> lines = new ArrayList<>();
        int y;

        void line(String text, int color, int x, boolean centered, boolean title, int lineHeight) {
            lines.add(new Placed(text, color, x, y + (title ? TITLE_ASCENT : 0), centered, title));
            y += lineHeight;
        }
    }

    /** The intro: what the test does, and the Start button when a world is open. */
    static final class Intro extends Screen {
        private static final int TITLE_TOP = 22;
        private static final int BODY_TOP = 52;
        private static final int PARAGRAPH_GAP = 10;
        private static final int BUTTON_TOP_GAP = 16;
        private static final int BOTTOM_PAD = 14;

        private final Screen parent;
        private Layout layout;

        Intro(Screen parent) {
            super(Component.translatable("vortexclient.speedtest.title"));
            this.parent = parent;
        }

        private boolean ready() {
            return FeatureGroup.OWN_WORLD_ONLY.isAvailable(FeatureGroup.inOwnWorld(minecraft));
        }

        /** The panel for the current window size and state. */
        private Layout build() {
            int panelW = Math.min(420, width - 32);
            int textW = panelW - PANEL_SIDE_PAD * 2;
            Stack stack = new Stack();
            stack.y = BODY_TOP;
            int cx = panelW / 2;
            for (String line : Wrap.lines(Text.tr("vortexclient.speedtest.intro.line1"), textW, VxDraw::width)) {
                stack.line(line, VxTheme.INK, cx, true, false, TEXT_LINE);
            }
            for (String line : Wrap.lines(Text.tr("vortexclient.speedtest.intro.line2"), textW, VxDraw::width)) {
                stack.line(line, VxTheme.INK, cx, true, false, TEXT_LINE);
            }
            stack.y += PARAGRAPH_GAP;
            for (String line : Wrap.lines(Text.tr("vortexclient.speedtest.intro.time"), textW, VxDraw::width)) {
                stack.line(line, VxTheme.MUTED, cx, true, false, TEXT_LINE);
            }
            if (!ready()) {
                stack.y += PARAGRAPH_GAP;
                String status = Text.tr(minecraft.level == null
                    ? "vortexclient.speedtest.intro.open_world_first"
                    : "vortexclient.speedtest.intro.own_worlds_only");
                for (String line : Wrap.lines(status, textW, VxDraw::width)) {
                    stack.line(line, VxTheme.WARN, cx, true, false, TEXT_LINE);
                }
            }
            int buttonY = stack.y + BUTTON_TOP_GAP;
            int panelH = buttonY + BUTTON_H + BOTTOM_PAD;
            // The title is placed last so its position is known; it sits at the top of the panel.
            stack.lines.add(0, new Placed(Text.tr("vortexclient.speedtest.title"), VxTheme.INK, cx, TITLE_TOP, true, true));
            return new Layout(panelW, panelH, stack.lines, buttonY);
        }

        @Override
        protected void init() {
            layout = build();
            int panelY = panelY(layout.panelH());
            int w = (layout.panelW() - PANEL_SIDE_PAD * 2 - BUTTON_GAP) / 2;
            int y = panelY + layout.buttonY();
            int accent = accent();
            if (ready()) {
                addRenderableWidget(new VxButton(width / 2 - w - BUTTON_GAP / 2, y, w, BUTTON_H,
                    Component.translatable("vortexclient.speedtest.start"), VxButton.Style.PRIMARY, accent,
                    b -> SpeedTestFeature.start()));
            } else if (minecraft.level == null) {
                addRenderableWidget(new VxButton(width / 2 - w - BUTTON_GAP / 2, y, w, BUTTON_H,
                    Component.translatable("vortexclient.speedtest.open_world"), VxButton.Style.PRIMARY, accent,
                    b -> SpeedTestFeature.openWorldSelect(parent)));
            }
            addRenderableWidget(new VxButton(width / 2 + BUTTON_GAP / 2, y, w, BUTTON_H,
                Component.translatable("vortexclient.button.back"), VxButton.Style.GLASS, accent,
                b -> minecraft.gui.setScreen(parent)));
        }

        private int panelY(int panelH) {
            return Math.max(SCREEN_MARGIN, height / 2 - panelH / 2);
        }

        @Override
        public void extractBackground(GuiGraphicsExtractor graphics) {
            if (minecraft.level == null) {
                VxDraw.wallpaper(graphics, width, height, 1F, 0F, 0F);
            }
            graphics.fill(0, 0, width, height, minecraft.level == null ? 0x66120D17 : 0xB0120D17);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor graphics) {
            Layout l = layout;
            int x = width / 2 - l.panelW() / 2;
            int y = panelY(l.panelH());
            VxDraw.panel(graphics, x, y, l.panelW(), l.panelH(), PANEL_FILL);
            VxDraw.outline(graphics, x, y, l.panelW(), l.panelH(), VxDraw.withAlpha(VxTheme.INK, 0.12F));
            drawLines(graphics, l.lines(), x, y);
            super.extractRenderState(graphics);
        }

        @Override
        public boolean isPauseScreen() {
            return false;
        }
    }

    /** The running panel. No pause, no background: the world renders normally behind a small panel. */
    static final class Run extends Screen {
        private final SpeedTestSession session;

        Run(SpeedTestSession session) {
            super(Component.translatable("vortexclient.speedtest.title"));
            this.session = session;
        }

        @Override
        public boolean isPauseScreen() {
            return false;
        }

        @Override
        public void extractBackground(GuiGraphicsExtractor graphics) {
        }

        @Override
        public void onClose() {
            session.cancel(StopReason.ESCAPE);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor graphics) {
            int panelW = Math.min(400, width - 32);
            int panelH = 74;
            int x = width / 2 - panelW / 2;
            int y = height - panelH - 36;
            int accent = accent();
            VxDraw.panel(graphics, x, y, panelW, panelH, PANEL_FILL);
            VxDraw.outline(graphics, x, y, panelW, panelH, VxDraw.withAlpha(accent, 0.45F));

            VxDraw.text(graphics, session.stepLabel(), x + 14, y + 12, VxTheme.INK);

            int barX = x + 14;
            int barY = y + 32;
            int barW = panelW - 28;
            int barH = 8;
            VxDraw.pill(graphics, barX, barY, barW, barH, VxDraw.withAlpha(VxTheme.INK, 0.12F));
            float progress = session.stepProgress(System.nanoTime());
            int fillW = Math.round(barW * progress);
            if (fillW > 0) {
                VxDraw.pill(graphics, barX, barY, Math.max(barH, fillW), barH, accent);
            }

            String live = Text.tr("vortexclient.speedtest.run.live_fps", Format.fps(session.liveFps()));
            VxDraw.text(graphics, live, x + 14, y + 50, VxTheme.INK);
            String esc = Text.tr("vortexclient.speedtest.run.esc");
            VxDraw.text(graphics, esc, x + panelW - 14 - VxDraw.width(esc), y + 50, VxTheme.MUTED);
            super.extractRenderState(graphics);
        }
    }

    /** Draws placed lines with their top-left at the panel's top-left corner (x, y). */
    static void drawLines(GuiGraphicsExtractor g, List<Placed> lines, int panelX, int panelY) {
        for (Placed p : lines) {
            int x = panelX + p.x();
            int y = panelY + p.y();
            if (p.title()) {
                if (p.centered()) {
                    VxDraw.centeredTitle(g, p.text(), x, y, p.color());
                } else {
                    VxDraw.title(g, p.text(), x, y, p.color());
                }
            } else if (p.centered()) {
                VxDraw.centered(g, p.text(), x, y, p.color());
            } else {
                VxDraw.text(g, p.text(), x, y, p.color());
            }
        }
    }

    /**
     * Vertical spacing of the result panel, in GUI pixels: normal, or tight when normal is too tall. The first value is
     * the space above the heading's glyphs; the title lines advance by their glyph height plus a small gap.
     */
    private record Spacing(int top, int heading, int big, int line, int block, int change, int buttonGap, int bottom) {
        /*
         * Title glyphs are about 19-20 px tall, and the heading's descenders reach about 23 px below its top. Measured at
         * GUI scale 3: a 30 px heading advance left 6.7 px between the heading's descenders and the big line, so NORMAL
         * uses 32 (about 8.7 px). A 30 px big advance left about 8.7 px above the gain line. TIGHT keeps at least 4 px.
         */
        static final Spacing NORMAL = new Spacing(14, 32, 30, 12, 6, 12, 10, 10);
        static final Spacing TIGHT = new Spacing(10, 28, 26, 11, 4, 10, 8, 8);
    }

    /**
     * The result: before and after, what changed, and Keep or Undo (or Done when nothing was kept). The changes are
     * listed in two columns once there are more than two of them. When the panel would not fit the GUI height, the
     * gaps are made smaller.
     */
    static final class ResultScreen extends Screen {
        private final SpeedTestSession session;
        private final Result result;
        private final StopReason stopReason;
        private final List<String> changeLines = new ArrayList<>();
        private String heading;
        private String bigLine = "";
        private String gainLine = "";
        private int gainColor = VxTheme.INK;
        private String lowLine = "";
        private String note = "";
        private Layout layout;

        ResultScreen(SpeedTestSession session) {
            super(Component.translatable("vortexclient.speedtest.title"));
            this.session = session;
            this.result = session.result();
            this.stopReason = session.stopReason();
            describe();
        }

        private void describe() {
            Outcome outcome = result.outcome();
            switch (outcome) {
                case IMPROVED -> {
                    heading = Text.tr("vortexclient.speedtest.result.heading");
                    double before = result.beforeAverage();
                    double after = result.afterAverage();
                    bigLine = Text.tr("vortexclient.speedtest.result.before_after", Format.fps(before), Format.fps(after));
                    gainLine = Text.tr("vortexclient.speedtest.result.gain", Format.percent(Format.gainPercent(before, after)));
                    gainColor = VxTheme.SUCCESS;
                    lowLine = Text.tr("vortexclient.speedtest.result.low", Format.fps(result.beforeLow()), Format.fps(result.afterLow()));
                    for (var change : Candidates.summarize(result.kept())) {
                        changeLines.add(Text.tr("vortexclient.speedtest.result.change",
                            GameSettings.name(change.knob()).getString(),
                            changeValue(change.knob(), change.from()),
                            changeValue(change.knob(), change.to())));
                    }
                    note = Text.tr("vortexclient.speedtest.result.note_improved");
                }
                case SMOOTH_ALREADY -> {
                    heading = Text.tr("vortexclient.speedtest.result.smooth");
                    bigLine = Text.tr("vortexclient.speedtest.result.average_fps", Format.fps(result.baseline().averageFps()));
                    lowLine = Text.tr("vortexclient.speedtest.result.low_smooth", Format.fps(result.baseline().onePercentLowFps()));
                }
                case NO_CHANGE -> {
                    heading = Text.tr("vortexclient.speedtest.result.no_change");
                    if (result.candidateCount() == 0) {
                        note = Text.tr("vortexclient.speedtest.result.note_no_candidates");
                    } else {
                        double before = result.beforeAverage() != null ? result.beforeAverage() : result.baseline().averageFps();
                        Double after = result.afterAverage();
                        if (after != null) {
                            bigLine = Text.tr("vortexclient.speedtest.result.before_after", Format.fps(before), Format.fps(after));
                            gainLine = Text.tr("vortexclient.speedtest.result.gain_needed", Format.percent(Format.gainPercent(before, after)));
                            gainColor = VxTheme.WARN;
                        } else {
                            bigLine = Text.tr("vortexclient.speedtest.result.average_fps", Format.fps(result.baseline().averageFps()));
                        }
                        note = Text.tr("vortexclient.speedtest.result.note_no_change");
                    }
                }
                case CANCELLED -> {
                    heading = Text.tr("vortexclient.speedtest.result.stopped");
                    note = Text.tr("vortexclient.speedtest.result.note_stopped", reasonText(stopReason));
                }
                default -> throw new IllegalStateException("unexpected outcome " + outcome);
            }
        }

        /**
         * Lays out the panel for the current GUI size. It tries normal spacing with the changes in two columns, then
         * one column, then the same with tight spacing, and keeps the first that fits the GUI. If none fits, it keeps
         * the shortest.
         */
        private Layout build() {
            int available = height - SCREEN_MARGIN;
            Layout shortest = null;
            for (Spacing spacing : new Spacing[] {Spacing.NORMAL, Spacing.TIGHT}) {
                for (boolean twoColumns : new boolean[] {true, false}) {
                    Layout candidate = build(spacing, twoColumns);
                    if (candidate.panelH() <= available) {
                        return candidate;
                    }
                    if (shortest == null || candidate.panelH() < shortest.panelH()) {
                        shortest = candidate;
                    }
                }
            }
            return shortest;
        }

        private Layout build(Spacing sp, boolean twoColumns) {
            int panelW = Math.min(PANEL_MAX_W, width - 32);
            int textW = panelW - PANEL_SIDE_PAD * 2;
            int cx = panelW / 2;

            Stack stack = new Stack();
            stack.y = sp.top();
            for (String line : Wrap.lines(heading, textW, VxDraw::titleWidth)) {
                stack.line(line, VxTheme.INK, cx, true, true, sp.heading());
            }
            if (!bigLine.isEmpty()) {
                stack.line(bigLine, VxTheme.INK, cx, true, true, sp.big());
            }
            if (!gainLine.isEmpty()) {
                stack.line(gainLine, gainColor, cx, true, false, sp.line());
            }
            if (!lowLine.isEmpty()) {
                stack.line(lowLine, VxTheme.MUTED, cx, true, false, sp.line());
            }
            if (!changeLines.isEmpty()) {
                stack.y += sp.block();
                addChanges(stack, panelW, sp, twoColumns);
            }
            if (!note.isEmpty()) {
                stack.y += sp.block();
                for (String line : Wrap.lines(note, textW, VxDraw::width)) {
                    stack.line(line, VxTheme.MUTED, cx, true, false, sp.line());
                }
            }
            int buttonY = stack.y + sp.buttonGap();
            int panelH = buttonY + BUTTON_H + sp.bottom();
            return new Layout(panelW, panelH, stack.lines, buttonY);
        }

        /** Adds the change lines in one column, or in two columns of the same entries split in half. */
        private void addChanges(Stack stack, int panelW, Spacing sp, boolean twoColumns) {
            int textW = panelW - PANEL_SIDE_PAD * 2;
            if (!twoColumns || changeLines.size() <= 2) {
                for (String change : changeLines) {
                    for (String line : Wrap.lines(change, textW, VxDraw::width)) {
                        stack.line(line, VxTheme.INK, panelW / 2, true, false, sp.change());
                    }
                }
                return;
            }
            int colW = (textW - COLUMN_GAP) / 2;
            int split = (changeLines.size() + 1) / 2;
            int top = stack.y;
            int bottom = top;
            for (int column = 0; column < 2; column++) {
                int from = column == 0 ? 0 : split;
                int to = column == 0 ? split : changeLines.size();
                int x = PANEL_SIDE_PAD + column * (colW + COLUMN_GAP);
                int y = top;
                for (int i = from; i < to; i++) {
                    for (String line : Wrap.lines(changeLines.get(i), colW, VxDraw::width)) {
                        stack.lines.add(new Placed(line, VxTheme.INK, x, y, false, false));
                        y += sp.change();
                    }
                }
                bottom = Math.max(bottom, y);
            }
            stack.y = bottom;
        }

        /** A value in a change line. Distances drop the unit here, since the name already says what they count. */
        private static String changeValue(Knob knob, int level) {
            return switch (knob) {
                case SIMULATION_DISTANCE, RENDER_DISTANCE -> String.valueOf(level);
                default -> GameSettings.describe(knob, level).getString();
            };
        }

        @Override
        protected void init() {
            layout = build();
            int panelY = panelY(layout.panelH());
            int accent = accent();
            int y = panelY + layout.buttonY();
            if (session.state() == SpeedTestSession.State.AWAITING_DECISION) {
                int w = Math.min(BUTTON_MAX_W, (layout.panelW() - PANEL_SIDE_PAD * 2 - BUTTON_GAP) / 2);
                addRenderableWidget(new VxButton(width / 2 - w - BUTTON_GAP / 2, y, w, BUTTON_H,
                    Component.translatable("vortexclient.speedtest.keep"), VxButton.Style.PRIMARY, accent,
                    b -> keep()));
                addRenderableWidget(new VxButton(width / 2 + BUTTON_GAP / 2, y, w, BUTTON_H,
                    Component.translatable("vortexclient.speedtest.undo"), VxButton.Style.GLASS, accent,
                    b -> undo()));
            } else {
                int w = Math.min(BUTTON_MAX_W, layout.panelW() - PANEL_SIDE_PAD * 2);
                addRenderableWidget(new VxButton(width / 2 - w / 2, y, w, BUTTON_H,
                    Component.translatable("vortexclient.button.done"), VxButton.Style.PRIMARY, accent,
                    b -> minecraft.gui.setScreen(null)));
            }
        }

        private int panelY(int panelH) {
            return Math.max(SCREEN_MARGIN, height / 2 - panelH / 2);
        }

        private void keep() {
            session.keep();
            minecraft.options.save();
            minecraft.gui.setScreen(null);
        }

        private void undo() {
            session.undo();
            minecraft.gui.setScreen(null);
        }

        @Override
        public void onClose() {
            undo();
        }

        @Override
        public boolean isPauseScreen() {
            return false;
        }

        @Override
        public void extractBackground(GuiGraphicsExtractor graphics) {
            graphics.fill(0, 0, width, height, 0xB0120D17);
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor graphics) {
            Layout l = layout;
            int x = width / 2 - l.panelW() / 2;
            int y = panelY(l.panelH());
            VxDraw.panel(graphics, x, y, l.panelW(), l.panelH(), PANEL_FILL);
            VxDraw.outline(graphics, x, y, l.panelW(), l.panelH(), VxDraw.withAlpha(VxTheme.INK, 0.12F));
            drawLines(graphics, l.lines(), x, y);
            super.extractRenderState(graphics);
        }
    }
}
