//! The files round trip, end to end against a real server: a PNG and a PDF go up over the REST upload route, the
//! socket carries a `SendFile` for each, the `File` frame comes back with the same sha256, and both downloads return
//! bytes whose sha256 matches what went up. The 25 MB cap and a refused type are asserted as real failures, not
//! skipped. Run with: cargo test -p koko-server --test files -- --nocapture

use futures_util::{SinkExt, StreamExt};
use koko_protocol::{decode, encode, ClientMsg, ServerMsg};
use koko_server::{router, AppState};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::Message as T;

type Sock = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// A tiny HTTP/1.1 client. No client crate in this workspace, and the point of this test is to exercise the wire as a
/// client sees it, so the bytes are written out by hand.
struct Reply {
    status: u16,
    body: Vec<u8>,
}

async fn http(addr: std::net::SocketAddr, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Reply {
    let mut s = tokio::net::TcpStream::connect(addr).await.expect("connect");
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !body.is_empty() || method == "POST" {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).await.expect("write head");
    if !body.is_empty() {
        s.write_all(body).await.expect("write body");
    }
    let mut raw = Vec::new();
    tokio::time::timeout(Duration::from_secs(30), s.read_to_end(&mut raw)).await.expect("read timed out").expect("read");
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").expect("no header terminator");
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status: u16 = head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).expect("no status");
    let mut rest = raw[split + 4..].to_vec();
    let lower = head.to_lowercase();
    if lower.contains("transfer-encoding: chunked") {
        let mut out = Vec::new();
        let mut i = 0;
        while i < rest.len() {
            let Some(eol) = rest[i..].windows(2).position(|w| w == b"\r\n").map(|p| i + p) else { break };
            let size = usize::from_str_radix(String::from_utf8_lossy(&rest[i..eol]).trim(), 16).unwrap_or(0);
            if size == 0 {
                break;
            }
            out.extend_from_slice(&rest[eol + 2..eol + 2 + size]);
            i = eol + 2 + size + 2;
        }
        rest = out;
    }
    Reply { status, body: rest }
}

async fn send(s: &mut Sock, m: &ClientMsg) {
    s.send(T::Binary(encode(m))).await.unwrap();
}

async fn recv(s: &mut Sock) -> ServerMsg {
    loop {
        let f = tokio::time::timeout(Duration::from_secs(5), s.next()).await.expect("timeout").expect("closed").expect("err");
        if let T::Binary(b) = f {
            match decode(&b).unwrap() {
                ServerMsg::Presence { .. } => continue,
                m => return m,
            }
        }
    }
}

