package space.vortexmc.android;


import android.content.Context;
import java.io.File;
import java.io.IOException;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;


import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.UUID;

/** SAF-backed local instance library. Documents providers are treated as untrusted input. */
public final class SafInstanceLibrary {
    private static final String DIR = DocumentsContract.Document.MIME_TYPE_DIR;
    private static final String META = "instance.json";
    private static final int MAX_META = 1024 * 1024;
    private static final String[] DOC_COLUMNS = {
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE
    };

    private SafInstanceLibrary() {}

    public static JSONObject emptyList() {
        JSONObject out = new JSONObject();
        try { out.put("items", new JSONArray()); out.put("folder", ""); }
        catch (JSONException ignored) {}
        return out;
    }

    public static JSONObject list(Context context, Uri tree, String selected) {
        JSONArray items = new JSONArray();
        String folder = tree == null ? "" : DocumentsContract.getTreeDocumentId(tree);
        String message = null;
        try {
            Uri instances = ensureInstances(context, tree);
            for (Doc d : children(context, tree, instances)) {
                if (!d.isDir()) continue;
                try {
                    JSONObject data = readMetadata(context, tree, child(context, tree, d.id, META, false));
                    String id = data.getString("id");
                    if (!id.equals(d.name) || !validId(id)) continue;
                    String name = requiredText(data, "name", 64);
                    String loader = loaderOf(data);
                    String version = requiredText(data, "mc_version", 64);
                    JSONObject item = new JSONObject();
                    item.put("id", id); item.put("name", name); item.put("loader", loader); item.put("version", version);
                    item.put("loader_version", data.optString("loader_version", ""));
                    File home = GameHome.existing(context, tree, id);
                    item.put("worlds",countEntries(home,true));
                    item.put("screenshots",countEntries(home,false));
                    JSONObject stats = SessionHistory.read(home);
                    item.put("played", stats.optLong("last_played", 0));
                    item.put("seconds", stats.optLong("playtime_s", 0));
                    item.put("sessions", stats.optLong("sessions", 0));
                    if ("horizon".equals(loader)) {
                        try {
                            HorizonLaunch.validateHome(context.getFilesDir(), home);
                            item.put("prepared", new File(context.getApplicationInfo().nativeLibraryDir,"libhorizon_android.so").isFile());
                        } catch (Exception missing) { item.put("prepared",false); }
                    }
                    items.put(item);
                } catch (Exception ignored) { /* Skip malformed or incomplete instance folders. */ }
            }
        } catch (Exception e) { message = safeMessage(e); }
        JSONObject out = new JSONObject();
        try {
            out.put("items", items); out.put("folder", folder);
            if (selected != null && !selected.isEmpty()) out.put("selected", selected);
            if (message != null) out.put("error", message);
        } catch (JSONException ignored) {}
        return out;
    }

    // A shallow count only. Full tree checks and locks run when copying a world.
    private static int countEntries(File home,boolean worlds) {
        File dir=new File(home,worlds ? "saves" : "screenshots");
        if (!dir.isDirectory() || java.nio.file.Files.isSymbolicLink(dir.toPath())) return 0;
        File[] entries=dir.listFiles();
        if (entries==null) return 0;
        int count=0;
        for(File entry:entries) {
            if (entry.getName().startsWith(".") || java.nio.file.Files.isSymbolicLink(entry.toPath())) continue;
            if (worlds) {
                File level=new File(entry,"level.dat");
                if (entry.isDirectory() && java.nio.file.Files.isRegularFile(level.toPath(),java.nio.file.LinkOption.NOFOLLOW_LINKS)
                        && level.length()>0) count++;
            } else if (entry.isFile() && entry.getName().toLowerCase(Locale.ROOT).endsWith(".png")) count++;
        }
        return count;
    }

