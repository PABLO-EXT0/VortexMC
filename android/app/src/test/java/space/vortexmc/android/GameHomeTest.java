package space.vortexmc.android;

import static org.junit.Assert.*;

import android.content.Context;
import android.net.Uri;
import android.provider.DocumentsContract;
import org.json.JSONObject;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RuntimeEnvironment;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.shadows.ShadowContentResolver;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.file.Files;
import java.util.UUID;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=35,manifest=Config.NONE)
public final class GameHomeTest {
    private static final String AUTH="space.vortexmc.android.gamehome.documents";
    private Context context; private File backing; private Uri tree;
    @Before public void setUp() throws Exception {
        context=RuntimeEnvironment.getApplication(); backing=new File(context.getCacheDir(),"gamehome-"+UUID.randomUUID()); assertTrue(backing.mkdirs());
        SafInstanceLibraryTest.TestDocumentsProvider provider=new SafInstanceLibraryTest.TestDocumentsProvider(); provider.setRoot(backing);
        android.content.pm.ProviderInfo info=new android.content.pm.ProviderInfo(); info.authority=AUTH; info.grantUriPermissions=true; info.exported=true;
        info.readPermission="android.permission.MANAGE_DOCUMENTS";info.writePermission="android.permission.MANAGE_DOCUMENTS";
        provider.attachInfo(context,info); ShadowContentResolver.registerProviderInternal(AUTH,provider);
        tree=DocumentsContract.buildTreeDocumentUri(AUTH,SafInstanceLibraryTest.TestDocumentsProvider.ROOT_ID);
    }
    @Test public void importsCheckpointWithoutOverwritingWorld() throws Exception {
        String id = create("Restore");
        File home = GameHome.stage(context, tree, id);
        File level = fixture(id, "minecraft/vortex-checkpoints/c1/saves/Valley/level.dat", new byte[]{1,2});
        Uri selected = DocumentsContract.buildTreeDocumentUri(AUTH,
                SafInstanceLibraryTest.TestDocumentsProvider.idFor(level.getParentFile()));
        File restored = GameHome.importWorld(context, selected, home);
        assertEquals(new File(home, "saves/Valley"), restored);
        Files.write(level.toPath(), new byte[]{9});
        assertThrows(java.io.IOException.class, () -> GameHome.importWorld(context, selected, home));
        assertArrayEquals(new byte[]{1,2}, Files.readAllBytes(new File(restored, "level.dat").toPath()));
        Files.write(level.toPath(), new byte[0]);
        assertThrows(java.io.IOException.class, () -> GameHome.importWorld(context, selected, home));
        assertTrue(level.exists());
    }
    @After public void tearDown(){remove(backing);}
    @Test public void stageCopiesMinecraftDataIntoPrivateIsolatedHome() throws Exception {
        String id=create("Stage"); File region=fixture(id,"minecraft/saves/world/region.bin",new byte[]{3,4,5});
        File home=GameHome.stage(context,tree,id);
        assertTrue(home.getCanonicalPath().startsWith(new File(context.getFilesDir(),"game-homes").getCanonicalPath()+File.separator));
        assertArrayEquals(new byte[]{3,4,5},Files.readAllBytes(new File(home,"saves/world/region.bin").toPath()));
        Files.write(new File(home,"saves/world/region.bin").toPath(),new byte[]{8}); assertArrayEquals(new byte[]{3,4,5},Files.readAllBytes(region.toPath()));
    }
    @Test public void reopeningKeepsLatestNativeSavesAndDoesNotStageCheckpoints() throws Exception {
        String id=create("Reopen"); fixture(id,"minecraft/saves/world/level.dat",new byte[]{1});
        File home=GameHome.stage(context,tree,id);
        Files.write(new File(home,"saves/world/level.dat").toPath(),new byte[]{7,6});
        File checkpoint=fixture(id,"minecraft/vortex-checkpoints/checkpoint-old/saves/old.dat",new byte[]{4});
        File reopened=GameHome.stage(context,tree,id);
        assertEquals(home.getCanonicalFile(),reopened.getCanonicalFile());
        assertArrayEquals(new byte[]{7,6},Files.readAllBytes(new File(reopened,"saves/world/level.dat").toPath()));
        assertFalse(new File(reopened,"vortex-checkpoints").exists());
        assertTrue(checkpoint.isFile());
        Files.write(new File(backing,"instances/"+id+"/instance.json").toPath(),"{broken".getBytes("UTF-8"));
        try { GameHome.stage(context,tree,id); fail("broken metadata should fail staging validation"); } catch (Exception expected) {}
        assertArrayEquals(new byte[]{7,6},Files.readAllBytes(new File(home,"saves/world/level.dat").toPath()));
    }
    @Test public void stagingIsScopedByTreeEvenForSameInstanceId() throws Exception {
        String id="shared-id"; File first=new File(backing,"instances/"+id); assertTrue(new File(first,"minecraft").mkdirs());
        Files.write(new File(first,"instance.json").toPath(),new JSONObject().put("id",id).put("name","one").put("mc_version","1.21.1").toString().getBytes("UTF-8"));
        fixture(id,"minecraft/saves/world/a",new byte[]{1});
        File secondRoot=new File(backing,"other-root"); assertTrue(secondRoot.mkdirs());
        SafInstanceLibraryTest.TestDocumentsProvider provider=new SafInstanceLibraryTest.TestDocumentsProvider(); provider.setRoot(secondRoot);
        android.content.pm.ProviderInfo info=new android.content.pm.ProviderInfo(); info.authority=AUTH+".other";info.grantUriPermissions=true;info.exported=true;
        info.readPermission="android.permission.MANAGE_DOCUMENTS";info.writePermission="android.permission.MANAGE_DOCUMENTS";provider.attachInfo(context,info);
        ShadowContentResolver.registerProviderInternal(info.authority,provider);
        File second=new File(secondRoot,"instances/"+id); assertTrue(new File(second,"minecraft").mkdirs());
        Files.write(new File(second,"instance.json").toPath(),new JSONObject().put("id",id).put("name","two").put("mc_version","1.21.1").toString().getBytes("UTF-8"));
        File secondSave=new File(second,"minecraft/saves/world/a");assertTrue(secondSave.getParentFile().mkdirs());Files.write(secondSave.toPath(),new byte[]{2});
        Uri otherTree=DocumentsContract.buildTreeDocumentUri(info.authority,SafInstanceLibraryTest.TestDocumentsProvider.ROOT_ID);
        File homeOne=GameHome.stage(context,tree,id),homeTwo=GameHome.stage(context,otherTree,id);
        assertFalse(homeOne.getCanonicalFile().equals(homeTwo.getCanonicalFile()));
        assertArrayEquals(new byte[]{1},Files.readAllBytes(new File(homeOne,"saves/world/a").toPath()));
        assertArrayEquals(new byte[]{2},Files.readAllBytes(new File(homeTwo,"saves/world/a").toPath()));
    }
    @Test public void archiveCreatesIndependentCheckpointWithoutChangingOriginal() throws Exception {
        String id=create("Archive"); File original=fixture(id,"minecraft/saves/world/level.dat",new byte[]{1,2,3});
        File home=GameHome.stage(context,tree,id); Files.write(new File(home,"saves/world/level.dat").toPath(),new byte[]{9,8});
        GameHome.archive(context,tree,id,home);
        File checkpoints=new File(backing,"instances/"+id+"/minecraft/vortex-checkpoints"); File[] runs=checkpoints.listFiles();
        assertNotNull(runs); assertEquals(1,runs.length);
        File saved=new File(runs[0],"saves/world/level.dat"); assertArrayEquals(new byte[]{9,8},Files.readAllBytes(saved.toPath()));
        assertArrayEquals(new byte[]{1,2,3},Files.readAllBytes(original.toPath()));
        Files.write(saved.toPath(),new byte[]{0}); assertArrayEquals(new byte[]{9,8},Files.readAllBytes(new File(home,"saves/world/level.dat").toPath()));
    }
    @Test public void stageRejectsMalformedOrMismatchedSelection() throws Exception {
        create("Mismatch");
        try { GameHome.stage(context,tree,"../outside"); fail("path id should be rejected"); } catch(IllegalArgumentException expected) {}
        File bad=new File(backing,"instances/wrong-id"); assertTrue(new File(bad,"minecraft").mkdirs());
        Files.write(new File(bad,"instance.json").toPath(),new JSONObject().put("id","some-other-id").toString().getBytes("UTF-8"));
        try { GameHome.stage(context,tree,"wrong-id"); fail("metadata mismatch should be rejected"); } catch(IllegalArgumentException expected) {}
    }
    private String create(String name) throws Exception { JSONObject r=SafInstanceLibrary.create(context,tree,new JSONObject().put("name",name).put("loader","vanilla").put("version","1.21.1"));return r.getString("selected"); }
    private File fixture(String id,String relative,byte[] bytes) throws Exception { File f=new File(new File(backing,"instances/"+id),relative); assertTrue(f.getParentFile().mkdirs()||f.getParentFile().isDirectory()); try(FileOutputStream out=new FileOutputStream(f)){out.write(bytes);}return f; }
    private static void remove(File f){if(f==null||!f.exists())return;File[] a=f.listFiles();if(a!=null)for(File x:a)remove(x);f.delete();}
}
