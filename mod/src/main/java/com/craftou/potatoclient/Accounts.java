package com.craftou.potatoclient;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.fabricmc.loader.api.FabricLoader;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

/** Offline accounts shared with the PotatoMc launcher (accounts.json). */
public class Accounts {
    public static class Account {
        public String name = "";
        public boolean slim = false;
    }

    public String active = "";
    public List<Account> accounts = new ArrayList<>();

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();

    public static Path file() {
        String p = System.getProperty("potatomc.accounts");
        if (p != null && !p.isBlank()) return Path.of(p);
        return FabricLoader.getInstance().getConfigDir().resolve("potatoclient-accounts.json");
    }

    public static Accounts load() {
        try {
            Path f = file();
            if (Files.exists(f)) {
                Accounts a = GSON.fromJson(Files.readString(f), Accounts.class);
                if (a != null) {
                    if (a.accounts == null) a.accounts = new ArrayList<>();
                    if (a.active == null) a.active = "";
                    return a;
                }
            }
        } catch (Exception e) {
            PotatoClient.LOGGER.warn("Could not read accounts", e);
        }
        return new Accounts();
    }

    public void save() {
        try {
            Path f = file();
            if (f.getParent() != null) Files.createDirectories(f.getParent());
            Files.writeString(f, GSON.toJson(this));
        } catch (Exception e) {
            PotatoClient.LOGGER.warn("Could not save accounts", e);
        }
    }

    public static boolean validName(String n) {
        return n != null && n.length() >= 1 && n.length() <= 16 && n.matches("[A-Za-z0-9_]+");
    }

    public boolean has(String name) {
        return accounts.stream().anyMatch(a -> a.name.equalsIgnoreCase(name));
    }

    public Account get(String name) {
        return accounts.stream().filter(a -> a.name.equalsIgnoreCase(name)).findFirst().orElse(null);
    }

    public boolean add(String name) {
        if (!validName(name) || has(name)) return false;
        Account a = new Account();
        a.name = name;
        accounts.add(a);
        if (active.isEmpty()) active = name;
        return true;
    }

    public void remove(String name) {
        accounts.removeIf(a -> a.name.equalsIgnoreCase(name));
        if (active.equalsIgnoreCase(name)) active = accounts.isEmpty() ? "" : accounts.get(0).name;
    }

    /** Same algorithm vanilla servers use for offline players. */
    public static UUID offlineUuid(String name) {
        return UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes(StandardCharsets.UTF_8));
    }
}
