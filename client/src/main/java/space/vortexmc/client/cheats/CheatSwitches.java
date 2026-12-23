package space.vortexmc.client.cheats;

import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.function.BooleanSupplier;

/**
 * The on/off state of every cheat, kept in memory only. Pure logic with no game classes, so it can be tested alone.
 *
 * <p>A cheat is only ever reported on while {@code allowed} is true, and that is checked live on every call. Turning
 * cheats off is what {@link #clear()} does; once cleared, a cheat does not come back when the game is allowed again.
 */
public final class CheatSwitches {
    public static final int MIN_SPEED_LEVEL = 2;
    public static final int MAX_SPEED_LEVEL = 10;
    public static final int DEFAULT_SPEED_LEVEL = 2;

    private final BooleanSupplier allowed;
    private final Object lock = new Object();
    private final EnumSet<Cheat> on = EnumSet.noneOf(Cheat.class);
    private int speedLevel = DEFAULT_SPEED_LEVEL;

    /** @param allowed whether cheats may run right now; evaluated on every query */
    public CheatSwitches(BooleanSupplier allowed) {
        this.allowed = allowed;
    }

    /** True when the cheat is switched on and cheats are allowed right now. */
    public boolean isOn(Cheat cheat) {
        boolean switchedOn;
        synchronized (lock) {
            switchedOn = on.contains(cheat);
        }
        return switchedOn && allowed.getAsBoolean();
    }

    /**
     * Switches a cheat on or off. Refuses to switch a cheat on while cheats are not allowed.
     *
     * @return whether the stored state changed
     */
    public boolean set(Cheat cheat, boolean value) {
        synchronized (lock) {
            if (value && !allowed.getAsBoolean()) {
                return false;
            }
            return value ? on.add(cheat) : on.remove(cheat);
        }
    }

    /** Switches every cheat off. Returns whether any cheat was on. */
    public boolean clear() {
        synchronized (lock) {
            boolean anything = !on.isEmpty();
            on.clear();
            return anything;
        }
    }

    /** The cheats that are on right now, in enum order. Empty while cheats are not allowed. */
    public List<Cheat> active() {
        List<Cheat> result = new ArrayList<>();
        if (!allowed.getAsBoolean()) {
            return result;
        }
        synchronized (lock) {
            for (Cheat cheat : Cheat.values()) {
                if (on.contains(cheat)) {
                    result.add(cheat);
                }
            }
        }
        return result;
    }

    /** The multiplier level used by SPEED and FLY, between 2 and 10. */
    public int speedLevel() {
        synchronized (lock) {
            return speedLevel;
        }
    }

    /** Sets the speed level, clamped to 2 through 10. */
    public void setSpeedLevel(int level) {
        int clamped = Math.max(MIN_SPEED_LEVEL, Math.min(MAX_SPEED_LEVEL, level));
        synchronized (lock) {
            speedLevel = clamped;
        }
    }
}
