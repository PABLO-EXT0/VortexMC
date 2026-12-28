package space.vortexmc.android;

import android.content.Context;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.database.Cursor;
import java.io.*;
import java.nio.file.*;
import java.util.*;
import java.util.zip.ZipFile;

/** Keep local and downloaded packs under the same per-instance directories. */
final class InstancePacks {
    enum Kind { RESOURCE, SHADER, MODPACK }

    static Path directory(File home, Kind kind) throws IOException {
        if (kind==Kind.MODPACK) throw new IOException("Select a resource or shader pack");
        return AndroidCatalog.safeChildDirectory(AndroidCatalog.safeHome(home),
                kind==Kind.RESOURCE ? "resourcepacks" : "shaderpacks");
    }

    static List<String> list(File home, Kind kind) throws IOException {
        Path directory=directory(home,kind);
        List<String> names=new ArrayList<>();
        try (DirectoryStream<Path> paths=Files.newDirectoryStream(directory)) {
            for(Path path:paths) {
                String name=path.getFileName().toString();
                if (!name.startsWith(".") && name.toLowerCase(Locale.ROOT).matches(".+[.]zip([.]disabled)?")
                        && Files.isRegularFile(path,LinkOption.NOFOLLOW_LINKS)) names.add(name);
            }
        }
        names.sort(String.CASE_INSENSITIVE_ORDER);
        return names;
    }

    static void toggle(File home, Kind kind, String name) throws IOException {
        if(!list(home,kind).contains(name)) throw new IOException("Pack is no longer available");
        Path dir=directory(home,kind);
        Path dest=dir.resolve(name.endsWith(".disabled") ? name.substring(0,name.length()-9) : name+".disabled");
        if (Files.exists(dest,LinkOption.NOFOLLOW_LINKS)) throw new IOException("Pack already exists");
        Files.move(dir.resolve(name),dest,StandardCopyOption.ATOMIC_MOVE);
    }

    static void validate(File file,Kind kind) throws IOException {
        AndroidCatalog.validateZip(file);
        try(ZipFile archive=new ZipFile(file)) {
            if(kind==Kind.RESOURCE && (archive.getEntry("pack.mcmeta")==null || archive.getEntry("pack.mcmeta").isDirectory()))
                throw new IOException("Missing pack.mcmeta in the selected resource pack");
            if(kind==Kind.SHADER && !archive.stream().anyMatch(e-> !e.isDirectory() && e.getName().startsWith("shaders/")))
                throw new IOException("Missing shaders directory in this pack");
        }
    }

    static void importFile(Context app, File home, Uri uri, Kind kind, Preparation progress) throws Exception {
        String name=null;
        try(Cursor cursor=app.getContentResolver().query(uri,new String[]{OpenableColumns.DISPLAY_NAME},null,null,null)) {
            if(cursor!=null && cursor.moveToFirst()) name=cursor.getString(0);
        }
        String extension=kind==Kind.MODPACK ? ".mrpack" : ".zip";
        if(name==null || !name.toLowerCase(Locale.ROOT).endsWith(extension) || name.startsWith(".")
                || name.length()>180 || name.contains("/") || name.contains("\\") || name.matches(".*[\\p{Cntrl}].*"))
            throw new IOException("Choose a valid "+extension+" file");
        Path stage=Files.createTempFile(AndroidCatalog.safeHome(home),".import-", ".part");
        try {
            try(InputStream in=app.getContentResolver().openInputStream(uri); OutputStream out=Files.newOutputStream(stage)) {
                if(in==null) throw new IOException("Cannot read the selected archive");
                int n; long size=0; byte[] buffer=new byte[65536];
                while((n=in.read(buffer))!=-1) {
                    progress.check();
                    if((size+=n)>512L*1024*1024) throw new IOException("Selected archive exceeds 512 MiB");
                    out.write(buffer,0,n);
                }
            }
            progress.check();
            if(kind==Kind.MODPACK) {
                ModrinthPack.install(app,stage.toFile(),home,new CatalogTransfer((label,done,total)->{
                    progress.update(label,0,0,done,total);
                },progress::check));
            } else {
                validate(stage.toFile(),kind);
                Path dir=directory(home,kind);
                if (Files.exists(dir.resolve(name),LinkOption.NOFOLLOW_LINKS)
                        || Files.exists(dir.resolve(name+".disabled"),LinkOption.NOFOLLOW_LINKS))
                    throw new IOException("This pack already exists");
                progress.check();
                Files.move(stage,dir.resolve(name),StandardCopyOption.ATOMIC_MOVE);
            }
        } finally { Files.deleteIfExists(stage); }
    }
}
