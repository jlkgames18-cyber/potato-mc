//! Live integration tests (real network). Run: cargo test -p potatomc-core --test live -- --test-threads=1 --nocapture
use potatomc_core::http::noop_progress;
use potatomc_core::loaders;
use potatomc_core::paths::Paths;
use potatomc_core::version::LaunchParams;
use potatomc_core::{auth, jvm, Core};
use std::path::PathBuf;

fn core() -> Core {
    Core::new(Paths::at(std::env::var("PMC_TEST_ROOT").unwrap_or_else(|_| "/tmp/pmc-test".into())))
}

#[tokio::test]
async fn mojang_manifest_range() {
    let c = core();
    let v = c.ctx.versions.list_versions(false).await.unwrap();
    assert!(v.iter().any(|x| x.id == "1.8.9"), "1.8.9 must be offered");
    assert!(v.iter().any(|x| x.id == "1.21.1"));
    assert!(!v.iter().any(|x| x.id == "1.7.10"), "pre-1.8.9 filtered");
    println!("{} releases, newest {}", v.len(), v[0].id);
}

#[tokio::test]
async fn loader_version_lookup() {
    let c = core();
    for (id, mc) in [("fabric", "1.20.1"), ("forge", "1.20.1"), ("neoforge", "1.21.1"), ("forge", "1.8.9")] {
        let a = loaders::require(id).unwrap();
        let v = a.loader_versions(&c.ctx, mc).await.unwrap();
        println!("{id} {mc}: {} versions, first {:?}", v.len(), v.first());
        assert!(!v.is_empty(), "{id} {mc}");
    }
}

#[tokio::test]
async fn vanilla_189_install_and_command() {
    let c = core();
    let p = noop_progress();
    let id = loaders::require("vanilla").unwrap().install(&c.ctx, "1.8.9", None, &p).await.unwrap();
    assert_eq!(id, "1.8.9");
    assert_eq!(c.ctx.versions.required_java(&id).unwrap(), 8);
    let spec = c
        .ctx
        .versions
        .build_launch(
            &id,
            &LaunchParams {
                session: auth::offline_session("Steve").unwrap(),
                java: PathBuf::from("java"),
                jvm_flags: vec!["-Xmx1G".into()],
                game_dir: c.paths.instance("vanilla", "1.8.9"),
                game_args: vec![],
            },
        )
        .unwrap();
    let joined = spec.args.join(" ");
    println!("{joined}");
    assert!(joined.contains("net.minecraft.client.main.Main"));
    assert!(joined.contains("--username Steve"));
    assert!(joined.contains("-Xmx1G"));
    assert!(!joined.contains("${"), "unresolved placeholder");
    assert!(joined.contains("1.8.9.jar"));
}

#[tokio::test]
async fn fabric_install_and_fps_pack() {
    let c = core();
    let p = noop_progress();
    let id = loaders::require("fabric").unwrap().install(&c.ctx, "1.20.1", None, &p).await.unwrap();
    assert!(id.starts_with("fabric-loader-") && id.ends_with("1.20.1"), "{id}");
    let m = c.ctx.versions.load_merged(&id).unwrap();
    assert_eq!(m["mainClass"], "net.fabricmc.loader.impl.launch.knot.KnotClient");
    assert_eq!(c.ctx.versions.required_java(&id).unwrap(), 17);
    let spec = c
        .ctx
        .versions
        .build_launch(
            &id,
            &LaunchParams {
                session: auth::offline_session("Alex_1").unwrap(),
                java: PathBuf::from("java"),
                jvm_flags: vec![],
                game_dir: c.paths.instance("fabric", "1.20.1"),
                game_args: vec![],
            },
        )
        .unwrap();
    let joined = spec.args.join(" ");
    assert!(joined.contains("fabric-loader"), "fabric libs in classpath");
    assert!(joined.contains("KnotClient"));
    assert!(!joined.contains("${"), "unresolved placeholder: {joined}");

    // FPS pack (real Modrinth)
    let dir = c.paths.mods_dir("fabric", "1.20.1");
    let _ = std::fs::remove_dir_all(&dir);
    let res = c.mods.install_fps_pack(&dir, "1.20.1", "fabric", &p).await.unwrap();
    for r in &res {
        println!("{}: {} {}", r.slug, r.status, r.detail);
    }
    assert!(res.iter().filter(|r| r.status == "installed").count() >= 5, "most FPS mods must install");
    let list = c.mods.list(&dir).unwrap();
    assert!(list.iter().any(|m| m.name.to_lowercase().contains("sodium")));
    assert!(list.iter().all(|m| m.loader.as_deref() == Some("fabric")), "auto-detect loader");
    // toggle + remove
    let f = list[0].file_name.clone();
    let off = c.mods.toggle(&dir, &f).unwrap();
    assert!(off.ends_with(".disabled"));
    assert!(!c.mods.list(&dir).unwrap().iter().find(|m| m.file_name == off).unwrap().enabled);
    c.mods.remove(&dir, &off).unwrap();
    assert!(c.mods.remove(&dir, "../x.jar").is_err());
    // updates check works against the API
    let ups = c.mods.check_updates(&dir, "1.20.1", "fabric").await.unwrap();
    println!("updates available: {}", ups.len());
    // search
    let hits = c.mods.search("sodium", "1.20.1", "fabric", 5).await.unwrap();
    assert!(!hits.is_empty());
}

#[tokio::test]
async fn java_download_and_unpack_windows_zip() {
    let c = core();
    let root = c.paths.runtime();
    let _ = std::fs::remove_dir_all(root.join("java-17"));
    let bin = c.ctx.java.ensure_for_os("windows", 16, &noop_progress()).await.unwrap(); // 16 -> Temurin 17
    println!("{}", bin.display());
    assert!(bin.ends_with("bin/java.exe"));
    assert!(std::fs::metadata(&bin).unwrap().len() > 10_000);
}

#[test]
fn tuner_profiles() {
    let hw = |ram, cores| jvm::Hardware { total_ram_mb: ram, available_ram_mb: ram * 6 / 10, cpu_cores: cores, cpu_name: "x".into(), gpu: None };
    let low = jvm::tune(&hw(4096, 4), 21, 0, "");
    assert_eq!(low.gc, "ZGC");
    let dual = jvm::tune(&hw(4096, 2), 17, 0, "");
    assert_eq!(dual.gc, "Serial");
    let mid = jvm::tune(&hw(8192, 8), 17, 0, "");
    assert_eq!(mid.gc, "G1");
    assert!(mid.flags.iter().any(|f| f == "-XX:+UseG1GC"));
    let old = jvm::tune(&hw(4096, 4), 8, 0, "");
    assert_eq!(old.gc, "G1", "no ZGC on Java 8");
    let custom = jvm::tune(&hw(8192, 8), 17, 3000, "-XX:+UseParallelGC");
    assert_eq!(custom.xmx_mb, 3000);
    assert!(custom.flags.contains(&"-XX:+UseParallelGC".to_string()));
    assert!(!custom.flags.iter().any(|f| f.contains("G1")));
}

#[test]
fn offline_uuid_matches_vanilla() {
    // well-known: OfflinePlayer:Notch
    assert_eq!(auth::offline_uuid("Notch"), "b50ad385829d3141a2167e7d7539ba7f");
    assert!(auth::offline_session("bad name!").is_err());
}
