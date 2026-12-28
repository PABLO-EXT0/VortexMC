package space.vortexmc.android;

import android.content.Context;
import android.net.Uri;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.BufferedOutputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Locale;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** Modrinth v2 catalog access and verified, per-instance content installation. */
public final class AndroidCatalog {
    private static final String API = "https://api.modrinth.com/v2";
    private static final String API_HOST = "api.modrinth.com";
    private static final String CDN_HOST = "cdn.modrinth.com";
    private static final int CONNECT_TIMEOUT = 15000;
    private static final int READ_TIMEOUT = 30000;
    private static final int MAX_JSON = 4 * 1024 * 1024;
    private static final long MAX_DOWNLOAD = 512L * 1024 * 1024;
    private static final long MAX_EXPANDED = 2L * 1024 * 1024 * 1024;
    private static final int MAX_ZIP_ENTRIES = 100000;

    private AndroidCatalog() {}

    /** Search Modrinth. Search facets are encoded by the API and results are normalized for the UI. */
    public static JSONObject search(JSONObject command) throws IOException {
        if (command == null) throw new IllegalArgumentException("Search options are required");
        String source = clean(command.optString("source", "modrinth"), 32).toLowerCase(Locale.ROOT);
        if (!source.isEmpty() && !"modrinth".equals(source)) throw new IOException("Unsupported catalog source");
        String content = contentValue(clean(command.optString("content", "Mods"), 32));
        String projectType = projectType(content);
        String query = clean(command.optString("query", ""), 256);
        String loader = clean(command.optString("loader", ""), 64).toLowerCase(Locale.ROOT);
        if ("all".equals(loader) || "any".equals(loader)) loader = "";
        String version = clean(command.optString("version", ""), 64);
        String category = categoryValue(clean(command.optString("category", "All categories"), 64));
        String sort = sortValue(clean(command.optString("sort", "relevance"), 32));
        if (!("relevance".equals(sort) || "downloads".equals(sort) || "follows".equals(sort)
                || "newest".equals(sort) || "updated".equals(sort))) sort = "relevance";
        int offset = Math.max(0, Math.min(100000, command.optInt("offset", 0)));
        JSONArray facets = new JSONArray();
        facets.put(new JSONArray().put("project_type:" + projectType));
        if (!command.optBoolean("incompatible") && !loader.isEmpty() && ("mod".equals(projectType) || "modpack".equals(projectType)))
            facets.put(new JSONArray().put("categories:" + loader));
        if (!command.optBoolean("incompatible") && !version.isEmpty()) facets.put(new JSONArray().put("versions:" + version));
        if (!category.isEmpty()) facets.put(new JSONArray().put("categories:" + category));
        String address = API + "/search?query=" + enc(query) + "&facets=" + enc(facets.toString())
                + "&index=" + enc(sort) + "&offset=" + offset + "&limit=20";
        JSONObject response = getJson(address);
        if (command.optBoolean("incompatible")) {
            JSONArray raw = response.optJSONArray("hits");
            if (raw != null) for (int i=0; i<raw.length(); i++) {
                JSONObject item = raw.optJSONObject(i);
                if (item == null) continue;
                boolean accepts = includes(item.optJSONArray("versions"),version)
                        && (!projectType.startsWith("mod") || includes(item.optJSONArray("categories"),loader));
                if (!accepts) try { item.put("project_type","incompatible"); }
                catch (JSONException ignored) { }
            }
        }
        return normalizeSearch(response, offset);
    }

    private static boolean includes(JSONArray values,String value) {
        if (values!=null) for (int i=0;i<values.length();i++) if(value.equals(values.optString(i))) return true;
        return false;
    }

