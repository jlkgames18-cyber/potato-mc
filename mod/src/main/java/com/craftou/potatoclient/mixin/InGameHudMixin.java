package com.craftou.potatoclient.mixin;

import com.craftou.potatoclient.PotatoClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.hud.InGameHud;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(InGameHud.class)
public abstract class InGameHudMixin {
    @Inject(method = "renderCrosshair", at = @At("HEAD"), cancellable = true)
    private void potato$crosshair(DrawContext context, CallbackInfo ci) {
        if (PotatoClient.config.customCrosshair) {
            PotatoClient.drawCrosshair(context);
            ci.cancel();
        }
    }
}
