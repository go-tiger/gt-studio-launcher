use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;
use crate::msa::{self, DeviceCode, MinecraftAccount, Profile, Tokens};
use crate::secrets::SecretStore;

pub const DEFAULT_APP_ID: &str = "8075f7ce-dec1-4dec-9925-3d15372b291d";

const INDEX_VERSION: u32 = 2;
const KEY_PREFIX: &str = "GT-Studio-Launcher";

static INDEX_LOCK: Mutex<()> = Mutex::new(());

pub trait Microsoft: Send + Sync {
    fn request_device_code(&self, app_id: &str) -> Result<DeviceCode>;
    fn poll_device_code(&self, app_id: &str, code: &DeviceCode) -> Result<Tokens>;
    fn refresh(&self, app_id: &str, refresh_token: &str) -> Result<Tokens>;
    fn fetch_profile(&self, access_token: &str) -> Result<Option<Profile>>;
}

pub struct LiveMicrosoft;

impl Microsoft for LiveMicrosoft {
    fn request_device_code(&self, app_id: &str) -> Result<DeviceCode> {
        msa::request_device_code(app_id)
    }

    fn poll_device_code(&self, app_id: &str, code: &DeviceCode) -> Result<Tokens> {
        msa::poll_device_code(app_id, code)
    }

    fn refresh(&self, app_id: &str, refresh_token: &str) -> Result<Tokens> {
        msa::refresh(app_id, refresh_token)
    }

