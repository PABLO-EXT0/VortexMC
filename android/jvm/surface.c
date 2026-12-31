#include <jni.h>
#include <android/native_window.h>
#include <android/native_window_jni.h>
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES3/gl3.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdatomic.h>
#include <time.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

/* Small GLFW EGL host for VortexMC. It intentionally implements only the
 * context, presentation and input bridge needed by the owned Java host. */
#define EVENT_CAPACITY 256
#define INPUT_CURSOR 0
#define INPUT_MOUSE 1
#define INPUT_KEY 2
#define INPUT_TEXT 3

typedef struct GameContext {
    EGLContext egl;
    EGLSurface surface;
    unsigned surface_generation;
} GameContext;

typedef struct GameEvent {
    int type;
    double x, y;
    int action;
} GameEvent;

typedef void (*CursorPosCallback)(void *, double, double);
typedef void (*MouseButtonCallback)(void *, int, int, int);
typedef void (*KeyCallback)(void *, int, int, int, int);
typedef void (*CharCallback)(void *, unsigned int);
typedef void (*CharModsCallback)(void *, unsigned int, int);
typedef void (*CursorEnterCallback)(void *, int);
typedef void (*ScrollCallback)(void *, double, double);

static pthread_mutex_t state_lock = PTHREAD_MUTEX_INITIALIZER;
static ANativeWindow *native_window;
static unsigned surface_generation = 1;
static EGLDisplay egl_display = EGL_NO_DISPLAY;
static EGLConfig egl_config;
static EGLint egl_config_count;
static int egl_selected_tier;
static int egl_client_version = 3;
static int egl_ready;
static void *mobileglues_handle;
static EGLDisplay (*fn_get_display)(EGLNativeDisplayType);
static EGLBoolean (*fn_initialize)(EGLDisplay, EGLint *, EGLint *);
static EGLBoolean (*fn_choose_config)(EGLDisplay, const EGLint *, EGLConfig *, EGLint, EGLint *);
static EGLBoolean (*fn_get_config_attrib)(EGLDisplay, EGLConfig, EGLint, EGLint *);
static EGLContext (*fn_create_context)(EGLDisplay, EGLConfig, EGLContext, const EGLint *);
static EGLBoolean (*fn_destroy_context)(EGLDisplay, EGLContext);
static EGLSurface (*fn_create_window_surface)(EGLDisplay, EGLConfig, EGLNativeWindowType, const EGLint *);
static EGLBoolean (*fn_destroy_surface)(EGLDisplay, EGLSurface);
static EGLBoolean (*fn_make_current)(EGLDisplay, EGLSurface, EGLSurface, EGLContext);
static EGLBoolean (*fn_swap_buffers)(EGLDisplay, EGLSurface);
static EGLBoolean (*fn_swap_interval)(EGLDisplay, EGLint);
static EGLSurface (*fn_get_current_surface)(EGLint);
static EGLContext (*fn_get_current_context)(void);
static __thread GameContext *thread_context;
static GameEvent events[EVENT_CAPACITY];
static unsigned event_head, event_count;
static double cursor_x, cursor_y;
static CursorPosCallback cursor_callback;
static MouseButtonCallback mouse_callback;
static KeyCallback key_callback;
static CharCallback char_callback;
static CharModsCallback char_mods_callback;
static CursorEnterCallback cursor_enter_callback;
static ScrollCallback scroll_callback;
static int input_ready;
static int cursor_grabbed;
static _Atomic unsigned long long presented_frames;
static _Atomic int frame_limit = 120;
static _Atomic int last_swap_interval = -1;
static __thread int64_t last_presented_ns;
JNIEXPORT void JNICALL Java_space_vortexmc_android_JavaGameActivity_frameLimit(JNIEnv *env, jclass cls, jint fps) {
    (void)env; (void)cls;
    if (fps == 0 || (fps >= 15 && fps <= 120)) atomic_store(&frame_limit, fps);
}

static int64_t now_ns(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000000LL + t.tv_nsec;
}

JNIEXPORT jlong JNICALL Java_space_vortexmc_android_JavaGameActivity_presentedFrames(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    return (jlong)atomic_load_explicit(&presented_frames, memory_order_relaxed);
}

