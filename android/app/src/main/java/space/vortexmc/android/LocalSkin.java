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
            return preview(bitmap);
        } finally {
            bitmap.recycle();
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

    private static File skinFile(Context context) {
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
