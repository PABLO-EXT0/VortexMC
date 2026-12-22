package space.vortexmc.client.speedtest;

import java.time.LocalDate;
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

/** The speed test's three screens: the intro, the running panel and the result. */
final class SpeedTestScreens {
    static final int TEXT_LINE = 12;
    private static final int PANEL_FILL = 0xE6120D17;
    private static final int INTRO_PANEL_H = 176;
    private static final int RESULT_PANEL_H = 214;

    private SpeedTestScreens() {
    }

    static int accent() {
        return VxTheme.forDay(LocalDate.now().toEpochDay()).accent();
    }

    /** Splits {@code text} into lines no wider than {@code maxWidth} pixels, breaking at spaces. */
    static List<String> wrap(String text, int maxWidth) {
        List<String> lines = new ArrayList<>();
        StringBuilder line = new StringBuilder();
        for (String word : text.split(" ")) {
            String candidate = line.isEmpty() ? word : line + " " + word;
            if (!line.isEmpty() && VxDraw.width(candidate) > maxWidth) {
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

    static String reasonText(StopReason reason) {
        return Text.tr("vortexclient.speedtest.stop." + reason.name().toLowerCase(Locale.ROOT));
    }

    /** The intro: what the test does, and the Start button when a world is open. */
    static final class Intro extends Screen {
        private final Screen parent;

        Intro(Screen parent) {
            super(Component.translatable("vortexclient.speedtest.title"));
            this.parent = parent;
        }

        private boolean ready() {
            return FeatureGroup.OWN_WORLD_ONLY.isAvailable(FeatureGroup.inOwnWorld(minecraft));
        }

        @Override
        protected void init() {
            int panelW = Math.min(420, width - 32);
            int w = (panelW - 40 - 8) / 2;
            int y = height / 2 - INTRO_PANEL_H / 2 + 12 + INTRO_PANEL_H - 40;
            int accent = accent();
            if (ready()) {
                addRenderableWidget(new VxButton(width / 2 - w - 4, y, w, 24,
                    Component.translatable("vortexclient.speedtest.start"), VxButton.Style.PRIMARY, accent,
                    b -> SpeedTestFeature.start()));
            } else if (minecraft.level == null) {
                addRenderableWidget(new VxButton(width / 2 - w - 4, y, w, 24,
                    Component.translatable("vortexclient.speedtest.open_world"), VxButton.Style.PRIMARY, accent,
                    b -> SpeedTestFeature.openWorldSelect(parent)));
            }
            addRenderableWidget(new VxButton(width / 2 + 4, y, w, 24,
                Component.translatable("vortexclient.button.back"), VxButton.Style.GLASS, accent,
                b -> minecraft.gui.setScreen(parent)));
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
            int cx = width / 2;
            int panelW = Math.min(420, width - 32);
            int panelH = INTRO_PANEL_H;
            int x = cx - panelW / 2;
            int y = height / 2 - panelH / 2 + 12;
            VxDraw.panel(graphics, x, y, panelW, panelH, PANEL_FILL);
            VxDraw.outline(graphics, x, y, panelW, panelH, VxDraw.withAlpha(VxTheme.INK, 0.12F));
            VxDraw.centeredTitle(graphics, Text.tr("vortexclient.speedtest.title"), cx, y + 18, VxTheme.INK);
            VxDraw.centered(graphics, Text.tr("vortexclient.speedtest.intro.line1"), cx, y + 52, VxTheme.INK);
            VxDraw.centered(graphics, Text.tr("vortexclient.speedtest.intro.line2"), cx, y + 68, VxTheme.INK);
            VxDraw.centered(graphics, Text.tr("vortexclient.speedtest.intro.time"), cx, y + 90, VxTheme.MUTED);
            if (!ready()) {
                String status = Text.tr(minecraft.level == null
                    ? "vortexclient.speedtest.intro.open_world_first"
                    : "vortexclient.speedtest.intro.own_worlds_only");
                VxDraw.centered(graphics, status, cx, y + 114, VxTheme.WARN);
            }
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

    /** The result: before and after, what changed, and Keep or Undo (or Done when nothing was kept). */
    static final class ResultScreen extends Screen {
        private final SpeedTestSession session;
        private final SpeedTestSequence.Result result;
        private final StopReason stopReason;
        private final List<String> lines = new ArrayList<>();
        private final List<String> changeLines = new ArrayList<>();
        private String heading;
        private String bigLine = "";
        private String gainLine = "";
        private int gainColor = VxTheme.INK;
        private String lowLine = "";
        private String note = "";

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
                            GameSettings.describe(change.knob(), change.from()).getString(),
                            GameSettings.describe(change.knob(), change.to()).getString()));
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

        @Override
        protected void init() {
            int accent = accent();
            int w = 150;
            int y = height / 2 + 66;
            if (session.state() == SpeedTestSession.State.AWAITING_DECISION) {
                addRenderableWidget(new VxButton(width / 2 - w - 4, y, w, 24,
                    Component.translatable("vortexclient.speedtest.keep"), VxButton.Style.PRIMARY, accent,
                    b -> keep()));
                addRenderableWidget(new VxButton(width / 2 + 4, y, w, 24,
                    Component.translatable("vortexclient.speedtest.undo"), VxButton.Style.GLASS, accent,
                    b -> undo()));
            } else {
                addRenderableWidget(new VxButton(width / 2 - w / 2, y, w, 24,
                    Component.translatable("vortexclient.button.done"), VxButton.Style.PRIMARY, accent,
                    b -> minecraft.gui.setScreen(null)));
            }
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
            int cx = width / 2;
            int panelW = Math.min(440, width - 32);
            int panelH = RESULT_PANEL_H;
            int x = cx - panelW / 2;
            int y = height / 2 - panelH / 2;
            VxDraw.panel(graphics, x, y, panelW, panelH, PANEL_FILL);
            VxDraw.outline(graphics, x, y, panelW, panelH, VxDraw.withAlpha(VxTheme.INK, 0.12F));
            VxDraw.centeredTitle(graphics, heading, cx, y + 16, VxTheme.INK);
            int line = y + 50;
            if (!bigLine.isEmpty()) {
                VxDraw.centeredTitle(graphics, bigLine, cx, line, VxTheme.INK);
                line += 22;
            }
            if (!gainLine.isEmpty()) {
                VxDraw.centered(graphics, gainLine, cx, line, gainColor);
                line += 16;
            }
            if (!lowLine.isEmpty()) {
                VxDraw.centered(graphics, lowLine, cx, line, VxTheme.MUTED);
                line += 16;
            }
            for (String change : changeLines) {
                VxDraw.centered(graphics, change, cx, line, VxTheme.INK);
                line += 12;
            }
            for (String noteLine : wrap(note, panelW - 40)) {
                VxDraw.centered(graphics, noteLine, cx, line + 4, VxTheme.MUTED);
                line += TEXT_LINE;
            }
            super.extractRenderState(graphics);
        }
    }
}
