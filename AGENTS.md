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
  (`BD`), requested there in
  <https://github.com/pidcodes/pidcodes.github.com/pull/1447> (Parker,
  2026-12-09). The serial is fixed, so that Windows keeps
  one device's name and settings, and a program that chose it finds it again.

## What attaching it found

On Parker's machine on 2026-12-10, with usbip-win2 0.9.8.1:

- **Windows made the speaker its default playback device** as it appeared,
  for both the console and communications roles, so everything else Parker
  played went to it and was dropped (13 s of audio, at up to -0.1 dBFS).
  When beamdump detached it, Windows went back to the device it had before.
  beamdump leaves the defaults alone: whoever attaches it puts them back
  afterward (Parker, 2026-12-10), as the interposer's measurements do. #1,
  packaging beamdump for winget, asks again for a release that others
  install.
- **Playback works:** usbip-audio's `uac2_probe render-test --endpoint
  beamdump` played 4.1 s of a 440 Hz tone to it, and the stop file detached
  it and ended beamdump cleanly.
- **Windows asks for string descriptor `0xEE`,** the Microsoft OS
  descriptor, which the device doesn't have. usbip-audio refuses the request,
  as a device without one should, and prints that it did to standard error.

Two attaches in a row later that day, with the defaults put back after each:

- **Windows moved the defaults again on the first,** all three roles,
  console, multimedia and communications, and left them alone on the
  second.
- **Killed without detaching,** beamdump's speaker was gone within 2 s:
  usbip-win2 dropped the device when its server went away, and `usbip port`
  listed nothing.
- **Only what was played to it arrived:** with the defaults back, beamdump
  took a 4 s tone at -6.0 dBFS, the tone's own level, and nothing else.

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
