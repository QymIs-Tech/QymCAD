//! The font folders of each system, by one table: the places of a machine -> the folders, the sandboxes included.

use std::path::PathBuf;

use qymcad_fonts::{FontPlaces, font_folders};
use qymcad_home::Platform;

/// A machine and the folders its fonts lie in.
struct Row {
    places: FontPlaces,
    want: &'static [&'static str],
}

/// A path.
fn path(text: &str) -> PathBuf {
    PathBuf::from(text)
}

#[test]
fn every_machine_of_the_table_lists_its_font_folders() {
    let rows = [
        Row {
            places: FontPlaces {
                os: Platform::Linux,
                home: Some(path("/home/someone")),
                local_app_data: None,
                windows: None,
                own: Some(path("/home/someone/.local/share/qymcad/fonts")),
            },
            want: &[
                "/home/someone/.local/share/qymcad/fonts",
                "/usr/share/fonts",
                "/usr/local/share/fonts",
                "/home/someone/.local/share/fonts",
                "/home/someone/.fonts",
                "/run/host/fonts",
                "/run/host/local-fonts",
                "/run/host/user-fonts",
                "/var/lib/snapd/hostfs/usr/share/fonts",
            ],
        },
        Row {
            places: FontPlaces { os: Platform::Linux, home: None, local_app_data: None, windows: None, own: None },
            want: &[
                "/usr/share/fonts",
                "/usr/local/share/fonts",
                "/run/host/fonts",
                "/run/host/local-fonts",
                "/run/host/user-fonts",
                "/var/lib/snapd/hostfs/usr/share/fonts",
            ],
        },
        Row {
            places: FontPlaces {
                os: Platform::Mac,
                home: Some(path("/Users/someone")),
                local_app_data: None,
                windows: None,
                own: None,
            },
            want: &["/System/Library/Fonts", "/Library/Fonts", "/Users/someone/Library/Fonts"],
        },
        Row {
            places: FontPlaces {
                os: Platform::Windows,
                home: None,
                local_app_data: Some(path("D:/Users/someone/AppData/Local")),
                windows: Some(path("D:/Win")),
                own: None,
            },
            want: &["D:/Win/Fonts", "D:/Users/someone/AppData/Local/Microsoft/Windows/Fonts"],
        },
    ];
    for row in &rows {
        let want: Vec<PathBuf> = row.want.iter().map(PathBuf::from).collect();
        assert_eq!(font_folders(&row.places), want, "{:?}", row.places);
    }
}
