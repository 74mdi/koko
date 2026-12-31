# Installing the iOS build on a phone

The iOS app is proved on a simulator and has never run on a phone. This page is the answer to "what would that take",
written from the artifact that is actually published rather than from memory.

## What the release carries

`koko-unsigned.ipa` on every release since v4.3.44. Read out of v4.3.52's copy:

| fact | value |
| --- | --- |
| bundle id | `app.koko.ios` |
| version | 1.0 (build 1) |
| minimum iOS | 12.0 |
| device family | iPhone only (`UIDeviceFamily = [1]`) |
| platform | `iPhoneOS` - a device build, not the simulator one |
| executable | `Payload/koko.app/koko`, Mach-O 64-bit **arm64** |
| files | 21 |
| `_CodeSignature` entries | **0** |
| `embedded.mobileprovision` | **absent** |

That last pair is the whole answer: the archive is a device build with no signature and no provisioning profile. iOS
refuses to install it. It is not a packaging mistake - the build machine has no signing identity and this repository
has no certificate - so the file is published as a build artifact, not as something a phone will take.

## What an install needs

All four, together:

1. **A signing identity.** A free Apple ID gives a personal-team certificate that lasts 7 days and needs re-signing
   after that. A paid Apple Developer Program membership (99 USD/year) gives a year, and TestFlight or ad-hoc
   distribution.
2. **A provisioning profile that names the device.** The phone's UDID has to be in the profile. With a free Apple ID
   the device has to be attached to the signing tool while it signs; a paid account can register UDIDs up front.
3. **A tool that signs and installs.** Xcode on a Mac (free), or Sideloadly or AltStore on Windows or macOS with the
   Apple mobile device drivers, or on Linux `zsign`/`ldid` to sign plus `libimobiledevice` to install - the last of
   which still needs a pairing record from the phone and a profile containing its UDID.
4. **The phone, and a cable or a network path to it.** A wireless install still starts from a paired device.

None of those is in this repository or on the machine that builds it: no Apple ID, no certificate, no phone, no
pairing record. That is why every release says the app has never run on a phone - not caution, and not a missing step
in CI.

## What the app needs once it is installed

The client talks to a `koko-server`, and the simulator harness runs one on `127.0.0.1` next to the app. A phone is a
different machine: the server has to be reachable at an address the phone can route to (the same Wi-Fi, or a host with
a certificate for TLS), and the app's sign-in points at whatever address it is given. So a device test is a phone, a
signed build, and a server the phone can reach - three things, and the third is the only one this repository already
has.

## If someone does install it

Worth writing down before it happens, so the first device run produces evidence rather than an anecdote:

- take a frame of the channel list and of a chat carrying a file, which is what the simulator proves today;
- watch for the same reload that used to abort the app (the simulator run that found it is 52901729912, the fix is
  v4.3.52);
- note the iOS version and the device model in whatever gets reported, because "on a phone" without those is not a
  fact anyone can check.
