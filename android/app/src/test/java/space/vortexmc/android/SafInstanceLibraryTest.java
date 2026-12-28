package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertNotNull;
import static org.junit.Assert.assertTrue;

import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.provider.DocumentsContract;
import android.provider.DocumentsProvider;
import android.webkit.MimeTypeMap;

import org.robolectric.RuntimeEnvironment;

import org.json.JSONArray;
import org.json.JSONObject;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowContentResolver;

import java.io.File;
import java.io.FileOutputStream;
import java.io.FileNotFoundException;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.UUID;

/** Exercises SAF library operations against a DocumentsProvider backed by real temporary files. */
@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, manifest = Config.NONE)
public final class SafInstanceLibraryTest {
    private static final String AUTHORITY = "space.vortexmc.android.test.documents";
    private Context context;
    private File backingRoot;
    private Uri tree;

    @Before
    public void setUp() throws Exception {
        context = RuntimeEnvironment.getApplication();
        backingRoot = new File(context.getCacheDir(), "saf-library-test-" + UUID.randomUUID());
        assertTrue(backingRoot.mkdirs());
        TestDocumentsProvider provider = new TestDocumentsProvider();
        provider.setRoot(backingRoot);
        android.content.pm.ProviderInfo providerInfo = new android.content.pm.ProviderInfo();
        providerInfo.authority = AUTHORITY;
        providerInfo.grantUriPermissions = true;
        providerInfo.exported = true;
        providerInfo.readPermission = "android.permission.MANAGE_DOCUMENTS";
        providerInfo.writePermission = "android.permission.MANAGE_DOCUMENTS";
        provider.attachInfo(context, providerInfo);
        ShadowContentResolver.registerProviderInternal(AUTHORITY, provider);
        tree = DocumentsContract.buildTreeDocumentUri(AUTHORITY, TestDocumentsProvider.ROOT_ID);
    }

    @After
    public void tearDown() {
        deleteRecursively(backingRoot);
    }

    @Test
    public void listAndReopenTreeUriPreservesCreatedInstance() throws Exception {
        JSONObject created = SafInstanceLibrary.create(context, tree,
                new JSONObject().put("name", "Survival").put("loader", "fabric").put("version", "1.21.1"));
        String id = firstItem(created).getString("id");

        // Rebuild the tree URI as a fresh caller would after process restart.
        Uri reopenedTree = DocumentsContract.buildTreeDocumentUri(AUTHORITY, TestDocumentsProvider.ROOT_ID);
        JSONObject reopened = SafInstanceLibrary.list(context, reopenedTree, id);
        JSONObject item = firstItem(reopened);
        assertEquals(id, item.getString("id"));
        assertEquals("Survival", item.getString("name"));
        assertEquals("fabric", item.getString("loader"));
        assertEquals("1.21.1", item.getString("version"));
        assertTrue(new File(new File(new File(backingRoot, "instances"), id), "minecraft").isDirectory());
        assertTrue(new File(new File(new File(backingRoot, "instances"), id), "instance.json").isFile());
    }

    @Test public void deletingConfirmedCopyPreservesOriginal() throws Exception {
        String id=SafInstanceLibrary.create(context,tree,new JSONObject().put("name","Original")
                .put("loader","fabric").put("version","1.21.4")).getString("selected");
        String copy=SafInstanceLibrary.duplicate(context,tree,new JSONObject().put("id",id)).getString("selected");
        File home=GameHome.stage(context,tree,copy);
        org.junit.Assert.assertThrows(IllegalArgumentException.class,
                ()->SafInstanceLibrary.deleteInstance(context,tree,copy,"Original"));
        assertTrue(home.isDirectory());
        JSONObject after=SafInstanceLibrary.deleteInstance(context,tree,copy,"Original copy");
        assertFalse(home.exists());
        assertEquals(1,after.getJSONArray("items").length());
        assertEquals(id,firstItem(after).getString("id"));
        assertTrue(GameHome.existing(context,tree,id).isDirectory());
    }

