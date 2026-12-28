import java.lang.reflect.Method;
import org.lwjgl.glfw.GLFW;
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

    private static void waitForEdges(int[] edges, int index) throws Exception {
        long until = System.nanoTime() + 20_000_000_000L;
        while (edges[index] != 3 && System.nanoTime() < until) {
            GLFW.glfwPollEvents();
            Thread.sleep(10);
        }
        if (edges[index] != 3) throw new IllegalStateException("Missing input edges");
    }

    private static void exerciseTouch(long window) throws Exception {
        int[] edges = new int[2];
        GLFW.glfwSetMouseButtonCallback(window, (handle, button, action, mods) -> {
            if (button == 0 && action == 1) edges[0] = 1;
            if (button == 0 && action == 0 && edges[0] == 1) edges[0] = 3;
        });
        GLFW.glfwSetKeyCallback(window, (handle, key, scancode, action, mods) -> {
            if (key == 32 && action == 1) edges[1] = 1;
            if (key == 32 && action == 0 && edges[1] == 1) edges[1] = 3;
        });
        GLFW.glfwSetInputMode(window, GLFW.GLFW_CURSOR, GLFW.GLFW_CURSOR_NORMAL);
        GLFW.glfwPollEvents();
        stage("WAIT_MENU_TAP");
        waitForEdges(edges, 0);
        stage("MENU_TAP_OK");
        StringBuilder typed = new StringBuilder();
        GLFW.glfwSetCharCallback(window, (handle,cp) -> typed.appendCodePoint(cp));
        stage("WAIT_TEXT");
        long deadline=System.nanoTime()+25_000_000_000L;
        while(typed.length()<6 && System.nanoTime()<deadline) {
            GLFW.glfwPollEvents();
            Thread.sleep(10);
        }
        if (!typed.toString().equals("Vortex")) throw new IllegalStateException("Unexpected text input");
        stage("TEXT_OK");
        GLFW.glfwSetInputMode(window, GLFW.GLFW_CURSOR, GLFW.GLFW_CURSOR_DISABLED);
        stage("WAIT_JUMP");
        waitForEdges(edges, 1);
        stage("JUMP_OK");
        GLFW.glfwSetInputMode(window, GLFW.GLFW_CURSOR, GLFW.GLFW_CURSOR_NORMAL);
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
            exerciseTouch(window);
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
