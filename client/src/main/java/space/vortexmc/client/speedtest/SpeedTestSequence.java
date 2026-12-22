package space.vortexmc.client.speedtest;

import java.util.ArrayList;
import java.util.List;

/**
 * The speed test's decision logic as a pure state machine. The game side performs each {@link Action} (changing
 * options, measuring frames, waiting for chunks) and reports back with {@link #onReady()}, {@link #onMeasured}
 * or {@link #onCancelled}. Nothing here touches the game, so every path can be unit tested with fake measurements.
 *
 * <p>Order: warm-up (discarded), baseline sweep, then each candidate: apply, settle, sweep, and keep it only if
 * the average FPS is at least {@link #MIN_GAIN} times the best so far, otherwise revert it. Stops early once the
 * best 1% low reaches the target. Then, if anything was kept: tuned (T1), original (O), tuned again (T2), each a
 * full sweep. The tuned result is an improvement only when T1 and T2 are each at least {@link #MIN_GAIN} times O,
 * so one lucky sweep cannot carry it. The "after" figures shown are the lower of T1 and T2, for the average and for
 * the 1% low each. Any cancel at any point ends in {@link Outcome#CANCELLED}.
 */
public final class SpeedTestSequence {
    /** Required relative gain: 3 percent. */
    public static final double MIN_GAIN = 1.03;

    /** How a run ended. Only {@link #IMPROVED} leaves the tuned settings applied (awaiting Keep or Undo). */
    public enum Outcome { SMOOTH_ALREADY, IMPROVED, NO_CHANGE, CANCELLED }

    /** Why a run was stopped before it finished. */
    public enum StopReason {
        ESCAPE, LEFT_WORLD, DISCONNECTED, DIED, ERROR, WINDOW_FOCUS, MINIMISED, SCREEN_CHANGED,
        SAVING_OPTIONS, GAME_CLOSING
    }

    /** What a measurement is for, for the progress display. */
    public enum Step { BASELINE, TRYING, TUNED, ORIGINAL, TUNED_AGAIN }

    /** Work the game side must do next. */
    public sealed interface Action permits Warmup, Measure, Apply, Revert, ApplyKept, RestoreOriginals, Finish {
    }

    /** Wait for the warm-up period, then call {@link #onReady()}. Discarded. */
    public record Warmup() implements Action {
    }

    /** Run one measured sweep, then call {@link #onMeasured}. {@code change} is set for {@link Step#TRYING}. */
    public record Measure(Step step, Change change) implements Action {
    }

    /** Apply one candidate, wait for chunks to settle, then call {@link #onReady()}. */
    public record Apply(Change change) implements Action {
    }

    /** Put one candidate back to its value from before it was applied, wait to settle, then {@link #onReady()}. */
    public record Revert(Change change) implements Action {
    }

    /** Apply every kept change, wait to settle, then {@link #onReady()}. */
    public record ApplyKept(List<Change> changes) implements Action {
    }

    /** Put every tuned knob back to its original value, wait to settle, then {@link #onReady()}. */
    public record RestoreOriginals() implements Action {
    }

    /** The run is over. The game side restores originals unless the outcome is {@link Outcome#IMPROVED}. */
    public record Finish(Outcome outcome, StopReason reason) implements Action {
    }

    /** Final numbers. A null measurement means that step never ran. */
    public record Result(
        Outcome outcome,
        StopReason stopReason,
        Measurement baseline,
        Measurement original,
        Measurement tunedFirst,
        Measurement tunedSecond,
        List<Change> kept,
        boolean reachedTarget,
        double targetFps,
        int candidateCount
    ) {
        /** Average FPS with the original settings, measured again after tuning (O). Null if not run. */
        public Double beforeAverage() {
            return original == null ? null : original.averageFps();
        }

        /** The lower of the two tuned averages (min of T1 and T2), or null if the tuned settings were not measured twice. */
        public Double afterAverage() {
            return tunedFirst == null || tunedSecond == null ? null : Math.min(tunedFirst.averageFps(), tunedSecond.averageFps());
        }

        /** 1% low of the original settings (O), or null. */
        public Double beforeLow() {
            return original == null ? null : original.onePercentLowFps();
        }

        /** The lower of the two tuned 1% lows (min of T1 and T2), or null. */
        public Double afterLow() {
            return tunedFirst == null || tunedSecond == null ? null : Math.min(tunedFirst.onePercentLowFps(), tunedSecond.onePercentLowFps());
        }
    }

    private enum Phase {
        NEW, WARMUP, MEASURE_BASELINE, APPLY_CANDIDATE, MEASURE_CANDIDATE, REVERT_CANDIDATE, APPLY_KEPT,
        MEASURE_TUNED, RESTORE_ORIGINAL, MEASURE_ORIGINAL, APPLY_KEPT_AGAIN, MEASURE_TUNED_AGAIN, DONE
    }

