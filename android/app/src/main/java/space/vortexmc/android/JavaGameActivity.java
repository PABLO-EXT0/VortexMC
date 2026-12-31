package space.vortexmc.android;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.Context;
import android.content.Intent;
import android.os.*;
import android.util.Log;
import android.view.*;

import java.io.File;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.*;

/** One HotSpot lifetime per private game process. Never place credentials in an Intent. */
public final class JavaGameActivity extends Activity implements SurfaceHolder.Callback {
    private static final String TAG = "VortexJavaGame";
    private static native void attachSurface(Surface surface);
    static native void input(int type, double x, double y, int action);
    static native long presentedFrames();
    static native void frameLimit(int fps);
    private GameMonitor monitor;
    private TouchControls controls;
    private View keyboard;
    private boolean mouseDown, looking;
    private float lastX, lastY;
    private double lookX, lookY;
    private final Runnable checkGrab = new Runnable() {
        @Override public void run() {
            if (!nativeLoaded || controls == null || isFinishing()) return;
            boolean active=grabbed();
            controls.setVisible(controls.isEditorEnabled() || active);
            if (keyboard!=null) keyboard.setVisibility(!active && !controls.isEditorEnabled()
                    && presentedFrames()>0 ? View.VISIBLE : View.GONE);
            controls.postDelayed(this, 100);
        }
    };
    static native boolean grabbed();
    private boolean started;
    private boolean nativeLoaded;
    private View.OnAttachStateChangeListener decorAttachListener;
    private String instanceId;
    private long lastBackMs;

