//! Tells beamdump what its release is named after: the commit, and whether a
//! tag is being built; and whether this build sends diagnostics for a trial
//! (`BEAMDUMP_DIAGNOSTICS=1` when building). `diagnostics::BUILD` reads it.

fn main() {
    sentry_util_core::build::emit("BEAMDUMP_DIAGNOSTICS");
}
