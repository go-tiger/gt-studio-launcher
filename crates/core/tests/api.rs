mod common;

use std::fs;

use common::TestServer;
use gt_core::api::Api;
use gt_core::layout::Layout;

const MANIFEST: &str = r#"{"formatVersion":1,"revision":3,"publishedAt":"2026-12-31T00:00:00.000Z",
"server":{"slug":"cafe","name":"카페","description":"설명","notice":null,"iconUrl":null,"backgroundUrl":null,"address":"mc.example.com:25565","discordUrl":null,"homepageUrl":null},
"game":{"minecraftVersion":"26.3","loader":{"type":"fabric","version":"0.20.1"}},
"memory":{"minMb":null,"maxMb":null},"managedDirs":["mods"],"files":[]}"#;

const LIST: &str = r#"[{"server":{"slug":"cafe","name":"카페","description":null,"notice":null,"iconUrl":null,"backgroundUrl":null,"address":null,"discordUrl":null,"homepageUrl":null},
"game":{"minecraftVersion":"26.3","loader":{"type":"fabric","version":"0.20.1"}},"revision":3,"publishedAt":"2026-12-31T00:00:00.000Z"}]"#;

fn temp_root(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("gt-api-test-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root
}

fn server() -> TestServer {
    TestServer::start(vec![
        ("/launcher/servers", LIST.as_bytes().to_vec()),
        (
            "/launcher/servers/cafe/manifest",
            MANIFEST.as_bytes().to_vec(),
        ),
    ])
}

#[test]
fn fetches_list_and_manifest() {
    let server = server();
    let root = temp_root("fetch");
    let api = Api::new(&Layout::new(&root), &server.base);

    let list = api.list_servers().unwrap();
    assert!(!list.from_cache);
    assert_eq!(list.value[0].server.slug, "cafe");
    assert_eq!(list.value[0].revision, 3);

    let manifest = api.manifest("cafe").unwrap();
    assert!(!manifest.from_cache);
    assert_eq!(manifest.value.revision, 3);
    assert_eq!(server.total_hits(), 2);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn falls_back_to_cache_when_offline() {
    let server = server();
    let root = temp_root("offline");
    let layout = Layout::new(&root);
    Api::new(&layout, &server.base).manifest("cafe").unwrap();
    Api::new(&layout, &server.base).list_servers().unwrap();

    let offline = Api::new(&layout, "http://127.0.0.1:1");
    let manifest = offline.manifest("cafe").unwrap();
    assert!(manifest.from_cache);
    assert_eq!(manifest.value.server.slug, "cafe");
    assert!(offline.list_servers().unwrap().from_cache);
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn missing_server_without_cache_is_an_error() {
    let server = server();
    let root = temp_root("missing");
    let api = Api::new(&Layout::new(&root), &server.base);
    assert!(api.manifest("nope").is_err());
    assert!(api.manifest("../x").is_err());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn bad_cached_json_is_not_used_silently() {
    let root = temp_root("badjson");
    let layout = Layout::new(&root);
    fs::create_dir_all(root.join("cache")).unwrap();
    fs::write(root.join("cache/manifest-cafe.json"), "not json").unwrap();
    let offline = Api::new(&layout, "http://127.0.0.1:1");
    assert!(offline.manifest("cafe").is_err());
    fs::remove_dir_all(&root).unwrap();
}
