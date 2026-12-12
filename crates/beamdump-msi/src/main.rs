//! beamdump-msi: builds beamdump's Windows Installer package, for winget as
//! `Regulad.beamdump`, as Warlock's and Koala's are built: with Windows' own
//! tools only, the Windows Installer API (`msi.dll`) writing the database and
//! `makecab` packing the files, through fe-msi-kit.
//!
//! ```text
//! cargo run -p beamdump-msi [-- --arch x64|arm64] [--out PATH] [--no-build] [--version VERSION]
//! cargo run -p beamdump-msi -- winget --msi MSI --url URL [--msi MSI --url URL] [--out DIR]
//! ```
//!
//! Builds `beamdump` in release for the processor `--arch` names (by default
//! this computer's), unless `--no-build`, and writes
//! `target/msi/beamdump-<version>-<arch>.msi`, a package for that processor
//! alone ([`Architecture`]). It installs, for every user of the computer,
//! into `C:\Program Files\beamdump`, which joins the system `PATH`:
//! - `beamdump.exe`, and the `beamdump` service, which runs it: started with
//!   Windows, delayed, as LocalService, with its own service SID and only the
//!   privileges it needs ([`tables`]). The package starts it once it's
//!   installed, and stops and deletes it when beamdump is removed;
//! - `beamdump setup` once the service exists and before it starts, which
//!   sets the service's restart-on-failure actions, as SYSTEM (beamdump's
//!   `service::setup` says why the package can't set them itself);
//! - the Event Log source `beamdump`, in the Application log, whose messages
//!   are `beamdump.exe`'s own, as eventlog's `register` would write it;
//! - beamdump's license, its privacy policy and the third-party notices
//!   ([`notices`]).
//!
//! It installs only where beamdump can run, and says what's missing
//! otherwise: **usbip-win2** ([`USBIP_MIN`] or later), whose client attaches
//! the speaker, found where beamdump runs it. winget installs it first: the
//! manifests [`winget`] writes depend on it. The programs link the C runtime
//! statically (`.cargo/config.toml`), so no Visual C++ runtime is needed.
//!
//! A newer version replaces an older one, and a rebuild of the same version
//! replaces itself; an older one won't install over a newer one.
//!
//! Started by hand, it shows its own pages ([`ui`]); silent installs,
//! winget's among them, show none.
//!
//! What's here is beamdump's own: its files, components and service, what it
//! looks for, its custom action and its words. The machinery is fe-msi-kit's.
//! Sequence numbers are Windows Installer's suggested ones.

mod license;
mod notices;
mod ui;

use std::path::{Path, PathBuf};
use std::process::Command;

use fe_msi_kit::winget::{self, Dependency, Installer, Manifest};
use fe_msi_kit::{
    Architecture, CA_DEFERRED, CA_EXE_FILE, CA_NO_IMPERSONATE, COMPONENT_64BIT, Database, HKLM, Payload, Result,
    SERVICE_AUTO_START, SERVICE_CONFIG_DELAYED_AUTO_START, SERVICE_CONFIG_FAILURE_ACTIONS_FLAG, SERVICE_CONFIG_INSTALL,
    SERVICE_CONFIG_REINSTALL, SERVICE_CONFIG_REQUIRED_PRIVILEGES, SERVICE_CONFIG_SERVICE_SID, SERVICE_DELETE_UNINSTALL,
    SERVICE_ERROR_NORMAL, SERVICE_OWN_PROCESS, SERVICE_START_INSTALL, SERVICE_STOP_INSTALL, SERVICE_STOP_UNINSTALL,
    Search, Summary, Table, UPGRADE_MAX_INCLUSIVE, UPGRADE_MIGRATE_FEATURES, UPGRADE_ONLY_DETECT, date_product_version,
    file_table, media_table, n, new_guid, package_properties, s, schema, sequence, with_sizes,
};

