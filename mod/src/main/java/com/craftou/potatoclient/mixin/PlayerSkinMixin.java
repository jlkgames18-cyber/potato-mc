package com.craftou.potatoclient.mixin;

import com.craftou.potatoclient.SkinManager;
import net.minecraft.client.network.AbstractClientPlayerEntity;
import net.minecraft.util.Identifier;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(AbstractClientPlayerEntity.class)
public abstract class PlayerSkinMixin {
    @Inject(method = "getSkinTexture", at = @At("RETURN"), cancellable = true)
    private void potato$skin(CallbackInfoReturnable<Identifier> cir) {
        AbstractClientPlayerEntity self = (AbstractClientPlayerEntity) (Object) this;
        if (SkinManager.isLocal(self)) {
            cir.setReturnValue(SkinManager.texture);
        }
    }

    @Inject(method = "getModel", at = @At("RETURN"), cancellable = true)
    private void potato$model(CallbackInfoReturnable<String> cir) {
        AbstractClientPlayerEntity self = (AbstractClientPlayerEntity) (Object) this;
        if (SkinManager.isLocal(self)) {
            cir.setReturnValue(SkinManager.slim ? "slim" : "default");
        }
    }
}
