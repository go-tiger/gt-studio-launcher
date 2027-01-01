use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::{Error, Result};
use crate::http::{get, post_json};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioStart {
    pub device_code: String,
    pub user_code: String,
    pub url: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioUser {
    pub name: String,
    pub avatar_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poll {
    Pending,
    Approved { token: String, user: StudioUser },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Me {
    Valid(StudioUser),
    Rejected,
}

#[derive(Deserialize)]
struct PollBody {
    status: String,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    user: Option<StudioUser>,
}

fn base(api_base: &str) -> &str {
    api_base.trim_end_matches('/')
}

fn parse<T: for<'de> Deserialize<'de>>(body: &str, what: &str) -> Result<T> {
    serde_json::from_str(body)
        .map_err(|e| Error::Auth(format!("{what}을 해석하지 못했습니다: {e}")))
}

pub fn safe_browser_url(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() < 512
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn start(api_base: &str) -> Result<StudioStart> {
    let reply = post_json(
        &format!("{}/launcher/studio/start", base(api_base)),
        &json!({}),
    )?;
    match reply.status {
        200 => {
            let start: StudioStart = parse(&reply.body, "로그인 시작 응답")?;
            if !safe_browser_url(&start.url) {
                return Err(Error::Auth(
                    "서버가 올바르지 않은 로그인 주소를 보냈습니다".to_string(),
                ));
            }
            Ok(start)
        }
        429 => Err(Error::Other(
            "잠시 뒤 다시 시도해 주세요. 로그인 요청이 많습니다".to_string(),
        )),
        status => Err(Error::Http(status)),
    }
}

pub fn poll(api_base: &str, device_code: &str) -> Result<Poll> {
    let reply = post_json(
        &format!("{}/launcher/studio/poll", base(api_base)),
        &json!({ "deviceCode": device_code }),
    )?;
    match reply.status {
        200 => {
            let body: PollBody = parse(&reply.body, "로그인 확인 응답")?;
            match (body.status.as_str(), body.token, body.user) {
                ("pending", _, _) => Ok(Poll::Pending),
                ("approved", Some(token), Some(user)) if !token.is_empty() => {
                    Ok(Poll::Approved { token, user })
                }
                _ => Err(Error::Auth(
                    "로그인 확인 응답이 올바르지 않습니다".to_string(),
                )),
            }
        }
        400 => Err(Error::StudioLoginExpired),
        429 => Ok(Poll::Pending),
        status => Err(Error::Http(status)),
    }
}

pub fn me(api_base: &str, token: &str) -> Result<Me> {
    let reply = get(
        &format!("{}/launcher/studio/me", base(api_base)),
        Some(token),
    )?;
    match reply.status {
        200 => Ok(Me::Valid(parse(&reply.body, "계정 정보")?)),
        401 => Ok(Me::Rejected),
        status => Err(Error::Http(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_start_and_user_bodies() {
        let start: StudioStart = serde_json::from_str(
            r#"{"deviceCode":"d","userCode":"ABCD-2345","url":"https://x.test/launcher/login?code=ABCD-2345","expiresIn":600,"interval":3}"#,
        )
        .unwrap();
        assert_eq!(start.user_code, "ABCD-2345");
        assert_eq!(start.interval, 3);
        let user: StudioUser =
            serde_json::from_str(r#"{"name":"테스터","avatarUrl":"https://a.test/x.png"}"#)
                .unwrap();
        assert_eq!(user.name, "테스터");
    }

    #[test]
    fn only_plain_http_urls_may_open_in_the_browser() {
        assert!(safe_browser_url(
            "https://studio.gotiger.dev/launcher/login?code=ABCD-2345"
        ));
        assert!(safe_browser_url(
            "http://localhost:3000/launcher/login?code=ABCD-2345"
        ));
        assert!(!safe_browser_url("file:///etc/passwd"));
        assert!(!safe_browser_url("javascript:alert(1)"));
        assert!(!safe_browser_url("https://a.test/x y"));
        assert!(!safe_browser_url("https://a.test/\n"));
        assert!(!safe_browser_url(&format!(
            "https://a.test/{}",
            "a".repeat(600)
        )));
    }
}
