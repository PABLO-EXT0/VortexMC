package space.vortexmc.android;

import static org.junit.Assert.*;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import org.json.*;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;

@RunWith(RobolectricTestRunner.class)
@Config(sdk=35,manifest=Config.NONE)
public class PlayerContentTest {
    @Test public void onlyUniquePinnedHostTextureIdsAreUsed() throws Exception {
        JSONObject good=new JSONObject().put("image_hash","ABCD0123456789AB").put("tags","forest").put("slim",true);
        JSONArray rows=new JSONArray().put(good).put(good).put(new JSONObject().put("image_hash","../foreign.png"));
        java.util.List<PlayerContent.Entry> list=PlayerContent.catalog(new JSONObject().put("results",rows));
        assertEquals(1,list.size());
        assertEquals("abcd0123456789ab",list.get(0).id);
        assertEquals("forest · Slim",list.get(0).label);
        assertThrows(IOException.class,()->PlayerContent.preview(null,"https://invalid.invalid"));
    }
    @Test public void capeChoicesAreBoundToOwnerAndActiveCape() throws Exception {
        String owner="123456781234123412341234567890ab";
        JSONObject cape=new JSONObject().put("id","00000000-1111-2222-3333-444444444444")
                .put("alias","Test").put("state","ACTIVE");
        JSONObject profile=new JSONObject().put("id",owner).put("capes",new JSONArray().put(cape));
        assertThrows(IOException.class,()->PlayerContent.capes(profile,"different"));
        assertEquals("",PlayerContent.capes(profile,owner).get(1).id);
        cape.put("state","INACTIVE");
        assertEquals(1,PlayerContent.capes(profile,owner).size());
        assertThrows(IOException.class,()->PlayerContent.owned(null));
    }
    @Test public void uploadSeparatesBinaryAndVariant() throws Exception {
        byte[] image={0,1,-1,10};
        String payload=new String(PlayerContent.multipart(image,"slim","boundary"),StandardCharsets.ISO_8859_1);
        assertTrue(payload.contains("slim"));
        assertTrue(payload.contains(new String(image,StandardCharsets.ISO_8859_1)));
        assertTrue(payload.endsWith("--boundary--\r\n"));
        assertThrows(IOException.class,()->PlayerContent.multipart(image,"other","boundary"));
    }
}
