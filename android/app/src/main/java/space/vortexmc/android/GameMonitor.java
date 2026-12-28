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
    private final String instanceId;
    private final Runnable onQuit;
    private final ScheduledExecutorService samples = Executors.newSingleThreadScheduledExecutor();
    private long lastFrames, lastMs;
    private volatile int lastAppliedFps = -1;
    private volatile boolean running;

    GameMonitor(Activity host, LongSupplier frames, IntConsumer limit, TouchControls controls) {
        this(host, frames, limit, controls, null, null);
    }

    GameMonitor(Activity host, LongSupplier frames, IntConsumer limit, TouchControls controls,
                String instanceId, Runnable onQuit) {
        this.controls = controls;
        this.host = host;
        this.frames = frames;
        this.limit = limit;
        this.instanceId = instanceId;
        this.onQuit = onQuit;
        power = host.getSystemService(PowerManager.class);
        prefs = GameSettings.prefs(host);
        chip = new TextView(host);
        float dp = host.getResources().getDisplayMetrics().density;
        int pad = Math.round(10 * dp);
        chip.setTextSize(13);
        chip.setPadding(pad + Math.round(2 * dp), pad / 2, pad + Math.round(2 * dp), pad / 2);
        chip.setTextColor(0xffffd24c);
        android.graphics.drawable.GradientDrawable background = new android.graphics.drawable.GradientDrawable();
        background.setCornerRadius(18 * dp);
        background.setColor(0xd81d1a26);
        background.setStroke(Math.round(1 * dp), 0x33ffffff);
        chip.setBackground(background);
        chip.setText("FPS · ⚙");
        chip.setElevation(24 * dp);
        chip.setContentDescription("Game performance and controls");
        chip.setOnClickListener(v -> settings());
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP | Gravity.END);
        params.setMargins(pad, pad, Math.round(18 * dp), 0);
        host.addContentView(chip, params);
        chip.bringToFront();
        updateChipAlpha();
    }

    static int target(int preset, int status) {
        if (status >= PowerManager.THERMAL_STATUS_CRITICAL) return 20;
        if (status >= PowerManager.THERMAL_STATUS_SEVERE) return 30;
        switch (preset) {
            case 0: return 30;
            case 2: return 90;
            case 3: return 120;
            case 4: return 0;
            default: return 60;
        }
    }

    void start() {
        if (running) return;
        running = true;
        lastMs = SystemClock.elapsedRealtime();
        lastFrames = frames.getAsLong();
        int initialFps = target(GameSettings.getFpsPreset(host, instanceId), power.getCurrentThermalStatus());
        lastAppliedFps = initialFps;
        limit.accept(initialFps);
        host.runOnUiThread(() -> GameSettings.applyRefreshRate(host, initialFps));
        samples.scheduleWithFixedDelay(this::sample, 0, 1, TimeUnit.SECONDS);
    }

    void bringToFront() {
        chip.bringToFront();
    }

    private void updateChipAlpha() {
        chip.setAlpha(controls != null && controls.getOpacity() == 0 && !controls.isEditorEnabled() ? 0.30f : 1.0f);
    }

    private void sample() {
        if (!running) return;
        int thermal = power.getCurrentThermalStatus();
        int targetFps = target(GameSettings.getFpsPreset(host, instanceId), thermal);
        limit.accept(targetFps);
        if (targetFps != lastAppliedFps) {
            lastAppliedFps = targetFps;
            host.runOnUiThread(() -> GameSettings.applyRefreshRate(host, targetFps));
        }
        long now = SystemClock.elapsedRealtime(), count = frames.getAsLong();
        long fps = Math.round((count - lastFrames) * 1000.0 / Math.max(1, now - lastMs));
        lastFrames = count;
        lastMs = now;
        String label = GameSettings.isFpsShown(host) ? fps + " FPS" : "";
        if (prefs.getBoolean("ram", false))
            label += (label.isEmpty() ? "" : "  ·  ") + Debug.getPss() / 1024 + " MiB";
        if (thermal >= PowerManager.THERMAL_STATUS_SEVERE) label += "  Cooling";
        String display = (label.isEmpty() ? "•••" : label) + "  ⚙";
        boolean editing = controls != null && controls.isEditorEnabled();
        host.runOnUiThread(() -> {
            if (running) {
                chip.setText(editing ? "Done" : display);
                updateChipAlpha();
            }
        });
    }

    private void settings() {
        if (controls != null && controls.isEditorEnabled()) {
            controls.setEditorEnabled(false);
            chip.setText("FPS · ⚙");
            updateChipAlpha();
            return;
        }
        String[] items = controls != null
                ? new String[]{"Controls & Performance", "Move touch buttons", "Reset touch positions", "Quit game to launcher"}
                : new String[]{"FPS & Performance", "Quit game to launcher"};
        new AlertDialog.Builder(host)
                .setTitle("VortexMC In-Game")
                .setItems(items, (d, which) -> {
                    int action = (controls == null && which == 1) ? 3 : which;
                    switch (action) {
                        case 0:
                            GameSettings.showSettingsDialog(host, controls, instanceId, () -> {
                                int nextFps = target(GameSettings.getFpsPreset(host, instanceId),
                                        power.getCurrentThermalStatus());
                                lastAppliedFps = nextFps;
                                limit.accept(nextFps);
                                GameSettings.applyRefreshRate(host, nextFps);
                                updateChipAlpha();
                            });
                            break;
                        case 1:
                            controls.releaseAll();
                            controls.setEditorEnabled(true);
                            controls.setVisible(true);
                            chip.setText("Done");
                            updateChipAlpha();
                            break;
                        case 2:
                            controls.resetPositions();
                            break;
                        case 3:
                            if (onQuit != null) {
                                onQuit.run();
                            } else {
                                host.finishAndRemoveTask();
                                android.os.Process.killProcess(android.os.Process.myPid());
                            }
                            break;
                    }
                })
                .setNegativeButton("Resume", null)
                .show();
    }

    void close() { running = false; samples.shutdownNow(); }
}
