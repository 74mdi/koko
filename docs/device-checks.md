# Device checks: record both versions

Every check on the emulator records the app's version and the server binary's version and hash, in the report and
next to the frames. A mismatch reads as a product defect and nothing in the output says which side is old.

This is not hypothetical. A device run in December showed five bot accounts (deploybot, ghosthook, proofhook,
releasebot, seeder) listed as members of a server and a webhook create reply with no `url` field. Both were
reported as app defects for the length of one afternoon. Both were the test server: a November binary, older than
the bot filter and older than the field. The app was current.

What to write down:

```
adb -s emulator-5554 shell dumpsys package app.koko | grep -m1 versionName   # the app
/data/tmp/koko-server-XXXX --version 2>/dev/null || sha256sum /data/tmp/koko-server-XXXX
```

and the server's first log line, which names its bind address and database:

```
tail -1 /data/tmp/koko-XXXX.log
```

Rules that follow:

- The server under test is the binary from the release the app was built against, not whatever was left running.
- A finding that depends on server behaviour is re-checked against the current binary before it is reported.
- If the two versions differ on purpose, say so in the report and say why.

## Before a frame carries a colour

A screenshot path can be wrong in a way that leaves every frame looking plausible: a sibling project's decoder read
the pixel words big-endian where the format said LSBFirst, so with four bytes per pixel it took alpha as blue and
swapped red and green. Near-white measured (250,250,255), near-black (25,28,255), and it described a monochrome app
as having a blue accent on every screen for weeks. Text, geometry and structure survive that bug; colour does not.

So a colour claim needs the path checked against a known value first, with the same decoder the frames go through:

```
scripts/frame-check.sh self                                   # known pixels in, same pixels out
scripts/frame-check.sh pixel frame.png 120 84 ff0000          # a point that should be a known token
scripts/frame-check.sh modal frame.png 20,150,690,90 ecebe9   # a button, a dot, a bar
```

`self` is the one that catches a channel swap; it writes a red, a green, a blue, a mid-grey and a near-white, reads
them back, and refuses if any value moves. The `pixel` and `modal` forms check a frame against a colour from
`design/tokens.json` - the expected value comes from the token, never from the frame itself, or the check proves
only that the frame is consistent with itself.

Refuse the colour claim rather than make it from an unchecked path. The frame can still be used for structure, text
and geometry, which are not affected.

### Worked example: the DM dot

The presence dot was once reported by eye - grey in the direct messages list, green in the header of the same
conversation, in the same minute. Measured instead, against the light theme's tokens:

```
scripts/frame-check.sh modal pair-pa.png 177,161,14,14 8c8c8c   # bob in the list: (140,140,140) = ink3, offline
scripts/frame-check.sh modal pair-pa.png 145,1130,14,14 2d7a45  # your own row:    (45,122,69)  = ok, online
scripts/frame-check.sh modal pair-pb.png 489,84,14,14 2d7a45    # the header dot:  (45,122,69)  = ok, online
```

That is the contradiction the fix was written for, in measured values rather than in adjectives: the list said
`ink3` about bob and the header said `ok` about bob, one minute apart, and bob had no session on the server.

## A message that never left the app cannot have been refused

Two states look identical in a composer and mean opposite things:

- the client refused the message itself (too long, empty, not signed in) - it never left the app;
- the server refused a message the client had queued - it left, and came back.

The first is a validation rule working. The second is a failure the person has to be told about, and the two need
different code. A screenshot of the composer cannot tell them apart, and neither can the server's message count: a
draft and a refused message both leave the server with nothing.

So a claim about a refusal has to assert the attempt, not the text box:

- the client's own outbox, while the message is queued and before the server answers - the `outbox` table in the
  client's cache database, which is where a queued message waits;
- and the notice the app raises when the server answers, captured from that same run;
- with the server's message count at zero, which proves what did not arrive but never what was tried.

This was learned the hard way: a frame of a composer holding a long paragraph, with the server holding no message,
was sent as proof of a refusal. Instrumenting the send path showed the Enter key had never reached the composer at
all - no send, no refusal, just a draft.

