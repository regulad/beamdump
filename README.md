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

## Use

```powershell
cargo build --release
.\target\release\beamdump.exe
```

It attaches the device and runs until Ctrl+C, then detaches it and says how
much audio it took, and how loud it was. `--stop-file <PATH>` also stops it
when that file appears, for scripts. One runs at a time.

## License

beamdump is free software: you can redistribute it and/or modify it under the
terms of the GNU Affero General Public License as published by the Free
Software Foundation, either version 3 or (at your option) any later version.
See [LICENSE.md](LICENSE.md).
