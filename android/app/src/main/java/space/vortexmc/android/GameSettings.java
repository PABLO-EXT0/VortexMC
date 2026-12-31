package space.vortexmc.android;

import android.app.Activity;
import android.app.ActivityManager;
import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.view.InputDevice;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;

/** Shared phone ergonomics, FPS, resolution, and immersive settings across launcher and engines. */
final class GameSettings {
    static final String PREFS = "game-controls";
    private static final String[] FPS_LABELS = {
            "Battery saver · 30 FPS", "Balanced · 60 FPS", "High · 90 FPS", "Ultra · 120 FPS", "Uncapped (Bypass >120 FPS)"};
    private static final String[] LAYOUT_LABELS = {
            "Horizon D-Pad (MCPE)", "Horizon Joystick (Default)", "Classic D-Pad", "Fixed Joystick"};
    private static final int[] OPACITY_VALUES = {0, 25, 50, 75, 100};
    private static final String[] OPACITY_LABELS = {
            "0% (Hide for screenshots)", "25%", "50%", "75%", "100%"};
    private static final float[] SCALE_VALUES = {0.70f, 0.85f, 1.00f, 1.20f, 1.40f};
    private static final String[] SCALE_LABELS = {"70%", "85%", "100%", "120%", "140%"};
    private static final int[] RES_VALUES = {0, 70, 85, 100};
    private static final int[] RAM_PRESETS = {0, 768, 1024, 1536, 2048, 3072, 4096};

    private GameSettings() {}

    static SharedPreferences prefs(Context context) {
        return context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
    }

    private static String instKey(String instanceId, String field) {
        return (instanceId == null || instanceId.isEmpty()) ? field : "inst." + instanceId + "." + field;
    }

    static TouchControls.Preset getPreset(Context context, String instanceId) {
        SharedPreferences p = prefs(context);
        int def = p.getInt("touch.preset", TouchControls.Preset.BEDROCK_NEW.ordinal());
        int raw = instanceId == null ? def : p.getInt(instKey(instanceId, "touch.preset"), def);
        TouchControls.Preset[] values = TouchControls.Preset.values();
        return values[Math.max(0, Math.min(values.length - 1, raw))];
    }

    static void setPreset(Context context, String instanceId, TouchControls.Preset preset) {
        prefs(context).edit().putInt(instKey(instanceId, "touch.preset"), preset.ordinal()).apply();
    }

    static int getOpacity(Context context) {
        return Math.max(0, Math.min(100, prefs(context).getInt("touch.opacity", 80)));
    }

    static void setOpacity(Context context, int opacity) {
        prefs(context).edit().putInt("touch.opacity", Math.max(0, Math.min(100, opacity))).apply();
    }

    static float getScale(Context context) {
        float v = prefs(context).getFloat("touch.scale", 1.0f);
        return Math.max(0.6f, Math.min(1.5f, v));
    }

    static void setScale(Context context, float scale) {
        prefs(context).edit().putFloat("touch.scale", Math.max(0.6f, Math.min(1.5f, scale))).apply();
    }

    static int getFpsPreset(Context context, String instanceId) {
        SharedPreferences p = prefs(context);
        int def = p.getInt("pace", 3);
        int raw = instanceId == null ? def : p.getInt(instKey(instanceId, "pace"), def);
        return Math.max(0, Math.min(FPS_LABELS.length - 1, raw));
    }

    static void setFpsPreset(Context context, String instanceId, int preset) {
        int clamped = Math.max(0, Math.min(FPS_LABELS.length - 1, preset));
        prefs(context).edit().putInt(instKey(instanceId, "pace"), clamped).apply();
    }

    static boolean isFpsBypass(Context context) {
        return getFpsPreset(context, null) == 4;
    }

    static void setFpsBypass(Context context, boolean enabled) {
        SharedPreferences p = prefs(context);
        int targetPreset = enabled ? 4 : 3;
        SharedPreferences.Editor ed = p.edit().putInt("pace", targetPreset);
        for (String key : new java.util.ArrayList<>(p.getAll().keySet())) {
            if (key.startsWith("inst.") && key.endsWith(".pace")) {
                ed.putInt(key, targetPreset);
            }
        }
        ed.apply();
    }

