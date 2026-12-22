package space.vortexmc.client;

import static org.junit.jupiter.api.Assertions.assertEquals;

import org.junit.jupiter.api.Test;

class VortexInfoTest {
    @Test
    void modIdIsStable() {
        assertEquals("vortexclient", VortexInfo.MOD_ID);
    }
}
