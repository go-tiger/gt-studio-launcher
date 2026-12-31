use std::thread::sleep;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::json;

use crate::error::{Error, Result};
use crate::http::{get, post_form, post_json};

const SCOPE: &str = "XboxLive.signin offline_access";
const RETURNED_SCOPE: &str = "XboxLive.signin";
const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const XBL_USER_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_LOGIN_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
const MINECRAFT_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
    pub interval: u64,
}

#[derive(Debug, Clone)]
pub struct MinecraftAccount {
    pub uuid: String,
    pub username: String,
    pub xuid: String,
    pub access_token: String,
}

#[derive(Debug, Clone)]
pub struct Tokens {
    pub refresh_token: String,
    pub account: MinecraftAccount,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
struct MsToken {
    token_type: String,
    scope: String,
    access_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
struct MsError {
    error: String,
    #[serde(default)]
    error_description: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Xbl {
    token: String,
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<Xui>,
}

#[derive(Deserialize, PartialEq, Eq)]
struct Xui {
    uhs: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct XblError {
    #[serde(default)]
    x_err: u64,
}

#[derive(Deserialize)]
struct MinecraftLogin {
    access_token: String,
    token_type: String,
}

#[derive(Deserialize)]
struct MinecraftClaims {
    #[serde(default)]
    xuid: String,
}

enum TokenReply {
    Granted(MsToken),
    Rejected(MsError),
}

fn parse<T: for<'de> Deserialize<'de>>(body: &str, what: &str) -> Result<T> {
    serde_json::from_str(body)
        .map_err(|e| Error::Auth(format!("{what} 응답을 읽지 못했습니다: {e}")))
}

pub fn request_device_code(app_id: &str) -> Result<DeviceCode> {
    let reply = post_form(DEVICE_CODE_URL, &[("client_id", app_id), ("scope", SCOPE)])?;
    if reply.status != 200 {
        return Err(Error::Http(reply.status));
    }
    parse(&reply.body, "디바이스 코드")
}

fn request_token(fields: &[(&str, &str)]) -> Result<TokenReply> {
    let reply = post_form(TOKEN_URL, fields)?;
    match reply.status {
        200 => {
            let token: MsToken = parse(&reply.body, "마이크로소프트 토큰")?;
            if token.token_type != "Bearer" {
                return Err(Error::Auth(format!(
                    "예상하지 못한 토큰 종류입니다: {}",
                    token.token_type
                )));
            }
            if token.scope != RETURNED_SCOPE {
                return Err(Error::Auth(format!(
                    "예상하지 못한 권한 범위입니다: {}",
                    token.scope
                )));
            }
            Ok(TokenReply::Granted(token))
        }
        400 => Ok(TokenReply::Rejected(parse(
            &reply.body,
            "마이크로소프트 오류",
        )?)),
        status => Err(Error::Http(status)),
    }
}

pub fn poll_device_code(app_id: &str, code: &DeviceCode) -> Result<Tokens> {
    let deadline = Instant::now() + Duration::from_secs(code.expires_in);
    let mut interval = code.interval.max(1);
    loop {
        sleep(Duration::from_secs(interval));
        if Instant::now() > deadline {
            return Err(Error::LoginRequired);
        }
        let fields = [
            ("grant_type", DEVICE_GRANT),
            ("client_id", app_id),
            ("device_code", code.device_code.as_str()),
        ];
        match request_token(&fields)? {
            TokenReply::Granted(token) => return exchange(token),
            TokenReply::Rejected(error) => match error.error.as_str() {
                "authorization_pending" => continue,
                "slow_down" => interval += 5,
                "authorization_declined" | "expired_token" => return Err(Error::LoginRequired),
                _ => return Err(Error::Auth(error.error_description)),
            },
        }
    }
}

pub fn refresh(app_id: &str, refresh_token: &str) -> Result<Tokens> {
    let fields = [
        ("grant_type", "refresh_token"),
        ("client_id", app_id),
        ("scope", SCOPE),
        ("refresh_token", refresh_token),
    ];
    match request_token(&fields)? {
        TokenReply::Granted(token) => exchange(token),
        TokenReply::Rejected(error) => match error.error.as_str() {
            "invalid_grant" | "interaction_required" => Err(Error::LoginRequired),
            _ => Err(Error::Auth(error.error_description)),
        },
    }
}

fn exchange(token: MsToken) -> Result<Tokens> {
    let account = minecraft_account(&token.access_token)?;
    Ok(Tokens {
        refresh_token: token.refresh_token,
        account,
    })
}

fn minecraft_account(microsoft_token: &str) -> Result<MinecraftAccount> {
    let user = xbl_user(microsoft_token)?;
    let xsts = xbl_xsts(&user.token)?;
    if user.display_claims.xui.is_empty() || user.display_claims.xui != xsts.display_claims.xui {
        return Err(Error::Auth(
            "Xbox 계정 정보가 서로 맞지 않습니다".to_string(),
        ));
    }
    let hash = &xsts.display_claims.xui[0].uhs;
    let login = minecraft_login(hash, &xsts.token)?;
    let claims: MinecraftClaims = decode_claims(&login.access_token)?;
    let profile = fetch_profile(&login.access_token)?
        .ok_or_else(|| Error::Auth("마인크래프트 프로필 요청이 거절되었습니다".to_string()))?;
    Ok(MinecraftAccount {
        uuid: profile.id,
        username: profile.name,
        xuid: claims.xuid,
        access_token: login.access_token,
    })
}

fn xbl_user(microsoft_token: &str) -> Result<Xbl> {
    let reply = post_json(
        XBL_USER_URL,
        &json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_token}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }),
    )?;
    if reply.status != 200 {
        return Err(Error::Http(reply.status));
    }
    parse(&reply.body, "Xbox 로그인")
}

fn xbl_xsts(user_token: &str) -> Result<Xbl> {
    let reply = post_json(
        XSTS_URL,
        &json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [user_token],
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }),
    )?;
    match reply.status {
        200 => parse(&reply.body, "Xbox 권한"),
        401 => {
            let code = serde_json::from_str::<XblError>(&reply.body)
                .map(|e| e.x_err)
                .unwrap_or(0);
            Err(Error::Auth(xsts_message(code)))
        }
        status => Err(Error::Http(status)),
    }
}

