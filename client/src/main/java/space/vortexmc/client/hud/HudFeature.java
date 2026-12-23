package space.vortexmc.client.hud;

import com.mojang.blaze3d.platform.InputConstants;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.resources.Identifier;
import space.vortexmc.client.ui.VxDraw;

/**
 * HUD overlay feature: draws the enabled HUD parts through Fabric's HUD registry and opens the layout editor from
 * the Right Shift key (rebindable under "Vortex Client").
 */
public final class HudFeature {
    private static final KeyMapping.Category CATEGORY =
        KeyMapping.Category.register(Identifier.fromNamespaceAndPath(VxDraw.NAMESPACE, "vortex"));
    private static KeyMapping editorKey;

    private HudFeature() {
    }

    /** Registers the HUD parts, the editor key and its tick handler. */
    public static void init() {
        editorKey = KeyMappingHelper.registerKeyMapping(new KeyMapping(
            "key.vortexclient.hud_editor", InputConstants.Type.KEYBOARD, InputConstants.KEY_RSHIFT, CATEGORY));
        HudRenderer.register();
        ClientTickEvents.END_CLIENT_TICK.register(HudFeature::tick);
    }

    /** Opens the HUD layout editor on top of {@code parent}. The game keeps running under it. */
    public static void openEditor(Screen parent) {
        Minecraft.getInstance().gui.setScreen(new HudEditorScreen(parent));
    }

    /** The key category shared by every Vortex Client key, so the cheats keys sit beside the editor key. */
    public static KeyMapping.Category keyCategory() {
        return CATEGORY;
    }

    /** The key that opens and closes the editor. Null before {@link #init()}. */
    static KeyMapping editorKey() {
        return editorKey;
    }

    private static void tick(Minecraft mc) {
        while (editorKey.consumeClick()) {
            if (mc.gui.screen() == null) {
                openEditor(null);
            }
        }
    }
}
