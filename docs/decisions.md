# Decisions, with reasons

Rules that came out of a failure, kept here so the failure is not repeated.

## A step that pipes its output loses its exit status

GitHub runs a `run:` step with `bash -e {0}` on Linux and macOS. `-e` does not cover a pipeline: the status of `a | b` is the status of `b`. So a gating step whose last command is `tail`, `head`, `tee` or `sort` cannot fail, whatever the command in front of it did.

Found on 2026-12-31 in `ios.yml`: the test step ran `xcodebuild test ... 2>&1 | tail -60`, and the test build was cancelled by `error: Unable to find module dependency: 'koko_ffiFFI'` on every run. The step reported success each time, so every iOS unit-test claim made before that date was made about a build that never ran. The same shape was in `build.yml`'s APK signature check, where `apksigner verify | grep | tee` would have passed on a signature that failed to verify.

The fix is `set -euo pipefail` at the top of the step's `run:` block, or `shell: bash` with the same flags. A pipeline that is display-only on purpose (`... | tail -40 || true`) is fine and says so with the `|| true`.

## A green job means nothing until you have read the line that says the tests executed

The check mark is the one part of a CI run that cannot tell you what happened. Before a green run is accepted as proof, read its log for the line that says the tests ran - `Executed 12 tests`, the individual `Test Case '-[kokoTests ...] passed` lines, the count of files compiled - and for the absence of `TEST FAILED` or `error:`.

The acceptance check is a grep of the run's log for `Executed [0-9]+ tests`, for each `Test Case '-[kokoTests ...] passed` line, and for `TEST FAILED`. The count of executed cases has to match the number of cases in the target; a summary that is missing is not a pass.

## A fixture whose two outcomes are the same number is a photograph

See `docs/fixtures.md`. The picture cap is the worked example: a 1200x800 image at a 359-point row wants 239.5 points of height, so a 240-point draw cannot tell a working cap from no cap at all. A 400x1200 image wants 1080, and 240 against 1080 is a measurement.

## Test helpers are written to the app's floor, not to the newest API

The iOS app targets iOS 12. A test helper that reaches for a newer API does not fail at review time - it fails the test target's build in CI, and on 2026-12-31 that looked exactly like a passing run because of the pipeline above. `UIImage(systemName:)` is iOS 13 and cost one round trip; `UIGraphicsImageRenderer` is iOS 10 and is the substitute for drawing a fixture image. The same floor applies to the app code, where `FileHandle.close()` (iOS 13) had already been replaced by a read-and-rewrite.

## A push authenticates through a helper script, never through a token in the command line

A token written into a push URL is in that process's arguments, and `ps` shows arguments to every process on the box that runs as the same user. On 2027-01-01 every push in this repo used `https://x-access-token:<token>@github.com/...` on the command line, so the token was readable by anything running alongside a push.

The fix is a credential helper in the repo's local config, `credential.helper = '!/home/sandbox/.kf/git-cred.sh'`, whose script reads the vault at call time and writes the credential to git over a pipe. The shape matters as much as the path: `printf 'password='` then `cat "$VAULT"`, because `printf` is a shell builtin and `cat`'s only argument is a path. A command substitution feeding `echo` is not good enough - if the shell resolves `echo` to `/bin/echo` the value becomes an argument of that process. The helper answers only `get`; `store` and `erase` do nothing, so a rejected credential is never written anywhere. No argument of any process started by a push carries the token. The check is a process listing sampled while a push runs, matching a pattern file that holds no secret (`x-access-token:`, `ghp_`, `github_pat_`): every sample must read zero.

Push with `git push origin main`, not with a URL that carries a token.

## ContentFit::Cover draws the cover-scaled rectangle, so the crop has to be cut in the pixels

