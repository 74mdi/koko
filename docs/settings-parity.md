# What each client's settings say, and where the difference is real

Every client has a Settings screen, and they do not offer the same things. Some of that is a platform difference that
should stay; some of it was a client saying something about state it did not have. This page is the audit, read out of
the code rather than remembered, so the next divergence is planned rather than discovered.

## Appearance: theme, accent, shape

| | desktop | web | Android |
| --- | --- | --- | --- |
| Where it is stored | the account, and it tells the account's other sockets to re-read | the account, cached in `localStorage` so the page looks right before the network answers | the account |
| What the screen says | "Theme, accent and shape are saved on your account so your other devices follow, never messages. Motion stays on this device." | the same three facts, named, plus what the web does about motion | the same three choices |

Both servers store exactly these three values (`GET`/`PUT /api/appearance`, last write wins), and the conformance suite
runs the same test against the Rust server and the bun one, so neither can drift into storing a fourth.

## Motion

- **Desktop** has a switch, `Motion (this device only)`, and says so: it is not part of the account's three values.
- **Android** follows the system's reduced-motion setting (`reduceMotion()`), with no switch of its own.
- **Web** has no switch, follows the system's `prefers-reduced-motion` - `site.css` zeroes every transition and
  animation under it, `app.css` turns off the channel transition, and the jump-to-message scroll switches to `auto` -
  and, since this audit, says all of that instead of nothing.

## Notifications

| | desktop | web | Android |
| --- | --- | --- | --- |
| Switch | "Notify me about new messages" | "Push on this browser" | on, made by the foreground service |
| Text and sender | "Hide the text and sender" - the person chooses | never shown: the server's push payload carries only the channel and the message id, so the service worker has nothing to show | "hide text and sender" preference |

The web is not hiding something the desktop shows; it cannot show it. That is why its note says the notification says
"New message", never the text - a sentence that is now checked against the payload the server actually sends.

## Desktop-only, and correctly so

`Start with the computer` and `Check for updates` exist on the desktop because they are about a program installed on a
machine. A web page cannot start with the computer, and the browser updates itself. Neither belongs on the web.

## What this audit found

- One divergence was a sentence, not a feature: the web named neither the three values nor what it does about motion,
  while the desktop named both. Fixed in the web's own note.
- Everything else that differs is either a platform difference that should stay, or a capability the web does not have
  for a reason the code can show (the push payload).

## The unread divider, in one sentence

Where a channel opens with messages the reader has not seen, all four clients draw a line above the first message
that was unread when it opened, and that position is captured once - never recomputed as messages arrive, or the line
walks down the channel under a reader sitting above it.

When the unread count is at or past the number of messages the client has loaded, **every loaded message is unread and
the line belongs above the first loaded row**. Not nothing: the case where someone has been away longest is the case
the line is for.

How each client stands, as of this writing:

- Desktop: `place_unread` computes `len.saturating_sub(unread_count)`, which lands on row 0. Correct.
- iOS: `ChatViewController` has an explicit `at <= 0` branch for "every message here is unread". Correct.
- Web: `firstUnread` used to return null when the count exceeded the page. Fixed.
- Android: `buildRows` computed the right index and then required `i > 0` to draw it. Fixed.

Each client carries its own fixture for the at-or-past-the-page case, because one test against a shared sentence
checks the sentence on one client and leaves the other three unexamined.