    fn fetch_profile(&self, access_token: &str) -> Result<Option<Profile>> {
        msa::fetch_profile(access_token)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountInfo {
    pub uuid: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LoginPrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
}

pub struct PendingLogin {
    code: DeviceCode,
    accounts: Accounts,
}

impl PendingLogin {
    pub fn prompt(&self) -> LoginPrompt {
        LoginPrompt {
            user_code: self.code.user_code.clone(),
            verification_uri: self.code.verification_uri.clone(),
            message: self.code.message.clone(),
        }
    }

    pub fn wait(self) -> Result<AccountInfo> {
        let tokens = self
            .accounts
            .microsoft
            .poll_device_code(&self.accounts.app_id, &self.code)?;
        self.accounts.save(&tokens)
    }
}

pub struct Session {
    info: AccountInfo,
    xuid: String,
    access_token: String,
}

impl Session {
    #[cfg(test)]
    pub(crate) fn new(info: AccountInfo, xuid: &str, access_token: &str) -> Session {
        Session {
            info,
            xuid: xuid.to_string(),
            access_token: access_token.to_string(),
        }
    }

    pub fn info(&self) -> AccountInfo {
        self.info.clone()
    }

    pub fn xuid(&self) -> &str {
        &self.xuid
    }

    pub fn access_token(&self) -> &str {
        &self.access_token
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    app_id: String,
    uuid: String,
    username: String,
    #[serde(default)]
    xuid: String,
}

const STUDIO_VALID_FOR_SECONDS: u64 = 29 * 24 * 60 * 60;

#[derive(Debug, Clone)]
pub struct StudioLogin {
    pub token: String,
    pub user: crate::studio::StudioUser,
}

#[derive(Serialize, Deserialize)]
struct StudioSaved {
    base: String,
    token: String,
    name: String,
    avatar_url: String,
    obtained: u64,
}

#[derive(Serialize, Deserialize)]
struct MemberToken {
    base: String,
    token: String,
    obtained: u64,
}

fn epoch_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    accounts: Vec<Record>,
}

#[derive(Debug, Deserialize)]
struct LegacyRecord {
    app_id: String,
    refresh_token: String,
    #[serde(default)]
    access_token: String,
    uuid: String,
    username: String,
    #[serde(default)]
    xuid: String,
}

#[derive(Debug, Deserialize)]
struct LegacyIndex {
    accounts: Vec<LegacyRecord>,
}

#[derive(Clone)]
pub struct Accounts {
    app_id: String,
    file: PathBuf,
    store: Arc<SecretStore>,
    legacy: Arc<SecretStore>,
    microsoft: Arc<dyn Microsoft>,
}

impl Accounts {
    pub fn new(layout: &Layout, app_id: &str) -> Self {
        Accounts::with_parts(
            layout,
            app_id,
            Arc::new(SecretStore::open(layout)),
            Arc::new(SecretStore::open_legacy(layout)),
            Arc::new(LiveMicrosoft),
        )
    }

    pub fn with_parts(
        layout: &Layout,
        app_id: &str,
        store: Arc<SecretStore>,
        legacy: Arc<SecretStore>,
        microsoft: Arc<dyn Microsoft>,
    ) -> Self {
        Accounts {
            app_id: app_id.to_string(),
            file: layout.root().join("accounts.json"),
            store,
            legacy,
            microsoft,
        }
    }

    pub fn begin_login(&self) -> Result<PendingLogin> {
        let code = self.microsoft.request_device_code(&self.app_id)?;
        Ok(PendingLogin {
            code,
            accounts: self.clone(),
        })
    }

    pub fn list(&self) -> Result<Vec<AccountInfo>> {
        let _guard = INDEX_LOCK.lock().unwrap();
        Ok(self
            .load()?
            .accounts
            .iter()
            .filter(|record| record.app_id == self.app_id)
            .map(info_of)
            .collect())
    }

    fn find_record(&self, uuid: &str) -> Result<Record> {
        let wanted = normalize_uuid(uuid);
        let _guard = INDEX_LOCK.lock().unwrap();
        self.load()?
            .accounts
            .into_iter()
            .find(|r| r.app_id == self.app_id && normalize_uuid(&r.uuid) == wanted)
            .ok_or_else(|| Error::NoAccount(uuid.to_string()))
    }

    pub fn session_stored(&self, uuid: &str) -> Result<Option<Session>> {
        let record = self.find_record(uuid)?;
        let Some(access_token) = self.read_secret(&record.uuid, "access")? else {
            return Ok(None);
        };
        Ok(Some(self.session_from(
            &record,
            &record.username,
            access_token,
        )))
    }

    pub fn session(&self, uuid: &str) -> Result<Session> {
        let record = self.find_record(uuid)?;
        if let Some(access_token) = self.read_secret(&record.uuid, "access")?
            && let Some(profile) = self.microsoft.fetch_profile(&access_token)?
        {
            return Ok(self.session_from(&record, &profile.name, access_token));
        }
        let refresh_token = self
            .read_secret(&record.uuid, "refresh")?
            .ok_or(Error::LoginRequired)?;
        let tokens = self.microsoft.refresh(&self.app_id, &refresh_token)?;
        let account = tokens.account.clone();
        self.save(&tokens)?;
        Ok(Session {
            info: AccountInfo {
                uuid: normalize_uuid(&account.uuid),
                username: account.username,
            },
            xuid: account.xuid,
            access_token: account.access_token,
        })
    }

    fn studio_key(&self) -> String {
        format!("{KEY_PREFIX}:studio")
    }

    pub fn studio_login(&self, api_base: &str) -> Option<StudioLogin> {
        let raw = self.store.get(&self.studio_key()).ok().flatten()?;
        let saved: StudioSaved = serde_json::from_str(&raw).ok()?;
        if saved.base != api_base.trim_end_matches('/') {
            return None;
        }
        let now = epoch_seconds();
        if saved.obtained > now + 300
            || now.saturating_sub(saved.obtained) >= STUDIO_VALID_FOR_SECONDS
        {
            return None;
        }
        Some(StudioLogin {
            token: saved.token,
            user: crate::studio::StudioUser {
                name: saved.name,
                avatar_url: saved.avatar_url,
            },
        })
    }

    pub fn save_studio_login(
        &self,
        api_base: &str,
        token: &str,
        user: &crate::studio::StudioUser,
    ) -> Result<()> {
        self.save_studio_login_at(api_base, token, user, epoch_seconds())
    }

    fn save_studio_login_at(
        &self,
        api_base: &str,
        token: &str,
        user: &crate::studio::StudioUser,
        obtained: u64,
    ) -> Result<()> {
        let json = serde_json::to_string(&StudioSaved {
            base: api_base.trim_end_matches('/').to_string(),
            token: token.to_string(),
            name: user.name.clone(),
            avatar_url: user.avatar_url.clone(),
            obtained,
        })
        .map_err(|e| Error::Other(e.to_string()))?;
        self.store.set(&self.studio_key(), &json)
    }

    pub fn clear_studio_login(&self) {
        let _ = self.store.delete(&self.studio_key());
    }

    pub fn member_token(&self, uuid: &str, api_base: &str) -> Option<(String, Duration)> {
        let raw = self.store.get(&self.key(uuid, "member")).ok().flatten()?;
        let saved: MemberToken = serde_json::from_str(&raw).ok()?;
        if saved.base != api_base.trim_end_matches('/') {
            return None;
        }
        let now = epoch_seconds();
        if saved.obtained > now + 300 {
            return None;
        }
        let age = now.saturating_sub(saved.obtained);
        (age < crate::members::VALID_FOR.as_secs()).then(|| (saved.token, Duration::from_secs(age)))
    }

    pub fn save_member_token(&self, uuid: &str, api_base: &str, token: &str) -> Result<()> {
        self.save_member_token_at(uuid, api_base, token, epoch_seconds())
    }

    fn save_member_token_at(
        &self,
        uuid: &str,
        api_base: &str,
        token: &str,
        obtained: u64,
    ) -> Result<()> {
        let json = serde_json::to_string(&MemberToken {
            base: api_base.trim_end_matches('/').to_string(),
            token: token.to_string(),
            obtained,
        })
        .map_err(|e| Error::Other(e.to_string()))?;
        self.store.set(&self.key(uuid, "member"), &json)
    }

    pub fn clear_member_token(&self, uuid: &str) {
        let _ = self.store.delete(&self.key(uuid, "member"));
    }

    pub fn remove(&self, uuid: &str) -> Result<()> {
        let wanted = normalize_uuid(uuid);
        let _guard = INDEX_LOCK.lock().unwrap();
        let mut index = self.load()?;
        let position = index
            .accounts
            .iter()
            .position(|r| r.app_id == self.app_id && normalize_uuid(&r.uuid) == wanted)
            .ok_or_else(|| Error::NoAccount(uuid.to_string()))?;
        let record = index.accounts.remove(position);
        for kind in ["refresh", "access"] {
            self.store.delete(&self.key(&record.uuid, kind))?;
            let _ = self.legacy.delete(&self.legacy_key(&record.uuid, kind));
        }
        let _ = self.store.delete(&self.key(&record.uuid, "member"));
        self.write(&index)
    }

    fn session_from(&self, record: &Record, name: &str, access_token: String) -> Session {
        Session {
            info: AccountInfo {
                uuid: normalize_uuid(&record.uuid),
                username: name.to_string(),
            },
            xuid: record.xuid.clone(),
            access_token,
        }
    }

    fn key(&self, uuid: &str, kind: &str) -> String {
        format!("{KEY_PREFIX}:{kind}:{}", normalize_uuid(uuid))
    }

    fn legacy_key(&self, uuid: &str, kind: &str) -> String {
        format!("{}:{}:{kind}", self.app_id, normalize_uuid(uuid))
    }

    fn read_secret(&self, uuid: &str, kind: &str) -> Result<Option<String>> {
        let key = self.key(uuid, kind);
        if let Some(value) = self.store.get(&key)? {
            return Ok(Some(value));
        }
        let legacy_key = self.legacy_key(uuid, kind);
        let Some(value) = self.legacy.get(&legacy_key).ok().flatten() else {
            return Ok(None);
        };
        self.store.set(&key, &value)?;
        let _ = self.legacy.delete(&legacy_key);
        Ok(Some(value))
    }

    fn save(&self, tokens: &Tokens) -> Result<AccountInfo> {
        let MinecraftAccount {
            uuid,
            username,
            xuid,
            access_token,
        } = &tokens.account;
        let uuid = normalize_uuid(uuid);
        self.store
            .set(&self.key(&uuid, "refresh"), &tokens.refresh_token)?;
        self.store.set(&self.key(&uuid, "access"), access_token)?;
        let _guard = INDEX_LOCK.lock().unwrap();
        let mut index = self.load()?;
        let record = Record {
            app_id: self.app_id.clone(),
            uuid: uuid.clone(),
            username: username.clone(),
            xuid: xuid.clone(),
        };
        match index
            .accounts
            .iter_mut()
            .find(|r| r.app_id == self.app_id && normalize_uuid(&r.uuid) == uuid)
        {
            Some(existing) => *existing = record,
            None => index.accounts.push(record),
        }
        self.write(&index)?;
        Ok(AccountInfo {
            uuid,
            username: username.clone(),
        })
    }

    fn load(&self) -> Result<Index> {
        let text = match fs::read_to_string(&self.file) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Index::default()),
            Err(e) => return Err(e).at(&self.file),
        };
        if text.trim().is_empty() {
            return Ok(Index::default());
        }
        let index: Index = serde_json::from_str(&text)
            .map_err(|e| Error::Auth(format!("계정 목록을 읽지 못했습니다: {e}")))?;
        if index.version >= INDEX_VERSION {
            return Ok(index);
        }
        self.migrate(&text)
    }