    /** Syncs FPS cap, VSync, and Horizon swapchain present mode before game startup. */
    static void applyFpsToOptions(Context context, String instanceId, java.io.File gameHome, boolean horizon) {
        if (context == null || gameHome == null || !gameHome.isDirectory()) return;
        int target = GameMonitor.target(getFpsPreset(context, instanceId), 0);
        try {
            java.util.LinkedHashMap<String, String> optUpdates = new java.util.LinkedHashMap<>();
            optUpdates.put("enableVsync", target <= 0 ? "false" : "true");
            optUpdates.put("maxFps", target <= 0 ? "260" : String.valueOf(target));
            updateColonConfig(new java.io.File(gameHome, "options.txt"), optUpdates);
            if (horizon) {
                java.util.LinkedHashMap<String, String> gfxUpdates = new java.util.LinkedHashMap<>();
                gfxUpdates.put("presentMode", target <= 0 ? "immediate" : "auto");
                updateColonConfig(new java.io.File(gameHome, "horizon-graphics.txt"), gfxUpdates);
            }
        } catch (Exception ignored) { }
    }

    private static void updateColonConfig(java.io.File file, java.util.Map<String, String> updates) throws java.io.IOException {
        java.util.List<String> lines = file.isFile()
                ? new java.util.ArrayList<>(java.nio.file.Files.readAllLines(file.toPath(), java.nio.charset.StandardCharsets.UTF_8))
                : new java.util.ArrayList<>();
        java.util.Set<String> seen = new java.util.HashSet<>();
        for (int i = 0; i < lines.size(); i++) {
            String line = lines.get(i);
            int colon = line.indexOf(':');
            if (colon <= 0) continue;
            String key = line.substring(0, colon).trim();
            if (updates.containsKey(key)) {
                lines.set(i, key + ":" + updates.get(key));
                seen.add(key);
            }
        }
        for (java.util.Map.Entry<String, String> entry : updates.entrySet()) {
            if (!seen.contains(entry.getKey())) {
                lines.add(entry.getKey() + ":" + entry.getValue());
            }
        }
        java.nio.file.Files.write(file.toPath(), lines, java.nio.charset.StandardCharsets.UTF_8);
    }

    static boolean isFpsShown(Context context) {
        return prefs(context).getBoolean("fps", true);
    }

    static int getResolutionScale(Context context, String instanceId) {
        SharedPreferences p = prefs(context);
        int raw = 0;
        boolean hasKey = false;
        if (instanceId != null && !instanceId.isEmpty() && p.contains(instKey(instanceId, "res_scale"))) {
            raw = p.getInt(instKey(instanceId, "res_scale"), 0);
            hasKey = true;
        } else if (p.contains("res_scale")) {
            raw = p.getInt("res_scale", 0);
            hasKey = true;
        }
        if (!hasKey || raw == 0) {
            return DeviceProfile.recommendedResolutionScale(context);
        }
        return (raw == 70 || raw == 85 || raw == 100) ? raw : DeviceProfile.recommendedResolutionScale(context);
    }

    static boolean isResolutionScaleAuto(Context context, String instanceId) {
        SharedPreferences p = prefs(context);
        if (instanceId != null && !instanceId.isEmpty() && p.contains(instKey(instanceId, "res_scale"))) {
            return p.getInt(instKey(instanceId, "res_scale"), 0) == 0;
        }
        if (p.contains("res_scale")) {
            return p.getInt("res_scale", 0) == 0;
        }
        return true;
    }

    static void setResolutionScale(Context context, String instanceId, int scale) {
        int normalized = scale == 0 ? 0 : (scale == 70 || scale == 85 ? scale : 100);
        prefs(context).edit().putInt(instKey(instanceId, "res_scale"), normalized).apply();
    }

    static int getRamMb(Context context, String instanceId) {
        SharedPreferences p = prefs(context);
        if (instanceId != null && !instanceId.isEmpty() && p.contains(instKey(instanceId, "ram_mb"))) {
            return p.getInt(instKey(instanceId, "ram_mb"), 0);
        }
        return p.getInt("ram_mb", 0);
    }

