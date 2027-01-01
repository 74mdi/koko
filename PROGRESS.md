# Progress

What is built, what is proven, and what is still a guess. Each claim here names the evidence that backs it,
so a later run starts from the evidence instead of from scratch. Nothing in this file is a promise about a
platform nobody has run on.

## Where the clients stand (2026-12-29)

- **Desktop**: builds on Linux, Windows and macOS in CI. Published binaries carry the local-time fix
  (v4.3.31), the day line (v4.3.32) and the new-messages pill (v4.3.33). Frames for the last two were taken
  from the published Linux binary of each release, not from a local build.
- **Android**: built and tested in CI; the APK ships on every release.
- **iOS**: runs in a simulator, never on a phone. The nightly `ios.yml` run boots the app, signs in, opens a
  channel and photographs it, and run 52913145256 (31 Dec) photographed the chat with a message carrying a file,
  drawn as a card (`ios-file-card.png`). That run also found a crash: a reload with a file message in the channel
  aborted the app out of `-[UITableView _contentOffsetForScrollingToRowAtIndexPath:]`, fixed in v4.3.52 with seven
  tests that run under `cd ios && swift test`. **The iOS app has never run on a phone** - the published `.ipa` has
  no signature and no provisioning profile, and `docs/ios-install.md` says what an install would take. Nothing here
  has exercised the root-swap change (9cf7882) that I can point at, and a compile is not a run.

## The iOS unit tests, and the two independent reasons they never ran (2026-12-31)

Nothing in `ios.yml` ever executed a unit test, and two separate faults had to be fixed before one could:

1. The `kokoTests` target in `ios/project.yml` never had `SWIFT_INCLUDE_PATHS` for the generated FFI module, so the test target could not resolve `koko_ffiFFI` and every test build was cancelled.
2. The reuse test built its fixture with `UIImage(systemName:)`, which is iOS 13 while the app targets iOS 12, so even with the include path the target could not compile.

Either one alone produced the same silence, and the test step's `xcodebuild test ... | tail -60` reported `tail`'s exit status, so the job went green through both. The lesson worth keeping: fixing only the first would have produced a green job with no tests in it, and it would have been believed.

## Feature gaps, named

These are missing features, not defects, and they are written down so they get planned rather than rediscovered
as "nothing to fix" later.

- **Files and media: absent everywhere, not just on the desktop.** No upload route on the server, no file picker
  or attachment card in the desktop, no attach action in the Android or iOS app, nothing in the web client
  either - `rg -i 'upload|attachment'` returns nothing across `koko-server`, `koko-ui`, `android`, `ios` and
  `web/src/lib`. This is Phase 2 milestone B in the project's own list ("files/media"). The desktop is not
  behind the other clients here; every client is behind the server, and the server has nothing either.
- **Voice and video** are the flagged Phase 2 milestone C, and are absent for the same reason.

## Open questions, with numbers

- **A channel's memory is set by how many rows it draws, not by how many pictures it holds.** Measured on the
  desktop client with 320x240 images, one line per second, same binary and window: **55,536 KB** with no files,
  **91,684 KB** at sixty rows with pictures (the window bound, 200 messages in the channel), and **583 MB** - 596,572 KB
  to be exact - at the three-hundred-row cap, reached by scrolling one channel to the cap. At the cap the decoded
  handle cache held **218 handles, 66,969,600 bytes** and the process was still at 583 MB, so the cap bounds one of the
  two costs and not the expensive one: about **88%** of that figure is the per-row cost of drawing three hundred rows,
  each row's widget tree plus the rasteriser's own copy of each picture. The cap ships and it is not the fix. The
  design question is therefore not "what should the window size be" - it is "how do we draw only the rows near the
  viewport", and that is the next piece of work, with a before and after measurement of this same number.