// GUIDs that never change. Generated once with PowerShell 7.6.11's
// `[guid]::NewGuid()` on 2026-12-11, while writing this builder.
// - The upgrade code ties every version of beamdump together, on either
//   processor: Windows Installer finds an installed beamdump to replace by it.
// - A component's GUID is how Windows Installer counts that component across
//   versions and products, so each stays with its key file for good. A new
//   file that isn't one of these goes in a new component with a new GUID,
//   generated the same way and noted here.
// The product code and package code are new for every build (`new_guid`).
const UPGRADE_CODE: &str = "{C177CCC1-6245-45B6-9BC4-AAB33114C83C}";
/// Key file `beamdump.exe`; the service, its Event Log source and the `PATH`
/// entry hang off it.
const COMPONENT_BEAMDUMP: &str = "{D59D76F8-021B-4C00-88F5-B97FAAEBF82A}";
/// Key file `LICENSE.md`.
const COMPONENT_LICENSES: &str = "{36D99E0A-47DF-4B6F-ADAF-E352BF153928}";
/// Key file `PRIVACY.md`, the privacy policy.
const COMPONENT_DIAGNOSTICS: &str = "{1DB5CF41-6512-4F1F-B9C8-D51D361C3E53}";
/// Key file `THIRD-PARTY-NOTICES.txt`.
const COMPONENT_NOTICES: &str = "{BDDA3D8C-C2C9-4E88-8ABA-23B2C112A46B}";

/// The least usbip-win2, as Koala's package takes: 0.9.7.8 bugchecks Windows
/// when a program closes an emulated device's stream (Koala's `koala-msi`).
const USBIP_MIN: &str = "0.9.8.0";
/// [`USBIP_MIN`] for the file search, which a file at exactly its floor
/// passes only if its language matches (`Search::file`): one below it.
const USBIP_FLOOR: &str = "0.9.7.65535";
/// Set by AppSearch when usbip-win2's client is there at [`USBIP_MIN`] or
/// later: `%ProgramFiles%\USBip\usbip.exe`, where its installer puts it and
/// beamdump runs it (usbip-audio's `usbip_exe::find`).
const USBIP_FOUND: &str = "USBIPFOUND";

/// The property recording beamdump's version, the date, for `winget`: the
/// ProductVersion can't be it ([`date_product_version`]).
const VERSION_PROPERTY: &str = "BeamdumpVersion";
/// The property recording the processor the package is for, as winget names
/// it ([`Architecture::winget`]), for `winget`.
const ARCHITECTURE_PROPERTY: &str = "BeamdumpArchitecture";

/// As the winget package's publisher, as Warlock's and Koala's.
const MANUFACTURER: &str = "Regulad";
/// The winget package, and its dependency.
const PACKAGE: &str = "Regulad.beamdump";
const USBIP_PACKAGE: &str = "vadimgrn.usbip-win2";
/// beamdump's repository, where its privacy policy is published.
const REPOSITORY: &str = "https://github.com/regulad/beamdump";
const DESCRIPTION: &str = "A playback device for Windows that plays nowhere";
const CABINET: &str = "beamdump.cab";

/// The service's name, and its Event Log source's: beamdump's
/// `service::NAME`.
const SERVICE: &str = "beamdump";
/// LocalService: the speaker needs no more than an ordinary account's
/// rights, and nothing of the computer's own.
const SERVICE_ACCOUNT: &str = r"NT AUTHORITY\LocalService";
/// The privileges the service keeps, separated by `[~]`: the service manager
/// removes every other one from its token. Changing notifications, which
/// every process has, and creating a global object, for beamdump's
/// one-at-a-time mutex in `Global\` (beamdump's `console::only_one`).
const SERVICE_PRIVILEGES: &str = "SeChangeNotifyPrivilege[~]SeCreateGlobalPrivilege";
/// Where the Event Log finds the source's messages.
const EVENT_SOURCE: &str = r"SYSTEM\CurrentControlSet\Services\EventLog\Application\beamdump";

/// Custom action type 18 (run an EXE installed with the product), deferred,
/// not impersonating, so as SYSTEM.
const CA_EXE_AS_SYSTEM: i32 = CA_EXE_FILE | CA_DEFERRED | CA_NO_IMPERSONATE;
/// ServiceControl events: start on install, stop on install and uninstall,
/// delete on uninstall.
const CONTROL_EVENTS: i32 =
    SERVICE_START_INSTALL | SERVICE_STOP_INSTALL | SERVICE_STOP_UNINSTALL | SERVICE_DELETE_UNINSTALL;
