package space.vortexmc.client.speedtest;

import java.util.EnumMap;
import java.util.Locale;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.client.GraphicsPreset;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.chunk.SectionRenderDispatcher;
import net.minecraft.client.player.LocalPlayer;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import space.vortexmc.client.speedtest.SpeedTestSequence.Action;
import space.vortexmc.client.speedtest.SpeedTestSequence.Apply;
import space.vortexmc.client.speedtest.SpeedTestSequence.ApplyKept;
import space.vortexmc.client.speedtest.SpeedTestSequence.Finish;
import space.vortexmc.client.speedtest.SpeedTestSequence.Measure;
import space.vortexmc.client.speedtest.SpeedTestSequence.Outcome;
import space.vortexmc.client.speedtest.SpeedTestSequence.Result;
import space.vortexmc.client.speedtest.SpeedTestSequence.RestoreOriginals;
import space.vortexmc.client.speedtest.SpeedTestSequence.Revert;
import space.vortexmc.client.speedtest.SpeedTestSequence.StopReason;
import space.vortexmc.client.speedtest.SpeedTestSequence.Warmup;

/**
 * One speed test, from Start to Keep or Undo. Runs on the render thread: {@link #onFrame} is called once per frame
 * and drives the {@link SpeedTestSequence} with real time. Every path that ends the run restores the original
 * settings, except Keep, which only saves them.
 */
final class SpeedTestSession {
    enum State {
        /** Measuring. Tuned settings may be applied. */
        RUNNING,
        /** Finished with a kept improvement. Tuned settings are applied until Keep or Undo. */
        AWAITING_DECISION,
        /** Nothing applied any more. */
        FINISHED
    }

    static final Logger LOGGER = LoggerFactory.getLogger("VortexClient/SpeedTest");
    static final long WARMUP_NANOS = 5_000_000_000L;
    static final long SWEEP_NANOS = 4_000_000_000L;
    /** Every settle waits at least this long, even when the chunks look quiet at once. */
    static final long SETTLE_MIN_NANOS = 1_000_000_000L;
    /** A settle ends once the compile queue and the loaded chunk count have both stayed still this long. */
    static final long SETTLE_QUIET_NANOS = 1_000_000_000L;
    /** Longest a settle may take; after this the change is measured anyway and a warning is logged. */
    static final long SETTLE_MAX_NANOS = 15_000_000_000L;
    /** One full turn per sweep. */
    static final double TURN_DEGREES_PER_SECOND = 360.0 / (SWEEP_NANOS / 1e9);
    /** Frames kept per sweep: 32768 covers 8000 FPS over the 4 s sweep, so fast PCs never drop frames. */
    static final int FRAME_CAPACITY = 32_768;
    static final int UNLIMITED_FPS = 260;
    private static final long LIVE_FPS_NANOS = 500_000_000L;

    /** The original values, read before anything is changed. */
    record Originals(Map<Knob, Integer> knobs, boolean vsync, int framerate, GraphicsPreset preset, float yaw, float pitch) {
    }

    private enum Wait { NONE, WARMUP, SWEEP, SETTLE }

    private final Minecraft mc;
    private final FrameRecorder recorder = new FrameRecorder(FRAME_CAPACITY);
    private final Map<Change, Integer> levelBeforeApply = new HashMap<>();
    private final Originals originals;
    private final SpeedTestSequence sequence;
    private final int candidateCount;
    private State state = State.RUNNING;
    private Wait wait = Wait.NONE;
    private long startNanos;
    private long phaseStartNanos;
    private long quietSinceNanos;
    private int lastChunkCount;
    private int tryIndex;
    private String stepLabel = "";
    private Measure currentMeasure;
    private long liveWindowStart;
    private int liveFrames;
    private double liveFps;
    private Result result;
    private StopReason stopReason;
    private SpeedTestScreens.Run runScreen;
    private SpeedTestScreens.ResultScreen resultScreen;

    private SpeedTestSession(Minecraft mc, Originals originals, SpeedTestSequence sequence, int candidateCount) {
        this.mc = mc;
        this.originals = originals;
        this.sequence = sequence;
        this.candidateCount = candidateCount;
    }

