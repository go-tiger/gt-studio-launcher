use std::time::Duration;

use ureq::Agent;

use crate::error::{Error, Result};

pub struct Reply {
    pub status: u16,
    pub body: String,
}

fn agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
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
