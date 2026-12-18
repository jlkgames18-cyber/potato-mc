package com.craftou.potatoclient.screen;

import com.craftou.potatoclient.PotatoClient;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.multiplayer.MultiplayerScreen;
import net.minecraft.client.gui.screen.world.SelectWorldScreen;
import net.minecraft.text.Text;

public class PotatoTitleScreen extends PotatoScreen {
    public PotatoTitleScreen() {
        super("POTATO MC", null);
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }

    @Override
    protected void init() {
        int w = 200, x = width / 2 - w / 2, y = height / 2 - 14;
        button(x, y, w, Text.literal("Singleplayer"), () -> open(new SelectWorldScreen(this)));
        button(x, y + 24, w, Text.literal("Multiplayer"), () -> open(new MultiplayerScreen(this)));
        button(x, y + 48, w, Text.literal("Options"), () -> open(new PotatoOptionsScreen(this)));
        button(x, y + 72, 98, Text.literal("Accounts"), () -> open(new PotatoAccountsScreen(this)));
        button(x + 102, y + 72, 98, Text.literal("Potato Settings"), () -> open(new PotatoSettingsScreen(this)));
        button(x, y + 100, w, Text.literal("Quit Game"), () -> MinecraftClient.getInstance().scheduleStop());
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        renderBackground(ctx);
        drawPotato(ctx, width / 2, height / 2 - 78, 14);
        drawLogo(ctx, width / 2, height / 2 - 58, 3f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Lightweight client"), width / 2, height / 2 - 34, 0xFF9C8660);
        super.render(ctx, mx, my, delta);
        String who = "Playing as " + MinecraftClient.getInstance().getSession().getUsername();
        ctx.drawTextWithShadow(textRenderer, who, 6, height - 12, CREAM);
        String ver = "Potato Client " + PotatoClient.VERSION + "  |  PotatoMc by Craftou";
        ctx.drawTextWithShadow(textRenderer, ver, width - textRenderer.getWidth(ver) - 6, height - 12, 0xFF9C8660);
    }
}
