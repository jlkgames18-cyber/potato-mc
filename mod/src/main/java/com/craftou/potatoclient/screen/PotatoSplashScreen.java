package com.craftou.potatoclient.screen;

import net.minecraft.client.gui.DrawContext;
import net.minecraft.text.Text;
import net.minecraft.util.Util;

/** Short branded startup splash shown once per launch. */
public class PotatoSplashScreen extends PotatoScreen {
    private long start = -1;

    public PotatoSplashScreen() {
        super("POTATO MC", null);
    }

    @Override
    public boolean shouldCloseOnEsc() {
        return false;
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        if (start < 0) start = Util.getMeasuringTimeMs();
        long el = Util.getMeasuringTimeMs() - start;
        ctx.fill(0, 0, width, height, 0xFF150E07);
        float p = Math.min(1f, el / 1800f);
        int cx = width / 2, cy = height / 2;
        int alpha = (int) (255 * Math.min(1f, el / 500f));
        drawPotato(ctx, cx, cy - 26, (int) (10 + 6 * p));
        var m = ctx.getMatrices();
        m.push();
        m.translate(cx, cy + 2, 0);
        m.scale(3f, 3f, 1f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("POTATO MC"), 0, 0, (alpha << 24) | 0xE0A93B);
        m.pop();
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Loading Potato Client " + com.craftou.potatoclient.PotatoClient.VERSION), cx, cy + 34, 0xFF9C8660);
        int bw = 140;
        ctx.fill(cx - bw / 2, cy + 50, cx + bw / 2, cy + 53, 0xFF3A2A18);
        ctx.fill(cx - bw / 2, cy + 50, cx - bw / 2 + (int) (bw * p), cy + 53, GOLD);
        if (el > 1900) open(new PotatoTitleScreen());
    }
}