    /** Resolve the latest compatible version, verify its SHA-512, then install into the selected instance. */
    public static void install(Context context, File home, JSONObject command) throws IOException {
        install(context, home, command, new CatalogTransfer((label, done, total) -> {}));
    }
    static void install(Context context, File home, JSONObject command, CatalogTransfer transfer) throws IOException {
        transfer.progress("Checking compatibility", 0, 0);
        if (context == null || home == null || command == null)
            throw new IllegalArgumentException("Context, instance and catalog selection are required");
        String project = clean(command.optString("project", ""), 128);
        if (!project.matches("[A-Za-z0-9_-]{1,128}")) throw new IOException("Invalid Modrinth project id");
        String content = projectType(contentValue(clean(command.optString("content", "Mods"), 32)));
        String loader = clean(command.optString("loader", "fabric"), 64).toLowerCase(Locale.ROOT);
        String gameVersion = clean(command.optString("version", "1.21.4"), 64);
        JSONArray loaders = new JSONArray();
        if ("mod".equals(content) || "modpack".equals(content)) {
            if (!loader.matches("fabric|quilt|forge|neoforge|horizon"))
                throw new IOException("Unsupported mod loader: " + loader);
            loaders.put("horizon".equals(loader) ? "fabric" : loader);
        }
        String address = API + "/project/" + enc(project) + "/version?game_versions="
                + enc(new JSONArray().put(gameVersion).toString());
        if (loaders.length() > 0) address += "&loaders=" + enc(loaders.toString());
        JSONArray versions = getJsonArray(address);
        JSONObject version = chooseVersion(versions);
        JSONObject file = chooseFile(version);
        String filename = safeFilename(file.optString("filename", ""));
        String hash = file.optJSONObject("hashes") == null ? "" : file.optJSONObject("hashes").optString("sha512", "");
        String download = file.optString("url", "");
        long expectedSize = file.optLong("size", -1);
        if (!hash.matches("(?i)[0-9a-f]{128}")) throw new IOException("Modrinth file has no valid SHA-512 digest");
        URL downloadUrl = checkedUrl(download, CDN_HOST);
        if (expectedSize <= 0 || expectedSize > MAX_DOWNLOAD) throw new IOException("Catalog file is outside the supported size limit");

        Path root = safeHome(home);
        Path stage = Files.createTempFile(root, ".modrinth-", ".part");
        try {
            download(downloadUrl, stage, expectedSize, hash.toLowerCase(Locale.ROOT), transfer, filename);
            transfer.check();
            String receipt;
            if ("modpack".equals(content)) {
                ModrinthPack.install(context, stage.toFile(), root.toFile(), transfer);
                receipt = "modpack";
            } else if ("mod".equals(content)) {
                File stagedFile = stage.toFile();
                FabricMods.Mod mod = FabricMods.importJar(context, Uri.fromFile(stagedFile), root.toFile());
                receipt = "mods/" + mod.file.getName();
            } else if ("world".equals(content)) {
                validateZip(stage.toFile());
                Path savesDir = safeChildDirectory(root, "saves");
                String worldName = filename.replaceAll("(?i)[.]zip$", "").replaceAll("[^A-Za-z0-9._ -]", "_").trim();
                if (worldName.isEmpty() || ".".equals(worldName) || "..".equals(worldName)) worldName = "World";
                Path worldDir = savesDir.resolve(worldName).normalize();
                if (!worldDir.getParent().equals(savesDir) || Files.exists(worldDir, LinkOption.NOFOLLOW_LINKS))
                    throw new IOException("A world with this name already exists");
                Files.createDirectory(worldDir);
                unzipSafe(stage.toFile(), worldDir);
                receipt = "saves/" + worldName;
            } else if ("datapack".equals(content)) {
                validateZip(stage.toFile());
                Path targetDir = safeChildDirectory(root, "datapacks");
                String outputName = filename.replaceAll("(?i)\\.(jar|zip)$", "") + ".zip";
                Path target = targetDir.resolve(outputName).normalize();
                if (!target.getParent().equals(targetDir) || Files.exists(target, LinkOption.NOFOLLOW_LINKS)
                        || Files.exists(targetDir.resolve(outputName + ".disabled"), LinkOption.NOFOLLOW_LINKS))
                    throw new IOException("A datapack with this filename already exists");
                receipt = "datapacks/" + outputName;
                try { Files.move(stage, target, StandardCopyOption.ATOMIC_MOVE); }
                catch (java.nio.file.AtomicMoveNotSupportedException e) { throw new IOException("Atomic install is unavailable", e); }
            } else {
                InstancePacks.validate(stage.toFile(),"resourcepack".equals(content) ? InstancePacks.Kind.RESOURCE : InstancePacks.Kind.SHADER);
                String folder = "resourcepack".equals(content) ? "resourcepacks" : "shaderpacks";
                Path targetDir = safeChildDirectory(root, folder);
                String ext = ".zip";
                String outputName = filename.replaceAll("(?i)\\.(jar|zip)$", "") + ext;
                Path target = targetDir.resolve(outputName).normalize();
                if (!target.getParent().equals(targetDir) || Files.exists(target, LinkOption.NOFOLLOW_LINKS)
                        || Files.exists(targetDir.resolve(outputName+".disabled"),LinkOption.NOFOLLOW_LINKS))
                    throw new IOException("A pack with this filename already exists");
                receipt = folder + "/" + outputName;
                try { Files.move(stage, target, StandardCopyOption.ATOMIC_MOVE); }
                catch (java.nio.file.AtomicMoveNotSupportedException e) { throw new IOException("Atomic pack installation is unavailable", e); }
            }
            context.getSharedPreferences("modrinth-installs", Context.MODE_PRIVATE).edit()
                    .putString(root.toString()+"/"+project,receipt).apply();
        } finally {
            Files.deleteIfExists(stage);
        }
    }