    /** Reads the originals, switches VSync off and the frame cap to unlimited, and starts the run. */
    static SpeedTestSession begin(Minecraft mc, Options options, int targetFps) {
        LocalPlayer player = mc.player;
        Map<Knob, Integer> knobs = GameSettings.read(options);
        Originals originals = new Originals(
            new EnumMap<>(knobs),
            options.enableVsync().get(),
            options.framerateLimit().get(),
            GameSettings.preset(options),
            player.getYRot(),
            player.getXRot());
        var candidates = Candidates.plan(knobs);
        SpeedTestSession session = new SpeedTestSession(mc, originals, new SpeedTestSequence(candidates, targetFps), candidates.size());
        session.startNanos = System.nanoTime();
        session.liveWindowStart = session.startNanos;
        options.enableVsync().set(false);
        options.framerateLimit().set(UNLIMITED_FPS);
        session.runScreen = new SpeedTestScreens.Run(session);
        mc.gui.setScreen(session.runScreen);
        session.advance(session.sequence.start());
        return session;
    }

    State state() {
        return state;
    }

    Result result() {
        return result;
    }

    StopReason stopReason() {
        return stopReason;
    }

    String stepLabel() {
        return stepLabel;
    }

    /** Progress of the current wait, from 0 to 1. */
    float stepProgress(long nowNanos) {
        if (wait == Wait.NONE) {
            return 0F;
        }
        long span = switch (wait) {
            case WARMUP -> WARMUP_NANOS;
            case SWEEP -> SWEEP_NANOS;
            default -> SETTLE_MAX_NANOS;
        };
        return Math.min(1F, (nowNanos - phaseStartNanos) / (float) span);
    }

    /** FPS over the last half second of frames. */
    double liveFps() {
        return liveFps;
    }

    void attachResultScreen(SpeedTestScreens.ResultScreen screen) {
        this.resultScreen = screen;
    }

    SpeedTestScreens.ResultScreen resultScreen() {
        return resultScreen;
    }

    SpeedTestScreens.Run runScreen() {
        return runScreen;
    }

    /** Called once per frame on the render thread, before the level is extracted. */
    void onFrame(long nowNanos) {
        if (state != State.RUNNING) {
            return;
        }
        if (!stillRunnable()) {
            return;
        }
        mc.getFramerateLimitTracker().onInputReceived();
        turnCamera(nowNanos);
        recorder.frame(nowNanos);
        countLiveFrame(nowNanos);
        switch (wait) {
            case WARMUP -> {
                // The warm-up is at least WARMUP_NANOS and also waits for the chunks to settle, so the first
                // measurement is never taken while the level is still rebuilding.
                boolean quiet = chunksQuiet(nowNanos);
                long elapsed = nowNanos - phaseStartNanos;
                if (elapsed >= WARMUP_NANOS && (quiet || elapsed >= SETTLE_MAX_NANOS)) {
                    if (!quiet) {
                        LOGGER.warn("Chunks did not settle within {} s, measuring anyway",
                            SETTLE_MAX_NANOS / 1_000_000_000L);
                    }
                    wait = Wait.NONE;
                    advance(sequence.onReady());
                }
            }
            case SWEEP -> {
                if (nowNanos - phaseStartNanos >= SWEEP_NANOS) {
                    wait = Wait.NONE;
                    Measurement sweep = recorder.end(nowNanos);
                    LOGGER.info("Speed test sweep {} {}: {} chunks loaded, {} frames in {} s, average {} FPS, 1% low {} FPS",
                        currentMeasure.step(), describeChange(currentMeasure.change()), loadedChunks(),
                        sweep.frames(), String.format(Locale.ROOT, "%.2f", sweep.seconds()),
                        String.format(Locale.ROOT, "%.2f", sweep.averageFps()),
                        String.format(Locale.ROOT, "%.2f", sweep.onePercentLowFps()));
                    advance(sequence.onMeasured(sweep));
                }
            }
            case SETTLE -> {
                boolean quiet = chunksQuiet(nowNanos);
                long elapsed = nowNanos - phaseStartNanos;
                if (quiet && elapsed >= SETTLE_MIN_NANOS) {
                    LOGGER.info("Speed test settled after {} s, {} chunks loaded, compile queue empty",
                        String.format(Locale.ROOT, "%.2f", elapsed / 1e9), loadedChunks());
                    wait = Wait.NONE;
                    advance(sequence.onReady());
                } else if (elapsed >= SETTLE_MAX_NANOS) {
                    LOGGER.warn("Chunks did not settle within {} s, measuring anyway",
                        SETTLE_MAX_NANOS / 1_000_000_000L);
                    wait = Wait.NONE;
                    advance(sequence.onReady());
                }
            }
            default -> {
            }
        }
    }

