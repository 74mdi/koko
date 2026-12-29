# Progress

What is built, what is proven, and what is still a guess. Each claim here names the evidence that backs it,
so a later run starts from the evidence instead of from scratch. Nothing in this file is a promise about a
platform nobody has run on.

## Where the clients stand (2026-12-29)

- **Desktop**: builds on Linux, Windows and macOS in CI. Published binaries carry the local-time fix
  (v4.3.31), the day line (v4.3.32) and the new-messages pill (v4.3.33). Frames for the last two were taken
  from the published Linux binary of each release, not from a local build.
- **Android**: built and tested in CI; the APK ships on every release.
- **iOS**: compiles. v4.3.32 carries a signed-unsigned IPA and a macOS desktop client; v4.3.33 lost both to
  macOS jobs that were cancelled with no runner. **The iOS app has never run on a phone, and the root-swap
  change (9cf7882) has never run anywhere.** A compile is not a run.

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

## Server wording that reaches a person (audit, nothing changed yet)

The client has one pass-through helper: `fn err(e: CoreError) -> String { e.to_string() }`
(`koko-ui/src/app.rs:439`), and `CoreError`'s `Display` prints the raw message for the `Invalid`, `Server`
and `Auth` variants (`koko-client-core/src/core.rs:31`). The `Server` and `Auth` messages are built straight
from the server's JSON `error` field (`koko-client-core/src/rest.rs`), so server fragments are what a person
reads. The fragments themselves are short and terse by design: `not found`, `forbidden`,
`invalid username or password`, `internal error`, `slow down`, `role must be admin or member`,
`not signed in` (`koko-server/src/rest.rs`).

Places where that text can reach a person today:

- Sign-in and sign-up failures: the login screen's error line (`app.rs:792`, and the two around it).
- Any refused action shown as a notice: create channel, kick, role change, invite, webhook, DM open
  (`app.rs:836`, `845`, `976`, `1147`, `1211` and the rest of the `err(e)` sites).
- A message the server refuses: `Message not sent: {message}` (`app.rs:1379`), where `message` comes from
  `Event::SendFailed` in the core, which carries the server's text.
- The member info dialog: `could not load: {e}` (`app.rs:2125`).
- Start-at-login failure: `Could not change start with computer: {e}` (`app.rs:871`).

The reverse case also exists: a `ServerMsg::Error` whose code is not `auth` is dropped silently
(`core.rs:345`), so a server refusal that is not about the session is something nobody sees.

Not fixed, and not to be fixed in one line: the helper is the whole family, and the fix is to decide what the
app says for each refusal it can cause, then map the codes rather than print the payload.
