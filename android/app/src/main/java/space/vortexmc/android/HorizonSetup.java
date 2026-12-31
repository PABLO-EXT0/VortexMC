package space.vortexmc.android;

import android.content.Context;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.util.Locale;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

/** Called only on the serial library worker, before starting the native game. */
final class HorizonSetup {
    static final String TABLES = "26a9f29f927aa061256537e0b49c893606898ab0e14b05d5cd5bf6ce757288eb";
    private static final String[] STAGES = {"Checking Horizon 26.3…","Downloading verified resources",
        "Unpacking game resources…","Preparing worlds and registries…","Preparing touch controls","Finishing installation…"};
    private static native void reset();
    private static native void stop();
    private static native long status();
    private static native int install(String root, String cache);

    static void prepare(Context app, File home, String version, MinecraftSession account,
                        boolean cachedOnly, Preparation progress) throws Exception {
        String unsupported = DeviceProfile.horizonUnsupportedReason(app);
        if (unsupported != null) throw new IOException(unsupported);
        if (account==null || account!=MinecraftSession.forPlay())
            throw new IOException("Verify ownership before opening Horizon.");
        if (!"26.3".equals(version)) throw new IOException("Choose a Horizon 26.3 instance.");
        if (!new File(app.getApplicationInfo().nativeLibraryDir,"libhorizon_android.so").isFile())
            throw new IOException("Horizon requires the ARM64 developer APK.");
        File existing=new File(home,".local/horizon-client/26.3");
        if (Files.exists(existing.toPath(),LinkOption.NOFOLLOW_LINKS)) {
            HorizonLaunch.validateHome(app.getFilesDir(),home);
            return;
        }
        if (cachedOnly)
            throw new IOException("Connect and verify ownership to prepare a new Horizon instance.");
        progress.check();
        progress.stage("Verifying Horizon engine tables…");
        File root=app.getFilesDir().getCanonicalFile();
        File scratch=Files.createTempDirectory(root.toPath(),".horizon-install-").toFile();
        try {
            try (InputStream tables=app.getAssets().open("engine-data.zip")) {
                copyTables(tables,new File(scratch,"engine-data.zip").toPath());
            }
            progress.check();
            if (account!=MinecraftSession.forPlay()) throw new IOException("Account changed. Reopen this instance.");
            try {
                System.loadLibrary("horizon_android");
                reset();
                ScheduledExecutorService monitor=Executors.newSingleThreadScheduledExecutor();
                int result;
                try {
                    monitor.scheduleWithFixedDelay(() -> {
                        if (progress.cancelled() || account!=MinecraftSession.forPlay()) stop();
                        else progress.horizon(status());
                    },0,150,TimeUnit.MILLISECONDS);
                    result=install(scratch.getCanonicalPath(),app.getCacheDir().getCanonicalPath());
                } finally { monitor.shutdownNow(); }
                progress.check();
                if (account!=MinecraftSession.forPlay()) throw new IOException("Account changed during setup.");
                if (result!=0) throw new IOException(stage(status())+" failed. Check the connection and free storage.");
            } catch (LinkageError e) { throw new IOException("Cannot load this Horizon build on this device."); }
            Path ready=scratch.toPath().resolve(".local/horizon-client/26.3");
            HorizonLaunch.validateResources(ready.toFile());
            progress.check();
            GameHome.stageResources(home, temporary -> Files.move(ready,temporary.toPath(),
                    StandardCopyOption.ATOMIC_MOVE,StandardCopyOption.REPLACE_EXISTING));
        } finally {
            GameHome.clearSetup(scratch,root);
        }
    }

    static String stage(long status) {
        int index=(int)(status>>>32);
        return index>=0 && index<STAGES.length ? STAGES[index] : "Preparing Horizon";
    }

    static void copyTables(InputStream input,Path out) throws Exception {
        MessageDigest digest=MessageDigest.getInstance("SHA-256");
        try (java.io.OutputStream file=Files.newOutputStream(out,java.nio.file.StandardOpenOption.CREATE_NEW)) {
            byte[] buffer=new byte[65536]; int n;
            while((n=input.read(buffer))!=-1) {
                file.write(buffer,0,n);
                digest.update(buffer,0,n);
            }
        }
        StringBuilder actual=new StringBuilder();
        for(byte b:digest.digest()) actual.append(String.format(Locale.ROOT,"%02x",b&255));
        if (!TABLES.contentEquals(actual)) throw new IOException("Horizon engine table integrity check failed.");
    }
}
