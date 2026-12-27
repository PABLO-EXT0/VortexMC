package space.vortexmc.android;

import android.app.Activity;
import android.app.ActivityManager;
import android.content.Context;
import android.content.Intent;
import android.os.*;
import android.view.*;

import java.io.File;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.*;

/** One HotSpot lifetime per private game process. Never place credentials in an Intent. */
public final class JavaGameActivity extends Activity implements SurfaceHolder.Callback {
    private static native void attachSurface(Surface surface);
    static native void input(int type, double x, double y, int action);
    private boolean started;

    static Intent request(Context context, MinecraftSession session, File home,
                          MinecraftFiles.Installation files, boolean fabric, boolean x86) throws Exception {
        Objects.requireNonNull(session);
        File runtime = new File(context.getFilesDir(), "runtime");
        File javaHome = new File(runtime, "java21-" + (x86 ? JavaSetup.X86_SHA : JavaSetup.SHA));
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
        if (fabric) paths.add(FabricLibraries.classPath(new File(runtime, "libraries")).substring(1));
        for (File lib : files.libraries) paths.add(lib.getAbsolutePath());
        paths.add(files.client.getAbsolutePath());
        String cp = String.join(":", paths);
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
                    fabric ? "net.fabricmc.loader.impl.launch.knot.KnotClient" : "net.minecraft.client.main.Main",
                    "--version", MinecraftFiles.VERSION, "--versionType", "release", "--gameDir", home.getPath(),
                    "--assetsDir", files.assets.getPath(), "--assetIndex", files.assetIndex,
                    "--username", session.name, "--uuid", session.uuid, "--userType", "msa",
                    "--accessToken", session.offlineOnly() ? "" : session.token});
                reply.writeStringArray(session.offlineOnly()
                    ? new String[]{"--disableMultiplayer", "--disableChat"}
                    : new String[]{"--xuid", session.xuid, "--clientId", session.clientId});
                return true;
            }
        };
        Bundle request = new Bundle();
        request.putBinder("ticket", ticket);
        return new Intent(context, JavaGameActivity.class).putExtras(request);
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        if (state != null) { finish(); return; }
        System.loadLibrary("vortex_jvm");
        System.loadLibrary("pojavexec");
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        getWindow().getInsetsController().hide(WindowInsets.Type.systemBars());
        SurfaceView view = new SurfaceView(this);
        view.getHolder().addCallback(this);
        view.setOnTouchListener((v,e) -> {
            input(0, e.getX(), e.getY(), 0);
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN: input(1,0,0,1); break;
                case MotionEvent.ACTION_CANCEL:
                case MotionEvent.ACTION_UP: input(1,0,0,0); break;
            }
            return true;
        });
        setContentView(view);
    }

    @Override public void onBackPressed() {
        input(2,256,0,1);
        input(2,256,0,0);
    }
    @Override public void surfaceCreated(SurfaceHolder h) { attachSurface(h.getSurface()); }
    @Override public void surfaceDestroyed(SurfaceHolder h) { attachSurface(null); }
    @Override public void surfaceChanged(SurfaceHolder h, int format, int width, int height) {
        if (started || width <= 0 || height <= 0) return;
        started = true;
        new Thread(() -> {
            int result;
            try { result = play(width, height) == 0 ? RESULT_OK : RESULT_CANCELED; }
            catch (Exception | LinkageError failure) { result = RESULT_CANCELED; }
            final int status = result;
            runOnUiThread(() -> { setResult(status); finish(); });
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
        ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();
        getSystemService(ActivityManager.class).getMemoryInfo(memory);
        long heap = Math.min(2048, (memory.availMem - memory.threshold) / (2L << 20));
        if (memory.lowMemory || heap < 512) return -2;
        String libs = getApplicationInfo().nativeLibraryDir;
        List<String> args = new ArrayList<>(Arrays.asList("-Xms128m", "-Xmx" + heap + "m",
            "-Djava.awt.headless=true", "-Djava.io.tmpdir=" + getCacheDir(), "-Duser.home=" + spec[1],
            "-Dorg.lwjgl.system.allocator=system", "-Djava.library.path=" + libs,
            "-Dorg.lwjgl.librarypath=" + libs, "-Dorg.lwjgl.opengl.libname=" + libs + "/libmobileglues.so",
            "-Dorg.lwjgl.openal.libname=" + libs + "/libopenal.so", "-Dglfwstub.initEgl=false",
            "-Dglfwstub.windowWidth=" + width, "-Dglfwstub.windowHeight=" + height, "-cp", spec[2]));
        args.addAll(Arrays.asList(spec).subList(3, spec.length));
        Collections.addAll(args, "--width", Integer.toString(width), "--height", Integer.toString(height));
        return JavaRuntimeService.launch(spec[0], args.toArray(new String[0]), null, spec[1], libs);
    }

    @Override protected void onDestroy() {
        super.onDestroy();
        if (isFinishing()) android.os.Process.killProcess(android.os.Process.myPid());
    }
}