- **Answered in v4.3.45: the list draws only the rows near the viewport.** Same harness, same 300 messages with a
  picture each. On the debug build at a 240-row window: **192,592 KB** with 240 rows drawn and 218 handles before,
  **67,236 KB** with 6 rows drawn and 30 handles after. At the 300-row cap: **74,360 KB** after, against 596,572 KB
  before. On the released binaries, which is the number that matters to a person: v4.3.44's client held **93,160 KB**
  at a 120-row window with 120 rows drawn; v4.3.45's holds **34,140 KB** there with 6 rows drawn, and **36,236 KB**
  at a 240-row window. The drawn-row count no longer tracks the window size, which is the part that would otherwise
  keep growing with history. Two things the frames caught and the numbers did not: while the list follows the newest
  message the scrollable reports no scroll of its own, so an offset of 0 there means the end and not the top; and the
  reader's place after a page of older history used to be restored through `Locate`, which cannot answer for a row
  that was never built, so it falls back to an offset from the same heights the band uses. Not proved: a blank strip
  under a human trackpad flick - 24 synthetic jumps of 9,000 px sampled 120 times at 250 ms showed none, but a flick
  with momentum is not a synthetic jump.

- **The history rate limiter, under a real scrollback load.** Loading a channel with 120 messages and scrolling to
  the top produced **3** `rate: slow down` server error frames in the client log, against **120** messages and
  about 100 scroll steps; the paging itself worked (the first view was the newest 50, scrolling pulled the older
  70 in). The limiter that fired is the socket one, `ws:{uid}`, burst 20 with a 5-per-second refill
  (`koko-server/src/ws.rs:162`); the HTTP API has its own, `api:{uid}`, burst 40 at 10 per second
  (`koko-server/src/rest.rs:97`). Not
  loosened: a guard that fires under load and gets logged is the system working. The question is whether 3 refusals
  in a fast scroll is the right rate, and that is a tuning decision to make with a measurement, not a feeling.




- **The Kotlin bindings are checked in.** `android/app/src/main/java/uniffi/koko_ffi/koko_ffi.kt` is generated,
  not built, so adding or renaming anything in `koko-ffi` breaks the Android build with "Unresolved reference"
  until it is regenerated. On 2026-12-29 that was one red `android-tests` run for a one-line Kotlin change. The
  command, from `web/docs/build.md`:

  ```
  cargo build -p koko-ffi --features bindgen
  cargo run -p koko-ffi --features bindgen --bin uniffi-bindgen -- generate \
      --library target/debug/libkoko_ffi.so --language kotlin --out-dir android/core-bindings/generated
  cp android/core-bindings/generated/uniffi/koko_ffi/koko_ffi.kt android/app/src/main/java/uniffi/koko_ffi/koko_ffi.kt
  ```

  The Swift bindings are not checked in: the `ios-ipa` job generates them inside the build, so a Swift change
  needs no binding file but does need a macOS machine to compile at all.
- **The server's error strings are short fragments** (`forbidden`, `not found`, `internal error`, `slow down`).
  They are for the log. Anything a person reads goes through `Refusal` (`koko-client-core/src/refusal.rs`), and
  the tests there fail if a fragment creeps back onto a screen.

## The iOS sign-out, split into its two questions

The report of "it signs out and then it dies" is two questions, and they are answered by different evidence.

1. **Why did the session end?** Unanswered. Candidates, in the order they are worth testing:
   the token not surviving a relaunch, the app being killed in the background while the session was good,
   or the server rejecting the token for its own reason.
2. **Did the root swap kill the process?** Unanswered, and a hypothesis rather than a fact. A clean next run
   would only show the swap not crashing; it would not show the swap was the cause. The crash report settles it.

### What is already ruled out

Measured on the desktop client, which shares the same core as iOS (`koko-client-core`), on 2026-12-29:

- A dropped socket does not end the session. Kill the server under a signed-in client, restart it, post a
  message over a webhook: the message appears in the open chat with no user action and no re-login.
