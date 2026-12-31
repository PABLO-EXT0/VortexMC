package space.vortexmc.android;

import android.app.ActivityManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.graphics.Rect;
import android.opengl.EGL14;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES20;
import android.os.Build;
import android.util.DisplayMetrics;
import android.view.Display;
import android.view.WindowManager;
import org.json.JSONObject;
import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Locale;

final class DeviceProfile {
    enum GpuVendor { ADRENO, MALI, XCLIPSE, POWERVR, UNKNOWN }

    private static final String PREFS = "device-profile";
    private static final String KEY_FINGERPRINT = "fingerprint";
    private static final String KEY_VENDOR = "vendor";
    private static final String KEY_SUMMARY = "summary";
    private static final int VULKAN_1_1_VERSION = 0x401000;

    private static final Object LOCK = new Object();
    private static volatile GpuVendor cachedVendor;
    private static volatile String cachedSummary;

    private DeviceProfile() {}

    static GpuVendor gpuVendor(Context context) {
        ensureProbed(context);
        return cachedVendor != null ? cachedVendor : GpuVendor.UNKNOWN;
    }

    static String gpuSummary(Context context) {
        ensureProbed(context);
        return cachedSummary != null ? cachedSummary : "Unknown GPU";
    }

    static String horizonUnsupportedReason(Context context) {
        if (context == null) return "This device does not support Vulkan 1.1 required by Horizon. Use Vanilla or Fabric instances instead.";
        PackageManager pm = context.getPackageManager();
        if (pm == null || !pm.hasSystemFeature(PackageManager.FEATURE_VULKAN_HARDWARE_LEVEL)
                || !pm.hasSystemFeature(PackageManager.FEATURE_VULKAN_HARDWARE_VERSION, VULKAN_1_1_VERSION)) {
            return "This device does not support Vulkan 1.1 required by Horizon. Use Vanilla or Fabric instances instead.";
        }
        return null;
    }

    static boolean supportsHorizonVulkan(Context context) {
        return horizonUnsupportedReason(context) == null;
    }

    static int recommendedResolutionScale(Context context) {
        if (context == null) return 100;
        int w = 0;
        int h = 0;
        try {
            WindowManager wm = (WindowManager) context.getSystemService(Context.WINDOW_SERVICE);
            if (wm != null) {
                if (Build.VERSION.SDK_INT >= 30) {
                    Rect bounds = wm.getCurrentWindowMetrics().getBounds();
                    w = bounds.width();
                    h = bounds.height();
                } else {
                    DisplayMetrics dm = new DisplayMetrics();
                    @SuppressWarnings("deprecation")
                    Display display = wm.getDefaultDisplay();
                    if (display != null) {
                        display.getRealMetrics(dm);
                        w = dm.widthPixels;
                        h = dm.heightPixels;
                    }
                }
            }
        } catch (Throwable ignored) {
        }
        int maxDim = Math.max(w, h);
        int minDim = Math.min(w, h);
        GpuVendor vendor = gpuVendor(context);
        long totalMiB = queryTotalMiB(context);
        if ((maxDim >= 2800 && minDim >= 1300)
                || ((vendor == GpuVendor.POWERVR || totalMiB <= 4608L) && maxDim >= 2200)) {
            return 85;
        }
        return 100;
    }

    static int recommendedHeapMb(Context context, ActivityManager.MemoryInfo info) {
        ActivityManager.MemoryInfo resolved = resolveMemoryInfo(context, info);
        if (resolved == null) return 1024;
        long totalMiB = resolved.totalMem >>> 20;
        long headroomMiB = Math.max(0L, ((resolved.availMem - resolved.threshold) * 3L) / (4L << 20));
        int maxSafe = maxSafeHeapMb(resolved);
        int target;
        if (totalMiB <= 4608L) {
            target = 896;
        } else if (totalMiB <= 6656L) {
            target = 1536;
        } else if (totalMiB <= 9728L) {
            target = 2048;
        } else {
            target = totalMiB >= 14336L ? 3584 : 3072;
        }
        if (headroomMiB > 0L) {
            target = Math.min(target, Math.max(512, (int) headroomMiB));
        }
        GpuVendor vendor = gpuVendor(context);
        if ((vendor == GpuVendor.POWERVR || vendor == GpuVendor.XCLIPSE) && totalMiB <= 6656L) {
            target = Math.min(target, 1536);
        }
        if (target < 384) target = 384;
        if (target > maxSafe) target = maxSafe;
        return target;
    }