JNIEXPORT jboolean JNICALL Java_space_vortexmc_android_JavaGameActivity_grabbed(JNIEnv *env, jclass cls) {
    (void)env; (void)cls;
    pthread_mutex_lock(&state_lock);
    int value = cursor_grabbed;
    pthread_mutex_unlock(&state_lock);
    return value ? JNI_TRUE : JNI_FALSE;
}
static char clipboard_text[65536];
static unsigned char gamepad_buttons[16];
static float gamepad_axes[8];

static void *get_proc(const char *name) {
    void *p = NULL;
    if (mobileglues_handle != NULL) p = dlsym(mobileglues_handle, name);
    if (p == NULL) p = dlsym(RTLD_DEFAULT, name);
    if (p == NULL && egl_display != EGL_NO_DISPLAY) p = (void *)eglGetProcAddress(name);
    return p;
}

static int choose_egl_tier(int start_tier) {
    const EGLint tier1[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8, EGL_DEPTH_SIZE, 24, EGL_STENCIL_SIZE, 8,
        EGL_NONE
    };
    const EGLint tier2[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES3_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
        EGL_ALPHA_SIZE, 8, EGL_DEPTH_SIZE, 16,
        EGL_NONE
    };
    const EGLint tier3[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
        EGL_DEPTH_SIZE, 16,
        EGL_NONE
    };
    const EGLint tier4[] = {
        EGL_SURFACE_TYPE, EGL_WINDOW_BIT,
        EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT,
        EGL_RED_SIZE, 8, EGL_GREEN_SIZE, 8, EGL_BLUE_SIZE, 8,
        EGL_NONE
    };
    const struct {
        int tier;
        int client_version;
        const EGLint *attrs;
    } tiers[] = {
        { 1, 3, tier1 },
        { 2, 3, tier2 },
        { 3, 2, tier3 },
        { 4, 2, tier4 },
    };
    for (size_t i = 0; i < sizeof(tiers) / sizeof(tiers[0]); ++i) {
        if (tiers[i].tier < start_tier) continue;
        egl_config_count = 0;
        if (fn_choose_config(egl_display, tiers[i].attrs, &egl_config, 1, &egl_config_count) && egl_config_count >= 1) {
            egl_selected_tier = tiers[i].tier;
            egl_client_version = tiers[i].client_version;
            EGLint depth = -1, stencil = -1;
            if (fn_get_config_attrib != NULL) {
                fn_get_config_attrib(egl_display, egl_config, EGL_DEPTH_SIZE, &depth);
                fn_get_config_attrib(egl_display, egl_config, EGL_STENCIL_SIZE, &stencil);
            }
            fprintf(stderr, "vortex egl: tier=%d client=GLES%d depth=%d stencil=%d\n",
                    egl_selected_tier, egl_client_version, (int)depth, (int)stencil);
            return 1;
        }
    }
    return 0;
}

static int init_egl(void) {
    if (egl_ready) return 1;
    if (mobileglues_handle == NULL) {
        mobileglues_handle = dlopen("libmobileglues.so", RTLD_NOW | RTLD_LOCAL);
    }
    fn_get_display = (EGLDisplay (*)(EGLNativeDisplayType))get_proc("eglGetDisplay");
    fn_initialize = (EGLBoolean (*)(EGLDisplay, EGLint *, EGLint *))get_proc("eglInitialize");
    fn_choose_config = (EGLBoolean (*)(EGLDisplay, const EGLint *, EGLConfig *, EGLint, EGLint *))get_proc("eglChooseConfig");
    fn_get_config_attrib = (EGLBoolean (*)(EGLDisplay, EGLConfig, EGLint, EGLint *))get_proc("eglGetConfigAttrib");
    fn_create_context = (EGLContext (*)(EGLDisplay, EGLConfig, EGLContext, const EGLint *))get_proc("eglCreateContext");
    fn_destroy_context = (EGLBoolean (*)(EGLDisplay, EGLContext))get_proc("eglDestroyContext");
    fn_create_window_surface = (EGLSurface (*)(EGLDisplay, EGLConfig, EGLNativeWindowType, const EGLint *))get_proc("eglCreateWindowSurface");
    fn_destroy_surface = (EGLBoolean (*)(EGLDisplay, EGLSurface))get_proc("eglDestroySurface");
    fn_make_current = (EGLBoolean (*)(EGLDisplay, EGLSurface, EGLSurface, EGLContext))get_proc("eglMakeCurrent");
    fn_swap_buffers = (EGLBoolean (*)(EGLDisplay, EGLSurface))get_proc("eglSwapBuffers");
    fn_swap_interval = (EGLBoolean (*)(EGLDisplay, EGLint))get_proc("eglSwapInterval");
    fn_get_current_surface = (EGLSurface (*)(EGLint))get_proc("eglGetCurrentSurface");
    fn_get_current_context = (EGLContext (*)(void))get_proc("eglGetCurrentContext");
    if (fn_get_display == NULL || fn_initialize == NULL || fn_choose_config == NULL ||
        fn_create_context == NULL || fn_destroy_context == NULL || fn_create_window_surface == NULL ||
        fn_destroy_surface == NULL || fn_make_current == NULL || fn_swap_buffers == NULL ||
        fn_swap_interval == NULL || fn_get_current_surface == NULL || fn_get_current_context == NULL) return 0;
    egl_display = fn_get_display(EGL_DEFAULT_DISPLAY);
    if (egl_display == EGL_NO_DISPLAY || !fn_initialize(egl_display, NULL, NULL)) return 0;
    if (!choose_egl_tier(1)) return 0;
    egl_ready = 1;
    return 1;
}