    static Intent request(Context context, MinecraftSession session, File home,
                          MinecraftFiles.Installation files, JavaSetup.PreparedRuntime runtime,
                          String versionId, String instanceId, String serverAddress) throws Exception {
        Objects.requireNonNull(session);
        Objects.requireNonNull(runtime);
        String mcVersion = (versionId == null || versionId.trim().isEmpty())
                ? (files.versionId != null && !files.versionId.trim().isEmpty() ? files.versionId.trim() : MinecraftFiles.VERSION)
                : versionId.trim();
        File runtimeRoot = new File(context.getFilesDir(), "runtime");
        File javaHome = runtime.javaHome;
        String mainClass = (runtime.mainClass != null && !runtime.mainClass.isEmpty())
                ? runtime.mainClass
                : (files.mainClass != null && !files.mainClass.isEmpty()
                        ? files.mainClass
                        : "net.minecraft.client.main.Main");
        File bindings = new File(context.getCodeCacheDir(), "bindings");
        Files.createDirectories(bindings.toPath());
        List<String> paths = new ArrayList<>();
        for (String jar : Objects.requireNonNull(context.getAssets().list("bindings"))) {
            if (!jar.endsWith(".jar")) continue;
            File dest = new File(bindings, jar);
            try (InputStream in = context.getAssets().open("bindings/" + jar)) {
                Files.copy(in, dest.toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            paths.add(dest.getAbsolutePath());
        }
        if (paths.isEmpty()) throw new IllegalStateException("Android graphics bindings are missing.");
        if (runtime.loaderProfile != null) {
            String loaderCp = FabricLibraries.classPath(new File(runtimeRoot, "libraries"), runtime.loaderProfile);
            if (loaderCp != null && !loaderCp.isEmpty()) {
                paths.add(loaderCp.startsWith(":") ? loaderCp.substring(1) : loaderCp);
            }
        }
        for (File lib : files.libraries) {
            if (runtime.loaderProfile == null || !FabricLibraries.overrides(lib, runtime.loaderProfile)) {
                paths.add(lib.getAbsolutePath());
            }
        }
        paths.add(files.client.getAbsolutePath());
        String cp = String.join(":", paths);
        boolean atLeast1164 = isVersionAtLeast(mcVersion, 1, 16, 4);
        boolean atLeast120 = isVersionAtLeast(mcVersion, 1, 20, 0);
        // A single-use capability, consumed by the same app UID in the game process.
        Binder ticket = new Binder() {
            private boolean used;
            @Override protected synchronized boolean onTransact(int code, Parcel data, Parcel reply, int flags) {
                if (code != FIRST_CALL_TRANSACTION || used || reply == null ||
                        Binder.getCallingUid() != android.os.Process.myUid()) return false;
                used = true;
                if (session != MinecraftSession.forPlay()) return false;
                if (session.offlineOnly() && !MinecraftSession.canPlayOffline(session)) return false;
                reply.writeStringArray(new String[]{javaHome.getPath(), home.getPath(), cp,
                    mainClass,
                    "--version", mcVersion, "--versionType", "release", "--gameDir", home.getPath(),
                    "--assetsDir", files.assets.getPath(), "--assetIndex", files.assetIndex,
                    "--username", session.name, "--uuid", session.uuid, "--userType", "msa",
                    "--accessToken", session.offlineOnly() ? "" : session.token});
                List<String> extra = new ArrayList<>();
                if (session.offlineOnly()) {
                    if (atLeast1164) {
                        Collections.addAll(extra, "--disableMultiplayer", "--disableChat");
                    }
                } else {
                    Collections.addAll(extra, "--xuid", session.xuid, "--clientId", session.clientId);
                    if (serverAddress != null && !serverAddress.trim().isEmpty()) {
                        if (atLeast120) {
                            Collections.addAll(extra, "--quickPlayMultiplayer", serverAddress.trim());
                        } else {
                            appendLegacyServerArgs(extra, serverAddress.trim());
                        }
                    }
                }
                reply.writeStringArray(extra.toArray(new String[0]));
                return true;
            }
        };
        Bundle request = new Bundle();
        request.putBinder("ticket", ticket);
        if (instanceId != null) request.putString("instanceId", instanceId);
        return new Intent(context, JavaGameActivity.class).putExtras(request);
    }

    private static boolean isVersionAtLeast(String version, int targetMajor, int targetMinor, int targetPatch) {
        if (version == null || version.trim().isEmpty()) return true;
        java.util.regex.Matcher m = java.util.regex.Pattern.compile("^(\\d+)\\.(\\d+)(?:\\.(\\d+))?").matcher(version.trim());
        if (!m.find()) {
            // Treat snapshots (e.g. 25w14a) and non-1.x modern IDs as modern.
            return true;
        }
        int major = Integer.parseInt(m.group(1));
        int minor = Integer.parseInt(m.group(2));
        int patch = m.group(3) != null ? Integer.parseInt(m.group(3)) : 0;
        if (major != targetMajor) return major > targetMajor;
        if (minor != targetMinor) return minor > targetMinor;
        return patch >= targetPatch;
    }

    private static void appendLegacyServerArgs(List<String> args, String rawAddr) {
        String addr = rawAddr.trim();
        String host = addr;
        String port = null;
        if (addr.startsWith("[")) {
            int close = addr.indexOf(']');
            if (close > 1) {
                host = addr.substring(1, close);
                if (close + 1 < addr.length() && addr.charAt(close + 1) == ':') {
                    port = addr.substring(close + 2).trim();
                }
            }
        } else {
            int colon = addr.lastIndexOf(':');
            if (colon > 0 && addr.indexOf(':') == colon) {
                host = addr.substring(0, colon).trim();
                port = addr.substring(colon + 1).trim();
            }
        }
        Collections.addAll(args, "--server", host);
        if (port != null && !port.isEmpty()) {
            Collections.addAll(args, "--port", port);
        }
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) { finish(); return; }
        instanceId = getIntent() != null ? getIntent().getStringExtra("instanceId") : null;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        GameSettings.applyRefreshRate(this, GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0));
        SurfaceView view = new SurfaceView(this);
        view.getHolder().addCallback(this);
        view.setOnTouchListener(this::touchSurface);
        setContentView(view);
        View decor = getWindow().getDecorView();
        decorAttachListener = new View.OnAttachStateChangeListener() {
            @Override public void onViewAttachedToWindow(View v) { applyImmersiveMode(); }
            @Override public void onViewDetachedFromWindow(View v) { }
        };
        decor.addOnAttachStateChangeListener(decorAttachListener);
        applyImmersiveMode();
    }