    static int maxSafeHeapMb(ActivityManager.MemoryInfo info) {
        if (info == null) return 2048;
        long totalMiB = info.totalMem >>> 20;
        if (totalMiB <= 4608L) return 1536;
        if (totalMiB <= 6656L) return 2048;
        if (totalMiB <= 9728L) return 3072;
        return 4096;
    }

    static void writeMobileGluesDefaults(Context context, File gameHome) {
        if (gameHome == null || !gameHome.isDirectory()) return;
        File config = new File(gameHome, "config.json");
        if (config.exists()) return;
        try {
            GpuVendor vendor = gpuVendor(context);
            long totalMiB = queryTotalMiB(context);
            int ignoreError = (vendor == GpuVendor.MALI
                    || vendor == GpuVendor.XCLIPSE
                    || vendor == GpuVendor.POWERVR) ? 1 : 0;
            int maxGlslCacheSize;
            if (totalMiB <= 4608L) {
                maxGlslCacheSize = 16;
            } else if (totalMiB <= 9728L) {
                maxGlslCacheSize = 32;
            } else {
                maxGlslCacheSize = 64;
            }
            JSONObject json = new JSONObject()
                    .put("enableANGLE", 0)
                    .put("ignoreError", ignoreError)
                    .put("enableExtComputeShader", 0)
                    .put("enableExtTimerQuery", 0)
                    .put("enableExtDirectStateAccess", 0)
                    .put("maxGlslCacheSize", maxGlslCacheSize)
                    .put("angleDepthClearFixMode", 0)
                    .put("bufferCoherentAsFlush", 1);
            Files.write(config.toPath(), json.toString().getBytes(StandardCharsets.UTF_8));
        } catch (Throwable ignored) {
        }
    }

    private static ActivityManager.MemoryInfo resolveMemoryInfo(Context context, ActivityManager.MemoryInfo info) {
        if (info != null) return info;
        if (context == null) return null;
        try {
            ActivityManager am = (ActivityManager) context.getSystemService(Context.ACTIVITY_SERVICE);
            if (am == null) return null;
            ActivityManager.MemoryInfo out = new ActivityManager.MemoryInfo();
            am.getMemoryInfo(out);
            return out;
        } catch (Throwable ignored) {
            return null;
        }
    }

    private static long queryTotalMiB(Context context) {
        ActivityManager.MemoryInfo info = resolveMemoryInfo(context, null);
        return info != null ? (info.totalMem >>> 20) : 0L;
    }

