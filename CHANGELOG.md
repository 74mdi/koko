# Changelog

## Unreleased

- A second server in TypeScript on Bun (`koko-server-bun`). Rust stays canonical. Both pass the same 106 black-box tests, and a database file opens in either. No Web Push in the Bun one.
- The website and web client are on Cloudflare Pages, with an "Open web app" button on the landing page.
- iPhone: themes and accents (same palettes as the other clients, saved on your account), a members screen with make admin, remove admin and remove from server. Compiled in CI, never run on a device.
- Android: placeholder rows while a channel's first page loads (seen on an emulator with the server paused), Compose UI tests in CI.

## v3

- Android: older messages load as you scroll up. A members button and sheet on narrow screens. A search icon that searches the open channel (cached messages only).
- iPhone: search in a channel, new server, join with a code, message someone, new channel, invite code. Live updates, local alerts while the app runs, settings, reply, edit and delete. Still unsigned, still never run on a device.
- Desktop: tray icon on Windows and macOS, closing the window hides it there. Linux has none. A "restoring your session" screen instead of a flash of the sign-in form. Tray and loading screen have not been seen running on Windows or macOS.

## v2

- Android app, iPhone app (unsigned .ipa), desktop notifications and start-at-login, Windows and macOS config folders, docs and README rewritten.
