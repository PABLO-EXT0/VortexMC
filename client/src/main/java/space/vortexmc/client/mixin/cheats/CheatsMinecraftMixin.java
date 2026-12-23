package space.vortexmc.client.mixin.cheats;

import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;
import space.vortexmc.client.cheats.MobFinder;

/** Makes the mobs near the player glow for MOB_FINDER. The outline colour is set in the entity renderer mixin. */
@Mixin(Minecraft.class)
abstract class CheatsMinecraftMixin {
    @Inject(method = "shouldEntityAppearGlowing", at = @At("HEAD"), cancellable = true)
    private void vortexclient$mobFinderGlow(Entity entity, CallbackInfoReturnable<Boolean> cir) {
        if (MobFinder.applies(entity)) {
            cir.setReturnValue(true);
        }
    }
}
