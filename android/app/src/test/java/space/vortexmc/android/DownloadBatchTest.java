package space.vortexmc.android;

import static org.junit.Assert.*;
import java.io.IOException;
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import org.junit.Test;

public final class DownloadBatchTest {
    @Test public void boundedParallelismAtEightAndTwelve() throws Exception {
        for (int workers : new int[]{8,12}) {
            CountDownLatch firstWave = new CountDownLatch(workers);
            AtomicInteger running = new AtomicInteger(), peak = new AtomicInteger();
            List<Integer> items = new ArrayList<>();
            for (int i=0; i<4000; i++) items.add(i);
            Set<Integer> completed = new HashSet<>();
            DownloadBatch.run(items, workers, null, item -> {
                int active = running.incrementAndGet();
                peak.accumulateAndGet(active, Math::max);
                try {
                    firstWave.countDown();
                    if (!firstWave.await(10, TimeUnit.SECONDS)) throw new IOException("Workers stalled");
                } finally { running.decrementAndGet(); }
            }, item -> assertTrue(completed.add(item)));
            assertEquals(workers, peak.get());
            assertEquals(items.size(), completed.size());
        }
    }

    @Test public void failurePreservesCompletedWorkAndStopsTheQueue() {
        List<Integer> completed = new ArrayList<>();
        IOException failure = assertThrows(IOException.class, () ->
            DownloadBatch.run(Arrays.asList(1,2,3), 1, null, item -> {
                if (item == 2) throw new IOException("Disconnected");
            }, completed::add));
        assertEquals("Disconnected",failure.getMessage());
        assertEquals(Collections.singletonList(1),completed);
    }

    @Test public void cancellationInterruptsWorkersAndDoesNotSubmitMore() throws Exception {
        AtomicBoolean stop = new AtomicBoolean();
        AtomicInteger started = new AtomicInteger();
        CountDownLatch interrupted = new CountDownLatch(1);
        MinecraftFiles.Progress progress = new MinecraftFiles.Progress() {
            public boolean cancelled() { return stop.get(); }
            public void update(String phase, int done, int count, long bytes, long total) {}
        };
        assertThrows(IOException.class, () -> DownloadBatch.run(Arrays.asList(1,2), 1, progress, item -> {
            started.incrementAndGet();
            stop.set(true);
            try { Thread.sleep(5000); } catch (InterruptedException e) { interrupted.countDown(); throw e; }
        }, item -> fail("Cancelled task completed")));
        assertTrue(interrupted.await(5, TimeUnit.SECONDS));
        assertEquals(1, started.get());
    }
}
