package space.vortexmc.android;

import java.io.IOException;
import java.util.List;
import java.util.concurrent.*;
import java.util.function.Consumer;

/** Submit one task per available worker. Stop scheduling immediately on failure. */
final class DownloadBatch {
    interface Fetch<T> { void run(T file) throws Exception; }

    static <T> void run(List<T> missing, int workers, MinecraftFiles.Progress progress,
                        Fetch<T> fetch, Consumer<T> completed) throws Exception {
        if (workers < 1 || workers > 12) throw new IllegalArgumentException("Invalid concurrency");
        if (missing.isEmpty()) return;
        ExecutorService pool = Executors.newFixedThreadPool(Math.min(workers, missing.size()), task -> {
            Thread thread = new Thread(task, "vortex-asset-download");
            thread.setDaemon(true);
            return thread;
        });
        CompletionService<T> results = new ExecutorCompletionService<>(pool);
        int submitted = 0, finished = 0;
        try {
            while (finished < missing.size()) {
                if (progress != null && progress.cancelled()) throw new IOException("Minecraft download cancelled");
                while (submitted < missing.size() && submitted - finished < workers) {
                    T file = missing.get(submitted++);
                    results.submit(() -> { fetch.run(file); return file; });
                }
                Future<T> result = results.poll(150, TimeUnit.MILLISECONDS);
                if (result == null) continue;
                try {
                    completed.accept(result.get());
                    finished++;
                } catch (ExecutionException failed) {
                    Throwable cause = failed.getCause();
                    if (cause instanceof Exception) throw (Exception) cause;
                    throw new IOException("Asset download failed", cause);
                }
            }
        } finally {
            pool.shutdownNow();
            // Do not let a retry compete with a previous batch still unwinding its streams.
            if (!pool.awaitTermination(50, TimeUnit.SECONDS))
                throw new IOException("Downloads are still closing. Try again shortly.");
        }
    }
}
