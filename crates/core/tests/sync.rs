use std::fs;
use std::path::{Path, PathBuf};

mod common;

use common::TestServer;
use gt_core::error::Error;
use gt_core::hash::to_hex;
use gt_core::layout::Layout;
use gt_core::manifest::Manifest;
use gt_core::sync::{SyncOptions, SyncReport, sync};
use sha1::{Digest, Sha1};

struct Item {
    path: &'static str,
    store: &'static str,
    body: Vec<u8>,
    requirement: &'static str,
    overwrite: &'static str,
}

fn item(path: &'static str, store: &'static str, body: &str) -> Item {
    Item {
        path,
        store,
        body: body.as_bytes().to_vec(),
        requirement: "required",
        overwrite: "always",
    }
}

fn sha1_hex(bytes: &[u8]) -> String {
    to_hex(&Sha1::digest(bytes))
}

fn manifest(server: &TestServer, slug: &str, revision: u32, items: &[Item]) -> Manifest {
    let files: Vec<String> = items
        .iter()
        .map(|i| {
            format!(
                r#"{{"path":"{}","storePath":"{}","fileName":"f","size":{},"sha1":"{}","url":"{}/{}","requirement":"{}","overwrite":"{}"}}"#,
                i.path,
                i.store,
                i.body.len(),
                sha1_hex(&i.body),
                server.base,
                sha1_hex(&i.body),
                i.requirement,
                i.overwrite
            )
        })
        .collect();
    let json = format!(
        r#"{{"formatVersion":1,"revision":{revision},"publishedAt":"2026-12-31T00:00:00.000Z",
"server":{{"slug":"{slug}","name":"t","description":null,"notice":null,"iconUrl":null,"backgroundUrl":null,"address":null,"discordUrl":null,"homepageUrl":null}},
"game":{{"minecraftVersion":"26.3","loader":{{"type":"fabric","version":"0.20.1"}}}},
"memory":{{"minMb":null,"maxMb":null}},"managedDirs":["mods"],"files":[{}]}}"#,
        files.join(",")
    );
    Manifest::parse(&json).unwrap()
}

fn serve(items: &[&Item]) -> TestServer {
    TestServer::start(
        items
            .iter()
            .map(|i| {
                (
                    Box::leak(format!("/{}", sha1_hex(&i.body)).into_boxed_str()) as &str,
                    i.body.clone(),
                )
            })
            .collect(),
    )
}

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("gt-core-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn run(layout: &Layout, manifest: &Manifest, options: &SyncOptions) -> SyncReport {
    sync(layout, manifest, options, |_| {}).unwrap()
}

fn files_under(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
        let Ok(read) = fs::read_dir(dir) else { return };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            if entry.file_type().unwrap().is_dir() {
                if name != ".tmp" {
                    walk(&entry.path(), &rel, out);
                }
            } else {
                out.push(rel);
            }
        }
    }
    walk(dir, "", &mut out);
    out.sort();
    out
}

