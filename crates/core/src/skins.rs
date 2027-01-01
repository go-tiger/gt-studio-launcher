use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::http;

const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const SKIN_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const ACTIVE_SKIN_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins/active";
const ACTIVE_CAPE_URL: &str = "https://api.minecraftservices.com/minecraft/profile/capes/active";
const TEXTURE_HOST: &str = "https://textures.minecraft.net/";
const MAX_SKIN_BYTES: usize = 24 * 1024;
const MAX_TEXTURE_BYTES: u64 = 1024 * 1024;
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Skin {
    pub url: String,
    pub slim: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cape {
    pub id: String,
    pub name: String,
    pub url: String,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkinProfile {
    pub name: String,
    pub skin: Option<Skin>,
    pub capes: Vec<Cape>,
}

#[derive(Deserialize)]
struct RawProfile {
    name: String,
    #[serde(default)]
    skins: Vec<RawSkin>,
    #[serde(default)]
    capes: Vec<RawCape>,
}

#[derive(Deserialize)]
struct RawSkin {
    state: String,
    url: String,
    #[serde(default)]
    variant: String,
}

#[derive(Deserialize)]
struct RawCape {
    id: String,
    state: String,
    url: String,
    #[serde(default)]
    alias: String,
}

pub fn parse_profile(json: &str) -> Result<SkinProfile> {
    let raw: RawProfile = serde_json::from_str(json)
        .map_err(|e| Error::Other(format!("스킨 정보를 해석하지 못했습니다: {e}")))?;
    let skin = raw
        .skins
        .into_iter()
        .find(|skin| skin.state == "ACTIVE")
        .map(|skin| Skin {
            url: skin.url,
            slim: skin.variant.eq_ignore_ascii_case("SLIM"),
        });
    let capes = raw
        .capes
        .into_iter()
        .map(|cape| Cape {
            name: if cape.alias.is_empty() {
                cape.id.clone()
            } else {
                cape.alias
            },
            id: cape.id,
            url: cape.url,
            active: cape.state == "ACTIVE",
        })
        .collect();
    Ok(SkinProfile {
        name: raw.name,
        skin,
        capes,
    })
}

fn check_status(status: u16) -> Result<()> {
    match status {
        200 | 204 => Ok(()),
        401 => Err(Error::LoginRequired),
        400 => Err(Error::Other(
            "마인크래프트 서비스가 요청을 받아들이지 않았습니다. 파일 형식을 확인해 주세요"
                .to_string(),
        )),
        429 => Err(Error::Other(
            "마인크래프트 서비스가 요청을 잠시 제한했습니다. 1분쯤 뒤에 다시 해 주세요".to_string(),
        )),
        status => Err(Error::Http(status)),
    }
}

pub fn fetch(token: &str) -> Result<SkinProfile> {
    let reply = http::get(PROFILE_URL, Some(token))?;
    match reply.status {
        200 => parse_profile(&reply.body),
        404 => Err(Error::DoesNotOwnGame),
        status => check_status(status).and(Err(Error::Http(status))),
    }
}

fn profile_after(token: &str, reply: http::Reply) -> Result<SkinProfile> {
    check_status(reply.status)?;
    match parse_profile(&reply.body) {
        Ok(profile) if reply.status == 200 => Ok(profile),
        _ => fetch(token),
    }
}

pub fn validate_png(bytes: &[u8]) -> Result<()> {
    if bytes.len() < 24 || bytes[..8] != PNG_SIGNATURE {
        return Err(Error::Other("PNG 파일이 아닙니다".to_string()));
    }
    if bytes.len() > MAX_SKIN_BYTES {
        return Err(Error::Other(
            "스킨 파일이 너무 큽니다. 24KB 이하여야 해요".to_string(),
        ));
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width != 64 || (height != 64 && height != 32) {
        return Err(Error::Other(format!(
            "스킨 크기가 맞지 않습니다. 64x64 또는 64x32여야 하는데 {width}x{height}예요"
        )));
    }
    Ok(())
}

fn multipart(boundary: &str, slim: bool, png: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(png.len() + 400);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{}\r\n",
            if slim { "slim" } else { "classic" }
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

pub fn upload(token: &str, slim: bool, png: &[u8]) -> Result<SkinProfile> {
    validate_png(png)?;
    let boundary = "----GTStudioLauncherSkinBoundary7f3a91";
    let reply = http::send_with_token(
        "POST",
        SKIN_URL,
        token,
        Some(&format!("multipart/form-data; boundary={boundary}")),
        Some(multipart(boundary, slim, png)),
    )?;
    profile_after(token, reply)
}

pub fn reset(token: &str) -> Result<SkinProfile> {
    let reply = http::send_with_token("DELETE", ACTIVE_SKIN_URL, token, None, None)?;
    profile_after(token, reply)
}

pub fn set_cape(token: &str, id: Option<&str>) -> Result<SkinProfile> {
    let reply = match id {
        Some(id) => http::send_with_token(
            "PUT",
            ACTIVE_CAPE_URL,
            token,
            Some("application/json"),
            Some(serde_json::json!({ "capeId": id }).to_string().into_bytes()),
        )?,
        None => http::send_with_token("DELETE", ACTIVE_CAPE_URL, token, None, None)?,
    };
    profile_after(token, reply)
}

fn secure_texture_url(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let path = rest.strip_prefix("textures.minecraft.net/")?;
    if path.is_empty() || path.contains(char::is_whitespace) {
        return None;
    }
    Some(format!("{TEXTURE_HOST}{path}"))
}

pub fn texture(url: &str) -> Result<Vec<u8>> {
    let secure = secure_texture_url(url)
        .ok_or_else(|| Error::Other("허용되지 않는 이미지 주소입니다".to_string()))?;
    let (status, bytes) = http::get_bytes(&secure, MAX_TEXTURE_BYTES)?;
    if status != 200 {
        return Err(Error::Http(status));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, extra: usize) -> Vec<u8> {
        let mut bytes = PNG_SIGNATURE.to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.resize(bytes.len() + extra, 0);
        bytes
    }

    #[test]
    fn parses_active_skin_and_capes() {
        let json = r#"{"id":"x","name":"Steve","skins":[
            {"id":"1","state":"INACTIVE","url":"https://textures.minecraft.net/a","variant":"CLASSIC"},
            {"id":"2","state":"ACTIVE","url":"https://textures.minecraft.net/b","variant":"SLIM"}],
            "capes":[{"id":"c1","state":"ACTIVE","url":"https://textures.minecraft.net/c","alias":"Migrator"},
            {"id":"c2","state":"INACTIVE","url":"https://textures.minecraft.net/d"}]}"#;
        let profile = parse_profile(json).unwrap();
        let skin = profile.skin.unwrap();
        assert!(skin.slim);
        assert!(skin.url.ends_with("/b"));
        assert_eq!(profile.capes.len(), 2);
        assert!(profile.capes[0].active);
        assert_eq!(profile.capes[0].name, "Migrator");
        assert_eq!(profile.capes[1].name, "c2");
    }

    #[test]
    fn profile_without_skin_or_capes_is_fine() {
        let profile = parse_profile(r#"{"id":"x","name":"Alex"}"#).unwrap();
        assert!(profile.skin.is_none());
        assert!(profile.capes.is_empty());
    }

    #[test]
    fn png_checks_signature_size_and_dimensions() {
        assert!(validate_png(&png(64, 64, 100)).is_ok());
        assert!(validate_png(&png(64, 32, 100)).is_ok());
        assert!(validate_png(&png(128, 128, 100)).is_err());
        assert!(validate_png(&png(64, 64, MAX_SKIN_BYTES)).is_err());
        assert!(validate_png(b"not a png at all, definitely").is_err());
        assert!(validate_png(b"").is_err());
    }

    #[test]
    fn multipart_wraps_variant_and_file() {
        let body = multipart("B", true, b"DATA");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"variant\"\r\n\r\nslim\r\n"));
        assert!(text.contains("name=\"file\""));
        assert!(text.contains("DATA\r\n--B--\r\n"));
    }

    #[test]
    fn texture_urls_are_limited_to_the_texture_host() {
        assert!(texture("https://example.com/a").is_err());
        assert!(texture("ftp://textures.minecraft.net/a").is_err());
        assert!(texture("https://textures.minecraft.net/").is_err());
        assert_eq!(
            secure_texture_url("http://textures.minecraft.net/texture/abc").as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
        assert_eq!(
            secure_texture_url("https://textures.minecraft.net/texture/abc").as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
        assert!(texture("https://textures.minecraft.net.evil.com/a").is_err());
    }
}