    fn migrate(&self, text: &str) -> Result<Index> {
        let legacy: LegacyIndex = serde_json::from_str(text)
            .map_err(|e| Error::Auth(format!("옛 계정 파일을 읽지 못했습니다: {e}")))?;
        let mut index = Index {
            version: INDEX_VERSION,
            accounts: Vec::new(),
        };
        for old in legacy.accounts {
            let uuid = normalize_uuid(&old.uuid);
            self.store
                .set(&self.key(&uuid, "refresh"), &old.refresh_token)?;
            if !old.access_token.is_empty() {
                self.store
                    .set(&self.key(&uuid, "access"), &old.access_token)?;
            }
            index.accounts.push(Record {
                app_id: old.app_id,
                uuid,
                username: old.username,
                xuid: old.xuid,
            });
        }
        self.write(&index)?;
        Ok(index)
    }

    fn write(&self, index: &Index) -> Result<()> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent).at(parent)?;
        }
        let stored = Index {
            version: INDEX_VERSION,
            accounts: index.accounts.clone(),
        };
        let json = serde_json::to_string_pretty(&stored)
            .map_err(|e| Error::Auth(format!("계정 목록을 저장하지 못했습니다: {e}")))?;
        let part = self.file.with_extension("json.part");
        fs::write(&part, json).at(&part)?;
        fs::rename(&part, &self.file).at(&self.file)?;
        Ok(())
    }
}