#[test]
fn first_sync_downloads_and_places() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let b = item("mods/b.jar", "mods/b/b.jar", "mod-b-content");
    let mut cfg = item("config/x.toml", "uploads/cfg/x.toml", "key=1\n");
    cfg.overwrite = "once";
    let server = serve(&[&a, &b, &cfg]);
    let root = temp_root("first");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a, b, cfg]);

    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.downloaded, 3);
    assert_eq!(report.linked, 2);
    assert_eq!(report.copied, 1);
    let game = layout.game_dir("srv-a").unwrap();
    assert_eq!(fs::read(game.join("mods/a.jar")).unwrap(), b"mod-a-content");
    assert_eq!(fs::read(game.join("config/x.toml")).unwrap(), b"key=1\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let store = layout.store_file("mods/a/a.jar").unwrap();
        assert_eq!(
            fs::metadata(&store).unwrap().ino(),
            fs::metadata(game.join("mods/a.jar")).unwrap().ino()
        );
        let cfg_store = layout.store_file("uploads/cfg/x.toml").unwrap();
        assert_ne!(
            fs::metadata(&cfg_store).unwrap().ino(),
            fs::metadata(game.join("config/x.toml")).unwrap().ino()
        );
    }
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn second_sync_downloads_nothing() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = serve(&[&a]);
    let root = temp_root("second");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a]);

    run(&layout, &m, &SyncOptions::default());
    let hits = server.total_hits();
    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.downloaded, 0);
    assert_eq!(report.kept, 1);
    assert_eq!(server.total_hits(), hits);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn recheck_finds_a_corrupted_file_that_the_hash_cache_trusts() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = serve(&[&a]);
    let root = temp_root("recheck");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a]);

    run(&layout, &m, &SyncOptions::default());
    let game_file = layout.game_dir("srv-a").unwrap().join("mods/a.jar");
    let modified = fs::metadata(&game_file).unwrap().modified().unwrap();
    fs::write(&game_file, "XXX-a-content").unwrap();
    let file = fs::OpenOptions::new().write(true).open(&game_file).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);

    let trusting = run(&layout, &m, &SyncOptions::default());
    assert_eq!(trusting.downloaded, 0);
    assert_eq!(fs::read_to_string(&game_file).unwrap(), "XXX-a-content");

    let options = SyncOptions {
        recheck: true,
        ..SyncOptions::default()
    };
    let report = run(&layout, &m, &options);
    assert!(report.downloaded + report.repaired_store >= 1, "{report:?}");
    assert_eq!(fs::read_to_string(&game_file).unwrap(), "mod-a-content");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn recheck_reports_files_that_were_deleted_from_the_game_folder() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let b = item("mods/b.jar", "mods/b/b.jar", "mod-b-content");
    let server = serve(&[&a, &b]);
    let root = temp_root("deleted");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a, b]);

    run(&layout, &m, &SyncOptions::default());
    let game = layout.game_dir("srv-a").unwrap();
    fs::remove_file(game.join("mods/a.jar")).unwrap();
    fs::remove_file(game.join("mods/b.jar")).unwrap();

    let options = SyncOptions {
        recheck: true,
        ..SyncOptions::default()
    };
    let report = run(&layout, &m, &options);
    assert_eq!(report.linked + report.copied, 2, "{report:?}");
    assert!(game.join("mods/a.jar").is_file());
    assert!(game.join("mods/b.jar").is_file());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn reset_removes_managed_folders_but_keeps_everything_else() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = serve(&[&a]);
    let root = temp_root("reset");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a]);

    run(&layout, &m, &SyncOptions::default());
    let game = layout.game_dir("srv-a").unwrap();
    fs::write(game.join("mods/extra.jar"), "user").unwrap();
    fs::create_dir_all(game.join("saves/world")).unwrap();
    fs::write(game.join("saves/world/level.dat"), "world").unwrap();
    fs::create_dir_all(game.join("screenshots")).unwrap();
    fs::write(game.join("screenshots/a.png"), "img").unwrap();

    let removed = gt_core::sync::reset_managed_dirs(&layout, &m).unwrap();
    assert_eq!(removed, 1);
    assert!(!game.join("mods").exists());
    assert_eq!(
        fs::read_to_string(game.join("saves/world/level.dat")).unwrap(),
        "world"
    );
    assert!(game.join("screenshots/a.png").is_file());

    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.linked + report.copied, 1, "{report:?}");
    assert!(game.join("mods/a.jar").is_file());
    assert!(!game.join("mods/extra.jar").exists());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn two_servers_share_one_store_copy() {
    let shared = item("mods/shared.jar", "mods/shared/shared.jar", "shared-mod");
    let only_b = item("mods/b.jar", "mods/b/b.jar", "only-b");
    let server = serve(&[&shared, &only_b]);
    let root = temp_root("shared");
    let layout = Layout::new(&root);
    let ma = manifest(
        &server,
        "srv-a",
        1,
        &[item(
            "mods/shared.jar",
            "mods/shared/shared.jar",
            "shared-mod",
        )],
    );
    let mb = manifest(
        &server,
        "srv-b",
        1,
        &[
            item("mods/shared.jar", "mods/shared/shared.jar", "shared-mod"),
            item("mods/b.jar", "mods/b/b.jar", "only-b"),
        ],
    );

    let ra = run(&layout, &ma, &SyncOptions::default());
    assert_eq!(ra.downloaded, 1);
    let rb = run(&layout, &mb, &SyncOptions::default());
    assert_eq!(rb.downloaded, 1);
    assert_eq!(
        files_under(&layout.store_dir()),
        vec!["mods/b/b.jar", "mods/shared/shared.jar"]
    );
    assert!(
        layout
            .game_dir("srv-a")
            .unwrap()
            .join("mods/shared.jar")
            .exists()
    );
    assert!(
        layout
            .game_dir("srv-b")
            .unwrap()
            .join("mods/shared.jar")
            .exists()
    );
    fs::remove_dir_all(&root).unwrap();
}

fn bump_mtime(path: &std::path::Path) {
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(10))
        .unwrap();
}

