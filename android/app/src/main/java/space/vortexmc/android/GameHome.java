package space.vortexmc.android;

import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;

import org.json.JSONObject;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashSet;
import java.util.Set;
import java.security.MessageDigest;

/** Copies a selected SAF instance into an isolated native game home and checkpoints native saves. */
public final class GameHome {
    private static final String DIR = DocumentsContract.Document.MIME_TYPE_DIR;
    private static final String[] COLUMNS = {DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME, DocumentsContract.Document.COLUMN_MIME_TYPE};
    private GameHome() {}

    static File existing(Context context, Uri tree, String id) throws Exception {
        if (!validId(id)) throw new IllegalArgumentException("Invalid game home selection");
        File base = new File(context.getFilesDir(), "game-homes").getCanonicalFile();
        String scope = digest(tree.getAuthority() + "\n" + DocumentsContract.getTreeDocumentId(tree) + "\n" + id);
        File home = new File(new File(base, scope), id);
        if (!home.equals(home.getCanonicalFile())) throw new IllegalArgumentException("Linked game home");
        return home;
    }

    /** Resolves and validates the selected instance, then stages its minecraft directory privately. */
    public static File stage(Context context, Uri tree, String id) throws Exception {
        if (context == null || tree == null || !validId(id)) throw new IllegalArgumentException("Invalid game home selection");
        Uri root = doc(tree, DocumentsContract.getTreeDocumentId(tree));
        Uri instances = child(context, tree, root, "instances", true);
        Uri instance = child(context, tree, instances, id, true);
        JSONObject metadata = new JSONObject(read(context, child(context, tree, instance, "instance.json", false), 1024 * 1024));
        if (!id.equals(metadata.optString("id", ""))) throw new IllegalArgumentException("Instance metadata id does not match selection");
        Uri minecraft = child(context, tree, instance, "minecraft", true);
        File base = new File(context.getFilesDir(), "game-homes").getCanonicalFile();
        if (!base.exists() && !base.mkdirs()) throw new IllegalStateException("Could not create private game home");
        File target = existing(context, tree, id);
        if (!target.toPath().startsWith(base.toPath()) || target.equals(base)) throw new IllegalArgumentException("Unsafe instance id");
        if (target.isDirectory()) return target; // Keep the latest native local saves across launches.
        File parent = target.getParentFile();
        if (!parent.exists() && !parent.mkdirs()) throw new IllegalStateException("Could not create private game home");
        File staging = new File(parent, id + ".stage-" + java.util.UUID.randomUUID()).getCanonicalFile();
        if (!staging.mkdirs()) throw new IllegalStateException("Could not create staged game home");
        try {
            copySaf(context, tree, minecraft, staging, new HashSet<String>());
            if (!staging.renameTo(target)) throw new IllegalStateException("Could not activate staged game home");
            return target;
        } catch (Exception e) { removeTree(staging, base); throw e; }
    }

    /** Creates a new timestamped checkpoint containing an independent copy of native saves. */
    public static void archive(Context context, Uri tree, String id, File gameHome) throws Exception {
        if (context == null || tree == null || !validId(id) || gameHome == null || !gameHome.isDirectory())
            throw new IllegalArgumentException("Invalid checkpoint source");
        File root = gameHome.getCanonicalFile();
        File saves = new File(root, "saves").getCanonicalFile();
        if (!saves.toPath().startsWith(root.toPath()) || !saves.isDirectory()) throw new IllegalArgumentException("Game home has no saves directory");
        Uri instance = child(context, tree, child(context, tree, doc(tree, DocumentsContract.getTreeDocumentId(tree)), "instances", true), id, true);
        JSONObject metadata = new JSONObject(read(context, child(context, tree, instance, "instance.json", false), 1024 * 1024));
        if (!id.equals(metadata.optString("id", ""))) throw new IllegalArgumentException("Instance metadata id does not match selection");
        Uri minecraft = child(context, tree, instance, "minecraft", true);
        Uri checkpoints;
        try { checkpoints = child(context, tree, minecraft, "vortex-checkpoints", true); }
        catch (Exception absent) { checkpoints = DocumentsContract.createDocument(context.getContentResolver(), minecraft, DIR, "vortex-checkpoints"); }
        if (checkpoints == null) throw new IllegalStateException("Could not create checkpoint folder");
        String name = "checkpoint-" + System.currentTimeMillis() + "-" + java.util.UUID.randomUUID().toString().substring(0, 8);
        Uri checkpoint = DocumentsContract.createDocument(context.getContentResolver(), checkpoints, DIR, name);
        if (checkpoint == null) throw new IllegalStateException("Could not create checkpoint");
        try {
            Uri destSaves = DocumentsContract.createDocument(context.getContentResolver(), checkpoint, DIR, "saves");
            if (destSaves == null) throw new IllegalStateException("Could not create checkpoint saves folder");
            copyLocal(context, saves, destSaves);
        } catch (Exception e) {
            try { DocumentsContract.deleteDocument(context.getContentResolver(), checkpoint); } catch (Exception ignored) {}
            throw e;
        }
    }

