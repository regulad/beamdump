# beamdump

A playback device for Windows that plays nowhere. While `beamdump` runs,
Windows has a speaker named `Speakers (beamdump)`, in stereo at 48 kHz.
Point a program's audio output at it, and the program runs as it would with
sound, while nobody hears it.

It's a USB audio device that beamdump emulates and serves to Windows over
USB/IP on the loopback, using
[usbip-audio](https://github.com/network-audio/usbip-audio). The
[usbip-win2](https://github.com/vadimgrn/usbip-win2) client attaches it, and
Windows' own USB audio driver makes it a speaker. No driver of beamdump's own
is installed.

## Requirements

- Windows 11, on x64 or ARM64.
- usbip-win2 0.9.8.0 or later. Earlier versions can crash Windows when a
  program closes an emulated audio device's stream
  ([`vadimgrn/usbip-win2#181`](https://github.com/vadimgrn/usbip-win2/issues/181)).

## Install

Install usbip-win2 first, then the package for your processor from
[beamdump's releases](https://github.com/regulad/beamdump/releases):
`beamdump-<version>-x64.msi` or `beamdump-<version>-arm64.msi`. Each release
also carries winget's manifests for both.

The package installs beamdump as a service, `beamdump`, which starts with
Windows and keeps the speaker attached until Windows stops it. Windows
makes a new speaker its default playback device, so beamdump puts back the
defaults you had. It logs to the Event Log, under the source `beamdump` in
the Application log.

## Run it yourself

```powershell
cargo build --release
.\target\release\beamdump.exe
```

It attaches the device and runs until Ctrl+C, then detaches it and says how
much audio it took, and how loud it was. `--stop-file <PATH>` also stops it
when that file appears, for scripts. One runs at a time, so stop the
service first if it's installed (`Stop-Service beamdump`, as an
administrator).

To build the package, put
[cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9.3 on the
`PATH`, and run `cargo run -p beamdump-msi`. It writes
`target\msi\beamdump-<version>-<arch>.msi` for this computer's processor, or
for the one `--arch x64` or `--arch arm64` names.

## Diagnostics

Releases send crash reports and errors to Sentry, with nothing that
identifies you or your computer. [PRIVACY.md](PRIVACY.md) says what's sent,
and how to turn it off: set `DO_NOT_TRACK` to `1` as a system environment
variable. A build of your own sends nothing.

## LLM usage

<!--AI_USAGE_DISCLOSED-->
Anthropic's Claude Code using the model Claude Opus 5.5 was used to accelerate
the iteration of this project.

## License

beamdump is free software: you can redistribute it and/or modify it under the
terms of the GNU Affero General Public License as published by the Free
Software Foundation, either version 3 or (at your option) any later version.
See [LICENSE.md](LICENSE.md).
