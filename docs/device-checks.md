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