    private static boolean validId(String id) {
        if (id == null || id.isEmpty() || id.length() > 64) return false;
        for (int i=0;i<id.length();i++) { char c=id.charAt(i); if (!(c>='a'&&c<='z') && !(c>='0'&&c<='9') && c!='-') return false; }
        return id.charAt(0)!='-';
    }
    private static Uri doc(Uri tree, String id) { return DocumentsContract.buildDocumentUriUsingTree(tree,id); }
    private static Uri child(Context c, Uri tree, Uri parent, String name, boolean directory) throws Exception {
        Uri listing=DocumentsContract.buildChildDocumentsUriUsingTree(tree,DocumentsContract.getDocumentId(parent));
        try (Cursor cur=c.getContentResolver().query(listing, COLUMNS, android.os.Bundle.EMPTY, null)) {
            if(cur==null) throw new IllegalStateException("Folder contents unavailable");
            int ii=cur.getColumnIndexOrThrow(COLUMNS[0]), ni=cur.getColumnIndexOrThrow(COLUMNS[1]), mi=cur.getColumnIndexOrThrow(COLUMNS[2]);
            while(cur.moveToNext()) if(name.equals(cur.getString(ni)) && (!directory || DIR.equals(cur.getString(mi)))) return doc(tree,cur.getString(ii));
        }
        throw new IllegalArgumentException("Required instance document not found: "+name);
    }
    private static String read(Context c, Uri u, int limit) throws Exception {
        try(InputStream in=c.getContentResolver().openInputStream(u)) { if(in==null) throw new IllegalStateException("Could not read metadata");
            java.io.ByteArrayOutputStream out=new java.io.ByteArrayOutputStream(); byte[] b=new byte[8192]; int n,total=0;
            while((n=in.read(b))!=-1) { total+=n; if(total>limit) throw new IllegalArgumentException("Metadata too large"); out.write(b,0,n); }
            return new String(out.toByteArray(),StandardCharsets.UTF_8); }
    }
    private static void copySaf(Context c, Uri tree, Uri from, File to, Set<String> visited) throws Exception {
        String pid=DocumentsContract.getDocumentId(from); if(!visited.add(pid)) throw new IllegalArgumentException("Provider loop or linked directory rejected");
        Uri listing=DocumentsContract.buildChildDocumentsUriUsingTree(tree,pid);
        try(Cursor cur=c.getContentResolver().query(listing, COLUMNS, android.os.Bundle.EMPTY, null)) {
            if(cur==null) throw new IllegalStateException("Folder contents unavailable");
            int ii=cur.getColumnIndexOrThrow(COLUMNS[0]),ni=cur.getColumnIndexOrThrow(COLUMNS[1]),mi=cur.getColumnIndexOrThrow(COLUMNS[2]);
            while(cur.moveToNext()) {
                String name=cur.getString(ni), childId=cur.getString(ii), mime=cur.getString(mi);
                safeName(name);
                if ("vortex-checkpoints".equals(name) || ".vortex-play-stats.json".equals(name)) continue;
                File out=new File(to,name).getCanonicalFile(); if(!out.toPath().startsWith(to.getCanonicalFile().toPath())) throw new IllegalArgumentException("Unsafe document path");
                if (out.exists()) throw new java.io.IOException("Duplicate document in instance.");
                Uri child=doc(tree,childId);
                if(DIR.equals(mime)) { if(!out.mkdir()) throw new IllegalStateException("Could not create staged folder"); copySaf(c,tree,child,out,visited); }
                else copyStream(c.getContentResolver().openInputStream(child),new FileOutputStream(out));
            }
        }
    }
    static File importWorld(Context context, Uri source, File home) throws Exception {
        Uri folder = doc(source, DocumentsContract.getTreeDocumentId(source));
        String name;
        try (Cursor row = context.getContentResolver().query(folder, COLUMNS, android.os.Bundle.EMPTY, null)) {
            if (row == null || !row.moveToFirst()) throw new java.io.IOException("World folder unavailable.");
            name = row.getString(row.getColumnIndexOrThrow(COLUMNS[1]));
        }
        safeName(name);
        child(context, source, folder, "level.dat", false);
        File base = context.getCacheDir().getCanonicalFile();
        File scratch = java.nio.file.Files.createTempDirectory(base.toPath(), "world-import-").toFile();
        try {
            File world = new File(new File(scratch, "saves"), name);
            if (!world.mkdirs()) throw new java.io.IOException("Cannot stage world.");
            copySaf(context, source, folder, world, new HashSet<>());
            File level = new File(world, "level.dat");
            if (!level.isFile() || level.length() == 0) throw new java.io.IOException("Missing or empty level.dat.");
            return WorldTransfer.copy(scratch, name, home);
        } finally {
            removeTree(scratch, base);
        }
    }

