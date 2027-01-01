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
