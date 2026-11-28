# Koko

Koko comes from "coucou", the friendly French hello.

A small Discord-style chat app. Servers, channels, direct messages, invites and simple roles. Accounts are a username and a password. There are no profiles, avatars, display names or nicknames.

## No end-to-end encryption in v1

Messages are not end-to-end encrypted in v1. The server stores message text in plain form in SQLite, and whoever runs the server can read it. Use TLS in front of the server (a reverse proxy such as Caddy or nginx), because passwords and tokens cross the wire. Passwords are hashed with Argon2 on the server. End-to-end encryption is planned work, not shipped work.

## What is in the repo

| Path | What it is | State |
| --- | --- | --- |
| `koko-protocol` | Wire types, MessagePack frames over WebSocket, JSON over REST | works, tested |
| `koko-core` | Username and message rules shared by every part | works, tested |
| `koko-db` | SQLite (WAL) storage, Argon2 accounts | works, tested |
| `koko-server` | axum + tokio server, `/ws` realtime, REST, rate limits, optional CORS, optional push (`--features push`) | works, tested |
| `koko-client-core` | Client logic: REST, WebSocket, resume, outbox, local cache | works, tested end to end |
| `koko-ui`, `koko-client` | Desktop client in iced, four themes | works, tested live under Xvfb |
| `koko-ffi` | UniFFI bindings of the client core for Kotlin | Kotlin binding generated, not yet compiled with Gradle |
| `design/` | One design system (tokens, icons, Paper Mono) for every client | generated outputs checked by `gen.py --check` |
| `web/` | SvelteKit static site and web client | see its own README |

Not done yet: Android app, Docker image tested on a host, CI run on GitHub, tray and desktop notifications. See `NEXT.md` for the exact stop point.

## Build and run

Requirements: Rust stable, a C compiler (SQLite is bundled), curl. Details and a curl walkthrough are in `README-RUN.txt`.

    cargo test --workspace
    cargo build --release -p koko-server
    KOKO_BIND=127.0.0.1:8080 KOKO_DB=koko.db ./target/release/koko-server

Server settings (environment variables):

- `KOKO_BIND` address to listen on, default `0.0.0.0:8080`
- `KOKO_DB` SQLite file, default `koko.db`
- `KOKO_TRUST_PROXY=1` read the client IP from `X-Forwarded-For`; only behind your own proxy
- `KOKO_CORS_ORIGIN` origins allowed to call the API from a browser, comma separated, or `*`. Off by default. Needed when the web client is hosted on a different origin than the server. Tokens are sent in a header, not in cookies.
- `KOKO_VAPID_SUBJECT` contact URI for Web Push (`mailto:...`); only with `--features push`

Push notifications (UnifiedPush and Web Push, offline users only, minimal payload) are compiled in with `cargo build --release -p koko-server --features push`. Details in `web/docs/api.md`.

Desktop client: `cargo run --release -p koko-client`.

## Resource budgets

Server idle under 30 MB, desktop client under 80 MB. Measured in a 1 CPU sandbox: run `scripts/bench.sh` to print server idle and peak RSS, desktop idle 23 to 24 MB RSS with the software renderer. Android numbers are not measured because there is no emulator or device here.

## License

MIT. Paper Mono is SIL OFL 1.1, see `design/fonts/OFL.txt`.

## Upgrading from Cord

Koko was called Cord. `CORD_*` environment variables still work (`KOKO_*` wins), and `cord.db`, the desktop data folder and the web storage are migrated on first start. Details in `web/docs/configuration.md`. The binaries are now `koko-server` and `koko-client`.