iced's `ContentFit::Cover` does not draw the picture into the widget's box and clip the rest. `iced_widget`'s `drawing_bounds` computes `final_size = image_size * fit_scale`, where the fit scale is the one that makes the image cover the box, and hands the rasteriser that rectangle. For a 400x1200 picture in a 360x240 box that is 360x1080: taller than the box, and the only thing that would crop it is a clip.

A `container(...).clip(true)` above the image does not supply that clip. On 2027-01-01 the primitive was drawn at `bounds={x:413, y:-345.25, w:360, h:1080}` with `clip_bounds={x:0, y:0, w:1100, h:720}` - the clip was the message pane, never the container - so a tall picture covered the message header and every row below it while the app's own arithmetic said 240.

The consequence: a client that wants a capped, centre-cropped picture must cut the pixels itself and hand the widget an image already at the box's aspect (`image::imageops::crop_imm` for the centred band, then a handle of that size). Then Cover has nothing to overflow: the same case draws `{x:413, y:74.15, w:360, h:240.3}`.

The instrument for this class of fault is one log line carrying both numbers - the primitive's bounds and the clip bounds - at the same moment. Two lines, or two runs, invite comparing the wrong pair. `vendor/iced_tiny_skia/src/engine.rs::draw_image` prints them under `KOKO_FRAME_LOG`.

## A binary-level check needs a literal long enough to be stored, and a positive control that can see it

On 2027-01-01 a guard was added to ios.yml to prove that the simulator hooks are not compiled into the app that ships: `grep` the Release binary for the poke path, and fail if it is there. Its positive control - the same grep against the Debug build, which must find it - failed on its first run, and the reason was the instrument, not the code.

Swift materialises a string literal of 15 UTF-8 bytes or fewer inline, as an immediate value in the code, rather than placing the bytes in the binary's string table. `sim-poke` is 8 bytes, so the bytes existed in neither binary. The Release-side check would have passed with the whole debug block compiled in, and the Debug-side control could never have found it: a guard that is blind in both directions while looking thorough.

Two rules come out of it:
- A check that greps a binary for a literal needs a literal longer than the language's small-string threshold. The poke file is now `sim-poke-please-print-the-view-line`, 34 bytes.
- Every binary-level check needs a positive control on a build that is supposed to contain the thing. Without it, "not found" cannot be told apart from "cannot see".

And the same shape applies to the harness that drives a check: `scripts/queue-check.sh --run <workflow>` dispatches only when the macOS machine is free. It printed `busy` and was overridden by hand three seconds later on the same night, which is what a check without teeth looks like.

### Second blind aim on the same check: the literal was in the dylib

Lengthening the poke name fixed the inline-literal problem and the control still counted 0, at 56280 bytes. That size was the tell: on Xcode 26 a Debug iOS app is a stub executor at `koko.app/koko` plus the app's real code in `koko.app/koko.debug.dylib`, and the same run's `Ld` lines name the dylib. The grep was aimed at the launcher.

Both sides of the check now scan the whole `.app` directory and print which files carry the literal, so whichever file the code lands in, the answer covers it, and a debug dylib leaking into a Release bundle becomes a finding instead of a blind spot. The count is `grep -o | wc -l`, because `grep -c` counts matching lines and a string table is one very long line - a "1" that means "one line" must not be printed as "one occurrence". `scripts/check-poke-bundle-test.sh` runs the same two commands against two throwaway bundles (one with the literal in the dylib, one without) plus a two-occurrence count case, so the scan is shown to find and shown to miss before either answer is used as evidence.

### The frame an artifact carries must be the frame the check measured

The simulator job writes several frames, and only one of them is measured: `ios-picture-big.png`, at the shutter, after the trace says the list is at the bottom with the picture on screen. `ios-simulator.png` is an earlier capture of a different screen. On 2027-01-01 a report ran the band check on `ios-simulator.png`, got 720 px at a different y, and read as "the checked frame is not the uploaded one" - the artifact a reviewer opens would have been a moment nothing asserted.

