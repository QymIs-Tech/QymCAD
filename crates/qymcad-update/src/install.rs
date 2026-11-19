//! How this copy was installed, and the signature of the request.
//!
//! The kind of install decides whether to ask at all (inside Flatpak there is no network) and is the one fact of the
//! signature besides the version and the system.

use std::path::PathBuf;

use qymcad_home::Platform;

use crate::latest::ReleaseTag;

/// How the copy was installed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Install {
    /// A single `AppImage` file the person keeps wherever they like.
    AppImage,
    /// A package of the system: anything that put the program under `/usr` or `/opt`.
    System,
    /// The Windows installer, which is also what `winget` installs.
    Msi,
    /// A macOS `.app` bundle.
    App,
    /// An unpacked archive, or a build somebody made themselves.
    Portable,
    /// Inside a Flatpak sandbox, where there is no network.
    Flatpak,
}

impl Install {
    /// Every kind, so a walk over them cannot miss one added later.
    pub const ALL: &'static [Install] =
        &[Install::AppImage, Install::System, Install::Msi, Install::App, Install::Portable, Install::Flatpak];

    /// The word in the request signature: ASCII, lower case, one word.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Install::AppImage => "appimage",
            Install::System => "system",
            Install::Msi => "msi",
            Install::App => "app",
            Install::Portable => "portable",
            Install::Flatpak => "flatpak",
        }
    }

    /// Whether this copy can ask at all. Inside Flatpak it cannot: the manifest carries no network permission, the
    /// store updates the package itself, and a request that never leaves is a menu item, a setting and a badge that
    /// are present and dead.
    #[must_use]
    pub const fn may_ask(self) -> bool {
        match self {
            Install::Flatpak => false,
            Install::AppImage | Install::System | Install::Msi | Install::App | Install::Portable => true,
        }
    }

    /// The kind decided from what the environment says. Each answer comes from something the installer or the
    /// runtime put there; what cannot be told apart honestly falls through to `Portable`, which asks anyway and points
    /// at the release page, the safe end of being wrong.
    #[must_use]
    pub fn from_facts(facts: &InstallFacts) -> Install {
        // the sandbox first: inside it the other marks may be present too, and it outranks them all
        if facts.sandbox == Sandbox::Flatpak {
            return Install::Flatpak;
        }
        // the AppImage runtime itself sets `APPIMAGE`
        if facts.appimage.as_deref().is_some_and(|path| !path.is_empty()) {
            return Install::AppImage;
        }
        let Some(exe) = &facts.exe else { return Install::Portable };
        let path = exe.to_string_lossy();
        match facts.os {
            Platform::Mac if path.contains(".app/Contents/") => Install::App,
            // Windows has no marker of its own without reading the registry; only the installer writes under
            // Program Files, while an unpacked archive lands in Downloads, on a stick, next to a project
            Platform::Windows if path.to_lowercase().contains("\\program files") => Install::Msi,
            Platform::Linux if path.starts_with("/usr/") || path.starts_with("/opt/") => Install::System,
            Platform::Mac | Platform::Windows | Platform::Linux => Install::Portable,
        }
    }
}

/// Whether the program runs in a sandbox that has its own updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sandbox {
    /// Inside Flatpak (`/.flatpak-info` exists).
    Flatpak,
    /// Not in a sandbox the program knows.
    Plain,
}

/// What the environment says about the install, gathered once so all six kinds can be asked about on one machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallFacts {
    /// The `APPIMAGE` variable, if set.
    pub appimage: Option<String>,
    /// The sandbox.
    pub sandbox: Sandbox,
    /// The path of the running program.
    pub exe: Option<PathBuf>,
    /// The operating system.
    pub os: Platform,
}

impl InstallFacts {
    /// The facts of this process.
    #[must_use]
    pub fn of_this_process() -> InstallFacts {
        let in_flatpak = std::path::Path::new("/.flatpak-info").exists();
        InstallFacts {
            appimage: std::env::var("APPIMAGE").ok(),
            sandbox: if in_flatpak { Sandbox::Flatpak } else { Sandbox::Plain },
            exe: std::env::current_exe().ok(),
            os: Platform::current(),
        }
    }
}

/// The signature of the request: `QymCAD/<version> (<os>-<arch>; <install>)`.
///
/// Signed, the site's ordinary log answers how many copies are alive, of which versions, on which systems, without a
/// tracker, an identifier or a third party. No name, no machine, no number issued by the program: three facts that
/// are already written on the download page. Such a log counts requests, not people.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserAgent(String);

impl UserAgent {
    /// The signature of a version and an install on this system.
    #[must_use]
    pub fn new(version: &ReleaseTag, install: Install) -> UserAgent {
        UserAgent(format!(
            "QymCAD/{} ({}-{}; {})",
            version.as_str(),
            std::env::consts::OS,
            std::env::consts::ARCH,
            install.word()
        ))
    }

    /// The signature text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
