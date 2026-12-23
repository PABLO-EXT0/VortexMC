package space.vortexmc.client;

import java.nio.file.Path;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;
import space.vortexmc.client.cheats.CheatKeys;
import space.vortexmc.client.cheats.Cheats;
import space.vortexmc.client.config.VortexConfig;
import space.vortexmc.client.hud.HudFeature;
import space.vortexmc.client.speedtest.SpeedTestFeature;
import space.vortexmc.client.title.TitleFeature;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

public final class VortexClient implements ClientModInitializer {
    public static final Logger LOGGER = LoggerFactory.getLogger("VortexClient");

    private static volatile VortexConfig config;

    @Override
    public void onInitializeClient() {
        LOGGER.info("{} client initialising ({})", VortexInfo.MOD_NAME, VortexInfo.MOD_ID);
        Path file = FabricLoader.getInstance().getConfigDir().resolve(VortexConfig.FILE_NAME);
        config = VortexConfig.load(file);
        HudFeature.init();
        TitleFeature.init();
        SpeedTestFeature.init();
        Cheats.init();
        CheatKeys.init();
        LOGGER.info("{} ready", VortexInfo.MOD_NAME);
    }

    /** The settings loaded at startup. Throws if called before the client has initialised. */
    public static VortexConfig config() {
        VortexConfig loaded = config;
        if (loaded == null) {
            throw new IllegalStateException("Vortex Client settings are not loaded yet");
        }
        return loaded;
    }
}