    public static JSONObject create(Context context, Uri tree, JSONObject command) throws Exception {
        String name = requiredText(command, "name", 64);
        String loader = normalizeLoader(requiredText(command, "loader", 16));
        String version = requiredText(command, "version", 64);
        Uri instances = ensureInstances(context, tree);
        String id = newId(name);
        Uri dest = createDirectory(context, tree, instances, id);
        boolean success = false;
        try {
            Uri game = createDirectory(context, tree, dest, "minecraft");
            JSONObject data = new JSONObject();
            data.put("id", id); data.put("name", name); setLoader(data, loader); data.put("mc_version", version);
            data.put("created", System.currentTimeMillis() / 1000.0); data.put("last_played", JSONObject.NULL);
            data.put("playtime_s", 0); data.put("sessions", 0); data.put("longest_session_s", 0);
            data.put("memory_mb", 4096); data.put("width", 0); data.put("height", 0);
            data.put("java_path", ""); data.put("jvm_args", "");
            data.put("loader_version", "");
            if ("horizon".equals(loader)) { data.put("horizon_build", ""); data.put("horizon_channel", "native"); data.put("horizon_auto_update", false); }
            writeMetadata(context, tree, dest, data);
            success = true;
            return list(context, tree, id);
        } finally { if (!success) deleteCreatedFolder(context, dest); }
    }

    static JSONObject readInstanceMetadata(Context context, Uri tree, String id) throws Exception {
        if (!validId(id)) throw new IllegalArgumentException("Invalid instance");
        Uri instances = ensureInstances(context, tree);
        Uri target = findChild(context, tree, instances, id, true);
        String docId = DocumentsContract.getDocumentId(target);
        JSONObject current = readMetadata(context, tree, child(context, tree, docId, META, false));
        validateMetadata(current, id);
        return current;
    }

    static JSONObject restoreFromTrash(Context context, Uri tree, JSONObject data, File localMinecraft) throws Exception {
        String id = requiredText(data, "id", 64);
        if (!validId(id)) throw new IllegalArgumentException("Invalid instance id");
        Uri instances = ensureInstances(context, tree);
        try {
            findChild(context, tree, instances, id, true);
            id = newId(data.optString("name", "restored"));
            data.put("id", id);
        } catch (Exception ignored) { }
        Uri dest = createDirectory(context, tree, instances, id);
        boolean success = false;
        try {
            Uri game = createDirectory(context, tree, dest, "minecraft");
            if (localMinecraft != null && localMinecraft.isDirectory()) {
                GameHome.copyLocal(context, localMinecraft, game);
            }
            writeMetadata(context, tree, dest, data);
            success = true;
            return list(context, tree, id);
        } finally {
            if (!success) deleteCreatedFolder(context, dest);
        }
    }

    static JSONObject deleteInstance(Context context, Uri tree, String id, String confirmedName) throws Exception {
        if (!validId(id)) throw new IllegalArgumentException("Invalid instance");
        Uri instances=ensureInstances(context,tree);
        Uri target=findChild(context,tree,instances,id,true);
        String docId=DocumentsContract.getDocumentId(target);
        if (docId.equals(DocumentsContract.getTreeDocumentId(tree)) ||
                docId.equals(DocumentsContract.getDocumentId(instances))) throw new IOException("Unsafe instance folder");
        JSONObject current=readMetadata(context,tree,child(context,tree,docId,META,false));
        validateMetadata(current,id);
        if (!id.equals(current.getString("id")) || !confirmedName.equals(current.getString("name")))
            throw new IllegalArgumentException("Instance changed. Confirm the name again.");
        GameHome.existing(context,tree,id);
        if (!DocumentsContract.deleteDocument(context.getContentResolver(),target))
            throw new IOException("Storage provider refused to delete this instance.");
        GameHome.discard(context,tree,id);
        return list(context,tree,"").put("message","Instance deleted.");
    }

