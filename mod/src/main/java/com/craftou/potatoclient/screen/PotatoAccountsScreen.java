package com.craftou.potatoclient.screen;

import com.craftou.potatoclient.Accounts;
import com.craftou.potatoclient.PotatoClient;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.widget.TextFieldWidget;
import net.minecraft.client.util.Session;
import net.minecraft.text.Text;
import net.minecraft.util.Formatting;

/** Multi-offline account switcher; shares accounts.json with the launcher. */
public class PotatoAccountsScreen extends PotatoScreen {
    private static final int PER_PAGE = 5;
    private int page = 0;
    private TextFieldWidget field;
    private String status = "";
    private boolean locked;

    public PotatoAccountsScreen(Screen parent) {
        super("Accounts", parent);
    }

    @Override
    protected void init() {
        MinecraftClient mc = MinecraftClient.getInstance();
        locked = mc.getSession().getAccountType() == Session.AccountType.MSA;
        Accounts a = Accounts.load();
        String cur = mc.getSession().getUsername();
        int x = width / 2 - 100, y = Math.max(52, height / 2 - 78);
        int pages = Math.max(1, (a.accounts.size() + PER_PAGE - 1) / PER_PAGE);
        page = Math.min(page, pages - 1);
        for (int i = 0; i < PER_PAGE; i++) {
            int idx = page * PER_PAGE + i;
            if (idx >= a.accounts.size()) break;
            String name = a.accounts.get(idx).name;
            boolean active = name.equalsIgnoreCase(cur);
            var b = button(x, y + i * 22, 176, Text.literal(name + (active ? "   (active)" : "")), () -> {
                if (PotatoClient.switchAccount(name)) {
                    status = "Switched to " + name + ". Rejoin a world or server to use it.";
                } else {
                    status = "Could not switch account.";
                }
                rebuild();
            });
            b.active = !locked && !active;
            var d = button(x + 180, y + i * 22, 20, Text.literal("X").formatted(Formatting.RED), () -> {
                Accounts acc = Accounts.load();
                acc.remove(name);
                acc.save();
                rebuild();
            });
            d.active = !active;
        }
        int py = y + PER_PAGE * 22 + 2;
        button(x, py, 20, Text.literal("<"), () -> {
            page = Math.max(0, page - 1);
            rebuild();
        });
        button(x + 180, py, 20, Text.literal(">"), () -> {
            page = Math.min(pages - 1, page + 1);
            rebuild();
        });
        field = new TextFieldWidget(textRenderer, x, py + 26, 130, 20, Text.literal("Name"));
        field.setMaxLength(16);
        field.setPlaceholder(Text.literal("New offline name"));
        addDrawableChild(field);
        button(x + 134, py + 26, 66, Text.literal("Add"), () -> {
            Accounts acc = Accounts.load();
            String n = field.getText().trim();
            if (acc.add(n)) {
                acc.save();
                status = "Added " + n;
                rebuild();
            } else {
                status = "Invalid or duplicate name (1-16 letters, digits, _).";
            }
        });
        button(x, py + 50, 200, Text.literal("Done"), this::close);
    }

    private void rebuild() {
        clearAndInit();
    }

    @Override
    public void render(DrawContext ctx, int mx, int my, float delta) {
        renderBackground(ctx);
        drawLogo(ctx, width / 2, 10, 1.6f);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Offline Accounts"), width / 2, 30, CREAM);
        if (locked) {
            ctx.drawCenteredTextWithShadow(textRenderer, Text.literal("Microsoft session active: switching is disabled."), width / 2, 41, 0xFFFF7777);
        }
        super.render(ctx, mx, my, delta);
        ctx.drawCenteredTextWithShadow(textRenderer, Text.literal(status), width / 2, height - 14, 0xFF9C8660);
    }
}
