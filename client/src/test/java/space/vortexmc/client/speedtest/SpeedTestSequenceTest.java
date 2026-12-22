package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertInstanceOf;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertSame;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import space.vortexmc.client.speedtest.SpeedTestSequence.Action;
import space.vortexmc.client.speedtest.SpeedTestSequence.ApplyKept;
import space.vortexmc.client.speedtest.SpeedTestSequence.Apply;
import space.vortexmc.client.speedtest.SpeedTestSequence.Finish;
import space.vortexmc.client.speedtest.SpeedTestSequence.Measure;
import space.vortexmc.client.speedtest.SpeedTestSequence.Outcome;
import space.vortexmc.client.speedtest.SpeedTestSequence.RestoreOriginals;
import space.vortexmc.client.speedtest.SpeedTestSequence.Revert;
import space.vortexmc.client.speedtest.SpeedTestSequence.Step;
import space.vortexmc.client.speedtest.SpeedTestSequence.StopReason;
import space.vortexmc.client.speedtest.SpeedTestSequence.Warmup;

class SpeedTestSequenceTest {
    private static final double EPS = 1e-9;
    private static final Change SHADOWS = new Change(Knob.ENTITY_SHADOWS, 1, 0);
    private static final Change BIOME = new Change(Knob.BIOME_BLEND, 2, 0);
    private static final Change CLOUDS = new Change(Knob.CLOUDS, 2, 1);
    private static final Change RENDER = new Change(Knob.RENDER_DISTANCE, 12, 10);

    /** A measurement with the given average FPS; the 1% low is set separately. */
    private static Measurement m(double avg, double low) {
        return new Measurement(100, 4.0, avg, low);
    }

    private static Measurement m(double avg) {
        return m(avg, avg * 0.5);
    }

    /** Feeds the sequence the fake measurement for each sweep it asks for, in order. */
    private static final class Driver {
        final SpeedTestSequence sequence;
        final List<Action> log = new ArrayList<>();
        private final List<Measurement> sweeps;
        private int nextSweep;

        Driver(SpeedTestSequence sequence, Measurement... sweeps) {
            this.sequence = sequence;
            this.sweeps = List.of(sweeps);
        }

        /** Runs until the sequence finishes, answering each action the way the game would. */
        void run() {
            Action action = sequence.start();
            while (!sequence.isDone()) {
                log.add(action);
                if (action instanceof Measure) {
                    action = sequence.onMeasured(sweeps.get(nextSweep++));
                } else if (action instanceof Finish) {
                    break;
                } else {
                    action = sequence.onReady();
                }
            }
            log.add(action);
        }

        List<Class<?>> kinds() {
            List<Class<?>> kinds = new ArrayList<>();
            for (Action a : log) {
                kinds.add(a.getClass());
            }
            return kinds;
        }

        Finish finish() {
            return assertInstanceOf(Finish.class, log.get(log.size() - 1));
        }

        int sweepsUsed() {
            return nextSweep;
        }
    }

