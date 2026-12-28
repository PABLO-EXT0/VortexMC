package space.vortexmc.android;

import android.content.Context;
import android.net.Uri;

import org.tomlj.Toml;
import org.tomlj.TomlParseResult;
import org.tomlj.TomlArray;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** Safe, per-instance management of Horizon content .hmod packages. */
public final class HorizonMods {
    private static final long MAX_ARCHIVE = 64L * 1024 * 1024;
    private static final long MAX_EXPANDED = 512L * 1024 * 1024;
    private static final long MAX_ENTRY = 16L * 1024 * 1024;
    private static final int MAX_ENTRIES = 65536;
    private static final int MAX_MANIFEST = 256 * 1024;
    private static final Pattern ID = Pattern.compile("[a-z0-9_]{1,64}");
    private static final Set<String> KEYS;
    private static final Object LOCK = new Object();
    static {
        Set<String> keys = new HashSet<>();
        Collections.addAll(keys, "id", "name", "version", "description", "authors", "api", "side", "capabilities", "namespaces", "experimental");
        KEYS = Collections.unmodifiableSet(keys);
    }
    private HorizonMods() {}

    public static final class Mod {
        public final String id, name, version;
        public final boolean enabled;
        private Mod(String id, String name, String version, boolean enabled) {
            this.id=id; this.name=name; this.version=version; this.enabled=enabled;
        }
    }

    /** Imports a selected .hmod into this instance; new mods follow Horizon's off-by-default rule. */
    public static Mod importMod(Context context, Uri uri, File home) throws IOException {
        if (context == null || uri == null || home == null) throw new IllegalArgumentException("Context, selected .hmod and instance home are required");
        synchronized (LOCK) {
            File dir = modsDirectory(home);
            File stage = File.createTempFile(".horizon-mod-", ".part", dir);
            boolean installed = false;
            try {
                String path = uri.getPath();
                if (uri.getScheme() != null && "file".equalsIgnoreCase(uri.getScheme())) {
                    if (path == null || !path.toLowerCase(java.util.Locale.ROOT).endsWith(".hmod")) throw new IOException("Select a Horizon .hmod content mod; .hnmod native mods are not supported here");
                } else {
                    String name = queryDisplayName(context, uri);
                    if (name == null) name = uri.getLastPathSegment();
                    if (name == null || !name.toLowerCase(java.util.Locale.ROOT).endsWith(".hmod")) throw new IOException("Select a Horizon .hmod content mod; .hnmod native mods are not supported here");
                }
                try (InputStream in = openSelected(context, uri); java.io.OutputStream out = Files.newOutputStream(stage.toPath())) {
                    byte[] b = new byte[16384]; long total=0;
                    for(int n;(n=in.read(b))!=-1;) { total+=n; if(total>MAX_ARCHIVE) throw new IOException("Horizon mod exceeds 64 MiB"); out.write(b,0,n); }
                    if(total==0) throw new IOException("Selected Horizon mod is empty");
                }
                Mod metadata = inspect(stage);
                for (Mod m : list(home)) if (m.id.equals(metadata.id)) throw new IOException("A Horizon mod with id " + metadata.id + " is already installed");
                File destination = new File(dir, metadata.id + ".hmod");
                if (Files.exists(destination.toPath(), LinkOption.NOFOLLOW_LINKS)) throw new IOException("A Horizon mod with id " + metadata.id + " is already installed");
                atomicMove(stage, destination, "Horizon mod installation");
                installed = true;
                try { writeEnabled(home, metadata.id, false); }
                catch (IOException e) { Files.deleteIfExists(destination.toPath()); throw e; }
                return new Mod(metadata.id, metadata.name, metadata.version, false);
            } finally { if (!installed) Files.deleteIfExists(stage.toPath()); }
        }
    }