    /** A selected resource tree is copied read-only, never merged into the user's existing files. */
    static void importResources(Context context, Uri source, File home) throws Exception {
        Uri root = doc(source, DocumentsContract.getTreeDocumentId(source));
        child(context,source,root,"assets",true);
        for (String marker : HorizonLaunch.MARKERS) child(context,source,root,marker,false);
        stageResources(home, stage -> copySaf(context, source, root, stage, new HashSet<>()));
    }

    interface ResourceCopy { void copy(File stage) throws Exception; }

    static void stageResources(File home, ResourceCopy copy) throws Exception {
        if (!home.isDirectory() || !home.equals(home.getCanonicalFile()))
            throw new java.io.IOException("Invalid Horizon instance.");
        File parent = home;
        for (String name : new String[]{".local","horizon-client"}) {
            parent = new File(parent,name);
            if (java.nio.file.Files.isSymbolicLink(parent.toPath()) ||
                    (!parent.isDirectory() && !parent.mkdir()))
                throw new java.io.IOException("Unsafe Horizon resource directory.");
        }
        File target = new File(parent,"26.3");
        if (java.nio.file.Files.exists(target.toPath(),java.nio.file.LinkOption.NOFOLLOW_LINKS))
            throw new java.io.IOException("This instance already contains resources. Choose an empty instance.");
        File staging = java.nio.file.Files.createTempDirectory(parent.toPath(),".resources-").toFile();
        try {
            copy.copy(staging);
            HorizonLaunch.validateResources(staging);
            java.nio.file.Files.move(staging.toPath(),target.toPath(),java.nio.file.StandardCopyOption.ATOMIC_MOVE);
        } finally {
            if (staging.exists()) removeTree(staging,parent);
        }
    }

    static void copyLocal(Context c, File from, Uri dest) throws Exception {
        File[] children=from.listFiles(); if(children==null) throw new IllegalStateException("Cannot read native saves");
        for(File f:children) { if (".vortex-play-stats.json".equals(f.getName())) continue; safeName(f.getName()); if(java.nio.file.Files.isSymbolicLink(f.toPath()) || (!f.isDirectory() && !f.isFile())) throw new IllegalArgumentException("Symbolic links are not allowed");
            if(f.isDirectory()) { Uri d=DocumentsContract.createDocument(c.getContentResolver(),dest,DIR,f.getName()); if(d==null) throw new IllegalStateException("Could not create checkpoint folder"); copyLocal(c,f,d); }
            else { Uri d=DocumentsContract.createDocument(c.getContentResolver(),dest,"application/octet-stream",f.getName()); if(d==null) throw new IllegalStateException("Could not create checkpoint file"); copyStream(new FileInputStream(f),c.getContentResolver().openOutputStream(d,"w")); }
        }
    }
    private static void copyStream(InputStream in, OutputStream out) throws Exception { if(in==null||out==null) throw new IllegalStateException("Could not copy game data"); try(InputStream a=in;OutputStream b=out){byte[] buf=new byte[65536];int n;while((n=a.read(buf))!=-1)b.write(buf,0,n);b.flush();} }
    private static void safeName(String name) { if(name==null||name.isEmpty()||".".equals(name)||"..".equals(name)||name.contains("/")||name.contains("\\")||name.indexOf('\0')>=0) throw new IllegalArgumentException("Unsafe document name"); }
    private static String digest(String value) throws Exception { byte[] bytes=MessageDigest.getInstance("SHA-256").digest(value.getBytes(StandardCharsets.UTF_8)); StringBuilder out=new StringBuilder(); for(byte b:bytes) out.append(String.format(java.util.Locale.ROOT,"%02x",b&255)); return out.toString(); }
    static void discard(Context context, Uri tree, String id) throws Exception {
        File home = existing(context,tree,id);
        if (home.exists()) removeTree(home,home.getParentFile());
    }

    static void clearSetup(File scratch,File root) throws Exception {
        if (!scratch.getName().startsWith(".horizon-install-") || !root.equals(scratch.getParentFile())
                || !scratch.equals(scratch.getCanonicalFile())) throw new java.io.IOException("Unsafe temporary directory");
        removeTree(scratch,root);
    }
    private static void removeTree(File file, File base) throws Exception { if(java.nio.file.Files.isSymbolicLink(file.toPath())) throw new java.io.IOException("Unsafe staging link"); File canonical=file.getCanonicalFile(); if(!canonical.toPath().startsWith(base.getCanonicalFile().toPath())||canonical.equals(base.getCanonicalFile())) throw new IllegalArgumentException("Unsafe cleanup path"); if(file.isDirectory()){File[] a=file.listFiles();if(a!=null)for(File f:a)removeTree(f,base);} if(!file.delete())throw new IllegalStateException("Could not clear prior staging data"); }
}
