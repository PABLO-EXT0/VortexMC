import java.nio.file.Files;
import java.nio.file.Path;
import java.lang.reflect.Modifier;

/** Runs under downloaded OpenJDK, outside Android's ART process. */
public final class VortexCheck {
    public static void main(String[] args) throws Exception {
        if (Runtime.version().feature() != 21) throw new IllegalStateException("Java 21 required");
        String result = "Java 21";
        if (args[1].equals("fabric")) {
            ClassLoader loader = VortexCheck.class.getClassLoader();
            Class<?> entry = Class.forName("net.fabricmc.loader.impl.launch.knot.KnotClient", false, loader);
            if (!Modifier.isStatic(entry.getMethod("main", String[].class).getModifiers()))
                throw new IllegalStateException("Missing Fabric entry point");
            Class.forName("org.objectweb.asm.ClassReader", false, loader);
            Class.forName("org.spongepowered.asm.mixin.Mixin", false, loader);
            result += " + Fabric";
        }
        Files.writeString(Path.of(args[0]), result);
    }
}
