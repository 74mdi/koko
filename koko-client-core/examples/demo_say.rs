//! Sends one message as an existing user, for live demos: demo_say URL USER CHANNEL_ID TEXT
use koko_client_core::Core;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = Core::open(None, true).unwrap();
    c.sign_in(a[1].clone(), a[2].clone(), "password123".into(), false).await.unwrap();
    c.send(a[3].parse().unwrap(), &a[4], None).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
}
