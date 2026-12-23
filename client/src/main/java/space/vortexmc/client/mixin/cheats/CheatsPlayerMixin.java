package space.vortexmc.client.mixin.cheats;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.player.Player;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import space.vortexmc.client.cheats.Cheats;

/** Scales the horizontal flying speed of the local player while FLY and SPEED are on. */
@Mixin(Player.class)
abstract class CheatsPlayerMixin {
    @ModifyReturnValue(method = "getFlyingSpeed", at = @At("RETURN"))
    private float vortexclient$flySpeed(float original) {
        Player self = (Player) (Object) this;
        if (!(self instanceof LocalPlayer) || !self.getAbilities().flying) {
            return original;
        }
        return original * Cheats.flySpeedScale();
    }
}
