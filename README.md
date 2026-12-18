# PotatoMc Launcher 0.2.0

Project owner: Craftou

- `core/` Rust launcher core (auth, accounts, Java detection, mods, loaders, i18n: AR EN FR ES DE)
- `src-tauri/` Tauri 2 shell and commands
- `ui/` frontend (vanilla JS, Three.js skin viewer, no build step)
- `mod/` Potato Client, a Fabric 1.20.1 mod (Gradle + Loom). Build: `gradle build`, then copy `build/libs/potato-client-1.0.0.jar` to `core/assets/potato-client.jar`
- `installer/PotatoMc.nsi` NSIS installer, `landing/index.html` download page

Build (Linux cross-compile): `cargo build --release --target x86_64-pc-windows-gnu -p potatomc`, then
`makensis -DEXE=<potatomc.exe> -DLOADER=<WebView2Loader.dll> installer/PotatoMc.nsi`.
