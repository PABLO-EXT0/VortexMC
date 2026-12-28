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
    static final int PAGE = 16;
    static final class Entry {
        final String id, label;
        Entry(String id, String label) { this.id=id; this.label=label; }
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
            String name=tags.isEmpty() ? "Skin "+hash.substring(0,6) : tags.substring(0,Math.min(tags.length(),42));
            result.add(new Entry(hash,name+(row.optBoolean("slim")?" · Slim":" · Classic")));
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
            entries.add(new Entry(id,row.optString("alias","Cape")+(worn?" · Equipped":"")));
        }
        if (active) entries.add(new Entry("","Remove cape"));
        return entries;
    }

    static JSONObject page(int offset) throws Exception {
        String url="https://laby.net/api/v3/search/textures/skin?size="+PAGE+"&offset="+offset+"&order=most_used";
        return new JSONObject(new String(request(null,url,"GET",null,null),StandardCharsets.UTF_8));
    }

    static JSONObject preview(Context app, String hash) throws Exception {
        if (!hash.matches("[a-f0-9]{16,64}")) throw new IOException();
        byte[] png=request(null,"https://texture.laby.net/"+hash+".png","GET",null,null);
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
