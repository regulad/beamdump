//! The license page's text: what beamdump is licensed under, then the license
//! itself, from the repository's `LICENSE.md`; and the privacy page's,
//! `PRIVACY.md`, as Warlock's, Koala's and ChronoTV's are.
//! `fe_msi_kit::rtf` makes them the RTF a ScrollableText control shows.

use std::path::Path;

use fe_msi_kit::{Result, rtf};

/// What the page says before the license.
const INTRO: [&str; 3] = [
    "**beamdump is free software.**",
    "`beamdump.exe` and this installer's own code are licensed under the GNU Affero General Public License, \
     version 3 or (at your option) any later version. Its source code is at https://github.com/regulad/beamdump. \
     The license follows, and is installed with beamdump.",
    "beamdump is built with other free software, Sentry's SDK for Rust among it, which sends beamdump's \
     diagnostics (PRIVACY.md says what, and how to turn them off): THIRD-PARTY-NOTICES.txt, installed with \
     beamdump, has its licenses.",
];

/// The privacy page's RTF, on one line: `PRIVACY.md`, as it's installed.
pub fn privacy(root: &Path) -> Result<String> {
    let text = std::fs::read_to_string(root.join("PRIVACY.md")).map_err(|e| format!("PRIVACY.md: {e}"))?;
    Ok(rtf::document(&text))
}

/// The license page's RTF, on one line.
pub fn page(root: &Path) -> Result<String> {
    let text = std::fs::read_to_string(root.join("LICENSE.md")).map_err(|e| format!("LICENSE.md: {e}"))?;
    Ok(rtf::page(&INTRO, &[&text]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_one_ascii_line() {
        let rtf = page(&crate::root().unwrap()).unwrap();
        assert!(rtf.is_ascii() && !rtf.contains(['\n', '\r', '\t', '[', ']']));
        assert!(rtf.contains("GNU AFFERO GENERAL PUBLIC LICENSE"), "{rtf}");
    }

    /// The policy, without its Markdown, and without the comments that tell
    /// LTeX+ which rules to skip.
    #[test]
    fn the_privacy_page_is_the_policy() {
        let rtf = privacy(&crate::root().unwrap()).unwrap();
        assert!(rtf.is_ascii() && !rtf.contains(['\n', '\r', '\t', '[', ']']));
        assert!(rtf.contains("DO_NOT_TRACK"), "{rtf}");
        assert!(!rtf.contains('*') && !rtf.contains("LTeX"), "{rtf}");
    }
}