    public static JSONObject duplicate(Context context, Uri tree, JSONObject command) throws Exception {
        String sourceId = requiredText(command, "id", 64);
        if (!validId(sourceId)) throw new IllegalArgumentException("Bad instance id");
        Uri instances = ensureInstances(context, tree);
        Uri source = findChild(context, tree, instances, sourceId, true);
        JSONObject original = readMetadata(context, tree, child(context, tree, DocumentsContract.getDocumentId(source), META, false));
        validateMetadata(original, sourceId);
        String duplicateName = requiredText(original, "name", 64);
        duplicateName = (duplicateName.length() > 59 ? duplicateName.substring(0, 59).trim() : duplicateName) + " copy";
        String newId = newId(duplicateName);
        Uri dest = createDirectory(context, tree, instances, newId);
        boolean success = false;
        try {
            java.io.File current = GameHome.stage(context, tree, sourceId);
            copyChildren(context, tree, source, dest, new java.util.HashSet<String>(), false);
            GameHome.copyLocal(context, current, createDirectory(context, tree, dest, "minecraft"));
            JSONObject data = new JSONObject(original.toString());
            data.put("id", newId); data.put("name", duplicateName);
            data.put("created", System.currentTimeMillis() / 1000.0); data.put("last_played", JSONObject.NULL);
            data.put("playtime_s", 0); data.put("sessions", 0); data.put("longest_session_s", 0);
            writeMetadata(context, tree, dest, data);
            success = true;
            return list(context, tree, newId);
        } finally { if (!success) deleteCreatedFolder(context, dest); }
    }

    public static JSONObject importFrom(Context context, Uri tree, Uri sourceTree, JSONObject command) throws Exception {
        Uri instances = ensureInstances(context, tree);
        Uri sourceRoot = DocumentsContract.buildDocumentUriUsingTree(sourceTree, DocumentsContract.getTreeDocumentId(sourceTree));
        Uri sourceInstance = detectImportSource(context, sourceTree, sourceRoot);
        JSONObject incoming = readImportMetadata(context, sourceTree, sourceInstance);

        String name = incoming.optString("name", "Imported instance").trim();
        if (name.isEmpty() || name.length() > 64) name = "Imported instance";
        String loader = loaderOf(incoming);
        String version = requiredText(incoming, "mc_version", 64);
        String newId = newId(name);
        Uri dest = createDirectory(context, tree, instances, newId);
        boolean success = false;
        try {
            copyChildren(context, sourceTree, sourceInstance, dest, new java.util.HashSet<String>(), true);
            // Always create a Vortex game directory, preserving any existing imported game data.
            try { findChild(context, tree, dest, "minecraft", true); }
            catch (Exception missing) { createDirectory(context, tree, dest, "minecraft"); }
            incoming.put("id", newId); incoming.put("name", name); setLoader(incoming, loader);
            incoming.put("mc_version", version);
            incoming.put("java_path", ""); incoming.put("jvm_args", "");
            if (!incoming.has("loader_version")) incoming.put("loader_version", "");
            if (!incoming.has("memory_mb")) incoming.put("memory_mb", 4096);
            incoming.put("width", 0); incoming.put("height", 0);
            if (!incoming.has("created")) incoming.put("created", System.currentTimeMillis() / 1000.0);
            if (!incoming.has("last_played")) incoming.put("last_played", JSONObject.NULL);
            if (!incoming.has("playtime_s")) incoming.put("playtime_s", 0);
            if (!incoming.has("sessions")) incoming.put("sessions", 0);
            if (!incoming.has("longest_session_s")) incoming.put("longest_session_s", 0);
            writeMetadata(context, tree, dest, incoming);
            success = true;
            return list(context, tree, newId);
        } finally { if (!success) deleteCreatedFolder(context, dest); }
    }

    private static Uri detectImportSource(Context c, Uri tree, Uri root) throws Exception {
        if (hasChild(c, tree, root, META) || hasChild(c, tree, root, "instance.cfg")) return root;
        throw new IllegalArgumentException("No Vortex, Prism, or MultiMC instance found in that folder");
    }

