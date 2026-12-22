package space.vortexmc.client.title.mixin;

import net.minecraft.client.gui.Gui;
import net.minecraft.client.gui.screens.Screen;
import org.jspecify.annotations.Nullable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.ModifyVariable;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;
import space.vortexmc.client.title.VortexTitleScreen;

/**
 * Swaps a vanilla title screen for the Vortex one wherever the GUI is about to show it: when it is handed in
 * ({@code setScreen(new TitleScreen(...))}) and when the GUI creates it itself (returning to the title with no
 * level loaded).
 */
@Mixin(Gui.class)
public abstract class GuiTitleScreenMixin {
    @Inject(method = "setScreen", at = @At("HEAD"), cancellable = true)
    private void vortexclient$swapHandedTitle(@Nullable Screen screen, CallbackInfo ci) {
        Screen wrapped = VortexTitleScreen.wrap(screen);
        if (wrapped != screen) {
            ci.cancel();
            ((Gui) (Object) this).setScreen(wrapped);
        }
    }

    /** Local slot 1 is the {@code newScreen} parameter; every store into it goes through the swap. */
    @ModifyVariable(method = "setScreen", at = @At("STORE"), index = 1)
    private @Nullable Screen vortexclient$swapCreatedTitle(@Nullable Screen screen) {
        return VortexTitleScreen.wrap(screen);
    }
}
