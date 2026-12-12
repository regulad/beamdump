//! Third-party notices: the licenses of the code built into `beamdump.exe`
//! that isn't beamdump's own, which the package installs as
//! `THIRD-PARTY-NOTICES.txt`, as Warlock's, Koala's and ChronoTV's do.
//! fe-msi-kit's `notices` writes them, as the package is built.
//!
//! The crates linked into `beamdump.exe`: the kit has cargo-about read each
//! crate's license from its own files, so `cargo-about` has to be on `PATH`.
//! `about.toml`, in the root, is its configuration: the licenses beamdump
//! accepts, the targets it's built for, and where a crate's license is when
//! cargo-about doesn't find it. beamdump's own crates aren't third parties,
//! and what only builds or tests it isn't built in. Nothing else is built
//! in: the C runtime it links statically is Microsoft's, which needs no
//! notice.

use std::path::Path;

use fe_msi_kit::Result;
use fe_msi_kit::notices as kit;

/// The file's name, as installed.
pub const FILE: &str = "THIRD-PARTY-NOTICES.txt";

/// cargo-about's configuration, in the root.
const CONFIG: &str = "about.toml";

/// The crate whose program the package installs.
const SHIPPED: &str = "crates/beamdump/Cargo.toml";

/// What the list opens with.
const INTRO: &str = "\
beamdump is built with the following free software, Rust crates, each
taken under the license its entry names first, Sentry's SDK for Rust
among them, which sends beamdump's diagnostics (PRIVACY.md). Each
license follows, by number, after the list. beamdump's own license is
in LICENSE.md.";

/// The notices, as the package installs them.
pub fn generate(root: &Path) -> Result<String> {
    kit::generate(&kit::Notices {
        title: "Third-party software in beamdump",
        intro: INTRO,
        manifests: &[root.join(SHIPPED)],
        config: &root.join(CONFIG),
        components: &[],
        without_files: &[],
    })
}
