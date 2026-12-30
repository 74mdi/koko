//! A revoked session stops working, over the socket it already holds.
//!
//! Before this, the server looked a token up once, at hello, and then trusted the connection: a session could be
//! deleted and the client that held it kept writing messages. That is the worst shape of this bug - the server told
//! the person the session was gone and kept taking its writes - and it was found the only way it could be, by
//! photographing an app whose session had been revoked and reading a message it posted afterwards.
//!
//! Two separate guarantees, proved separately:
//!  1. a logout closes the sockets that token was using, so the client finds out rather than sitting there;
//!  2. the token is checked on every frame, so a socket that survives anyway cannot write.
//! Run with: cargo test -p koko-server --test revoke -- --nocapture

use futures_util::{SinkExt, StreamExt};
use koko_protocol::{decode, encode, ClientMsg, ServerMsg};
use koko_server::{router, AppState};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_tungstenite::tungstenite::Message as T;

type Sock = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Fixture {
    st: Arc<AppState>,
    addr: std::net::SocketAddr,
    url: String,
    ta: String,
    cid: i64,
}

async fn fixture() -> Fixture {
    let db = koko_db::Db::open(":memory:").unwrap();
    db.register("alice", "password1").unwrap();
    let ta = db.login("alice", "password1").unwrap();
    let a = db.uid_of("alice").unwrap();
    let sid = db.create_server(a, "home").unwrap();
    let cid = db.state(a).unwrap().servers[0].channels[0].id;
    let _ = sid;
    let st = Arc::new(AppState::new(db, false));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let url = format!("ws://{addr}/ws");
    let app = router(st.clone()).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    Fixture { st, addr, url, ta, cid }
}

/// A tiny HTTP/1.1 client: no client crate in this workspace, and the logout route is what a real client calls.
async fn status(addr: std::net::SocketAddr, method: &str, path: &str, token: &str) -> u16 {
    let mut s = tokio::net::TcpStream::connect(addr).await.expect("connect");
    let req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nAuthorization: Bearer {token}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut raw = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), s.read_to_end(&mut raw)).await.expect("timeout").expect("read");
    let head = String::from_utf8_lossy(&raw).to_string();
    head.split_whitespace().nth(1).and_then(|c| c.parse().ok()).expect("no status line")
}

async fn connect(f: &Fixture) -> Sock {
    let (mut s, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    s.send(T::Binary(encode(&ClientMsg::Hello { token: f.ta.clone(), last_seen: 0 }))).await.unwrap();
    match recv(&mut s).await {
        ServerMsg::Welcome { .. } => s,
        other => panic!("expected Welcome, got {other:?}"),
    }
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

fn send_msg(cid: i64, client_id: &str, text: &str) -> ClientMsg {
    ClientMsg::Send { channel_id: cid, client_id: client_id.into(), content: text.into(), reply_to: None }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_logout_closes_the_socket_the_session_was_using() {
    let f = fixture().await;
    let mut a = connect(&f).await;
    // The socket works before the logout, so a failure afterwards is the revocation and not a socket that never
    // carried anything.
    a.send(T::Binary(encode(&send_msg(f.cid, "c1", "before")))).await.unwrap();
    assert!(matches!(recv(&mut a).await, ServerMsg::Ack { .. }), "the socket did not work before the revocation");

    assert_eq!(status(f.addr, "POST", "/api/logout", &f.ta).await, 200, "logout did not answer 200");
    assert!(f.st.db.user_for_token(&f.ta).is_none(), "the token still resolves to a user after a logout");

    // The socket the client was holding has to end, not sit there looking connected.
    let next = tokio::time::timeout(Duration::from_secs(10), a.next()).await.expect("the socket stayed open after the logout");
    assert!(
        next.is_none() || matches!(next, Some(Ok(T::Close(_))) | Some(Err(_))),
        "expected the socket to close, got {next:?}"
    );

    // And a client that reconnects with the dead token is refused at hello.
    let (mut b, _) = tokio_tungstenite::connect_async(&f.url).await.unwrap();
    b.send(T::Binary(encode(&ClientMsg::Hello { token: f.ta.clone(), last_seen: 0 }))).await.unwrap();
    match recv(&mut b).await {
        ServerMsg::Error { code, .. } => assert_eq!(code, "auth"),
        other => panic!("a revoked token was let in: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_socket_that_survives_the_revocation_cannot_write() {
    let f = fixture().await;
    let mut a = connect(&f).await;
    a.send(T::Binary(encode(&send_msg(f.cid, "c1", "before")))).await.unwrap();
    assert!(matches!(recv(&mut a).await, ServerMsg::Ack { .. }));

    // Revoked behind the hub's back, so this is the frame check alone: the socket is still open and this proves the
    // write path refuses it, rather than leaning on the close.
    f.st.db.revoke(&f.ta).unwrap();
    a.send(T::Binary(encode(&send_msg(f.cid, "c2", "after")))).await.unwrap();
    match recv(&mut a).await {
        ServerMsg::Error { code, .. } => assert_eq!(code, "auth"),
        other => panic!("a revoked session wrote on an open socket: {other:?}"),
    }
}
