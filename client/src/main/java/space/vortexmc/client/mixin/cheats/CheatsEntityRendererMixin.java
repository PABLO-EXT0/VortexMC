package space.vortexmc.client.mixin.cheats;

import com.llamalad7.mixinextras.injector.ModifyExpressionValue;
import com.llamalad7.mixinextras.sugar.Local;
import net.minecraft.client.renderer.entity.EntityRenderer;
import net.minecraft.world.entity.Entity;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import space.vortexmc.client.cheats.MobFinder;

/** Gives MOB_FINDER outlines their colour in place of the team colour. */
@Mixin(EntityRenderer.class)
abstract class CheatsEntityRendererMixin {
    @ModifyExpressionValue(
        method = "extractRenderState",
        at = @At(value = "INVOKE", target = "Lnet/minecraft/world/entity/Entity;getTeamColor()I"))
    private int vortexclient$mobFinderColour(int teamColour, @Local(argsOnly = true) Entity entity) {
        return MobFinder.applies(entity) ? MobFinder.colourFor(entity) : teamColour;
    }
}