static int refresh_surface(GameContext *ctx) {
    if (!ctx || !init_egl()) return 0;
    pthread_mutex_lock(&state_lock);
    ANativeWindow *window = native_window;
    unsigned generation = surface_generation;
    if (window != NULL) ANativeWindow_acquire(window);
    pthread_mutex_unlock(&state_lock);
    if (window == NULL) {
        if (ctx->surface != EGL_NO_SURFACE) {
            if (fn_get_current_surface(EGL_DRAW) == ctx->surface)
                fn_make_current(egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
            fn_destroy_surface(egl_display, ctx->surface);
            ctx->surface = EGL_NO_SURFACE;
            ctx->surface_generation = generation;
        }
        return 0;
    }
    if (ctx->surface != EGL_NO_SURFACE && ctx->surface_generation == generation) {
        ANativeWindow_release(window);
        return 1;
    }
    if (ctx->surface != EGL_NO_SURFACE) {
        if (fn_get_current_surface(EGL_DRAW) == ctx->surface) fn_make_current(egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
        fn_destroy_surface(egl_display, ctx->surface);
        ctx->surface = EGL_NO_SURFACE;
    }
    EGLSurface next = fn_create_window_surface(egl_display, egl_config, window, NULL);
    ANativeWindow_release(window);
    if (next == EGL_NO_SURFACE) return 0;
    ctx->surface = next;
    ctx->surface_generation = generation;
    return 1;
}

static void enqueue(GameEvent event) {
    pthread_mutex_lock(&state_lock);
    if (event_count == EVENT_CAPACITY) {
        event_head = (event_head + 1u) % EVENT_CAPACITY;
        --event_count;
    }
    unsigned tail = (event_head + event_count) % EVENT_CAPACITY;
    events[tail] = event;
    ++event_count;
    if (event.type == INPUT_CURSOR) { cursor_x = event.x; cursor_y = event.y; }
    pthread_mutex_unlock(&state_lock);
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM *vm, void *reserved) {
    (void)vm;
    (void)reserved;
    return JNI_VERSION_1_6;
}

JNIEXPORT void JNICALL
Java_space_vortexmc_android_JavaGameActivity_attachSurface(JNIEnv *env, jclass cls, jobject surface) {
    (void)cls;
    ANativeWindow *next = surface == NULL ? NULL : ANativeWindow_fromSurface(env, surface);
    pthread_mutex_lock(&state_lock);
    ANativeWindow *old = native_window;
    native_window = next;
    ++surface_generation;
    pthread_mutex_unlock(&state_lock);
    if (old != NULL) ANativeWindow_release(old);
}

JNIEXPORT void JNICALL
Java_space_vortexmc_android_JavaGameActivity_input(JNIEnv *env, jclass cls, jint type,
                                                   jdouble x, jdouble y, jint action) {
    (void)env; (void)cls;
    if (type < INPUT_CURSOR || type > INPUT_TEXT) return;
    enqueue((GameEvent){ .type = type, .x = x, .y = y, .action = action });
}

/* LWJGL 3.3.3 Android GLFW function table ABI (same signatures as the Java
 * callers in the launcher-owned GLFW adaptation). */
__attribute__((visibility("default"))) int pojavInit(void) { return init_egl(); }
__attribute__((visibility("default"))) void *pojavCreateContext(void *share) {
    if (!init_egl()) return NULL;
    EGLContext shared = share == NULL ? EGL_NO_CONTEXT : ((GameContext *)share)->egl;
    EGLint attrs[] = { EGL_CONTEXT_CLIENT_VERSION, egl_client_version, EGL_NONE };
    EGLContext context = fn_create_context(egl_display, egl_config, shared, attrs);
    if (context == EGL_NO_CONTEXT && egl_client_version == 3) {
        if (choose_egl_tier(3)) {
            attrs[1] = egl_client_version;
            context = fn_create_context(egl_display, egl_config, shared, attrs);
        }
        if (context == EGL_NO_CONTEXT) {
            attrs[1] = 2;
            context = fn_create_context(egl_display, egl_config, shared, attrs);
            if (context != EGL_NO_CONTEXT) egl_client_version = 2;
        }
    }
    if (context == EGL_NO_CONTEXT) return NULL;
    GameContext *result = calloc(1, sizeof(*result));
    if (result == NULL) { fn_destroy_context(egl_display, context); return NULL; }
    result->egl = context;
    result->surface = EGL_NO_SURFACE;
    return result;
}
__attribute__((visibility("default"))) void *pojavGetCurrentContext(void) {
    return thread_context != NULL && fn_get_current_context() == thread_context->egl
        ? thread_context : NULL;
}
__attribute__((visibility("default"))) void pojavMakeCurrent(void *handle) {
    GameContext *ctx = (GameContext *)handle;
    if (ctx == NULL) { if (egl_ready) fn_make_current(egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT); thread_context = NULL; return; }
    if (refresh_surface(ctx) && fn_make_current(egl_display, ctx->surface, ctx->surface, ctx->egl)) thread_context = ctx;
}
__attribute__((visibility("default"))) void pojavTerminate(void) {
    if (egl_ready) fn_make_current(egl_display, EGL_NO_SURFACE, EGL_NO_SURFACE, EGL_NO_CONTEXT);
    thread_context = NULL;
}
__attribute__((visibility("default"))) void pojavSetWindowHint(int hint, int value) { (void)hint; (void)value; }
__attribute__((visibility("default"))) void pojavSwapBuffers(void *handle) {
    GameContext *ctx = (GameContext *)handle;
    if (!ctx || !refresh_surface(ctx)) {
        struct timespec delay = {0, 32000000L};
        nanosleep(&delay, NULL);
        return;
    }
    // SurfaceView may have been recreated during a background / foreground transition.
    if (fn_get_current_surface(EGL_DRAW) != ctx->surface || fn_get_current_context() != ctx->egl) {
        if (!fn_make_current(egl_display, ctx->surface, ctx->surface, ctx->egl)) return;
        thread_context = ctx;
    }
    int cap = atomic_load(&frame_limit);
    if (cap == 0 && fn_swap_interval != NULL && atomic_load(&last_swap_interval) != 0) {
        fn_swap_interval(egl_display, 0);
        atomic_store(&last_swap_interval, 0);
    }
    if (cap > 0) {
        int64_t remaining = last_presented_ns + 1000000000LL / cap - now_ns();
        if (remaining > 0 && remaining < 1000000000LL) {
            struct timespec delay = {0, (long)remaining};
            nanosleep(&delay, NULL);
        }
    }
    last_presented_ns = now_ns();
    if (fn_swap_buffers(egl_display, ctx->surface))
        atomic_fetch_add_explicit(&presented_frames, 1, memory_order_relaxed);
}
__attribute__((visibility("default"))) void pojavSwapInterval(int interval) {
    int want = atomic_load(&frame_limit) == 0 ? 0 : interval;
    if (egl_ready && fn_swap_interval != NULL) {
        fn_swap_interval(egl_display, want);
        atomic_store(&last_swap_interval, want);
    }
}
__attribute__((visibility("default"))) void pojavPumpEvents(void *window) {
    GameEvent batch[EVENT_CAPACITY];
    unsigned count;
    pthread_mutex_lock(&state_lock);
    count = event_count;
    for (unsigned i = 0; i < count; ++i) batch[i] = events[(event_head + i) % EVENT_CAPACITY];
    event_head = (event_head + count) % EVENT_CAPACITY;
    event_count = 0;
    CursorPosCallback cursor = cursor_callback;
    MouseButtonCallback mouse = mouse_callback;
    KeyCallback key = key_callback;
    CharCallback character = char_callback;
    CharModsCallback character_mods = char_mods_callback;
    pthread_mutex_unlock(&state_lock);
    for (unsigned i = 0; i < count; ++i) {
        GameEvent e = batch[i];
        if (e.type == INPUT_CURSOR && cursor) cursor(window, e.x, e.y);
        else if (e.type == INPUT_MOUSE && mouse) mouse(window, (int)e.x, e.action, 0);
        else if (e.type == INPUT_KEY && key) key(window, (int)e.x, 0, e.action, 0);
        else if (e.type == INPUT_TEXT && e.x >= 32 && e.x <= 0x10ffff) {
            if (character_mods) character_mods(window, (unsigned int)e.x, 0);
            if (character) character(window, (unsigned int)e.x);
        }
    }
}
__attribute__((visibility("default"))) void pojavStartPumping(void) { }
__attribute__((visibility("default"))) void pojavStopPumping(void) { }

/* GLFW callback registration stubs are exported for the patched GLFW bridge.
 * Pointers are copied under the same lock used by the input queue. */
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCursorPosCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)cursor_callback;cursor_callback=(CursorPosCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetMouseButtonCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)mouse_callback;mouse_callback=(MouseButtonCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetKeyCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)key_callback;key_callback=(KeyCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCharCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)char_callback;char_callback=(CharCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCharModsCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)char_mods_callback;char_mods_callback=(CharModsCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetCursorEnterCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)cursor_enter_callback;cursor_enter_callback=(CursorEnterCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetScrollCallback(JNIEnv *e,jclass c,jlong w,jlong p){(void)e;(void)c;(void)w;pthread_mutex_lock(&state_lock);jlong o=(jlong)(uintptr_t)scroll_callback;scroll_callback=(ScrollCallback)(uintptr_t)p;pthread_mutex_unlock(&state_lock);return o;}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwSetShowingWindow(JNIEnv *e,jclass c,jlong w){(void)e;(void)c;(void)w;}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_glfwSetCursorPos(JNIEnv *e,jclass c,jlong w,jdouble x,jdouble y){(void)e;(void)c;(void)w;enqueue((GameEvent){.type=INPUT_CURSOR,.x=x,.y=y,.action=0});}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwGetCursorPos(JNIEnv *e,jclass c,jlong w,jobject x,jobject y){(void)c;(void)w;pthread_mutex_lock(&state_lock);double cx=cursor_x,cy=cursor_y;pthread_mutex_unlock(&state_lock);double *px=(*e)->GetDirectBufferAddress(e,x),*py=(*e)->GetDirectBufferAddress(e,y);if(px)*px=cx;if(py)*py=cy;}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nglfwGetCursorPosA(JNIEnv *e,jclass c,jlong w,jdoubleArray x,jdoubleArray y){(void)c;(void)w;pthread_mutex_lock(&state_lock);double xy[2]={cursor_x,cursor_y};pthread_mutex_unlock(&state_lock);if(x)(*e)->SetDoubleArrayRegion(e,x,0,1,&xy[0]);if(y)(*e)->SetDoubleArrayRegion(e,y,0,1,&xy[1]);}
JNIEXPORT jlong JNICALL Java_org_lwjgl_glfw_GLFW_internalGetGamepadDataPointer(JNIEnv *e,jclass c){(void)e;(void)c;return 0;}

#include <stdlib.h>

static int java_int_prop(JNIEnv *e, const char *key) {
    jclass sys = (*e)->FindClass(e, "java/lang/System");
    if (sys == NULL) { (*e)->ExceptionClear(e); return 0; }
    jmethodID get_prop = (*e)->GetStaticMethodID(e, sys, "getProperty", "(Ljava/lang/String;)Ljava/lang/String;");
    if (get_prop == NULL) { (*e)->ExceptionClear(e); return 0; }
    jstring jkey = (*e)->NewStringUTF(e, key);
    jstring jval = (jstring)(*e)->CallStaticObjectMethod(e, sys, get_prop, jkey);
    if ((*e)->ExceptionCheck(e)) { (*e)->ExceptionClear(e); return 0; }
    int out = 0;
    if (jval != NULL) {
        const char *chars = (*e)->GetStringUTFChars(e, jval, NULL);
        if (chars != NULL) { out = atoi(chars); (*e)->ReleaseStringUTFChars(e, jval, chars); }
    }
    return out;
}

JNIEXPORT void JNICALL Java_org_lwjgl_glfw_GLFW_nativeInitializeGLFWNativeBridge(JNIEnv *e, jclass c) {
    int w = java_int_prop(e, "glfwstub.windowWidth");
    int h = java_int_prop(e, "glfwstub.windowHeight");
    if (w <= 0 || h <= 0) {
        pthread_mutex_lock(&state_lock);
        if (native_window != NULL) {
            w = ANativeWindow_getWidth(native_window);
            h = ANativeWindow_getHeight(native_window);
        }
        pthread_mutex_unlock(&state_lock);
    }
    if (w <= 0 || h <= 0) { w = 1280; h = 720; }
    jfieldID fw = (*e)->GetStaticFieldID(e, c, "mGLFWWindowWidth", "I");
    jfieldID fh = (*e)->GetStaticFieldID(e, c, "mGLFWWindowHeight", "I");
    if (fw != NULL) (*e)->SetStaticIntField(e, c, fw, w);
    if (fh != NULL) (*e)->SetStaticIntField(e, c, fh, h);
    if ((*e)->ExceptionCheck(e)) (*e)->ExceptionClear(e);
}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSendData(JNIEnv *e,jclass c,jboolean android,jint type,jstring data){(void)e;(void)c;(void)android;(void)type;(void)data;}
JNIEXPORT jboolean JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSetInputReady(JNIEnv *e,jclass c,jboolean ready){(void)e;(void)c;pthread_mutex_lock(&state_lock);input_ready=ready?1:0;pthread_mutex_unlock(&state_lock);return ready;}
JNIEXPORT jstring JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeClipboard(JNIEnv *e,jclass c,jint action,jbyteArray copy){(void)c;pthread_mutex_lock(&state_lock);if(action==2000&&copy!=NULL){jsize n=(*e)->GetArrayLength(e,copy);if(n>(jsize)(sizeof(clipboard_text)-1))n=(jsize)(sizeof(clipboard_text)-1);(*e)->GetByteArrayRegion(e,copy,0,n,(jbyte*)clipboard_text);clipboard_text[n]='\0';}char result[sizeof(clipboard_text)];memcpy(result,clipboard_text,sizeof(result));pthread_mutex_unlock(&state_lock);return (*e)->NewStringUTF(e,action==2001?result:"");}
JNIEXPORT void JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeSetGrabbing(JNIEnv *e,jclass c,jboolean grab){(void)e;(void)c;pthread_mutex_lock(&state_lock);cursor_grabbed=grab?1:0;pthread_mutex_unlock(&state_lock);}
JNIEXPORT jobject JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeCreateGamepadButtonBuffer(JNIEnv *e,jclass c){(void)c;return (*e)->NewDirectByteBuffer(e,gamepad_buttons,(jlong)sizeof(gamepad_buttons));}
JNIEXPORT jobject JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeCreateGamepadAxisBuffer(JNIEnv *e,jclass c){(void)c;return (*e)->NewDirectByteBuffer(e,gamepad_axes,(jlong)sizeof(gamepad_axes));}
JNIEXPORT jboolean JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeEnableGamepadDirectInput(JNIEnv *e,jclass c){(void)e;(void)c;return JNI_FALSE;}
JNIEXPORT jfloat JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeGetAndroidDPI(JNIEnv *e,jclass c){(void)e;(void)c;return 1.0f;}
JNIEXPORT jboolean JNICALL Java_org_lwjgl_glfw_CallbackBridge_nativeNotifyLauncher(JNIEnv *e,jclass c,jint type,jintArray action){(void)e;(void)c;(void)type;(void)action;return JNI_FALSE;}