    private static JSONObject readImportMetadata(Context c, Uri tree, Uri dir) throws Exception {
        if (hasChild(c, tree, dir, META)) {
            JSONObject data = readMetadata(c, tree, child(c, tree, DocumentsContract.getDocumentId(dir), META, false));
            validateMetadata(data, data.optString("id", ""));
            return data;
        }
        Uri cfg = child(c, tree, DocumentsContract.getDocumentId(dir), "instance.cfg", false);
        String raw = readText(c, cfg, MAX_META);
        String name = value(raw, "name", "Imported instance");
        String gameVersion = ""; String loader = "vanilla"; String build = "";
        if (hasChild(c, tree, dir, "mmc-pack.json")) {
            JSONObject pack = readMetadata(c, tree, child(c, tree, DocumentsContract.getDocumentId(dir), "mmc-pack.json", false));
            JSONArray components = pack.optJSONArray("components");
            if (components != null) for (int i = 0; i < components.length(); i++) {
                JSONObject comp = components.optJSONObject(i);
                if (comp == null) continue;
                String uid = comp.optString("uid", "");
                if ("net.minecraft".equals(uid)) gameVersion = comp.optString("version", "");
                else {
                    String kind = null;
                    switch (uid) {
                        case "net.fabricmc.fabric-loader": kind = "fabric"; break;
                        case "net.minecraftforge": kind = "forge"; break;
                        case "net.neoforged": kind = "neoforge"; break;
                        case "org.quiltmc.quilt-loader": kind = "quilt"; break;
                    }
                    if (kind != null) {loader = kind; build = comp.optString("version","");}
                }
            }
        }
        if (gameVersion.isEmpty()) gameVersion = value(raw, "IntendedVersion", "");
        if (gameVersion.isEmpty()) throw new IllegalArgumentException("Could not determine the Minecraft version of that instance");
        JSONObject data = new JSONObject();
        data.put("id", "imported"); data.put("name", name); setLoader(data, loader); data.put("loader_version", build);
        data.put("mc_version", gameVersion); data.put("memory_mb", 4096);
        return data;
    }

    private static String value(String config, String key, String fallback) {
        for (String line : config.split("\\r?\\n")) {
            int eq = line.indexOf('=');
            if (eq > 0 && key.equals(line.substring(0, eq).trim())) return line.substring(eq + 1).trim();
        }
        return fallback;
    }

    private static void validateMetadata(JSONObject data, String folderId) throws Exception {
        String id = requiredText(data, "id", 64);
        if (!validId(id) || (folderId != null && !folderId.isEmpty() && !"imported".equals(folderId) && !id.equals(folderId)))
            throw new IllegalArgumentException("Instance metadata has an invalid id");
        requiredText(data, "name", 64); requiredText(data, "mc_version", 64);
        loaderOf(data);
    }

    private static String loaderOf(JSONObject data) {
        String type = data.optString("type", "vanilla");
        if (!"vanilla".equals(type)) return normalizeLoader(type);
        String loader = data.optString("loader", "").trim();
        return loader.isEmpty() ? "vanilla" : normalizeLoader(loader);
    }

    private static void setLoader(JSONObject data, String loader) throws JSONException {
        boolean horizon = "horizon".equals(loader);
        data.put("type", horizon ? "horizon" : "vanilla");
        data.put("loader", horizon || "vanilla".equals(loader) ? "" : loader);
        if (horizon) {
            data.put("horizon_channel", "native");
            data.put("horizon_build", "");
            data.put("horizon_auto_update", false);
        }
    }

    private static String normalizeLoader(String loader) {
        String v = loader == null ? "" : loader.trim().toLowerCase(Locale.ROOT);
        if (java.util.Arrays.asList("vanilla","fabric","horizon","forge","neoforge","quilt").contains(v)) return v;
        throw new IllegalArgumentException("Unsupported instance loader");
    }