    private final List<Change> candidates;
    private final double targetFps;
    private final List<Change> kept = new ArrayList<>();
    private Phase phase = Phase.NEW;
    private Action current;
    private int index = -1;
    private Measurement baseline;
    private Measurement best;
    private Measurement original;
    private Measurement tunedFirst;
    private Measurement tunedSecond;
    private boolean reachedTarget;
    private Result result;

    /**
     * @param candidates changes to try, in order (see {@link Candidates#plan})
     * @param targetFps  the 1% low to stop at, normally the monitor's refresh rate
     */
    public SpeedTestSequence(List<Change> candidates, double targetFps) {
        this.candidates = List.copyOf(candidates);
        this.targetFps = targetFps;
    }

    /** Starts the run. Call once. */
    public Action start() {
        if (phase != Phase.NEW) {
            throw new IllegalStateException("already started");
        }
        phase = Phase.WARMUP;
        return set(new Warmup());
    }

    /** The action the game side should be performing now. */
    public Action current() {
        return current;
    }

    public boolean isDone() {
        return phase == Phase.DONE;
    }

    /** The final result. Only valid once {@link #isDone()}. */
    public Result result() {
        if (result == null) {
            throw new IllegalStateException("the run is not finished");
        }
        return result;
    }

    /** The warm-up is over, or a change has settled. */
    public Action onReady() {
        switch (phase) {
            case WARMUP -> {
                phase = Phase.MEASURE_BASELINE;
                return set(new Measure(Step.BASELINE, null));
            }
            case APPLY_CANDIDATE -> {
                phase = Phase.MEASURE_CANDIDATE;
                return set(new Measure(Step.TRYING, candidates.get(index)));
            }
            case REVERT_CANDIDATE -> {
                return nextCandidate();
            }
            case APPLY_KEPT -> {
                phase = Phase.MEASURE_TUNED;
                return set(new Measure(Step.TUNED, null));
            }
            case RESTORE_ORIGINAL -> {
                phase = Phase.MEASURE_ORIGINAL;
                return set(new Measure(Step.ORIGINAL, null));
            }
            case APPLY_KEPT_AGAIN -> {
                phase = Phase.MEASURE_TUNED_AGAIN;
                return set(new Measure(Step.TUNED_AGAIN, null));
            }
            default -> {
                return current;
            }
        }
    }

    /** A sweep finished with this measurement. */
    public Action onMeasured(Measurement measurement) {
        switch (phase) {
            case MEASURE_BASELINE -> {
                baseline = measurement;
                best = measurement;
                if (reaches(measurement)) {
                    reachedTarget = true;
                    return finish(Outcome.SMOOTH_ALREADY, null);
                }
                return nextCandidate();
            }
            case MEASURE_CANDIDATE -> {
                Change change = candidates.get(index);
                if (measurement.averageFps() >= best.averageFps() * MIN_GAIN) {
                    kept.add(change);
                    best = measurement;
                    if (reaches(measurement)) {
                        reachedTarget = true;
                        return beginVerify();
                    }
                    return nextCandidate();
                }
                phase = Phase.REVERT_CANDIDATE;
                return set(new Revert(change));
            }
            case MEASURE_TUNED -> {
                tunedFirst = measurement;
                phase = Phase.RESTORE_ORIGINAL;
                return set(new RestoreOriginals());
            }
            case MEASURE_ORIGINAL -> {
                original = measurement;
                phase = Phase.APPLY_KEPT_AGAIN;
                return set(new ApplyKept(List.copyOf(kept)));
            }
            case MEASURE_TUNED_AGAIN -> {
                tunedSecond = measurement;
                double needed = original.averageFps() * MIN_GAIN;
                boolean improved = tunedFirst.averageFps() >= needed && tunedSecond.averageFps() >= needed;
                return finish(improved ? Outcome.IMPROVED : Outcome.NO_CHANGE, null);
            }
            default -> {
                return current;
            }
        }
    }

    /** The run was stopped. Ends the run from any phase; a second cancel or a cancel after the end is ignored. */
    public Action onCancelled(StopReason reason) {
        if (phase == Phase.DONE) {
            return current;
        }
        return finish(Outcome.CANCELLED, reason);
    }

    private boolean reaches(Measurement measurement) {
        return measurement.onePercentLowFps() >= targetFps;
    }

    private Action nextCandidate() {
        index++;
        if (index < candidates.size()) {
            phase = Phase.APPLY_CANDIDATE;
            return set(new Apply(candidates.get(index)));
        }
        if (kept.isEmpty()) {
            return finish(Outcome.NO_CHANGE, null);
        }
        return beginVerify();
    }

    private Action beginVerify() {
        phase = Phase.APPLY_KEPT;
        return set(new ApplyKept(List.copyOf(kept)));
    }

    private Action finish(Outcome outcome, StopReason reason) {
        phase = Phase.DONE;
        result = new Result(
            outcome, reason, baseline, original, tunedFirst, tunedSecond,
            List.copyOf(kept), reachedTarget, targetFps, candidates.size());
        return set(new Finish(outcome, reason));
    }

    private Action set(Action action) {
        current = action;
        return action;
    }
}
