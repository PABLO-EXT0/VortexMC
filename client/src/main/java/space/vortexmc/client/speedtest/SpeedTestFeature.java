package space.vortexmc.client.speedtest;

import java.util.List;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.network.chat.Component;
import space.vortexmc.client.cheats.Cheat;
import space.vortexmc.client.cheats.Cheats;
import space.vortexmc.client.feature.FeatureGroup;
import space.vortexmc.client.speedtest.SpeedTestSequence.Outcome;
import space.vortexmc.client.speedtest.SpeedTestSequence.StopReason;
import space.vortexmc.client.ui.VxButton;
import space.vortexmc.client.ui.VxTheme;

/**
 * The speed test: entry points, the link between the screens and the run, and the guards that keep test values
 * from ever being saved. The run itself lives in {@link SpeedTestSession}.
 *
 * <p>Runs only in the player's own world (see {@link FeatureGroup#OWN_WORLD_ONLY}); anywhere else the intro explains
 * that it works in your own worlds only.
 */
public final class SpeedTestFeature {
    private static SpeedTestSession session;
    private static boolean reopenIntroOnWorldLoad;

    private SpeedTestFeature() {
    }

    /** Registers the speed test's entry point, world events and tick. */
    public static void init() {
        ClientTickEvents.END_CLIENT_TICK.register(SpeedTestFeature::tick);
        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) -> onDisconnect());
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> onGameClosing());
        ScreenEvents.AFTER_INIT.register((mc, screen, w, h) -> addPauseMenuButton(screen, h));
    }

    /** True while the speed test's intro, running panel or result is the open screen. */
    public static boolean isOnScreen() {
        Screen screen = Minecraft.getInstance().gui.screen();
        return screen instanceof SpeedTestScreens.Intro
            || screen instanceof SpeedTestScreens.Run
            || screen instanceof SpeedTestScreens.ResultScreen;
    }

    /** Opens the speed test intro on top of {@code parent}. Ignored while a run is active. */
    public static void open(Screen parent) {
        Minecraft mc = Minecraft.getInstance();
        if (isActive()) {
            return;
        }
        mc.gui.setScreen(new SpeedTestScreens.Intro(parent));
    }

    /** Called on every frame, before the level is drawn. Drives the run's timing and camera. */
    public static void onFrame() {
        SpeedTestSession current = session;
        if (current == null || current.state() != SpeedTestSession.State.RUNNING) {
            return;
        }
        try {
            current.onFrame(System.nanoTime());
        } catch (RuntimeException e) {
            SpeedTestSession.LOGGER.error("Speed test failed, restoring settings", e);
            current.cancel(StopReason.ERROR);
        }
    }

    /**
     * Called before the game saves its options. A run in progress is stopped and any tuned value not yet kept is
     * undone first, so options.txt always gets the player's own values.
     */
    public static void beforeOptionsSave() {
        SpeedTestSession current = session;
        if (current == null) {
            return;
        }
        if (current.state() == SpeedTestSession.State.RUNNING) {
            current.cancel(StopReason.SAVING_OPTIONS);
        } else if (current.state() == SpeedTestSession.State.AWAITING_DECISION) {
            current.undo();
        }
        if (current.state() != SpeedTestSession.State.AWAITING_DECISION) {
            session = null;
        }
    }

    /**
     * Start pressed on the intro. Only runs in the player's own world. XRAY, FULL_BRIGHT and MOB_FINDER change what is
     * drawn, so they are switched off first; the session then waits for the chunks to rebuild before it measures.
     */
    static void start() {
        Minecraft mc = Minecraft.getInstance();
        if (isActive() || mc.player == null || !FeatureGroup.OWN_WORLD_ONLY.isAvailable(FeatureGroup.inOwnWorld(mc))) {
            return;
        }
        for (Cheat cheat : List.of(Cheat.XRAY, Cheat.FULL_BRIGHT, Cheat.MOB_FINDER)) {
            if (Cheats.isOn(cheat)) {
                Cheats.toggle(cheat);
            }
        }
        session = SpeedTestSession.begin(mc, mc.options, targetFps(mc));
    }

    /** The intro's "Open a world": vanilla's world select, then the intro again once the player is in a world. */
    static void openWorldSelect(Screen parent) {
        reopenIntroOnWorldLoad = true;
        Minecraft.getInstance().gui.setScreen(new SelectWorldScreen(parent));
    }

    /** Called by the session when a run ends. Shows the result, or a message when no screen can be shown. */
    static void onRunFinished(SpeedTestSession finished) {
        Minecraft mc = Minecraft.getInstance();
        if (finished.state() == SpeedTestSession.State.AWAITING_DECISION) {
            showResult(mc, finished);
            return;
        }
        boolean screenUsable = mc.level != null && mc.player != null && mc.player.isAlive()
            && (mc.gui.screen() == null || mc.gui.screen() == finished.runScreen());
        Outcome outcome = finished.result().outcome();
        boolean stoppedByPlayer = outcome == Outcome.CANCELLED && !showsScreenWhenStopped(finished.stopReason());
        if (screenUsable && !stoppedByPlayer) {
            showResult(mc, finished);
        } else if (outcome == Outcome.CANCELLED) {
            mc.gui.hud.setOverlayMessage(Component.translatable("vortexclient.speedtest.result.overlay_stopped"), false);
        }
    }

    private static boolean showsScreenWhenStopped(StopReason reason) {
        return reason == StopReason.ESCAPE || reason == StopReason.WINDOW_FOCUS
            || reason == StopReason.MINIMISED || reason == StopReason.ERROR;
    }

    private static void showResult(Minecraft mc, SpeedTestSession finished) {
        SpeedTestScreens.ResultScreen screen = new SpeedTestScreens.ResultScreen(finished);
        finished.attachResultScreen(screen);
        mc.gui.setScreen(screen);
    }

    private static boolean isActive() {
        return session != null && session.state() != SpeedTestSession.State.FINISHED;
    }

    private static void tick(Minecraft mc) {
        SpeedTestSession current = session;
        if (current != null && current.state() == SpeedTestSession.State.AWAITING_DECISION) {
            LocalPlayer player = mc.player;
            if (mc.level == null || player == null || player.isDeadOrDying()) {
                current.undo();
                mc.gui.hud.setOverlayMessage(Component.translatable("vortexclient.speedtest.result.discarded"), false);
            } else if (mc.gui.screen() != current.resultScreen()) {
                current.undo();
                mc.gui.hud.setOverlayMessage(Component.translatable("vortexclient.speedtest.result.discarded"), false);
            }
        }
        if (current != null && current.state() == SpeedTestSession.State.FINISHED) {
            session = null;
        }
        tickReopenIntro(mc);
    }

    private static void tickReopenIntro(Minecraft mc) {
        if (!reopenIntroOnWorldLoad) {
            return;
        }
        ClientLevel level = mc.level;
        if (level != null) {
            if (!mc.hasSingleplayerServer()) {
                reopenIntroOnWorldLoad = false;
            } else if (mc.gui.screen() == null) {
                reopenIntroOnWorldLoad = false;
                mc.gui.setScreen(new SpeedTestScreens.Intro(null));
            }
        } else if (mc.gui.screen() instanceof TitleScreen) {
            reopenIntroOnWorldLoad = false;
        }
    }

    private static void onDisconnect() {
        reopenIntroOnWorldLoad = false;
        SpeedTestSession current = session;
        if (current == null) {
            return;
        }
        if (current.state() == SpeedTestSession.State.RUNNING) {
            current.cancel(StopReason.DISCONNECTED);
        } else {
            current.undo();
        }
        session = null;
    }

    private static void onGameClosing() {
        SpeedTestSession current = session;
        session = null;
        if (current != null) {
            current.abort(StopReason.GAME_CLOSING);
        }
    }

    private static void addPauseMenuButton(Screen screen, int height) {
        if (!(screen instanceof PauseScreen)) {
            return;
        }
        VxButton button = new VxButton(8, height - 30, 120, 22,
            Component.translatable("vortexclient.speedtest.title"), VxButton.Style.GLASS,
            VxTheme.today().accent(),
            b -> open(screen));
        Screens.getWidgets(screen).add(button);
    }

    private static int targetFps(Minecraft mc) {
        var monitor = mc.getWindow().findBestMonitor();
        if (monitor == null || monitor.currentMode() == null) {
            return 60;
        }
        float rate = monitor.currentMode().getRefreshRate();
        return rate >= 1F ? Math.round(rate) : 60;
    }
}