- A server restart does not end the session, same run.
- The session ends in exactly one place: `sign_out_local` in `core.rs`, reached from an auth rejection on
  the HTTP refresh path or from an `auth` error frame over the socket. That is the event iOS turns into
  `Root.showLogin(reason:)`, which is the function the root-swap fix changed. Revoking the token on the
  server and dropping the socket reproduces it on the desktop, which returns to the login screen cleanly.

So "it showed the login screen" is the app answering a rejected token, not the app being fragile. What is
left is why the token was rejected on iOS, which nothing on Linux can answer.

### The test that settles question 1

Run on a simulator or a device, with the app built from a commit that includes 9cf7882:

1. Sign in, wait for the channel list.
2. Send the app to the background.
3. Kill it from the app switcher.
4. Relaunch it.

What each outcome means:

- **Channel list, no login screen**: the token survives a relaunch, and question 1 is somewhere else
  (a background kill during a live socket, or the server rejecting the token).
- **Login screen**: the token does not survive a relaunch. That is the sign-out, found, and it is not the
  root swap.
- **Crash on relaunch or on the swap**: question 2 is live, and the crash report from the same run is the
  evidence.

The job that runs it must keep the app log and the crash report from the first run, not only a frame.

## Server wording that reaches a person

Fixed in the release that carries `koko-client-core/src/refusal.rs`; the audit that found it is kept below
because the shape of the defect is worth remembering.

Every refusal the server sends now goes through `Refusal` (`koko-client-core/src/refusal.rs`): one enum with
one sentence per kind, mapped from the HTTP status on the REST side and from the frame's code on the socket
side. The server's own words go to the log (`refused: 404 not found`), never to the screen. A code nobody has
seen yet still gets a sentence ("That did not go through."), so a new refusal cannot arrive as silence or as
JSON. The four tests in that module fail if any sentence repeats one of the server's fragments, if a status or
code the server uses today stops mapping, or if an unknown code loses its sentence.

The two things the audit found, both fixed:

- **The silent drop.** `ServerMsg::Error` with a code other than `auth` was dropped on the floor, so a refusal
  that was not about the session left the person believing the action worked. The core now emits
  `Event::Refused { message }`, the desktop shows it as a notice, and the FFI carries it to the phone clients
  as `FfiEvent::Refused`.
- **The pass-through.** `fn err(e) -> String { e.to_string() }` used to hand the person the server's fragment
  for every refused action. It still reads `Display`, but the server variants now hold a sentence from
  `Refusal`, so the pass-through can no longer pass anything raw through.

Both phone clients have had a notice surface since: Android sets its notice from `FfiEvent.Refused` in
`Model.kt` (`is FfiEvent.Refused -> notice = refusalNotice(event)`), and iOS shows the sentence in the chat and in
the channel list, which are the two screens a refused action is pressed from. This paragraph said the opposite
until 2027-01-01; it described the state before those changes, which is how a note outlives the code it was
written about.

### What the audit found (2026-12-29, kept for the record)

The client had one pass-through helper: `fn err(e: CoreError) -> String { e.to_string() }`
(`koko-ui/src/app.rs:439`), and `CoreError`'s `Display` printed the raw message for the `Invalid`, `Server`
and `Auth` variants (`koko-client-core/src/core.rs:31`). The `Server` and `Auth` messages were built straight
from the server's JSON `error` field (`koko-client-core/src/rest.rs`), and the fragments themselves are short
and terse by design: `not found`, `forbidden`, `invalid username or password`, `internal error`, `slow down`,
`role must be admin or member`, `not signed in` (`koko-server/src/rest.rs`).

Where that text could reach a person: the login screen's error line (`app.rs:792`); every refused action shown
as a notice (`app.rs:836`, `845`, `976`, `1147`, `1211`, and the rest of the `err(e)` sites); a refused
message as `Message not sent: {message}` (`app.rs:1379`, from `Event::SendFailed`); the member dialog as
`could not load: {e}` (`app.rs:2125`); and start-at-login as `Could not change start with computer: {e}`
(`app.rs:871`). The reverse case also existed: a `ServerMsg::Error` whose code was not `auth` was dropped
silently (`core.rs:345`).