    static void setRamMb(Context context, String instanceId, int mb) {
        prefs(context).edit().putInt(instKey(instanceId, "ram_mb"), Math.max(0, mb)).apply();
    }

    static int resolveRamMb(Context context, String instanceId, ActivityManager.MemoryInfo info) {
        int autoMb = DeviceProfile.recommendedHeapMb(context, info);
        int maxSafe = DeviceProfile.maxSafeHeapMb(info);
        int cfg = getRamMb(context, instanceId);
        int chosen = cfg <= 0 ? autoMb : Math.max(512, Math.min(maxSafe, cfg));
        long avail = Math.max(0L, info.availMem - info.threshold);
        int freeHeadroom = (int) Math.min(4096L, (avail * 3L) / (4L << 20));
        if (info.lowMemory && freeHeadroom < 384) return -1;
        if (freeHeadroom > 0 && chosen > freeHeadroom) chosen = Math.max(384, freeHeadroom);
        return chosen;
    }

    static boolean isDoubleSwipeGuard(Context context) {
        return prefs(context).getBoolean("double_swipe", true);
    }

    static boolean isGamepadAutoHide(Context context) {
        return prefs(context).getBoolean("gamepad_hide", true);
    }

    static boolean hasGamepad() {
        for (int id : InputDevice.getDeviceIds()) {
            InputDevice dev = InputDevice.getDevice(id);
            if (dev == null || dev.isVirtual()) continue;
            int src = dev.getSources();
            if ((src & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD
                    || (src & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK) {
                return true;
            }
        }
        return false;
    }

    static void applyRefreshRate(Activity activity, int targetFps) {
        if (activity == null || activity.isFinishing() || activity.isDestroyed()) return;
        Window window = activity.getWindow();
        if (window == null) return;
        if (android.os.Build.VERSION.SDK_INT >= 30) {
            android.view.Display display;
            try {
                display = activity.getDisplay();
            } catch (UnsupportedOperationException noDisplay) {
                // Activity may not have an associated display during early creation.
                // Refresh-rate selection is optional; do not prevent game startup.
                return;
            }
            if (display != null) {
                android.view.Display.Mode active = display.getMode();
                android.view.Display.Mode[] modes = display.getSupportedModes();
                android.view.Display.Mode best = active;
                float want = targetFps <= 0 ? 1000f : (float) targetFps;
                float bestDiff = Float.MAX_VALUE;
                for (android.view.Display.Mode m : modes) {
                    if (m.getPhysicalWidth() != active.getPhysicalWidth()
                            || m.getPhysicalHeight() != active.getPhysicalHeight()) continue;
                    float r = m.getRefreshRate();
                    if (targetFps <= 0) {
                        if (r > best.getRefreshRate()) best = m;
                    } else {
                        float diff = r >= want ? (r - want) : (want - r) + 500f;
                        if (diff < bestDiff) { bestDiff = diff; best = m; }
                    }
                }
                android.view.WindowManager.LayoutParams lp = window.getAttributes();
                if (lp.preferredDisplayModeId != best.getModeId()
                        || Math.abs(lp.preferredRefreshRate - best.getRefreshRate()) > 0.1f) {
                    lp.preferredDisplayModeId = best.getModeId();
                    lp.preferredRefreshRate = best.getRefreshRate();
                    window.setAttributes(lp);
                }
            }
        }
    }

    /** Enforces transient system bars so accidental single swipes do not linger or pull the shade. */
    static void applyImmersive(Activity activity) {
        if (activity == null) return;
        Window window = activity.getWindow();
        if (window == null) return;
        View decor = window.getDecorView();
        if (decor == null) return;
        Runnable apply = () -> {
            if (activity.isFinishing() || activity.isDestroyed()) return;
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController controller = decor.isAttachedToWindow()
                        ? decor.getWindowInsetsController()
                        : window.getInsetsController();
                if (controller != null) {
                    controller.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                    controller.hide(WindowInsets.Type.systemBars());
                    return;
                }
            }
            decor.setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        };
        if (decor.isAttachedToWindow()) apply.run();
        else decor.post(apply);
    }

    static void showSettingsDialog(Activity host, TouchControls controls, String instanceId, Runnable onChanged) {
        String title = (instanceId == null || instanceId.isEmpty())
                ? "Controls & Performance"
                : "Controls & Performance (Instance)";
        TouchControls.Preset layout = controls != null ? controls.getPreset() : getPreset(host, instanceId);
        int opacity = controls != null ? controls.getOpacity() : getOpacity(host);
        int scalePct = Math.round((controls != null ? controls.getScale() : getScale(host)) * 100f);
        int pace = getFpsPreset(host, instanceId);
        int res = getResolutionScale(host, instanceId);
        boolean isAutoRes = isResolutionScaleAuto(host, instanceId);
        ActivityManager.MemoryInfo memInfo = new ActivityManager.MemoryInfo();
        ActivityManager am = host.getSystemService(ActivityManager.class);
        if (am != null) am.getMemoryInfo(memInfo);
        int autoMb = DeviceProfile.recommendedHeapMb(host, memInfo);
        int cfgRam = getRamMb(host, instanceId);
        String[] rows = {
                "Touch layout · " + LAYOUT_LABELS[layout.ordinal()],
                "Button opacity · " + opacity + "%",
                "Button size · " + scalePct + "%",
                "FPS profile · " + FPS_LABELS[pace],
                "Resolution scale · " + (isAutoRes ? "Auto (" + res + "%)" : res + "%"),
                "Java memory (RAM) · " + (cfgRam <= 0 ? "Auto (" + autoMb + " MB)" : cfgRam + " MB"),
                "Options · FPS counter / Double-swipe / Gamepad"
        };
        new AlertDialog.Builder(host)
                .setTitle(title)
                .setItems(rows, (d, which) -> {
                    switch (which) {
                        case 0: pickLayout(host, controls, instanceId, onChanged); break;
                        case 1: pickOpacity(host, controls, onChanged); break;
                        case 2: pickScale(host, controls, onChanged); break;
                        case 3: pickFps(host, instanceId, onChanged); break;
                        case 4: pickResolution(host, instanceId, onChanged); break;
                        case 5: pickRam(host, instanceId, onChanged); break;
                        case 6: pickToggles(host, controls, instanceId, onChanged); break;
                    }
                })
                .setPositiveButton("Done", null)
                .show();
    }

    private static void pickLayout(Activity host, TouchControls controls, String instanceId, Runnable onChanged) {
        TouchControls.Preset current = controls != null ? controls.getPreset() : getPreset(host, instanceId);
        new AlertDialog.Builder(host)
                .setTitle("Touch layout")
                .setSingleChoiceItems(LAYOUT_LABELS, current.ordinal(), (d, idx) -> {
                    TouchControls.Preset chosen = TouchControls.Preset.values()[idx];
                    setPreset(host, instanceId, chosen);
                    if (controls != null) controls.setPreset(chosen);
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", (d, w) -> showSettingsDialog(host, controls, instanceId, onChanged))
                .show();
    }

    private static void pickOpacity(Activity host, TouchControls controls, Runnable onChanged) {
        int current = controls != null ? controls.getOpacity() : getOpacity(host);
        int best = 3, bestDiff = Integer.MAX_VALUE;
        for (int i = 0; i < OPACITY_VALUES.length; i++) {
            int diff = Math.abs(OPACITY_VALUES[i] - current);
            if (diff < bestDiff) { bestDiff = diff; best = i; }
        }
        new AlertDialog.Builder(host)
                .setTitle("Button opacity")
                .setSingleChoiceItems(OPACITY_LABELS, best, (d, idx) -> {
                    int val = OPACITY_VALUES[idx];
                    setOpacity(host, val);
                    if (controls != null) controls.setOpacity(val);
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", null)
                .show();
    }

    private static void pickScale(Activity host, TouchControls controls, Runnable onChanged) {
        float current = controls != null ? controls.getScale() : getScale(host);
        int best = 2;
        float bestDiff = Float.MAX_VALUE;
        for (int i = 0; i < SCALE_VALUES.length; i++) {
            float diff = Math.abs(SCALE_VALUES[i] - current);
            if (diff < bestDiff) { bestDiff = diff; best = i; }
        }
        new AlertDialog.Builder(host)
                .setTitle("Button size")
                .setSingleChoiceItems(SCALE_LABELS, best, (d, idx) -> {
                    float val = SCALE_VALUES[idx];
                    setScale(host, val);
                    if (controls != null) controls.setScale(val);
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", null)
                .show();
    }

    private static void pickFps(Activity host, String instanceId, Runnable onChanged) {
        int current = getFpsPreset(host, instanceId);
        new AlertDialog.Builder(host)
                .setTitle("FPS profile")
                .setSingleChoiceItems(FPS_LABELS, current, (d, idx) -> {
                    setFpsPreset(host, instanceId, idx);
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", null)
                .show();
    }

    private static void pickResolution(Activity host, String instanceId, Runnable onChanged) {
        int rec = DeviceProfile.recommendedResolutionScale(host);
        String[] resLabels = {
                "Auto (" + rec + "% for display)",
                "70% (Highest FPS)",
                "85% (Balanced sharpness)",
                "100% (Native)"
        };
        boolean auto = isResolutionScaleAuto(host, instanceId);
        int current = getResolutionScale(host, instanceId);
        int idx = auto ? 0 : (current == 70 ? 1 : current == 85 ? 2 : 3);
        new AlertDialog.Builder(host)
                .setTitle("Render resolution (Java)")
                .setSingleChoiceItems(resLabels, idx, (d, which) -> {
                    setResolutionScale(host, instanceId, RES_VALUES[which]);
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", null)
                .show();
    }

    private static void pickRam(Activity host, String instanceId, Runnable onChanged) {
        ActivityManager.MemoryInfo info = new ActivityManager.MemoryInfo();
        ActivityManager am = host.getSystemService(ActivityManager.class);
        if (am != null) am.getMemoryInfo(info);
        int autoMb = DeviceProfile.recommendedHeapMb(host, info);
        int maxSafe = DeviceProfile.maxSafeHeapMb(info);
        int cfg = getRamMb(host, instanceId);
        java.util.List<Integer> values = new java.util.ArrayList<>();
        java.util.List<String> labels = new java.util.ArrayList<>();
        values.add(0);
        labels.add("Auto (" + autoMb + " MB recommended)");
        int selected = 0;
        for (int preset : RAM_PRESETS) {
            if (preset <= 0 || preset > maxSafe) continue;
            if (cfg == preset) selected = values.size();
            values.add(preset);
            labels.add(preset + " MB");
        }
        long totalMb = info.totalMem / (1024L * 1024L);
        String title = "Java memory · " + totalMb + " MB RAM · " + DeviceProfile.gpuSummary(host);
        new AlertDialog.Builder(host)
                .setTitle(title)
                .setSingleChoiceItems(labels.toArray(new String[0]), selected, (d, which) -> {
                    setRamMb(host, instanceId, values.get(which));
                    if (onChanged != null) onChanged.run();
                    d.dismiss();
                })
                .setNegativeButton("Back", null)
                .show();
    }

    private static void pickToggles(Activity host, TouchControls controls, String instanceId, Runnable onChanged) {
        SharedPreferences p = prefs(host);
        boolean[] flags = {
                isFpsShown(host),
                p.getBoolean("ram", false),
                isDoubleSwipeGuard(host),
                isGamepadAutoHide(host)
        };
        new AlertDialog.Builder(host)
                .setTitle("Phone & HUD options")
                .setMultiChoiceItems(new String[]{
                        "Show FPS counter (Java + Horizon)",
                        "Show game memory (PSS)",
                        "Double-swipe notification & exit guard",
                        "Auto-hide touch UI when gamepad connected"
                }, flags, (d, which, checked) -> {
                    String key = which == 0 ? "fps" : which == 1 ? "ram" : which == 2 ? "double_swipe" : "gamepad_hide";
                    p.edit().putBoolean(key, checked).apply();
                    if (controls != null) controls.invalidate();
                    if (onChanged != null) onChanged.run();
                })
                .setPositiveButton("Done", null)
                .show();
    }
}