    public static List<Mod> list(File home) throws IOException {
        File dir = modsDirectory(home); File[] files=dir.listFiles();
        if(files==null) return Collections.emptyList();
        List<Mod> result=new ArrayList<>(); Set<String> ids=new HashSet<>();
        for(File f:files) {
            if(Files.isSymbolicLink(f.toPath())) throw new IOException("Symbolic link in Horizon mod storage");
            if(!f.getName().endsWith(".hmod")) continue;
            if(!f.isFile()) throw new IOException("Unexpected item in Horizon mod storage");
            Mod parsed=inspect(f);
            if(!f.getName().equals(parsed.id+".hmod")) throw new IOException("Horizon mod filename does not match its manifest id");
            if(!ids.add(parsed.id)) throw new IOException("Duplicate Horizon mod id in private storage: "+parsed.id);
            result.add(new Mod(parsed.id,parsed.name,parsed.version,readEnabled(home,parsed.id)));
        }
        result.sort(Comparator.comparing(m->m.id)); return result;
    }

    public static Mod setEnabled(File home, String id, boolean enabled) throws IOException {
        if(home==null || id==null || !ID.matcher(id).matches()) throw new IllegalArgumentException("Invalid Horizon mod id");
        synchronized(LOCK) {
            Mod found=null; for(Mod m:list(home)) if(m.id.equals(id)) found=m;
            if(found==null) throw new IOException("Installed Horizon mod not found");
            writeEnabled(home,id,enabled); return new Mod(found.id,found.name,found.version,enabled);
        }
    }

    private static File modsDirectory(File home) throws IOException {
        if(home==null) throw new IllegalArgumentException("Instance home is required");
        File root=home.getCanonicalFile();
        if(!root.isDirectory() || Files.isSymbolicLink(home.toPath())) throw new IOException("Unsafe private instance home");
        File dir=new File(root,"horizon-mods");
        if(!dir.exists()&&!dir.mkdir()) throw new IOException("Could not create private Horizon mod storage");
        if(Files.isSymbolicLink(dir.toPath())||!dir.isDirectory()||!dir.getCanonicalFile().getParentFile().equals(root)) throw new IOException("Unsafe private Horizon mod storage");
        return dir;
    }

    private static Mod inspect(File file) throws IOException {
        if(Files.isSymbolicLink(file.toPath())||!file.isFile()||file.length()<=0||file.length()>MAX_ARCHIVE) throw new IOException("Horizon .hmod must be a regular file no larger than 64 MiB");
        try(ZipFile zip=new ZipFile(file)) {
            ZipEntry manifest=null; int count=0; long expanded=0;
            java.util.Enumeration<? extends ZipEntry> entries=zip.entries();
            while(entries.hasMoreElements()) {
                ZipEntry e=entries.nextElement(); if(++count>MAX_ENTRIES) throw new IOException("Horizon mod has too many archive entries");
                validateEntry(e.getName()); long size=e.getSize();
                if(size<0) throw new IOException("Horizon mod has invalid archive entry sizes");
                if(size>MAX_ENTRY) throw new IOException("Horizon mod entry exceeds 16 MiB");
                expanded+=size; if(expanded>MAX_EXPANDED) throw new IOException("Horizon mod expands beyond 512 MiB");
                if("horizon-mod.toml".equals(e.getName())) { if(manifest!=null) throw new IOException("Duplicate horizon-mod.toml"); manifest=e; }
            }
            if(manifest==null) throw new IOException("Horizon .hmod is missing horizon-mod.toml");
            byte[] bytes; try(InputStream in=zip.getInputStream(manifest)) { bytes=readBounded(in,MAX_MANIFEST); }
            TomlParseResult parsed=Toml.parse(new String(bytes,StandardCharsets.UTF_8));
            if(parsed.hasErrors()) throw new IOException("Malformed horizon-mod.toml: "+parsed.errors().get(0).getMessage());
            for(String key:parsed.keySet()) if(!KEYS.contains(key)) throw new IOException("Unknown horizon-mod.toml key: "+key);
            String id=parsed.getString("id"), name=parsed.getString("name"), version=parsed.getString("version");
            if(id==null||!ID.matcher(id).matches()) throw new IOException("Invalid Horizon mod id");
            if(name==null||name.isEmpty()||name.length()>128) throw new IOException("Invalid Horizon mod name");
            if(version==null||version.isEmpty()||version.length()>128||version.contains("\n")||version.contains("\r")) throw new IOException("Invalid Horizon mod version");
            if(!"0.2".equals(parsed.getString("api"))) throw new IOException("Horizon content mods require api = \"0.2\"");
            if("server".equals(parsed.getString("side"))) throw new IOException("Server-only Horizon mods are not supported by the Android client");
            Object caps=parsed.get("capabilities");
            if(!(caps instanceof TomlArray)) throw new IOException("Horizon content mod must declare capability registries");
            TomlArray capabilities=(TomlArray)caps; boolean registries=false;
            for(int i=0;i<capabilities.size();i++) {
                String capability=capabilities.getString(i);
                if(capability==null) throw new IOException("Invalid Horizon mod capability");
                if("registries".equals(capability)) registries=true;
            }
            if(!registries) throw new IOException("Horizon content mod must declare capability registries");
            return new Mod(id,name,version,false);
        } catch(java.util.zip.ZipException e) { throw new IOException("Selected file is not a valid Horizon .hmod archive",e); }
    }