## A gone channel, proved from the outbox

The desktop's gone-channel screen was checked on 2026-12-29 with the client's own outbox as the evidence, because a
frame of the screen alone would only show the state, not that a send had ever been attempted:

1. a channel open, the server stopped;
2. the paragraph typed and Enter pressed - `select channel_id, content from outbox` on the client's
   `koko-cache.db` shows the row 0.1 s later, so the message left the app;
3. the channel deleted from the server's database while the client could not see it;
4. the server restarted - the outbox empties (the core takes a refused message out), the server holds zero messages,
   and the window shows "this channel is gone" with the paragraph under "not sent: ...".

Without step 2 the frame would be a picture of a state with no proof that anything was tried, which is the mistake
recorded above.

## A job that never started is not a check

v4.3.25 published without its iPhone build. Nothing in the app was wrong: `ios-ipa / ipa` was **cancelled**, not
failed, after waiting fifteen minutes for a macOS runner. The signs, in the API:

- `started_at` equal to the queue time, and `runner_name` empty - no machine was ever assigned;
- `GET /actions/jobs/<id>/logs` returns `BlobNotFound` - the job produced no log, because it ran no step;
- `conclusion: cancelled`, while every other job in the same run was green, including `desktop-macos`, which got a
  runner in the same window. So "no macOS runners tonight" is not the explanation, and it should not be the report.

The release job lists `ios-ipa` in `needs`, but a cancelled job satisfies `needs`, so the release proceeded and wrote
"koko-unsigned.ipa is pending" - honest, and still a release missing an artifact a person can download.

What fixed it: dispatch `ios.yml` by hand against the same commit (`workflow_dispatch` with `ref: main` while the tag
points at that commit), which got a runner immediately. Then, in order:

1. download the run's `koko-ipa-unsigned` artifact and open it - do not trust the job summary: read `Info.plist`
   (`CFBundleIdentifier`, `MinimumOSVersion`) and the Mach-O `LC_BUILD_VERSION` minos from the binary;
2. upload it to the existing release under the same name the previous release used;
3. replace `SHA256SUMS` with one that has a line for it, so the sums still cover every file on the page;
4. correct the body: say the job was cancelled while queued, that a hand-dispatched build on the same commit produced
   the file, and anything about it a person would want to know (unsigned, ad-hoc signed, iOS 12, never run on a phone).

And read the published page afterwards. A release body is a document; a claim about what it says has to come from
reading it.

## An empty chat photographs the layout and hides the order

The iOS chat drew its messages newest-first for as long as the screen existed, and nobody saw it, because no frame
of that screen had ever contained a message. The first frame with three messages in it made it obvious in one look.

So a frame set for a chat client has to include a chat with several messages from someone else, oldest to newest, and
the frame has to be looked at for the order as well as the layout. `seed` (in `koko-client-core`, a development
binary, shipped to nobody) exists for that: the server only takes messages over its websocket, so "someone else said
something" had no REST call and every test chat was empty.

## Order comes from a key, not from what a collection happens to return

`Cache::messages` returns oldest first, and says so. iOS then called `.reversed()` on it, which turned a documented
order into the opposite one on screen. Android sorts by id explicitly and was right.

When a list is shown, its order is either written in the query (`ORDER BY`), written in the sort, or it is a bug
waiting for someone to change a default somewhere else. Audited on 2026-12-29: every list query on the server has an
`ORDER BY`; Android sorts messages and members explicitly; iOS sorts messages and members explicitly now, and the two
places it reverses (categories, newest first) say so in a comment. The desktop uses the core's documented order - one
source of truth - and the two `HashMap`s it keeps (drafts, last refused words) are never shown as lists.

## A frame job has to assert what it photographed

The iOS simulator job ran, printed "Wrote screenshot", uploaded two PNGs and reported success - and both frames were
of the login screen, with `failed: Error Domain=koko Code=1 "(null)"` under it. The job never looked at what it took.
A run of pictures that proves nothing is worse than a failed run, because it reads as proof.

What the job does now, and what any job that photographs a state should do:

