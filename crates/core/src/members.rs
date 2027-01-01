use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::json;

use crate::auth::{Session, normalize_uuid};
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
pub struct Challenge {
    #[serde(rename = "serverId")]
    server_id: String,
}

pub fn fetch_challenge(api_base: &str) -> Result<Challenge> {
    let base = api_base.trim_end_matches('/');
    let challenge = post_json(&format!("{base}/launcher/auth/challenge"), &json!({}))?;
    if challenge.status != 200 {
        return Err(Error::Http(challenge.status));
    }
    serde_json::from_str(&challenge.body).map_err(|e| Error::Auth(e.to_string()))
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

    pub fn needs_challenge(&self, uuid: &str) -> bool {
        let key = normalize_uuid(uuid);
        match self.cache.lock().unwrap().get(&key) {
            Some(cached) => cached.obtained.elapsed() >= VALID_FOR,
            None => true,
        }
    }

    pub fn viewer(&self, api_base: &str, session: &Session) -> Result<Viewer> {
        self.viewer_with(api_base, session, None)
    }

    pub fn viewer_with(
        &self,
        api_base: &str,
        session: &Session,
        challenge: Option<Challenge>,
    ) -> Result<Viewer> {
        let uuid = session.info().uuid;
        if let Some(cached) = self.cache.lock().unwrap().get(&uuid)
            && cached.obtained.elapsed() < VALID_FOR
        {
            return Ok(Viewer {
                uuid,
                token: cached.token.clone(),
            });
        }
        let token = request_token(api_base, session, challenge)?;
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

fn request_token(api_base: &str, session: &Session, ready: Option<Challenge>) -> Result<String> {
    let base = api_base.trim_end_matches('/');
    let challenge = match ready {
        Some(challenge) => challenge,
        None => fetch_challenge(api_base)?,
    };

    let info = session.info();
    let join = post_json(
        MOJANG_JOIN_URL,
        &json!({
            "accessToken": session.access_token(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_is_needed_until_a_token_is_cached() {
        let members = MembersAuth::new();
        assert!(members.needs_challenge("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        members.cache.lock().unwrap().insert(
            "069a79f444e94726a5befca90e38aaf5".to_string(),
            Cached {
                token: "t".to_string(),
                obtained: Instant::now(),
            },
        );
        assert!(!members.needs_challenge("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        assert!(!members.needs_challenge("069A79F444E94726A5BEFCA90E38AAF5"));
        assert!(members.needs_challenge("00000000000000000000000000000000"));
    }
}
