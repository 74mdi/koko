# The key the Android APK is signed with

    CN=koko, O=7amdi, C=MA
    SHA-256: 83d7573d259545efe56e454c20544175fc6d021c14327fde76c7c812bf4aefc1
    SHA-1:   3b57035ea25919ba381a78a9a8afc4f445c143b5
    RSA 2048, APK Signature Scheme v2 (v1 and v3 are not used)

`android/signing-fingerprint.txt` holds the SHA-256 on its own, and `build.yml` compares every release APK against it.

## v2 only, and why that is fine

`minSdk` is 26 (`android/app/build.gradle.kts`), Android 8.0. A v2 signature is understood from Android 7.0 (API 24), so a v2-only APK installs on every device the app supports, with three API levels to spare; v1 would add nothing. v3 is absent too, which is optional hardening from Android 9 and does not affect an install at any level.

## Why the fingerprint and not just `apksigner verify`

`Verifies` says the signature is internally consistent and the file was not modified after signing. It says nothing about who signed it: an APK signed by someone else's valid key passes the same line. The thing worth catching is a release signed with a different key, because Android refuses to update an installed app with a package signed by another key - so the first sign that something is wrong would be every existing install refusing the update.

## Checked across the release history (2026-12-31)

Downloaded `app-release.apk` from v4.3.2, v4.3.20, v4.3.40, v4.3.50, v4.3.57, v4.3.60 and v4.3.62 and read the signer from each: all seven carry `83d7573d...`. The key has not changed across the releases checked. That is not the whole history - the oldest tag on the repository is earlier than v4.3.2 - so the statement is bounded by those seven.
