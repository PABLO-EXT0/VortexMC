package space.vortexmc.client.speedtest;

import java.util.ArrayList;
import java.util.List;
import java.util.function.ToIntFunction;

/** Word wrapping for the speed test's panels. Pure: the width of a line comes from a callback. */
final class Wrap {
    private Wrap() {
    }

    /**
     * Splits {@code text} into lines no wider than {@code maxWidth} pixels, breaking at spaces. A single word wider
     * than the limit stays on its own line. Each "->" is kept with the words either side of it, so a line never ends
     * in an arrow.
     */
    static List<String> lines(String text, int maxWidth, ToIntFunction<String> measure) {
        List<String> lines = new ArrayList<>();
        StringBuilder line = new StringBuilder();
        for (String word : joinArrows(text.split(" "))) {
            String candidate = line.isEmpty() ? word : line + " " + word;
            if (!line.isEmpty() && measure.applyAsInt(candidate) > maxWidth) {
                lines.add(line.toString());
                line = new StringBuilder(word);
            } else {
                line = new StringBuilder(candidate);
            }
        }
        if (!line.isEmpty()) {
            lines.add(line.toString());
        }
        return lines;
    }

    /**
     * Glues each "->" to the words either side of it, so a wrap never leaves an arrow at the end of a line
     * ("ON ->" / "OFF"). Other words are returned unchanged.
     */
    static List<String> joinArrows(String[] words) {
        List<String> tokens = new ArrayList<>();
        for (String word : words) {
            int last = tokens.size() - 1;
            if (last >= 0 && (word.equals("->") || tokens.get(last).endsWith("->"))) {
                tokens.set(last, tokens.get(last) + " " + word);
            } else {
                tokens.add(word);
            }
        }
        return tokens;
    }
}
