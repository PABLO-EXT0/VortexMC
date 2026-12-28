import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;

/** Diagnostic-only Java 21 entry point, compiled into androidTest assets. */
public final class VortexWindowCheck {
    private static Path report;
    private static String currentStage = "JVM_STARTED";

    private static void stage(String value) throws Exception {
        currentStage = value;
        Files.writeString(report, value + "\n", java.nio.charset.StandardCharsets.UTF_8,
                java.nio.file.StandardOpenOption.CREATE, java.nio.file.StandardOpenOption.APPEND);
    }

    private static Object call(Class<?> type, String name, Class<?>[] signature, Object... args) throws Exception {
        Method method = type.getMethod(name, signature);
        return method.invoke(null, args);
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 1) throw new IllegalArgumentException("Missing diagnostic report path");
        report = Path.of(args[0]);
        stage("JVM_STARTED");
        if (Runtime.version().feature() != 21) throw new IllegalStateException("Expected Java 21");

        long window = 0;
        Class<?> glfw = null;
        try {
            glfw = Class.forName("org.lwjgl.glfw.GLFW");
            Class<?> gl = Class.forName("org.lwjgl.opengl.GL");
            Class<?> gl11 = Class.forName("org.lwjgl.opengl.GL11");
            stage("GLFW_INIT");
            if (!((Boolean) call(glfw, "glfwInit", new Class<?>[0])))
                throw new IllegalStateException("GLFW initialization failed");

            call(glfw, "glfwDefaultWindowHints", new Class<?>[0]);
            window = (Long) call(glfw, "glfwCreateWindow",
                    new Class<?>[]{int.class, int.class, CharSequence.class, long.class, long.class},
                    64, 64, "Vortex window check", 0L, 0L);
            if (window == 0) throw new IllegalStateException("GLFW window/context creation failed");
            stage("WINDOW_CREATED");
            call(glfw, "glfwMakeContextCurrent", new Class<?>[]{long.class}, window);
            call(gl, "createCapabilities", new Class<?>[0]);
            stage("GL_CONTEXT_CURRENT");

            call(gl11, "glViewport", new Class<?>[]{int.class, int.class, int.class, int.class}, 0, 0, 64, 64);
            call(gl11, "glClearColor", new Class<?>[]{float.class, float.class, float.class, float.class},
                    0.2f, 0.4f, 0.6f, 1.0f);
            call(gl11, "glClear", new Class<?>[]{int.class}, 0x00004000);
            call(gl11, "glFinish", new Class<?>[0]);
            ByteBuffer pixel = ByteBuffer.allocateDirect(4);
            call(gl11, "glReadPixels", new Class<?>[]{int.class, int.class, int.class, int.class,
                            int.class, int.class, ByteBuffer.class}, 32, 32, 1, 1, 0x1908, 0x1401, pixel);
            int red = pixel.get(0) & 0xff;
            int green = pixel.get(1) & 0xff;
            int blue = pixel.get(2) & 0xff;
            if (Math.abs(red - 51) > 8 || Math.abs(green - 102) > 8 || Math.abs(blue - 153) > 8)
                throw new IllegalStateException("Rendered pixel did not match clear color");
            if ((Integer) call(gl11, "glGetError", new Class<?>[0]) != 0)
                throw new IllegalStateException("OpenGL reported an error");
            stage("PIXEL_READBACK_OK");

            call(glfw, "glfwSwapBuffers", new Class<?>[]{long.class}, window);
            call(glfw, "glfwPollEvents", new Class<?>[0]);
            stage("PASSED");
        } catch (Exception | LinkageError failure) {
            stage("FAILED_" + currentStage + "_" + failure.getClass().getSimpleName());
            throw failure;
        } finally {
            if (glfw != null) {
                if (window != 0) call(glfw, "glfwDestroyWindow", new Class<?>[]{long.class}, window);
                call(glfw, "glfwTerminate", new Class<?>[0]);
            }
        }
    }
}