    @Test
    void baselineAlreadyAtTargetChangesNothing() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS, BIOME), 60);
        Driver d = new Driver(seq, m(62, 60.5));
        d.run();
        assertEquals(1, d.sweepsUsed());
        assertEquals(Outcome.SMOOTH_ALREADY, d.finish().outcome());
        SpeedTestSequence.Result r = seq.result();
        assertTrue(r.kept().isEmpty());
        assertTrue(r.reachedTarget());
        assertNull(r.original());
        assertNull(r.afterAverage());
        assertEquals(List.of(Warmup.class, Measure.class, Finish.class), d.kinds());
    }

    @Test
    void noCandidateHelpingEndsWithNoChangeAndNoVerification() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS, BIOME), 60);
        // Baseline 50, shadows 50.5 (only +1%), biome 50.2 (+0.4%): nothing reaches the 3% gain.
        Driver d = new Driver(seq, m(50), m(50.5), m(50.2));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        assertEquals(2, d.log.stream().filter(a -> a instanceof Revert).count());
        assertTrue(d.log.stream().noneMatch(a -> a instanceof ApplyKept));
        SpeedTestSequence.Result r = seq.result();
        assertTrue(r.kept().isEmpty());
        assertNull(r.original());
        assertNull(r.tunedFirst());
    }

    @Test
    void emptyCandidateListEndsWithNoChange() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(), 60);
        Driver d = new Driver(seq, m(40));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        assertEquals(1, d.sweepsUsed());
    }

    @Test
    void keepsHelpfulCandidatesRevertsOthersAndVerifiesImprovement() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS, BIOME, CLOUDS), 60);
        // Baseline 50. Shadows 52 (+4%, keep). Biome 52.5 (+0.96% over 52, revert). Clouds 56 (+7.7%, keep).
        // Verify: tuned 56 (T1), original 50 (O), tuned 56.4 (T2). after = 56.2 >= 50*1.03, improved.
        Driver d = new Driver(seq, m(50), m(52), m(52.5), m(56), m(56), m(50), m(56.4));
        d.run();
        assertEquals(7, d.sweepsUsed());
        assertEquals(Outcome.IMPROVED, d.finish().outcome());

        List<Action> actions = d.log;
        assertInstanceOf(Warmup.class, actions.get(0));
        assertEquals(new Apply(SHADOWS), actions.get(2));
        assertEquals(new Apply(BIOME), actions.get(4));
        assertEquals(new Revert(BIOME), actions.get(6));
        assertEquals(new Apply(CLOUDS), actions.get(7));
        assertEquals(new ApplyKept(List.of(SHADOWS, CLOUDS)), actions.get(9));
        assertEquals(new RestoreOriginals(), actions.get(11));
        assertEquals(new ApplyKept(List.of(SHADOWS, CLOUDS)), actions.get(13));
        assertEquals(16, actions.size());
        assertTrue(actions.contains(new Measure(Step.TRYING, BIOME)));

        SpeedTestSequence.Result r = seq.result();
        assertEquals(List.of(SHADOWS, CLOUDS), r.kept());
        assertEquals(50.0, r.beforeAverage(), EPS);
        // After is the lower of T1 (56) and T2 (56.4), not their average.
        assertEquals(56.0, r.afterAverage(), EPS);
        assertEquals(25.0, r.beforeLow(), EPS);
        assertFalse(r.reachedTarget());
    }

    @Test
    void verificationNotImprovedEndsWithNoChange() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        // Shadows 52 is kept (+4%), but the verification shows the original at 52 too: no real gain.
        Driver d = new Driver(seq, m(50), m(52), m(52), m(51.5), m(52));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        SpeedTestSequence.Result r = seq.result();
        assertEquals(List.of(SHADOWS), r.kept());
        assertEquals(51.5, r.beforeAverage(), EPS);
        assertEquals(52.0, r.afterAverage(), EPS);
    }

    @Test
    void tunedFirstBelowOriginalWithHighSecondIsNoChange() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        // Shadows 52 is kept. T1 is 49, below O (50), but T2 is 60: the average would pass, both must.
        Driver d = new Driver(seq, m(50), m(52), m(49), m(50), m(60));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        SpeedTestSequence.Result r = seq.result();
        assertEquals(49.0, r.afterAverage(), EPS);
        assertEquals(List.of(SHADOWS), r.kept());
    }

    @Test
    void tunedSecondBelowOriginalWithHighFirstIsNoChange() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        Driver d = new Driver(seq, m(50), m(52), m(60), m(50), m(49));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        assertEquals(49.0, seq.result().afterAverage(), EPS);
    }

    @Test
    void afterLowIsTheLowerTunedOneLow() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 90);
        Driver d = new Driver(seq, m(50, 40), m(55, 45), m(55, 45), m(50, 40), m(56, 47));
        d.run();
        assertEquals(Outcome.IMPROVED, d.finish().outcome());
        assertEquals(45.0, seq.result().afterLow(), EPS);
        assertEquals(55.0, seq.result().afterAverage(), EPS);
    }

    @Test
    void gainBelowThreePercentIsNotKept() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        Driver d = new Driver(seq, m(100), m(102.9));
        d.run();
        assertEquals(Outcome.NO_CHANGE, d.finish().outcome());
        assertTrue(seq.result().kept().isEmpty());
    }

    @Test
    void gainOfThreePercentOrMoreIsKept() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        Driver d = new Driver(seq, m(100), m(103.5), m(103.5), m(100), m(103.5));
        d.run();
        assertEquals(Outcome.IMPROVED, d.finish().outcome());
        assertEquals(List.of(SHADOWS), seq.result().kept());
    }

    @Test
    void stopsEarlyOnceTheOnePercentLowReachesTheTarget() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS, BIOME, CLOUDS), 60);
        // Shadows bring the 1% low to 60: stop there, do not try biome or clouds.
        Driver d = new Driver(seq, m(50, 40), m(55, 60), m(55, 60), m(50, 40), m(55, 60));
        d.run();
        assertEquals(Outcome.IMPROVED, d.finish().outcome());
        assertEquals(5, d.sweepsUsed());
        assertTrue(seq.result().reachedTarget());
        assertEquals(List.of(SHADOWS), seq.result().kept());
        assertFalse(d.log.contains(new Apply(BIOME)));
    }

    @Test
    void renderDistanceStepsAreAppliedAndRestoredPerStep() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(RENDER, new Change(Knob.RENDER_DISTANCE, 10, 8)), 60);
        Driver d = new Driver(seq, m(50), m(51), m(54), m(54), m(50), m(54));
        d.run();
        assertEquals(Outcome.IMPROVED, d.finish().outcome());
        assertEquals(List.of(new Change(Knob.RENDER_DISTANCE, 10, 8)), seq.result().kept());
    }

    @Test
    void sweepsAreMeasuredInTheDocumentedOrder() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        Driver d = new Driver(seq, m(50), m(52), m(50), m(52), m(52));
        d.run();
        List<Step> steps = new ArrayList<>();
        for (Action a : d.log) {
            if (a instanceof Measure measure) {
                steps.add(measure.step());
            }
        }
        assertEquals(List.of(Step.BASELINE, Step.TRYING, Step.TUNED, Step.ORIGINAL, Step.TUNED_AGAIN), steps);
    }

    /** Cancels at each action of the full path in turn: every phase is covered once. */
    @Test
    void cancelAtEveryPointEndsCancelledWithTheReason() {
        Measurement[] sweeps = {m(50), m(52), m(52), m(52), m(52)};
        for (int stopAt = 0; stopAt < 11; stopAt++) {
            SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS, BIOME), 60);
            Action action = seq.start();
            int sweep = 0;
            int index = 0;
            Action returned = null;
            while (true) {
                if (index == stopAt) {
                    returned = seq.onCancelled(StopReason.ESCAPE);
                    break;
                }
                index++;
                if (action instanceof Measure) {
                    action = seq.onMeasured(sweeps[sweep++]);
                } else if (action instanceof Finish) {
                    break;
                } else {
                    action = seq.onReady();
                }
            }
            assertTrue(seq.isDone(), "stop point " + stopAt);
            Finish finish = assertInstanceOf(Finish.class, returned, "stop point " + stopAt);
            assertEquals(Outcome.CANCELLED, finish.outcome(), "stop point " + stopAt);
            assertEquals(StopReason.ESCAPE, finish.reason(), "stop point " + stopAt);
            assertEquals(StopReason.ESCAPE, seq.result().stopReason(), "stop point " + stopAt);
            assertSame(finish, seq.onCancelled(StopReason.LEFT_WORLD), "stop point " + stopAt);
            assertEquals(StopReason.ESCAPE, seq.result().stopReason(), "stop point " + stopAt);
        }
    }

    @Test
    void cancelDuringWarmUpWithEveryReasonEndsTheRun() {
        StopReason[] reasons = StopReason.values();
        for (StopReason reason : reasons) {
            SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
            seq.start();
            Finish finish = assertInstanceOf(Finish.class, seq.onCancelled(reason));
            assertEquals(reason, finish.reason());
            assertTrue(seq.isDone());
        }
    }

    @Test
    void cancelAfterTheFirstTunedSweepLeavesNoVerifiedAverage() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        seq.start();
        seq.onReady();
        seq.onMeasured(m(50));
        seq.onReady();
        seq.onMeasured(m(52)); // shadows kept, nextCandidate -> no more candidates -> verify
        seq.onReady(); // ApplyKept settled
        seq.onMeasured(m(52)); // T1
        seq.onReady(); // RestoreOriginals settled
        Finish finish = assertInstanceOf(Finish.class, seq.onCancelled(StopReason.DIED));
        assertEquals(Outcome.CANCELLED, finish.outcome());
        SpeedTestSequence.Result r = seq.result();
        assertNull(r.original());
        assertNull(r.afterAverage());
        assertEquals(50.0, r.baseline().averageFps(), EPS);
    }

    @Test
    void unexpectedEventsAreIgnored() {
        SpeedTestSequence seq = new SpeedTestSequence(List.of(SHADOWS), 60);
        Action warmup = seq.start();
        assertSame(warmup, seq.onMeasured(m(10)));
        Action measure = seq.onReady();
        assertInstanceOf(Measure.class, measure);
        assertSame(measure, seq.onReady());
        assertThrows(IllegalStateException.class, seq::result);
        assertThrows(IllegalStateException.class, seq::start);
    }
}
