package space.vortexmc.android;

import static org.junit.Assert.assertEquals;
import android.os.PowerManager;
import org.junit.Test;

public class GameMonitorTest {
    @Test public void userLimitYieldsToAndroidThermalStatus() {
        assertEquals(30, GameMonitor.target(0, PowerManager.THERMAL_STATUS_NONE));
        assertEquals(60, GameMonitor.target(1, PowerManager.THERMAL_STATUS_LIGHT));
        assertEquals(90, GameMonitor.target(2, PowerManager.THERMAL_STATUS_LIGHT));
        assertEquals(120, GameMonitor.target(3, PowerManager.THERMAL_STATUS_MODERATE));
        assertEquals(0, GameMonitor.target(4, PowerManager.THERMAL_STATUS_MODERATE));
        assertEquals(30, GameMonitor.target(3, PowerManager.THERMAL_STATUS_SEVERE));
        assertEquals(20, GameMonitor.target(3, PowerManager.THERMAL_STATUS_CRITICAL));
        assertEquals(20, GameMonitor.target(3, PowerManager.THERMAL_STATUS_EMERGENCY));
    }
}
