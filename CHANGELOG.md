# Changelog

## Unreleased

- web: revoke and delete. The web client's server settings can revoke the invite code it just made, revoke every code on the server (two clicks), and list the webhooks on each channel with a delete next to each. Same routes as Android. Driven in a browser by the new `web/e2e/settings.mjs`: the hook listed and deleted, an invite revoked and the server then refusing it, and every code killed including one made elsewhere. svelte-check is clean.
- A webhook's URL is built by the server now, from `KOKO_PUBLIC_URL` when the deployment sets one and from the request's host otherwise. Before, the client prefixed its own address, so the URL copied from the emulator was the emulator's view of the server and worked nowhere else. The create reply carries `url`; `path` stays for older clients.
- A bot account is out of user search and cannot be the target of a DM, in both servers. The member list was the visible half of one fault: every place that decided "is this a person" by looking for a webhook row, or by not looking at all, handed a script's account to people. A bot has no way to read a DM, so `/api/dms` answers as if the user is not there, and `@` suggestions and user search leave bots out. Found by grepping both servers for the same shape after the device run below.
- Android: an invite link can be revoked. The code shown in server settings gets a revoke button, and "revoke every code" (two taps) kills every code on the server, which is the only way to take back a link that was pasted somewhere and is no longer on screen.
- `GET /api/channels/:id/webhooks`, admins and owners only, returns id, name and when the hook was made. Never the secret: the database keeps only its hash, so the URL stays shown-once. Both servers, conformance test included.
- Android: server settings lists the webhooks on each channel with a trash next to it, so a hook made with `/webhook` can be removed from the app instead of by hand against the API.
- Invite codes can be taken back. `POST /api/servers/:id/invites/delete` kills one code by name, or every code on the server when the body leaves `code` out; admins and owners only. Both servers, with a conformance test and a unit test. A code that joins forever with no way to kill it is a permanent way in, so the route lands before the app button that uses it.
- Android: a server with no categories showed every channel twice in its settings, once as an editable row and once as a plain "# name" line under it. The read-only label was hanging off the category-chips branch, so it rendered for admins too. Seen on the released 4.3.12 APK, fixed by branching on admin instead.
- Android: "no server has that invite code" outlived the add-a-server sheet and came back as a banner over the channel a minute later. The sheet shows its own error, so it clears it on close now. Seen on the released 4.3.12 APK.
- A webhook no longer shows up as a member of the server. It posts as a bot account, and the member list and the mention suggestions now leave bot accounts out, in both servers. That held only while the hook existed: deleting the hook used to hand its bot back to the member list, which is how the device run found "devhook" sitting in Members after the trash was tapped. Bots are recognised by their account marker now, so a deleted hook's bot stays out.
- A server that is not there says so in words: "cannot reach that server, check the address and that it is running" instead of ureq's "Connection Failed: Connect error: Connection refused (os error 111)". Found on the device, where the raw text was what a person saw when they typed a wrong address.
- Android: a channel with no messages says "no messages yet" instead of showing a blank page, which read as broken on a fresh server. Creating or joining a server opens its first channel instead of leaving you on the list. Settings shows the build, and the crash report starts with it. The sign-in form starts at the server you used last instead of a placeholder emulator address. Seen on the Android 14 test machine, screenshots in the report.
- Android crash handling that reports back. From Android 11 the app asks the system how the last run ended, so a crash counts as one and closing the app does not; before, a crash after 8 seconds was invisible and a quick swipe away counted as a crash. The crash text is kept on the device and shown in settings with a copy button. The core writes its panic message to `rust-panic.txt` before aborting, so a Rust crash is readable too. Unit tested, compiled in CI, not yet run on a device.
- Android: two crashes found by reading the code. A UnifiedPush message arriving while the app was closed asked for a foreground service from the background, which Android 12+ refuses, and that refusal was uncaught. An invalidated Keystore (a lock screen change or a restore) threw while reading the session and took the start down; it now reads as signed out.
- Core: a message that arrives in the channel you are looking at could leave an unread badge on it. The count now stays at zero for the channel on screen, and the read is sent again if the server still counted it. This was behind a test that failed now and then on a busy CI runner.

- Leave a server on every client. The owner can delete a server instead, by typing its name. It removes every channel and message for everyone. Both servers have the new `POST /api/servers/:id/delete`.
- Desktop updates itself. Windows builds and AppImages check on start and daily, download after you click, check the SHA256SUMS hash, and install on the next launch. Other installs get a link. Releases are not code-signed. Only tested on Linux with a stand-in AppImage, never on Windows.
- Markdown, right-to-left text and a username on every message on all clients. Settings are grouped. Unread counts no longer double count a live message.
- Desktop packages: `.deb`, `.rpm` for Fedora, AppImage, Flatpak bundle, Arch PKGBUILDs, and a Windows installer (Start menu entry, optional desktop shortcut, dark wizard images). Linux packages add an app menu entry and icons. CI installs the deb, rpm and Arch packages in clean containers, installs the Windows one on a runner and checks the shortcuts, and installs the Flatpak. The AppImage is unpacked and checked, not run. The PKGBUILDs are not on the AUR (that needs an AUR account).
- Tray icon on Linux too (StatusNotifierItem, no GTK). Windows and macOS use the same koko icon now. The Linux tray was unit tested only, never seen in a real panel.
- Version is 0.4.0, matching the v4 tag.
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
