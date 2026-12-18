package com.craftou.potatoclient;

import com.craftou.potatoclient.mixin.MinecraftClientAccessor;
import com.craftou.potatoclient.screen.PotatoOptionsScreen;
import com.craftou.potatoclient.screen.PotatoPauseScreen;
import com.craftou.potatoclient.screen.PotatoSettingsScreen;
import com.craftou.potatoclient.screen.PotatoSplashScreen;
import com.craftou.potatoclient.screen.PotatoTitleScreen;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keybinding.v1.KeyBindingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.HudRenderCallback;
import net.minecraft.client.MinecraftClient;
import net.minecraft.client.gui.DrawContext;
import net.minecraft.client.gui.screen.GameMenuScreen;
import net.minecraft.client.gui.screen.Screen;
import net.minecraft.client.gui.screen.TitleScreen;
import net.minecraft.client.gui.screen.option.OptionsScreen;
import net.minecraft.client.option.KeyBinding;
import net.minecraft.client.util.InputUtil;
import net.minecraft.client.util.Session;
import net.minecraft.entity.effect.StatusEffectInstance;
import net.minecraft.entity.effect.StatusEffects;
import net.minecraft.client.network.ClientPlayerEntity;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;

import java.util.Optional;

public class PotatoClient implements ClientModInitializer {
    public static final Logger LOGGER = LoggerFactory.getLogger("PotatoClient");
    public static final String VERSION = "1.0.0";
    public static Config config = new Config();
    public static volatile float zoomFactor = 1.0f;
    public static boolean vanillaOptionsOnce = false;
    public static boolean splashShown = false;
    public static final int[] CROSSHAIR_COLORS = {0xFFFFFFFF, 0xFF55FF55, 0xFFFF5555, 0xFF55FFFF, 0xFFFFD34D, 0xFFFF77FF};
    public static final String[] CROSSHAIR_COLOR_NAMES = {"White", "Green", "Red", "Cyan", "Gold", "Pink"};
    public static final String[] CROSSHAIR_STYLES = {"Cross", "Dot", "Gap Cross", "Square"};

    private static KeyBinding zoomKey;
    private static KeyBinding settingsKey;
    private static boolean zoomToggled = false;
    private static boolean appliedNightVision = false;
    private static boolean skinInit = false;

    @Override
    public void onInitializeClient() {
        config = Config.load();
        zoomKey = KeyBindingHelper.registerKeyBinding(new KeyBinding("key.potatoclient.zoom", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_C, "category.potatoclient"));
        settingsKey = KeyBindingHelper.registerKeyBinding(new KeyBinding("key.potatoclient.settings", InputUtil.Type.KEYSYM, GLFW.GLFW_KEY_RIGHT_SHIFT, "category.potatoclient"));
        ClientTickEvents.END_CLIENT_TICK.register(PotatoClient::tick);
        HudRenderCallback.EVENT.register(Hud::render);
        LOGGER.info("Potato Client {} loaded (PotatoMc by Craftou)", VERSION);
    }

    /** Called for every Screen the game is about to show. */
    public static Screen replaceScreen(Screen s) {
        if (s == null || !config.customMenus) return s;
        MinecraftClient mc = MinecraftClient.getInstance();
        Class<?> c = s.getClass();
        if (c == TitleScreen.class) {
            if (!splashShown) {
                splashShown = true;
                return new PotatoSplashScreen();
            }
            return new PotatoTitleScreen();
        }
        if (c == GameMenuScreen.class) {
            return new PotatoPauseScreen();
        }
        if (c == OptionsScreen.class) {
            if (vanillaOptionsOnce) {
                vanillaOptionsOnce = false;
                return s;
            }
            return new PotatoOptionsScreen(mc.currentScreen);
        }
        return s;
    }