    static String compactDownloads(long value) {
        if (value < 0) return "";
        if (value < 1000) return Long.toString(value);
        long unit = value >= 1_000_000_000 ? 1_000_000_000 : value >= 1_000_000 ? 1_000_000 : 1000;
        String suffix = unit == 1000 ? "K" : unit == 1_000_000 ? "M" : "B";
        return String.format(Locale.ROOT, "%.1f", value/(double)unit).replaceFirst("[.]0$","") + suffix;
    }

    static JSONObject normalizeSearch(JSONObject response, int offset) throws IOException {
        try {
            JSONArray raw = response.optJSONArray("hits");
            if (raw == null) throw new IOException("Invalid Modrinth search response");
            JSONArray hits = new JSONArray();
            for (int i = 0; i < raw.length(); i++) {
                JSONObject item = raw.optJSONObject(i);
                if (item == null) continue;
                String type = item.optString("project_type", "mod");
                JSONArray cats = item.optJSONArray("categories");
                String category = type;
                for (int c=0; cats!=null && c<cats.length(); c++) {
                    String value=cats.optString(c,"");
                    if (value.isEmpty() || value.matches("fabric|forge|neoforge|quilt|liteloader|modloader")) continue;
                    category=value;
                    break;
                }
                JSONObject hit = new JSONObject();
                hit.put("id", item.optString("project_id", item.optString("slug", "")));
                hit.put("title", item.optString("title", item.optString("slug", "Untitled")));
                hit.put("author", item.optString("author", "Unknown"));
                hit.put("category", category);
                hit.put("updated", item.optString("date_modified", ""));
                hit.put("summary", item.optString("description", ""));
                String count=compactDownloads(item.optLong("downloads",-1));
                hit.put("downloads", count.isEmpty() ? "" : count+" downloads");
                hit.put("count", count);
                hit.put("can_install", "mod".equals(type) || "modpack".equals(type)
                        || "resourcepack".equals(type) || "shader".equals(type)
                        || "datapack".equals(type) || "world".equals(type));
                hit.put("modpack", "modpack".equals(type));
                String icon = item.optString("icon_url", "");
                try { if (!icon.isEmpty()) icon = checkedUrl(icon, CDN_HOST).toString(); }
                catch (IOException invalidIcon) { icon = ""; }
                hit.put("icon", icon).put("icon_url", icon);
                hits.put(hit);
            }
            return new JSONObject().put("hits", hits).put("more", response.optInt("total_hits", offset + raw.length()) > offset + raw.length());
        } catch (JSONException e) { throw new IOException("Invalid Modrinth search response", e); }
    }

    static JSONObject chooseVersion(JSONArray versions) throws IOException {
        if (versions == null || versions.length() == 0) throw new IOException("No compatible Modrinth version is available");
        JSONObject firstRelease = null;
        for (int i = 0; i < versions.length(); i++) {
            JSONObject value = versions.optJSONObject(i);
            if (value == null) continue;
            if ("release".equalsIgnoreCase(value.optString("version_type", ""))) return value;
            if (firstRelease == null) firstRelease = value;
        }
        if (firstRelease == null) throw new IOException("No usable Modrinth version is available");
        return firstRelease;
    }

