package com.craftou.potatoclient.screen;

import com.craftou.potatoclient.Config;
import com.craftou.potatoclient.PotatoClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.SliderWidget;
import net.minecraft.text.Text;

/** In-game settings for every Potato Client feature. */
public class PotatoSettingsScreen extends PotatoScreen {
    public PotatoSettingsScreen(Screen parent) {
        super("Potato Client Settings", parent);
    }

    private static class ZoomSlider extends SliderWidget {
        ZoomSlider(int x, int y, int w) {
            super(x, y, w, 20, Text.empty(), (PotatoClient.config.zoomLevel - 1.5) / 8.5);
            updateMessage();
        }

        @Override
        protected void updateMessage() {
            setMessage(Text.literal(String.format("Zoom level: %.1fx", 1.5 + value * 8.5)));
        }

        @Override
        protected void applyValue() {
            PotatoClient.config.zoomLevel = (float) (1.5 + value * 8.5);
        }
    }

    @Override
    protected void init() {
        Config c = PotatoClient.config;
        int cw = 150, gap = 6;
        int lx = width / 2 - cw - gap / 2, rx = width / 2 + gap / 2;
        int y = Math.max(40, height / 2 - 92);
        int row = 22;

        toggle(lx, y, cw, "Menus", () -> c.customMenus, v -> c.customMenus = v);
        toggle(rx, y, cw, "FPS", () -> c.showFps, v -> c.showFps = v);
        toggle(lx, y + row, cw, "Ping", () -> c.showPing, v -> c.showPing = v);
        toggle(rx, y + row, cw, "CPS", () -> c.showCps, v -> c.showCps = v);
        toggle(lx, y + row * 2, cw, "Armor HUD", () -> c.showArmor, v -> c.showArmor = v);
        toggle(rx, y + row * 2, cw, "Fullbright", () -> c.fullbright, v -> c.fullbright = v);
        toggle(lx, y + row * 3, cw, "Toggle Sprint", () -> c.toggleSprint, v -> c.toggleSprint = v);
        toggle(rx, y + row * 3, cw, "Zoom", () -> c.zoomEnabled, v -> c.zoomEnabled = v);
        toggle(lx, y + row * 4, cw, "Zoom Toggle Mode", () -> c.zoomToggleMode, v -> c.zoomToggleMode = v);
        addDrawableChild(new ZoomSlider(rx, y + row * 4, cw));
        toggle(lx, y + row * 5, cw, "Custom Crosshair", () -> c.customCrosshair, v -> c.customCrosshair = v);
        cycle(rx, y + row * 5, cw, "Crosshair", PotatoClient.CROSSHAIR_STYLES.length, () -> c.crosshairStyle, v -> c.crosshairStyle = v, i -> PotatoClient.CROSSHAIR_STYLES[i]);
        cycle(lx, y + row * 6, cw, "Crosshair Color", PotatoClient.CROSSHAIR_COLORS.length, () -> c.crosshairColor, v -> c.crosshairColor = v, i -> PotatoClient.CROSSHAIR_COLOR_NAMES[i]);
        button(rx, y + row * 6, cw, Text.literal("Accounts"), () -> open(new PotatoAccountsScreen(this)));
        button(width / 2 - 100, y + row * 7 + 6, 200, Text.literal("Done"), this::close);
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        renderBackground(ctx);
        drawLogo(ctx, width / 2, 10, 1.6f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Potato Client Settings  (Zoom key: C, Menu key: Right Shift)"), width / 2, 28, 0xFF9C8660);
        super.render(ctx, mx, my, delta);
    }

    @Override
    public void removed() {
        PotatoClient.config.save();
    }
}