    @Test public void listsOnlyLocalWorldsAndScreenshotsForThisProfile() throws Exception {
        JSONObject created=SafInstanceLibrary.create(context,tree,
                new JSONObject().put("name","Library").put("loader","fabric").put("version","1.21.4"));
        String id=firstItem(created).getString("id");
        File home=GameHome.stage(context,tree,id);
        assertTrue(new File(home,"saves/Survival").mkdirs());
        assertTrue(new File(home,"saves/Empty").mkdirs());
        assertTrue(new File(home,"screenshots").mkdir());
        java.nio.file.Files.write(new File(home,"saves/Survival/level.dat").toPath(),new byte[]{42});
        assertTrue(new File(home,"screenshots/test.png").createNewFile());
        assertTrue(new File(home,"screenshots/notes.txt").createNewFile());
        JSONObject item=firstItem(SafInstanceLibrary.list(context,tree,id));
        assertEquals(1,item.getInt("worlds"));
        assertEquals(1,item.getInt("screenshots"));
    }

    @Test
    public void duplicateCopiesNestedSavesAndCreatesIndependentInstance() throws Exception {
        JSONObject source = SafInstanceLibrary.create(context, tree,
                new JSONObject().put("name", "Source").put("loader", "fabric").put("version", "1.21.1"));
        String sourceId = firstItem(source).getString("id");
        File saves = new File(new File(new File(backingRoot, "instances"), sourceId), "minecraft/saves/World/region");
        assertTrue(saves.mkdirs());
        File region = new File(saves, "r.0.0.mca");
        try (FileOutputStream out = new FileOutputStream(region)) { out.write(new byte[] {1, 3, 5, 7}); }

        File latest = new File(GameHome.stage(context, tree, sourceId), "mods/local.jar");
        assertTrue(latest.getParentFile().mkdirs());
        java.nio.file.Files.write(latest.toPath(), new byte[]{5});
        JSONObject duplicate = SafInstanceLibrary.duplicate(context, tree,
                new JSONObject().put("id", sourceId));
        JSONArray items = duplicate.getJSONArray("items");
        assertEquals(2, items.length());
        JSONObject copy = findByName(items, "Source copy");
        String copyId = copy.getString("id");
        assertFalse(sourceId.equals(copyId));
        File copiedRegion = new File(new File(new File(backingRoot, "instances"), copyId), "minecraft/saves/World/region/r.0.0.mca");
        assertTrue(copiedRegion.isFile());
        assertTrue(new File(backingRoot, "instances/" + copyId + "/minecraft/mods/local.jar").isFile());
        assertEquals(4, copiedRegion.length());
        java.nio.file.Files.write(copiedRegion.toPath(), new byte[] {2});
        assertEquals(4, region.length());
    }

    @Test
    public void importPrismInstanceCopiesItsMinecraftDirectory() throws Exception {
        File prismRoot = new File(backingRoot, "prism");
        File prismInstance = new File(prismRoot, "instances/PrismProfile");
        File cfg = new File(prismInstance, "instance.cfg");
        assertTrue(cfg.getParentFile().mkdirs());
        try (FileOutputStream out = new FileOutputStream(cfg)) {
            out.write("name=PrismProfile\nIntendedVersion=1.21.1\n".getBytes("UTF-8"));
        }
        File pack = new File(prismInstance, "mmc-pack.json");
        try (FileOutputStream out = new FileOutputStream(pack)) {
            out.write("{\"components\":[{\"uid\":\"net.minecraft\",\"version\":\"1.21.1\"}]}".getBytes("UTF-8"));
        }
        File options = new File(prismInstance, ".minecraft/options.txt");
        assertTrue(options.getParentFile().mkdirs());
        try (FileOutputStream out = new FileOutputStream(options)) { out.write("renderDistance:12\n".getBytes("UTF-8")); }
        File saves = new File(prismInstance, ".minecraft/saves/ImportedWorld/level.dat");
        assertTrue(saves.getParentFile().mkdirs());
        try (FileOutputStream out = new FileOutputStream(saves)) { out.write(new byte[] {9, 8, 7}); }
        Uri prismTree = DocumentsContract.buildTreeDocumentUri(AUTHORITY, TestDocumentsProvider.idFor(prismInstance));

        JSONObject imported = SafInstanceLibrary.importFrom(context, tree, prismTree,
                new JSONObject());
        JSONObject item = firstItem(imported);
        File instance = new File(new File(backingRoot, "instances"), item.getString("id"));
        assertTrue(new File(instance, "minecraft/options.txt").isFile());
        assertTrue(new File(instance, "minecraft/saves/ImportedWorld/level.dat").isFile());
        assertEquals(3, new File(instance, "minecraft/saves/ImportedWorld/level.dat").length());
    }