    /** Stops the run for {@code reason} and restores the originals. No-op when nothing is running. */
    void cancel(StopReason reason) {
        if (state == State.RUNNING) {
            advance(sequence.onCancelled(reason));
        }
    }

    /** Undo after a kept result: puts the originals back. */
    void undo() {
        if (state == State.AWAITING_DECISION) {
            restoreKnobs();
            state = State.FINISHED;
        }
    }

    /** Keep: the tuned settings stay applied and are saved by the caller. */
    void keep() {
        if (state == State.AWAITING_DECISION) {
            state = State.FINISHED;
        }
    }

    /** Restores everything this run touched, whatever state it is in. Used when the game is closing. */
    void abort(StopReason reason) {
        cancel(reason);
        undo();
        restoreCamera();
        restoreRunSettings();
        state = State.FINISHED;
    }

    private boolean stillRunnable() {
        ClientLevel level = mc.level;
        LocalPlayer player = mc.player;
        if (level == null || player == null) {
            cancel(StopReason.LEFT_WORLD);
            return false;
        }
        if (player.isDeadOrDying()) {
            cancel(StopReason.DIED);
            return false;
        }
        if (!mc.getWindow().isFocused()) {
            cancel(StopReason.WINDOW_FOCUS);
            return false;
        }
        if (mc.getWindow().isIconified()) {
            cancel(StopReason.MINIMISED);
            return false;
        }
        if (mc.gui.screen() != runScreen) {
            cancel(StopReason.SCREEN_CHANGED);
            return false;
        }
        return true;
    }

    private void advance(Action next) {
        long now = System.nanoTime();
        if (next instanceof Warmup) {
            stepLabel = Text.tr("vortexclient.speedtest.step.warmup");
            beginWait(Wait.WARMUP, now);
        } else if (next instanceof Measure measure) {
            currentMeasure = measure;
            stepLabel = measureLabel(measure);
            recorder.begin(now);
            beginWait(Wait.SWEEP, now);
        } else if (next instanceof Apply apply) {
            Change change = apply.change();
            tryIndex++;
            levelBeforeApply.put(change, currentLevel(change.knob()));
            GameSettings.write(mc.options, change.knob(), change.to());
            stepLabel = Text.tr("vortexclient.speedtest.step.applying", GameSettings.name(change.knob()).getString());
            beginWait(Wait.SETTLE, now);
        } else if (next instanceof Revert revert) {
            Change change = revert.change();
            Integer previous = levelBeforeApply.remove(change);
            GameSettings.write(mc.options, change.knob(), previous == null ? change.from() : previous);
            stepLabel = Text.tr("vortexclient.speedtest.step.putting_back", GameSettings.name(change.knob()).getString());
            beginWait(Wait.SETTLE, now);
        } else if (next instanceof ApplyKept kept) {
            for (Change change : kept.changes()) {
                GameSettings.write(mc.options, change.knob(), change.to());
            }
            stepLabel = Text.tr("vortexclient.speedtest.step.applying_tuned");
            beginWait(Wait.SETTLE, now);
        } else if (next instanceof RestoreOriginals) {
            restoreKnobs();
            stepLabel = Text.tr("vortexclient.speedtest.step.restoring");
            beginWait(Wait.SETTLE, now);
        } else if (next instanceof Finish finish) {
            finish(finish);
        }
    }

    private String measureLabel(Measure measure) {
        return switch (measure.step()) {
            case BASELINE -> Text.tr("vortexclient.speedtest.step.baseline");
            case TRYING -> Text.tr("vortexclient.speedtest.step.trying",
                GameSettings.name(measure.change().knob()).getString(),
                GameSettings.describe(measure.change().knob(), measure.change().to()).getString(),
                tryIndex, candidateCount);
            case TUNED -> Text.tr("vortexclient.speedtest.step.tuned");
            case ORIGINAL -> Text.tr("vortexclient.speedtest.step.original");
            case TUNED_AGAIN -> Text.tr("vortexclient.speedtest.step.tuned_again");
        };
    }

