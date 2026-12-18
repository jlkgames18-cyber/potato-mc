package com.craftou.potatoclient;

import net.minecraft.client.MinecraftClient;
import net.minecraft.client.network.AbstractClientPlayerEntity;
import net.minecraft.client.texture.NativeImage;
import net.minecraft.client.texture.NativeImageBackedTexture;
import net.minecraft.util.Identifier;

import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;

/** Applies the skin chosen in the launcher (skins/NAME.png) to the local player. */
public class SkinManager {
    public static Identifier texture = null;
    public static boolean slim = false;
    private static String loadedFor = "";

    public static boolean isLocal(AbstractClientPlayerEntity p) {
        if (texture == null) return false;
        MinecraftClient mc = MinecraftClient.getInstance();
        return mc.getSession() != null && p.getGameProfile().getName().equals(mc.getSession().getUsername());
    }

    public static void load(String name, boolean isSlim) {
        MinecraftClient mc = MinecraftClient.getInstance();
        if (name == null || name.isEmpty()) return;
        String dir = System.getProperty("potatomc.skins");
        if (dir == null || dir.isBlank()) return;
        Path file = Path.of(dir).resolve(name + ".png");
        if (loadedFor.equals(name + "|" + isSlim) && texture != null) return;
        if (!Files.exists(file)) {
            if (texture != null) {
                mc.getTextureManager().destroyTexture(texture);
                texture = null;
            }
            loadedFor = "";
            return;
        }
        try (InputStream in = Files.newInputStream(file)) {
            NativeImage img = NativeImage.read(in);
            if (img.getWidth() != 64 || img.getHeight() != 64) {
                img.close();
                PotatoClient.LOGGER.warn("Skin must be 64x64: {}", file);
                return;
            }
            Identifier id = new Identifier("potatoclient", "skin/" + name.toLowerCase() + "_" + System.nanoTime());
            Identifier old = texture;
            mc.getTextureManager().registerTexture(id, new NativeImageBackedTexture(img));
            texture = id;
            slim = isSlim;
            loadedFor = name + "|" + isSlim;
            if (old != null) mc.getTextureManager().destroyTexture(old);
        } catch (Exception e) {
            PotatoClient.LOGGER.warn("Could not load skin", e);
        }
    }
}