fn xsts_message(code: u64) -> String {
    match code {
        2148916233 => "이 마이크로소프트 계정에 Xbox 계정이 없습니다".to_string(),
        2148916235 => "Xbox Live를 사용할 수 없는 지역의 계정입니다".to_string(),
        2148916236 | 2148916237 => "성인 인증이 필요한 계정입니다".to_string(),
        2148916238 => "미성년 계정은 가족 그룹에 추가되어야 합니다".to_string(),
        _ => format!("Xbox 권한을 받지 못했습니다 (코드 {code})"),
    }
}

fn minecraft_login(user_hash: &str, xsts_token: &str) -> Result<MinecraftLogin> {
    let reply = post_json(
        MINECRAFT_LOGIN_URL,
        &json!({ "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}") }),
    )?;
    if reply.status != 200 {
        return Err(Error::Http(reply.status));
    }
    let login: MinecraftLogin = parse(&reply.body, "마인크래프트 로그인")?;
    if login.token_type != "Bearer" {
        return Err(Error::Auth(format!(
            "예상하지 못한 토큰 종류입니다: {}",
            login.token_type
        )));
    }
    Ok(login)
}

pub fn fetch_profile(access_token: &str) -> Result<Option<Profile>> {
    let reply = get(MINECRAFT_PROFILE_URL, Some(access_token))?;
    match reply.status {
        200 => Ok(Some(parse(&reply.body, "마인크래프트 프로필")?)),
        401 => Ok(None),
        404 => Err(Error::DoesNotOwnGame),
        403 => Err(Error::Auth(
            "마인크래프트 서비스가 이 앱의 접근을 거절했습니다".to_string(),
        )),
        status => Err(Error::Http(status)),
    }
}

fn decode_claims<T: for<'de> Deserialize<'de>>(token: &str) -> Result<T> {
    let mut parts = token.split('.');
    let (Some(_), Some(payload), Some(_), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Error::Auth("토큰 형식이 올바르지 않습니다".to_string()));
    };
    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| Error::Auth("토큰 내용을 해석하지 못했습니다".to_string()))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| Error::Auth(format!("토큰 내용을 해석하지 못했습니다: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn token(payload: &str) -> String {
        format!("aaa.{}.ccc", URL_SAFE_NO_PAD.encode(payload))
    }

    #[test]
    fn reads_xuid_from_token_payload() {
        let claims: MinecraftClaims = decode_claims(&token(r#"{"xuid":"2533","x":1}"#)).unwrap();
        assert_eq!(claims.xuid, "2533");
    }

    #[test]
    fn missing_xuid_is_empty() {
        let claims: MinecraftClaims = decode_claims(&token(r#"{"sub":"a"}"#)).unwrap();
        assert_eq!(claims.xuid, "");
    }

    #[test]
    fn rejects_malformed_tokens() {
        assert!(decode_claims::<MinecraftClaims>("only.two").is_err());
        assert!(decode_claims::<MinecraftClaims>("a.b.c.d").is_err());
        assert!(decode_claims::<MinecraftClaims>("a.!!!.c").is_err());
    }

    #[test]
    fn explains_known_xsts_codes() {
        assert!(xsts_message(2148916233).contains("Xbox 계정이 없습니다"));
        assert!(xsts_message(1).contains("코드 1"));
    }

    #[test]
    fn parses_device_code_reply() {
        let body = r#"{"user_code":"AB12","device_code":"dc","verification_uri":"https://x","expires_in":900,"interval":5,"message":"m"}"#;
        let code: DeviceCode = parse(body, "x").unwrap();
        assert_eq!(code.user_code, "AB12");
        assert_eq!(code.interval, 5);
    }

    #[test]
    fn parses_xbl_reply() {
        let body = r#"{"IssueInstant":"i","NotAfter":"n","Token":"t","DisplayClaims":{"xui":[{"uhs":"h"}]}}"#;
        let xbl: Xbl = parse(body, "x").unwrap();
        assert_eq!(xbl.token, "t");
        assert_eq!(xbl.display_claims.xui[0].uhs, "h");
    }
}
