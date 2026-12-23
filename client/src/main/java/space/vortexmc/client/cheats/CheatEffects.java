package space.vortexmc.client.cheats;

import java.util.List;
import java.util.function.DoubleSupplier;
import net.fabricmc.fabric.api.entity.event.v1.ServerLivingEntityEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.core.Holder;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.tags.DamageTypeTags;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.ai.attributes.Attribute;
import net.minecraft.world.entity.ai.attributes.AttributeInstance;
import net.minecraft.world.entity.ai.attributes.AttributeModifier;
import net.minecraft.world.entity.ai.attributes.AttributeModifier.Operation;
import net.minecraft.world.entity.ai.attributes.Attributes;
import net.minecraft.world.entity.player.Abilities;
import net.minecraft.world.food.FoodData;
import net.minecraft.world.level.GameType;
import org.jspecify.annotations.Nullable;
import space.vortexmc.client.VortexInfo;

/**
 * The cheats that run on the integrated server: attribute boosts, flight, fall and damage protection, and food.
 *
 * <p>Everything here acts only on the player who owns the single-player world, and only while that world is not open
 * to LAN. Attribute boosts are transient modifiers, so they are never written to the save. Every tick each effect is
 * reconciled with the switches, so a respawn or a change of dimension picks it up again.
 */
final class CheatEffects {
    private static final double FULL_STEP_BONUS = 0.65;
    private static final double FAST_MINE_BONUS = 1023.0;
    private static final double REACH_BONUS = 8.0;
    private static final int FULL_FOOD = 20;
    private static final float MIN_SATURATION = 5.0F;
    /** Extra blocks of fall that HIGH_JUMP makes safe, so a high jump on flat ground does not hurt. */
    private static final double HIGH_JUMP_SAFE_FALL = 4.0;

    /** One attribute boost: which cheat drives it, which attribute, how it is applied, and by how much. */
    private record Boost(Cheat cheat, Holder<Attribute> attribute, Operation operation, DoubleSupplier amount) {
    }

    private static final List<Boost> BOOSTS = List.of(
        new Boost(Cheat.SPEED, Attributes.MOVEMENT_SPEED, Operation.ADD_MULTIPLIED_TOTAL,
            () -> Cheats.speedLevel() - 1),
        new Boost(Cheat.HIGH_JUMP, Attributes.JUMP_STRENGTH, Operation.ADD_MULTIPLIED_TOTAL, () -> 1.0),
        new Boost(Cheat.HIGH_JUMP, Attributes.SAFE_FALL_DISTANCE, Operation.ADD_VALUE, () -> HIGH_JUMP_SAFE_FALL),
        new Boost(Cheat.STEP, Attributes.STEP_HEIGHT, Operation.ADD_VALUE, () -> FULL_STEP_BONUS),
        new Boost(Cheat.FAST_MINE, Attributes.BLOCK_BREAK_SPEED, Operation.ADD_VALUE, () -> FAST_MINE_BONUS),
        new Boost(Cheat.REACH, Attributes.BLOCK_INTERACTION_RANGE, Operation.ADD_VALUE, () -> REACH_BONUS),
        new Boost(Cheat.REACH, Attributes.ENTITY_INTERACTION_RANGE, Operation.ADD_VALUE, () -> REACH_BONUS));

    /** The player last changed by a cheat. Kept so the changes can be undone even after the world stops being solo. */
    private static @Nullable ServerPlayer tracked;
    /** Set while this player has been given mayfly by FLY and it has not been taken back yet. */
    private static boolean flyGranted;
    /** Set after FLY is turned off in the air, or when the owner is first seen in the air: fall damage is blocked until the player lands, or is in water or flying. */
    private static boolean fallGuard;
    /** Set once the guarded player has been seen in the air, so a landing is only counted after a real fall. */
    private static boolean fallGuardAirborne;
    /** Consecutive ticks on the ground with no fall distance, counted once the player has been airborne. */
    private static int fallGuardSettledTicks;
    /** Ticks on the ground, with no fall distance, that end the fall guard after a landing. */
    private static final int FALL_GUARD_SETTLE_TICKS = 20;