    private static void validateEntry(String name) throws IOException {
        if(name==null||name.isEmpty()||name.startsWith("/")||name.startsWith("\\")||name.indexOf('\0')>=0||name.indexOf('\\')>=0||name.matches("(?i)^[a-z]:.*")) throw new IOException("Unsafe path in Horizon mod archive");
        for(String part:name.split("/",-1)) if("..".equals(part)) throw new IOException("Unsafe path in Horizon mod archive");
    }
    private static byte[] readBounded(InputStream in,int max) throws IOException {
        ByteArrayOutputStream out=new ByteArrayOutputStream(); byte[] b=new byte[8192];
        for(int n;(n=in.read(b))!=-1;) { if(out.size()+n>max) throw new IOException("horizon-mod.toml is too large"); out.write(b,0,n); }
        return out.toByteArray();
    }
    private static InputStream openSelected(Context c,Uri u) throws IOException {
        if("file".equalsIgnoreCase(u.getScheme())) { String p=u.getPath(); if(p==null) throw new IOException("Selected file path is invalid"); File f=new File(p); if(Files.isSymbolicLink(f.toPath())||!f.isFile()) throw new IOException("Selected .hmod must be a regular file"); return new FileInputStream(f); }
        InputStream in=c.getContentResolver().openInputStream(u); if(in==null) throw new IOException("Could not open selected Horizon mod"); return in;
    }
    private static String queryDisplayName(Context c,Uri u) {
        try(android.database.Cursor cursor=c.getContentResolver().query(u,new String[]{android.provider.OpenableColumns.DISPLAY_NAME},null,null,null)) {
            return cursor!=null&&cursor.moveToFirst()?cursor.getString(0):null;
        } catch(RuntimeException e) { return null; }
    }
    private static boolean readEnabled(File home,String id) throws IOException {
        File config=new File(home.getCanonicalFile(),"horizon-mods.txt"); if(Files.isSymbolicLink(config.toPath())) throw new IOException("Unsafe Horizon mod settings file");
        if(!config.isFile()) return false;
        for(String line:Files.readAllLines(config.toPath(),StandardCharsets.UTF_8)) if(line.trim().equals("mod."+id+":true")) return true;
        return false;
    }
    private static void writeEnabled(File home,String id,boolean enabled) throws IOException {
        File root=home.getCanonicalFile(), config=new File(root,"horizon-mods.txt");
        if(Files.isSymbolicLink(config.toPath())) throw new IOException("Unsafe Horizon mod settings file");
        List<String> lines=config.isFile()?Files.readAllLines(config.toPath(),StandardCharsets.UTF_8):new ArrayList<>();
        String key="mod."+id+":"; boolean replaced=false; List<String> out=new ArrayList<>();
        for(String line:lines) { if(line.trim().startsWith(key)) { if(!replaced) out.add(key+enabled); replaced=true; } else out.add(line); }
        if(!replaced) out.add(key+enabled);
        File tmp=File.createTempFile(".horizon-mods-", ".part",root); boolean moved=false;
        try { Files.write(tmp.toPath(),out,StandardCharsets.UTF_8); atomicMove(tmp,config,"Horizon mod settings update"); moved=true; }
        finally { if(!moved) Files.deleteIfExists(tmp.toPath()); }
    }
    private static void atomicMove(File source,File target,String action) throws IOException {
        try { Files.move(source.toPath(),target.toPath(),StandardCopyOption.ATOMIC_MOVE); }
        catch(java.nio.file.AtomicMoveNotSupportedException e) { throw new IOException("Atomic "+action+" is unavailable",e); }
    }
}
