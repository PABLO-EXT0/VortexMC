package space.vortexmc.android;

import android.app.NativeActivity;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;
import android.view.Gravity;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.FrameLayout;
import android.widget.TextView;
import android.widget.Toast;

/** Hosts the Horizon native engine alongside the Vortex monitor pill, IME toggle, and guardrails. */
public final class HorizonActivity extends NativeActivity {
    static { System.loadLibrary("horizon_android"); }
    private static native boolean playing();
    private static native long presentedFrames();
    private static native void frameLimit(int fps);
    private static native void setFpsVisible(boolean visible);
    private static native void setTouchSuppressed(boolean suppressed);
    private static native void input(int kind, double x, double y, int action);
    @SuppressWarnings("unused")
    private native void nativeDocumentResult(int requestCode, int resultCode, String uri);

    private GameMonitor monitor;
    private TextView keyboardBtn;
    private String instanceId;
    private SurfaceHolder activeHolder;
    private int lastSurfaceFps = -1;
    private long lastBackMs;

    private final Runnable sync = new Runnable() {
        @Override public void run() {
            if (isFinishing() || isDestroyed()) return;
            try {
                setFpsVisible(GameSettings.isFpsShown(HorizonActivity.this));
                setTouchSuppressed(GameSettings.isGamepadAutoHide(HorizonActivity.this)
                        && GameSettings.hasGamepad());
            } catch (UnsatisfiedLinkError ignored) { }
            applySurfaceFrameRate(false);
            if (monitor != null) monitor.bringToFront();
            if (keyboardBtn != null) keyboardBtn.bringToFront();
            getWindow().getDecorView().postDelayed(this, 500);
        }
    };

    private void applySurfaceFrameRate(boolean force) {
        if (Build.VERSION.SDK_INT < 31 || activeHolder == null) return;
        Surface surface = activeHolder.getSurface();
        if (surface == null || !surface.isValid()) return;
        int target = GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0);
        int normalized = target > 0 ? target : 0;
        if (!force && normalized == lastSurfaceFps) return;
        lastSurfaceFps = normalized;
        if (normalized <= 0) {
            surface.setFrameRate(0f,
                    Surface.FRAME_RATE_COMPATIBILITY_DEFAULT, Surface.CHANGE_FRAME_RATE_ALWAYS);
        } else {
            surface.setFrameRate((float) normalized,
                    Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, Surface.CHANGE_FRAME_RATE_ALWAYS);
        }
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        super.surfaceCreated(holder);
        activeHolder = holder;
        applySurfaceFrameRate(true);
    }

    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        super.surfaceChanged(holder, format, width, height);
        activeHolder = holder;
        applySurfaceFrameRate(true);
    }

    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        if (activeHolder == holder) activeHolder = null;
        super.surfaceDestroyed(holder);
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        GameSettings.applyImmersive(this);
        instanceId = getIntent() != null ? getIntent().getStringExtra("instanceId") : null;
        GameSettings.applyRefreshRate(this, GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0));
        addKeyboardButton();
        monitor = new GameMonitor(this, HorizonActivity::presentedFrames, HorizonActivity::frameLimit,
                null, instanceId, () -> {
                    finishAndRemoveTask();
                    Process.killProcess(Process.myPid());
                });
        monitor.start();
    }

    private void addKeyboardButton() {
        float dp = getResources().getDisplayMetrics().density;
        int padH = Math.round(10 * dp);
        int padV = Math.round(5 * dp);
        keyboardBtn = new TextView(this);
        keyboardBtn.setText("⌨");
        keyboardBtn.setTextSize(14);
        keyboardBtn.setTextColor(0xfff4efe6);
        android.graphics.drawable.GradientDrawable bg = new android.graphics.drawable.GradientDrawable();
        bg.setCornerRadius(16 * dp);
        bg.setColor(0xc81d1a26);
        bg.setStroke(Math.round(1 * dp), 0x33ffffff);
        keyboardBtn.setBackground(bg);
        keyboardBtn.setPadding(padH, padV, padH, padV);
        keyboardBtn.setElevation(24 * dp);
        keyboardBtn.setContentDescription("Toggle soft keyboard");
        keyboardBtn.setOnClickListener(v -> toggleKeyboard());
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP | Gravity.START);
        params.setMargins(Math.round(12 * dp), Math.round(10 * dp), 0, 0);
        addContentView(keyboardBtn, params);
        keyboardBtn.setOnApplyWindowInsetsListener((v, insets) -> {
            int safeLeft;
            int safeTop;
            if (Build.VERSION.SDK_INT >= 30) {
                Insets safe = insets.getInsetsIgnoringVisibility(WindowInsets.Type.displayCutout());
                safeLeft = safe.left;
                safeTop = safe.top;
            } else {
                android.view.DisplayCutout cutout = insets.getDisplayCutout();
                safeLeft = cutout != null ? cutout.getSafeInsetLeft() : 0;
                safeTop = cutout != null ? cutout.getSafeInsetTop() : 0;
            }
            FrameLayout.LayoutParams lp = (FrameLayout.LayoutParams) v.getLayoutParams();
            lp.leftMargin = Math.max(Math.round(12 * dp), safeLeft + Math.round(6 * dp));
            lp.topMargin = Math.max(Math.round(10 * dp), safeTop + Math.round(6 * dp));
            v.setLayoutParams(lp);
            return insets;
        });
        keyboardBtn.requestApplyInsets();
        keyboardBtn.bringToFront();
    }

    private void toggleKeyboard() {
        View content = findViewById(android.R.id.content);
        android.widget.EditText imeEdit = null;
        if (content instanceof ViewGroup) {
            ViewGroup vg = (ViewGroup) content;
            for (int i = 0; i < vg.getChildCount(); i++) {
                View child = vg.getChildAt(i);
                if (child instanceof android.widget.EditText) {
                    imeEdit = (android.widget.EditText) child;
                    break;
                }
            }
        }
        InputMethodManager imm = getSystemService(InputMethodManager.class);
        if (imeEdit != null) {
            imeEdit.setFocusable(true);
            imeEdit.setFocusableInTouchMode(true);
            imeEdit.requestFocus();
            if (imm != null) {
                imm.restartInput(imeEdit);
                imm.showSoftInput(imeEdit, InputMethodManager.SHOW_IMPLICIT);
            }
            return;
        }
        View decor = getWindow().getDecorView();
        decor.setFocusableInTouchMode(true);
        decor.requestFocus();
        if (imm != null) {
            imm.toggleSoftInput(InputMethodManager.SHOW_FORCED, 0);
        }
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) GameSettings.applyImmersive(this);
    }

    @Override protected void onResume() {
        super.onResume();
        GameSettings.applyImmersive(this);
        GameSettings.applyRefreshRate(this, GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0));
        if (monitor != null) monitor.bringToFront();
        if (keyboardBtn != null) keyboardBtn.bringToFront();
        getWindow().getDecorView().post(sync);
    }

    @Override protected void onPause() {
        getWindow().getDecorView().removeCallbacks(sync);
        super.onPause();
    }

    @Override public void onBackPressed() {
        if (GameSettings.isDoubleSwipeGuard(this)) {
            long now = SystemClock.uptimeMillis();
            if (now - lastBackMs > 2000L) {
                lastBackMs = now;
                Toast.makeText(this, "Swipe or press Back again to leave Horizon", Toast.LENGTH_SHORT).show();
                return;
            }
        }
        super.onBackPressed();
    }

    @Override protected void onDestroy() {
        if (monitor != null) monitor.close();
        super.onDestroy();
        if (isFinishing()) {
            Process.killProcess(Process.myPid());
        }
    }
}
