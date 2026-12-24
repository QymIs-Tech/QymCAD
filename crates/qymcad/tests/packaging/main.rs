//! The checks of the packaging: the files under `packaging/`, the release workflow and the builds of the kernel, read
//! (and the macOS script run here, with the tools of a Mac stood in for) so that a package that would break on
//! somebody else's machine breaks here first. One module a channel.

mod aur;
mod common;
mod icons;
mod licence;
mod linux;
// the probes of the macOS packaging set the modes of files and make symbolic links through `std::os::unix`
#[cfg(unix)]
mod macos;
mod occt;
mod release;
mod winget;
