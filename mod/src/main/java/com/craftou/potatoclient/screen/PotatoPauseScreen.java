package com.craftou.potatoclient.screen;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.MessageScreen;
import net.minecraft.client.gui.screen.TitleScreen;
import net.minecraft.client.gui.screen.advancement.AdvancementsScreen;
import net.minecraft.client.gui.screen.multiplayer.MultiplayerScreen;
import net.minecraft.client.gui.screen.StatsScreen;
import net.minecraft.client.network.ServerInfo;
import net.minecraft.text.Text;

public class PotatoPauseScreen extends PotatoScreen {
    public PotatoPauseScreen() {
        super("Game Menu", null);
    }

    @Override
    public void close() {
        MinecraftClient.getInstance().setScreen(null);
    }

    @Override
    protected void init() {
        MinecraftClient mc = MinecraftClient.getInstance();
        int w = 200, x = width / 2 - w / 2, y = height / 2 - 46;
        button(x, y, w, Text.literal("Back to Game"), this::close);
        button(x, y + 24, 98, Text.literal("Advancements"), () -> open(new AdvancementsScreen(mc.player.networkHandler.getAdvancementHandler())));
        button(x + 102, y + 24, 98, Text.literal("Statistics"), () -> open(new StatsScreen(this, mc.player.getStatHandler())));
        button(x, y + 48, w, Text.literal("Options"), () -> open(new PotatoOptionsScreen(this)));
        button(x, y + 72, 98, Text.literal("Accounts"), () -> open(new PotatoAccountsScreen(this)));
        button(x + 102, y + 72, 98, Text.literal("Potato Settings"), () -> open(new PotatoSettingsScreen(this)));
        button(x, y + 100, w, Text.literal(mc.isInSingleplayer() ? "Save and Quit to Title" : "Disconnect"), this::disconnect);
    }

    private void disconnect() {
        MinecraftClient mc = MinecraftClient.getInstance();
        boolean single = mc.isInSingleplayer();
        ServerInfo info = mc.getCurrentServerEntry();
        mc.world.disconnect();
        if (single) {
            mc.disconnect(new MessageScreen(Text.translatable("menu.savingLevel")));
        } else {
            mc.disconnect();
        }
        TitleScreen title = new TitleScreen();
        if (single || info == null) {
            mc.setScreen(title);
        } else {
            mc.setScreen(new MultiplayerScreen(title));
        }
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        renderBackground(ctx);
        drawLogo(ctx, width / 2, height / 2 - 78, 2.2f);
        super.render(ctx, mx, my, delta);
        ctx.drawTextWithShadow(textRenderer, "Playing as " + MinecraftClient.getInstance().getSession().getUsername(), 6, height - 12, CREAM);
    }
}
