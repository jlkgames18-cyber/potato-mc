package com.craftou.potatoclient;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.network.PlayerListEntry;
import net.minecraft.item.ItemStack;
import net.minecraft.util.Util;
import org.lwjgl.glfw.GLFW;

import java.util.ArrayDeque;

/** Lightweight HUD widgets: FPS, ping, CPS and armor. */
public class Hud {
    private static final ArrayDeque<Long> leftClicks = new ArrayDeque<>();
    private static final ArrayDeque<Long> rightClicks = new ArrayDeque<>();
    private static boolean lastLeft, lastRight;
    private static long fpsWindowStart = 0;
    private static int fpsFrames = 0;
    private static int fps = 0;

    public static void render(DrawContext ctx, float tickDelta) {
        MinecraftClient mc = MinecraftClient.getInstance();
        long now = Util.getMeasuringTimeMs();

        // FPS: count rendered frames per second
        fpsFrames++;
        if (now - fpsWindowStart >= 1000) {
            fps = fpsFrames;
            fpsFrames = 0;
            fpsWindowStart = now;
        }

        // CPS: detect click edges every frame
        long window = mc.getWindow().getHandle();
        boolean l = GLFW.glfwGetMouseButton(window, GLFW.GLFW_MOUSE_BUTTON_LEFT) == GLFW.GLFW_PRESS;
        boolean r = GLFW.glfwGetMouseButton(window, GLFW.GLFW_MOUSE_BUTTON_RIGHT) == GLFW.GLFW_PRESS;
        if (mc.currentScreen == null) {
            if (l && !lastLeft) leftClicks.add(now);
            if (r && !lastRight) rightClicks.add(now);
        }
        lastLeft = l;
        lastRight = r;
        while (!leftClicks.isEmpty() && now - leftClicks.peekFirst() > 1000) leftClicks.pollFirst();
        while (!rightClicks.isEmpty() && now - rightClicks.peekFirst() > 1000) rightClicks.pollFirst();

        if (mc.options.hudHidden || mc.player == null || mc.options.debugEnabled) return;
        Config c = PotatoClient.config;

        int y = 4;
        if (c.showFps) y = widget(ctx, mc, "FPS", String.valueOf(fps), y);
        if (c.showPing) {
            String ping = "--";
            if (mc.getNetworkHandler() != null) {
                PlayerListEntry e = mc.getNetworkHandler().getPlayerListEntry(mc.player.getUuid());
                if (e != null) ping = e.getLatency() + " ms";
            }
            if (mc.isInSingleplayer()) ping = "local";
            y = widget(ctx, mc, "PING", ping, y);
        }
        if (c.showCps) {
            y = widget(ctx, mc, "CPS", leftClicks.size() + " | " + rightClicks.size(), y);
        }
        if (c.showArmor) {
            int x = ctx.getScaledWindowWidth() - 22;
            int ay = ctx.getScaledWindowHeight() / 2 - 40;
            for (int i = 3; i >= 0; i--) {
                ItemStack st = mc.player.getInventory().armor.get(i);
                if (st.isEmpty()) {
                    ay += 18;
                    continue;
                }
                ctx.drawItem(st, x, ay);
                ctx.drawItemInSlot(mc.textRenderer, st, x, ay);
                if (st.isDamageable()) {
                    String d = String.valueOf(st.getMaxDamage() - st.getDamage());
                    ctx.drawTextWithShadow(mc.textRenderer, d, x - 2 - mc.textRenderer.getWidth(d), ay + 5, 0xFFE9D8B4);
                }
                ay += 18;
            }
        }
    }

    private static int widget(DrawContext ctx, MinecraftClient mc, String label, String value, int y) {
        String text = label + "  " + value;
        int w = mc.textRenderer.getWidth(text) + 10;
        ctx.fill(4, y, 4 + w, y + 14, 0x90000000);
        ctx.fill(4, y, 6, y + 14, 0xFFE0A93B);
        ctx.drawTextWithShadow(mc.textRenderer, label, 10, y + 3, 0xFFE0A93B);
        ctx.drawTextWithShadow(mc.textRenderer, value, 10 + mc.textRenderer.getWidth(label + "  "), y + 3, 0xFFFFFFFF);
        return y + 17;
    }
}
