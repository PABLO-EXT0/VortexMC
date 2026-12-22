package space.vortexmc.client.mixin.speedtest;

import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import space.vortexmc.client.speedtest.SpeedTestFeature;

/** Hands every frame to the speed test, before the level is extracted, so the camera and the frame clock line up. */
@Mixin(Minecraft.class)
abstract class SpeedTestMinecraftMixin {
    @Inject(method = "runTick", at = @At("HEAD"))
    private void vortexclient$speedTestFrame(CallbackInfo ci) {
        SpeedTestFeature.onFrame();
    }
}
