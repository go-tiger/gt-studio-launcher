use std::sync::OnceLock;
use std::time::Duration;

use ureq::Agent;

use crate::error::{Error, Result};

pub struct Reply {
    pub status: u16,
    pub body: String,
}

static AGENT: OnceLock<Agent> = OnceLock::new();

fn agent() -> Agent {
    AGENT
        .get_or_init(|| {
            Agent::config_builder()
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .into()
        })
        .clone()
}

fn read(mut response: ureq::http::Response<ureq::Body>) -> Result<Reply> {
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Download(e.to_string()))?;
    Ok(Reply { status, body })
}

pub fn get(url: &str, bearer: Option<&str>) -> Result<Reply> {
    let mut request = agent().get(url);
    if let Some(token) = bearer {
        request = request.header("Authorization", &format!("Bearer {token}"));
    }
    read(request.call().map_err(|e| Error::Download(e.to_string()))?)
}

pub fn post_json(url: &str, body: &serde_json::Value) -> Result<Reply> {
    let response = agent()
        .post(url)
        .header("Content-Type", "application/json")
        .send(body.to_string())
        .map_err(|e| Error::Download(e.to_string()))?;
    read(response)
}

pub fn post_form(url: &str, fields: &[(&str, &str)]) -> Result<Reply> {
    let response = agent()
        .post(url)
        .send_form(fields.iter().copied())
        .map_err(|e| Error::Download(e.to_string()))?;
    read(response)
}

pub fn get_bytes(url: &str, limit: u64) -> Result<(u16, Vec<u8>)> {
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|e| Error::Download(e.to_string()))?;
    let status = response.status().as_u16();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()
        .map_err(|e| Error::Download(e.to_string()))?;
    Ok((status, bytes))
}

pub fn send_with_token(
    method: &str,
    url: &str,
    token: &str,
    content_type: Option<&str>,
    body: Option<Vec<u8>>,
) -> Result<Reply> {
    let auth = format!("Bearer {token}");
    let agent = agent();
    let response = match (method, body) {
        ("DELETE", _) => agent.delete(url).header("Authorization", &auth).call(),
        (verb, Some(bytes)) => {
            let builder = if verb == "PUT" {
                agent.put(url)
            } else {
                agent.post(url)
            };
            let builder = builder.header("Authorization", &auth);
            let builder = match content_type {
                Some(kind) => builder.header("Content-Type", kind),
                None => builder,
            };
            builder.send(bytes)
        }
        _ => return Err(Error::Other("지원하지 않는 요청입니다".to_string())),
    }
    .map_err(|e| Error::Download(e.to_string()))?;
    read(response)
}
