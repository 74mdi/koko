//! Put messages into a channel from the command line, as a named user.
//!
//! The server only accepts a message over its websocket, so a test that needs "someone else said something" has no
//! REST call to make. This binary is that someone else: it signs in (or registers), waits for the state, finds the
//! channel by name, and sends what it was given. It exists for the simulator job and the desktop harness, and it is
//! not shipped to anyone.
//!
//!   koko-seed <server> <user> <password> <channel> <message>...

use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 5 {
        eprintln!("usage: koko-seed <server> <user> <password> <channel> <message>...");
        std::process::exit(2);
    }
    let (server, user, password, channel) = (args[0].clone(), args[1].clone(), args[2].clone(), args[3].clone());
    let messages: Vec<String> = args[4..].to_vec();

    let core = match koko_client_core::Core::open(None, false) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("seed: could not open the core: {e}");
            std::process::exit(1);
        }
    };
    // Sign in, and only register if there is no such user: asking to register an existing name is an error, and a
    // seeding tool that fails because the account it needs already exists is a tool that breaks on its second run.
    if let Err(first) = core.block_on(core.sign_in(server.clone(), user.clone(), password.clone(), false)) {
        if let Err(second) = core.block_on(core.sign_in(server, user, password, true)) {
            eprintln!("seed: sign in failed: {first}; register failed: {second}");
            std::process::exit(1);
        }
    }

    let deadline = Instant::now() + Duration::from_secs(20);
    let id = loop {
        if let Some(st) = core.state() {
            if let Some(id) = st.servers.iter().flat_map(|s| s.channels.iter()).find(|c| c.name == channel).map(|c| c.id) {
                break id;
            }
        }
        if Instant::now() > deadline {
            eprintln!("seed: no channel named {channel} within 20s");
            std::process::exit(1);
        }
        std::thread::sleep(Duration::from_millis(200));
    };

    for m in &messages {
        match core.send(id, m, None) {
            Ok(_) => println!("seed: sent {m:?} to #{channel} ({id})"),
            Err(e) => {
                eprintln!("seed: send failed: {e}");
                std::process::exit(1);
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    std::thread::sleep(Duration::from_millis(500));
}
