package space.vortexmc.client.cheats;

import com.mojang.blaze3d.platform.InputConstants;
import java.util.EnumMap;
import java.util.Map;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.hud.HudFeature;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxTheme;

/**
 * Keys for the cheats: one key opens the cheats menu (B by default), and each cheat has its own key that switches it
 * on or off, unbound by default. All keys sit in the "Vortex Client" category.
 *
 * <p>Outside the player's own single-player world the keys only show a message and do nothing else. A key pressed
 * while another screen is open does nothing, so typing in chat never switches a cheat. The pause menu also gets a
 * Cheats button, above the Speed test button, while cheats are allowed.
 */
public final class CheatKeys {
    private static final int PAUSE_BUTTON_X = 8;
    private static final int PAUSE_BUTTON_Y_FROM_BOTTOM = 56;
    private static final int PAUSE_BUTTON_W = 120;
    private static final int PAUSE_BUTTON_H = 22;

    private static KeyMapping menuKey;
    private static final Map<Cheat, KeyMapping> KEYS = new EnumMap<>(Cheat.class);

    private CheatKeys() {
    }

    /** Registers the keys, the tick handler and the pause menu button. */
    public static void init() {
        KeyMapping.Category category = HudFeature.keyCategory();
        menuKey = KeyMappingHelper.registerKeyMapping(new KeyMapping("key.vortexclient.cheats_menu",
            InputConstants.Type.KEYBOARD, InputConstants.KEY_B, category));
        for (Cheat cheat : Cheat.values()) {
            KEYS.put(cheat, KeyMappingHelper.registerKeyMapping(new KeyMapping("key.vortexclient.cheat." + cheat.id(),
                InputConstants.Type.KEYBOARD, InputConstants.UNKNOWN.getValue(), category)));
        }
        ClientTickEvents.END_CLIENT_TICK.register(CheatKeys::tick);
        ScreenEvents.AFTER_INIT.register((mc, screen, w, h) -> addPauseMenuButton(screen, h));
    }

    /** True when {@code event} is the key that opens and closes the cheats menu. */
    static boolean isMenuKey(KeyEvent event) {
        return menuKey != null && menuKey.matches(event);
    }

    private static void tick(Minecraft mc) {
        while (menuKey.consumeClick()) {
            if (mc.gui.screen() != null) {
                continue;
            }
            if (Cheats.allowed()) {
                mc.gui.setScreen(new CheatsScreen(null));
            } else {
                showOnlySolo(mc);
            }
        }
        for (Cheat cheat : Cheat.values()) {
            KeyMapping key = KEYS.get(cheat);
            while (key.consumeClick()) {
                if (mc.gui.screen() == null) {
                    press(mc, cheat);
                }
            }
        }
    }

    private static void press(Minecraft mc, Cheat cheat) {
        if (!Cheats.allowed()) {
            showOnlySolo(mc);
            return;
        }
        Cheats.toggle(cheat);
        boolean on = Cheats.isOn(cheat);
        mc.gui.hud.setOverlayMessage(Component.translatable(on ? "vortexclient.cheat.toggled_on" : "vortexclient.cheat.toggled_off",
            cheat.displayName()), false);
    }

    private static void showOnlySolo(Minecraft mc) {
        mc.gui.hud.setOverlayMessage(Component.translatable("vortexclient.cheat.only_solo"), false);
    }

    private static void addPauseMenuButton(Screen screen, int height) {
        if (!(screen instanceof PauseScreen) || !Cheats.allowed()) {
            return;
        }
        VxButton button = new VxButton(PAUSE_BUTTON_X, height - PAUSE_BUTTON_Y_FROM_BOTTOM, PAUSE_BUTTON_W, PAUSE_BUTTON_H,
            Component.translatable("vortexclient.cheats.button"), VxButton.Style.GLASS,
            VxTheme.today().accent(),
            b -> Minecraft.getInstance().gui.setScreen(new CheatsScreen(screen)));
        Screens.getWidgets(screen).add(button);
    }
}
