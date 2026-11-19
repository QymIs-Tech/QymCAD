//! Where fonts lie, per system and per sandbox. The one job owned here is the list of folders; walking them is
//! [`crate::FontShelf::scan`].
//!
//! The sandboxes matter as much as the systems. Inside Flatpak the host's fonts are mounted read-only under
//! `/run/host` while `/usr/share/fonts` holds only the runtime's few; inside Snap the host's tree appears under
//! `/var/lib/snapd/hostfs`. Neither needs a permission; they need to be looked at, or a person is shown three fonts and
//! none of their own. A Snap sees nothing under `~/.local/share/fonts` (its home permission excludes hidden folders),
//! which is why choosing a font file stays beside the list: the file portal hands over any file the person picks.

use std::env;
use std::path::PathBuf;

use qymcad_home::Platform;

/// What the font folders of a machine are derived from: the system, the folders the environment names, and the
/// program's own font folder of the person. A record, so the list is a pure function a check can give any machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontPlaces {
    /// The system.
    pub os: Platform,
    /// The person's home folder.
    pub home: Option<PathBuf>,
    /// The per-user application data folder of Windows (`LOCALAPPDATA`).
    pub local_app_data: Option<PathBuf>,
    /// The Windows folder (`WINDIR`); `C:\Windows` when the environment does not name it.
    pub windows: Option<PathBuf>,
    /// The program's folder of the person's own fonts, from the home of the program.
    pub own: Option<PathBuf>,
}

impl FontPlaces {
    /// The places of this machine, with the program's own font folder `own`.
    #[must_use]
    pub fn of_this_machine(own: Option<PathBuf>) -> FontPlaces {
        let os = Platform::current();
        let home = match os {
            Platform::Windows => env::var_os("USERPROFILE"),
            Platform::Linux | Platform::Mac => env::var_os("HOME"),
        };
        FontPlaces {
            os,
            home: home.map(PathBuf::from),
            local_app_data: env::var_os("LOCALAPPDATA").map(PathBuf::from),
            windows: env::var_os("WINDIR").map(PathBuf::from),
            own,
        }
    }
}

/// The Windows folder when the environment names none.
const WINDOWS_DEFAULT: &str = "C:\\Windows";

/// The folders of the Linux host as the sandboxes show it: Flatpak's three mounts and Snap's host tree.
const SANDBOX_HOST_FOLDERS: [&str; 4] =
    ["/run/host/fonts", "/run/host/local-fonts", "/run/host/user-fonts", "/var/lib/snapd/hostfs/usr/share/fonts"];

/// Every folder fonts may lie in, the program's own folder first. Folders that do not exist are listed too; the walk
/// passes them over.
#[must_use]
pub fn font_folders(places: &FontPlaces) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = places.own.iter().cloned().collect();
    match places.os {
        Platform::Windows => {
            let windows = places.windows.clone().unwrap_or_else(|| PathBuf::from(WINDOWS_DEFAULT));
            out.push(windows.join("Fonts"));
            if let Some(local) = &places.local_app_data {
                out.push(local.join("Microsoft").join("Windows").join("Fonts"));
            }
        }
        Platform::Mac => {
            out.push(PathBuf::from("/System/Library/Fonts"));
            out.push(PathBuf::from("/Library/Fonts"));
            if let Some(home) = &places.home {
                out.push(home.join("Library").join("Fonts"));
            }
        }
        Platform::Linux => {
            out.push(PathBuf::from("/usr/share/fonts"));
            out.push(PathBuf::from("/usr/local/share/fonts"));
            if let Some(home) = &places.home {
                out.push(home.join(".local").join("share").join("fonts"));
                out.push(home.join(".fonts"));
            }
            out.extend(SANDBOX_HOST_FOLDERS.iter().map(PathBuf::from));
        }
    }
    out
}