    private CheatEffects() {
    }

    /** Registers the server tick and the damage check. */
    static void init() {
        ServerTickEvents.END_SERVER_TICK.register(CheatEffects::serverTick);
        ServerLivingEntityEvents.ALLOW_DAMAGE.register(CheatEffects::allowDamage);
        ServerLifecycleEvents.SERVER_STOPPED.register(server -> forget());
    }

    /** Drops all remembered state when the server stops. */
    private static void forget() {
        tracked = null;
        flyGranted = false;
        fallGuard = false;
        fallGuardAirborne = false;
        fallGuardSettledTicks = 0;
    }

    /** The owner of this world when it is the player's own single-player world, otherwise null. */
    private static @Nullable ServerPlayer soloOwner(MinecraftServer server) {
        if (!(server instanceof IntegratedServer integrated) || integrated.isPublished()) {
            return null;
        }
        for (ServerPlayer player : server.getPlayerList().getPlayers()) {
            if (server.isSingleplayerOwner(player.nameAndId())) {
                return player;
            }
        }
        return null;
    }

    private static void serverTick(MinecraftServer server) {
        ServerPlayer owner = soloOwner(server);
        if (owner != null) {
            if (tracked == null) {
                dropSavedFlight(owner);
                if (!owner.onGround() && !owner.isInWater()) {
                    // Loaded in mid-air, for example after leaving a world while flying: protect the fall.
                    fallGuard = true;
                    fallGuardAirborne = false;
                }
            }
            tracked = owner;
        }
        ServerPlayer player = tracked;
        if (player == null) {
            return;
        }
        boolean solo = owner != null;
        for (Boost boost : BOOSTS) {
            boolean wanted = solo && Cheats.isOn(boost.cheat());
            applyBoost(player, boost, wanted);
        }
        applyFlight(player, solo && Cheats.isOn(Cheat.FLY));
        if (solo && Cheats.isOn(Cheat.NO_HUNGER)) {
            keepFed(player);
        }
        clearFallGuardIfLanded(player);
    }

    private static Identifier modifierId(Cheat cheat) {
        return Identifier.fromNamespaceAndPath(VortexInfo.MOD_ID, "cheat_" + cheat.id());
    }

    /** Adds or removes one transient modifier, touching the attribute only when its value differs. */
    private static void applyBoost(ServerPlayer player, Boost boost, boolean wanted) {
        AttributeInstance instance = player.getAttribute(boost.attribute());
        if (instance == null) {
            return;
        }
        Identifier id = modifierId(boost.cheat());
        AttributeModifier current = instance.getModifier(id);
        if (!wanted) {
            if (current != null) {
                instance.removeModifier(id);
            }
            return;
        }
        double amount = boost.amount().getAsDouble();
        if (current != null && current.amount() == amount && current.operation() == boost.operation()) {
            return;
        }
        if (current != null) {
            instance.removeModifier(id);
        }
        instance.addTransientModifier(new AttributeModifier(id, amount, boost.operation()));
    }

    /**
     * Takes back the flight that a saved world kept from an earlier FLY. Cheats start off in every world, so a survival or
     * adventure player who left while flying is brought down to walking when the world loads. Creative and spectator
     * keep their own flight.
     */
    private static void dropSavedFlight(ServerPlayer player) {
        Abilities abilities = player.getAbilities();
        GameType mode = player.gameMode.getGameModeForPlayer();
        if ((mode == GameType.SURVIVAL || mode == GameType.ADVENTURE) && (abilities.mayfly || abilities.flying)) {
            mode.updatePlayerAbilities(abilities);
            player.onUpdateAbilities();
        }
    }

