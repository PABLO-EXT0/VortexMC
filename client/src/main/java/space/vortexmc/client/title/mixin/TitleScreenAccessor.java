package space.vortexmc.client.title.mixin;

import net.minecraft.client.gui.components.LogoRenderer;
import net.minecraft.client.gui.screens.TitleScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Reads the private state of a vanilla title screen so the Vortex screen can take over its intro fade and logo. */
@Mixin(TitleScreen.class)
public interface TitleScreenAccessor {
    @Accessor("fading")
    boolean vortexclient$isFading();

    @Accessor("logoRenderer")
    LogoRenderer vortexclient$logoRenderer();
}
