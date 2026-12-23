package space.vortexmc.client.mixin.cheats;

import com.llamalad7.mixinextras.injector.ModifyReturnValue;
import net.minecraft.client.renderer.chunk.RenderSectionRegion;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.Fluids;
import net.minecraft.world.level.material.FluidState;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.Unique;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import space.vortexmc.client.cheats.Cheat;
import space.vortexmc.client.cheats.Cheats;
import space.vortexmc.client.cheats.XrayBlocks;

/**
 * X-ray: while the cheat is on, every block and fluid outside the visible set reads as air. The on/off value is read
 * once per region, when it is built, so the compile threads never touch the game state.
 */
@Mixin(RenderSectionRegion.class)
abstract class CheatsRenderSectionRegionMixin {
    @Unique
    private boolean vortexclient$xray;

    @Inject(method = "<init>", at = @At("TAIL"))
    private void vortexclient$captureXray(CallbackInfo ci) {
        this.vortexclient$xray = Cheats.isOn(Cheat.XRAY);
    }

    @ModifyReturnValue(method = "getBlockState", at = @At("RETURN"))
    private BlockState vortexclient$hideBlock(BlockState original) {
        if (!this.vortexclient$xray || XrayBlocks.isVisible(original)) {
            return original;
        }
        return Blocks.AIR.defaultBlockState();
    }

    @ModifyReturnValue(method = "getFluidState", at = @At("RETURN"))
    private FluidState vortexclient$hideFluid(FluidState original) {
        if (!this.vortexclient$xray || XrayBlocks.isVisibleFluid(original)) {
            return original;
        }
        return Fluids.EMPTY.defaultFluidState();
    }
}
