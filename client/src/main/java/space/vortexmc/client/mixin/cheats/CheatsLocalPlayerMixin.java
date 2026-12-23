package space.vortexmc.client.mixin.cheats;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import space.vortexmc.client.cheats.Cheats;

/** Scales the vertical flying speed of the local player while FLY and SPEED are on. */
@Mixin(LocalPlayer.class)
abstract class CheatsLocalPlayerMixin {
    @ModifyExpressionValue(
        method = "aiStep",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/world/entity/player/Abilities;getFlyingSpeed()F"))
    private float vortexclient$verticalFlySpeed(float flyingSpeed) {
        return flyingSpeed * Cheats.flySpeedScale();
    }
}
