package space.vortexmc.client.mixin.cheats;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.player.LocalPlayer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import space.vortexmc.client.cheats.Cheat;
import space.vortexmc.client.cheats.Cheats;

/**
 * Keeps the field of view steady while SPEED is on. The field of view reads the movement speed, which SPEED raises, so
 * the boost is divided out of that read for the local player.
 */
@Mixin(AbstractClientPlayer.class)
abstract class CheatsAbstractClientPlayerMixin {
    @ModifyExpressionValue(
        method = "getFieldOfViewModifier",
        at = @At(value = "INVOKE",
            target = "Lnet/minecraft/client/player/AbstractClientPlayer;getAttributeValue(Lnet/minecraft/core/Holder;)D"))
    private double vortexclient$fovSpeed(double movementSpeed) {
        Object self = this;
        if (!(self instanceof LocalPlayer) || !Cheats.isOn(Cheat.SPEED)) {
            return movementSpeed;
        }
        return movementSpeed / Cheats.speedLevel();
    }
}
