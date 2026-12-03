//! Running `packaging/macos/bundle.sh` here, with the two mac-only tools replaced by stubs.
//!
//! WHY THIS EXISTS. That script runs on one runner, the most expensive of the three, at the very END of a
//! build - so a mistake in it costs a whole build to find, and is found one line at a time. The first run
//! died before it, on the link. The second died INSIDE it after six minutes and printed nothing at all:
//! `grep` matched no library naming the build machine, `grep` returns 1 when it matches nothing, and
//! `set -o pipefail` turned that into the end of the script.
//!
//! `install_name_tool`, `otool` and `codesign` exist only on macOS, `rcodesign` and `dmgbuild` only where they are
//! installed.
//! They are replaced by stubs on PATH - one records what it was asked to do and remembers which files it
//! rewrote, another prints a dependency list in the real format and answers according to those marks, the
//! signing two record their calls and seal the bundle, `codesign --verify` answers by that seal, and `dmgbuild`
//! records every file and link in the folder it was given and writes the image file.
//! Everything the mistakes were actually in - the copying, the loops, the sentinel, the order of signing,
//! the disk image's folder - is ordinary shell and runs anywhere.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common::root;

mod app;
mod certificate;
mod notes;
mod signing;
mod window;

/// What the stub `otool` says a library depends on before anything rewrites it.
#[derive(Clone, Copy, PartialEq)]
enum Deps {
    /// Every path is already `@rpath/...` - the case OCCT built by `CMake` actually produces, and the one
    /// that killed the second run: nothing for `grep` to match.
    Rpath,
    /// Paths name the build machine and are rewritten - the case the script was written for.
    BuildMachine,
    /// Paths name the build machine and REFUSE to be rewritten: the sentinel must catch it.
    Stubborn,
}

/// What signing the bundle does to it, as `codesign --verify` sees it afterwards.
#[derive(Clone, Copy, PartialEq)]
enum Seal {
    /// Signing the `.app` seals it, and the check passes - what the real tools do.
    Holds,
    /// The `.app` is signed and still does not verify - the state in which macOS calls the download damaged.
    Breaks,
}

/// Who signs the bundle.
#[derive(Clone, Copy, PartialEq)]
enum Signer {
    /// No certificate given: `codesign`, ad hoc.
    AdHoc,
    /// A .p12 and its password file given: `rcodesign`.
    Certificate,
}

/// One language of the program: its folder under `i18n/` and the notes of the disk image found in its `macos/`.
struct Language {
    code: String,
    notes: Vec<PathBuf>,
}

/// The repository's `i18n/`.
fn repo_i18n() -> PathBuf {
    root().join("i18n")
}

/// Every language under an `i18n/` folder - each folder in it is one - with its notes, sorted by code.
fn languages(i18n: &Path) -> Vec<Language> {
    let mut found: Vec<Language> = fs::read_dir(i18n)
        .expect("i18n/ is readable")
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let notes = fs::read_dir(e.path().join("macos"))
                .map(|d| d.flatten().map(|n| n.path()).filter(|p| p.extension().is_some_and(|x| x == "txt")).collect())
                .unwrap_or_default();
            Language { code: e.file_name().to_string_lossy().into_owned(), notes }
        })
        .collect();
    found.sort_by(|a, b| a.code.cmp(&b.code));
    found
}

fn file_name(p: &Path) -> String {
    p.file_name().expect("a file name").to_string_lossy().into_owned()
}

