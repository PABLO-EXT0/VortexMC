package space.vortexmc.client.hud;

import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.resources.Identifier;
import space.vortexmc.client.config.HudElementSettings;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.hud.HudPlacement.Box;
import space.vortexmc.client.speedtest.SpeedTestFeature;
import space.vortexmc.client.ui.VxDraw;

/** Draws HUD parts in the game through Fabric's HUD registry, and places them the same way the editor does. */
public final class HudRenderer {
    private HudRenderer() {
    }

    /** Adds every HUD part to the Fabric HUD registry. */
    static void register() {
        for (HudElement element : HudElements.all()) {
            HudElementRegistry.addLast(Identifier.fromNamespaceAndPath(VxDraw.NAMESPACE, element.id()), new Layer(element));
        }
    }

    /**
     * True while the HUD must not draw: F1 hides the GUI, the F3 overlay is open, the editor is on screen, or a speed
     * test screen is open (the panels are see-through, so the HUD would show through them).
     */
    static boolean suppressed(Minecraft mc) {
        return mc.gui.hud.isHidden()
            || mc.getDebugOverlay().showDebugScreen()
            || mc.gui.screen() instanceof HudEditorScreen
            || SpeedTestFeature.isOnScreen();
    }

    /** Draws one element in the game if it is enabled and allowed here. */
    static void drawInGame(HudElement element, GuiGraphicsExtractor g) {
        Minecraft mc = Minecraft.getInstance();
        if (suppressed(mc) || !element.group().isAvailable(FeatureGroup.inOwnWorld(mc)) || element.hiddenByGame()) {
            return;
        }
        HudElementSettings settings = HudElements.settings(element);
        if (!settings.enabled) {
            return;
        }
        drawAt(element, settings, g, 1F);
    }

    /** The box an element occupies on the current GUI screen, using the same placement as the game. */
    static Box boxOf(HudElement element, HudElementSettings settings, int screenW, int screenH) {
        int w = HudPlacement.scaled(element.width(), settings.scale);
        int h = HudPlacement.scaled(element.height(), settings.scale);
        return HudPlacement.resolve(settings, screenW, screenH, w, h);
    }

    /** Draws an element at its placement with its scale, and returns the box it occupies. */
    static Box drawAt(HudElement element, HudElementSettings settings, GuiGraphicsExtractor g, float opacity) {
        Box box = boxOf(element, settings, g.guiWidth(), g.guiHeight());
        g.pose().pushMatrix();
        g.pose().translate(box.x(), box.y());
        g.pose().scale(settings.scale, settings.scale);
        element.draw(g, opacity);
        g.pose().popMatrix();
        return box;
    }

    /** Adapter from one HUD part to Fabric's HUD element interface. */
    static final class Layer implements net.fabricmc.fabric.api.client.rendering.v1.hud.HudElement {
        private final HudElement element;

        Layer(HudElement element) {
            this.element = element;
        }

        @Override
        public void extractRenderState(GuiGraphicsExtractor graphics) {
            drawInGame(element, graphics);
        }
    }
}
