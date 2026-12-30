//! Blocking REST calls. The core runs them on tokio's blocking pool.
use crate::refusal::Refusal;
use crate::CoreError;
use koko_protocol::{Message, State, TokenReply};
use serde::de::DeserializeOwned;
use std::time::Duration;

pub fn http_base(server: &str) -> String {
    let s = server.trim().trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") { s.to_string() } else { format!("https://{s}") }
}

pub fn ws_url(server: &str) -> String {
    let b = http_base(server);
    match b.strip_prefix("https://") {
        Some(r) => format!("wss://{r}/ws"),
        None => format!("ws://{}/ws", b.strip_prefix("http://").unwrap_or(&b)),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build()
}

fn map_err(e: ureq::Error) -> CoreError {
    match e {
        // Every refusal becomes a sentence from `Refusal`, and the server's own words go to the log. A server
        // fragment ("forbidden", "internal error", "slow down") in a notice tells a person nothing they can act
        // on, and "internal error" is where a bug goes to become invisible.
        ureq::Error::Status(status, r) => {
            let detail = r.into_json::<serde_json::Value>().ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_else(|| "no detail".into());
            let said = Refusal::from_status(status);
            eprintln!("refused: {status} {detail}");
            if said == Refusal::Auth { CoreError::Auth(said.sentence().into()) } else { CoreError::Server(said.sentence().into()) }
        }
        ureq::Error::Transport(t) => CoreError::Network(transport_reason(&t)),
    }
}

/// What a person can act on. ureq's own text for a refused connection is
/// "Connection Failed: Connect error: Connection refused (os error 111)", which is a log line, not
/// something to put in front of someone trying to sign in.
fn transport_reason(t: &ureq::Transport) -> String {
    use ureq::ErrorKind;
    match t.kind() {
        ErrorKind::Dns => "cannot find that server, check the address".into(),
        ErrorKind::ConnectionFailed => "cannot reach that server, check the address and that it is running".into(),
        ErrorKind::TooManyRedirects => "that server keeps redirecting, check the address".into(),
        ErrorKind::InvalidUrl | ErrorKind::UnknownScheme | ErrorKind::InvalidProxyUrl => "that does not look like a server address".into(),
        ErrorKind::Io => "the connection dropped, try again".into(),
        _ => "the server did not answer, try again".into(),
    }
}

fn json<T: DeserializeOwned>(r: ureq::Response) -> Result<T, CoreError> {
    r.into_json().map_err(|e| CoreError::Internal(e.to_string()))
}

pub fn post(server: &str, token: Option<&str>, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, CoreError> {
    let mut r = agent().post(&format!("{}{path}", http_base(server)));
    if let Some(t) = token {
        r = r.set("Authorization", &format!("Bearer {t}"));
    }
    json(r.send_json(body).map_err(map_err)?)
}

pub fn put(server: &str, token: &str, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, CoreError> {
    json(agent().put(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).send_json(body).map_err(map_err)?)
}

pub fn get_json(server: &str, token: &str, path: &str) -> Result<serde_json::Value, CoreError> {
    get(server, token, path)
}

pub fn delete(server: &str, token: &str, path: &str) -> Result<(), CoreError> {
    agent().delete(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?;
    Ok(())
}

fn get<T: DeserializeOwned>(server: &str, token: &str, path: &str) -> Result<T, CoreError> {
    json(agent().get(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?)
}


/// One file, up. The body is the bytes; the name and the type ride in headers so the server never parses a multipart
/// body for a route that only ever carries one file.
pub fn upload(server: &str, token: &str, channel: i64, name: &str, mime: &str, bytes: &[u8]) -> Result<serde_json::Value, CoreError> {
    let r = agent()
        .post(&format!("{}/api/channels/{channel}/files", http_base(server)))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", mime)
        .set("X-Koko-Name", name);
    json(r.send_bytes(bytes).map_err(map_err)?)
}

/// A signed download, fetched without a token: the signature is the credential and it is already in the path.
pub fn download(server: &str, path: &str) -> Result<Vec<u8>, CoreError> {
    use std::io::Read;
    let mut out = Vec::new();
    agent()
        .get(&format!("{}{path}", http_base(server)))
        .call()
        .map_err(map_err)?
        .into_reader()
        .read_to_end(&mut out)
        .map_err(|e| CoreError::Internal(e.to_string()))?;
    Ok(out)
}

/// The attachments on a channel's messages. The server answers with `message_id` rather than `id`, because what a
/// client holds for a message is its id.
pub fn channel_files(server: &str, token: &str, channel: i64) -> Result<Vec<koko_protocol::Attachment>, CoreError> {
    let v: Vec<serde_json::Value> = get(server, token, &format!("/api/channels/{channel}/files"))?;
    Ok(v.into_iter()
        .filter_map(|j| {
            Some(koko_protocol::Attachment {
                id: j["message_id"].as_i64()?,
                name: j["name"].as_str()?.to_string(),
                mime: j["mime"].as_str()?.to_string(),
                size: j["size"].as_i64()?,
                sha256: j["sha256"].as_str()?.to_string(),
            })
        })
        .collect())
}

/// The messages either side of one id, for a jump to a message that is not in the window.
pub fn history_around(server: &str, token: &str, channel: i64, around: i64, half: usize) -> Result<Vec<Message>, CoreError> {
    get(server, token, &format!("/api/channels/{channel}/messages?around={around}&limit={half}"))
}

pub fn signed_url(server: &str, token: &str, message_id: i64) -> Result<String, CoreError> {
    let v = get_json(server, token, &format!("/api/attachments/{message_id}/url"))?;
    Ok(v["url"].as_str().unwrap_or_default().to_string())
}

pub fn auth(server: &str, register: bool, username: &str, password: &str) -> Result<TokenReply, CoreError> {
    let v = post(server, None, if register { "/api/register" } else { "/api/login" }, &serde_json::json!({ "username": username, "password": password }))?;
    serde_json::from_value(v).map_err(|e| CoreError::Internal(e.to_string()))
}

pub fn state(server: &str, token: &str) -> Result<State, CoreError> {
    get(server, token, "/api/state")
}

pub fn history(server: &str, token: &str, channel: i64, before: Option<i64>, limit: usize) -> Result<Vec<Message>, CoreError> {
    let q = before.map(|b| format!("&before={b}")).unwrap_or_default();
    get(server, token, &format!("/api/channels/{channel}/messages?limit={limit}{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls() {
        assert_eq!(ws_url("http://localhost:8080/"), "ws://localhost:8080/ws");
        assert_eq!(ws_url("https://chat.example.com"), "wss://chat.example.com/ws");
        assert_eq!(ws_url("chat.example.com"), "wss://chat.example.com/ws", "bare hosts default to TLS");
        assert_eq!(http_base(" http://10.0.0.2:8080/ "), "http://10.0.0.2:8080");
    }
}
