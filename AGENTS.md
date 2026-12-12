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
- **Installed as a service,** as Parker decided: a package for each
  processor installs beamdump as the `beamdump` service, which starts with
  Windows, delayed, and keeps the speaker attached. Its winget identifier is
  `Regulad.beamdump`; the product, its folder and the service are all named
  `beamdump`. Run from a console, it attaches the speaker until Ctrl+C.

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
- **Windows' default playback devices:** beamdump reads them before
  attaching, and puts back each one Windows moves to the speaker, until they
  stay put for 5 s (`defaults.rs`), as Parker decided once beamdump became a
  service. Setting one takes `IPolicyConfig`, which Windows doesn't
  document, through com-policy-config. What it put back names devices, so
  it's logged with `sentry_util::LOCAL` (Diagnostics, below).

## What attaching it found

On Parker's machine on 2026-12-10, with usbip-win2 0.9.8.1:

- **Windows made the speaker its default playback device** as it appeared,
  for both the console and communications roles, so everything else Parker
  played went to it and was dropped (13 s of audio, at up to -0.1 dBFS).
  When beamdump detached it, Windows went back to the device it had before.
  So beamdump puts the defaults back (How it works, above).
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

## The service

`beamdump service` is what Windows' service manager runs (`service.rs`), as
Warlock (`regulad/Warlock`) runs as its own.

- **As LocalService,** started automatically, delayed. It reports itself
  running at once, then keeps trying to attach for 60 s, in case usbip-win2
  isn't ready as Windows starts. A stop that takes over 15 s ends the
  process without detaching.
- **Its privileges** are `SeChangeNotifyPrivilege`, and
  `SeCreateGlobalPrivilege`, which the one-at-a-time `Global\` mutex needs
  (`console::only_one`). Its SID type is unrestricted.
- **It starts again after it fails:** after 5 s, 10 s, then 60 s, forgiven
  after a day, as Warlock's. The package's `MsiServiceConfigFailureActions`
  can't set restarts (Windows Installer fails with error 1939, as Warlock
  found), so the package runs `beamdump setup`, as SYSTEM, between
  installing and starting the service. The service's failure flag has an
  error exit count as a failure too.
- **It logs to the Event Log,** under the source `beamdump` in the
  Application log, whose key the package writes, with `EventMessageFile`
  naming `beamdump.exe`, which carries the `eventlog` crate's messages.

Installed from its package, beamdump 2026.12.11 with usbip-win2 0.9.8.1
did this on Parker's machine:

- **LocalService attached the speaker** within 1 s of the service running.
- **Killed, the service was back** within 6 s, and attached again.
- **Stopped, it detached,** and logged what it had taken.
- **Uninstalled, nothing was left:** no service, files, `PATH` entry, Event
  Log source, speaker or usbip-win2 port.
- **Windows didn't move the defaults** on any of those attaches, as on a
  second attach in a row (What attaching it found, above), so putting them
  back wasn't needed there.

## The package

`crates/beamdump-msi` builds the MSI with Windows' own Windows Installer API
and `makecab`, on fe-msi-kit (`regulad/fe-msi-kit`, at a commit), as Koala's
and ChronoTV's builders do. `cargo run -p beamdump-msi [-- --arch x64|arm64]`
builds beamdump for that processor and writes
`target/msi/beamdump-<version>-<arch>.msi`, and
`cargo run -p beamdump-msi -- winget --msi <MSI> --url <URL> [...]` writes
one set of winget manifests for both processors' packages. Its header
comments and tests say what the package holds; in short:

- **A package for each processor:** the Template Summary property names one
  platform. Each records its processor (`BeamdumpArchitecture`) and
  beamdump's version (`BeamdumpVersion`), which `winget` reads.
- **usbip-win2 0.9.8.0 or later is required:** the package finds its
  `usbip.exe` in `%ProgramFiles%\USBip` (a launch condition), and the
  manifests declare `vadimgrn.usbip-win2` as a dependency.
- **It installs** `beamdump.exe`, the license, the privacy policy and the
  third-party notices in `%ProgramFiles%\beamdump`, puts the folder on the
  system `PATH`, and registers the service and the Event Log source. An
  upgrade removes the older version first, as Warlock's does for its
  service.
- **No Visual C++ runtime is needed:** beamdump links the C runtime
  statically (`.cargo/config.toml`). Koala's package checks for the runtime
  instead, but fe-msi-kit's check knows only x64's.
- **The third-party notices** come from cargo-about 0.9.3 (`about.toml`),
  which doesn't recognize the license files of windows-rs's crates or
  `sync_wrapper`'s: `about.toml` clarifies them.

## Versions and releases

- **beamdump's version is the release's date** (`Cargo.toml` says how a
  later release of the same day is written), and a release is tagged
  `v<version>`, an annotated tag whose message is the release's notes.
- **Its package's `ProductVersion`** is fe-msi-kit's `date_product_version`
  of it: `2026.12.11` is `26.12.1100`.
- **`.github/workflows/check.yml`** runs the hooks (LTeX+ and Codebook
  aside, which take dotfiles' settings), the tests, and an unsigned package,
  on x64 (`windows-2025`) and on ARM64 (`windows-11-arm`), the hooks on x64
  only.
- **`.github/workflows/build.yml`** runs on a `v*` tag, or by hand. It
  builds each processor's beamdump on its own runner, signs both with Azure
  Artifact Signing, packages both on x64, and signs the packages: from the
  `release` environment for a tag, from `testing`, with a test certificate,
  otherwise. A tag's run also writes the winget manifests, publishes a
  GitHub pre-release of the packages and manifests (`build.yml` says why
  it's a pre-release), uploads the debug files to
  Sentry, and makes the release there. Its header comment says why each job
  holds only what it does.
- **The environments, their secrets, and the Sentry project** are homelab's
  (`regulad/homelab`'s `tofu/github`, `tofu/azure` and `tofu/sentry`).

## Diagnostics

`crates/beamdump/src/diagnostics.rs` says what beamdump sends to Sentry,
through sentry-util (`regulad/sentry-util-rs`, at a commit), as Warlock and
Koala send theirs, and `PRIVACY.md` discloses it.

- **Only releases send:** a tagged build has the DSN built in, as does one
  built with `BEAMDUMP_DIAGNOSTICS=1`, for a trial. `DO_NOT_TRACK` in
  beamdump's own environment turns it off: for the service, the system's.
- **Nothing that names a device leaves:** a device's name can hold its
  owner's, so what names one is logged with `sentry_util::LOCAL`, which the
  console and the Event Log have and Sentry doesn't. A test captures what a
  run would send and checks it.
- **A change that sends more updates `PRIVACY.md`** in the same commit.

## Layout

The root holds what its tools read from there: `Cargo.toml` and
`Cargo.lock` (Cargo), `rustfmt.toml` (rustfmt, 120 columns, as Koala's),
`deny.toml` (cargo-deny), `about.toml` (cargo-about),
`.pre-commit-config.yaml` and `git-conventional-commits.yaml` (pre-commit and
its commit-message hook), `.gitattributes` and `.gitignore` (Git),
`PRIVACY.md`, which the package installs and its manifests link, and
`LICENSE.md`, the AGPL as gnu.org publishes it, byte for byte. The crates are
in `crates/`: `beamdump`, the program, and `beamdump-msi`, its package's
builder. `.cargo/` holds Cargo's settings, `.github/` the workflows and the
repository's settings for the Settings app, and
`.vscode/ltex.dictionary.en-US.txt` the words LTeX+ and Codebook read.

## License

AGPL-3.0-or-later.