/// MsiServiceConfig events: install and reinstall.
const CONFIG_EVENTS: i32 = SERVICE_CONFIG_INSTALL | SERVICE_CONFIG_REINSTALL;

/// The Rust target a package's programs are built for.
fn target(architecture: Architecture) -> &'static str {
    match architecture {
        Architecture::X64 => "x86_64-pc-windows-msvc",
        Architecture::Arm64 => "aarch64-pc-windows-msvc",
    }
}

/// Every table, filled in. `version` is beamdump's, a date, and
/// `product_version` the package's ([`date_product_version`]).
fn tables(
    (version, product_version): (&str, &str),
    architecture: Architecture,
    product_code: &str,
    (license, privacy): (&str, &str),
    files: &[(Payload, u64)],
) -> Vec<Table> {
    let ui = ui::build(license, privacy);
    let ui_properties = ui.properties();
    let mut all = ui.into_tables();

    let mut property = schema::property();
    let secure = format!("OLDERFOUND;NEWERFOUND;{USBIP_FOUND}");
    for (k, v) in [
        (VERSION_PROPERTY, version),
        (ARCHITECTURE_PROPERTY, architecture.winget()),
        ("ProductCode", product_code),
        ("UpgradeCode", UPGRADE_CODE),
        ("ProductName", "beamdump"),
        ("ProductVersion", product_version),
        ("Manufacturer", MANUFACTURER),
        ("ProductLanguage", "1033"),
        ("ALLUSERS", "1"),
        ("ARPNOMODIFY", "1"),
        ("ARPCOMMENTS", DESCRIPTION),
        ("ARPURLINFOABOUT", REPOSITORY),
        // Set in the UI (FindRelatedProducts, AppSearch), used by the
        // elevated part.
        ("SecureCustomProperties", &secure),
    ] {
        property.row(vec![s(k), s(v)]);
    }
    for (k, v) in &ui_properties {
        property.row(vec![s(k), s(v)]);
    }
    all.push(property);

    // ProgramFiles64Folder is `C:\Program Files` on ARM64 too.
    let mut directory = schema::directory();
    directory
        .row(vec![s("TARGETDIR"), None, s("SourceDir")])
        .row(vec![s("ProgramFiles64Folder"), s("TARGETDIR"), s(".")])
        .row(vec![s("INSTALLDIR"), s("ProgramFiles64Folder"), s("beamdump")]);
    all.push(directory);

    let components = [
        ("Beamdump", COMPONENT_BEAMDUMP, "beamdump.exe"),
        ("Licenses", COMPONENT_LICENSES, "LICENSE.md"),
        ("Diagnostics", COMPONENT_DIAGNOSTICS, "PRIVACY.md"),
        ("Notices", COMPONENT_NOTICES, "THIRD-PARTY-NOTICES.txt"),
    ];
    let mut component = schema::component();
    // msidbComponentAttributes64bit stands for ARM64 as well as x64.
    for (name, guid, key) in components {
        component.row(vec![s(name), s(guid), s("INSTALLDIR"), n(COMPONENT_64BIT), None, s(key)]);
    }
    all.push(component);

    let mut feature = schema::feature();
    feature.row(vec![s("Beamdump"), None, s("beamdump"), s(DESCRIPTION), n(1), n(1), s("INSTALLDIR"), n(0)]);
    all.push(feature);

    let mut feature_components = schema::feature_components();
    for (name, _, _) in components {
        feature_components.row(vec![s("Beamdump"), s(name)]);
    }
    all.push(feature_components);

    all.push(file_table(files));
    all.push(media_table(CABINET, files.len()));

    let mut registry = schema::registry();
    registry
        // `-` with no value: the key goes, whole, as beamdump is removed.
        .row(vec![s("EventSource"), n(HKLM), s(EVENT_SOURCE), s("-"), None, s("Beamdump")])
        .row(vec![
            s("EventMessageFile"),
            n(HKLM),
            s(EVENT_SOURCE),
            s("EventMessageFile"),
            s("[#beamdump.exe]"),
            s("Beamdump"),
        ]);
    all.push(registry);

    let mut environment = schema::environment();
    // `=`: set on install; `-`: removed on uninstall; `*`: the system's.
    // `[~];` appends to what's there.
    environment.row(vec![s("BeamdumpPath"), s("=-*PATH"), s("[~];[INSTALLDIR]"), s("Beamdump")]);
    all.push(environment);

    let mut service_install = schema::service_install();
    service_install.row(vec![
        s("BeamdumpService"),
        s(SERVICE),
        s("beamdump"),
        n(SERVICE_OWN_PROCESS),
        n(SERVICE_AUTO_START),
        n(SERVICE_ERROR_NORMAL),
        None,
        None,
        s(SERVICE_ACCOUNT),
        None,
        s("service"),
        s("Beamdump"),
        s(DESCRIPTION),
    ]);
    all.push(service_install);

    let mut service_control = schema::service_control();
    service_control.row(vec![s("BeamdumpServiceControl"), s(SERVICE), n(CONTROL_EVENTS), None, n(1), s("Beamdump")]);
    all.push(service_control);

    let mut service_config = schema::msi_service_config();
    let config = |name: &str, kind: i32, argument: &str| {
        vec![s(name), s(SERVICE), n(CONFIG_EVENTS), n(kind), s(argument), s("Beamdump")]
    };
    service_config
        // Started after the rest of boot, as Parker decided.
        .row(config("BeamdumpDelayedStart", SERVICE_CONFIG_DELAYED_AUTO_START, "1"))
        // SERVICE_SID_TYPE_UNRESTRICTED: NT SERVICE\beamdump, for ACLs.
        .row(config("BeamdumpServiceSid", SERVICE_CONFIG_SERVICE_SID, "1"))
        // Restarted when it stops with an error too, not only on a crash:
        // beamdump reports a failed attach as one (its `service::report`).
        .row(config("BeamdumpFailureFlag", SERVICE_CONFIG_FAILURE_ACTIONS_FLAG, "1"))
        .row(config("BeamdumpPrivileges", SERVICE_CONFIG_REQUIRED_PRIVILEGES, SERVICE_PRIVILEGES));
    all.push(service_config);

    // No MsiServiceConfigFailureActions: Windows Installer fails to set
    // restart actions (error 1939), as Warlock found. `beamdump setup` sets
    // them.
    let mut custom = schema::custom_action();
    custom.row(vec![s("BeamdumpSetup"), n(CA_EXE_AS_SYSTEM), s("beamdump.exe"), s("setup"), None]);
    all.push(custom);

    let mut upgrade = schema::upgrade();
    upgrade
        // Up to and including this version: replaced.
        .row(vec![
            s(UPGRADE_CODE),
            None,
            s(product_version),
            None,
            n(UPGRADE_MIGRATE_FEATURES | UPGRADE_MAX_INCLUSIVE),
            None,
            s("OLDERFOUND"),
        ])
        // Newer: only noticed, to refuse the install.
        .row(vec![s(UPGRADE_CODE), s(product_version), None, None, n(UPGRADE_ONLY_DETECT), None, s("NEWERFOUND")]);
    all.push(upgrade);

    // usbip-win2's client, where its installer puts it and beamdump runs it.
    let mut search = Search::new();
    search.file("SigUsbip", "usbip.exe", Some(USBIP_FLOOR), r"[ProgramFiles64Folder]USBip", &[USBIP_FOUND]);
    all.extend(search.into_tables());

    let mut launch = schema::launch_condition();
    launch
        .row(vec![s("VersionNT64"), s("beamdump needs 64-bit Windows.")])
        .row(vec![s("NOT NEWERFOUND"), s("A newer version of beamdump is already installed.")])
        // Not needed to repair or remove beamdump.
        .row(vec![
            s(&format!("Installed OR {USBIP_FOUND}")),
            s(&format!(
                "beamdump needs usbip-win2 {USBIP_MIN} or later, whose client attaches its speaker. Install it \
                 first (winget install {USBIP_PACKAGE}, or https://github.com/vadimgrn/usbip-win2/releases), then \
                 run this again."
            )),
        ]);
    all.push(launch);

    let ui_sequence: Vec<(&str, Option<&str>, i32)> = [
        ("FindRelatedProducts", None, 25),
        ("AppSearch", None, 50),
        ("LaunchConditions", None, 100),
        ("CostInitialize", None, 800),
        ("FileCost", None, 900),
        ("CostFinalize", None, 1000),
        ("MigrateFeatureStates", None, 1200),
        ("ExecuteAction", None, 1300),
    ]
    .into_iter()
    .chain(fe_msi_kit::ui::sequence(ui::FIRST))
    .collect();
    all.push(sequence("InstallUISequence", &ui_sequence));
    let install = Some("NOT REMOVE~=\"ALL\"");
    all.push(sequence(
        "InstallExecuteSequence",
        &[
            ("FindRelatedProducts", None, 25),
            ("AppSearch", None, 50),
            ("LaunchConditions", None, 100),
            ("ValidateProductID", None, 700),
            ("CostInitialize", None, 800),
            ("FileCost", None, 900),
            ("CostFinalize", None, 1000),
            ("MigrateFeatureStates", None, 1200),
            ("InstallValidate", None, 1400),
            // The old version goes first, whole, service and all, as
            // Warlock's does: its service stops and is deleted before the new
            // one is installed. Koala's goes after the new version is in,
            // because its FFmpeg DLLs are components both versions share,
            // which beamdump hasn't.
            ("RemoveExistingProducts", None, 1401),
            ("InstallInitialize", None, 1500),
            ("ProcessComponents", None, 1600),
            ("UnpublishFeatures", None, 1800),
            ("StopServices", Some("VersionNT"), 1900),
            ("DeleteServices", Some("VersionNT"), 2000),
            ("RemoveRegistryValues", None, 2600),
            ("RemoveEnvironmentStrings", None, 3300),
            ("RemoveFiles", None, 3500),
            ("RemoveFolders", None, 3600),
            ("CreateFolders", None, 3700),
            ("InstallFiles", None, 4000),
            ("WriteRegistryValues", None, 5000),
            ("WriteEnvironmentStrings", None, 5200),
            ("InstallServices", Some("VersionNT"), 5800),
            ("MsiConfigureServices", Some("VersionNT"), 5850),
            // Once the service exists (for its failure actions), before it
            // starts.
            ("BeamdumpSetup", install, 5875),
            ("StartServices", Some("VersionNT"), 5900),
            ("RegisterUser", None, 6000),
            ("RegisterProduct", None, 6100),
            ("PublishFeatures", None, 6300),
            ("PublishProduct", None, 6400),
            ("InstallFinalize", None, 6600),
        ],
    ));
    all.push(sequence(
        "AdminUISequence",
        &[
            ("CostInitialize", None, 800),
            ("FileCost", None, 900),
            ("CostFinalize", None, 1000),
            ("ExecuteAction", None, 1300),
        ],
    ));
    all.push(sequence(
        "AdminExecuteSequence",
        &[
            ("CostInitialize", None, 800),
            ("FileCost", None, 900),
            ("CostFinalize", None, 1000),
            ("InstallValidate", None, 1400),
            ("InstallInitialize", None, 1500),
            ("InstallAdminPackage", None, 3900),
            ("InstallFiles", None, 4000),
            ("InstallFinalize", None, 6600),
        ],
    ));
    all.push(sequence(
        "AdvtExecuteSequence",
        &[
            ("CostInitialize", None, 800),
            ("CostFinalize", None, 1000),
            ("InstallValidate", None, 1400),
            ("InstallInitialize", None, 1500),
            ("PublishFeatures", None, 6300),
            ("PublishProduct", None, 6400),
            ("InstallFinalize", None, 6600),
        ],
    ));
    all
}

