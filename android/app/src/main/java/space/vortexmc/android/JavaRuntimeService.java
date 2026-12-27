package space.vortexmc.android;

import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.IBinder;
import android.os.ResultReceiver;
import android.util.Log;

import java.io.File;
import java.nio.file.Files;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Runs a Java 21 runtime smoke check in a separate Android process. */
public final class JavaRuntimeService extends Service {
    public static final int RESULT_OK = 1;
    public static final int RESULT_ERROR = 2;
    public static final String EXTRA_RECEIVER = "space.vortexmc.android.extra.JAVA_RESULT";
    private static final String TAG = "VortexJavaRuntime";
    private static final String RUNTIME_SHA = "x86_64".equals(android.os.Build.SUPPORTED_ABIS[0]) ? JavaSetup.X86_SHA : JavaSetup.SHA;
    private static final ExecutorService EXECUTOR = Executors.newSingleThreadExecutor(r -> {
        Thread thread = new Thread(r, "vortex-java-smoke");
        thread.setDaemon(true);
        return thread;
    });



    /** Build an explicit smoke-test request; the service always resolves the pinned prepared runtime itself. */
    public static Intent smokeIntent(Context context, ResultReceiver receiver, boolean fabric) {
        if (receiver == null) throw new IllegalArgumentException("A result receiver is required");
        return new Intent(context, JavaRuntimeService.class).putExtra(EXTRA_RECEIVER, receiver).putExtra("fabric", fabric);
    }

    @Override public IBinder onBind(Intent intent) { return null; }

    @Override public int onStartCommand(Intent intent, int flags, int startId) {
        ResultReceiver receiver = intent == null ? null : intent.getParcelableExtra(EXTRA_RECEIVER);
        if (receiver == null) {
            stopSelfResult(startId);
            return START_NOT_STICKY;
        }
        EXECUTOR.execute(() -> {
            int code = RESULT_ERROR;
            int exitCode = -1;
            String message;
            try {
                File runtime = new File(new File(getFilesDir(), "runtime"), "java21-" + RUNTIME_SHA);
                validateRuntime(runtime);
                System.loadLibrary("vortex_jvm");
                boolean fabric = intent.getBooleanExtra("fabric", false);
                File classes = new File(getCodeCacheDir(), "vortex-check");
                Files.createDirectories(classes.toPath());
                try (java.io.InputStream input = getAssets().open("VortexCheck.class")) {
                    Files.copy(input, new File(classes, "VortexCheck.class").toPath(), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                }
                String cp = classes.getCanonicalPath();
                if (fabric) cp += FabricLibraries.classPath(new File(runtime.getParentFile(), "libraries"));
                File report = new File(classes, "result.txt");
                Files.deleteIfExists(report.toPath());
                exitCode = launch(runtime.getCanonicalPath(), new String[]{"-Xms16m", "-Xmx128m", "-cp", cp,
                        "VortexCheck", report.getCanonicalPath(), fabric ? "fabric" : "vanilla"},
                        report.getCanonicalPath(), null, null);
                if (exitCode == 0 && (!report.isFile() || !new String(Files.readAllBytes(report.toPath()),"UTF-8")
                        .equals(fabric ? "Java 21 + Fabric" : "Java 21")))
                    throw new IllegalStateException("Java startup did not produce a result.");
                code = exitCode == 0 ? RESULT_OK : RESULT_ERROR;
                message = exitCode == 0 ? (fabric ? "Java 21 loaded the Fabric entry point." : "Java 21 started.") :
                        "Java 21 JVM exited with status " + exitCode + ".";
            } catch (Exception | LinkageError e) {
                message = e.getMessage() == null ? e.getClass().getSimpleName() : e.getMessage();
                Log.e(TAG, "Java runtime smoke test failed", e);
            }
            Bundle result = new Bundle();
            result.putString("message", message);
            result.putInt("exit_code", exitCode);
            Log.i(TAG, message);
            receiver.send(code, result);
            // HotSpot cannot be created twice in one process. Retire only this private worker.
            if (stopSelfResult(startId)) android.os.Process.killProcess(android.os.Process.myPid());
        });
        return START_NOT_STICKY;
    }

    private static void validateRuntime(File runtime) throws Exception {
        File canonical = runtime.getCanonicalFile();
        if (!canonical.isDirectory()) throw new IllegalStateException("Prepare Java 21 before running this check.");
        String[] required = {"release", "lib/libjli.so", "lib/server/libjvm.so", "lib/modules"};
        for (String relative : required) {
            File file = new File(canonical, relative);
            if (!file.isFile() || file.length() == 0) throw new IllegalStateException("Java runtime is incomplete: " + relative);
        }
        if (!canonical.getName().equals("java21-" + RUNTIME_SHA)) throw new SecurityException("Unexpected Java runtime directory.");
    }

    static native int launch(String runtimeRoot, String[] args, String report, String home, String natives);
}