    private static JSONObject chooseFile(JSONObject version) throws IOException {
        JSONArray files = version.optJSONArray("files");
        if (files == null || files.length() == 0) throw new IOException("Modrinth version has no downloadable file");
        JSONObject fallback = null;
        for (int i = 0; i < files.length(); i++) {
            JSONObject item = files.optJSONObject(i);
            if (item == null) continue;
            if (fallback == null) fallback = item;
            if (item.optBoolean("primary", false)) return item;
        }
        if (fallback == null) throw new IOException("Modrinth version has no usable file");
        return fallback;
    }

    // Same public search endpoint as the desktop launcher. Never forward profile or folder data.
    static JSONObject curseSearch(JSONObject command) throws Exception {
        String content=contentValue(command.optString("content","Mods"));
        int kind=content.equals("mod") ? 6 : content.equals("modpack") ? 4471 : content.equals("shader") ? 6552 : 12;
        int offset=Math.max(0,Math.min(9980,command.optInt("offset")));
        String sort=sortValue(command.optString("sort",""));
        int order="downloads".equals(sort) ? 6 : "updated".equals(sort) ? 3 : "newest".equals(sort) ? 11 : 2;
        String url="https://cf-proxy.vortexmc.workers.dev/v1/mods/search?gameId=432&classId="+kind
                +"&pageSize=20&index="+offset+"&sortField="+order+"&sortOrder=desc&searchFilter="+enc(clean(command.optString("query"),256));
        if (!command.optBoolean("incompatible")) {
            url+="&gameVersion="+enc(clean(command.optString("version","1.21.4"),64));
            String cfLoader = clean(command.optString("loader", "fabric"), 32).toLowerCase(Locale.ROOT);
            int loaderId = "forge".equals(cfLoader) ? 1 : "neoforge".equals(cfLoader) ? 6 : "quilt".equals(cfLoader) ? 5 : 4;
            if (kind==6 || kind==4471) url+="&modLoaderType="+loaderId;
        }
        byte[] bytes=request(checkedUrl(url,"cf-proxy.vortexmc.workers.dev"),MAX_JSON);
        return curseRows(new JSONObject(new String(bytes, StandardCharsets.UTF_8)),offset);
    }

    static JSONObject curseRows(JSONObject response,int offset) throws Exception {
        JSONArray raw=response.getJSONArray("data"), hits=new JSONArray();
        for (int i=0;i<raw.length();i++) {
            JSONObject row=raw.getJSONObject(i);
            String slug=row.optString("slug");
            if (!slug.matches("[a-zA-Z0-9_-]{1,160}")) continue;
            String count=compactDownloads(row.optLong("downloadCount",-1));
            JSONObject logo=row.optJSONObject("logo");
            JSONArray authors=row.optJSONArray("authors"), categories=row.optJSONArray("categories");
            String author=authors==null || authors.optJSONObject(0)==null ? "" : authors.optJSONObject(0).optString("name");
            String category=categories==null || categories.optJSONObject(0)==null ? "" : categories.optJSONObject(0).optString("name");
            hits.put(new JSONObject().put("id","cf:"+slug).put("title",row.optString("name",slug))
                .put("author",author).put("category",category).put("updated",row.optString("dateModified"))
                .put("summary",row.optString("summary")).put("count",count).put("downloads",count.isEmpty()?"":count+" downloads")
                .put("icon_url",logo==null?"":logo.optString("thumbnailUrl")).put("can_install",false));
        }
        JSONObject page=response.optJSONObject("pagination");
        int next=offset+raw.length();
        return new JSONObject().put("hits",hits).put("next",next)
                .put("more",raw.length()>0 && next<10000 && (page==null ? raw.length()==20 : next<page.optInt("totalCount")));
    }

    static Uri curseProject(String project,String content,String query) {
        if (!project.matches("cf:[a-zA-Z0-9_-]{1,160}"))
            return Uri.parse("https://www.curseforge.com/minecraft/search").buildUpon().appendQueryParameter("search",query).build();
        String path="Modpacks".equals(content)?"modpacks":"Shaders".equals(content)?"shaders":
                "Resource packs".equals(content)?"texture-packs":"mc-mods";
        return Uri.parse("https://www.curseforge.com/minecraft/"+path+"/"+project.substring(3));
    }

