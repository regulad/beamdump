//! The package's own pages, for an install started by hand (winget's silent
//! installs never show them), fe-msi-kit's standard ones in beamdump's words,
//! as Koala's are:
//!
//! - License ([`crate::license`]). It asks nothing: the AGPL needn't be
//!   accepted to install or run a program.
//! - Privacy: the privacy policy, `PRIVACY.md`, as it's installed. It asks
//!   nothing either: the policy says how to turn diagnostics off.
//! - Install folder, with a folder browser, then Install.
//! - Progress, then Done, Cancelled or Failed; a confirmation before
//!   cancelling; the error dialog Windows Installer reports through.
//! - Repair or remove, when the package is opened again on a PC that has it.

use fe_msi_kit::ui::{Ends, Step, Ui};

/// The first page of an install.
pub const FIRST: &str = "LicenseDlg";

/// The pages. `license` and `privacy` are the license and privacy pages'
/// RTF.
pub fn build(license: &str, privacy: &str) -> Ui {
    let mut ui = Ui::new("beamdump");

    let step = Step {
        dialog: FIRST,
        title: "License",
        description: "beamdump is free software, under this license.",
        back: None,
        next: Some("PrivacyDlg"),
        before: &[],
    };
    let note = "You don't have to accept this license to install or use beamdump. It says what you may do when \
                you copy, change or share it.";
    ui.document_page(&step, "LicenseText", license, note);

    let step = Step {
        dialog: "PrivacyDlg",
        title: "Privacy",
        description: "What beamdump sends to find and fix problems, and how to turn it off.",
        back: Some(FIRST),
        next: Some("InstallDirDlg"),
        before: &[],
    };
    let note =
        "This is beamdump's privacy policy, which is installed with it. Nothing on this page changes your computer.";
    ui.document_page(&step, "PrivacyText", privacy, note);

    // Install folder, then Install.
    let d = "InstallDirDlg";
    let step = Step {
        dialog: d,
        title: "Install folder",
        description: "Where beamdump goes.",
        back: Some("PrivacyDlg"),
        next: None,
        before: &[],
    };
    ui.folder_page(&step);
    ui.text(
        d,
        "ServiceNote",
        (20, 116, 330, 40),
        "beamdump runs from this folder as a service, which starts with Windows and gives it a speaker, \
         Speakers (beamdump), that plays nowhere. Windows' default playback devices stay as they are.",
    );

    ui.maintenance_page(
        "Puts beamdump's files and its service back as installed.",
        "Removes beamdump, and its speaker with it. usbip-win2 stays.",
    );
    ui.progress_page();
    ui.ends(&Ends {
        installed: "beamdump is installed, and its speaker, Speakers (beamdump), is attached. Whatever plays to \
                    it goes nowhere. It's attached again each time Windows starts.",
        removed: "beamdump is removed, and its speaker with it.",
        finish: &[("EndDialog", "Return", "1")],
        cancelled: None,
        failed: None,
    });
    ui.cancel_dialog();
    ui.error_dialog();
    ui.action_text.row(vec![
        fe_msi_kit::s("BeamdumpSetup"),
        fe_msi_kit::s("Setting the beamdump service to start again after it fails"),
        None,
    ]);
    ui
}
