//! THE WINDOW OF THE DISK IMAGE: the background is the window's size, every icon has its place on it, and the header
//! painted on it stands on the window's centre.

use super::said;
use crate::common::root;
use std::fs;
use std::path::Path;
use std::process::Command;

/// The width and height a PNG file declares in its header, in pixels.
#[derive(Debug, PartialEq)]
struct PngSize {
    width: u32,
    height: u32,
}

/// The size a PNG file declares in its header.
fn png_size(path: &Path) -> PngSize {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{} is not readable: {e}", path.display()));
    assert_eq!(&bytes[1..4], b"PNG", "{} is not a PNG", path.display());
    let at = |i: usize| u32::from_be_bytes(bytes[i..i + 4].try_into().expect("four bytes"));
    PngSize { width: at(16), height: at(20) }
}

/// One icon of the window, as the settings file places it.
struct Placed {
    name: String,
    x: f64,
    y: f64,
}

/// THE PICTURE AND THE PLACES AGREE. The background is painted around the icons - the arrow between the
/// program and Applications, the card beside the folder of notes - from the numbers in settings.py. A picture of the
/// wrong size is stretched by nobody and cropped by Finder; an icon moved off its place sits on the arrow.
/// The settings file is executed by python3 the way dmgbuild executes it.
///
/// A file is matched to its place by its name as HFS+ stores it, decomposed (NFD): the probe prints the files
/// decomposed and the places as written, so a place keyed by a composed letter with a breve finds no file -
/// as the Ukrainian note found none on the screen. The picture runs on under the status bar's strip, so it is that much taller.
#[test]
fn the_window_layout_fits_its_background() {
    let art = root().join("packaging/macos/dmg");
    let probe = "import sys\n\
                 scope = {'defines': {'stage': 'S', 'art': sys.argv[2]}}\n\
                 exec(compile(open(sys.argv[1], encoding='utf-8').read(), 'settings.py', 'exec'), scope, scope)\n\
                 import unicodedata\n\
                 print(scope['WIDTH'], scope['HEIGHT'], scope['STATUS_BAR'], scope['icon_size'])\n\
                 for n, (x, y) in scope['icon_locations'].items(): print(n, x, y, sep='\\t')\n\
                 print('files', *(unicodedata.normalize('NFD', f) for f in scope['files']), sep='\\t')\n\
                 print('symlinks', *scope['symlinks'], sep='\\t')\n";
    let out = Command::new("python3")
        .arg("-c")
        .arg(probe)
        .arg(art.join("settings.py"))
        .arg(&art)
        .output()
        .expect("python3 runs");
    assert!(out.status.success(), "settings.py does not execute:\n{}", said(&out));
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let mut lines = text.lines();
    // The sizes are whole points in settings.py, read as such, so the picture's pixels are counted without a cast.
    let size: Vec<u32> =
        lines.next().expect("the window size").split(' ').map(|v| v.parse().expect("a whole number")).collect();
    let picture = PngSize { width: size[0], height: size[1] + size[2] };
    let width = f64::from(size[0]);
    let height = f64::from(size[1]);
    let icon = f64::from(size[3]);
    let mut placed = Vec::new();
    let mut shown = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split('\t').collect();
        match cells[0] {
            "files" => shown.extend(cells[1..].iter().map(|f| f.trim_start_matches("S/").to_string())),
            "symlinks" => shown.extend(cells[1..].iter().map(ToString::to_string)),
            _ => placed.push(Placed {
                name: cells[0].to_string(),
                x: cells[1].parse().expect("x"),
                y: cells[2].parse().expect("y"),
            }),
        }
    }

    assert_eq!(png_size(&art.join("background.png")), picture, "background.png is not the window's size");
    let twice = PngSize { width: 2 * picture.width, height: 2 * picture.height };
    assert_eq!(png_size(&art.join("background@2x.png")), twice, "background@2x.png is not twice the window's size");

    for name in &shown {
        assert!(
            placed.iter().any(|p| &p.name == name),
            "{name} goes into the image with no place in the window:\n{text}"
        );
    }
    // The program, Applications and the folder of notes - however many languages the folder holds.
    shown.sort();
    assert_eq!(shown, ["Applications", "QymCAD.app", "README"], "the window does not show the three icons:\n{text}");
    assert_eq!(placed.len(), 3, "the window places other icons than its three:\n{text}");
    let half = icon / 2.0;
    for p in &placed {
        // The label hangs under the icon, about 20 points of 13-point text.
        assert!(
            p.x - half >= 0.0 && p.x + half <= width && p.y - half >= 0.0 && p.y + half + 20.0 <= height,
            "{} runs off the window:\n{text}",
            p.name
        );
    }
    for (i, a) in placed.iter().enumerate() {
        for b in &placed[i + 1..] {
            assert!(
                (a.x - b.x).abs() >= icon || (a.y - b.y).abs() >= icon + 20.0,
                "{} and {} overlap:\n{text}",
                a.name,
                b.name
            );
        }
    }
}

/// THE HEADER STANDS ON THE WINDOW'S CENTRE. The logo, the name and the line under it are one group above the
/// icons; centred on the name alone, the group stood 22 points right of the centre, the line under the name
/// being wider. Measured here on the picture itself: the columns holding anything darker than the pale ground,
/// above the icons' row, must be centred within a point.
#[test]
fn the_header_is_centred_in_the_window() {
    let art = root().join("packaging/macos/dmg");
    let probe = "scope = {'defines': {'stage': '', 'art': ''}}\n\
                 exec(compile(open(__import__('sys').argv[1], encoding='utf-8').read(), 'settings.py', 'exec'), scope, scope)\n\
                 print(scope['APP'][1] - scope['icon_size'] // 2)\n";
    let out = Command::new("python3").arg("-c").arg(probe).arg(art.join("settings.py")).output().expect("python3 runs");
    assert!(out.status.success(), "settings.py does not execute:\n{}", said(&out));
    let icons_top: u32 = String::from_utf8_lossy(&out.stdout).trim().parse().expect("the top of the icons' row");

    let picture = image::open(art.join("background@2x.png")).expect("background@2x.png decodes").to_rgb8();
    let band = icons_top * 2 - 20;
    let inked: Vec<u32> = (0..picture.width())
        .filter(|&x| (0..band).any(|y| picture.get_pixel(x, y).0.iter().any(|&c| c < 200)))
        .collect();
    let first = inked.first().copied().expect("the header has ink");
    let last = inked.last().copied().expect("the header has ink");
    let off = (f64::from(first + last) / 2.0 - f64::from(picture.width()) / 2.0) / 2.0;
    assert!(
        off.abs() <= 1.0,
        "the header is {off:.1} points off the window's centre: ink from {first} to {last} of {} pixels",
        picture.width()
    );
}
