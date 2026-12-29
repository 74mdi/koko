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
