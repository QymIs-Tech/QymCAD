//! THE `.app` IS SIGNED INSIDE OUT AND VERIFIED BEFORE IT IS PACKED: libraries, then the bundle, then the check;
//! a certificate goes through `rcodesign`; a bundle that does not verify makes no disk image.

use super::{Deps, Seal, Signer, bundle, disk_image, image, said, sandbox, signs};
use std::fs;
use std::path::Path;

/// THE BUNDLE IS SEALED, INSIDE OUT. The CI package carried only the linker's signature on the program and
/// none on the bundle, and macOS called the download damaged. Each library is signed before the bundle,
/// because sealing the bundle records the signatures of the code inside it; links are not signed twice
/// through their other names; the bundle is verified before it is packed.
#[test]
fn the_bundle_is_signed_after_its_libraries_and_verified() {
    let dir = sandbox("signed", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));

    let calls = signs(&dir);
    let signing = |c: &&String| c.starts_with("codesign ") && c.contains("--sign -");
    let libraries: Vec<&str> = calls
        .iter()
        .filter(signing)
        .flat_map(|c| c.split_whitespace())
        .filter(|w| Path::new(w).extension().is_some_and(|x| x == "dylib"))
        .collect();
    assert_eq!(libraries.len(), 2, "each module must be signed once, through its file and not its links:\n{calls:#?}");
    assert!(
        libraries.iter().all(|l| l.ends_with(".7.8.1.dylib")),
        "a link was signed instead of the file:\n{calls:#?}"
    );

    let at = |test: &dyn Fn(&String) -> bool| calls.iter().position(test);
    let lib = at(&|c| signing(&c) && c.contains(".dylib"));
    let app = at(&|c| signing(&c) && c.ends_with("QymCAD.app"));
    let verify = at(&|c| c.starts_with("codesign --verify") && c.ends_with("QymCAD.app"));
    assert!(
        matches!((lib, app, verify), (Some(l), Some(a), Some(v)) if l < a && a < v),
        "the libraries, then the bundle, then the check - in that order:\n{calls:#?}"
    );
    assert!(image(&dir).contains("QymCAD.app/Contents/MacOS/qymcad"));
}

/// A CERTIFICATE SIGNS THROUGH `rcodesign`. `codesign` refuses a self-signed certificate the system does not
/// trust, so with a .p12 given the whole bundle goes to `rcodesign`, with the file and its password file.
#[test]
fn a_certificate_signs_the_bundle_through_rcodesign() {
    let dir = sandbox("certificate", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::Certificate);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));

    let calls = signs(&dir);
    let p12 = dir.join("signing.p12");
    let pw = dir.join("signing.pw");
    let wanted = format!("--p12-file {} --p12-password-file {}", p12.display(), pw.display());
    assert!(
        calls.iter().any(|c| c.starts_with("rcodesign sign ") && c.contains(&wanted) && c.ends_with("QymCAD.app")),
        "the bundle was not signed with the certificate:\n{calls:#?}"
    );
    assert!(!calls.iter().any(|c| c.contains("--sign")), "codesign signed besides the certificate:\n{calls:#?}");
    assert!(
        calls.iter().any(|c| c.starts_with("codesign --verify")),
        "the signed bundle was not verified:\n{calls:#?}"
    );
}

/// A BUNDLE THAT DOES NOT VERIFY IS NOT SHIPPED. That is the "damaged" message, found by whoever downloads
/// the package; the build must stop on it instead.
#[test]
fn a_bundle_that_does_not_verify_is_not_packed() {
    let dir = sandbox("broken", Deps::Rpath, Seal::Breaks);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(!out.status.success(), "a bundle that does not verify was let through:\n{}", said(&out));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("code has no resources"),
        "the refusal did not say what was wrong:\n{}",
        said(&out)
    );
    assert!(!disk_image(&dir).exists(), "a disk image was made out of a bundle that does not verify");
}

/// THE DISK IMAGE IS THE ONE PACKAGE. It holds the program and the folder of notes, laid out by the settings file
/// beside the script, and it is made from the bundle only after that bundle verified. The staging folder is
/// gone afterwards, and no zip of the same bundle lies beside the image: `dist/` holds the image, the bundle and
/// the notes, nothing half-made and nothing to choose between.
#[test]
fn a_disk_image_holds_the_verified_bundle_and_the_notes() {
    let dir = sandbox("dmg", Deps::Rpath, Seal::Holds);
    let out = bundle(&dir, Signer::AdHoc);
    assert!(out.status.success(), "the script refused:\n{}", said(&out));
    assert!(disk_image(&dir).exists(), "the disk image was not made:\n{}", said(&out));
    let zips: Vec<String> = fs::read_dir(dir.join("dist"))
        .expect("dist/ is readable")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| Path::new(n).extension().is_some_and(|x| x == "zip"))
        .collect();
    assert!(zips.is_empty(), "a zip was packed beside the image: {zips:?}");

    let held = fs::read_to_string(dir.join("dmg-held.txt")).expect("dmgbuild was called");
    assert_eq!(
        held.lines().collect::<Vec<_>>(),
        ["QymCAD.app", "README"],
        "the image's folder holds the program and the folder of notes, nothing else:\n{held}"
    );

    let calls = signs(&dir);
    let verify = calls.iter().position(|c| c.starts_with("codesign --verify"));
    let image = calls.iter().position(|c| {
        c.starts_with("dmgbuild -s ")
            && c.contains("/dmg/settings.py")
            && c.ends_with(" QymCAD dist/qymcad-0.1.0-macos-arm64.dmg")
    });
    assert!(
        matches!((verify, image), (Some(v), Some(i)) if v < i),
        "the image must be made from the bundle after it verified:\n{calls:#?}"
    );
    assert!(!dir.join("dist/dmg").exists(), "the staging folder was left in dist/");
}