    @Test
    public void duplicateRejectsInvalidInstanceIdentifier() throws Exception {
        boolean rejected = false;
        try {
            SafInstanceLibrary.duplicate(context, tree,
                    new JSONObject().put("id", "../outside"));
        } catch (Exception expected) {
            rejected = true;
        }
        assertTrue("invalid path-like instance identifier must be rejected", rejected);
        assertTrue(SafInstanceLibrary.list(context, tree, "").getJSONArray("items").length() == 0);
    }

    private static JSONObject firstItem(JSONObject result) throws Exception {
        assertNotNull(result);
        JSONArray items = result.getJSONArray("items");
        assertTrue("expected at least one instance", items.length() > 0);
        return items.getJSONObject(0);
    }

    private static JSONObject findByName(JSONArray items, String name) throws Exception {
        for (int i = 0; i < items.length(); i++) {
            JSONObject item = items.getJSONObject(i);
            if (name.equals(item.optString("name"))) return item;
        }
        throw new AssertionError("instance not found: " + name);
    }

    @Test public void desktopFabricAndHorizonMetadataRoundTrip() throws Exception {
        for (String kind : new String[]{"fabric", "horizon", "vanilla"}) {
            JSONObject result = SafInstanceLibrary.create(context, tree,
                    new JSONObject().put("name", kind).put("loader",kind).put("version","1.21.1"));
            String id = result.getString("selected");
            JSONObject json = new JSONObject(new String(java.nio.file.Files.readAllBytes(
                    new File(backingRoot, "instances/" + id + "/instance.json").toPath()), "UTF-8"));
            assertEquals(kind.equals("horizon") ? "horizon" : "vanilla", json.getString("type"));
            assertEquals(kind.equals("fabric") ? "fabric" : "",json.getString("loader"));
            assertEquals(kind,findByName(result.getJSONArray("items"),kind).getString("loader"));
            if (kind.equals("horizon")) assertEquals("native",json.getString("horizon_channel"));
        }
    }

    @Test public void importsDesktopFabricByLoaderAndPreservesSource() throws Exception {
        File source = new File(backingRoot,"desktop");
        assertTrue(new File(source,"minecraft/mods").mkdirs());
        File metadata = new File(source, "instance.json");
        JSONObject desktop = new JSONObject().put("id","desktop").put("name","Desktop Fabric")
                .put("type","vanilla").put("loader","fabric").put("loader_version","0.16.14")
                .put("mc_version","1.21.1").put("java_path","/desktop/java");
        java.nio.file.Files.write(metadata.toPath(),desktop.toString().getBytes("UTF-8"));
        Uri src = DocumentsContract.buildTreeDocumentUri(AUTHORITY, TestDocumentsProvider.idFor(source));
        JSONObject response = SafInstanceLibrary.importFrom(context,tree,src,new JSONObject());
        assertEquals("fabric",firstItem(response).getString("loader"));
        String id=response.getString("selected");
        assertFalse("desktop".equals(id));
        JSONObject saved = new JSONObject(new String(java.nio.file.Files.readAllBytes(
                new File(backingRoot,"instances/" + id + "/instance.json").toPath()),"UTF-8"));
        assertEquals("0.16.14",saved.getString("loader_version"));
        assertEquals("",saved.getString("java_path"));
        assertEquals(desktop.toString(),new String(java.nio.file.Files.readAllBytes(metadata.toPath()),"UTF-8"));
    }

