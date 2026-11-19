//! A folder or a file shown in the file manager: each system gets its own manager, named right, and a path with a space
//! in it goes out as one argument, whole.

use std::path::PathBuf;

use qymcad_home::{OsTarget, Platform, command_for};

/// A path shown in the file manager.
struct Shown {
    /// The path, as a person's folder may be named.
    path: &'static str,
}

const SHOWN: &[Shown] = &[
    Shown { path: "/tmp/qym cad settings" },
    Shown { path: "/home/user/Application Support/qym cad" },
    Shown { path: "C:\\Users\\Some One\\My Documents\\qymcad" },
    Shown { path: "/plain" },
];

/// EVERY SYSTEM GETS ITS OWN FILE MANAGER, AND THE PATH GOES OUT AS ONE ARGUMENT, a space in it or not: `explorer` on
/// Windows, `open` on macOS, `xdg-open` elsewhere; the one argument is the path exactly. A command assembled as one
/// string falls apart at the space of `Application Support` and opens the wrong folder or none.
#[test]
fn every_system_shows_a_folder_with_its_own_manager_and_the_path_as_one_argument() {
    let mut failures = Vec::new();
    for platform in Platform::ALL {
        let want = match platform {
            Platform::Linux => "xdg-open",
            Platform::Windows => "explorer",
            Platform::Mac => "open",
        };
        for row in SHOWN {
            for target in [OsTarget::Folder { path: PathBuf::from(row.path) }, OsTarget::File { path: row.path.into() }]
            {
                let command = command_for(&target, platform);
                if command.program != want {
                    failures.push(format!("{platform:?} {target:?}: {} instead of {want}", command.program));
                }
                if command.args != vec![row.path.to_owned()] {
                    failures.push(format!("{platform:?} {target:?}: the arguments are {:?}", command.args));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