/// A tree that looks enough like the repository for the script: the binary, the icon, the licence, the
/// notices, a manifest with a version, and an OCCT installation of two modules under three names each -
/// `libTKernel.dylib` -> `libTKernel.7.8.dylib` -> `libTKernel.7.8.1.dylib`, exactly as OCCT installs.
fn sandbox(case: &str, deps: Deps, seal: Seal) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qym_macos_bundle_{case}"));
    let _ = fs::remove_dir_all(&dir);
    let write = |rel: &str, text: &str| {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().expect("a parent")).expect("the sandbox is writable");
        fs::write(&p, text).expect("the file is written");
        p
    };
    let executable = |p: &Path| fs::set_permissions(p, fs::Permissions::from_mode(0o755)).expect("the bit is set");

    write("Cargo.toml", "[workspace.package]\nversion = \"0.1.0\"\n");
    write("LICENSE", "licence text\n");
    write("THIRD-PARTY-NOTICES.md", "notices\n");
    write("assets/icons/macos/qymcad.icns", "icns\n");
    executable(&write("target/release/qymcad", "the program\n"));

    // The notes of the image as the repository holds them, one per language: the script reads `i18n/` from the
    // folder it runs in, and a probe that wrote its own texts would test those instead of the shipped ones.
    // A language without a note comes over as its bare folder, so the script meets it as it would in the tree.
    for language in languages(&repo_i18n()) {
        fs::create_dir_all(dir.join("i18n").join(&language.code)).expect("the sandbox is writable");
        for note in &language.notes {
            let text = fs::read_to_string(note).expect("a note is readable");
            write(&format!("i18n/{}/macos/{}", language.code, file_name(note)), &text);
        }
    }

    // As OCCT installs them: one real file per module and two links to it. The chain matters - a `cp` that
    // follows links writes three full copies of every module, which is how an 80 MB package was measured.
    for module in ["libTKernel", "libTKMath"] {
        write(&format!("occt/lib/{module}.7.8.1.dylib"), "a library\n");
        std::os::unix::fs::symlink(format!("{module}.7.8.1.dylib"), dir.join(format!("occt/lib/{module}.7.8.dylib")))
            .expect("the link is made");
        std::os::unix::fs::symlink(format!("{module}.7.8.dylib"), dir.join(format!("occt/lib/{module}.dylib")))
            .expect("the link is made");
    }

    // The stubs answer through this directory: `install_name_tool -change` leaves a mark here, and `otool`
    // reads it. Without that the two would contradict each other - a rewrite that changes nothing, and a
    // sentinel that then fires on every run.
    fs::create_dir_all(dir.join("changed")).expect("the sandbox is writable");
    let occt = dir.join("occt");
    let marks = dir.join("changed");
    let calls = dir.join("calls.txt");

    // `-change` is the only call that rewrites a path; the stubborn case records the call and rewrites
    // nothing, which is what a library the tool cannot touch looks like from outside.
    let records =
        if deps == Deps::Stubborn { "" } else { "[ \"$1\" = -change ] && : > \"$MARKS/$(basename \"$4\")\"\n" };
    executable(&write(
        "bin/install_name_tool",
        &format!(
            "#!/usr/bin/env bash\nMARKS={marks}\nprintf '%s\\n' \"$*\" >> {calls}\n{records}exit 0\n",
            marks = marks.display(),
            calls = calls.display()
        ),
    ));

    // `otool -L` prints the file, then its dependencies, one per tab-indented line. The first of them is
    // the file's own name, and the script skips only the header line - so the shape matters, not the text.
    let before = match deps {
        Deps::Rpath => "@rpath/libTKernel.7.8.dylib".to_string(),
        Deps::BuildMachine | Deps::Stubborn => format!("{}/lib/libTKernel.7.8.dylib", occt.display()),
    };
    // A LINK AND ITS TARGET ARE ONE FILE, and the stub has to answer as one: `otool` opens whatever the
    // name resolves to. Modelling them as separate files made the sentinel fire on names the script had
    // rightly left alone - the fixture lying, not the script.
    executable(&write(
        "bin/otool",
        &format!(
            "#!/usr/bin/env bash\n\
             resolve() {{\n  local f=$1 t\n  while [ -L \"$f\" ]; do\n    t=$(readlink \"$f\")\n    \
             case \"$t\" in /*) f=$t ;; *) f=$(dirname \"$f\")/$t ;; esac\n  done\n  basename \"$f\"\n}}\n\
             shift\nfor f in \"$@\"; do\n  printf '%s:\\n' \"$f\"\n  \
             if [ -e {marks}/\"$(resolve \"$f\")\" ]; then\n    printf '\\t@rpath/libTKernel.7.8.dylib (compatibility version 7.8.0)\\n'\n  \
             else\n    printf '\\t{before} (compatibility version 7.8.0)\\n'\n  fi\n  \
             printf '\\t/usr/lib/libc++.1.dylib (compatibility version 1.0.0)\\n'\ndone\n",
            marks = marks.display(),
            before = before
        ),
    ));

    // THE SIGNING TOOLS share one log and one seal. Signing the `.app` itself is what seals it, as with the
    // real tools; `codesign --verify` passes only on a sealed bundle and otherwise says what the CI package
    // said. Signing a library leaves the seal alone - only the order is checked, from the log.
    let signs = dir.join("signs.txt");
    let sealed = dir.join("sealed");
    let seals = if seal == Seal::Holds { format!(": > {}", sealed.display()) } else { ":".to_string() };
    executable(&write(
        "bin/codesign",
        &format!(
            "#!/usr/bin/env bash
printf 'codesign %s\\n' \"$*\" >> {signs}
\
             case \" $* \" in *' --verify '*)
  [ -e {sealed} ] && exit 0
  \
             echo 'QymCAD.app: code has no resources but signature indicates they must be present' >&2
  exit 1 ;;
esac
\
             case \"${{@: -1}}\" in *.app) {seals} ;; esac
exit 0
",
            signs = signs.display(),
            sealed = sealed.display(),
            seals = seals
        ),
    ));
    executable(&write(
        "bin/rcodesign",
        &format!(
            "#!/usr/bin/env bash
printf 'rcodesign %s\\n' \"$*\" >> {signs}
case \"${{@: -1}}\" in *.app) {seals} ;; esac
exit 0
",
            signs = signs.display(),
            seals = seals
        ),
    ));

    // `dmgbuild -s SETTINGS -D stage=DIR -D art=DIR VOLUME FILE` lays the staged folder out by the settings
    // file and writes the image. The stub writes down what the staged folder held at the moment of the call -
    // the script removes it afterwards - refuses a settings file that is not there, and logs the call beside
    // the signing ones, so its place after the check is visible.
    executable(&write(
        "bin/dmgbuild",
        &format!(
            "#!/usr/bin/env bash
printf 'dmgbuild %s\\n' \"$*\" >> {signs}
\
             settings=; stage=; prev=
for a in \"$@\"; do
  [ \"$prev\" = -s ] && settings=$a
  \
             [ \"$prev\" = -D ] && case \"$a\" in stage=*) stage=${{a#stage=}} ;; esac
  prev=$a
done
\
             [ -f \"$settings\" ] || {{ echo \"no settings file: $settings\" >&2; exit 1; }}
\
             (cd \"$stage\" && ls -1) > {held}
\
             (cd \"$stage\" && find . -type f | sed 's|^\\./|f |'; find . -type l | sed 's|^\\./|l |') > {tree}
: > \"${{@: -1}}\"
exit 0
",
            signs = signs.display(),
            held = dir.join("dmg-held.txt").display(),
            tree = dir.join("dmg-tree.txt").display()
        ),
    ));
    dir
}

/// Run the real script over the sandbox, packing for Apple Silicon. HOME is moved inside it as well: the
/// script asks git to trust the directory it is in, and that must not reach the settings of whoever runs
/// the tests.
fn bundle(dir: &Path, signer: Signer) -> Output {
    bundle_for(dir, "arm64", signer)
}

/// The same, for a named processor. It is always named: left to `uname -m` the image would be called
/// after whatever machine runs the tests.
fn bundle_for(dir: &Path, arch: &str, signer: Signer) -> Output {
    let script = root().join("packaging/macos/bundle.sh");
    let path = format!("{}:{}", dir.join("bin").display(), std::env::var("PATH").unwrap_or_default());
    let mut run = Command::new("bash");
    run.arg(&script)
        .current_dir(dir)
        .env("PATH", path)
        .env("HOME", dir)
        .env("OCCT_ROOT", dir.join("occt"))
        .env("MACOS_ARCH", arch)
        .env_remove("QYMCAD_VERSION")
        .env_remove("MACOS_SIGN_P12")
        .env_remove("MACOS_SIGN_P12_PASSWORD_FILE");
    if signer == Signer::Certificate {
        run.env("MACOS_SIGN_P12", dir.join("signing.p12")).env("MACOS_SIGN_P12_PASSWORD_FILE", dir.join("signing.pw"));
    }
    run.output().expect("bash runs the packaging script")
}

/// What the signing tools were asked to do, one call per line, in order.
fn signs(dir: &Path) -> Vec<String> {
    fs::read_to_string(dir.join("signs.txt")).unwrap_or_default().lines().map(str::to_string).collect()
}

fn said(out: &Output) -> String {
    format!(
        "--- stdout ---\n{}--- stderr ---\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

/// The disk image the script makes.
fn disk_image(dir: &Path) -> PathBuf {
    dir.join("dist/qymcad-0.1.0-macos-arm64.dmg")
}

/// What went into the disk image, one entry per line: `f QymCAD.app/...` for a file, `l QymCAD.app/...` for a
/// link, as the stub `dmgbuild` found the folder it was given at the moment of the call.
fn image(dir: &Path) -> String {
    assert!(disk_image(dir).exists(), "the disk image was not made: {}", disk_image(dir).display());
    fs::read_to_string(dir.join("dmg-tree.txt")).expect("dmgbuild was called")
}

/// The notes the script wrote into `dist/README/`, the folder that goes into the image.
fn written_notes(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir.join("dist/README")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}
