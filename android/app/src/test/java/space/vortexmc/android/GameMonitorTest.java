package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import android.os.PowerManager;
import org.junit.Test;

public class GameMonitorTest {
    @Test public void userLimitYieldsToAndroidThermalStatus() {
        assertEquals(30, GameMonitor.target(0, PowerManager.THERMAL_STATUS_NONE));
        assertEquals(45, GameMonitor.target(1, PowerManager.THERMAL_STATUS_LIGHT));
        assertEquals(60, GameMonitor.target(2, PowerManager.THERMAL_STATUS_LIGHT));
        assertEquals(30, GameMonitor.target(2, PowerManager.THERMAL_STATUS_MODERATE));
        assertEquals(24, GameMonitor.target(2, PowerManager.THERMAL_STATUS_SEVERE));
        assertEquals(15, GameMonitor.target(2, PowerManager.THERMAL_STATUS_CRITICAL));
        assertEquals(15, GameMonitor.target(2, PowerManager.THERMAL_STATUS_EMERGENCY));
    }
}
