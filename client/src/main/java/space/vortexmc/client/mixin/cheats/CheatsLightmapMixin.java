package space.vortexmc.client.mixin.cheats;

import net.minecraft.client.renderer.LightmapRenderStateExtractor;
import net.minecraft.client.renderer.state.LightmapRenderState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import space.vortexmc.client.cheats.Cheat;
import space.vortexmc.client.cheats.Cheats;

/**
 * FULL_BRIGHT, and always while X-ray is on: white ambient light and no darkness effect. The lightmap is only
 * re-extracted on a tick that needs it, so a change takes effect on the next tick.
 */
@Mixin(LightmapRenderStateExtractor.class)
abstract class CheatsLightmapMixin {
    @Inject(method = "extract", at = @At("TAIL"))
    private void vortexclient$fullBright(LightmapRenderState renderState, float partialTicks, CallbackInfo ci) {
        if (!renderState.needsUpdate || !(Cheats.isOn(Cheat.FULL_BRIGHT) || Cheats.isOn(Cheat.XRAY))) {
            return;
        }
        renderState.ambientColor = LightmapRenderStateExtractor.WHITE;
        renderState.darknessEffectScale = 0.0F;
    }
}