    private static String requiredText(JSONObject o, String key, int max) throws JSONException {
        String s = o.optString(key, "").trim();
        if (s.isEmpty() || s.length() > max || s.indexOf('\0') >= 0) throw new IllegalArgumentException("Invalid " + key);
        return s;
    }

    private static boolean validId(String id) {
        if (id == null || id.isEmpty() || id.length() > 64) return false;
        for (int i = 0; i < id.length(); i++) { char ch = id.charAt(i); if (!(ch >= 'a' && ch <= 'z') && !(ch >= '0' && ch <= '9') && ch != '-') return false; }
        return id.charAt(0) != '-';
    }

    private static String newId(String name) {
        StringBuilder slug = new StringBuilder(); boolean gap = false;
        for (int i = 0; i < name.length() && slug.length() < 40; i++) {
            char ch = Character.toLowerCase(name.charAt(i));
            if ((ch >= 'a' && ch <= 'z') || (ch >= '0' && ch <= '9')) { if (gap && slug.length() > 0) slug.append('-'); slug.append(ch); gap = false; }
            else gap = true;
        }
        String base = slug.toString().replaceAll("-+$", "");
        if (base.isEmpty()) base = "instance";
        return base + "-" + UUID.randomUUID().toString().replace("-", "").substring(0, 6);
    }

