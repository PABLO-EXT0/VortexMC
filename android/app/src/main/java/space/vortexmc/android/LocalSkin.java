package space.vortexmc.android;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/** Keeps a user's local 64x64 PNG skin in private app storage and returns front/back previews. */
public final class LocalSkin {
    private static final String FILE_NAME = "player-skin.png";
    private static final int SKIN_SIZE = 64;
    private static final int MAX_INPUT_BYTES = 1024 * 1024;
    private static final byte[] PNG_SIGNATURE = new byte[] {
            (byte) 0x89, 'P', 'N', 'G', 13, 10, 26, 10
    };

    private LocalSkin() {}

    /** Returns an empty object when the user has not saved a local skin. */
    public static JSONObject load(Context context) throws IOException {
        if (context == null) throw new IllegalArgumentException("Context is required");
        File skin = skinFile(context);
        if (!skin.isFile()) return new JSONObject();
        byte[] bytes;
        try (InputStream input = new FileInputStream(skin)) {
            bytes = readBounded(input);
        }
        Bitmap bitmap = decodePng(bytes);
        try {
            return preview(bitmap);
        } finally {
            bitmap.recycle();
        }
    }

    /** Reads, validates and normalizes a selected 64x64 PNG into private app storage. */
    public static JSONObject save(Context context, Uri uri) throws IOException {
        if (context == null || uri == null) throw new IllegalArgumentException("Context and image URI are required");
        byte[] bytes;
        try (InputStream input = context.getContentResolver().openInputStream(uri)) {
            if (input == null) throw new IOException("Could not open the selected skin image");
            bytes = readBounded(input);
        }
        return saveBytes(context,bytes);
    }

    static byte[] selected(Context context, String expected) throws IOException {
        if (!remember(context).equals(expected)) throw new IOException("Skin selection changed");
        byte[] png = Files.readAllBytes(skinFile(context).toPath());
        decodePng(png).recycle();
        return png;
    }