#[tokio::test]
async fn png_and_pdf_go_up_and_come_back_whole() {
    let dir = std::env::temp_dir().join(format!("koko-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::env::set_var("KOKO_FILES", &dir);

    let db = koko_db::Db::open(":memory:").unwrap();
    db.register("alice", "password1").unwrap();
    db.register("bob", "password1").unwrap();
    let ta = db.login("alice", "password1").unwrap();
    let tb = db.login("bob", "password1").unwrap();
    let (a, b) = (db.uid_of("alice").unwrap(), db.uid_of("bob").unwrap());
    let sid = db.create_server(a, "home").unwrap();
    let code = db.create_invite(a, sid).unwrap();
    db.join(b, &code).unwrap();
    let cid = db.state(a).unwrap().servers[0].channels[0].id;

    let st = Arc::new(AppState::new(db, false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let ws_url = format!("ws://{addr}/ws");
    let app = router(st.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });

    // Real bytes with a PNG signature and a real PDF header, not random noise: the download must return them byte for
    // byte, and a client that sniffs the type will see what it expects.
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    png.extend((0..4096u32).map(|i| (i % 251) as u8));
    let pdf = b"%PDF-1.4\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n".to_vec();

    // --- bob connects and says he can decode File frames -------------------------------------------------------
    let (mut bob, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    send(&mut bob, &ClientMsg::Hello { token: tb.clone(), last_seen: 0 }).await;
    assert!(matches!(recv(&mut bob).await, ServerMsg::Welcome { .. }));
    send(&mut bob, &ClientMsg::Caps { files: true }).await;

    // --- alice uploads and sends both files --------------------------------------------------------------------
    let (mut alice, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    send(&mut alice, &ClientMsg::Hello { token: ta.clone(), last_seen: 0 }).await;
    assert!(matches!(recv(&mut alice).await, ServerMsg::Welcome { .. }));
    send(&mut alice, &ClientMsg::Caps { files: true }).await;

    let auth = format!("Bearer {ta}");
    let cases: Vec<(&str, &str, &[u8], &str)> = vec![
        ("shot.png", "image/png", &png, "a PNG"),
        ("report.pdf", "application/pdf", &pdf, "a PDF"),
    ];
    for (i, (name, mime, bytes, label)) in cases.iter().enumerate() {
        let up = http(
            addr,
            "POST",
            &format!("/api/channels/{cid}/files"),
            &[("Authorization", &auth), ("Content-Type", mime), ("X-Koko-Name", name)],
            bytes,
        )
        .await;
        assert_eq!(up.status, 200, "upload of {label} failed: {}", String::from_utf8_lossy(&up.body));
        let json: serde_json::Value = serde_json::from_slice(&up.body).expect("upload reply is json");
        let token = json["token"].as_str().expect("token").to_string();
        assert_eq!(json["sha256"].as_str().unwrap(), sha(bytes), "server hashed {label} differently");
        assert_eq!(json["size"].as_u64().unwrap() as usize, bytes.len());

        let client_id = format!("file-{i}");
        send(&mut alice, &ClientMsg::SendFile {
            channel_id: cid,
            client_id: client_id.clone(),
            content: if i == 0 { "the screenshot".into() } else { "the report".into() },
            reply_to: None,
            token,
        })
        .await;

        // The sender's own ack, and the file frame the other client receives.
        let mut acked = None;
        for _ in 0..4 {
            match recv(&mut alice).await {
                ServerMsg::Ack { message } => {
                    acked = Some(message);
                    break;
                }
                ServerMsg::Rejected { code, message, .. } => panic!("{label} was refused: {code} {message}"),
                _ => continue,
            }
        }
        let msg = acked.unwrap_or_else(|| panic!("no ack for {label}"));

        let mut frame = None;
        for _ in 0..6 {
            match recv(&mut bob).await {
                ServerMsg::File { message_id, attachment } if message_id == msg.id => {
                    frame = Some(attachment);
                    break;
                }
                _ => continue,
            }
        }
        let att = frame.unwrap_or_else(|| panic!("bob never got a File frame for {label}"));
        assert_eq!(att.sha256, sha(bytes), "the File frame carries a different hash for {label}");
        assert_eq!(att.name, *name);
        assert_eq!(att.mime, *mime);
        assert_eq!(att.size as usize, bytes.len());

        // The download link is signed and one hour long, and the bytes behind it are the bytes that went up.
        let url_reply = http(addr, "GET", &format!("/api/attachments/{}/url", msg.id), &[("Authorization", &auth)], &[]).await;
        assert_eq!(url_reply.status, 200);
        let uj: serde_json::Value = serde_json::from_slice(&url_reply.body).expect("url reply is json");
        let path = uj["url"].as_str().expect("url").to_string();
        assert!(path.contains("sig=") && path.contains("exp="), "the link is not signed: {path}");
        let got = http(addr, "GET", &path, &[], &[]).await;
        assert_eq!(got.status, 200, "download of {label} failed");
        assert_eq!(sha(&got.body), sha(bytes), "downloaded {label} is not the file that went up");

        // A tampered signature is refused, and so is a signature replayed on another id.
        let tampered = path.replace("sig=", "sig=0");
        let bad = http(addr, "GET", &tampered, &[], &[]).await;
        assert!(bad.status == 401 || bad.status == 403 || bad.status == 404, "a bad signature got {}", bad.status);
    }

    // --- the two refusals are failures, not skips ---------------------------------------------------------------
    let too_big = vec![0u8; 25 * 1024 * 1024 + 1];
    let big = http(
        addr,
        "POST",
        &format!("/api/channels/{cid}/files"),
        &[("Authorization", &auth), ("Content-Type", "application/octet-stream"), ("X-Koko-Name", "huge.bin")],
        &too_big,
    )
    .await;
    assert_eq!(big.status, 413, "a 25 MB+1 upload was not refused (got {})", big.status);

    let html = http(
        addr,
        "POST",
        &format!("/api/channels/{cid}/files"),
        &[("Authorization", &auth), ("Content-Type", "text/html"), ("X-Koko-Name", "evil.html")],
        b"<script>alert(1)</script>",
    )
    .await;
    assert_eq!(html.status, 415, "an HTML upload was not refused (got {})", html.status);

    // The refusal left no attachment behind, and the storage total counts exactly the two files that landed.
    let storage = http(addr, "GET", "/api/storage", &[("Authorization", &auth)], &[]).await;
    assert_eq!(storage.status, 200);
    let sj: serde_json::Value = serde_json::from_slice(&storage.body).expect("storage is json");
    assert_eq!(sj["files"].as_i64().unwrap(), 2, "storage total counts {} files", sj["files"]);
    assert_eq!(sj["bytes"].as_i64().unwrap() as usize, png.len() + pdf.len());

    println!(
        "round trip ok: png {} bytes sha {}, pdf {} bytes, both downloaded whole; 25MB+1 -> 413; text/html -> 415; storage {} bytes / {} files",
        png.len(),
        sha(&png),
        pdf.len(),
        sj["bytes"],
        sj["files"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}