/// beamdump's version, as its releases are named and tagged: a date,
/// `2026.12.11`, or a later release of the day, `2026.12.11_1`, from the
/// workspace's `2026.12.11+1`, as beamdump's `version()` reads it.
fn beamdump_version() -> String {
    env!("CARGO_PKG_VERSION").replacen('+', "_", 1)
}

fn build(root: &Path, out: &Path, version: &str, architecture: Architecture) -> Result<()> {
    let product_version = date_product_version(version)?;
    let release = root.join("target").join(target(architecture)).join("release");
    let work = out.with_extension("notices");
    std::fs::create_dir_all(&work)?;
    let notices = work.join(notices::FILE);
    std::fs::write(&notices, notices::generate(root)?)?;
    // The File key, the component, the `short|long` name, the source, and
    // whether it's vital.
    let payload = [
        ("beamdump.exe", "Beamdump", "beamdump.exe", release.join("beamdump.exe"), true),
        ("LICENSE.md", "Licenses", "LICENSE.MD|LICENSE.md", root.join("LICENSE.md"), false),
        ("PRIVACY.md", "Diagnostics", "PRIVACY.MD|PRIVACY.md", root.join("PRIVACY.md"), false),
        ("THIRD-PARTY-NOTICES.txt", "Notices", "NOTICES.TXT|THIRD-PARTY-NOTICES.txt", notices, false),
    ];
    let files = with_sizes(payload.into_iter().map(|(key, component, name, source, vital)| Payload {
        key: key.into(),
        component: component.into(),
        name: name.into(),
        source,
        vital,
    }))?;
    let license = license::page(root)?;
    let privacy = license::privacy(root)?;

    let product_code = new_guid()?;
    let package_code = new_guid()?;
    let db = Database::create(out)?;
    let versions = (version, product_version.as_str());
    for t in tables(versions, architecture, &product_code, (&license, &privacy), &files) {
        db.import(&t)?;
    }
    db.cabinet(CABINET, &files)?;
    let template = format!("{};1033", architecture.platform());
    db.summary(&Summary {
        subject: "beamdump",
        author: MANUFACTURER,
        keywords: "Installer, audio, speaker, service",
        comments: "This installer database contains the logic and data required to install beamdump.",
        template: &template,
        package_code: &package_code,
        application: "beamdump-msi (Windows Installer API)",
    })?;
    db.commit()?;
    std::fs::remove_dir_all(&work)?;
    println!(
        "{} (beamdump {version} for {}, ProductVersion {product_version}, product code {product_code})",
        out.display(),
        architecture.winget()
    );
    Ok(())
}