    static JSONObject saveBytes(Context context, byte[] bytes) throws IOException {
        Bitmap bitmap = decodePng(bytes);
        try {
            File destination = skinFile(context);
            File parent = destination.getParentFile();
            if (parent == null || (!parent.isDirectory() && !parent.mkdirs()))
                throw new IOException("Could not create private skin storage");
            File temporary = File.createTempFile(".player-skin-", ".png", parent);
            boolean installed = false;
            try {
                try (OutputStream output = Files.newOutputStream(temporary.toPath())) {
                    if (!bitmap.compress(Bitmap.CompressFormat.PNG, 100, output))
                        throw new IOException("Could not normalize the selected skin image");
                }
                try {
                    Files.move(temporary.toPath(), destination.toPath(),
                            StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
                } catch (java.nio.file.AtomicMoveNotSupportedException e) {
                    throw new IOException("Atomic skin replacement is unavailable", e);
                }
                installed = true;
            } finally {
                if (!installed) Files.deleteIfExists(temporary.toPath());
            }
            remember(context);
            syncAllStagedHomes(context);
            return preview(bitmap);
        } finally {
            bitmap.recycle();
        }
    }

    static boolean isSlim(Context context) {
        return context != null && context.getSharedPreferences("player-skin-meta", Context.MODE_PRIVATE).getBoolean("slim", false);
    }

    static void setSlim(Context context, boolean slim) {
        if (context == null) return;
        context.getSharedPreferences("player-skin-meta", Context.MODE_PRIVATE)
                .edit().putBoolean("slim", slim).apply();
    }

    /** Configures Horizon's native appearance handoff for this instance home. */
    static void applyToHorizonHome(Context context, File gameHome) {
        if (context == null || gameHome == null || !gameHome.isDirectory()) return;
        File skin = skinFile(context);
        File cfg = new File(gameHome, "horizon-appearance.json");
        try {
            if (!skin.isFile() || Files.isSymbolicLink(skin.toPath())) {
                Files.deleteIfExists(cfg.toPath());
                return;
            }
            JSONObject payload = new JSONObject()
                    .put("schema", 1)
                    .put("skin", skin.getCanonicalPath())
                    .put("slim", isSlim(context))
                    .put("hide_cape", false);
            Files.write(cfg.toPath(), payload.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Exception ignored) { }
    }

    /** Installs a vanilla-compatible resource pack overriding all default skins cleanly without mods. */
    static void applyToJavaHome(Context context, File gameHome) {
        if (context == null || gameHome == null || !gameHome.isDirectory()) return;
        File skin = skinFile(context);
        if (!skin.isFile() || Files.isSymbolicLink(skin.toPath())) return;
        try {
            byte[] png = Files.readAllBytes(skin.toPath());
            File pack = new File(gameHome, "resourcepacks/VortexGlobalSkin");
            File wideDir = new File(pack, "assets/minecraft/textures/entity/player/wide");
            File slimDir = new File(pack, "assets/minecraft/textures/entity/player/slim");
            File legacyDir = new File(pack, "assets/minecraft/textures/entity");
            if (!wideDir.isDirectory() && !wideDir.mkdirs()) return;
            if (!slimDir.isDirectory() && !slimDir.mkdirs()) return;
            if (!legacyDir.isDirectory() && !legacyDir.mkdirs()) return;
            String meta = "{\"pack\":{\"pack_format\":34,\"supported_formats\":[1,99],\"description\":\"VortexMC Global Skin\"}}";
            Files.write(new File(pack, "pack.mcmeta").toPath(), meta.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            String[] defaults = {"steve.png", "alex.png", "ari.png", "efe.png", "kai.png", "makena.png", "noor.png", "sunny.png", "zuri.png"};
            for (String name : defaults) {
                Files.write(new File(wideDir, name).toPath(), png);
                Files.write(new File(slimDir, name).toPath(), png);
            }
            Files.write(new File(legacyDir, "steve.png").toPath(), png);
            Files.write(new File(legacyDir, "alex.png").toPath(), png);
            ensureResourcePackEnabled(new File(gameHome, "options.txt"), "\"file/VortexGlobalSkin\"");
        } catch (Exception ignored) { }
    }

    private static void ensureResourcePackEnabled(File optionsFile, String entry) throws IOException {
        java.util.List<String> lines = optionsFile.isFile()
                ? new java.util.ArrayList<>(Files.readAllLines(optionsFile.toPath(), java.nio.charset.StandardCharsets.UTF_8))
                : new java.util.ArrayList<>();
        boolean found = false;
        for (int i = 0; i < lines.size(); i++) {
            String line = lines.get(i);
            if (!line.startsWith("resourcePacks:")) continue;
            found = true;
            String raw = line.substring("resourcePacks:".length()).trim();
            if (raw.contains(entry)) return;
            if (raw.startsWith("[") && raw.endsWith("]")) {
                String inner = raw.substring(1, raw.length() - 1).trim();
                String updated = inner.isEmpty() ? ("[" + entry + "]") : ("[" + inner + "," + entry + "]");
                lines.set(i, "resourcePacks:" + updated);
            } else {
                lines.set(i, "resourcePacks:[\"vanilla\"," + entry + "]");
            }
            break;
        }
        if (!found) {
            lines.add("resourcePacks:[\"vanilla\"," + entry + "]");
        }
        Files.write(optionsFile.toPath(), lines, java.nio.charset.StandardCharsets.UTF_8);
    }

    static void syncAllStagedHomes(Context context) {
        if (context == null) return;
        File base = new File(context.getFilesDir(), "game-homes");
        File[] scopes = base.listFiles();
        if (scopes == null) return;
        for (File scope : scopes) {
            if (!scope.isDirectory()) continue;
            File[] homes = scope.listFiles();
            if (homes == null) continue;
            for (File home : homes) {
                if (!home.isDirectory() || home.getName().contains(".stage-")) continue;
                if (new File(home, ".local/horizon-client").isDirectory()) {
                    applyToHorizonHome(context, home);
                } else {
                    applyToJavaHome(context, home);
                }
            }
        }
    }

    static String remember(Context context) throws IOException {
        File skin=skinFile(context);
        if (!skin.isFile() || Files.isSymbolicLink(skin.toPath()) || skin.length()>MAX_INPUT_BYTES)
            throw new IOException("Import a skin first.");
        File folder=new File(context.getFilesDir(),"skin-library");
        if (Files.isSymbolicLink(folder.toPath()) || (!folder.isDirectory() && !folder.mkdir()))
            throw new IOException("Cannot open the skin library.");
        byte[] bytes=Files.readAllBytes(skin.toPath());
        StringBuilder id=new StringBuilder();
        try {
            for(byte b:java.security.MessageDigest.getInstance("SHA-256").digest(bytes))
                id.append(String.format(java.util.Locale.ROOT,"%02x",b&255));
        } catch(java.security.NoSuchAlgorithmException unavailable){throw new IOException(unavailable);}
        File dest=new File(folder,id+".png");
        if (!dest.exists()) {
            File temp=File.createTempFile("import-", ".part",folder);
            try {
                Files.write(temp.toPath(),bytes);
                Files.move(temp.toPath(),dest.toPath(),StandardCopyOption.ATOMIC_MOVE);
            } finally { Files.deleteIfExists(temp.toPath()); }
        }
        return id.toString();
    }

    static java.util.List<File> library(Context context, boolean favorites) throws IOException {
        if (skinFile(context).isFile()) remember(context);
        File folder=new File(context.getFilesDir(),"skin-library");
        File[] files=folder.listFiles();
        java.util.List<File> result=new java.util.ArrayList<>();
        if (files==null) return result;
        android.content.SharedPreferences prefs=context.getSharedPreferences("favorite-skins",0);
        for(File file:files) if(file.isFile() && !Files.isSymbolicLink(file.toPath())
                && file.getName().matches("[0-9a-f]{64}[.]png") && file.length()<=MAX_INPUT_BYTES
                && (!favorites || prefs.getBoolean(file.getName(),false))) result.add(file);
        result.sort((a,b)->Long.compare(b.lastModified(),a.lastModified()));
        return result;
    }

    static boolean toggleFavorite(Context context) throws IOException {
        String key=remember(context)+".png";
        android.content.SharedPreferences prefs=context.getSharedPreferences("favorite-skins",0);
        boolean add=!prefs.getBoolean(key,false);
        prefs.edit().putBoolean(key,add).apply();
        return add;
    }

    static boolean isFavorite(Context context, String shaHex) {
        if (context == null || shaHex == null || shaHex.isEmpty()) return false;
        String key = shaHex.endsWith(".png") ? shaHex : shaHex + ".png";
        return context.getSharedPreferences("favorite-skins", 0).getBoolean(key, false);
    }

    static int[] previewFrontBytes(byte[] png) {
        if (png == null || png.length < PNG_SIGNATURE.length) return null;
        try {
            Bitmap bitmap = decodePng(png);
            try {
                return previewFront(bitmap);
            } finally {
                bitmap.recycle();
            }
        } catch (IOException ignored) {
            return null;
        }
    }

    /** Renders a standard 64x32 (or scaled) cape PNG's 10x16 front panel onto a 16x32 ARGB silhouette. */
    static int[] capePreviewBytes(byte[] png) {
        if (png == null || png.length < PNG_SIGNATURE.length) return null;
        Bitmap bitmap = BitmapFactory.decodeByteArray(png, 0, png.length);
        if (bitmap == null) return null;
        try {
            int w = bitmap.getWidth(), h = bitmap.getHeight();
            if (w < 22 || h < 17) return null;
            int scale = Math.max(1, w / 64);
            int[] pixels = new int[16 * 32];
            for (int y = 5; y < 27; y++) {
                int cy = Math.min(h - 1, (1 + ((y - 5) * 16) / 22) * scale);
                for (int x = 1; x < 15; x++) {
                    int cx = Math.min(w - 1, (1 + ((x - 1) * 10) / 14) * scale);
                    pixels[y * 16 + x] = bitmap.getPixel(cx, cy);
                }
            }
            return pixels;
        } finally {
            bitmap.recycle();
        }
    }

    static int[] previewFront(Bitmap skin) {
        int[] front = new int[16 * 32];
        for (int y = 0; y < 32; y++) {
            for (int x = 0; x < 16; x++) {
                front[y * 16 + x] = projectPixel(skin, x, y, false);
            }
        }
        return front;
    }

    static File skinFile(Context context) {
        return new File(context.getFilesDir(), FILE_NAME);
    }

    private static byte[] readBounded(InputStream input) throws IOException {
        ByteArrayOutputStream data = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        int count;
        while ((count = input.read(buffer)) != -1) {
            if (data.size() + count > MAX_INPUT_BYTES) throw new IOException("Skin PNG is too large");
            data.write(buffer, 0, count);
        }
        return data.toByteArray();
    }

    private static Bitmap decodePng(byte[] bytes) throws IOException {
        if (bytes.length < PNG_SIGNATURE.length) throw new IOException("Selected skin is not a PNG image");
        for (int i = 0; i < PNG_SIGNATURE.length; i++)
            if (bytes[i] != PNG_SIGNATURE[i]) throw new IOException("Selected skin is not a PNG image");
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
        if (bounds.outWidth != SKIN_SIZE || bounds.outHeight != SKIN_SIZE)
            throw new IOException("Choose a 64x64 Minecraft skin PNG");
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inPreferredConfig = Bitmap.Config.ARGB_8888;
        Bitmap bitmap = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
        if (bitmap == null || bitmap.getWidth() != SKIN_SIZE || bitmap.getHeight() != SKIN_SIZE) {
            if (bitmap != null) bitmap.recycle();
            throw new IOException("Could not decode the selected skin PNG");
        }
        return bitmap;
    }

    private static JSONObject preview(Bitmap skin) throws IOException {
        JSONArray front = new JSONArray();
        JSONArray back = new JSONArray();
        for (int y = 0; y < 32; y++) {
            for (int x = 0; x < 16; x++) {
                front.put(projectPixel(skin, x, y, false));
                back.put(projectPixel(skin, x, y, true));
            }
        }
        try { return new JSONObject().put("skin_front", front).put("skin_back", back); }
        catch (org.json.JSONException e) { throw new IOException("Invalid skin data", e); }
    }

    /** Maps standard 64x64 skin parts onto a 16x32 front/back silhouette. */
    private static int projectPixel(Bitmap skin, int x, int y, boolean back) {
        int color = 0;
        if (y < 8) {
            if (x >= 4 && x < 12) color = skin.getPixel((back ? 24 : 8) + x - 4, 8 + y);
            if (x >= 4 && x < 12) color = over(color, skin.getPixel((back ? 56 : 40) + x - 4, 8 + y));
            return color;
        }
        if (y < 20 && x >= 4 && x < 12) {
            int u = (back ? 32 : 20) + x - 4;
            return over(skin.getPixel(u, y + 12), skin.getPixel(u, y + 28));
        }
        boolean arm = y < 20;
        if (!arm && (x < 4 || x >= 12)) return 0;
        boolean left = (x >= 8) != back;
        int u = (x % 4) + (back ? 8 : 0);
        if (arm) {
            if (left) return over(skin.getPixel(36 + u, y + 44), skin.getPixel(52 + u, y + 44));
            return over(skin.getPixel(44 + u, y + 12), skin.getPixel(44 + u, y + 28));
        }
        if (left) return over(skin.getPixel(20 + u, y + 32), skin.getPixel(4 + u, y + 32));
        return over(skin.getPixel(4 + u, y), skin.getPixel(4 + u, y + 16));
    }

    private static int over(int base, int layer) {
        int alpha = (layer >>> 24) & 0xff;
        if (alpha == 0) return base;
        if (alpha == 255) return layer;
        int baseAlpha = (base >>> 24) & 0xff;
        int inv = 255 - alpha;
        int outAlpha = alpha + (baseAlpha * inv + 127) / 255;
        if (outAlpha == 0) return 0;
        int red = (((layer >>> 16) & 0xff) * alpha + ((base >>> 16) & 0xff) * baseAlpha * inv / 255) / outAlpha;
        int green = (((layer >>> 8) & 0xff) * alpha + ((base >>> 8) & 0xff) * baseAlpha * inv / 255) / outAlpha;
        int blue = ((layer & 0xff) * alpha + (base & 0xff) * baseAlpha * inv / 255) / outAlpha;
        return (outAlpha << 24) | (red << 16) | (green << 8) | blue;
    }
}
