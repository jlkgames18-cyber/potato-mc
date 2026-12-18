package com.craftou.potatoclient.screen;

import com.craftou.potatoclient.PotatoClient;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.option.ControlsOptionsScreen;
import net.minecraft.client.gui.screen.option.OptionsScreen;
import net.minecraft.client.gui.screen.option.SkinOptionsScreen;
import net.minecraft.client.gui.screen.option.SoundOptionsScreen;
import net.minecraft.client.gui.screen.option.VideoOptionsScreen;
import net.minecraft.text.Text;

public class PotatoOptionsScreen extends PotatoScreen {
    public PotatoOptionsScreen(Screen parent) {
        super("Options", parent);
    }

    @Override
    protected void init() {
        MinecraftClient mc = MinecraftClient.getInstance();
        int w = 200, x = width / 2 - w / 2, y = height / 2 - 56;
        button(x, y, 98, Text.literal("Video"), () -> open(new VideoOptionsScreen(this, mc.options)));
        button(x + 102, y, 98, Text.literal("Sound"), () -> open(new SoundOptionsScreen(this, mc.options)));
        button(x, y + 24, 98, Text.literal("Controls"), () -> open(new ControlsOptionsScreen(this, mc.options)));
        button(x + 102, y + 24, 98, Text.literal("Skin Parts"), () -> open(new SkinOptionsScreen(this, mc.options)));
        button(x, y + 48, w, Text.literal("Potato Client Settings"), () -> open(new PotatoSettingsScreen(this)));
        button(x, y + 72, w, Text.literal("All Vanilla Options"), () -> {
            PotatoClient.vanillaOptionsOnce = true;
            open(new OptionsScreen(this, mc.options));
        });
        button(x, y + 104, w, Text.literal("Done"), this::close);
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        renderBackground(ctx);
        drawLogo(ctx, width / 2, height / 2 - 86, 2f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Options"), width / 2, height / 2 - 70, CREAM);
        super.render(ctx, mx, my, delta);
    }

    @Override
    public void removed() {
        MinecraftClient.getInstance().options.write();
    }
}
