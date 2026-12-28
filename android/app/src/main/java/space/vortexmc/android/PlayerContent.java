package space.vortexmc.android;

import android.content.Context;
import java.io.*;
import java.net.URL;
import javax.net.ssl.HttpsURLConnection;
import java.nio.charset.StandardCharsets;
import java.util.*;
import org.json.*;

/** Public skin textures and private profile edits have separate, fixed origins. */
final class PlayerContent {
    private static final String PROFILE = "https://api.minecraftservices.com/minecraft/profile";
    static final int PAGE = 12;
    private static final java.util.Map<String, Boolean> CATALOG_SLIM = new java.util.concurrent.ConcurrentHashMap<>();
    static final class Entry {
        final String id, label, url;
        final boolean equipped;
        Entry(String id, String label) { this(id, label, "", false); }
        Entry(String id, String label, String url, boolean equipped) {
            this.id=id; this.label=label; this.url=url; this.equipped=equipped;
        }
    }

    static List<Entry> catalog(JSONObject response) throws Exception {
        JSONArray rows = response.getJSONArray("results");
        List<Entry> result = new ArrayList<>();
        Set<String> seen = new HashSet<>();
        for (int i=0; i<Math.min(PAGE, rows.length()); i++) {
            JSONObject row=rows.optJSONObject(i);
            if (row==null) continue;
            String hash=row.optString("image_hash").toLowerCase(Locale.ROOT);
            if (!hash.matches("[a-f0-9]{16,64}") || !seen.add(hash)) continue;
            String tags=row.optString("tags").replaceAll("[^\\p{L}\\p{N} _-]"," ").trim();
            boolean slim = row.optBoolean("slim");
            CATALOG_SLIM.put(hash, slim);
            String name=tags.isEmpty() ? "Skin "+hash.substring(0,6) : tags.substring(0,Math.min(tags.length(),28));
            result.add(new Entry(hash,name+(slim?" · Slim":" · Classic")));
        }
        return result;
    }

    static List<Entry> capes(JSONObject profile, String uuid) throws Exception {
        if (!uuid.equalsIgnoreCase(profile.getString("id").replace("-",""))) throw new IOException();
        List<Entry> entries=new ArrayList<>();
        JSONArray rows=profile.getJSONArray("capes");
        boolean active=false;
        for (int i=0;i<rows.length();i++) {
            JSONObject row=rows.getJSONObject(i);
            String id=row.getString("id");
            if (!id.matches("(?i)[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}")) continue;
            boolean worn="ACTIVE".equals(row.optString("state"));
            active |= worn;
            entries.add(new Entry(id,row.optString("alias","Cape"),row.optString("url",""),worn));
        }
        if (active) entries.add(new Entry("","Remove cape","",false));
        return entries;
    }

    static byte[] downloadTexture(String url) throws Exception {
        if (url == null || (!url.startsWith("https://texture.laby.net/")
                && !url.startsWith("http://textures.minecraft.net/")
                && !url.startsWith("https://textures.minecraft.net/"))) {
            throw new IOException("Disallowed texture host");
        }
        String secure = url.startsWith("http://textures.minecraft.net/")
                ? "https://" + url.substring("http://".length()) : url;
        return request(null, secure, "GET", null, null);
    }

    static JSONArray toPixelArray(int[] pixels) {
        JSONArray arr = new JSONArray();
        if (pixels != null) {
            for (int px : pixels) arr.put(px);
        }
        return arr;
    }

    static JSONObject catalogWithPreviews(Context app, int offset) throws Exception {
        JSONObject response = page(offset);
        List<Entry> rows = catalog(response);
        JSONArray rawResults = response.optJSONArray("results");
        boolean hasMore = rawResults != null && rawResults.length() >= PAGE;
        int count = rows.size();
        int[][] previews = new int[count][];
        java.util.concurrent.ExecutorService pool = java.util.concurrent.Executors.newFixedThreadPool(4);
        try {
            List<java.util.concurrent.Future<?>> futures = new ArrayList<>();
            for (int i = 0; i < count; i++) {
                final int idx = i;
                final String hash = rows.get(i).id;
                futures.add(pool.submit(() -> {
                    try {
                        byte[] png = downloadTexture("https://texture.laby.net/" + hash + ".png");
                        previews[idx] = LocalSkin.previewFrontBytes(png);
                    } catch (Exception ignored) { }
                }));
            }
            for (java.util.concurrent.Future<?> f : futures) {
                try { f.get(); } catch (Exception ignored) { }
            }
        } finally {
            pool.shutdownNow();
        }
        JSONArray items = new JSONArray();
        for (int i = 0; i < count; i++) {
            Entry e = rows.get(i);
            String[] parts = e.label.split(" · ", 2);
            String title = parts[0];
            String meta = parts.length > 1 ? parts[1] : "Classic";
            items.put(new JSONObject()
                    .put("id", e.id)
                    .put("name", title)
                    .put("meta", meta)
                    .put("fav", false)
                    .put("equipped", false)
                    .put("pixels", toPixelArray(previews[i])));
        }
        return new JSONObject()
                .put("section", "Catalog")
                .put("offset", offset)
                .put("has_more", hasMore)
                .put("note", count == 0 ? "No more skins on Laby.net." : "Tap any skin to preview it.")
                .put("items", items);
    }