    private static void tick(MinecraftClient mc) {
        if (!skinInit) {
            skinInit = true;
            Accounts a = Accounts.load();
            Accounts.Account acc = a.get(mc.getSession().getUsername());
            SkinManager.load(mc.getSession().getUsername(), acc != null && acc.slim);
        }
        while (settingsKey.wasPressed()) {
            if (mc.currentScreen == null) mc.setScreen(new PotatoSettingsScreen(null));
        }

        // zoom
        boolean want = false;
        if (config.zoomEnabled && mc.currentScreen == null) {
            if (config.zoomToggleMode) {
                while (zoomKey.wasPressed()) zoomToggled = !zoomToggled;
                want = zoomToggled;
            } else {
                zoomToggled = false;
                want = zoomKey.isPressed();
            }
        } else {
            while (zoomKey.wasPressed()) { }
            if (mc.currentScreen != null && config.zoomToggleMode) zoomToggled = false;
        }
        float target = want ? Math.max(1.1f, config.zoomLevel) : 1.0f;
        zoomFactor += (target - zoomFactor) * 0.35f;
        if (Math.abs(zoomFactor - target) < 0.01f) zoomFactor = target;

        ClientPlayerEntity p = mc.player;
        if (p == null) {
            appliedNightVision = false;
            return;
        }
        // fullbright through a hidden, client-side night vision effect
        if (config.fullbright) {
            StatusEffectInstance cur = p.getStatusEffect(StatusEffects.NIGHT_VISION);
            if (cur == null || cur.getDuration() < 2000) {
                p.addStatusEffect(new StatusEffectInstance(StatusEffects.NIGHT_VISION, 100000, 0, false, false, false));
                appliedNightVision = true;
            }
        } else if (appliedNightVision) {
            p.removeStatusEffect(StatusEffects.NIGHT_VISION);
            appliedNightVision = false;
        }
        // toggle sprint
        if (config.toggleSprint && mc.currentScreen == null && p.input != null && p.input.movementForward > 0.8f
                && !p.isSneaking() && !p.horizontalCollision && !p.isUsingItem() && p.getHungerManager().getFoodLevel() > 6) {
            p.setSprinting(true);
        }
    }

    public static void drawCrosshair(DrawContext ctx) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (!mc.options.getPerspective().isFirstPerson()) return;
        int cx = ctx.getScaledWindowWidth() / 2;
        int cy = ctx.getScaledWindowHeight() / 2;
        int col = CROSSHAIR_COLORS[Math.floorMod(config.crosshairColor, CROSSHAIR_COLORS.length)];
        switch (config.crosshairStyle) {
            case 1 -> ctx.fill(cx - 1, cy - 1, cx + 2, cy + 2, col);
            case 2 -> {
                ctx.fill(cx - 8, cy, cx - 3, cy + 1, col);
                ctx.fill(cx + 3, cy, cx + 8, cy + 1, col);
                ctx.fill(cx, cy - 8, cx + 1, cy - 3, col);
                ctx.fill(cx, cy + 3, cx + 1, cy + 8, col);
            }
            case 3 -> {
                ctx.fill(cx - 5, cy - 5, cx + 6, cy - 4, col);
                ctx.fill(cx - 5, cy + 5, cx + 6, cy + 6, col);
                ctx.fill(cx - 5, cy - 4, cx - 4, cy + 5, col);
                ctx.fill(cx + 5, cy - 4, cx + 6, cy + 5, col);
            }
            default -> {
                ctx.fill(cx - 6, cy, cx + 7, cy + 1, col);
                ctx.fill(cx, cy - 6, cx + 1, cy + 7, col);
            }
        }
    }

    /** Switch the in-game session to another offline account (takes effect for new connections). */
    public static boolean switchAccount(String name) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (mc.getSession().getAccountType() == Session.AccountType.MSA) return false;
        Accounts a = Accounts.load();
        Accounts.Account acc = a.get(name);
        if (acc == null) return false;
        Session s = new Session(acc.name, Accounts.offlineUuid(acc.name).toString(), "0", Optional.empty(), Optional.empty(), Session.AccountType.LEGACY);
        ((MinecraftClientAccessor) mc).potato$setSession(s);
        a.active = acc.name;
        a.save();
        SkinManager.load(acc.name, acc.slim);
        return true;
    }
}
