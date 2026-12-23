package space.vortexmc.client.cheats;

import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.monster.Enemy;

/** Outlines the mobs near the player, through walls. Hostile mobs are red and everything else is green. Client only. */
public final class MobFinder {
    /** How far from the player a mob is outlined, in blocks. */
    public static final double RANGE = 64.0;
    static final int HOSTILE_COLOUR = 0xFF5A4F;
    static final int PASSIVE_COLOUR = 0x6FDC9A;

    private MobFinder() {
    }

    /** True when the entity should glow for MOB_FINDER: a living mob within range while the cheat is on. */
    public static boolean applies(Entity entity) {
        if (!(entity instanceof Mob mob) || !mob.isAlive() || !Cheats.isOn(Cheat.MOB_FINDER)) {
            return false;
        }
        LocalPlayer player = Minecraft.getInstance().player;
        return player != null && entity.distanceToSqr(player) <= RANGE * RANGE;
    }

    /** The outline colour (RGB) for a mob: red when it is hostile, green otherwise. */
    public static int colourFor(Entity entity) {
        return colourFor(entity instanceof Enemy);
    }

    /** Pure colour rule for the outline. */
    static int colourFor(boolean hostile) {
        return hostile ? HOSTILE_COLOUR : PASSIVE_COLOUR;
    }
}