/// Writes winget's three manifests (version, installer, default locale) for
/// `packages`, one for each processor, each with the URL it's to be
/// downloaded from, into `out` (by default `target/msi/winget/<version>`).
fn winget(root: &Path, packages: &[(PathBuf, String)], out: Option<PathBuf>) -> Result<()> {
    let properties = packages.iter().map(|(msi, _)| package_properties(msi)).collect::<Result<Vec<_>>>()?;
    let mut installers = Vec::new();
    for ((msi, url), p) in packages.iter().zip(&properties) {
        let recorded = p.get(ARCHITECTURE_PROPERTY).map(String::as_str);
        let architecture = Architecture::ALL
            .into_iter()
            .find(|a| Some(a.winget()) == recorded)
            .ok_or_else(|| format!("{}: no {ARCHITECTURE_PROPERTY} property naming x64 or arm64", msi.display()))?;
        installers.push(Installer { architecture, msi, properties: p, url });
    }
    let first = properties.first().ok_or("winget needs at least one --msi")?;
    // beamdump's version, the date, which winget carries as its own; winget
    // knows the installed product by its ProductVersion.
    let version = first.get(VERSION_PROPERTY).ok_or_else(|| format!("no {VERSION_PROPERTY} property"))?;
    if let Some((i, _)) = properties.iter().enumerate().find(|(_, p)| p.get(VERSION_PROPERTY) != Some(version)) {
        return Err(format!("{} isn't beamdump {version}", packages[i].0.display()).into());
    }
    let package_version = winget::date_package_version(version);
    let dependencies = [Dependency { package: USBIP_PACKAGE, min_version: Some(USBIP_MIN.into()) }];
    let manifest = Manifest {
        package: PACKAGE,
        name: "beamdump",
        generator: "beamdump-msi",
        license: "AGPL-3.0-or-later",
        short_description: DESCRIPTION,
        // The privacy policy as of this version's tag.
        privacy_url: Some(format!("{REPOSITORY}/blob/v{version}/PRIVACY.md")),
        dependencies_note: Some("usbip-win2, whose client attaches the speaker."),
        dependencies: &dependencies,
        package_version: Some(&package_version),
    };
    let manifests = winget::manifests_for(&manifest, &installers)?;
    let dir = out.unwrap_or_else(|| root.join("target").join("msi").join("winget").join(version));
    std::fs::create_dir_all(&dir)?;
    for (name, text) in manifests {
        std::fs::write(dir.join(&name), text)?;
        println!("{}", dir.join(name).display());
    }
    Ok(())
}

