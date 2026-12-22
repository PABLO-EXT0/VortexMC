package space.vortexmc.client.speedtest;

import net.minecraft.network.chat.Component;

/** Translated text for the speed test, from the {@code vortexclient.speedtest.*} keys in en_us.json. */
final class Text {
    private Text() {
    }

    static String tr(String key, Object... args) {
        return Component.translatable(key, args).getString();
    }
}