fn info_of(record: &Record) -> AccountInfo {
    AccountInfo {
        uuid: normalize_uuid(&record.uuid),
        username: record.username.clone(),
    }
}

pub fn normalize_uuid(value: &str) -> String {
    value.replace('-', "").to_lowercase()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::secrets::MemoryStore;

    const UUID: &str = "069a79f444e94726a5befca90e38aaf5";

    struct Fake {
        profile_ok: bool,
        refreshes: AtomicUsize,
        refresh_error: Option<fn() -> Error>,
    }

    impl Fake {
        fn new(profile_ok: bool) -> Arc<Fake> {
            Arc::new(Fake {
                profile_ok,
                refreshes: AtomicUsize::new(0),
                refresh_error: None,
            })
        }
    }

    fn tokens(refresh: &str, access: &str) -> Tokens {
        Tokens {
            refresh_token: refresh.to_string(),
            account: MinecraftAccount {
                uuid: UUID.to_string(),
                username: "Notch".to_string(),
                xuid: "77".to_string(),
                access_token: access.to_string(),
            },
        }
    }

    impl Microsoft for Fake {
        fn request_device_code(&self, _: &str) -> Result<DeviceCode> {
            Ok(DeviceCode {
                device_code: "dc".into(),
                user_code: "AB12".into(),
                verification_uri: "https://example.test".into(),
                message: "m".into(),
                expires_in: 900,
                interval: 1,
            })
        }

        fn poll_device_code(&self, _: &str, _: &DeviceCode) -> Result<Tokens> {
            Ok(tokens("refresh-1", "access-1"))
        }

        fn refresh(&self, _: &str, refresh_token: &str) -> Result<Tokens> {
            self.refreshes.fetch_add(1, Ordering::SeqCst);
            if let Some(error) = self.refresh_error {
                return Err(error());
            }
            assert_eq!(refresh_token, "refresh-1");
            Ok(tokens("refresh-2", "access-2"))
        }

        fn fetch_profile(&self, _: &str) -> Result<Option<Profile>> {
            Ok(self.profile_ok.then(|| Profile {
                id: UUID.to_string(),
                name: "Notch".to_string(),
            }))
        }
    }

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gt-auth-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn accounts_with_legacy(
        root: &std::path::Path,
        fake: Arc<Fake>,
    ) -> (Accounts, Arc<MemoryStore>, Arc<MemoryStore>) {
        let raw = Arc::new(MemoryStore::default());
        let legacy_raw = Arc::new(MemoryStore::default());
        let store = Arc::new(SecretStore::new(Box::new(raw.clone()), 1000));
        let legacy = Arc::new(SecretStore::new(Box::new(legacy_raw.clone()), 1000));
        (
            Accounts::with_parts(&Layout::new(root), DEFAULT_APP_ID, store, legacy, fake),
            raw,
            legacy_raw,
        )
    }

    fn accounts(root: &std::path::Path, fake: Arc<Fake>) -> (Accounts, Arc<MemoryStore>) {
        let (accounts, raw, _) = accounts_with_legacy(root, fake);
        (accounts, raw)
    }

    fn login(accounts: &Accounts) -> AccountInfo {
        accounts.begin_login().unwrap().wait().unwrap()
    }

    #[test]
    fn login_stores_tokens_in_the_secret_store_not_the_file() {
        let root = temp_root("login");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        let info = login(&accounts);
        assert_eq!(info.uuid, UUID);
        assert!(!raw.is_empty());
        let file = fs::read_to_string(root.join("accounts.json")).unwrap();
        assert!(!file.contains("refresh-1"));
        assert!(!file.contains("access-1"));
        assert!(file.contains("Notch"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn secret_names_follow_the_launcher_name_kind_uuid_format() {
        let root = temp_root("names");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        login(&accounts);
        let keys = raw.keys();
        let refresh = format!("GT-Studio-Launcher:refresh:{UUID}");
        let access = format!("GT-Studio-Launcher:access:{UUID}");
        assert!(keys.contains(&refresh), "{keys:?}");
        assert!(keys.contains(&access), "{keys:?}");
        assert!(keys.iter().all(|k| k.starts_with("GT-Studio-Launcher:")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn tokens_under_the_old_names_are_found_and_moved_to_the_new_names() {
        let root = temp_root("legacy-names");
        let (accounts, raw, legacy_raw) = accounts_with_legacy(&root, Fake::new(true));
        login(&accounts);
        let old_store = SecretStore::new(Box::new(legacy_raw.clone()), 1000);
        for kind in ["refresh", "access"] {
            let new_key = format!("GT-Studio-Launcher:{kind}:{UUID}");
            let value = accounts.store.get(&new_key).unwrap().unwrap();
            accounts.store.delete(&new_key).unwrap();
            old_store
                .set(&format!("{DEFAULT_APP_ID}:{UUID}:{kind}"), &value)
                .unwrap();
        }
        assert!(raw.is_empty());
        let session = accounts.session(UUID).unwrap();
        assert_eq!(session.access_token(), "access-1");
        assert!(
            raw.keys()
                .contains(&format!("GT-Studio-Launcher:access:{UUID}"))
        );
        assert!(
            legacy_raw.keys().iter().all(|k| !k.contains("access")),
            "{:?}",
            legacy_raw.keys()
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn removing_an_account_also_clears_old_named_tokens() {
        let root = temp_root("legacy-remove");
        let (accounts, raw, legacy_raw) = accounts_with_legacy(&root, Fake::new(true));
        login(&accounts);
        let old_store = SecretStore::new(Box::new(legacy_raw.clone()), 1000);
        old_store
            .set(&format!("{DEFAULT_APP_ID}:{UUID}:refresh"), "old")
            .unwrap();
        accounts.remove(UUID).unwrap();
        assert!(raw.is_empty());
        assert!(legacy_raw.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn stored_session_uses_saved_token_and_name_without_any_request() {
        let root = temp_root("stored");
        let fake = Fake::new(false);
        let (accounts, _) = accounts(&root, fake.clone());
        login(&accounts);
        let session = accounts.session_stored(UUID).unwrap().unwrap();
        assert_eq!(session.access_token(), "access-1");
        assert_eq!(session.info().username, "Notch");
        assert_eq!(session.info().uuid, UUID);
        assert_eq!(fake.refreshes.load(Ordering::SeqCst), 0);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn stored_session_is_none_without_a_saved_access_token_and_errors_for_unknown_accounts() {
        let root = temp_root("stored-none");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        login(&accounts);
        for key in raw.keys() {
            if key.contains(":access:") {
                crate::secrets::RawStore::delete(&*raw, &key).unwrap();
            }
        }
        assert!(accounts.session_stored(UUID).unwrap().is_none());
        assert!(
            accounts
                .session_stored("ffffffffffffffffffffffffffffffff")
                .is_err()
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn studio_login_is_saved_per_backend_and_expires() {
        let root = temp_root("studio");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        let user = crate::studio::StudioUser {
            name: "테스터".to_string(),
            avatar_url: "https://a.test/x.png".to_string(),
        };
        assert!(accounts.studio_login("https://api.test").is_none());
        accounts
            .save_studio_login("https://api.test/", "tok-1", &user)
            .unwrap();
        let saved = accounts.studio_login("https://api.test").unwrap();
        assert_eq!(saved.token, "tok-1");
        assert_eq!(saved.user, user);
        assert!(accounts.studio_login("https://other.test").is_none());
        assert!(
            raw.keys()
                .iter()
                .any(|key| key.ends_with(":studio#0") || key.ends_with(":studio")),
            "{:?}",
            raw.keys()
        );
        let now = epoch_seconds();
        accounts
            .save_studio_login_at("https://api.test", "old", &user, now - 30 * 24 * 60 * 60)
            .unwrap();
        assert!(accounts.studio_login("https://api.test").is_none());
        accounts
            .save_studio_login_at("https://api.test", "future", &user, now + 3600)
            .unwrap();
        assert!(accounts.studio_login("https://api.test").is_none());
        accounts
            .save_studio_login("https://api.test", "tok-2", &user)
            .unwrap();
        accounts.clear_studio_login();
        assert!(accounts.studio_login("https://api.test").is_none());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn member_token_is_saved_per_backend_and_cleared_with_the_account() {
        let root = temp_root("member-token");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        login(&accounts);
        assert!(accounts.member_token(UUID, "https://api.test").is_none());
        accounts
            .save_member_token(UUID, "https://api.test/", "jwt-1")
            .unwrap();
        let (token, age) = accounts.member_token(UUID, "https://api.test").unwrap();
        assert_eq!(token, "jwt-1");
        assert!(age < Duration::from_secs(5));
        assert!(accounts.member_token(UUID, "https://other.test").is_none());
        let file = fs::read_to_string(root.join("accounts.json")).unwrap();
        assert!(!file.contains("jwt-1"));
        assert!(raw.keys().iter().any(|key| key.contains(":member:")));
        accounts.remove(UUID).unwrap();
        assert!(raw.keys().iter().all(|key| !key.contains(":member:")));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn member_token_expires_and_future_stamps_are_ignored() {
        let root = temp_root("member-expiry");
        let (accounts, _) = accounts(&root, Fake::new(true));
        login(&accounts);
        let now = epoch_seconds();
        accounts
            .save_member_token_at(UUID, "https://api.test", "old", now - 12 * 60 * 60)
            .unwrap();
        assert!(accounts.member_token(UUID, "https://api.test").is_none());
        accounts
            .save_member_token_at(UUID, "https://api.test", "edge", now - 10 * 60 * 60)
            .unwrap();
        assert!(accounts.member_token(UUID, "https://api.test").is_some());
        accounts
            .save_member_token_at(UUID, "https://api.test", "future", now + 3600)
            .unwrap();
        assert!(accounts.member_token(UUID, "https://api.test").is_none());
        accounts.clear_member_token(UUID);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn valid_access_token_is_reused_without_refresh() {
        let root = temp_root("reuse");
        let fake = Fake::new(true);
        let (accounts, _) = accounts(&root, fake.clone());
        login(&accounts);
        let session = accounts.session(UUID).unwrap();
        assert_eq!(session.access_token(), "access-1");
        assert_eq!(session.xuid(), "77");
        assert_eq!(fake.refreshes.load(Ordering::SeqCst), 0);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn expired_access_token_triggers_refresh_and_saves_new_tokens() {
        let root = temp_root("refresh");
        let fake = Fake::new(false);
        let (accounts, _) = accounts(&root, fake.clone());
        login(&accounts);
        let session = accounts
            .session("069a79f4-44e9-4726-a5be-fca90e38aaf5")
            .unwrap();
        assert_eq!(session.access_token(), "access-2");
        assert_eq!(fake.refreshes.load(Ordering::SeqCst), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rejected_refresh_requires_login() {
        let root = temp_root("rejected");
        let fake = Arc::new(Fake {
            profile_ok: false,
            refreshes: AtomicUsize::new(0),
            refresh_error: Some(|| Error::LoginRequired),
        });
        let (accounts, _) = accounts(&root, fake);
        login(&accounts);
        assert!(matches!(accounts.session(UUID), Err(Error::LoginRequired)));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unknown_account_and_removal() {
        let root = temp_root("remove");
        let (accounts, raw) = accounts(&root, Fake::new(true));
        assert!(matches!(
            accounts.session("deadbeef"),
            Err(Error::NoAccount(_))
        ));
        login(&accounts);
        accounts.remove(UUID).unwrap();
        assert!(accounts.list().unwrap().is_empty());
        assert!(raw.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn legacy_file_is_migrated_and_tokens_leave_the_file() {
        let root = temp_root("migrate");
        let legacy = format!(
            r#"{{"accounts":[{{"app_id":"{DEFAULT_APP_ID}","refresh_token":"refresh-1","access_token":"legacy-access","uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","username":"Notch","xuid":"1"}}]}}"#
        );
        fs::write(root.join("accounts.json"), legacy).unwrap();
        let (accounts, raw) = accounts(&root, Fake::new(true));
        let list = accounts.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].uuid, UUID);
        assert!(!raw.is_empty());
        let file = fs::read_to_string(root.join("accounts.json")).unwrap();
        assert!(!file.contains("refresh-1"));
        assert!(!file.contains("legacy-access"));
        let session = accounts.session(UUID).unwrap();
        assert_eq!(session.access_token(), "legacy-access");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn lists_accounts_of_this_app_only() {
        let root = temp_root("list");
        let legacy = r#"{"accounts":[{"app_id":"other-app","refresh_token":"r","access_token":"a","uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","username":"Notch","xuid":"1"}]}"#;
        fs::write(root.join("accounts.json"), legacy).unwrap();
        let (accounts, _) = accounts(&root, Fake::new(true));
        assert!(accounts.list().unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