const USAGE: &str = "usage: beamdump-msi [--arch x64|arm64] [--out PATH] [--no-build] [--version VERSION]\n       \
                     beamdump-msi winget --msi MSI --url URL [--msi MSI --url URL] [--out DIR]";

/// The repository's root, without the `\\?\` prefix `canonicalize` adds,
/// which makecab can't read.
fn root() -> Result<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    Ok(PathBuf::from(root.to_string_lossy().trim_start_matches(r"\\?\")))
}

fn main() -> Result<()> {
    let root = root()?;
    let mut args = std::env::args().skip(1).peekable();
    if args.peek().is_some_and(|a| a == "winget") {
        args.next();
        let (mut packages, mut out) = (Vec::new(), None);
        while let Some(a) = args.next() {
            match a.as_str() {
                "--msi" => {
                    let msi = PathBuf::from(args.next().ok_or("--msi needs a package")?);
                    if args.next().as_deref() != Some("--url") {
                        return Err(format!("--msi {} needs --url after it\n{USAGE}", msi.display()).into());
                    }
                    let url = args.next().ok_or("--url needs where winget will download the package from")?;
                    packages.push((msi, url));
                }
                "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a folder")?)),
                _ => return Err(format!("unknown argument {a}\n{USAGE}").into()),
            }
        }
        return winget(&root, &packages, out);
    }
    let host =
        Architecture::from_target_arch(std::env::consts::ARCH).ok_or("this computer is neither x64 nor ARM64")?;
    let (mut out, mut no_build, mut version, mut architecture) = (None, false, beamdump_version(), host);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--arch" => {
                let name = args.next().ok_or("--arch needs x64 or arm64")?;
                architecture = Architecture::ALL
                    .into_iter()
                    .find(|a| a.winget() == name)
                    .ok_or_else(|| format!("--arch {name}: x64 or arm64"))?;
            }
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a path")?)),
            "--no-build" => no_build = true,
            // A package of another version than beamdump's (Cargo.toml), as a
            // test's: a later one of the same day.
            "--version" => version = args.next().ok_or("--version needs a version")?,
            _ => return Err(format!("unknown argument {a}\n{USAGE}").into()),
        }
    }
    date_product_version(&version)?;
    if !no_build {
        let status = Command::new("cargo")
            .args(["build", "--release", "--locked", "-p", "beamdump", "--target", target(architecture)])
            .current_dir(&root)
            .status()?;
        if !status.success() {
            return Err("cargo build failed".into());
        }
    }
    let name = format!("beamdump-{version}-{}.msi", architecture.winget());
    let out = out.unwrap_or_else(|| root.join("target").join("msi").join(name));
    // Absolute: Windows Installer's import refuses a relative path (161).
    let out = std::path::absolute(out)?;
    std::fs::create_dir_all(out.parent().ok_or("no folder for --out")?)?;
    build(&root, &out, &version, architecture)
}

