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
    private static final String CAPE_FILE_NAME = "player-cape.png";
    private static final int SKIN_SIZE = 64;
    private static final int MAX_INPUT_BYTES = 1024 * 1024;
    private static final byte[] PNG_SIGNATURE = new byte[] {
            (byte) 0x89, 'P', 'N', 'G', 13, 10, 26, 10
    };
    static final String[] CAPE_IDS = {
            "none", "vortex_skylands", "migrator", "pancape", "cherry", "creeper", "enderman", "cobalt"
    };
    static final String[] CAPE_NAMES = {
            "No cape", "Skylands Banner", "Migrator", "Pancape", "Cherry Blossom", "Minecon Creeper", "Enderman", "Cobalt Runes"
    };
    private static final String[] CAPE_SUBS = {
            "Hidden", "Vortex · Local", "Classic · Local", "Golden · Local", "Spring · Local", "2011 · Local", "Void · Local", "Runic · Local"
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
        Bitmap cape = loadCapeBitmap(context);
        try {
            return preview(bitmap, cape);
        } finally {
            bitmap.recycle();
            if (cape != null) cape.recycle();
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
            Bitmap cape = loadCapeBitmap(context);
            try {
                return preview(bitmap, cape);
            } finally {
                if (cape != null) cape.recycle();
            }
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
        File cape = capeFile(context);
        File cfg = new File(gameHome, "horizon-appearance.json");
        boolean hasSkin = skin.isFile() && !Files.isSymbolicLink(skin.toPath());
        boolean hasCape = cape.isFile() && !Files.isSymbolicLink(cape.toPath());
        try {
            if (!hasSkin && !hasCape) {
                Files.deleteIfExists(cfg.toPath());
                return;
            }
            JSONObject payload = new JSONObject()
                    .put("schema", 1)
                    .put("slim", isSlim(context))
                    .put("hide_cape", !hasCape);
            if (hasSkin) payload.put("skin", skin.getCanonicalPath());
            if (hasCape) payload.put("cape", cape.getCanonicalPath());
            Files.write(cfg.toPath(), payload.toString().getBytes(java.nio.charset.StandardCharsets.UTF_8));
        } catch (Exception ignored) { }
    }

    /** Installs a vanilla-compatible resource pack overriding all default skins & capes cleanly without mods. */
    static void applyToJavaHome(Context context, File gameHome) {
        if (context == null || gameHome == null || !gameHome.isDirectory()) return;
        File skin = skinFile(context);
        File cape = capeFile(context);
        boolean hasSkin = skin.isFile() && !Files.isSymbolicLink(skin.toPath());
        boolean hasCape = cape.isFile() && !Files.isSymbolicLink(cape.toPath());
        if (!hasSkin && !hasCape) return;
        try {
            File pack = new File(gameHome, "resourcepacks/VortexGlobalSkin");
            if (!pack.isDirectory() && !pack.mkdirs()) return;
            String meta = "{\"pack\":{\"pack_format\":34,\"supported_formats\":[1,99],\"description\":\"VortexMC Global Skin & Cape\"}}";
            Files.write(new File(pack, "pack.mcmeta").toPath(), meta.getBytes(java.nio.charset.StandardCharsets.UTF_8));
            if (hasSkin) {
                byte[] png = Files.readAllBytes(skin.toPath());
                File wideDir = new File(pack, "assets/minecraft/textures/entity/player/wide");
                File slimDir = new File(pack, "assets/minecraft/textures/entity/player/slim");
                File legacyDir = new File(pack, "assets/minecraft/textures/entity");
                if (wideDir.isDirectory() || wideDir.mkdirs()) {
                    String[] defaults = {"steve.png", "alex.png", "ari.png", "efe.png", "kai.png", "makena.png", "noor.png", "sunny.png", "zuri.png"};
                    for (String name : defaults) Files.write(new File(wideDir, name).toPath(), png);
                }
                if (slimDir.isDirectory() || slimDir.mkdirs()) {
                    String[] defaults = {"steve.png", "alex.png", "ari.png", "efe.png", "kai.png", "makena.png", "noor.png", "sunny.png", "zuri.png"};
                    for (String name : defaults) Files.write(new File(slimDir, name).toPath(), png);
                }
                if (legacyDir.isDirectory() || legacyDir.mkdirs()) {
                    Files.write(new File(legacyDir, "steve.png").toPath(), png);
                    Files.write(new File(legacyDir, "alex.png").toPath(), png);
                }
            }
            File elytraLegacy = new File(pack, "assets/minecraft/textures/entity/elytra.png");
            File elytraModern = new File(pack, "assets/minecraft/textures/entity/equipment/wings/elytra.png");
            if (hasCape) {
                byte[] capePng = Files.readAllBytes(cape.toPath());
                if (elytraLegacy.getParentFile() != null) elytraLegacy.getParentFile().mkdirs();
                if (elytraModern.getParentFile() != null) elytraModern.getParentFile().mkdirs();
                Files.write(elytraLegacy.toPath(), capePng);
                Files.write(elytraModern.toPath(), capePng);
            } else {
                Files.deleteIfExists(elytraLegacy.toPath());
                Files.deleteIfExists(elytraModern.toPath());
            }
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

    static File capeFile(Context context) {
        return new File(context.getFilesDir(), CAPE_FILE_NAME);
    }

    static String getActiveCapeId(Context context) {
        if (context == null || !capeFile(context).isFile()) return "none";
        String id = context.getSharedPreferences("player-skin-meta", Context.MODE_PRIVATE).getString("cape_id", "none");
        for (String known : CAPE_IDS) {
            if (known.equals(id)) return id;
        }
        return "none";
    }

    static JSONObject localCapesGallery(Context context) throws Exception {
        String active = getActiveCapeId(context);
        JSONArray items = new JSONArray();
        for (int i = 0; i < CAPE_IDS.length; i++) {
            String id = CAPE_IDS[i];
            boolean equipped = id.equals(active);
            int[] px = "none".equals(id) ? null : capePreviewBytes(renderCapePng(id));
            items.put(new JSONObject()
                    .put("id", id)
                    .put("name", CAPE_NAMES[i])
                    .put("meta", equipped ? "Equipped" : CAPE_SUBS[i])
                    .put("fav", false)
                    .put("equipped", equipped)
                    .put("pixels", PlayerContent.toPixelArray(px)));
        }
        return new JSONObject()
                .put("section", "Capes")
                .put("offset", 0)
                .put("has_more", false)
                .put("note", "Local capes · synced to all instances")
                .put("items", items);
    }

    static boolean equipLocalCape(Context context, String capeId) throws IOException {
        if (context == null) throw new IllegalArgumentException("Context is required");
        String normalized = "none";
        for (String id : CAPE_IDS) {
            if (id.equals(capeId)) {
                normalized = id;
                break;
            }
        }
        File dest = capeFile(context);
        if ("none".equals(normalized)) {
            Files.deleteIfExists(dest.toPath());
            context.getSharedPreferences("player-skin-meta", Context.MODE_PRIVATE)
                    .edit().putString("cape_id", "none").apply();
            syncAllStagedHomes(context);
            return false;
        }
        byte[] png = renderCapePng(normalized);
        File parent = dest.getParentFile();
        if (parent != null && !parent.isDirectory()) parent.mkdirs();
        File tmp = File.createTempFile(".player-cape-", ".png", parent);
        boolean ok = false;
        try {
            Files.write(tmp.toPath(), png);
            Files.move(tmp.toPath(), dest.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
            ok = true;
        } finally {
            if (!ok) Files.deleteIfExists(tmp.toPath());
        }
        context.getSharedPreferences("player-skin-meta", Context.MODE_PRIVATE)
                .edit().putString("cape_id", normalized).apply();
        syncAllStagedHomes(context);
        return true;
    }

    private static Bitmap loadCapeBitmap(Context context) {
        if (context == null) return null;
        File cape = capeFile(context);
        if (!cape.isFile() || Files.isSymbolicLink(cape.toPath())) return null;
        try {
            return BitmapFactory.decodeFile(cape.getPath());
        } catch (Exception ignored) {
            return null;
        }
    }

    /** Renders a crisp 64x32 Minecraft cape (+ elytra wings) texture PNG. */
    private static byte[] renderCapePng(String capeId) throws IOException {
        Bitmap bmp = Bitmap.createBitmap(64, 32, Bitmap.Config.ARGB_8888);
        try {
            int bgTop, bgBot, trim, accent, accent2;
            switch (capeId) {
                case "migrator":
                    bgTop = 0xff9e1f1f; bgBot = 0xff5a0f12; trim = 0xff3b080a; accent = 0xfff5c242; accent2 = 0xffffe58f; break;
                case "pancape":
                    bgTop = 0xff3c84d6; bgBot = 0xff215294; trim = 0xff163a6b; accent = 0xffe4a046; accent2 = 0xffffdf7a; break;
                case "cherry":
                    bgTop = 0xfff7a8c8; bgBot = 0xffd96f9d; trim = 0xff4c2d37; accent = 0xffffe4f0; accent2 = 0xffffffff; break;
                case "creeper":
                    bgTop = 0xffb32020; bgBot = 0xff701111; trim = 0xff420909; accent = 0xff141414; accent2 = 0xff282828; break;
                case "enderman":
                    bgTop = 0xff1e132b; bgBot = 0xff0d0714; trim = 0xff2f1b45; accent = 0xffdf4fff; accent2 = 0xffffa6ff; break;
                case "cobalt":
                    bgTop = 0xff14284b; bgBot = 0xff0a1428; trim = 0xff26d0ff; accent = 0xff56e4ff; accent2 = 0xffc6f7ff; break;
                default: // vortex_skylands
                    bgTop = 0xff31255e; bgBot = 0xff171330; trim = 0xff5c4899; accent = 0xffffc845; accent2 = 0xff7ad8ff; break;
            }
            for (int y = 0; y < 18; y++) {
                float t = Math.max(0f, Math.min(1f, (y - 1) / 15f));
                int base = lerpColor(bgTop, bgBot, t);
                for (int x = 0; x < 22; x++) {
                    int px = base;
                    boolean border = x == 0 || x == 1 || x == 10 || x == 11 || x == 12 || x == 21 || y == 0 || y == 1 || y == 16 || y == 17;
                    if (border) px = trim;
                    if (x >= 1 && x <= 10 && y >= 1 && y <= 16) {
                        int u = x - 1, v = y - 1;
                        px = shadeCapeMotif(capeId, u, v, px, trim, accent, accent2);
                    } else if (x >= 12 && x <= 21 && y >= 1 && y <= 16) {
                        px = lerpColor(bgTop, bgBot, 0.7f);
                        if (x == 12 || x == 21 || y == 1 || y == 16) px = trim;
                    }
                    bmp.setPixel(x, y, px);
                }
            }
            for (int y = 2; y < 22; y++) {
                for (int x = 22; x < 44; x++) {
                    int px = (x == 24 || x == 34 || y == 2 || y == 21) ? trim : lerpColor(bgTop, bgBot, (y - 2) / 19f);
                    if ((x + y) % 5 == 0 && x > 25 && x < 42 && y > 4 && y < 18) px = lerpColor(px, accent, 0.35f);
                    bmp.setPixel(x, y, px);
                }
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            bmp.compress(Bitmap.CompressFormat.PNG, 100, out);
            return out.toByteArray();
        } finally {
            bmp.recycle();
        }
    }

    private static int shadeCapeMotif(String id, int u, int v, int base, int trim, int a1, int a2) {
        if ("migrator".equals(id)) {
            if (u == 0 || u == 9 || v == 0 || v == 15) return a1;
            if (u == 1 || u == 8 || v == 1 || v == 14) return trim;
            boolean eyes = (v >= 4 && v <= 5) && (u == 3 || u == 6);
            boolean nose = v == 6 && (u == 4 || u == 5);
            boolean mouth = ((v >= 7 && v <= 9) && (u >= 3 && u <= 6) && !(v == 9 && (u == 4 || u == 5)));
            if (eyes || nose || mouth) return a1;
            if (v == 11 && u >= 3 && u <= 6) return a2;
        } else if ("creeper".equals(id)) {
            boolean eyes = (v >= 4 && v <= 5) && ((u >= 2 && u <= 3) || (u >= 6 && u <= 7));
            boolean nose = (v >= 6 && v <= 7) && (u >= 4 && u <= 5);
            boolean mouth = (v >= 8 && v <= 10) && ((u >= 3 && u <= 6) && !(v == 10 && (u == 4 || u == 5)));
            if (eyes || nose || mouth) return a1;
        } else if ("pancape".equals(id)) {
            if (v >= 7 && v <= 12 && u >= 2 && u <= 7) {
                return (v % 2 == 1) ? a1 : a2;
            }
            if (v == 6 && u >= 4 && u <= 5) return 0xfffffae6;
            if (v == 13 && u >= 1 && u <= 8) return 0xfff0f4ff;
        } else if ("cherry".equals(id)) {
            if ((u == 2 && v == 4) || (u == 3 && v == 3) || (u == 4 && v == 4) || (u == 3 && v == 5)) return a2;
            if ((u == 6 && v == 7) || (u == 7 && v == 6) || (u == 8 && v == 7) || (u == 7 && v == 8)) return a1;
            if ((u == 4 && v == 11) || (u == 5 && v == 10) || (u == 5 && v == 12)) return a2;
        } else if ("enderman".equals(id)) {
            if (v == 5 && (u == 2 || u == 3 || u == 6 || u == 7)) return (u == 3 || u == 6) ? a2 : a1;
            if ((u == 2 && v == 10) || (u == 7 && v == 12) || (u == 4 && v == 8)) return a1;
        } else if ("cobalt".equals(id)) {
            if (u == 1 || u == 8 || v == 1 || v == 14) return a1;
            if ((u == 4 || u == 5) && v >= 5 && v <= 10) return a2;
            if (v == 7 && u >= 3 && u <= 6) return a2;
        } else {
            if (v == 1 && (u == 4 || u == 5)) return a1;
            boolean diamond = Math.abs(u * 2 - 9) + Math.abs(v - 6) * 2 <= 6;
            if (diamond && (Math.abs(u * 2 - 9) + Math.abs(v - 6) * 2 >= 4)) return a1;
            if (u >= 4 && u <= 5 && v >= 5 && v <= 7) return a2;
            if (v == 13 && u >= 2 && u <= 7) return a1;
        }
        return base;
    }

    private static int lerpColor(int c1, int c2, float t) {
        int a1 = (c1 >>> 24) & 0xff, r1 = (c1 >>> 16) & 0xff, g1 = (c1 >>> 8) & 0xff, b1 = c1 & 0xff;
        int a2 = (c2 >>> 24) & 0xff, r2 = (c2 >>> 16) & 0xff, g2 = (c2 >>> 8) & 0xff, b2 = c2 & 0xff;
        int a = Math.round(a1 + (a2 - a1) * t);
        int r = Math.round(r1 + (r2 - r1) * t);
        int g = Math.round(g1 + (g2 - g1) * t);
        int b = Math.round(b1 + (b2 - b1) * t);
        return (a << 24) | (r << 16) | (g << 8) | b;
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

    private static JSONObject preview(Bitmap skin, Bitmap cape) throws IOException {
        JSONArray front = new JSONArray();
        JSONArray back = new JSONArray();
        boolean useCape = cape != null && cape.getWidth() >= 22 && cape.getHeight() >= 17;
        int capeScale = useCape ? Math.max(1, cape.getWidth() / 64) : 1;
        for (int y = 0; y < 32; y++) {
            for (int x = 0; x < 16; x++) {
                front.put(projectPixel(skin, x, y, false));
                int backPx = projectPixel(skin, x, y, true);
                if (useCape && x >= 3 && x < 13 && y >= 8 && y < 24) {
                    int cu = Math.min(cape.getWidth() - 1, (1 + (x - 3)) * capeScale);
                    int cv = Math.min(cape.getHeight() - 1, (1 + (y - 8)) * capeScale);
                    backPx = over(backPx, cape.getPixel(cu, cv));
                }
                back.put(backPx);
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
