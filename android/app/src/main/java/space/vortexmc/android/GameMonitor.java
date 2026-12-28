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
    private static final String[] FPS_LABELS = {
            "Battery saver · 30 FPS", "Balanced · 60 FPS", "High · 90 FPS", "Ultra · 120 FPS", "Uncapped"};
    private static final String[] TOUCH_PRESETS = {
            "Bedrock Classic (D-Pad)", "Bedrock New Touch (Joystick)", "Classic D-Pad", "Classic Joystick"};
    private static final int[] OPACITY_VALUES = {0, 25, 50, 75, 100};
    private static final String[] OPACITY_LABELS = {
            "0% (Hide for screenshots)", "25%", "50%", "75%", "100%"};
    private static final float[] SCALE_VALUES = {0.70f, 0.85f, 1.00f, 1.20f, 1.40f};
    private static final String[] SCALE_LABELS = {"70%", "85%", "100%", "120%", "140%"};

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
        chip.setPadding(pad, pad / 2, pad, pad / 2);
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
        samples.scheduleWithFixedDelay(this::sample, 0, 1, TimeUnit.SECONDS);
    }

    private void updateChipAlpha() {
        chip.setAlpha(controls.getOpacity() == 0 && !controls.isEditorEnabled() ? 0.22f : 1.0f);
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
            if (running) {
                chip.setText(controls.isEditorEnabled() ? "Done" : display);
                updateChipAlpha();
            }
        });
    }

    private void settings() {
        if (controls.isEditorEnabled()) {
            controls.setEditorEnabled(false);
            chip.setText("•••");
            updateChipAlpha();
            return;
        }
        boolean[] flags = {prefs.getBoolean("fps", false), prefs.getBoolean("ram", false)};
        new AlertDialog.Builder(host).setTitle("Game monitor")
            .setMultiChoiceItems(new String[]{"Frames per second", "Game process memory (PSS)"}, flags,
                (d, i, checked) -> prefs.edit().putBoolean(i == 0 ? "fps" : "ram", checked).apply())
            .setNeutralButton("Performance", (d, i) -> showPerformanceDialog())
            .setNegativeButton("Touch controls", (d, i) -> showTouchControlsMenu())
            .setPositiveButton("Done", null).show();
    }

    private void showPerformanceDialog() {
        int current = Math.max(0, Math.min(FPS_LABELS.length - 1, prefs.getInt("pace", 1)));
        new AlertDialog.Builder(host)
            .setTitle("FPS profile")
            .setSingleChoiceItems(FPS_LABELS, current, (dialog, index) -> {
                prefs.edit().putInt("pace", index).apply();
                limit.accept(target(index, power.getCurrentThermalStatus()));
                dialog.dismiss();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void showTouchControlsMenu() {
        new AlertDialog.Builder(host)
            .setTitle("Touch controls")
            .setItems(new String[]{
                "Layout (" + TOUCH_PRESETS[controls.getPreset().ordinal()] + ")",
                "Opacity (" + controls.getOpacity() + "%)",
                "Button size (" + Math.round(controls.getScale() * 100) + "%)",
                "Move buttons",
                "Reset positions"
            }, (dialog, which) -> {
                switch (which) {
                    case 0: showLayoutPicker(); break;
                    case 1: showOpacityPicker(); break;
                    case 2: showScalePicker(); break;
                    case 3:
                        controls.releaseAll();
                        controls.setEditorEnabled(true);
                        controls.setVisible(true);
                        chip.setText("Done");
                        updateChipAlpha();
                        break;
                    case 4: controls.resetPositions(); break;
                }
            })
            .setPositiveButton("Done", null)
            .show();
    }

    private void showLayoutPicker() {
        new AlertDialog.Builder(host)
            .setTitle("Touch layout")
            .setSingleChoiceItems(TOUCH_PRESETS, controls.getPreset().ordinal(), (dialog, index) -> {
                controls.setPreset(TouchControls.Preset.values()[index]);
                dialog.dismiss();
            })
            .setNegativeButton("Back", (d, w) -> showTouchControlsMenu())
            .show();
    }

    private void showOpacityPicker() {
        int currentOpacity = controls.getOpacity();
        int best = 3;
        int bestDiff = Integer.MAX_VALUE;
        for (int i = 0; i < OPACITY_VALUES.length; i++) {
            int diff = Math.abs(OPACITY_VALUES[i] - currentOpacity);
            if (diff < bestDiff) { bestDiff = diff; best = i; }
        }
        new AlertDialog.Builder(host)
            .setTitle("Button opacity")
            .setSingleChoiceItems(OPACITY_LABELS, best, (dialog, index) -> {
                controls.setOpacity(OPACITY_VALUES[index]);
                updateChipAlpha();
                dialog.dismiss();
            })
            .setNegativeButton("Back", (d, w) -> showTouchControlsMenu())
            .show();
    }

    private void showScalePicker() {
        float currentScale = controls.getScale();
        int best = 2;
        float bestDiff = Float.MAX_VALUE;
        for (int i = 0; i < SCALE_VALUES.length; i++) {
            float diff = Math.abs(SCALE_VALUES[i] - currentScale);
            if (diff < bestDiff) { bestDiff = diff; best = i; }
        }
        new AlertDialog.Builder(host)
            .setTitle("Button size")
            .setSingleChoiceItems(SCALE_LABELS, best, (dialog, index) -> {
                controls.setScale(SCALE_VALUES[index]);
                dialog.dismiss();
            })
            .setNegativeButton("Back", (d, w) -> showTouchControlsMenu())
            .show();
    }

    void close() { running = false; samples.shutdownNow(); }
}
