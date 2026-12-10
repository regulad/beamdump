# Agent notes for beamdump

beamdump gives Windows a playback device that plays nowhere: a USB Audio
Class 2 speaker, emulated over USB/IP, whose audio is dropped. Parker named
it (2026-12-09).

## Why

Parker's interposer, not yet published, measures vMix with tones in its
inputs' audio, and vMix plays its mix to its Master Output and Headphones
devices, which are Windows' default device until they're set. A
measurement's tones played on Parker's speakers (2026-12-09). Windows has no
silent playback device of its own, and Parker chose a USB device over USB/IP,
as Koala (`regulad/Koala`) makes its microphones, over a third-party virtual
audio driver such as VB-CABLE (2026-12-09).

## Scope

- **One device:** a speaker, in stereo at 48 kHz, that drops what it's
  played. Nothing it's played is kept, forwarded or analyzed, beyond the
  summary of how much it took and how loud.
- **Platform:** Windows 11, on x64 at the x86-64-v3 level
  (`.cargo/config.toml`) and on ARM64, as usbip-win2 ships for both.
- **Its own repository** (Parker, 2026-12-09), rather than a part of the
  interposer: it isn't vMix's or the interposer's.

## How it works

- **usbip-audio** (`network-audio/usbip-audio`, MIT, a git dependency in
  `Cargo.toml`) emulates the device (`uac2::Uac2Device`), serves it on the
  loopback (`Server`), and attaches and detaches it through usbip-win2's
  `usbip.exe` (`usbip_exe`). Koala uses the same crate for its microphones,
  with its own copy of the attaching code, which `usbip_exe` could replace.
- **Windows names the speaker by the device's product string** (Koala found
  that for its microphones), and usbip-audio's playback terminal is a
  speaker's, so it's `Speakers (beamdump)`.
- **Sharing usbip-win2's driver:** usbip-audio's README asks every program
  that uses it to detach only the ports it attached, never `--all`, and to
  use its own USB IDs. beamdump detaches its one port when it stops.
- **The IDs:** VID 1209, whose PIDs `pid.codes` allocates, and PID 4244
  (`BD`), requested there (Parker, 2026-12-09). The serial is fixed, so that Windows keeps
  one device's name and settings, and a program that chose it finds it again.

## Not yet known

None of these were tried before the first attach.

- Whether Windows makes the speaker its default playback device when it
  first appears. If it does, everything else Parker plays goes silent too.
- What usbip-win2 does with the attached device when beamdump is killed
  without detaching it.
- Whether usbip-win2's playback works for this device as it does for
  usbip-audio's `uac2_probe` in its CI (`render-test`).

## Layout

The root holds what its tools read from there: `Cargo.toml` and
`Cargo.lock` (Cargo), `rustfmt.toml` (rustfmt, 120 columns, as Koala's),
`.pre-commit-config.yaml` and `git-conventional-commits.yaml` (pre-commit and
its commit-message hook), `.gitattributes` and `.gitignore` (Git), and
`LICENSE.md`, the AGPL as gnu.org publishes it, byte for byte. `.cargo/`
holds Cargo's settings, `.github/settings.yml` the repository's settings for
the Settings app, and `.vscode/ltex.dictionary.en-US.txt` the words LTeX+
and Codebook read.

## License

AGPL-3.0-or-later.
