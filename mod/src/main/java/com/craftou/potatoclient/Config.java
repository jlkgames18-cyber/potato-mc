package com.craftou.potatoclient;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.fabricmc.loader.api.FabricLoader;

import java.nio.file.Files;
import java.nio.file.Path;

/** User-facing toggles, saved to config/potatoclient.json. */
public class Config {
    public boolean customMenus = true;
    public boolean showFps = true;
    public boolean showPing = true;
    public boolean showCps = true;
    public boolean showArmor = true;
    public boolean zoomEnabled = true;
    public boolean zoomToggleMode = false;
    public float zoomLevel = 4.0f;
    public boolean fullbright = false;
    public boolean toggleSprint = false;
    public boolean customCrosshair = false;
    public int crosshairStyle = 0;
    public int crosshairColor = 0;

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    private static Path file() {
        return FabricLoader.getInstance().getConfigDir().resolve("potatoclient.json");
    }

    public static Config load() {
        try {
            Path f = file();
            if (Files.exists(f)) {
                Config c = GSON.fromJson(Files.readString(f), Config.class);
                if (c != null) return c;
            }
        } catch (Exception e) {
            PotatoClient.LOGGER.warn("Could not read config, using defaults", e);
        }
        return new Config();
    }

    public void save() {
        try {
            Files.writeString(file(), GSON.toJson(this));
        } catch (Exception e) {
            PotatoClient.LOGGER.warn("Could not save config", e);
        }
    }
}
