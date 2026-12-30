use std::fs;
use std::path::PathBuf;

use portablemc::msa::{Account, Auth, AuthError, Database, DeviceCodeFlow};
use serde::Serialize;

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

pub const DEFAULT_APP_ID: &str = "8075f7ce-dec1-4dec-9925-3d15372b291d";

const EMPTY_DATABASE: &str = r#"{"accounts":[]}"#;

#[derive(Debug, Clone, Serialize)]
pub struct AccountInfo {
    pub uuid: String,
    pub username: String,
}

impl From<&Account> for AccountInfo {
    fn from(account: &Account) -> Self {
        AccountInfo {
            uuid: account.uuid().simple().to_string(),
            username: account.username().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct LoginPrompt {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
}

pub struct PendingLogin {
    flow: DeviceCodeFlow,
    accounts: Accounts,
}

impl PendingLogin {
    pub fn prompt(&self) -> LoginPrompt {
        LoginPrompt {
            user_code: self.flow.user_code().to_string(),
            verification_uri: self.flow.verification_uri().to_string(),
            message: self.flow.message().to_string(),
        }
    }

    pub fn wait(self) -> Result<AccountInfo> {
        let account = self.flow.wait().map_err(map_auth_error)?;
        let info = AccountInfo::from(&account);
        self.accounts.store(account)?;
        Ok(info)
    }
}

pub struct Session {
    pub account: Account,
}

impl Session {
    pub fn info(&self) -> AccountInfo {
        AccountInfo::from(&self.account)
    }
}

#[derive(Debug, Clone)]
pub struct Accounts {
    app_id: String,
    file: PathBuf,
}

impl Accounts {
    pub fn new(layout: &Layout, app_id: &str) -> Self {
        Accounts {
            app_id: app_id.to_string(),
            file: layout.root().join("accounts.json"),
        }
    }

    fn database(&self) -> Result<Database> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent).at(parent)?;
        }
        if !self.file.exists() {
            create_private_file(&self.file)?;
        }
        if fs::metadata(&self.file).at(&self.file)?.len() == 0 {
            fs::write(&self.file, EMPTY_DATABASE).at(&self.file)?;
        }
        Ok(Database::new(&self.file))
    }

    fn store(&self, account: Account) -> Result<()> {
        self.database()?
            .store(account)
            .map_err(|e| Error::Auth(e.to_string()))
    }

    pub fn begin_login(&self) -> Result<PendingLogin> {
        let flow = Auth::new(&self.app_id)
            .request_device_code()
            .map_err(map_auth_error)?;
        self.database()?;
        Ok(PendingLogin {
            flow,
            accounts: self.clone(),
        })
    }

    pub fn list(&self) -> Result<Vec<AccountInfo>> {
        let iter = self
            .database()?
            .load_iter()
            .map_err(|e| Error::Auth(e.to_string()))?;
        Ok(iter
            .filter(|account| account.app_id() == self.app_id)
            .map(|account| AccountInfo::from(&account))
            .collect())
    }

    fn find(&self, uuid: &str) -> Result<Account> {
        let wanted = normalize_uuid(uuid);
        self.database()?
            .load_iter()
            .map_err(|e| Error::Auth(e.to_string()))?
            .find(|account| {
                account.app_id() == self.app_id && account.uuid().simple().to_string() == wanted
            })
            .ok_or_else(|| Error::NoAccount(uuid.to_string()))
    }

    pub fn session(&self, uuid: &str) -> Result<Session> {
        let mut account = self.find(uuid)?;
        match account.request_profile() {
            Ok(()) => {}
            Err(AuthError::DoesNotOwnGame) => return Err(Error::DoesNotOwnGame),
            Err(_) => account.request_refresh().map_err(map_auth_error)?,
        }
        self.store(account.clone())?;
        Ok(Session { account })
    }

    pub fn remove(&self, uuid: &str) -> Result<()> {
        let account = self.find(uuid)?;
        self.database()?
            .remove_from_uuid(account.uuid())
            .map_err(|e| Error::Auth(e.to_string()))?;
        Ok(())
    }
}

pub fn normalize_uuid(value: &str) -> String {
    value.replace('-', "").to_lowercase()
}

fn map_auth_error(error: AuthError) -> Error {
    match error {
        AuthError::DoesNotOwnGame => Error::DoesNotOwnGame,
        AuthError::Internal(source) => Error::Auth(source.to_string()),
        AuthError::Declined | AuthError::TimedOut => Error::LoginRequired,
        other => Error::Auth(other.to_string()),
    }
}

#[cfg(unix)]
fn create_private_file(path: &std::path::Path) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .at(path)?;
    Ok(())
}

#[cfg(not(unix))]
fn create_private_file(path: &std::path::Path) -> Result<()> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .at(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gt-auth-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_db(root: &std::path::Path, app_id: &str) {
        let json = format!(
            r#"{{"accounts":[{{"app_id":"{app_id}","refresh_token":"r","access_token":"a","uuid":"069a79f4-44e9-4726-a5be-fca90e38aaf5","username":"Notch","xuid":"1"}}]}}"#
        );
        fs::write(root.join("accounts.json"), json).unwrap();
    }

    #[test]
    fn lists_accounts_of_this_app_only() {
        let root = temp_root("list");
        write_db(&root, "other-app");
        let accounts = Accounts::new(&Layout::new(&root), DEFAULT_APP_ID);
        assert!(accounts.list().unwrap().is_empty());
        write_db(&root, DEFAULT_APP_ID);
        let list = accounts.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].uuid, "069a79f444e94726a5befca90e38aaf5");
        assert_eq!(list[0].username, "Notch");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unknown_account_and_removal() {
        let root = temp_root("remove");
        write_db(&root, DEFAULT_APP_ID);
        let accounts = Accounts::new(&Layout::new(&root), DEFAULT_APP_ID);
        assert!(matches!(
            accounts.session("deadbeef"),
            Err(Error::NoAccount(_))
        ));
        accounts
            .remove("069a79f4-44e9-4726-a5be-fca90e38aaf5")
            .unwrap();
        assert!(accounts.list().unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn new_database_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root("perm");
        let accounts = Accounts::new(&Layout::new(&root), DEFAULT_APP_ID);
        assert!(accounts.list().unwrap().is_empty());
        let mode = fs::metadata(root.join("accounts.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(&root).unwrap();
    }
}