    private void addKeyboard() {
        android.widget.ImageButton button=new android.widget.ImageButton(this);
        button.setImageResource(android.R.drawable.ic_menu_edit);
        button.setContentDescription("Type into game");
        button.setBackgroundColor(0x99201728);
        button.setVisibility(View.GONE);
        int dp=Math.round(44*getResources().getDisplayMetrics().density);
        android.widget.FrameLayout.LayoutParams layout=new android.widget.FrameLayout.LayoutParams(
                dp,dp,Gravity.TOP|Gravity.START);
        layout.setMargins(dp,dp/4,dp,0);
        keyboard=button;
        button.setOnClickListener(v -> {
            if (grabbed()) return;
            android.widget.EditText field=new android.widget.EditText(this);
            field.setSingleLine(true);
            field.setHint("Select a text field in the game first");
            field.setSaveEnabled(false);
            field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
            field.setFilters(new android.text.InputFilter[]{new android.text.InputFilter.LengthFilter(128)});
            field.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_EXTRACT_UI
                    | android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING);
            android.app.AlertDialog dialog=new android.app.AlertDialog.Builder(this)
                    .setTitle("Type into game").setView(field)
                    .setNegativeButton("Cancel",null)
                    .setNeutralButton("Backspace",(d,buttonId)->{
                        if (!grabbed()) { input(2,259,0,1); input(2,259,0,0); }
                    })
                    .setPositiveButton("Insert",(d,buttonId)->{
                        if (!grabbed()) field.getText().toString().codePoints()
                                .filter(cp->!Character.isISOControl(cp) && (cp<0xd800 || cp>0xdfff))
                                .forEach(cp->input(3,cp,0,0));
                    }).create();
            dialog.setOnShowListener(d->{
                field.requestFocus();
                field.post(()->getSystemService(android.view.inputmethod.InputMethodManager.class)
                        .showSoftInput(field,android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT));
            });
            dialog.show();
        });
        addContentView(button,layout);
    }

    private boolean touchSurface(View view, MotionEvent e) {
        if (!nativeLoaded || (controls != null && controls.isEditorEnabled())) return true;
        float x = e.getX(), y = e.getY();
        int action = e.getActionMasked();
        if (action == MotionEvent.ACTION_DOWN) {
            looking = grabbed();
            lastX = x;
            lastY = y;
            if (!looking) {
                input(0, x, y, 0);
                input(1, 0, 0, 1);
                mouseDown = true;
            }
        } else if (action == MotionEvent.ACTION_MOVE) {
            if (looking && grabbed()) {
                lookX += x - lastX;
                lookY += y - lastY;
                input(0, lookX, lookY, 0);
            } else if (mouseDown) input(0, x, y, 0);
            lastX = x;
            lastY = y;
        } else if (action == MotionEvent.ACTION_CANCEL || action == MotionEvent.ACTION_UP) {
            releasePointer();
        }
        return true;
    }

    private void releasePointer() {
        if (mouseDown) input(1, 0, 0, 0);
        mouseDown = looking = false;
    }

    @Override protected void onPause() {
        releasePointer();
        if (controls != null) {
            controls.removeCallbacks(checkGrab);
            controls.releaseAll();
        }
        super.onPause();
    }

    private void applyImmersiveMode() {
        GameSettings.applyImmersive(this);
    }

    @Override protected void onResume() {
        super.onResume();
        if (controls != null) {
            controls.removeCallbacks(checkGrab);
            controls.post(checkGrab);
        }
        applyImmersiveMode();
        GameSettings.applyRefreshRate(this, GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0));
    }

    @Override public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) applyImmersiveMode();
    }

    @Override public void onBackPressed() {
        if (GameSettings.isDoubleSwipeGuard(this)) {
            long now = SystemClock.uptimeMillis();
            if (now - lastBackMs > 2000L) {
                lastBackMs = now;
                android.widget.Toast.makeText(this, "Swipe or press Back again to pause / exit",
                        android.widget.Toast.LENGTH_SHORT).show();
                return;
            }
        }
        if (!nativeLoaded) { quitToLauncher(0, null); return; }
        input(2,256,0,1);
        input(2,256,0,0);
    }

    private void quitToLauncher() {
        quitToLauncher(0, null);
    }

    private void quitToLauncher(int status, String gameHomePath) {
        try {
            org.json.JSONObject out = new org.json.JSONObject()
                    .put("clean", status == 0)
                    .put("code", status);
            if (gameHomePath != null) {
                File logFile = new File(gameHomePath, "logs/latest.log");
                if (logFile.isFile() && logFile.length() > 0) {
                    List<String> lines = Files.readAllLines(logFile.toPath());
                    int start = Math.max(0, lines.size() - 40);
                    out.put("log", String.join("\n", lines.subList(start, lines.size())));
                }
            }
            Files.write(new File(getFilesDir(), "java-exit.json").toPath(),
                    out.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Exception ignored) { }
        finishAndRemoveTask();
        android.os.Process.killProcess(android.os.Process.myPid());
    }
    @Override public void surfaceCreated(SurfaceHolder h) {
        try {
            if (!nativeLoaded) {
                System.loadLibrary("vortex_jvm");
                System.loadLibrary("pojavexec");
                nativeLoaded = true;
            }
            attachSurface(h.getSurface());
            if (Build.VERSION.SDK_INT >= 31) {
                int fps = GameMonitor.target(GameSettings.getFpsPreset(this, instanceId), 0);
                if (fps > 0) {
                    h.getSurface().setFrameRate((float) fps,
                            Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE, Surface.CHANGE_FRAME_RATE_ALWAYS);
                } else {
                    h.getSurface().setFrameRate(0f,
                            Surface.FRAME_RATE_COMPATIBILITY_DEFAULT, Surface.CHANGE_FRAME_RATE_ALWAYS);
                }
            }
            if (monitor == null) {
                controls = new TouchControls(this, (type, x, y, action) -> {
                    if (type == 0 && action == 2) {
                        lookX += x;
                        lookY += y;
                        input(0, lookX, lookY, 0);
                    } else input(type, x, y, action);
                });
                controls.setPreset(GameSettings.getPreset(this, instanceId));
                controls.setVisible(false);
                addContentView(controls, new android.widget.FrameLayout.LayoutParams(-1, -1));
                controls.setOnApplyWindowInsetsListener((v, insets) -> {
                    int left;
                    int top;
                    int right;
                    int bottom;
                    if (Build.VERSION.SDK_INT >= 30) {
                        android.graphics.Insets safe = insets.getInsetsIgnoringVisibility(android.view.WindowInsets.Type.displayCutout());
                        left = safe.left;
                        top = safe.top;
                        right = safe.right;
                        bottom = safe.bottom;
                    } else {
                        android.view.DisplayCutout cutout = insets.getDisplayCutout();
                        left = cutout != null ? cutout.getSafeInsetLeft() : 0;
                        top = cutout != null ? cutout.getSafeInsetTop() : 0;
                        right = cutout != null ? cutout.getSafeInsetRight() : 0;
                        bottom = cutout != null ? cutout.getSafeInsetBottom() : 0;
                    }
                    int gap = (int)(getResources().getDisplayMetrics().density * 24);
                    controls.setSafeInsets(Math.max(left, gap), top, Math.max(right, gap), bottom);
                    return insets;
                });
                controls.requestApplyInsets();
                getWindow().getDecorView().post(checkGrab);
                monitor = new GameMonitor(this, JavaGameActivity::presentedFrames,
                        JavaGameActivity::frameLimit, controls, instanceId, this::quitToLauncher);
                monitor.start();
                addKeyboard();
            }
        } catch (LinkageError failure) {
            // Keep logs useful without ever logging the launch arguments or account data.
            Log.e(TAG, "Unable to initialize the Java game runtime (" + failure.getClass().getSimpleName() + ").");
            setResult(RESULT_CANCELED);
            finish();
        }
    }
    @Override public void surfaceDestroyed(SurfaceHolder h) {
        if (nativeLoaded) attachSurface(null);
    }
    private volatile String launchedHomePath;

    @Override public void surfaceChanged(SurfaceHolder h, int format, int width, int height) {
        if (!nativeLoaded || started || width <= 0 || height <= 0 || isFinishing()) return;
        started = true;
        new Thread(() -> {
            int result;
            try { result = play(width, height); }
            catch (Exception | LinkageError failure) {
                Log.e(TAG, "Java game launch failed (" + failure.getClass().getSimpleName() + ").");
                result = -3;
            }
            if (result == 0 && presentedFrames() == 0) {
                Log.w(TAG, "Java exited before the first successful frame swap.");
                result = -4;
            }
            final int status = result;
            if (status != 0) Log.w(TAG, "Java process returned code " + status);
            runOnUiThread(() -> {
                setResult(status == 0 ? RESULT_OK : RESULT_CANCELED,
                        new Intent().putExtra("javaExit", status));
                quitToLauncher(status, launchedHomePath);
            });
        }, "vortex-game").start();
    }

    private int play(int width, int height) throws Exception {
        Parcel data = Parcel.obtain(), reply = Parcel.obtain();
        String[] spec;
        try {
            IBinder ticket = getIntent().getExtras().getBinder("ticket");
            if (!ticket.transact(IBinder.FIRST_CALL_TRANSACTION, data, reply, 0)) return -1;
            spec = reply.createStringArray();
            String[] options = reply.createStringArray();
            int offset = spec.length;
            spec = Arrays.copyOf(spec, offset + options.length);
            System.arraycopy(options, 0, spec, offset, options.length);
        } finally { data.recycle(); reply.recycle(); }
        launchedHomePath = spec[1];
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        getSystemService(ActivityManager.class).getMemoryInfo(memory);
        int heap = GameSettings.resolveRamMb(this, instanceId, memory);
        if (heap < 384) return -2;
        File gameHome = new File(spec[1]);
        DeviceProfile.writeMobileGluesDefaults(this, gameHome);
        Log.i(TAG, "Launching JVM heap=" + heap + "MB gpu=" + DeviceProfile.gpuSummary(this)
                + " scale=" + GameSettings.getResolutionScale(this, instanceId) + "%");
        int resScale = GameSettings.getResolutionScale(this, instanceId);
        int rw = resScale == 100 ? width : Math.max(640, (width * resScale / 100) & ~1);
        int rh = resScale == 100 ? height : Math.max(360, (height * resScale / 100) & ~1);
        String libs = getApplicationInfo().nativeLibraryDir;
        List<String> args = new ArrayList<>(Arrays.asList("-Xms" + Math.min(heap, 512) + "m", "-Xmx" + heap + "m",
            "-Djava.awt.headless=true", "-Djava.io.tmpdir=" + getCacheDir(), "-Duser.home=" + spec[1],
            "-Dorg.lwjgl.system.allocator=system", "-Djava.library.path=" + libs,
            "-Dorg.lwjgl.librarypath=" + libs, "-Dorg.lwjgl.opengl.libname=" + libs + "/libmobileglues.so",
            "-Dorg.lwjgl.openal.libname=" + libs + "/libopenal.so", "-Dglfwstub.initEgl=false",
            "-Dglfwstub.windowWidth=" + rw, "-Dglfwstub.windowHeight=" + rh, "-cp", spec[2]));
        args.addAll(Arrays.asList(spec).subList(3, spec.length));
        Collections.addAll(args, "--width", Integer.toString(rw), "--height", Integer.toString(rh));
        return JavaRuntimeService.launch(spec[0], args.toArray(new String[0]), null, spec[1], libs);
    }

    @Override protected void onDestroy() {
        if (controls != null) {
            getWindow().getDecorView().removeCallbacks(checkGrab);
            controls.removeCallbacks(checkGrab);
            controls.releaseAll();
        }
        if (monitor != null) monitor.close();
        if (decorAttachListener != null && getWindow() != null)
            getWindow().getDecorView().removeOnAttachStateChangeListener(decorAttachListener);
        super.onDestroy();
        if (isFinishing()) android.os.Process.killProcess(android.os.Process.myPid());
    }
}