    private static Uri ensureInstances(Context c, Uri tree) throws Exception {
        Uri root = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree));
        for (Doc doc : children(c, tree, root)) {
            if ("instances".equals(doc.name)) {
                if (!doc.isDir()) throw new IllegalStateException("The instances path is a file.");
                return uri(c, tree, doc.id);
            }
        }
        return createDirectory(c, tree, root, "instances");
    }

    private static Uri findChild(Context c, Uri tree, Uri parent, String name, boolean dir) throws Exception {
        for (Doc d : children(c, tree, parent)) if (name.equals(d.name) && (!dir || d.isDir())) return uri(c, tree, d.id);
        throw new IllegalArgumentException("Folder or file not found: " + name);
    }

    private static boolean hasChild(Context c, Uri tree, Uri parent, String name) {
        try { findChild(c, tree, parent, name, false); return true; } catch (Exception e) { return false; }
    }

    private static Uri child(Context c, Uri tree, String parentId, String name, boolean dir) throws Exception {
        return findChild(c, tree, uri(c, tree, parentId), name, dir);
    }

    private static Uri createDirectory(Context c, Uri tree, Uri parent, String name) throws Exception {
        Uri created = DocumentsContract.createDocument(c.getContentResolver(), parent, DIR, name);
        if (created == null) throw new IllegalStateException("Could not create folder " + name);
        return created;
    }

    private static Uri createFile(Context c, Uri parent, String name, String mime) throws Exception {
        Uri created = DocumentsContract.createDocument(c.getContentResolver(), parent, mime, name);
        if (created == null) throw new IllegalStateException("Could not create file " + name);
        return created;
    }

    private static final class Doc {
        final String id, name, mime;
        Doc(String id, String name, String mime) { this.id = id; this.name = name; this.mime = mime; }
        boolean isDir() { return DIR.equals(mime); }
    }

    private static java.util.List<Doc> children(Context c, Uri tree, Uri parent) throws Exception {
        String parentId = DocumentsContract.getDocumentId(parent);
        Uri listing = DocumentsContract.buildChildDocumentsUriUsingTree(tree, parentId);
        java.util.ArrayList<Doc> result = new java.util.ArrayList<>();
        try (Cursor cur = c.getContentResolver().query(listing, DOC_COLUMNS, android.os.Bundle.EMPTY, null)) {
            if (cur == null) throw new IllegalStateException("Folder contents unavailable");
            int ii = cur.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DOCUMENT_ID);
            int ni = cur.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_DISPLAY_NAME);
            int mi = cur.getColumnIndexOrThrow(DocumentsContract.Document.COLUMN_MIME_TYPE);
            while (cur.moveToNext()) result.add(new Doc(cur.getString(ii), cur.getString(ni), cur.getString(mi)));
        }
        return result;
    }

    private static Uri uri(Context c, Uri tree, String id) { return DocumentsContract.buildDocumentUriUsingTree(tree, id); }

    private static JSONObject readMetadata(Context c, Uri tree, Uri file) throws Exception {
        String text = readText(c, file, MAX_META);
        return new JSONObject(text);
    }

    private static String readText(Context c, Uri file, int limit) throws Exception {
        try (InputStream in = c.getContentResolver().openInputStream(file)) {
            if (in == null) throw new IllegalStateException("Could not read instance metadata");
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream(); byte[] buf = new byte[8192]; int n, total = 0;
            while ((n = in.read(buf)) >= 0) { total += n; if (total > limit) throw new IllegalArgumentException("Metadata file is too large"); out.write(buf, 0, n); }
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        }
    }

    private static void writeMetadata(Context c, Uri tree, Uri dir, JSONObject data) throws Exception {
        Uri file;
        try { file = findChild(c, tree, dir, META, false); }
        catch (Exception absent) { file = createFile(c, dir, META, "application/json"); }
        try (OutputStream out = c.getContentResolver().openOutputStream(file, "wt")) {
            if (out == null) throw new IllegalStateException("Could not write instance metadata");
            out.write((data.toString() + "\n").getBytes(StandardCharsets.UTF_8)); out.flush();
        }
    }

    private static void copyChildren(Context c, Uri sourceTree, Uri source, Uri dest,
                                     java.util.Set<String> visited, boolean importRoot) throws Exception {
        String srcId = DocumentsContract.getDocumentId(source);
        boolean atRoot = visited.isEmpty();
        if (atRoot && source.getAuthority().equals(dest.getAuthority())) {
            visited.add(DocumentsContract.getDocumentId(dest));
        }
        if (!visited.add(srcId)) throw new IllegalArgumentException("The selected folders overlap or contain a loop.");
        for (Doc d : children(c, sourceTree, source)) {
            if (d.name == null || d.name.isEmpty() || ".".equals(d.name) || "..".equals(d.name)) continue;
            // Metadata is rewritten only after all source data has copied successfully.
            if (atRoot && !importRoot && "minecraft".equals(d.name)) continue;
            if (atRoot && (META.equals(d.name) || "instance.json.bak".equals(d.name))) continue;
            if (d.name.contains("/") || d.name.contains("\\")) throw new IllegalArgumentException("Invalid document name.");
            String outputName = importRoot && ".minecraft".equals(d.name) ? "minecraft" : d.name;
            if (d.isDir()) {
                Uri from = uri(c, sourceTree, d.id);
                Uri to = createDirectory(c, sourceTree, dest, outputName);
                copyChildren(c, sourceTree, from, to, visited, false);
            } else {
                Uri from = uri(c, sourceTree, d.id);
                Uri to = createFile(c, dest, outputName,
                        d.mime == null ? "application/octet-stream" : d.mime);
                copyBytes(c, from, to);
            }
        }
    }

    private static void deleteCreatedFolder(Context c, Uri folder) {
        // The destination was created by this operation. Avoid traversing provider-supplied names during rollback.
        try { DocumentsContract.deleteDocument(c.getContentResolver(), folder); } catch (Exception ignored) {}
    }

    private static void copyBytes(Context c, Uri from, Uri to) throws Exception {
        try (InputStream in = c.getContentResolver().openInputStream(from); OutputStream out = c.getContentResolver().openOutputStream(to, "w")) {
            if (in == null || out == null) throw new IllegalStateException("Could not copy instance data");
            byte[] buf = new byte[65536]; int n; while ((n = in.read(buf)) >= 0) out.write(buf, 0, n); out.flush();
        }
    }

    private static String safeMessage(Exception e) {
        String m = e.getMessage(); return m == null || m.trim().isEmpty() ? "Android folder access failed" : m;
    }
}
