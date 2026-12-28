package space.vortexmc.android;

import org.junit.Test;
import static org.junit.Assert.*;
import java.util.ArrayList;

public class CatalogTransferTest {
    @Test public void finalByteCountAndStopSurviveThrottling() throws Exception {
        ArrayList<Long> samples = new ArrayList<>();
        CatalogTransfer task = new CatalogTransfer((name, done, total) -> samples.add(done));
        task.progress("pack",0,17);
        task.progress("pack",17,17);
        assertEquals(java.util.Arrays.asList(0L,17L),samples);
        task.pause();
        assertThrows(CatalogTransfer.Paused.class, () -> task.progress("mod",1,2));
        assertThrows(CatalogTransfer.Paused.class, task::check);
        assertEquals(2,samples.size());
    }
}