    /**
     * Gives the player mayfly while FLY is on. When FLY goes off, mayfly is taken back, but only in survival and
     * adventure: creative and spectator keep their own flight.
     */
    private static void applyFlight(ServerPlayer player, boolean wanted) {
        Abilities abilities = player.getAbilities();
        if (wanted) {
            if (!abilities.mayfly) {
                abilities.mayfly = true;
                player.onUpdateAbilities();
                flyGranted = true;
            }
            return;
        }
        if (!flyGranted) {
            return;
        }
        flyGranted = false;
        GameType mode = player.gameMode.getGameModeForPlayer();
        if (mode == GameType.SURVIVAL || mode == GameType.ADVENTURE) {
            mode.updatePlayerAbilities(abilities);
            player.onUpdateAbilities();
            fallGuard = !player.onGround();
            fallGuardAirborne = fallGuard;
            fallGuardSettledTicks = 0;
        }
    }

    /**
     * Ends the fall guard. Water or a real flight (the flight flag with mayfly granted) end it at once. Otherwise it ends
     * only after {@link #FALL_GUARD_SETTLE_TICKS} ticks in a row on the ground with no fall distance, counted after the
     * player has been seen airborne. Fall damage is applied in the same packet that reports the landing, and onGround
     * can be true for a moment before that, so one grounded tick is not enough. Any airborne tick restarts the count.
     */
    private static void clearFallGuardIfLanded(ServerPlayer player) {
        if (!fallGuard) {
            return;
        }
        Abilities abilities = player.getAbilities();
        if (player.isInWater() || (abilities.flying && abilities.mayfly)) {
            endFallGuard();
        } else if (!player.onGround()) {
            fallGuardAirborne = true;
            fallGuardSettledTicks = 0;
        } else if (fallGuardAirborne && player.fallDistance == 0.0) {
            fallGuardSettledTicks++;
            if (fallGuardSettledTicks >= FALL_GUARD_SETTLE_TICKS) {
                endFallGuard();
            }
        } else {
            fallGuardSettledTicks = 0;
        }
    }

    private static void endFallGuard() {
        fallGuard = false;
        fallGuardAirborne = false;
        fallGuardSettledTicks = 0;
    }

    private static void keepFed(ServerPlayer player) {
        FoodData food = player.getFoodData();
        if (food.getFoodLevel() < FULL_FOOD) {
            food.setFoodLevel(FULL_FOOD);
        }
        if (food.getSaturationLevel() < MIN_SATURATION) {
            food.setSaturation(MIN_SATURATION);
        }
    }

    /**
     * Blocks damage for the owner. The fall guard also holds while the world is open to LAN, so a landing after FLY was
     * taken away in the air is still safe. GOD and NO_FALL run only in the player's own world, never when it is open.
     */
    private static boolean allowDamage(LivingEntity entity, DamageSource source, float amount) {
        if (!(entity instanceof ServerPlayer player) || !isIntegratedOwner(player)) {
            return true;
        }
        boolean fall = source.is(DamageTypeTags.IS_FALL);
        if (fall && fallGuard) {
            return false;
        }
        if (!isSoloOwner(player)) {
            return true;
        }
        if (Cheats.isOn(Cheat.GOD) && !source.is(DamageTypeTags.BYPASSES_INVULNERABILITY)) {
            return false;
        }
        return !(fall && Cheats.isOn(Cheat.NO_FALL));
    }

    /** True when the player is the owner of this integrated server, whether or not the world is open to LAN. */
    private static boolean isIntegratedOwner(ServerPlayer player) {
        MinecraftServer server = player.level().getServer();
        return server instanceof IntegratedServer && server.isSingleplayerOwner(player.nameAndId());
    }

    /** True when the player owns this world and it is not open to LAN. */
    private static boolean isSoloOwner(ServerPlayer player) {
        MinecraftServer server = player.level().getServer();
        return isIntegratedOwner(player) && !((IntegratedServer) server).isPublished();
    }
}
