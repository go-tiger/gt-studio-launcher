#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gt_core::api::{Fetched, ServerListItem};
use gt_core::auth::{AccountInfo, Accounts, DEFAULT_APP_ID, LoginPrompt};
use gt_core::catalog::Catalog;
use gt_core::data_dir;
use gt_core::diagnostics::{self, LogFile, LogKind};
use gt_core::error::Error;
use gt_core::java::{self, JavaInstall};
use gt_core::layout::Layout;
use gt_core::maintenance;
use gt_core::manifest::Manifest;
use gt_core::members::MembersAuth;
use gt_core::memory;
use gt_core::play::{PlayEvent, PlayRequest, play};
use gt_core::screenshots::{self, Screenshot};
use gt_core::seen;
use gt_core::server_names;
use gt_core::settings::Settings;
use gt_core::skin_library::{self, LibrarySkin};
use gt_core::skins::{self, SkinProfile};
use gt_core::studio::{self, Me, Poll, StudioUser};
use gt_core::synced;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

const EVENT: &str = "launcher";

struct AppState {
    layout: Layout,
    settings: Mutex<Settings>,
    members: Arc<MembersAuth>,
    current: Mutex<Option<Arc<AtomicBool>>>,
    logging_in: AtomicBool,
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum UiEvent {
    Play {
        event: PlayEvent,
    },
    Login {
        account: Option<AccountInfo>,
        error: Option<String>,
    },
    Idle {
        error: Option<String>,
    },
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn settings_of(state: &AppState) -> Settings {
    state.settings.lock().unwrap().clone()
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
        .map_err(text)
}

#[tauri::command]
fn app_name() -> &'static str {
    gt_core::APP_NAME
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    settings_of(&state)
}

#[tauri::command]
fn set_api_base(state: State<'_, AppState>, base: String) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_api_base(&base).map_err(text)?;
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn default_api_base() -> &'static str {
    gt_core::settings::DEFAULT_API_BASE
}

#[tauri::command]
fn reset_api_base(state: State<'_, AppState>) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.reset_api_base();
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_optional(
    state: State<'_, AppState>,
    slug: String,
    path: String,
    enabled: bool,
) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_optional(&slug, &path, enabled);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_memory(
    state: State<'_, AppState>,
    slug: String,
    max_mb: Option<u32>,
) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_memory(&slug, max_mb);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_default_memory(state: State<'_, AppState>, max_mb: Option<u32>) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_default_memory(max_mb);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_display(
    state: State<'_, AppState>,
    fullscreen: bool,
    width: u16,
    height: u16,
) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_display(gt_core::settings::Display {
        fullscreen,
        width,
        height,
    });
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

fn checked_java(
    choice: gt_core::settings::JavaChoice,
) -> Result<gt_core::settings::JavaChoice, String> {
    match choice {
        gt_core::settings::JavaChoice::Path(path) => Ok(gt_core::settings::JavaChoice::Path(
            java::inspect(&path).map_err(text)?.path,
        )),
        other => Ok(other),
    }
}

#[tauri::command]
async fn list_java() -> Result<Vec<JavaInstall>, String> {
    blocking(|| Ok(java::detect())).await
}

#[tauri::command]
async fn check_java(path: String) -> Result<JavaInstall, String> {
    blocking(move || java::inspect(&path)).await
}

#[tauri::command]
fn set_java(
    state: State<'_, AppState>,
    choice: gt_core::settings::JavaChoice,
) -> Result<Settings, String> {
    let choice = checked_java(choice)?;
    let mut settings = state.settings.lock().unwrap();
    settings.set_java(choice);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_server_display(
    state: State<'_, AppState>,
    slug: String,
    display: Option<gt_core::settings::Display>,
) -> Result<Settings, String> {
    let mut settings = state.settings.lock().unwrap();
    settings.set_server_display(&slug, display);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[tauri::command]
fn set_server_java(
    state: State<'_, AppState>,
    slug: String,
    choice: Option<gt_core::settings::JavaChoice>,
) -> Result<Settings, String> {
    let choice = choice.map(checked_java).transpose()?;
    let mut settings = state.settings.lock().unwrap();
    settings.set_server_java(&slug, choice);
    settings.save(&state.layout).map_err(text)?;
    Ok(settings.clone())
}

#[derive(Serialize)]
struct SystemMemory {
    total_mb: Option<u32>,
    max_allowed_mb: Option<u32>,
}

#[tauri::command]
fn system_memory() -> SystemMemory {
    let total_mb = memory::system_memory_mb();
    SystemMemory {
        total_mb,
        max_allowed_mb: memory::max_allowed_mb(total_mb),
    }
}

#[derive(Serialize)]
struct ServerList {
    #[serde(flatten)]
    fetched: Fetched<Vec<ServerListItem>>,
    new_slugs: Vec<String>,
    synced: std::collections::HashMap<String, u32>,
    names: std::collections::HashMap<String, String>,
}

fn remember_names(
    layout: &Layout,
    api_base: &str,
    items: &[ServerListItem],
) -> std::collections::HashMap<String, String> {
    let pairs: Vec<(String, String)> = items
        .iter()
        .map(|item| (item.server.slug.clone(), item.server.name.clone()))
        .collect();
    server_names::remember(layout, api_base, &pairs)
}

#[tauri::command]
async fn list_servers(
    state: State<'_, AppState>,
    uuid: Option<String>,
) -> Result<ServerList, String> {
    let layout = state.layout.clone();
    let settings = settings_of(&state);
    let members = state.members.clone();
    blocking(move || {
        let fetched = Catalog::new(&layout, &settings, &members).servers(uuid.as_deref())?;
        let trusted = !fetched.from_cache && fetched.warning.is_none();
        let new_slugs = if trusted {
            let slugs: Vec<String> = fetched
                .value
                .iter()
                .map(|item| item.server.slug.clone())
                .collect();
            let key = seen::key(&settings.api_base, uuid.as_deref());
            let fresh = seen::record(&layout, &key, &slugs).unwrap_or_default();
            if uuid.is_some() { fresh } else { Vec::new() }
        } else {
            Vec::new()
        };
        let slugs: Vec<String> = fetched
            .value
            .iter()
            .map(|item| item.server.slug.clone())
            .collect();
        let synced = synced::known_or_installed(&layout, &settings.api_base, &slugs);
        let names = remember_names(&layout, &settings.api_base, &fetched.value);
        Ok(ServerList {
            fetched,
            new_slugs,
            synced,
            names,
        })
    })
    .await
}

#[tauri::command]
async fn list_public_servers(state: State<'_, AppState>) -> Result<ServerList, String> {
    let layout = state.layout.clone();
    let settings = settings_of(&state);
    let members = state.members.clone();
    blocking(move || {
        let fetched = Catalog::new(&layout, &settings, &members).servers(None)?;
        let slugs: Vec<String> = fetched
            .value
            .iter()
            .map(|item| item.server.slug.clone())
            .collect();
        let synced = synced::known_or_installed(&layout, &settings.api_base, &slugs);
        let names = remember_names(&layout, &settings.api_base, &fetched.value);
        Ok(ServerList {
            fetched,
            new_slugs: Vec::new(),
            synced,
            names,
        })
    })
    .await
}

#[tauri::command]
async fn get_manifest(
    state: State<'_, AppState>,
    slug: String,
    uuid: Option<String>,
) -> Result<Fetched<Manifest>, String> {
    let layout = state.layout.clone();
    let settings = settings_of(&state);
    let members = state.members.clone();
    blocking(move || {
        Catalog::new(&layout, &settings, &members).manifest_for(&slug, uuid.as_deref())
    })
    .await
}

#[tauri::command]
fn accounts(state: State<'_, AppState>) -> Result<Vec<AccountInfo>, String> {
    Accounts::new(&state.layout, DEFAULT_APP_ID)
        .list()
        .map_err(text)
}

#[tauri::command]
fn logout(state: State<'_, AppState>, uuid: String) -> Result<(), String> {
    SKIN_TOKENS
        .lock()
        .unwrap()
        .remove(&gt_core::auth::normalize_uuid(&uuid));
    state
        .members
        .invalidate(&gt_core::auth::normalize_uuid(&uuid));
    Accounts::new(&state.layout, DEFAULT_APP_ID)
        .remove(&uuid)
        .map_err(text)
}

#[derive(Serialize)]
struct StudioState {
    logged_in: bool,
    user: Option<StudioUser>,
    offline: bool,
}

#[derive(Serialize)]
struct StudioBegin {
    device_code: String,
    user_code: String,
    url: String,
    expires_in: u64,
    interval: u64,
}

#[derive(Serialize)]
struct StudioPollReply {
    status: &'static str,
    user: Option<StudioUser>,
}

fn studio_saved_state(state: &AppState) -> StudioState {
    let base = settings_of(state).api_base;
    match Accounts::new(&state.layout, DEFAULT_APP_ID).studio_login(&base) {
        Some(login) => StudioState {
            logged_in: true,
            user: Some(login.user),
            offline: false,
        },
        None => StudioState {
            logged_in: false,
            user: None,
            offline: false,
        },
    }
}

#[tauri::command]
fn studio_state(state: State<'_, AppState>) -> StudioState {
    studio_saved_state(&state)
}

#[tauri::command]
async fn studio_verify(state: State<'_, AppState>) -> Result<StudioState, String> {
    let layout = state.layout.clone();
    let base = settings_of(&state).api_base;
    blocking(move || {
        let accounts = Accounts::new(&layout, DEFAULT_APP_ID);
        let Some(login) = accounts.studio_login(&base) else {
            return Ok(StudioState {
                logged_in: false,
                user: None,
                offline: false,
            });
        };
        match studio::me(&base, &login.token) {
            Ok(Me::Valid(user)) => {
                if user != login.user {
                    let _ = accounts.save_studio_login(&base, &login.token, &user);
                }
                Ok(StudioState {
                    logged_in: true,
                    user: Some(user),
                    offline: false,
                })
            }
            Ok(Me::Rejected) => {
                accounts.clear_studio_login();
                Ok(StudioState {
                    logged_in: false,
                    user: None,
                    offline: false,
                })
            }
            Err(_) => Ok(StudioState {
                logged_in: true,
                user: Some(login.user),
                offline: true,
            }),
        }
    })
    .await
}

#[tauri::command]
async fn studio_begin(state: State<'_, AppState>) -> Result<StudioBegin, String> {
    let base = settings_of(&state).api_base;
    blocking(move || {
        let start = studio::start(&base)?;
        Ok(StudioBegin {
            device_code: start.device_code,
            user_code: start.user_code,
            url: start.url,
            expires_in: start.expires_in,
            interval: start.interval,
        })
    })
    .await
}

#[tauri::command]
async fn studio_poll(
    state: State<'_, AppState>,
    device_code: String,
) -> Result<StudioPollReply, String> {
    let layout = state.layout.clone();
    let base = settings_of(&state).api_base;
    blocking(move || match studio::poll(&base, &device_code) {
        Ok(Poll::Pending) => Ok(StudioPollReply {
            status: "pending",
            user: None,
        }),
        Ok(Poll::Approved { token, user }) => {
            Accounts::new(&layout, DEFAULT_APP_ID).save_studio_login(&base, &token, &user)?;
            Ok(StudioPollReply {
                status: "approved",
                user: Some(user),
            })
        }
        Err(Error::StudioLoginExpired) => Ok(StudioPollReply {
            status: "expired",
            user: None,
        }),
        Err(error) => Err(error),
    })
    .await
}

#[tauri::command]
fn studio_logout(state: State<'_, AppState>) {
    Accounts::new(&state.layout, DEFAULT_APP_ID).clear_studio_login();
}

#[tauri::command]
async fn begin_login(app: AppHandle, state: State<'_, AppState>) -> Result<LoginPrompt, String> {
    if state.logging_in.swap(true, Ordering::SeqCst) {
        return Err("이미 로그인을 진행 중입니다".to_string());
    }
    let accounts = Accounts::new(&state.layout, DEFAULT_APP_ID);
    let pending = match blocking(move || accounts.begin_login()).await {
        Ok(pending) => pending,
        Err(message) => {
            state.logging_in.store(false, Ordering::SeqCst);
            return Err(message);
        }
    };
    let prompt = pending.prompt();
    std::thread::spawn(move || {
        let result = pending.wait();
        let event = match result {
            Ok(account) => UiEvent::Login {
                account: Some(account),
                error: None,
            },
            Err(error) => UiEvent::Login {
                account: None,
                error: Some(error.to_string()),
            },
        };
        let state = app.state::<AppState>();
        state.logging_in.store(false, Ordering::SeqCst);
        let _ = app.emit(EVENT, event);
    });
    Ok(prompt)
}

fn start_play(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    uuid: String,
    launch: bool,
    recheck: bool,
    reset: bool,
) -> Result<(), String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.current.lock().unwrap();
        if current.is_some() {
            return Err("이미 실행 중입니다".to_string());
        }
        *current = Some(cancel.clone());
    }
    let layout = state.layout.clone();
    let settings = settings_of(&state);
    let members = state.members.clone();
    let request = PlayRequest {
        optional: settings.optional_for(&slug),
        slug,
        uuid,
        auto_join: true,
        launch,
        recheck,
        reset,
    };
    std::thread::spawn(move || {
        let emitter = app.clone();
        let result = play(&layout, &settings, &members, &request, &cancel, |event| {
            let _ = emitter.emit(EVENT, UiEvent::Play { event });
        });
        let error = match result {
            Ok(()) | Err(Error::Cancelled) => None,
            Err(error) => Some(error.to_string()),
        };
        let state = app.state::<AppState>();
        *state.current.lock().unwrap() = None;
        let _ = app.emit(EVENT, UiEvent::Idle { error });
    });
    Ok(())
}

#[tauri::command]
fn play_server(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    uuid: String,
) -> Result<(), String> {
    start_play(app, state, slug, uuid, true, false, false)
}

#[tauri::command]
fn update_server(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    uuid: String,
) -> Result<(), String> {
    start_play(app, state, slug, uuid, false, false, false)
}

#[tauri::command]
fn verify_server(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    uuid: String,
) -> Result<(), String> {
    start_play(app, state, slug, uuid, false, true, false)
}

#[tauri::command]
fn reset_server(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
    uuid: String,
) -> Result<(), String> {
    start_play(app, state, slug, uuid, false, false, true)
}

#[tauri::command]
fn stop_game(state: State<'_, AppState>) {
    if let Some(cancel) = state.current.lock().unwrap().as_ref() {
        cancel.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
async fn list_logs(state: State<'_, AppState>, slug: String) -> Result<Vec<LogFile>, String> {
    let layout = state.layout.clone();
    blocking(move || diagnostics::list(&layout, &slug)).await
}

#[tauri::command]
async fn read_log(
    state: State<'_, AppState>,
    slug: String,
    kind: LogKind,
    name: String,
) -> Result<String, String> {
    let layout = state.layout.clone();
    blocking(move || diagnostics::read(&layout, &slug, kind, &name)).await
}

#[tauri::command]
fn open_logs_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
) -> Result<(), String> {
    let path = diagnostics::folder(&state.layout, &slug).map_err(text)?;
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(text)
}

#[tauri::command]
fn open_screenshots_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    slug: String,
) -> Result<(), String> {
    let path = maintenance::screenshots_folder(&state.layout, &slug).map_err(text)?;
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(text)
}

#[tauri::command]
async fn list_screenshots(state: State<'_, AppState>) -> Result<Vec<Screenshot>, String> {
    let layout = state.layout.clone();
    blocking(move || Ok(screenshots::list(&layout))).await
}

#[tauri::command]
fn screenshot_image(
    state: State<'_, AppState>,
    slug: String,
    name: String,
) -> Result<tauri::ipc::Response, String> {
    screenshots::read(&state.layout, &slug, &name)
        .map(tauri::ipc::Response::new)
        .map_err(text)
}

static SKIN_TOKENS: std::sync::LazyLock<
    Mutex<std::collections::HashMap<String, (String, std::time::Instant)>>,
> = std::sync::LazyLock::new(|| Mutex::new(std::collections::HashMap::new()));

const SKIN_TOKEN_KEEP: std::time::Duration = std::time::Duration::from_secs(15 * 60);

fn skin_token(layout: &Layout, uuid: &str, fresh: bool) -> Result<String, Error> {
    let key = gt_core::auth::normalize_uuid(uuid);
    if !fresh
        && let Some((token, at)) = SKIN_TOKENS.lock().unwrap().get(&key)
        && at.elapsed() < SKIN_TOKEN_KEEP
    {
        return Ok(token.clone());
    }
    let session = Accounts::new(layout, DEFAULT_APP_ID).session(uuid)?;
    let token = session.access_token().to_string();
    SKIN_TOKENS
        .lock()
        .unwrap()
        .insert(key, (token.clone(), std::time::Instant::now()));
    Ok(token)
}

fn with_skin_token<T>(
    layout: &Layout,
    uuid: &str,
    work: impl Fn(&str) -> Result<T, Error>,
) -> Result<T, Error> {
    match work(&skin_token(layout, uuid, false)?) {
        Err(Error::LoginRequired) => work(&skin_token(layout, uuid, true)?),
        other => other,
    }
}

#[tauri::command]
async fn skin_profile(state: State<'_, AppState>, uuid: String) -> Result<SkinProfile, String> {
    let layout = state.layout.clone();
    blocking(move || with_skin_token(&layout, &uuid, skins::fetch)).await
}

#[tauri::command]
async fn list_library_skins(
    state: State<'_, AppState>,
    uuid: String,
) -> Result<Vec<LibrarySkin>, String> {
    let layout = state.layout.clone();
    blocking(move || skin_library::list(&layout, &uuid)).await
}

#[tauri::command]
async fn library_skin_image(
    state: State<'_, AppState>,
    uuid: String,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    let layout = state.layout.clone();
    blocking(move || skin_library::read(&layout, &uuid, &id))
        .await
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
async fn save_library_skin(
    state: State<'_, AppState>,
    uuid: String,
    id: Option<String>,
    name: String,
    slim: bool,
    cape: Option<String>,
    png: Option<Vec<u8>>,
) -> Result<LibrarySkin, String> {
    let layout = state.layout.clone();
    blocking(move || {
        skin_library::save(
            &layout,
            &uuid,
            id.as_deref(),
            &name,
            slim,
            cape,
            png.as_deref(),
        )
    })
    .await
}

#[tauri::command]
async fn delete_library_skin(
    state: State<'_, AppState>,
    uuid: String,
    id: String,
) -> Result<(), String> {
    let layout = state.layout.clone();
    blocking(move || skin_library::remove(&layout, &uuid, &id)).await
}

#[tauri::command]
async fn skin_texture(url: String) -> Result<tauri::ipc::Response, String> {
    blocking(move || skins::texture(&url))
        .await
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
async fn upload_skin(
    state: State<'_, AppState>,
    uuid: String,
    slim: bool,
    png: Vec<u8>,
) -> Result<SkinProfile, String> {
    let layout = state.layout.clone();
    blocking(move || with_skin_token(&layout, &uuid, |token| skins::upload(token, slim, &png)))
        .await
}

#[tauri::command]
async fn reset_skin(state: State<'_, AppState>, uuid: String) -> Result<SkinProfile, String> {
    let layout = state.layout.clone();
    blocking(move || with_skin_token(&layout, &uuid, skins::reset)).await
}

#[tauri::command]
async fn set_cape(
    state: State<'_, AppState>,
    uuid: String,
    cape_id: Option<String>,
) -> Result<SkinProfile, String> {
    let layout = state.layout.clone();
    blocking(move || {
        with_skin_token(&layout, &uuid, |token| {
            skins::set_cape(token, cape_id.as_deref())
        })
    })
    .await
}

#[tauri::command]
fn data_folder(state: State<'_, AppState>) -> String {
    state.layout.root().to_string_lossy().into_owned()
}

#[tauri::command]
fn open_data_folder(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    app.opener()
        .open_path(
            state.layout.root().to_string_lossy().into_owned(),
            None::<&str>,
        )
        .map_err(text)
}

#[tauri::command]
fn clear_caches(state: State<'_, AppState>) -> Result<usize, String> {
    if state.current.lock().unwrap().is_some() {
        return Err("실행 중에는 캐시를 지울 수 없습니다".to_string());
    }
    maintenance::clear_caches(&state.layout).map_err(text)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let legacy = app.path().app_data_dir()?;
            let preferred = app.path().data_dir()?.join(data_dir::DIR_NAME);
            let layout = Layout::new(data_dir::resolve(&legacy, &preferred));
            let settings = Settings::load(&layout);
            app.manage(AppState {
                layout,
                settings: Mutex::new(settings),
                members: Arc::new(MembersAuth::new()),
                current: Mutex::new(None),
                logging_in: AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_name,
            get_settings,
            set_api_base,
            default_api_base,
            reset_api_base,
            set_optional,
            set_memory,
            set_default_memory,
            set_display,
            set_java,
            list_java,
            check_java,
            set_server_display,
            set_server_java,
            system_memory,
            list_servers,
            list_public_servers,
            get_manifest,
            accounts,
            logout,
            begin_login,
            studio_state,
            studio_verify,
            studio_begin,
            studio_poll,
            studio_logout,
            play_server,
            update_server,
            open_screenshots_folder,
            clear_caches,
            data_folder,
            skin_profile,
            skin_texture,
            list_library_skins,
            library_skin_image,
            save_library_skin,
            delete_library_skin,
            upload_skin,
            reset_skin,
            set_cape,
            list_screenshots,
            screenshot_image,
            open_data_folder,
            verify_server,
            reset_server,
            stop_game,
            list_logs,
            read_log,
            open_logs_folder,
        ])
        .run(tauri::generate_context!())
        .expect("실행하지 못했습니다");
}