The numbers were never wrong (the checked frame is uploaded, and measuring it reproduces the run's own line exactly), but nothing in the artifact said which file the numbers belonged to. The check step now writes `ios-frames-checked.txt` beside the frames with the frame's name, its sha256 and the measured band, so the claim and the picture travel together. Rule: when a job measures one of several artifacts, the artifact must name the one it measured, or a later reader cannot tell evidence from illustration.

### A prerelease is a page, not a build waiting for a file

`attach-macos-late.yml` walks the newest releases for one missing `koko-client-macos` and asks `attach-macos-only` for it. On 2027-01-01 its hourly backstop picked v4.3.64 - the prerelease whose body says the tag produced no assets - and queued a macOS build to attach a client to it. That would have contradicted the only thing that page exists to say, and it would have done it silently, an hour after anyone was watching.

The walk now considers published releases only (`isPrerelease == false`), and a tag that is named directly gets the same rule: a prerelease with zero assets is an accounting page and stays one. The proof is the pair - the old filter picks v4.3.64, the new one picks nothing, because every one of the nineteen published releases carries the client.

### The first frame of a red run is the fastest diagnosis there is

On 2027-01-01 two jobs went red with the same shape of message - a missing trace line - and both causes were visible in the picture before any log was read: the iOS frame was the login screen (the proxy had never started, because the step ran at the repo root and the script path said `../scripts/`), and the Android frame was the launcher (the APK carried only arm64 native code, so it installed on an x86_64 emulator and had nothing to load).

Two rules come out of it. Open the first frame of a red run before reading the log: a screen names its cause in one look, and a log names it in twenty lines. And keep the trace assertions: without them both runs would have been green and the frames would have been published as evidence of a state they do not show.

The same day, `KOKO_ABIS` was added so the emulator can package x86_64. A variable that widens the shipped ABI list is the kind a copied workflow sets once and forgets, so the release job reads `native-code` out of the APK with `aapt2 dump badging` and fails on anything but `arm64-v8a`, and the emulator job asserts `x86_64` from the same command - one instrument, two answers, so neither is a claim about a Gradle file.

### The Android app crashed on launch, and only a launch could have found it

The first emulator run that got the app to start showed it dying in `Application.onCreate`: `java.lang.RuntimeException: Unable to create application app.koko.App: ... UniFFI API checksum mismatch`. The cause is a feature flag. `koko-ffi` has a `blocking` feature that turns the server calls into blocking functions instead of async ones; the checked-in Kotlin bindings are generated with `--features bindgen,blocking`, and the iOS build passes `--features blocking`. The Android FFI build did not. A library built without it exports a different API, UniFFI's checksums disagree, and the process aborts before a window appears - on every Android release so far, which is part of why the app had never been run.

The lesson is not "add the flag". It is that a stale-bindings check compares the bindings to the *source*, and nothing compared the shipped library to the *feature set the bindings were generated from*. The build command is now pinned by a check in android-tests (a text check, and it says so), and the emulator run is what proves the app starts at all.

### The launch publishes the choice, so a "promise" frame needs an account that already agrees

The Android app's first emulator run that got the app started still failed one assertion: the settings sheet opened with `open failed=true`. The log order says why. On a fresh install the launch sync publishes the local choice to the account; behind the proxy that refuses `PUT /api/appearance`, that publish is the write that gets refused, so the footer names the failure two seconds before the screen opens. The promise never appears at all, which is correct behaviour - the account genuinely does not hold the choice.

So any run that wants a frame of the footer naming the account has to start from an account that already agrees with the local choice: the Android script now signs in and settles against the real server first, then force-stops and relaunches through the proxy for the change. The iOS run had that state by accident, because its account already matched before the proxy appeared.

Rule: when a screen's content depends on a sync that runs at launch, a test of that screen has to arrange the pre-launch state deliberately. Otherwise the first frame measures the sync, not the screen.