#[test]
fn corrupted_store_file_of_another_size_is_repaired_without_touching_mtime() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = serve(&[&a]);
    let root = temp_root("repair-size");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a]);

    run(&layout, &m, &SyncOptions::default());
    let store = layout.store_file("mods/a/a.jar").unwrap();
    fs::write(&store, b"short").unwrap();
    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.repaired_store, 1);
    assert_eq!(fs::read(&store).unwrap(), b"mod-a-content");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn corrupted_store_file_is_repaired() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = serve(&[&a]);
    let root = temp_root("repair");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[a]);

    run(&layout, &m, &SyncOptions::default());
    let store = layout.store_file("mods/a/a.jar").unwrap();
    fs::write(&store, b"XXXXXXXXXXXXX").unwrap();
    bump_mtime(&store);
    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.repaired_store, 1);
    assert_eq!(report.downloaded, 1);
    assert_eq!(fs::read(&store).unwrap(), b"mod-a-content");
    let game_file = layout.game_dir("srv-a").unwrap().join("mods/a.jar");
    assert_eq!(fs::read(game_file).unwrap(), b"mod-a-content");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn removed_mod_disappears_and_outside_files_survive() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let b = item("mods/b.jar", "mods/b/b.jar", "mod-b-content");
    let server = serve(&[&a, &b]);
    let root = temp_root("remove");
    let layout = Layout::new(&root);
    let m1 = manifest(
        &server,
        "srv-a",
        1,
        &[
            item("mods/a.jar", "mods/a/a.jar", "mod-a-content"),
            item("mods/b.jar", "mods/b/b.jar", "mod-b-content"),
        ],
    );
    let m2 = manifest(&server, "srv-a", 2, &[a]);

    run(&layout, &m1, &SyncOptions::default());
    let game = layout.game_dir("srv-a").unwrap();
    fs::create_dir_all(game.join("saves/world")).unwrap();
    fs::write(game.join("saves/world/level.dat"), b"world").unwrap();
    fs::write(game.join("options.txt"), b"opt").unwrap();
    fs::write(game.join("mods/extra.jar"), b"user-mod").unwrap();

    let report = run(&layout, &m2, &SyncOptions::default());
    let mut removed = report.removed.clone();
    removed.sort();
    assert_eq!(removed, vec!["mods/b.jar", "mods/extra.jar"]);
    assert!(!game.join("mods/b.jar").exists());
    assert!(game.join("mods/a.jar").exists());
    assert_eq!(
        fs::read(game.join("saves/world/level.dat")).unwrap(),
        b"world"
    );
    assert_eq!(fs::read(game.join("options.txt")).unwrap(), b"opt");
    assert!(layout.store_file("mods/b/b.jar").unwrap().exists());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn once_file_is_kept_but_always_file_is_restored() {
    let mut once = item("config/once.toml", "uploads/c/once.toml", "default=1\n");
    once.overwrite = "once";
    let always = item("config/always.toml", "uploads/c/always.toml", "locked=1\n");
    let server = serve(&[&once, &always]);
    let root = temp_root("once");
    let layout = Layout::new(&root);
    let mut once2 = item("config/once.toml", "uploads/c/once.toml", "default=1\n");
    once2.overwrite = "once";
    let m = manifest(
        &server,
        "srv-a",
        1,
        &[
            once2,
            item("config/always.toml", "uploads/c/always.toml", "locked=1\n"),
        ],
    );

    run(&layout, &m, &SyncOptions::default());
    let game = layout.game_dir("srv-a").unwrap();
    fs::write(game.join("config/once.toml"), b"default=99\n").unwrap();
    fs::write(game.join("config/always.toml"), b"locked=99\n").unwrap();
    run(&layout, &m, &SyncOptions::default());
    assert_eq!(
        fs::read(game.join("config/once.toml")).unwrap(),
        b"default=99\n"
    );
    assert_eq!(
        fs::read(game.join("config/always.toml")).unwrap(),
        b"locked=1\n"
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn optional_files_follow_options() {
    let req = item("mods/req.jar", "mods/req/req.jar", "required");
    let mut on = item("mods/on.jar", "mods/on/on.jar", "optional-on");
    on.requirement = "optional_on";
    let mut off = item("mods/off.jar", "mods/off/off.jar", "optional-off");
    off.requirement = "optional_off";
    let server = serve(&[&req, &on, &off]);
    let root = temp_root("optional");
    let layout = Layout::new(&root);
    let m = manifest(&server, "srv-a", 1, &[req, on, off]);
    let game = layout.game_dir("srv-a").unwrap();

    let report = run(&layout, &m, &SyncOptions::default());
    assert_eq!(report.skipped_optional, 1);
    assert!(game.join("mods/req.jar").exists());
    assert!(game.join("mods/on.jar").exists());
    assert!(!game.join("mods/off.jar").exists());

    let mut options = SyncOptions::default();
    options.optional.insert("mods/off.jar".into(), true);
    options.optional.insert("mods/on.jar".into(), false);
    let report = run(&layout, &m, &options);
    assert_eq!(report.removed, vec!["mods/on.jar"]);
    assert!(game.join("mods/off.jar").exists());
    assert!(!game.join("mods/on.jar").exists());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn bad_hash_from_server_fails_and_leaves_no_file() {
    let a = item("mods/a.jar", "mods/a/a.jar", "mod-a-content");
    let server = TestServer::start(vec![]);
    let _ = &server;
    let tampered = TestServer::start(vec![(
        Box::leak(format!("/{}", sha1_hex(&a.body)).into_boxed_str()),
        b"different-bytes".to_vec(),
    )]);
    let root = temp_root("badhash");
    let layout = Layout::new(&root);
    let m = manifest(&tampered, "srv-a", 1, &[a]);

    let result = sync(&layout, &m, &SyncOptions::default(), |_| {});
    assert!(matches!(result, Err(Error::Download(_))), "{result:?}");
    assert!(files_under(&layout.store_dir()).is_empty());
    assert!(
        !layout
            .game_dir("srv-a")
            .unwrap()
            .join("mods/a.jar")
            .exists()
    );
    assert!(
        fs::read_dir(layout.tmp_dir())
            .map(|d| d.count())
            .unwrap_or(0)
            == 0
    );
    fs::remove_dir_all(&root).unwrap();
}
