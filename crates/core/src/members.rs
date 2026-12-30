use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;

use crate::auth::Session;
use crate::error::{Error, Result};
use crate::http::post_json;

const MOJANG_JOIN_URL: &str = "https://sessionserver.mojang.com/session/minecraft/join";
const VALID_FOR: Duration = Duration::from_secs(11 * 60 * 60);

#[derive(Debug, Clone)]
pub struct Viewer {
    pub uuid: String,
    pub token: String,
}

struct Cached {
    token: String,
    obtained: Instant,
}

#[derive(Default)]
pub struct MembersAuth {
    cache: Mutex<HashMap<String, Cached>>,
}

#[derive(Deserialize)]
struct Challenge {
    #[serde(rename = "serverId")]
    server_id: String,
}

#[derive(Deserialize)]
struct Verified {
    token: String,
    uuid: String,
}

impl MembersAuth {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn viewer(&self, api_base: &str, session: &Session) -> Result<Viewer> {
        let uuid = session.info().uuid;
        if let Some(cached) = self.cache.lock().unwrap().get(&uuid)
            && cached.obtained.elapsed() < VALID_FOR
        {
            return Ok(Viewer {
                uuid,
                token: cached.token.clone(),
            });
        }
        let token = request_token(api_base, session)?;
        self.cache.lock().unwrap().insert(
            uuid.clone(),
            Cached {
                token: token.clone(),
                obtained: Instant::now(),
            },
        );
        Ok(Viewer { uuid, token })
    }

    pub fn invalidate(&self, uuid: &str) {
        self.cache.lock().unwrap().remove(uuid);
    }
}

fn request_token(api_base: &str, session: &Session) -> Result<String> {
    let base = api_base.trim_end_matches('/');
    let challenge = post_json(&format!("{base}/launcher/auth/challenge"), &json!({}))?;
    if challenge.status != 200 {
        return Err(Error::Http(challenge.status));
    }
    let challenge: Challenge =
        serde_json::from_str(&challenge.body).map_err(|e| Error::Auth(e.to_string()))?;

    let info = session.info();
    let join = post_json(
        MOJANG_JOIN_URL,
        &json!({
            "accessToken": session.account.access_token(),
            "selectedProfile": info.uuid,
            "serverId": challenge.server_id,
        }),
    )?;
    if join.status != 204 {
        return Err(Error::Auth(format!(
            "Mojang 세션 등록 실패: HTTP {}",
            join.status
        )));
    }

    let verified = post_json(
        &format!("{base}/launcher/auth/verify"),
        &json!({ "username": info.username, "serverId": challenge.server_id }),
    )?;
    if verified.status != 200 {
        return Err(Error::Http(verified.status));
    }
    let verified: Verified =
        serde_json::from_str(&verified.body).map_err(|e| Error::Auth(e.to_string()))?;
    if verified.uuid != info.uuid {
        return Err(Error::Auth(
            "확인된 계정이 로그인한 계정과 다릅니다".to_string(),
        ));
    }
    Ok(verified.token)
}
