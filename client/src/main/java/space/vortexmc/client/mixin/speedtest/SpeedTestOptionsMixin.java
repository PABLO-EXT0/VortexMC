package space.vortexmc.client.mixin.speedtest;

import net.minecraft.client.Options;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import space.vortexmc.client.speedtest.SpeedTestFeature;

/** Guards every options save: test values are undone or the run stopped before the game writes options.txt. */
@Mixin(Options.class)
abstract class SpeedTestOptionsMixin {
    @Inject(method = "save", at = @At("HEAD"))
    private void vortexclient$speedTestGuardSave(CallbackInfo ci) {
        SpeedTestFeature.beforeOptionsSave();
    }
}
