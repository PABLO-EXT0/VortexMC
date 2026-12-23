package space.vortexmc.client.hud;

import java.util.HashSet;
import java.util.List;
import java.util.Set;
import space.vortexmc.client.VortexClient;
import space.vortexmc.client.cheats.ActiveCheatsHudElement;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.config.VortexConfig;

/** The HUD parts, in drawing order. */
public final class HudElements {
    private static final List<HudElement> ALL = List.of(
        new FpsHudElement(),
        new CoordinatesHudElement(),
        new KeystrokesHudElement(),
        new ActiveCheatsHudElement()
    );

    /** Ids whose defaults were already checked against the loaded settings. */
    private static final Set<String> CHECKED = new HashSet<>();

    private HudElements() {
    }

    public static List<HudElement> all() {
        return ALL;
    }

    /**
     * The saved placement of an element. An element with no entry in the settings file starts from its default
     * placement; the check runs once per element, so this stays cheap in the render loop.
     */
    public static HudElementSettings settings(HudElement element) {
        VortexConfig config = VortexClient.config();
        boolean seed = CHECKED.add(element.id()) && !config.hud().containsKey(element.id());
        HudElementSettings settings = config.element(element.id());
        if (seed) {
            HudDefaults.copyInto(settings, element.defaultPlacement());
        }
        return settings;
    }
}
