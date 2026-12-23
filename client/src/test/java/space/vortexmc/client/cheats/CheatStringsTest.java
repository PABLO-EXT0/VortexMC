package space.vortexmc.client.cheats;

import static org.junit.jupiter.api.Assertions.assertTrue;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.stream.Stream;
import org.junit.jupiter.api.Test;

/** Every cheat has its strings in en_us.json, and every translation key used by the cheats package exists there. */
class CheatStringsTest {
    private static final Path LANG = Path.of("src/main/resources/assets/vortexclient/lang/en_us.json");
    private static final Path CHEATS_SOURCES = Path.of("src/main/java/space/vortexmc/client/cheats");
    /** A quoted translation key. A key that ends in a dot is only the start of a concatenated key and is skipped. */
    private static final Pattern KEY_LITERAL = Pattern.compile("\"((?:key\\.)?vortexclient\\.[a-z0-9_.]*[a-z0-9_])\"");

    private static JsonObject lang() throws IOException {
        return JsonParser.parseString(Files.readString(LANG, StandardCharsets.UTF_8)).getAsJsonObject();
    }

    @Test
    void everyCheatHasNameDescriptionAndKeyStrings() throws IOException {
        JsonObject lang = lang();
        for (Cheat cheat : Cheat.values()) {
            String name = "vortexclient.cheat." + cheat.id();
            String desc = name + ".desc";
            String key = "key.vortexclient.cheat." + cheat.id();
            assertTrue(hasText(lang, name), name + " is missing or blank");
            assertTrue(hasText(lang, desc), desc + " is missing or blank");
            assertTrue(hasText(lang, key), key + " is missing or blank");
        }
    }

    @Test
    void everyTranslationKeyUsedByTheCheatsPackageExists() throws IOException {
        JsonObject lang = lang();
        List<String> missing = new ArrayList<>();
        int used = 0;
        try (Stream<Path> files = Files.list(CHEATS_SOURCES)) {
            for (Path file : files.filter(p -> p.toString().endsWith(".java")).toList()) {
                Matcher matcher = KEY_LITERAL.matcher(Files.readString(file, StandardCharsets.UTF_8));
                while (matcher.find()) {
                    String key = matcher.group(1);
                    used++;
                    if (!lang.has(key)) {
                        missing.add(file.getFileName() + ": " + key);
                    }
                }
            }
        }
        assertTrue(used > 0, "no translation keys found in the cheats package");
        assertTrue(missing.isEmpty(), "missing from en_us.json: " + missing);
    }

    private static boolean hasText(JsonObject lang, String key) {
        return lang.has(key) && !lang.get(key).getAsString().isBlank();
    }
}