    @Test public void rejectsUnrelatedImportWithoutCreatingInstance() throws Exception {
        File source = new File(backingRoot,"unrelated");
        assertTrue(source.mkdirs());
        Uri src = DocumentsContract.buildTreeDocumentUri(AUTHORITY, TestDocumentsProvider.idFor(source));
        try {
            SafInstanceLibrary.importFrom(context,tree,src,new JSONObject());
            throw new AssertionError("Unrelated folder was imported");
        } catch (IllegalArgumentException expected) {
            assertEquals(0,SafInstanceLibrary.list(context,tree,"").getJSONArray("items").length());
        }
    }

    private static void deleteRecursively(File file) {
        if (file == null || !file.exists()) return;
        File[] children = file.listFiles();
        if (children != null) for (File child : children) deleteRecursively(child);
        file.delete();
    }

    /** Minimal SAF provider whose document ids map only to descendants of a temporary root. */
    public static final class TestDocumentsProvider extends DocumentsProvider {
        static final String ROOT_ID = "root";
        private File root;
        void setRoot(File root) { this.root = root; }
        @Override public boolean onCreate() { return true; }

        static String idFor(File file) {
            // A test provider URI can name any temporary fixture by its canonical path.
            return "external:" + file.getAbsolutePath();
        }

        private File fileFor(String id) throws FileNotFoundException {
            if (ROOT_ID.equals(id)) return root;
            if (id.startsWith("external:")) return new File(id.substring("external:".length()));
            if (!id.startsWith("root/")) throw new FileNotFoundException("Unknown document");
            File file = new File(root, id.substring("root/".length()));
            try {
            String canonicalRoot = root.getCanonicalPath() + File.separator;
            if (!file.getCanonicalPath().startsWith(canonicalRoot)) throw new FileNotFoundException("Outside test root");
            return file;
            } catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
        }

        private String idForRootChild(File file) throws IOException {
            return ROOT_ID + "/" + root.toPath().relativize(file.toPath()).toString().replace(File.separatorChar, '/');
        }

        private String[] documentColumns() {
            return new String[] {DocumentsContract.Document.COLUMN_DOCUMENT_ID, DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                    DocumentsContract.Document.COLUMN_MIME_TYPE, DocumentsContract.Document.COLUMN_FLAGS,
                    DocumentsContract.Document.COLUMN_SIZE, DocumentsContract.Document.COLUMN_LAST_MODIFIED};
        }

        private Cursor documentCursor(File file, String id, String[] projection) throws IOException {
            String[] columns = projection == null ? documentColumns() : projection;
            MatrixCursor cursor = new MatrixCursor(columns);
            MatrixCursor.RowBuilder row = cursor.newRow();
            for (String column : columns) {
                if (DocumentsContract.Document.COLUMN_DOCUMENT_ID.equals(column)) row.add(id);
                else if (DocumentsContract.Document.COLUMN_DISPLAY_NAME.equals(column)) row.add(file.getName());
                else if (DocumentsContract.Document.COLUMN_MIME_TYPE.equals(column)) row.add(file.isDirectory()
                        ? DocumentsContract.Document.MIME_TYPE_DIR : mimeFor(file));
                else if (DocumentsContract.Document.COLUMN_FLAGS.equals(column)) row.add(file.isDirectory()
                        ? DocumentsContract.Document.FLAG_DIR_SUPPORTS_CREATE : 0);
                else if (DocumentsContract.Document.COLUMN_SIZE.equals(column)) row.add(file.isFile() ? file.length() : 0);
                else if (DocumentsContract.Document.COLUMN_LAST_MODIFIED.equals(column)) row.add(file.lastModified());
                else row.add(null);
            }
            return cursor;
        }

        private static String mimeFor(File file) {
            String extension = MimeTypeMap.getFileExtensionFromUrl(file.getName());
            String mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(extension);
            return mime == null ? "application/octet-stream" : mime;
        }

