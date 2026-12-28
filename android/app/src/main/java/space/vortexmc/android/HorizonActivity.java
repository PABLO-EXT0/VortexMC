package space.vortexmc.android;

import android.app.NativeActivity;
import android.os.Bundle;
import android.view.View;
import android.view.MotionEvent;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.widget.FrameLayout;

/** Native world and menus stay in Starling. Both engines share Vortex's touch layout. */
public final class HorizonActivity extends NativeActivity {
    static { System.loadLibrary("horizon_android"); }
    private static native boolean playing();
    private static native long presentedFrames();
    private static native void frameLimit(int fps);
    private static native void input(int kind, double x, double y, int action);
    private TouchControls controls;
    private View look;
    private GameMonitor monitor;
    private float x, y;
    private final Runnable sync = new Runnable() {
        @Override public void run() {
            if (isFinishing() || isDestroyed()) return;
            boolean active = playing();
            controls.setVisible(active || controls.isEditorEnabled());
            look.setVisibility(active ? View.VISIBLE : View.GONE);
            getWindow().getDecorView().postDelayed(this, 100);
        }
    };

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        look = new View(this);
        look.setVisibility(View.GONE);
        look.setOnTouchListener((v,e) -> {
            if (e.getActionMasked() == MotionEvent.ACTION_MOVE && !controls.isEditorEnabled())
                input(0, e.getX()-x, e.getY()-y, 2);
            x = e.getX();
            y = e.getY();
            return true;
        });
        addContentView(look, new FrameLayout.LayoutParams(-1,-1));
        controls = new TouchControls(this, HorizonActivity::input);
        controls.setVisible(false);
        addContentView(controls, new FrameLayout.LayoutParams(-1,-1));
        controls.setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets safe = insets.getInsetsIgnoringVisibility(WindowInsets.Type.displayCutout());
            int gap = (int)(getResources().getDisplayMetrics().density * 24);
            controls.setSafeInsets(Math.max(safe.left,gap), safe.top, Math.max(safe.right,gap), safe.bottom);
            return insets;
        });
        monitor = new GameMonitor(this, HorizonActivity::presentedFrames, HorizonActivity::frameLimit, controls);
        monitor.start();
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        View decor = getWindow().getDecorView();
        if (focused && decor.isAttachedToWindow() && decor.getWindowInsetsController() != null)
            decor.getWindowInsetsController().hide(WindowInsets.Type.systemBars());
    }

    @Override protected void onResume() {
        super.onResume();
        getWindow().getDecorView().post(sync);
    }
    @Override protected void onPause() {
        getWindow().getDecorView().removeCallbacks(sync);
        controls.releaseAll();
        super.onPause();
    }
    @Override protected void onDestroy() {
        monitor.close();
        super.onDestroy();
    }
}