    private void beginWait(Wait next, long now) {
        wait = next;
        phaseStartNanos = now;
        quietSinceNanos = now;
        lastChunkCount = loadedChunks();
    }

    private void finish(Finish finish) {
        wait = Wait.NONE;
        Result outcome = sequence.result();
        result = outcome;
        stopReason = finish.reason();
        LOGGER.info("Speed test finished: {} {}, kept [{}], candidates {}", finish.outcome(),
            finish.reason() == null ? "" : finish.reason(), describeChanges(outcome.kept()), outcome.candidateCount());
        restoreCamera();
        restoreRunSettings();
        if (finish.outcome() == Outcome.IMPROVED) {
            state = State.AWAITING_DECISION;
        } else {
            restoreKnobs();
            state = State.FINISHED;
        }
        SpeedTestFeature.onRunFinished(this);
    }

    private void restoreKnobs() {
        for (Map.Entry<Knob, Integer> entry : originals.knobs().entrySet()) {
            GameSettings.write(mc.options, entry.getKey(), entry.getValue());
        }
        if (GameSettings.preset(mc.options) != originals.preset()) {
            mc.options.graphicsPreset().set(originals.preset());
        }
        levelBeforeApply.clear();
    }

    private void restoreRunSettings() {
        mc.options.enableVsync().set(originals.vsync());
        mc.options.framerateLimit().set(originals.framerate());
    }

    private void turnCamera(long now) {
        LocalPlayer player = mc.player;
        if (player == null) {
            return;
        }
        float yaw = (float) (originals.yaw() + TURN_DEGREES_PER_SECOND * ((now - startNanos) / 1e9));
        player.setYRot(yaw);
        player.yRotO = yaw;
        player.setXRot(originals.pitch());
        player.xRotO = originals.pitch();
    }

    private void restoreCamera() {
        LocalPlayer player = mc.player;
        if (player == null) {
            return;
        }
        player.setYRot(originals.yaw());
        player.yRotO = originals.yaw();
        player.setXRot(originals.pitch());
        player.xRotO = originals.pitch();
    }

    private void countLiveFrame(long now) {
        liveFrames++;
        long span = now - liveWindowStart;
        if (span >= LIVE_FPS_NANOS) {
            liveFps = liveFrames * 1e9 / span;
            liveFrames = 0;
            liveWindowStart = now;
        }
    }

    /**
     * Tracks the chunk work: busy means chunks are still being compiled or the loaded chunk count moved since the last
     * frame. Returns true once that has stayed still for SETTLE_QUIET_NANOS.
     */
    private boolean chunksQuiet(long nowNanos) {
        int chunks = loadedChunks();
        if (chunksBusy() || chunks != lastChunkCount) {
            quietSinceNanos = nowNanos;
        }
        lastChunkCount = chunks;
        return nowNanos - quietSinceNanos >= SETTLE_QUIET_NANOS;
    }

    private boolean chunksBusy() {
        SectionRenderDispatcher dispatcher = mc.levelRenderer.sectionRenderDispatcher();
        return dispatcher != null && dispatcher.getCompileQueueSize() > 0;
    }

    /** Chunks the client has loaded right now, from the integrated server's view distance. */
    private int loadedChunks() {
        ClientLevel level = mc.level;
        return level == null ? 0 : level.getChunkSource().getLoadedChunksCount();
    }

    private static String describeChange(Change change) {
        return change == null ? "" : change.knob().name().toLowerCase(Locale.ROOT) + " " + change.from() + "->" + change.to();
    }

    private static String describeChanges(List<Change> changes) {
        StringBuilder text = new StringBuilder();
        for (Change change : changes) {
            text.append(text.isEmpty() ? "" : ", ").append(describeChange(change));
        }
        return text.toString();
    }

    private int currentLevel(Knob knob) {
        return GameSettings.read(mc.options).get(knob);
    }
}