        @Override public Cursor queryRoots(String[] projection) {
            String[] columns = projection == null ? new String[] {DocumentsContract.Root.COLUMN_ROOT_ID,
                    DocumentsContract.Root.COLUMN_DOCUMENT_ID, DocumentsContract.Root.COLUMN_TITLE,
                    DocumentsContract.Root.COLUMN_FLAGS, DocumentsContract.Root.COLUMN_MIME_TYPES} : projection;
            MatrixCursor cursor = new MatrixCursor(columns);
            MatrixCursor.RowBuilder row = cursor.newRow();
            for (String column : columns) {
                if (DocumentsContract.Root.COLUMN_ROOT_ID.equals(column)) row.add(ROOT_ID);
                else if (DocumentsContract.Root.COLUMN_DOCUMENT_ID.equals(column)) row.add(ROOT_ID);
                else if (DocumentsContract.Root.COLUMN_TITLE.equals(column)) row.add("Test storage");
                else if (DocumentsContract.Root.COLUMN_FLAGS.equals(column)) row.add(DocumentsContract.Root.FLAG_LOCAL_ONLY);
                else if (DocumentsContract.Root.COLUMN_MIME_TYPES.equals(column)) row.add("*/*");
                else row.add(null);
            }
            return cursor;
        }

        @Override public Cursor queryDocument(String documentId, String[] projection) throws FileNotFoundException {
            File file = fileFor(documentId);
            if (!file.exists()) throw new FileNotFoundException(documentId);
            try { return documentCursor(file, documentId, projection); }
            catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
        }

        @Override public Cursor queryChildDocuments(String parentDocumentId, String[] projection, String sortOrder) throws FileNotFoundException {
            File parent = fileFor(parentDocumentId);
            File[] files = parent.listFiles();
            if (files == null) throw new FileNotFoundException(parentDocumentId);
            List<File> ordered = new ArrayList<>();
            for (File file : files) ordered.add(file);
            ordered.sort(Comparator.comparing(File::getName));
            String[] columns = projection == null ? documentColumns() : projection;
            MatrixCursor cursor = new MatrixCursor(columns);
            for (File file : ordered) {
                try {
                    MatrixCursor.RowBuilder row = cursor.newRow();
                    String id = ROOT_ID.equals(parentDocumentId) || parentDocumentId.startsWith("root/")
                            ? idForRootChild(file) : idFor(file);
                    Cursor one = documentCursor(file, id, columns);
                    try { one.moveToFirst(); for (int i = 0; i < columns.length; i++) row.add(one.getString(i)); }
                    finally { one.close(); }
                } catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
            }
            return cursor;
        }

        @Override public String createDocument(String parentDocumentId, String mimeType, String displayName) throws FileNotFoundException {
            File parent = fileFor(parentDocumentId);
            File child = new File(parent, displayName);
            if (DocumentsContract.Document.MIME_TYPE_DIR.equals(mimeType)) {
                if (!child.mkdir() && !child.isDirectory()) throw new FileNotFoundException("Cannot create directory");
            } else {
                try { if (!child.createNewFile() && !child.isFile()) throw new FileNotFoundException("Cannot create file"); }
                catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
            }
            try { return parent == root || parent.getCanonicalPath().startsWith(root.getCanonicalPath() + File.separator)
                    ? idForRootChild(child) : idFor(child); }
            catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
        }

        @Override public ParcelFileDescriptor openDocument(String documentId, String mode, CancellationSignal signal) throws FileNotFoundException {
            File file = fileFor(documentId);
            int flags = ParcelFileDescriptor.MODE_READ_ONLY;
            if (mode.contains("w")) flags = ParcelFileDescriptor.MODE_WRITE_ONLY | ParcelFileDescriptor.MODE_CREATE
                    | (mode.contains("t") ? ParcelFileDescriptor.MODE_TRUNCATE : 0);
            try { return ParcelFileDescriptor.open(file, flags); }
            catch (IOException e) { throw new FileNotFoundException(e.getMessage()); }
        }

        @Override public void deleteDocument(String documentId) throws FileNotFoundException {
            File file = fileFor(documentId);
            if (!file.exists()) throw new FileNotFoundException(documentId);
            deleteRecursively(file);
        }

        @Override public boolean isChildDocument(String parentDocumentId, String documentId) {
            try {
                File parent = fileFor(parentDocumentId).getCanonicalFile();
                File child = fileFor(documentId).getCanonicalFile();
                return child.toPath().startsWith(parent.toPath());
            } catch (IOException e) {
                return false;
            }
        }
    }
}
