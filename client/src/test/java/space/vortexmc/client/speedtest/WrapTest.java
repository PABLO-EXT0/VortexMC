package space.vortexmc.client.speedtest;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.util.List;
import org.junit.jupiter.api.Test;

class WrapTest {
    /** Five pixels a character, like a fixed-width font. */
    private static int measure(String text) {
        return text.length() * 5;
    }

    @Test
    void shortTextStaysOnOneLine() {
        assertEquals(List.of("Clouds: Fancy -> Fast"), Wrap.lines("Clouds: Fancy -> Fast", 200, WrapTest::measure));
    }

    @Test
    void breaksAtSpacesWhenTooWide() {
        assertEquals(List.of("one two", "three"), Wrap.lines("one two three", 40, WrapTest::measure));
    }

    @Test
    void arrowStaysWithItsValues() {
        // "Entity Shadows: ON -> OFF" at 25 chars: 8 chars fit a line, so the wrap must not split "ON -> OFF".
        List<String> lines = Wrap.lines("Entity Shadows: ON -> OFF", 60, WrapTest::measure);
        assertEquals(List.of("Entity", "Shadows:", "ON -> OFF"), lines);
    }

    @Test
    void neverEndsALineInAnArrow() {
        for (String line : Wrap.lines("Biome Blend: 5x5 (Normal) -> OFF (Fastest)", 70, WrapTest::measure)) {
            assertEquals(false, line.endsWith("->"), line);
        }
    }

    @Test
    void emptyTextGivesNoLines() {
        assertEquals(List.of(), Wrap.lines("", 100, WrapTest::measure));
    }

    @Test
    void aWordWiderThanTheLimitStaysWhole() {
        assertEquals(List.of("Supercalifragilistic", "x"), Wrap.lines("Supercalifragilistic x", 40, WrapTest::measure));
    }
}
