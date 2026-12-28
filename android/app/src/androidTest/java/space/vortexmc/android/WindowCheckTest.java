package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.content.Intent;
import android.os.Binder;
import android.os.Bundle;
import android.os.IBinder;
import android.os.Parcel;
import android.os.Process;
import android.util.Log;

import androidx.test.ext.junit.runners.AndroidJUnit4;
import androidx.test.platform.app.InstrumentationRegistry;

import org.json.JSONObject;
import org.junit.Test;
import org.junit.runner.RunWith;

import java.io.File;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.List;

/** Exercises the real game Activity, HotSpot JLI, GLFW/EGL surface and a rendered pixel. */
@RunWith(AndroidJUnit4.class)
public final class WindowCheckTest {
    private static final String TAG = "VortexWindowCheck";
    private static final long TIMEOUT_MS = 150_000;

    @Test public void javaGameWindowCreatesGlContextReadsBackPixelsAndSwaps() throws Exception {
        Context app = InstrumentationRegistry.getInstrumentation().getTargetContext();
        Context test = InstrumentationRegistry.getInstrumentation().getContext();
        boolean x86 = "x86_64".equals(android.os.Build.SUPPORTED_ABIS[0]);
        assertTrue("This CI window check is intended for x86_64 Android emulator", x86);

        File runtimeRoot = new File(new File(app.getFilesDir(), "runtime"), "window-check");
        JavaSetup.prepare(runtimeRoot, new JSONObject().put("version", "1.21.4").put("loader", "fabric"), true);
        File javaHome = new File(runtimeRoot, "java21-" + JavaSetup.X86_SHA);
        JavaSetup.verify(javaHome.toPath(), true);

        File codeRoot = new File(app.getCodeCacheDir(), "window-check");
        File classes = new File(codeRoot, "classes");
        File bindings = new File(app.getCodeCacheDir(), "bindings");
        Files.createDirectories(classes.toPath());
        Files.createDirectories(bindings.toPath());
        File probe = new File(classes, "VortexWindowCheck.class");
        try (InputStream input = test.getAssets().open("VortexWindowCheck.class")) {
            Files.copy(input, probe.toPath(), StandardCopyOption.REPLACE_EXISTING);
        }
        File home = new File(codeRoot, "home");
        Files.createDirectories(home.toPath());
        File report = new File(codeRoot, "result.txt");
        Files.deleteIfExists(report.toPath());

        List<String> cp = new ArrayList<>();
        cp.add(classes.getCanonicalPath());
        String[] bindingNames = app.getAssets().list("bindings");
        assertNotNull("Android LWJGL binding assets are required", bindingNames);
        for (String jar : bindingNames) {
            if (!jar.endsWith(".jar")) continue;
            File dest = new File(bindings, jar);
            try (InputStream input = app.getAssets().open("bindings/" + jar)) {
                Files.copy(input, dest.toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            cp.add(dest.getCanonicalPath());
        }
        assertTrue("Android LWJGL binding assets are required", cp.size() > 1);
        cp.add(FabricLibraries.classPath(new File(runtimeRoot, "libraries")).substring(1));
        String classPath = String.join(File.pathSeparator, cp);

        Binder ticket = new Binder() {
            private boolean used;
            @Override protected synchronized boolean onTransact(int code, Parcel data, Parcel reply, int flags) {
                if (code != IBinder.FIRST_CALL_TRANSACTION || used || reply == null ||
                        Binder.getCallingUid() != Process.myUid()) return false;
                used = true;
                reply.writeStringArray(new String[]{javaHome.getPath(), home.getPath(), classPath,
                        "VortexWindowCheck", report.getPath()});
                reply.writeStringArray(new String[0]);
                return true;
            }
        };
        Bundle request = new Bundle();
        request.putBinder("ticket", ticket);
        Intent intent = new Intent(app, JavaGameActivity.class).putExtras(request)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        app.startActivity(intent);

        long until = System.currentTimeMillis() + TIMEOUT_MS;
        String latest = "no diagnostic report";
        while (System.currentTimeMillis() < until) {
            if (report.isFile()) {
                latest = new String(Files.readAllBytes(report.toPath()), StandardCharsets.UTF_8).trim();
                if (latest.endsWith("PASSED") || latest.startsWith("FAILED_")) break;
            }
            Thread.sleep(250);
        }
        Log.i(TAG, "Diagnostic stage: " + latest.replaceAll("[^A-Z0-9_\\n -]", "?"));
        assertTrue("Java game window check did not finish successfully; last stage: " + latest,
                latest.endsWith("PASSED"));
        assertEquals("JVM_STARTED\nGLFW_INIT\nWINDOW_CREATED\nGL_CONTEXT_CURRENT\nPIXEL_READBACK_OK\nPASSED", latest);
    }
}
