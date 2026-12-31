package space.vortexmc.android;

import android.content.Context;
import android.content.Intent;
import org.json.JSONObject;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.nio.charset.StandardCharsets;

final class HorizonLaunch {
    static final String REQUEST = "vortex-horizon-request.json";
    static final String EXIT = "horizon-exited";

    static Intent request(Context app, MinecraftSession session, File home, String version) throws Exception {
        return request(app, session, home, version, home.getName());
    }

    static Intent request(Context app, MinecraftSession session, File home, String version, String instanceId) throws Exception {
        String unsupported = DeviceProfile.horizonUnsupportedReason(app);
        if (unsupported != null) throw new IOException(unsupported);
        if (session == null || session != MinecraftSession.forPlay())
            throw new IOException("Verify Minecraft ownership before opening Horizon.");
        if (!"26.3".equals(version)) throw new IOException("This build supports Horizon 26.3.");
        if (!new File(app.getApplicationInfo().nativeLibraryDir, "libhorizon_android.so").isFile())
            throw new IOException("Horizon is unavailable for this CPU in this build.");
        File root = app.getFilesDir();
        validateHome(root, home);
        LocalSkin.applyToHorizonHome(app, home);
        GameSettings.applyFpsToOptions(app, instanceId, home, true);
        Files.deleteIfExists(new File(root, EXIT).toPath());
        File temp = File.createTempFile("horizon-", ".partial", root);
        try {
            JSONObject payload = new JSONObject().put("home", home.getCanonicalPath()).put("name", session.name);
            Files.write(temp.toPath(), payload.toString().getBytes(StandardCharsets.UTF_8));
            Files.move(temp.toPath(), new File(root, REQUEST).toPath(),
                    StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally { temp.delete(); }
        return new Intent(app, HorizonActivity.class).putExtra("instanceId", instanceId);
    }

    static void validateHome(File root, File home) throws IOException {
        File base = new File(root, "game-homes").getCanonicalFile();
        if (!home.getCanonicalFile().toPath().startsWith(base.toPath()) ||
                base.equals(home.getCanonicalFile()) || !home.isDirectory())
            throw new IOException("Invalid Horizon instance.");
        File resources = new File(home, ".local/horizon-client/26.3");
        if (!resources.getCanonicalFile().toPath().startsWith(home.getCanonicalFile().toPath()))
            throw new IOException("Invalid Horizon resource directory.");
        validateResources(resources);
    }

    static final String[] MARKERS = {"horizon-resources.json","android-downloads-v2.json","audio-complete.json","asset-index.json"};

    static void validateResources(File resources) throws IOException {
        File assets = new File(resources, "assets");
        if (!Files.isDirectory(assets.toPath(),java.nio.file.LinkOption.NOFOLLOW_LINKS))
            throw new IOException("Missing Horizon assets. Import a complete Android 26.3 folder.");
        for (String name : MARKERS) {
            if (!Files.isRegularFile(new File(resources, name).toPath(), java.nio.file.LinkOption.NOFOLLOW_LINKS) || new File(resources,name).length()==0)
                throw new IOException("Open Manage → Import Horizon resources and select a prepared Android 26.3 directory.");
        }
    }
}
