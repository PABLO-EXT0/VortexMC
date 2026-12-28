package space.vortexmc.android;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.SharedPreferences;
import android.os.Debug;
import android.os.PowerManager;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.TextView;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.function.IntConsumer;
import java.util.function.LongSupplier;

/** The counter comes from successful presentations on the engine's own render surface. */
final class GameMonitor {
    private final Activity host;
    private final TouchControls controls;
    private final LongSupplier frames;
    private final IntConsumer limit;
    private final SharedPreferences prefs;
    private final PowerManager power;
    private final TextView chip;
    private final ScheduledExecutorService samples = Executors.newSingleThreadScheduledExecutor();
    private long lastFrames, lastMs;
    private volatile boolean running;

    GameMonitor(Activity host, LongSupplier frames, IntConsumer limit, TouchControls controls) {
        this.controls = controls;
        this.host = host;
        this.frames = frames;
        this.limit = limit;
        power = host.getSystemService(PowerManager.class);
        prefs = host.getSharedPreferences("game-controls", Activity.MODE_PRIVATE);
        chip = new TextView(host);
        float dp = host.getResources().getDisplayMetrics().density;
        int pad = Math.round(10 * dp);
        chip.setTextSize(12);
        chip.setPadding(pad, pad/2, pad, pad/2);
        chip.setTextColor(0xffffe6a0);
        android.graphics.drawable.GradientDrawable background = new android.graphics.drawable.GradientDrawable();
        background.setCornerRadius(16 * dp);
        background.setColor(0xb8201728);
        chip.setBackground(background);
        chip.setText("•••");
        chip.setContentDescription("Game performance and monitoring");
        chip.setOnClickListener(v -> settings());
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP | Gravity.END);
        params.setMargins(pad, pad, 5 * pad, 0);
        host.addContentView(chip, params);
    }

    static int target(int preset, int status) {
        if (status >= PowerManager.THERMAL_STATUS_CRITICAL) return 15;
        if (status >= PowerManager.THERMAL_STATUS_SEVERE) return 24;
        int cap = preset == 0 ? 30 : preset == 2 ? 60 : 45;
        return status >= PowerManager.THERMAL_STATUS_MODERATE ? Math.min(30, cap) : cap;
    }

    void start() {
        if (running) return;
        running = true;
        lastMs = SystemClock.elapsedRealtime();
        lastFrames = frames.getAsLong();
        samples.scheduleWithFixedDelay(this::sample, 0, 1, TimeUnit.SECONDS);
    }

    private void sample() {
        if (!running) return;
        int thermal = power.getCurrentThermalStatus();
        limit.accept(target(prefs.getInt("pace", 1), thermal));
        long now = SystemClock.elapsedRealtime(), count = frames.getAsLong();
        long fps = Math.round((count - lastFrames) * 1000.0 / Math.max(1, now - lastMs));
        lastFrames = count;
        lastMs = now;
        String label = prefs.getBoolean("fps", false) ? fps + " FPS" : "";
        if (prefs.getBoolean("ram", false))
            label += (label.isEmpty() ? "" : "  ·  ") + Debug.getPss() / 1024 + " MiB";
        if (thermal >= PowerManager.THERMAL_STATUS_SEVERE) label += "  Cooling";
        String display = label.isEmpty() ? "•••" : label;
        host.runOnUiThread(() -> {
            if (running) chip.setText(controls.isEditorEnabled() ? "Done" : display);
        });
    }

    private void settings() {
        if (controls.isEditorEnabled()) {
            controls.setEditorEnabled(false);
            chip.setText("•••");
            return;
        }
        boolean[] flags = {prefs.getBoolean("fps", false), prefs.getBoolean("ram", false)};
        new AlertDialog.Builder(host).setTitle("Game monitor")
            .setMultiChoiceItems(new String[]{"Frames per second", "Game process memory (PSS)"}, flags,
                (d, i, checked) -> prefs.edit().putBoolean(i == 0 ? "fps" : "ram", checked).apply())
            .setNeutralButton("Performance", (d, i) -> new AlertDialog.Builder(host)
                .setTitle("Frame limit")
                .setSingleChoiceItems(new String[]{"Battery saver · 30 FPS", "Balanced · 45 FPS", "Smooth · 60 FPS"},
                    prefs.getInt("pace", 1), (dialog, index) -> {
                        prefs.edit().putInt("pace", index).apply();
                        dialog.dismiss();
                    }).setNegativeButton("Cancel", null).show())
            .setNegativeButton("Touch controls", (d,i) -> new AlertDialog.Builder(host)
                .setTitle("Touch controls")
                .setSingleChoiceItems(new String[]{"D-pad", "Joystick"},
                    controls.getPreset() == TouchControls.Preset.D_PAD ? 0 : 1,
                    (dialog, index) -> controls.setPreset(index == 0 ? TouchControls.Preset.D_PAD : TouchControls.Preset.JOYSTICK))
                .setPositiveButton("Done", null)
                .setNeutralButton("Move buttons", (dialog, index) -> {
                    controls.releaseAll();
                    controls.setEditorEnabled(true);
                    controls.setVisible(true);
                    chip.setText("Done");
                }).show())
            .setPositiveButton("Done", null).show();
    }

    void close() { running = false; samples.shutdownNow(); }
}
