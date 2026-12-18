package com.craftou.potatoclient.screen;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.ButtonWidget;
import net.minecraft.text.Text;
import net.minecraft.util.Formatting;
import net.minecraft.util.Util;

import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import java.util.function.Supplier;

/** Shared look for all POTATO MC screens: flat, cheap to render, no panorama. */
public abstract class PotatoScreen extends Screen {
    public static final int GOLD = 0xFFE0A93B;
    public static final int CREAM = 0xFFF3E6C8;

    protected final Screen parent;

    protected PotatoScreen(String title, Screen parent) {
        super(Text.literal(title));
        this.parent = parent;
    }

    @Override
    public void renderBackground(DrawContext ctx) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (mc.world != null) {
            ctx.fillGradient(0, 0, width, height, 0xC0140E08, 0xE0140E08);
        } else {
            ctx.fillGradient(0, 0, width, height, 0xFF1B130B, 0xFF2E1F10);
            long t = Util.getMeasuringTimeMs();
            for (int i = 0; i < 24; i++) {
                float f = ((t / 40 + i * 97) % 1000) / 1000f;
                int x = (int) ((i * 131 + Math.sin(t / 1500.0 + i) * 14 + 40) % Math.max(1, width));
                int y = height - (int) (f * (height + 20));
                int a = (int) (90 * (1 - f));
                ctx.fill(x, y, x + 2, y + 2, (a << 24) | 0xE0A93B);
            }
        }
    }

    protected void drawLogo(DrawContext ctx, int cx, int y, float scale) {
        var m = ctx.getMatrices();
        m.push();
        m.translate(cx, y, 0);
        m.scale(scale, scale, 1f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("POTATO MC").formatted(Formatting.BOLD), 0, 0, GOLD);
        m.pop();
    }

    /** A cheap procedural potato: stacked rows forming an ellipse. */
    protected void drawPotato(DrawContext ctx, int cx, int cy, int r) {
        for (int dy = -r; dy <= r; dy++) {
            double k = 1.0 - (double) (dy * dy) / (r * r);
            int hw = (int) (r * 1.3 * Math.sqrt(Math.max(0, k)));
            int shade = dy < -r / 3 ? 0xFFD9A55B : dy > r / 2 ? 0xFF9C6B2E : 0xFFC38E44;
            ctx.fill(cx - hw, cy + dy, cx + hw, cy + dy + 1, shade);
        }
        ctx.fill(cx - r / 2, cy - r / 3, cx - r / 2 + 3, cy - r / 3 + 3, 0xFF6B4520);
        ctx.fill(cx + r / 4, cy - r / 6, cx + r / 4 + 3, cy - r / 6 + 3, 0xFF6B4520);
        ctx.fill(cx - r / 6, cy + r / 3, cx - r / 6 + 3, cy + r / 3 + 3, 0xFF6B4520);
    }

    protected ButtonWidget button(int x, int y, int w, Text label, Runnable action) {
        return addDrawableChild(ButtonWidget.builder(label, b -> action.run()).dimensions(x, y, w, 20).build());
    }

    protected ButtonWidget toggle(int x, int y, int w, String label, BooleanSupplier get, Consumer<Boolean> set) {
        ButtonWidget[] ref = new ButtonWidget[1];
        ref[0] = addDrawableChild(ButtonWidget.builder(onOff(label, get.getAsBoolean()), b -> {
            boolean v = !get.getAsBoolean();
            set.accept(v);
            b.setMessage(onOff(label, v));
        }).dimensions(x, y, w, 20).build());
        return ref[0];
    }

    protected ButtonWidget cycle(int x, int y, int w, String label, int count, java.util.function.IntSupplier get, java.util.function.IntConsumer set, java.util.function.IntFunction<String> name) {
        return addDrawableChild(ButtonWidget.builder(Text.literal(label + ": " + name.apply(get.getAsInt())), b -> {
            int v = (get.getAsInt() + 1) % count;
            set.accept(v);
            b.setMessage(Text.literal(label + ": " + name.apply(v)));
        }).dimensions(x, y, w, 20).build());
    }

    private static Text onOff(String label, boolean v) {
        return Text.literal(label + ": ").append(Text.literal(v ? "ON" : "OFF").formatted(v ? Formatting.GREEN : Formatting.RED));
    }

    @Override
    public void close() {
        MinecraftClient.getInstance().setScreen(parent);
    }

    protected static void open(Screen s) {
        MinecraftClient.getInstance().setScreen(s);
    }
}
