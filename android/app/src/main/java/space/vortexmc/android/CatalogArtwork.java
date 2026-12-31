package space.vortexmc.android;

import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.util.LruCache;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.concurrent.*;
import java.util.function.Consumer;
import org.json.JSONArray;
import org.json.JSONObject;

/** Deliver the project list before its optional artwork. Bound both decoded and in-flight data. */
final class CatalogArtwork {
    private static final LruCache<String,int[]> CACHE = new LruCache<>(96);
    static void clearCache() { CACHE.evictAll(); }
    private static final ThreadPoolExecutor POOL = new ThreadPoolExecutor(3,3,20,TimeUnit.SECONDS,
            new ArrayBlockingQueue<>(48),new ThreadPoolExecutor.DiscardOldestPolicy());

    static void load(JSONArray hits, Consumer<JSONObject> send) {
        if (hits == null) return;
        for (int i=0;i<hits.length();i++) {
            JSONObject row=hits.optJSONObject(i);
            if (row==null) continue;
            String address=row.optString("icon_url"), id=row.optString("id");
            if (address.isEmpty() || id.isEmpty()) continue;
            POOL.execute(() -> {
                try {
                    int[] colors = CACHE.get(address);
                    if (colors==null) {
                        colors=fetch(new URL(address));
                        if (colors==null) return;
                        CACHE.put(address,colors);
                    }
                    send.accept(new JSONObject().put("art",id).put("pixels",new JSONArray(colors)));
                } catch (Exception ignored) { /* Search and installation do not require an icon. */ }
            });
        }
    }

    private static int[] fetch(URL url) throws Exception {
        if (!"https".equals(url.getProtocol()) || !("cdn.modrinth.com".equalsIgnoreCase(url.getHost())
                || "media.forgecdn.net".equalsIgnoreCase(url.getHost()) || "mediafilez.forgecdn.net".equalsIgnoreCase(url.getHost()))
                || url.getUserInfo()!=null || url.getPort()!=-1) return null;
        HttpURLConnection c=(HttpURLConnection) url.openConnection();
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(5000);
        c.setReadTimeout(8000);
        c.setRequestProperty("User-Agent","PABLO-EXT0/VortexMC Android");
        try {
            if(c.getResponseCode()!=200) return null;
            ByteArrayOutputStream buffer=new ByteArrayOutputStream();
            try(InputStream stream=c.getInputStream()) {
                byte[] block=new byte[8192];
                for(int n;(n=stream.read(block))!=-1;) {
                    if(buffer.size()+n>1024*1024)return null;
                    buffer.write(block,0,n);
                }
            }
            byte[] data=buffer.toByteArray();
            BitmapFactory.Options opts=new BitmapFactory.Options();
            opts.inJustDecodeBounds=true;
            BitmapFactory.decodeByteArray(data,0,data.length,opts);
            if(opts.outWidth<1||opts.outHeight<1||opts.outWidth>4096||opts.outHeight>4096)return null;
            opts.inJustDecodeBounds=false;
            opts.inSampleSize=Math.max(1,Math.max(opts.outWidth,opts.outHeight)/96);
            Bitmap decoded=BitmapFactory.decodeByteArray(data,0,data.length,opts);
            if(decoded==null)return null;
            Bitmap scaled=Bitmap.createScaledBitmap(decoded,64,64,true);
            int[] pixels=new int[4096];
            scaled.getPixels(pixels,0,64,0,0,64,64);
            if(scaled!=decoded) scaled.recycle();
            decoded.recycle();
            return pixels;
        } finally { c.disconnect(); }
    }
}
