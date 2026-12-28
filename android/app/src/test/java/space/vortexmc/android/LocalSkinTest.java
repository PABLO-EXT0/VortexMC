package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;
import static org.junit.Assert.fail;

import android.content.Context;
import android.graphics.Bitmap;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.util.UUID;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE)
public final class LocalSkinTest {
    private Context context;
    private File input;

    @Before
    public void setUp() throws Exception {
        context = RuntimeEnvironment.getApplication();
        input = new File(context.getCacheDir(), "skin-input-" + UUID.randomUUID() + ".png");
    }

    @Test
    public void loadWithoutSkinReturnsEmptyObject() throws Exception {
        assertEquals(0, LocalSkin.load(context).length());
    }

    @Test
    public void savesNormalizedPrivatePngAndReturnsFrontBackIncludingOverlay() throws Exception {
        Bitmap bitmap = new BitmapFactoryBuilder().create();
        bitmap.setPixel(36,52,0xff112244);
        bitmap.setPixel(44,52,0xff556677);
        bitmap.setPixel(4,52,0xff773366);
        try (FileOutputStream output = new FileOutputStream(input)) {
            assertTrue(bitmap.compress(Bitmap.CompressFormat.PNG, 100, output));
        } finally {
            bitmap.recycle();
        }

        JSONObject preview = LocalSkin.save(context, Uri.fromFile(input));
        JSONArray front = preview.getJSONArray("skin_front");
        JSONArray back = preview.getJSONArray("skin_back");
        assertEquals(16 * 32, front.length());
        assertEquals(0xff112244, front.getInt(8 * 16 + 12));
        assertEquals(0xff556677, back.getInt(8 * 16));
        assertEquals(0xff773366, front.getInt(20 * 16 + 8));
        assertEquals(16 * 32, back.length());
        assertEquals(0xff112233, front.getInt(4)); // head front
        assertEquals(0xff445566, back.getInt(4)); // head back
        assertEquals(0xffaabbcc, front.getInt(8 * 16 + 4)); // opaque torso outer layer
        assertEquals(0xff334455, front.getInt(8 * 16 + 5)); // torso base under transparent layer

        File stored = new File(context.getFilesDir(), "player-skin.png");
        assertTrue(stored.isFile());
        assertFalse(stored.getCanonicalPath().startsWith(context.getCacheDir().getCanonicalPath()));
        byte[] normalized = Files.readAllBytes(stored.toPath());
        assertTrue(normalized.length >= 8);
        assertEquals((byte) 0x89, normalized[0]);
        assertEquals((byte) 'P', normalized[1]);
        assertEquals(1,LocalSkin.library(context,false).size());
        assertTrue(LocalSkin.toggleFavorite(context));
        assertEquals(1,LocalSkin.library(context,true).size());
        assertFalse(LocalSkin.toggleFavorite(context));
        assertTrue(LocalSkin.library(context,true).isEmpty());
        JSONObject reopened = LocalSkin.load(context);
        assertEquals(front.getInt(4), reopened.getJSONArray("skin_front").getInt(4));
        assertEquals(back.getInt(4), reopened.getJSONArray("skin_back").getInt(4));
    }

    @Test
    public void rejectsWrongDimensionsWithoutReplacingExistingSkin() throws Exception {
        Bitmap good = new BitmapFactoryBuilder().create();
        try (FileOutputStream output = new FileOutputStream(input)) {
            assertTrue(good.compress(Bitmap.CompressFormat.PNG, 100, output));
        } finally { good.recycle(); }
        LocalSkin.save(context, Uri.fromFile(input));
        File stored = new File(context.getFilesDir(), "player-skin.png");
        byte[] before = Files.readAllBytes(stored.toPath());

        Bitmap wrong = Bitmap.createBitmap(32, 32, Bitmap.Config.ARGB_8888);
        try (FileOutputStream output = new FileOutputStream(input)) {
            assertTrue(wrong.compress(Bitmap.CompressFormat.PNG, 100, output));
        } finally { wrong.recycle(); }
        try {
            LocalSkin.save(context, Uri.fromFile(input));
            fail("expected wrong skin dimensions to be rejected");
        } catch (IOException expected) {
            assertTrue(expected.getMessage().contains("64x64"));
        }
        assertEquals(before.length, stored.length());
        assertTrue(java.util.Arrays.equals(before, Files.readAllBytes(stored.toPath())));
    }

    @Test
    public void rejectsNonPngData() throws Exception {
        Files.write(input.toPath(), new byte[] {1, 2, 3, 4});
        try {
            LocalSkin.save(context, Uri.fromFile(input));
            fail("expected non-PNG input to be rejected");
        } catch (IOException expected) {
            assertTrue(expected.getMessage().contains("PNG"));
        }
    }

    private static final class BitmapFactoryBuilder {
        Bitmap create() {
            Bitmap bitmap = Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888);
            bitmap.eraseColor(0);
            bitmap.setPixel(8, 8, 0xff112233);
            bitmap.setPixel(24, 8, 0xff445566);
            bitmap.setPixel(20, 20, 0xff778899);
            bitmap.setPixel(21, 20, 0xff334455);
            bitmap.setPixel(20, 36, 0xffaabbcc);
            return bitmap;
        }
    }
}
