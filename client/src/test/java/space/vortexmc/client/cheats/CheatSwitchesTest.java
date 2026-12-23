package space.vortexmc.client.cheats;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.List;
import java.util.concurrent.atomic.AtomicBoolean;
import org.junit.jupiter.api.Test;

class CheatSwitchesTest {
    private final AtomicBoolean allowed = new AtomicBoolean(true);
    private final CheatSwitches switches = new CheatSwitches(allowed::get);

    @Test
    void refusesToSwitchOnWhenNotAllowed() {
        allowed.set(false);
        assertFalse(switches.set(Cheat.FLY, true));
        allowed.set(true);
        assertFalse(switches.isOn(Cheat.FLY));
    }

    @Test
    void switchesOnAndOffWhenAllowed() {
        assertTrue(switches.set(Cheat.FLY, true));
        assertTrue(switches.isOn(Cheat.FLY));
        assertFalse(switches.set(Cheat.FLY, true), "setting the same value again changes nothing");
        assertTrue(switches.set(Cheat.FLY, false));
        assertFalse(switches.isOn(Cheat.FLY));
    }

    @Test
    void liveGateHidesCheatsWhileNotAllowedAndShowsThemAgain() {
        switches.set(Cheat.GOD, true);
        allowed.set(false);
        assertFalse(switches.isOn(Cheat.GOD));
        assertEquals(List.of(), switches.active());
        allowed.set(true);
        assertTrue(switches.isOn(Cheat.GOD));
    }

    @Test
    void doesNotComeBackAfterBeingDisallowedAndCleared() {
        switches.set(Cheat.XRAY, true);
        allowed.set(false);
        assertTrue(switches.clear());
        allowed.set(true);
        assertFalse(switches.isOn(Cheat.XRAY));
        assertEquals(List.of(), switches.active());
    }

    @Test
    void clearReportsWhetherAnythingWasOn() {
        assertFalse(switches.clear());
        switches.set(Cheat.STEP, true);
        assertTrue(switches.clear());
        assertFalse(switches.clear());
    }

    @Test
    void activeListsInEnumOrderAndIsEmptyWhenNotAllowed() {
        switches.set(Cheat.MOB_FINDER, true);
        switches.set(Cheat.FLY, true);
        switches.set(Cheat.REACH, true);
        assertEquals(List.of(Cheat.FLY, Cheat.REACH, Cheat.MOB_FINDER), switches.active());
        allowed.set(false);
        assertEquals(List.of(), switches.active());
    }

    @Test
    void speedLevelDefaultsToTwoAndIsClamped() {
        assertEquals(2, switches.speedLevel());
        switches.setSpeedLevel(1);
        assertEquals(2, switches.speedLevel());
        switches.setSpeedLevel(42);
        assertEquals(10, switches.speedLevel());
        switches.setSpeedLevel(5);
        assertEquals(5, switches.speedLevel());
        switches.setSpeedLevel(-3);
        assertEquals(2, switches.speedLevel());
    }

    @Test
    void speedLevelIsNotChangedByClear() {
        switches.setSpeedLevel(6);
        switches.set(Cheat.SPEED, true);
        switches.clear();
        assertEquals(6, switches.speedLevel());
    }

    @Test
    void everyCheatHasAnIdWithoutUpperCase() {
        for (Cheat cheat : Cheat.values()) {
            assertEquals(cheat.id(), cheat.id().toLowerCase(java.util.Locale.ROOT));
            assertFalse(cheat.id().contains(" "));
        }
        assertEquals("high_jump", Cheat.HIGH_JUMP.id());
    }
}
