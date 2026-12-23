package space.vortexmc.client.cheats;

import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;

/**
 * The client side of the cheats: makes sure nothing stays on once the world is no longer the player's own, redraws
 * the level when X-ray changes, and clears everything on join and disconnect.
 */
final class CheatClient {
    private static boolean lastXray;

    private CheatClient() {
    }

    /** Registers the client tick and the connection events. */
    static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(CheatClient::tick);
        ClientPlayConnectionEvents.JOIN.register((handler, sender, client) -> Cheats.clear());
        ClientPlayConnectionEvents.DISCONNECT.register((handler, client) -> Cheats.clear());
    }

    private static void tick(Minecraft mc) {
        if (!Cheats.allowed()) {
            boolean wasOn = Cheats.clear();
            if (wasOn && mc.level != null) {
                mc.gui.hud.setOverlayMessage(Component.translatable("vortexclient.cheat.off_shared"), false);
            }
        }
        boolean xray = Cheats.isOn(Cheat.XRAY);
        if (xray != lastXray) {
            lastXray = xray;
            mc.levelExtractor.allChanged();
        }
    }
}
