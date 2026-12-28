package space.vortexmc.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.graphics.Color;
import android.os.SystemClock;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.TextView;
import java.util.Locale;
import java.util.concurrent.CancellationException;

/** One Play request. Publish at most ten updates per second to the Android UI. */
final class Preparation implements MinecraftFiles.Progress {
    private final Activity activity;
    private final AlertDialog dialog;
    private final TextView status;
    private final ProgressBar bar;
    private volatile boolean cancelled, closed;
    private long last;
    private String phase;

    Preparation(Activity activity) {
        this.activity = activity;
        LinearLayout body = new LinearLayout(activity);
        body.setOrientation(LinearLayout.VERTICAL);
        int pad = (int)(24 * activity.getResources().getDisplayMetrics().density);
        body.setPadding(pad, pad / 2, pad, 0);
        status = new TextView(activity);
        status.setText("Checking Java 21…");
        status.setTextColor(Color.WHITE);
        status.setTextSize(15);
        body.addView(status);
        bar = new ProgressBar(activity, null, android.R.attr.progressBarStyleHorizontal);
        bar.setProgressTintList(android.content.res.ColorStateList.valueOf(0xffffc32d));
        bar.setIndeterminate(true);
        bar.setMax(10000);
        body.addView(bar);
        dialog = new AlertDialog.Builder(activity, android.R.style.Theme_Material_Dialog_Alert)
                .setTitle("Preparing game").setView(body).setCancelable(false)
                .setNegativeButton("Cancel", null).show();
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setOnClickListener(v -> cancel());
    }

    void cancel() {
        cancelled = true;
        status.setText("Cancelling… Verified files will be kept.");
        dialog.getButton(AlertDialog.BUTTON_NEGATIVE).setEnabled(false);
    }

    @Override public boolean cancelled() { return cancelled || closed; }

    void check() {
        if (cancelled() || Thread.currentThread().isInterrupted()) throw new CancellationException();
    }

    void stage(String stage) { update(stage, 0, 0, 0, 0); }

    void horizon(long snapshot) {
        String stage=HorizonSetup.stage(snapshot);
        int fraction=(int)snapshot;
        activity.runOnUiThread(() -> {
            if(cancelled() || activity.isDestroyed() || activity.isFinishing()) return;
            status.setText(fraction==0 ? stage : String.format(Locale.US,"%s · %.1f%%",stage,fraction/100.0));
            bar.setIndeterminate(fraction==0);
            if(fraction>0) bar.setProgress(fraction);
        });
    }

    static String describe(String stage, int done, int total, long bytes, long size) {
        if (total <= 0) return size<=0 ? stage : stage+String.format(Locale.US,"\n%.1f / %.1f MiB",bytes/1048576.0,size/1048576.0);
        String files = String.format(Locale.US, "%s\n%,d / %,d files", stage, done, total);
        return size <= 0 ? files : files + String.format(Locale.US,
                "  ·  %.1f / %.1f MiB", bytes / 1048576.0, size / 1048576.0);
    }

    @Override public synchronized void update(String stage, int done, int total, long bytes, long size) {
        if (cancelled()) return;
        long now = SystemClock.elapsedRealtime();
        if (stage.equals(phase) && done < total && now - last < 100) return;
        phase = stage;
        last = now;
        activity.runOnUiThread(() -> {
            if (cancelled() || activity.isDestroyed() || activity.isFinishing()) return;
            status.setText(describe(stage, done, total, bytes, size));
            bar.setIndeterminate(total <= 0 && size <= 0);
            if (total > 0 || size > 0) bar.setProgress((int)(10000.0 * (size > 0 ? (double)bytes/size : (double)done/total)));
        });
    }

    void close() {
        closed = true;
        dialog.dismiss();
    }
}