- **Assert the state from the system that owns it.** The app's sign-in is checked in the server's own `sessions`
  table (`select count(*) from sessions where user_id = ...`), not by looking at the picture.
- **Fail, loudly, with evidence.** No new session after three launches ends the step with the server log and the
  app's own log (`xcrun simctl spawn <udid> log show --predicate 'process == "koko"'`), not with an upload.
- **Remove the load that caused it.** The launch used to happen seconds after a six-minute first boot, and the
  sign-in timed out in the middle of it. The simulator is now booted before the server is seeded, so the app launches
  into an idle machine.
- **Give a timed sequence room.** A `simctl io screenshot` takes 10-25 seconds to run, so a state that lasts five
  seconds may be over before the shutter opens. The visits the draft frame needs are ten and seventy seconds long,
  and there is a frame for each state rather than one frame asked to show two.

## Runner labels on this account, as measured

`macos-latest` and `macos-13` read like "the macOS pool is busy". They are not: on 2026-12-29, probed one label at a
time, this account hands out `macos-15` and `macos-26-intel`; `macos-13` is retired and never assigns a runner;
`macos-14` cancels a second after the job starts; and `macos-latest` queues. Three releases lost the iOS build and one
lost the macOS desktop binary to a label that was never going to give them a machine.

What follows from it:

- Every macOS job asks for `macos-15`. The retry's second attempt asks `macos-26-intel`, a genuinely different queue.
- The simulator job needs an arm64 host. `macos-26-intel` can compile for the arm64 simulator and cannot run it, so
  that job skips itself for Intel labels instead of failing on one.
- `macos-15` defaults to Xcode 16.4 and also carries 26.x, where `macos-latest` had 26.6. The iOS jobs pick the newest
  Xcode on the image explicitly and print `xcodebuild -version`, so a toolchain change is visible in the log rather
  than inferred from a compile failure.
- A queued macOS job is evidence about the label, not about the code. Check which label was asked for before
  re-running anything.

## One macOS machine, and fifteen minutes to get it

Measured on this account on 2026-12-29:

- One macOS job at a time. A second macOS job in the same run sits queued behind the first and is cancelled when the
  first finishes and the queue is still not free - seen twice with `ipa` and `simulator` in one run.
- A queued macOS job is abandoned after about fifteen to seventeen minutes. It is not held until a machine appears.
- `scripts/queue-check.sh` before firing anything: it lists every queued or running macOS job in the repository with
  its age and exits non-zero while one exists. `--wait 600` polls until free.
- A manual iOS run can ask for one job (`only: simulator` or `only: ipa`). Asking for both on a one-machine account
  guarantees the second is cancelled.
- A run where every job was skipped or abandoned is not a pass: `ios.yml` and `build.yml` both carry a `verdict` job
  that fails that case, including a tag whose release job never ran.

## Keep the logs the first time, not after the second failure

Two simulator runs in December 2026 showed the app stopped on a login screen and the harness kept only the PNGs. The
app's own system log, the crash reports and the answer to "is the process still alive" were added to the harness
afterwards, by which time the runner and the simulator's device data were gone. The next investigation then started
from zero and had to re-derive the timeline from step timestamps.

So: when a job photographs a state, it keeps the evidence that explains the state in the same artifact from the
first run - the app's log, any crash report, whether the process is still alive, and the server's log - and it fails
the job when the app is gone rather than uploading the last frame as if it were a state.

## Uncompiled code goes on a branch, not on main

A fix that nothing has compiled is not a fix yet. On 2026-12-29 the iOS root-swap change was committed to main with no
macOS runner available to build it, which left main carrying Swift nobody had built: the next tag's iOS job would have
been the first thing to find out, and a compile error there costs a release its iPhone build.

The rule: if the language or the platform cannot be compiled where you are, the change goes on a branch, and it merges
when a job has compiled it and the run id is in the merge message. The exception is a change that is trivial enough to
read and is blocking something worse - and then the report says so in the first line, names what will compile it, and
that compile is the first job fired when the platform comes back, before any longer run behind it.