    static JSONObject capesWithPreviews(MinecraftSession owner) throws Exception {
        List<Entry> capes = owned(owner);
        JSONArray items = new JSONArray();
        for (Entry e : capes) {
            int[] px = null;
            if (!e.url.isEmpty()) {
                try { px = LocalSkin.capePreviewBytes(downloadTexture(e.url)); }
                catch (Exception ignored) { }
            }
            items.put(new JSONObject()
                    .put("id", e.id)
                    .put("name", e.label)
                    .put("meta", e.id.isEmpty() ? "Unequip" : (e.equipped ? "Equipped" : "Owned cape"))
                    .put("fav", false)
                    .put("equipped", e.equipped)
                    .put("pixels", toPixelArray(px)));
        }
        return new JSONObject()
                .put("section", "Capes")
                .put("offset", 0)
                .put("has_more", false)
                .put("note", capes.isEmpty() ? "No owned capes on " + owner.name + "." : "Tap a cape to equip or remove it.")
                .put("items", items);
    }

    static JSONObject page(int offset) throws Exception {
        String url="https://laby.net/api/v3/search/textures/skin?size="+PAGE+"&offset="+offset+"&order=most_used";
        return new JSONObject(new String(request(null,url,"GET",null,null),StandardCharsets.UTF_8));
    }

    static JSONObject preview(Context app, String hash) throws Exception {
        if (!hash.matches("[a-f0-9]{16,64}")) throw new IOException();
        byte[] png=request(null,"https://texture.laby.net/"+hash+".png","GET",null,null);
        LocalSkin.setSlim(app, Boolean.TRUE.equals(CATALOG_SLIM.get(hash)));
        return LocalSkin.saveBytes(app,png);
    }

    static List<Entry> owned(MinecraftSession owner) throws Exception {
        requireOwner(owner);
        byte[] bytes=request(owner,PROFILE,"GET",null,null);
        return capes(new JSONObject(new String(bytes,StandardCharsets.UTF_8)),owner.uuid);
    }

    static void cape(MinecraftSession owner, Entry selected) throws Exception {
        requireOwner(owner);
        boolean clear=selected.id.isEmpty();
        byte[] data=clear ? null : new JSONObject().put("capeId", selected.id).toString().getBytes(StandardCharsets.UTF_8);
        request(owner,PROFILE+"/capes/active",clear?"DELETE":"PUT","application/json",data);
    }

    static byte[] multipart(byte[] png,String variant,String boundary) throws IOException {
        if (!"classic".equals(variant) && !"slim".equals(variant)) throw new IOException();
        ByteArrayOutputStream body=new ByteArrayOutputStream();
        String prefix="--"+boundary+"\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n"+variant+
                "\r\n--"+boundary+"\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n";
        body.write(prefix.getBytes(StandardCharsets.US_ASCII));
        body.write(png);
        body.write(("\r\n--"+boundary+"--\r\n").getBytes(StandardCharsets.US_ASCII));
        return body.toByteArray();
    }

    static void upload(Context app, MinecraftSession owner, String variant, String expected) throws Exception {
        requireOwner(owner);
        byte[] png=LocalSkin.selected(app,expected);
        String boundary="Vortex"+UUID.randomUUID();
        request(owner,PROFILE+"/skins","POST","multipart/form-data; boundary="+boundary,multipart(png,variant,boundary));
    }

    private static void requireOwner(MinecraftSession owner) throws IOException {
        if (owner==null || owner.offlineOnly() || MinecraftSession.current()!=owner) throw new IOException();
    }

    private static byte[] request(MinecraftSession owner,String url,String method,String type,byte[] body) throws Exception {
        HttpsURLConnection c=(HttpsURLConnection)new URL(url).openConnection();
        try {
            c.setInstanceFollowRedirects(false);
            c.setUseCaches(false);
            c.setConnectTimeout(10000);
            c.setReadTimeout(16000);
            c.setRequestMethod(method);
            c.setRequestProperty("User-Agent","VortexMC-Android");
            if (owner!=null) {
                requireOwner(owner);
                if (!url.equals(PROFILE) && !url.equals(PROFILE+"/skins") && !url.equals(PROFILE+"/capes/active"))
                    throw new IOException();
                c.setRequestProperty("Authorization","Bearer "+owner.token);
            }
            if (body!=null) {
                c.setDoOutput(true);
                c.setRequestProperty("Content-Type",type);
                c.setFixedLengthStreamingMode(body.length);
                try (OutputStream output=c.getOutputStream()) { output.write(body); }
            }
            int status=c.getResponseCode();
            if (status<200 || status>=300) throw new IOException();
            if (!"GET".equals(method)) return new byte[0];
            try (InputStream input=c.getInputStream(); ByteArrayOutputStream bytes=new ByteArrayOutputStream()) {
                byte[] buf=new byte[8192]; int count;
                while ((count=input.read(buf))!=-1) {
                    if (bytes.size()+count>1024*1024) throw new IOException();
                    bytes.write(buf,0,count);
                }
                return bytes.toByteArray();
            }
        } finally { c.disconnect(); }
    }
}
