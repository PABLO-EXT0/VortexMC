#include <jni.h>
#include <unistd.h>
#include <dlfcn.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

/* OpenJDK's public launcher entry point exported by libjli.so. */
typedef int (*JLI_Launch_fn)(int, char **, int, const char **, int, const char **,
                             const char *, const char *, const char *, const char *,
                             jboolean, jboolean, jboolean, jint);

JNIEXPORT jint JNICALL
Java_space_vortexmc_android_JavaRuntimeService_launch(JNIEnv *env, jclass cls,
        jstring runtime_root, jobjectArray args, jstring report, jstring home, jstring natives) {
    (void) cls;
    if (runtime_root == NULL) return -100;
    const char *root = (*env)->GetStringUTFChars(env, runtime_root, NULL);
    if (root == NULL) return -101;

    char lib_dir[4096];
    char server_dir[4096];
    char jli_path[4096];
    char java_path[4096];
    size_t n = strlen(root);
    int good = n + sizeof("/lib") <= sizeof(lib_dir) &&
               n + sizeof("/lib/server") <= sizeof(server_dir) &&
               n + sizeof("/lib/libjli.so") <= sizeof(jli_path) &&
               n + sizeof("/bin/java") <= sizeof(java_path);
    if (!good) {
        (*env)->ReleaseStringUTFChars(env, runtime_root, root);
        return -102;
    }
    strcpy(lib_dir, root); strcat(lib_dir, "/lib");
    strcpy(server_dir, root); strcat(server_dir, "/lib/server");
    strcpy(jli_path, root); strcat(jli_path, "/lib/libjli.so");
    strcpy(java_path, root); strcat(java_path, "/bin/java");
    (*env)->ReleaseStringUTFChars(env, runtime_root, root);

    /* Reacquire the UTF path for environment setup after validating buffer sizes. */
    root = (*env)->GetStringUTFChars(env, runtime_root, NULL);
    if (root == NULL) return -101;
    setenv("JAVA_HOME", root, 1);
    setenv("LD_LIBRARY_PATH", server_dir, 1);
    setenv("PATH", lib_dir, 1);
    unsetenv("CLASSPATH");
    unsetenv("JDK_JAVA_OPTIONS");

    void *handle = dlopen(jli_path, RTLD_NOW | RTLD_LOCAL);
    (*env)->ReleaseStringUTFChars(env, runtime_root, root);
    if (handle == NULL) return -103;
    JLI_Launch_fn launch = (JLI_Launch_fn)dlsym(handle, "JLI_Launch");
    if (launch == NULL) { dlclose(handle); return -104; }

    if (report) {
        const char *output = (*env)->GetStringUTFChars(env, report, NULL);
        if (!output) return -106;
        char logfile[4096];
        if (snprintf(logfile, sizeof(logfile), "%s.log", output) < (int)sizeof(logfile)) {
            freopen(logfile, "w", stderr);
            freopen(logfile, "a", stdout);
        }
        (*env)->ReleaseStringUTFChars(env, report, output);
    } else {
        if (!home || !natives) return -107;
        const char *dir = (*env)->GetStringUTFChars(env, home, NULL);
        if (!dir) return -107;
        int error = chdir(dir);
        setenv("HOME", dir, 1);
        setenv("MG_DIR_PATH", dir, 1);
        setenv("AMETHYST_RENDERER", "opengles_mobileglues", 1);
        char logfile[4096];
        if (!error && snprintf(logfile, sizeof(logfile), "%s/vortex-jvm.log", dir) < (int)sizeof(logfile)) {
            freopen(logfile, "w", stderr);
            freopen(logfile, "a", stdout);
        }
        char cfg[4096];
        if (!error && snprintf(cfg, sizeof(cfg), "%s/config.json", dir) < (int)sizeof(cfg)
                && access(cfg, F_OK) != 0) {
            FILE *fp = fopen(cfg, "w");
            if (fp != NULL) {
                fputs("{\"enableANGLE\":0,\"ignoreError\":0,\"enableExtComputeShader\":0,\"enableExtTimerQuery\":0,\"enableExtDirectStateAccess\":0,\"maxGlslCacheSize\":32,\"angleDepthClearFixMode\":0,\"bufferCoherentAsFlush\":1}\n", fp);
                fclose(fp);
            }
        }
        (*env)->ReleaseStringUTFChars(env, home, dir);
        if (error) return -107;
        const char *libs = (*env)->GetStringUTFChars(env, natives, NULL);
        if (!libs) return -108;
        setenv("POJAV_NATIVEDIR", libs, 1);
        (*env)->ReleaseStringUTFChars(env, natives, libs);
    }
    // Bionic needs explicit preload before the Java launcher resolves dependencies.
    const char *deps[] = { "server/libjvm.so", "libjava.so", "libnet.so" };
    for (int i = 0; i < 3; i++) {
        char path[4096];
        if (snprintf(path, sizeof(path), "%s/%s", lib_dir, deps[i]) >= (int)sizeof(path)
                || !dlopen(path, RTLD_NOW | RTLD_GLOBAL)) {
            fprintf(stderr, "Runtime dependency %s failed: %s", deps[i], dlerror());
            fflush(stderr);
            return -110 - i;
        }
    }
    int count = (*env)->GetArrayLength(env, args);
    if (count < 1 || count > 128) return -120;
    char *argv[130] = { java_path };
    char *owned[128] = {0};
    int status = -121;
    for (int i = 0; i < count; i++) {
        jstring arg = (*env)->GetObjectArrayElement(env, args, i);
        if (!arg) goto cleanup;
        const char *text = (*env)->GetStringUTFChars(env, arg, NULL);
        if (!text) goto cleanup;
        owned[i] = argv[i+1] = strdup(text);
        (*env)->ReleaseStringUTFChars(env, arg, text);
        (*env)->DeleteLocalRef(env, arg);
        if (!owned[i]) goto cleanup;
    }
    status = launch(count + 1, argv, 0, NULL, 0, NULL, "21", "21", "java", "java",
                    JNI_FALSE, JNI_FALSE, JNI_FALSE, 0);
    fflush(NULL);
cleanup:
    for (int i = 0; i < count; i++) free(owned[i]);
    return status;
}
