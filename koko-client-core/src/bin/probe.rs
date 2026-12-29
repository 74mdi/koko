//! Watch a session from the outside and print every event with the time it happened.
//!
//! The iOS app ended its own session about a minute after signing in, with nobody touching it, and the frame that
//! showed it was the login screen. The sign-out decision is in the shared core, so it can be watched from a plain
//! binary against a plain server - no simulator, no runner, no queue. This is that binary: it signs in, opens a
//! channel the way a chat screen does, and prints every event until the time is up.
//!
//!   koko-probe <server> <user> <password> <seconds> [channel]

use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 4 {
        eprintln!("usage: koko-probe <server> <user> <password> <seconds> [channel]");
        std::process::exit(2);
    }
    let (server, user, password) = (args[0].clone(), args[1].clone(), args[2].clone());
    let seconds: u64 = args[3].parse().unwrap_or(90);
    let want = args.get(4).cloned();

    let start = Instant::now();
    let stamp = |s: String| println!("{:>6.1}s {s}", start.elapsed().as_secs_f64());

    let core = match koko_client_core::Core::open(None, false) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("probe: could not open the core: {e}");
            std::process::exit(1);
        }
    };

    // A thread that prints events as they arrive, the way a client's event switch receives them.
    {
        let mut rx = core.subscribe();
        std::thread::spawn(move || {
            let began = Instant::now();
            loop {
                match rx.blocking_recv() {
                    Ok(e) => println!("{:>6.1}s event: {e:?}", began.elapsed().as_secs_f64()),
                    Err(_) => break,
                }
            }
        });
    }

    let (server2, user2, password2) = (server.clone(), user.clone(), password.clone());
    if let Err(e) = core.block_on(core.sign_in(server, user, password, false)) {
        stamp(format!("sign in failed: {e}"));
        std::process::exit(1);
    }
    stamp("signed in".into());

    // Wait for the state, then open the channel the way a chat screen does and mark it read.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut opened = false;
    while Instant::now() < deadline {
        if let Some(st) = core.state() {
            if let Some(ch) = st
                .servers
                .iter()
                .flat_map(|s| s.channels.iter())
                .find(|c| want.as_ref().map(|w| &c.name == w).unwrap_or(true))
            {
                let id = ch.id;
                core.set_foreground(Some(id));
                stamp(format!("opened channel {id}, foreground set"));
                if let Ok(page) = core.block_on(core.page(id, None, 100)) {
                    stamp(format!("page of {} messages", page.len()));
                }
                opened = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if !opened {
        stamp("no channel to open".into());
    }

    // The app's shape when a person leaves a chat: the screen goes away and the core is told there is no
    // foreground channel. If that is what kills the session, it happens here.
    if std::env::var_os("KOKO_PROBE_LEAVE").is_some() {
        std::thread::sleep(Duration::from_secs(10));
        core.set_foreground(None);
        stamp("left the channel; foreground cleared".into());
    }

    // Sit there, like the app with nobody touching it.
    let end = Instant::now() + Duration::from_secs(seconds);
    let mut next_report = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(500));
        if Instant::now() >= next_report {
            stamp(format!("still here; signed in: {}", core.state().is_some()));
            next_report = Instant::now() + Duration::from_secs(15);
        }
    }
    stamp(format!("idle finished; still signed in: {}", core.state().is_some()));

    // The app's other shape: the session ends, the app shows its login screen, and the person signs in again.
    // If the second sign-in hangs, the screen sits on "signing in..." for ever, which is exactly what two identical
    // frames a minute apart looked like in the simulator. This is the check for that.
    if std::env::var_os("KOKO_PROBE_SIGN_OUT").is_some() {
        stamp("signing out".into());
        match core.block_on(core.sign_out()) {
            Ok(()) => stamp("signed out".into()),
            Err(e) => stamp(format!("sign out failed: {e}")),
        }
        std::thread::sleep(Duration::from_secs(2));
        stamp("signing in again".into());
        match core.block_on(core.sign_in(server2.clone(), user2.clone(), password2.clone(), false)) {
            Ok(()) => stamp("signed in again".into()),
            Err(e) => stamp(format!("second sign in failed: {e}")),
        }
        let again = Instant::now() + Duration::from_secs(20);
        while Instant::now() < again {
            std::thread::sleep(Duration::from_millis(500));
        }
        stamp(format!("second session alive: {}", core.state().is_some()));
    }
}
