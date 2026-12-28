# The event stream, and who listens to what

`FfiEvent` (koko-ffi) is the one place the core tells a client that something happened. A client that does not
handle a variant does not crash and does not log: it silently does nothing, and in a chat "nothing" looks exactly
like "it worked". Android shipped that once - a message the server refused left the outbox and vanished from the
list, because the event switch ended in `else -> {}` (fixed in v4.3.18) - and iOS had the same silence for
`.sendFailed` until v4.3.22.

So every variant is listed here, with what each client does with it. **Not handled** is allowed; unexplained is not.
`cargo test -p koko-ffi` fails when a variant exists in the enum and not in this table, so the twelfth variant is
the one this page is for.

Clients that consume the FFI stream: Android (`android/app/src/main/java/app/koko/`), the desktop
(`koko-ui/src/app.rs`) and iOS (`ios/koko/`). The web client is not in this table: it speaks the server's own
protocol (`web/src/lib/connection.ts`) and has no FFI layer; a refused send reaches it as an API error, which
`web/src/lib/actions.ts` puts in `store.error`.

| Variant | Android | Desktop | iOS |
| --- | --- | --- | --- |
| `Connected` | handled - the header's dot and the composer's state follow it | handled | **not handled** - the iOS app shows no connection state anywhere |
| `Disconnected` | handled | handled | **not handled** - same reason |
| `SignedOut` | handled - the stored session is cleared and the reason shown | handled | handled - the root is rebuilt as the login screen with the reason, so a session that ends by itself does not leave the last conversation on screen (v4.3.23) |
| `StateChanged` | handled - reloads the state | handled | handled - the channel list reloads |
| `MessagesChanged` | handled - reloads the open channel | handled | handled - the open chat reloads |
| `OutboxChanged` | handled - reloads the open channel | **not handled, deliberately** - the list reloads on `MessagesChanged`, and an outbox change is always followed by one | handled - the open chat reloads |
| `ChannelRead` | **not handled, deliberately** - the core emits `StateChanged` first whenever the read changed anything visible (unread above zero), so the badge is already right (`koko-client-core/src/core.rs`, `mark_read` and `ReadUpTo`) | **not handled, deliberately** - same reason | handled - the channel list reloads |
| `Typing` | handled - "x is typing" in the open channel | handled | **not handled** - the iOS app has no typing indicator |
| `PresenceChanged` | handled - the DM dot asks the person | **not handled, deliberately** - the desktop has no presence dot anywhere | **not handled** - no presence in the iOS app |
| `SendFailed` | handled - "message not sent: ..." and the words go back to the composer (v4.3.18) | handled - "Message not sent: ..." notice | handled - notice above the conversation and the words back in the composer (v4.3.22) |
| `Notify` | handled - `ConnectionService` posts a system notification when the app is not in the foreground | handled - a system notification when notifications are on | handled - `Alerts` posts a local notification while the app runs (no push on iOS) |

## What this page does not say

- **Handled** means the client has a branch for the variant, not that the branch has been run on a device. The iOS
  column in particular is compiled by the iOS workflow and has not been run on a phone.
- The web client's own event handling is not audited here. It has its own tests (`web/`) and its own transport.
- iOS losing the composer for a channel that is gone - Android's "a channel that is gone has no box to type in" -
  is still open. A refusal there puts the words back in a composer that cannot send.
