//! THE `.app` IS ASSEMBLED FROM ITS LIBRARIES AS THEY ARE INSTALLED: each library once, its other names links, every
//! path of the build machine rewritten (and one left is a refusal), named for the processor it was built for.

use super::{
    Deps, Seal, Signer, bundle, bundle_for, disk_image, image, languages, repo_i18n, said, sandbox, written_notes,
};
use std::fs;

/// THE CASE THAT KILLED THE SECOND RUN. OCCT built by `CMake` announces itself through `@rpath` already, so
/// nothing in the bundle names the build machine and there is nothing to rewrite. `grep` says so by
/// returning 1, and under `set -o pipefail` that ended the script in silence, six minutes in.
#[test]
fn a_bundle_where_nothing_names_the_build_machine_is_still_assembled() {
    let dir = sandbox("rpath", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused although every path was already @rpath:\n{}", said(&out));

    let held = image(&dir);
    for entry in [
        "QymCAD.app/Contents/MacOS/qymcad",
        "QymCAD.app/Contents/Info.plist",
        "QymCAD.app/Contents/Resources/qymcad.icns",
        "QymCAD.app/Contents/Resources/LICENSE.txt",
        "QymCAD.app/Contents/Resources/THIRD-PARTY-NOTICES.md",
        "README/README.txt",
    ] {
        assert!(held.contains(entry), "the image does not hold {entry}:\n{held}");
    }
    let plist = fs::read_to_string(dir.join("dist/QymCAD.app/Contents/Info.plist")).expect("the list of the app");
    assert!(
        plist.contains("<key>CFBundleIconFile</key><string>qymcad</string>"),
        "the app does not name its icon:\n{plist}"
    );

    let calls = fs::read_to_string(dir.join("calls.txt")).expect("the tool was called");
    assert!(
        calls.contains("-add_rpath @executable_path/../Frameworks"),
        "the bundle was not pointed at its own Frameworks:\n{calls}"
    );
    assert!(
        calls.contains("-id @rpath/libTKernel.7.8.1.dylib"),
        "a library was not made to announce itself by @rpath:\n{calls}"
    );
}

/// THE ARCHIVE CARRIES EACH LIBRARY ONCE. OCCT installs every module under three names, one file and two
/// links; a `cp` that follows links wrote all three in full, and the mac download weighed 80 MB against
/// 33 and 35 for the other two systems. Only the name written into the dependencies is ever loaded.
#[test]
fn every_library_travels_once_and_its_other_names_are_links() {
    let dir = sandbox("weight", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains(">>> libraries: 2, links to them: 4"),
        "the two modules were not counted apart from their links:\n{}",
        said(&out)
    );

    let long = image(&dir);
    let links = long.lines().filter(|l| l.starts_with("l ") && l.contains(".dylib")).count();
    let files = long.lines().filter(|l| l.starts_with("f ") && l.contains(".dylib")).count();
    assert_eq!((files, links), (2, 4), "each module must travel once, its other two names as links:\n{long}");

    // The id is set on the file, never through a link: writing through one would leave the real file
    // announcing whichever name came last.
    let calls = fs::read_to_string(dir.join("calls.txt")).expect("the tool was called");
    assert_eq!(calls.matches("-id @rpath/").count(), 2, "the tool was run on links as well as on files:\n{calls}");
}

/// The case the script was written for: paths name the build machine and are rewritten to `@rpath`.
#[test]
fn paths_naming_the_build_machine_are_rewritten() {
    let dir = sandbox("rewritten", Deps::BuildMachine, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused although every path was rewritten:\n{}", said(&out));

    let calls = fs::read_to_string(dir.join("calls.txt")).expect("the tool was called");
    assert!(
        calls.contains("-change ") && calls.contains(" @rpath/libTKernel.7.8.dylib "),
        "no path was rewritten to @rpath:\n{calls}"
    );
    assert!(calls.contains("MacOS/qymcad"), "the program itself was left naming the build machine:\n{calls}");
    assert!(image(&dir).contains("QymCAD.app/Contents/MacOS/qymcad"));
}

/// THE SENTINEL MUST STILL FIRE. One path left naming the build machine means a program that starts here
/// and nowhere else, and says so only on somebody else's computer - so that must fail the build, loudly.
#[test]
fn a_path_left_naming_the_build_machine_fails_the_bundle() {
    let dir = sandbox("stubborn", Deps::Stubborn, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(!out.status.success(), "a library still named the build machine and the script was happy:\n{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("still points at the build machine"),
        "the refusal did not say what was wrong:\n{}",
        said(&out)
    );
    assert!(!disk_image(&dir).exists(), "a disk image was made out of a bundle that cannot start");
}

/// TWO PACKAGES GO UP SIDE BY SIDE, and the file name is all a person has to choose between them. The
/// Intel build must be named for Intel and say so in both notes; a note still promising Apple Silicon
/// inside an Intel image sends its reader to the wrong download.
#[test]
fn an_intel_build_is_named_and_described_as_one() {
    let dir = sandbox("intel", Deps::Rpath, Seal::Holds);
    let out = bundle_for(&dir, "x86_64", Signer::AdHoc);
    assert!(out.status.success(), "the script refused an Intel build:\n{}", said(&out));
    assert!(
        dir.join("dist/qymcad-0.1.0-macos-x86_64.dmg").exists(),
        "the Intel disk image is not named for its processor:\n{}",
        said(&out)
    );
    assert!(
        !dir.join("dist/qymcad-0.1.0-macos-arm64.dmg").exists(),
        "the Intel build made its disk image under the Apple Silicon name"
    );

    // every note the image is made with, one per language of the program
    let notes = written_notes(&dir);
    assert_eq!(
        notes.len(),
        languages(&repo_i18n()).len(),
        "the Intel build carries {} notes, not one per language: {notes:?}",
        notes.len()
    );
    for note in notes {
        let text = fs::read_to_string(&note).expect("the note is written");
        assert!(
            text.contains("Intel") && !text.contains("Apple Silicon"),
            "{} does not describe an Intel build:\n{text}",
            note.display()
        );
    }
}

/// A processor the script does not know is refused, not packed under a name nobody will look for.
#[test]
fn an_unknown_processor_is_refused() {
    let dir = sandbox("unknown_arch", Deps::Rpath, Seal::Holds);
    let out = bundle_for(&dir, "ppc", Signer::AdHoc);
    assert!(!out.status.success(), "the script packed a build for a processor it does not know:\n{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("unknown macOS architecture"),
        "the refusal did not say what was wrong:\n{}",
        said(&out)
    );
}
