#include <jni.h>
#include <dlfcn.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

/* OpenJDK's public launcher entry point exported by libjli.so. */
typedef int (*JLI_Launch_fn)(int, char **, int, const char **, int, const char **,
                             const char *, const char *, const char *, const char *,
                             jboolean, jboolean, jboolean, jint);

JNIEXPORT jint JNICALL
Java_space_vortexmc_android_JavaRuntimeService_launchCheck(JNIEnv *env, jclass cls,
                                                              jstring runtime_root, jstring class_path, jstring report, jboolean fabric) {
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

    const char *cp = (*env)->GetStringUTFChars(env, class_path, NULL);
    if (!cp) return -105;
    const char *output = (*env)->GetStringUTFChars(env, report, NULL);
    if (!output) {
        (*env)->ReleaseStringUTFChars(env, class_path, cp);
        return -106;
    }
    // Bionic uses the Android linker namespace, not later LD_LIBRARY_PATH updates.
    char logfile[4096];
    if (snprintf(logfile, sizeof(logfile), "%s.log", output) < (int)sizeof(logfile)) {
        freopen(logfile, "w", stderr);
        freopen(logfile, "a", stdout);
    }
    const char *deps[] = { "server/libjvm.so", "libjava.so", "libnet.so" };
    for (int i = 0; i < 3; i++) {
        char path[4096];
        if (snprintf(path, sizeof(path), "%s/%s", lib_dir, deps[i]) >= (int)sizeof(path)
                || !dlopen(path, RTLD_NOW | RTLD_GLOBAL)) {
            fprintf(stderr, "Runtime dependency %s failed: %s", deps[i], dlerror());
            fflush(stderr);
            (*env)->ReleaseStringUTFChars(env, report, output);
            (*env)->ReleaseStringUTFChars(env, class_path, cp);
            return -110 - i;
        }
    }
    char *argv[] = { java_path, "-Xms16m", "-Xmx128m", "-cp", (char *)cp,
                     "VortexCheck", (char *)output, fabric ? "fabric" : "vanilla", NULL };
    int status = launch(8, argv, 0, NULL, 0, NULL, "21", "21", "java", "java",
                        JNI_FALSE, JNI_FALSE, JNI_FALSE, 0);
    fflush(NULL);
    (*env)->ReleaseStringUTFChars(env, report, output);
    (*env)->ReleaseStringUTFChars(env, class_path, cp);
    // Keep libjli loaded until the private process exits.
    return status;
}