    private static JSONObject getJson(String address) throws IOException {
        try { return new JSONObject(new String(request(checkedUrl(address, API_HOST), MAX_JSON), StandardCharsets.UTF_8)); }
        catch (JSONException e) { throw new IOException("Invalid Modrinth API response", e); }
    }
    private static JSONArray getJsonArray(String address) throws IOException {
        try { return new JSONArray(new String(request(checkedUrl(address, API_HOST), MAX_JSON), StandardCharsets.UTF_8)); }
        catch (JSONException e) { throw new IOException("Invalid Modrinth API response", e); }
    }
    private static byte[] request(URL url, int limit) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setInstanceFollowRedirects(false);
        connection.setConnectTimeout(CONNECT_TIMEOUT); connection.setReadTimeout(READ_TIMEOUT);
        connection.setRequestProperty("User-Agent", "VortexMC/Android (Modrinth catalog)");
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) throw new IOException("Modrinth request failed with HTTP " + connection.getResponseCode());
            try (InputStream input = new BufferedInputStream(connection.getInputStream()); ByteArrayOutputStream output = new ByteArrayOutputStream()) {
                byte[] buffer = new byte[16384];
                for (int n; (n = input.read(buffer)) != -1;) { if (output.size() + n > limit) throw new IOException("Modrinth response is too large"); output.write(buffer, 0, n); }
                return output.toByteArray();
            }
        } finally { connection.disconnect(); }
    }
    private static void download(URL url, Path target, long expectedSize, String expectedHash, CatalogTransfer transfer, String filename) throws IOException {
        transfer.progress(filename, 0, expectedSize);
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setInstanceFollowRedirects(false); connection.setConnectTimeout(CONNECT_TIMEOUT); connection.setReadTimeout(READ_TIMEOUT);
        connection.setRequestProperty("User-Agent", "VortexMC/Android (Modrinth catalog)");
        try {
            if (connection.getResponseCode() != HttpURLConnection.HTTP_OK) throw new IOException("Modrinth download failed with HTTP " + connection.getResponseCode());
            MessageDigest digest = sha512(); long total = 0;
            try (InputStream input = new BufferedInputStream(connection.getInputStream());
                 BufferedOutputStream output = new BufferedOutputStream(new FileOutputStream(target.toFile()))) {
                byte[] buffer = new byte[32768];
                for (int n; (n = input.read(buffer)) != -1;) {
                    total += n; if (total > expectedSize || total > MAX_DOWNLOAD) throw new IOException("Modrinth download exceeds expected size");
                    digest.update(buffer, 0, n); output.write(buffer, 0, n);
                    transfer.progress(filename, total, expectedSize);
                }
            }
            if (total != expectedSize) throw new IOException("Modrinth download size mismatch");
            if (!hex(digest.digest()).equals(expectedHash)) throw new IOException("Modrinth SHA-512 verification failed");
        } finally { connection.disconnect(); }
    }

    static void validateZip(File archive) throws IOException {
        long expanded = 0; int count = 0;
        try (ZipFile zip = new ZipFile(archive)) {
            java.util.Enumeration<? extends ZipEntry> entries = zip.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement(); String name = entry.getName();
                if (++count > MAX_ZIP_ENTRIES || name.isEmpty() || name.startsWith("/") || name.startsWith("\\") || name.indexOf('\\') >= 0 || name.indexOf('\0') >= 0)
                    throw new IOException("Unsafe or oversized pack archive");
                for (String part : name.split("/", -1)) if ("..".equals(part)) throw new IOException("Unsafe path in pack archive");
                long size = entry.getSize(), compressed = entry.getCompressedSize();
                if (size < 0 || compressed < 0 || size > MAX_EXPANDED - expanded || (expanded += size) > MAX_EXPANDED || (size > 1024 * 1024 && compressed == 0)
                        || (compressed > 0 && size / compressed > 1000)) throw new IOException("Unsafe expanded pack archive");
            }
            if (count == 0) throw new IOException("Pack archive is empty");
        } catch (java.util.zip.ZipException e) { throw new IOException("Catalog pack is not a valid zip archive", e); }
    }

    static Path safeHome(File home) throws IOException {
        if (Files.isSymbolicLink(home.toPath()) || !home.isDirectory()) throw new IOException("Unsafe private instance home");
        return home.getCanonicalFile().toPath();
    }
    static Path safeChildDirectory(Path root, String name) throws IOException {
        Path directory = root.resolve(name);
        if (Files.exists(directory, LinkOption.NOFOLLOW_LINKS)) {
            if (Files.isSymbolicLink(directory) || !Files.isDirectory(directory) || !directory.toRealPath().getParent().equals(root.toRealPath()))
                throw new IOException("Unsafe pack storage directory");
        } else Files.createDirectory(directory);
        return directory.toRealPath();
    }
    private static URL checkedUrl(String value, String host) throws IOException {
        URL url = new URL(value);
        if (!"https".equalsIgnoreCase(url.getProtocol()) || !host.equalsIgnoreCase(url.getHost()) || url.getUserInfo() != null
                || (url.getPort() != -1 && url.getPort() != 443)) throw new IOException("Untrusted Modrinth HTTPS address");
        return url;
    }
    private static void unzipSafe(File archive, Path dest) throws IOException {
        Path canonicalDest = dest.toRealPath();
        try (ZipFile zip = new ZipFile(archive)) {
            java.util.Enumeration<? extends ZipEntry> entries = zip.entries();
            byte[] buf = new byte[32768];
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement();
                Path out = canonicalDest.resolve(entry.getName()).normalize();
                if (!out.startsWith(canonicalDest)) throw new IOException("Unsafe world entry path");
                if (entry.isDirectory()) {
                    Files.createDirectories(out);
                    continue;
                }
                Files.createDirectories(out.getParent());
                try (InputStream in = zip.getInputStream(entry);
                     BufferedOutputStream bos = new BufferedOutputStream(new FileOutputStream(out.toFile()))) {
                    int n;
                    while ((n = in.read(buf)) >= 0) bos.write(buf, 0, n);
                }
            }
        }
    }

    private static String projectType(String content) throws IOException {
        switch (content) {
            case "mod": case "modpack": case "resourcepack": case "shader":
            case "datapack": case "world": return content;
            default: throw new IOException("Unsupported catalog content type");
        }
    }
    private static String contentValue(String value) throws IOException {
        String normalized = value.trim().toLowerCase(Locale.ROOT).replace(' ', '-');
        switch (normalized) {
            case "mod": case "mods": case "horizon-mod": case "horizon-mods": return "mod";
            case "modpack": case "modpacks": return "modpack";
            case "shader": case "shaders": return "shader";
            case "resource-pack": case "resource-packs": case "resourcepack": case "resourcepacks": return "resourcepack";
            case "datapack": case "datapacks": case "data-pack": case "data-packs": return "datapack";
            case "world": case "worlds": return "world";
            default: throw new IOException("Unsupported catalog content type");
        }
    }
    private static String categoryValue(String value) {
        String normalized = value.trim().toLowerCase(Locale.ROOT);
        if (normalized.isEmpty() || "all categories".equals(normalized)) return "";
        if ("api and library".equals(normalized)) return "library";
        if ("bug fixes".equals(normalized)) return "utility";
        return normalized.replace(' ', '-');
    }
    private static String sortValue(String value) {
        String normalized = value.trim().toLowerCase(Locale.ROOT);
        if ("recently updated".equals(normalized)) return "updated";
        return normalized;
    }
    private static String safeFilename(String value) throws IOException {
        String name = new File(value).getName();
        if (!name.equals(value) || name.isEmpty() || name.length() > 180 || name.equals(".") || name.equals("..") || name.indexOf('/') >= 0 || name.indexOf('\\') >= 0)
            throw new IOException("Invalid Modrinth filename");
        return name;
    }
    private static String clean(String value, int max) throws IOException {
        if (value == null || value.length() > max || value.indexOf('\n') >= 0 || value.indexOf('\r') >= 0) throw new IOException("Invalid catalog option");
        return value.trim();
    }
    private static String enc(String value) throws IOException { return URLEncoder.encode(value, "UTF-8"); }
    private static MessageDigest sha512() { try { return MessageDigest.getInstance("SHA-512"); } catch (NoSuchAlgorithmException e) { throw new AssertionError(e); } }
    private static String hex(byte[] bytes) { StringBuilder out = new StringBuilder(bytes.length * 2); for (byte b : bytes) out.append(String.format(Locale.ROOT, "%02x", b & 255)); return out.toString(); }
}