#[cfg(test)]
mod tests {
    use fe_msi_kit::Cell;

    use super::*;

    fn all(architecture: Architecture) -> Vec<Table> {
        let versions = ("2026.12.11", "26.12.1100");
        let id = "{00000000-0000-0000-0000-000000000000}";
        tables(versions, architecture, id, ("{\\rtf1 x}", "{\\rtf1 y}"), &[])
    }

    fn rows<'a>(all: &'a [Table], name: &str) -> &'a [Vec<Cell>] {
        &all.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no {name}")).rows
    }

    fn beamdump_source(file: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../beamdump/src").join(file)).unwrap()
    }

    /// beamdump's own version is one the package takes.
    #[test]
    fn beamdump_s_version_is_a_date() {
        let own = beamdump_version();
        assert!(date_product_version(&own).is_ok(), "{own}");
        assert!(!own.contains('+'), "{own}");
    }

    /// The service the package installs is the one beamdump runs as, under
    /// the name it registers with the service manager and logs under.
    #[test]
    fn the_service_is_beamdump_s() {
        assert!(beamdump_source("service.rs").contains(&format!("pub const NAME: &str = \"{SERVICE}\";")));
        assert!(EVENT_SOURCE.ends_with(&format!(r"\Application\{SERVICE}")));
        let all = all(Architecture::X64);
        let service = &rows(&all, "ServiceInstall")[0];
        assert_eq!(service[1].as_deref(), Some(SERVICE));
        assert_eq!(service[8].as_deref(), Some(SERVICE_ACCOUNT));
        // `beamdump service` is how the service manager starts it.
        assert_eq!(service[10].as_deref(), Some("service"));
        let main = beamdump_source("main.rs");
        assert!(main.contains("Some(Command::Service) =>") && main.contains("Some(Command::Setup) =>"));
    }

    /// The global mutex the privileges allow for is the one beamdump makes.
    #[test]
    fn the_service_keeps_the_privilege_its_mutex_needs() {
        assert!(beamdump_source("console.rs").contains(r"Global\"));
        assert!(SERVICE_PRIVILEGES.split("[~]").any(|p| p == "SeCreateGlobalPrivilege"));
    }

    /// The setup runs once the service is installed and configured, before
    /// it starts, as SYSTEM; the old version goes before the new one comes.
    #[test]
    fn setup_runs_between_installing_and_starting_the_service() {
        let all = all(Architecture::X64);
        let execute = rows(&all, "InstallExecuteSequence");
        let at = |action: &str| -> i32 {
            let row = execute.iter().find(|r| r[0].as_deref() == Some(action)).unwrap_or_else(|| panic!("no {action}"));
            row[2].as_deref().unwrap().parse().unwrap()
        };
        assert!(at("InstallServices") < at("MsiConfigureServices"));
        assert!(at("MsiConfigureServices") < at("BeamdumpSetup"));
        assert!(at("BeamdumpSetup") < at("StartServices"));
        assert!(at("InstallValidate") < at("RemoveExistingProducts"));
        assert!(at("RemoveExistingProducts") < at("InstallInitialize"));
        let custom = rows(&all, "CustomAction");
        assert_eq!(custom[0][1].as_deref(), Some(&*CA_EXE_AS_SYSTEM.to_string()));
        assert_eq!(custom[0][3].as_deref(), Some("setup"));
    }

    /// Without usbip-win2 the install stops, saying how to get it; a repair
    /// or removal doesn't need it. It's looked for where beamdump runs it.
    #[test]
    fn usbip_win2_is_required_to_install() {
        let all = all(Architecture::X64);
        let launch = rows(&all, "LaunchCondition");
        let row = launch.iter().find(|r| r[0].as_deref() == Some(&format!("Installed OR {USBIP_FOUND}"))).unwrap();
        assert!(row[1].as_deref().unwrap().contains(USBIP_PACKAGE));
        let dr_locator = rows(&all, "DrLocator");
        assert!(dr_locator.iter().any(|r| r[2].as_deref() == Some(r"[ProgramFiles64Folder]USBip")));
        let property = rows(&all, "Property");
        let secure = property.iter().find(|r| r[0].as_deref() == Some("SecureCustomProperties")).unwrap();
        assert!(secure[1].as_deref().unwrap().split(';').any(|x| x == USBIP_FOUND));
    }

    /// Each package records the processor it's for, as `winget` reads it.
    #[test]
    fn a_package_records_its_processor() {
        for architecture in Architecture::ALL {
            let all = all(architecture);
            let property = rows(&all, "Property");
            let recorded = property.iter().find(|r| r[0].as_deref() == Some(ARCHITECTURE_PROPERTY)).unwrap();
            assert_eq!(recorded[1].as_deref(), Some(architecture.winget()));
        }
    }

    /// Every file's component exists, and every component is the feature's.
    #[test]
    fn every_component_is_installed() {
        let all = all(Architecture::Arm64);
        let components: Vec<&str> = rows(&all, "Component").iter().map(|r| r[0].as_deref().unwrap()).collect();
        let featured: Vec<&str> = rows(&all, "FeatureComponents").iter().map(|r| r[1].as_deref().unwrap()).collect();
        assert_eq!(components, featured);
    }

    #[test]
    fn every_dialog_is_well_formed() {
        fe_msi_kit::ui::check(&ui::build("{\\rtf1 x}", "{\\rtf1 y}").into_tables()).unwrap();
    }
}