    private static void ensureProbed(Context context) {
        if (cachedVendor != null && cachedSummary != null) return;
        synchronized (LOCK) {
            if (cachedVendor != null && cachedSummary != null) return;
            SharedPreferences prefs = null;
            String fingerprint = Build.FINGERPRINT != null ? Build.FINGERPRINT : "";
            if (context != null) {
                try {
                    prefs = context.getApplicationContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE);
                    if (fingerprint.equals(prefs.getString(KEY_FINGERPRINT, null))) {
                        String savedVendor = prefs.getString(KEY_VENDOR, null);
                        String savedSummary = prefs.getString(KEY_SUMMARY, null);
                        if (savedVendor != null && savedSummary != null) {
                            cachedVendor = parseVendorEnum(savedVendor);
                            cachedSummary = savedSummary;
                            return;
                        }
                    }
                } catch (Throwable ignored) {
                }
            }
            String probed = probeEglRenderer();
            if (probed == null || probed.isEmpty()) {
                probed = fallbackHardwareSummary();
            }
            GpuVendor vendor = classifyVendor(probed);
            cachedVendor = vendor;
            cachedSummary = probed;
            if (prefs != null) {
                try {
                    prefs.edit()
                            .putString(KEY_FINGERPRINT, fingerprint)
                            .putString(KEY_VENDOR, vendor.name())
                            .putString(KEY_SUMMARY, probed)
                            .apply();
                } catch (Throwable ignored) {
                }
            }
        }
    }

    private static String probeEglRenderer() {
        EGLDisplay display = EGL14.EGL_NO_DISPLAY;
        EGLSurface surface = EGL14.EGL_NO_SURFACE;
        EGLContext ctx = EGL14.EGL_NO_CONTEXT;
        try {
            display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY);
            if (display == EGL14.EGL_NO_DISPLAY) return null;
            int[] version = new int[2];
            if (!EGL14.eglInitialize(display, version, 0, version, 1)) return null;
            int[] configAttrs = {
                    EGL14.EGL_SURFACE_TYPE, EGL14.EGL_PBUFFER_BIT,
                    EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT,
                    EGL14.EGL_RED_SIZE, 8,
                    EGL14.EGL_GREEN_SIZE, 8,
                    EGL14.EGL_BLUE_SIZE, 8,
                    EGL14.EGL_NONE
            };
            EGLConfig[] configs = new EGLConfig[1];
            int[] numConfigs = new int[1];
            if (!EGL14.eglChooseConfig(display, configAttrs, 0, configs, 0, 1, numConfigs, 0)
                    || numConfigs[0] < 1) {
                return null;
            }
            int[] ctxAttrs = { EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE };
            ctx = EGL14.eglCreateContext(display, configs[0], EGL14.EGL_NO_CONTEXT, ctxAttrs, 0);
            if (ctx == null || ctx == EGL14.EGL_NO_CONTEXT) return null;
            int[] surfAttrs = { EGL14.EGL_WIDTH, 1, EGL14.EGL_HEIGHT, 1, EGL14.EGL_NONE };
            surface = EGL14.eglCreatePbufferSurface(display, configs[0], surfAttrs, 0);
            if (surface == null || surface == EGL14.EGL_NO_SURFACE) return null;
            if (!EGL14.eglMakeCurrent(display, surface, surface, ctx)) return null;
            String glVendor = GLES20.glGetString(GLES20.GL_VENDOR);
            String glRenderer = GLES20.glGetString(GLES20.GL_RENDERER);
            if (glRenderer != null && !glRenderer.trim().isEmpty()) {
                if (glVendor != null && !glVendor.trim().isEmpty()) {
                    return glVendor.trim() + " " + glRenderer.trim();
                }
                return glRenderer.trim();
            }
            if (glVendor != null && !glVendor.trim().isEmpty()) {
                return glVendor.trim();
            }
            return null;
        } catch (Throwable ignored) {
            return null;
        } finally {
            try {
                if (display != null && display != EGL14.EGL_NO_DISPLAY) {
                    EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT);
                    if (surface != null && surface != EGL14.EGL_NO_SURFACE) {
                        EGL14.eglDestroySurface(display, surface);
                    }
                    if (ctx != null && ctx != EGL14.EGL_NO_CONTEXT) {
                        EGL14.eglDestroyContext(display, ctx);
                    }
                    EGL14.eglTerminate(display);
                }
            } catch (Throwable ignored) {
            }
        }
    }

    private static String fallbackHardwareSummary() {
        String hw = Build.HARDWARE != null ? Build.HARDWARE.trim() : "";
        String board = Build.BOARD != null ? Build.BOARD.trim() : "";
        if (!hw.isEmpty() && !board.isEmpty() && !hw.equalsIgnoreCase(board)) {
            return hw + " / " + board;
        }
        if (!hw.isEmpty()) return hw;
        if (!board.isEmpty()) return board;
        return "Unknown GPU";
    }

    private static GpuVendor classifyVendor(String summary) {
        if (summary == null) return GpuVendor.UNKNOWN;
        String s = summary.toLowerCase(Locale.ROOT);
        if (s.contains("adreno") || s.contains("qualcomm")) return GpuVendor.ADRENO;
        if (s.contains("mali") || s.contains("immortalis") || s.contains("arm")) return GpuVendor.MALI;
        if (s.contains("xclipse") || s.contains("amd") || s.contains("radeon")) return GpuVendor.XCLIPSE;
        if (s.contains("powervr") || s.contains("imagination")) return GpuVendor.POWERVR;
        return GpuVendor.UNKNOWN;
    }

    private static GpuVendor parseVendorEnum(String name) {
        try {
            return GpuVendor.valueOf(name);
        } catch (Throwable ignored) {
            return GpuVendor.UNKNOWN;
        }
    }
}
