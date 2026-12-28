package space.vortexmc.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.ProgressBar;
import java.util.Locale;
import java.util.concurrent.CancellationException;

/**
 * Preparation progress handler supporting either a legacy dialog (for synchronous callers/tests)
 * or non-blocking listener callbacks routed into the launcher Downloads tray.
 */
final class Preparation implements MinecraftFiles.Progress {
    interface Listener {
        void onProgress(String stage, String detail, float fraction);
        void onDone();
    }

    private final Activity host;
    private final Listener listener;
    private final Handler ui = new Handler(Looper.getMainLooper());
    private final AlertDialog dialog;
    private final ProgressBar bar;
    private volatile boolean cancelled, closed;
    private volatile String activeStage = "Preparing…";
    private long horizonStage, horizonDone, horizonTotal, horizonFiles;

    Preparation(Activity activity) {
        this(activity, null);
    }

    Preparation(Activity activity, Listener listener) {
        this.host = activity;
        this.listener = listener;
        if (listener != null) {
            this.dialog = null;
            this.bar = null;
            return;
        }
        int pad = Math.round(20 * activity.getResources().getDisplayMetrics().density);
        bar = new ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal);
        bar.setIndeterminate(true);
        bar.setPadding(pad, pad / 2, pad, 0);
        dialog = new AlertDialog.Builder(activity)
                .setTitle("Preparing instance")
                .setMessage("Checking files…")
                .setView(bar)
                .setCancelable(false)
                .setNegativeButton("Cancel", null)
                .create();
        if (!activity.isFinishing() && !activity.isDestroyed()) {
            dialog.show();
            Button cancel = dialog.getButton(AlertDialog.BUTTON_NEGATIVE);
            if (cancel != null) {
                cancel.setOnClickListener(v -> cancel());
            }
        }
    }

    private void onUi(Runnable action) {
        if (Looper.myLooper() == Looper.getMainLooper()) action.run();
        else ui.post(action);
    }

    void cancel() {
        cancelled = true;
        if (listener != null) {
            listener.onProgress("Cancelling…", "Stopping safely… Verified files stay saved.", -1f);
            return;
        }
        onUi(() -> {
            if (closed || dialog == null || !dialog.isShowing()) return;
            Button cancel = dialog.getButton(AlertDialog.BUTTON_NEGATIVE);
            if (cancel != null) cancel.setEnabled(false);
            dialog.setMessage("Stopping safely… Verified files remain on disk.");
            if (bar != null) bar.setIndeterminate(true);
        });
    }

    void stage(String stage) {
        activeStage = stage == null ? "Preparing…" : stage;
        update(activeStage, 0, 0, 0, 0);
    }

    void horizon(long snapshot) {
        horizonStage = (snapshot >>> 56) & 0xffL;
        horizonFiles = (snapshot >>> 40) & 0xffffL;
        horizonDone = (snapshot >>> 20) & 0xfffffL;
        horizonTotal = snapshot & 0xfffffL;
        String label = horizonStage == 1 ? "Downloading Horizon assets"
                : horizonStage == 2 ? "Preparing Horizon sounds"
                : horizonStage == 3 ? "Writing Horizon tables"
                : "Preparing Horizon";
        update(label, (int) horizonFiles, 0, horizonDone << 10, horizonTotal << 10);
    }

    @Override public void update(String stage, int done, int total, long bytes, long totalBytes) {
        if (closed) return;
        String heading = stage == null || stage.isEmpty() ? activeStage : stage;
        activeStage = heading;
        if (cancelled) return;
        String text = describe(heading, done, total, bytes, totalBytes);
        float fraction = totalBytes > 0 ? Math.max(0f, Math.min(1f, (float) bytes / (float) totalBytes))
                : total > 0 ? Math.max(0f, Math.min(1f, (float) done / (float) total))
                : -1f;
        if (listener != null) {
            listener.onProgress(heading, text, fraction);
            return;
        }
        onUi(() -> {
            if (closed || cancelled || dialog == null || host.isFinishing() || host.isDestroyed()) return;
            dialog.setMessage(text);
            if (bar != null) {
                if (fraction >= 0f) {
                    bar.setIndeterminate(false);
                    bar.setMax(1000);
                    bar.setProgress(Math.round(fraction * 1000f));
                } else {
                    bar.setIndeterminate(true);
                }
            }
            if (!dialog.isShowing()) dialog.show();
        });
    }

    @Override public boolean cancelled() {
        return cancelled;
    }

    void check() {
        if (cancelled || Thread.currentThread().isInterrupted()) throw new CancellationException();
    }

    void close() {
        closed = true;
        if (listener != null) {
            listener.onDone();
            return;
        }
        onUi(() -> {
            if (dialog != null && dialog.isShowing() && !host.isFinishing() && !host.isDestroyed()) {
                dialog.dismiss();
            }
        });
    }

    static String describe(String stage, int done, int total, long bytes, long totalBytes) {
        StringBuilder sb = new StringBuilder(stage == null ? "Preparing…" : stage);
        if (total > 0) sb.append(String.format(Locale.US, "\n%,d / %,d files", done, total));
        else if (done > 0) sb.append(String.format(Locale.US, "\n%,d files", done));
        if (totalBytes > 0) {
            sb.append(String.format(Locale.US, " · %.1f / %.1f MiB", bytes / 1048576.0, totalBytes / 1048576.0));
        } else if (bytes > 0) {
            sb.append(String.format(Locale.US, " · %.1f MiB", bytes / 1048576.0));
        }
        return sb.toString();
    }
}
