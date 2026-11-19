//! The `.qicons` package: a ZIP archive of a theme folder followed by a 40-byte trailer that seals it.
//!
//! The trailer is the SHA-256 of the archive bytes, a format version and the marker `QCAD`. It does not say who made
//! the package; it says the bytes are the ones packaged, so a package cut short by a download or edited by hand is
//! refused before its ZIP directory is parsed. The archive is read with the limits of a theme: a decompression bomb,
//! a path that climbs out of the theme, or more files than any theme has are refused.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};

use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The marker at the very end of a sealed package.
const TRAILER_MAGIC: &[u8; 4] = b"QCAD";
/// The trailer format version.
const TRAILER_VERSION: u32 = 1;
/// The trailer: 32 bytes of SHA-256, 4 of version, 4 of marker.
const TRAILER_LEN: usize = 40;
/// The bytes of the digest in the trailer.
const DIGEST_LEN: usize = 32;

/// The largest package read: the two built-in themes pack to under 300 KiB, so 16 MiB is room for a theme with
/// previews and every icon drawn large, and refuses a file that is plainly something else.
pub const MAX_PACKAGE_BYTES: u64 = 16 * 1024 * 1024;
/// The most files in a package: a theme has about a hundred icons and a few documents.
pub const MAX_ENTRIES: u32 = 1_000;
/// The most bytes all files of a package may unpack to.
const MAX_UNPACKED_BYTES: u64 = 32 * 1024 * 1024;
/// The most bytes one file may unpack to: a preview image is the largest file a theme carries.
pub const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024;
/// The compression ratio past which a file larger than [`RATIO_FROM_BYTES`] is taken for a decompression bomb. SVG
/// text deflates about 5:1; 250:1 is only reached by data made to inflate.
const MAX_RATIO: u64 = 250;
/// Files below this size are not judged by their ratio: a tiny file of repeated text compresses far past 250:1.
const RATIO_FROM_BYTES: u64 = 64 * 1024;

/// What the trailer of a file says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trailer {
    /// The bytes are the ones sealed.
    Intact,
    /// A trailer is there and the bytes do not match it, or its version is unknown.
    Altered,
    /// No trailer.
    Absent,
}

/// Why a package was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArchiveProblem {
    /// Larger than any package.
    TooBig,
    /// Not sealed, or altered after sealing.
    NotSealed,
    /// The ZIP directory cannot be read.
    NotZip,
    /// More files than any theme.
    TooManyEntries,
    /// A path that climbs out of the theme or is absolute.
    UnsafePath {
        /// The path as written.
        path: String,
    },
    /// A file larger than any a theme carries, unpacked.
    EntryTooBig {
        /// The path.
        path: String,
    },
    /// A file that inflates like a decompression bomb.
    Bomb {
        /// The path.
        path: String,
    },
    /// All files together unpack past the limit.
    UnpackedTooBig,
    /// The package could not be written.
    NotWritten,
}

/// The SHA-256 of bytes.
fn digest(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

/// What the trailer of `bytes` says.
#[must_use]
pub fn trailer_of(bytes: &[u8]) -> Trailer {
    let Some(content_len) = bytes.len().checked_sub(TRAILER_LEN) else { return Trailer::Absent };
    let trailer = &bytes[content_len..];
    if &trailer[TRAILER_LEN - 4..] != TRAILER_MAGIC {
        return Trailer::Absent;
    }
    let mut version = [0u8; 4];
    version.copy_from_slice(&trailer[DIGEST_LEN..DIGEST_LEN + 4]);
    if u32::from_le_bytes(version) != TRAILER_VERSION {
        return Trailer::Altered;
    }
    if trailer[..DIGEST_LEN] == digest(&bytes[..content_len])[..] { Trailer::Intact } else { Trailer::Altered }
}

/// The archive bytes followed by their trailer.
fn seal(mut archive: Vec<u8>) -> Vec<u8> {
    let sum = digest(&archive);
    archive.extend_from_slice(&sum);
    archive.extend_from_slice(&TRAILER_VERSION.to_le_bytes());
    archive.extend_from_slice(TRAILER_MAGIC);
    archive
}

/// Whether a path inside an archive stays inside the theme.
fn safe_path(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && !name.contains(':')
        && name.split('/').all(|part| part != ".." && part != ".")
}

/// The files of a sealed package, by path.
///
/// # Errors
/// The [`ArchiveProblem`] that refused the package.
pub fn unpack(bytes: &[u8]) -> Result<BTreeMap<String, Vec<u8>>, ArchiveProblem> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_PACKAGE_BYTES {
        return Err(ArchiveProblem::TooBig);
    }
    if trailer_of(bytes) != Trailer::Intact {
        return Err(ArchiveProblem::NotSealed);
    }
    let content = &bytes[..bytes.len() - TRAILER_LEN];
    let mut archive = ZipArchive::new(Cursor::new(content)).map_err(|_| ArchiveProblem::NotZip)?;
    if qymcad_value::count32(archive.len()) > MAX_ENTRIES {
        return Err(ArchiveProblem::TooManyEntries);
    }
    let mut files = BTreeMap::new();
    let mut unpacked = 0u64;
    for index in 0..archive.len() {
        let file = archive.by_index(index).map_err(|_| ArchiveProblem::NotZip)?;
        let path = file.name().to_owned();
        if file.is_dir() {
            continue;
        }
        if !safe_path(&path) || file.enclosed_name().is_none() {
            return Err(ArchiveProblem::UnsafePath { path });
        }
        let size = file.size();
        let packed = file.compressed_size();
        if size > MAX_ENTRY_BYTES {
            return Err(ArchiveProblem::EntryTooBig { path });
        }
        let bomb = (packed == 0 && size > 0) || (size > RATIO_FROM_BYTES && size > packed.saturating_mul(MAX_RATIO));
        if bomb {
            return Err(ArchiveProblem::Bomb { path });
        }
        unpacked = unpacked.saturating_add(size);
        if unpacked > MAX_UNPACKED_BYTES {
            return Err(ArchiveProblem::UnpackedTooBig);
        }
        let mut data = Vec::new();
        file.take(MAX_ENTRY_BYTES + 1).read_to_end(&mut data).map_err(|_| ArchiveProblem::NotZip)?;
        if u64::try_from(data.len()).unwrap_or(u64::MAX) > MAX_ENTRY_BYTES {
            return Err(ArchiveProblem::EntryTooBig { path });
        }
        files.insert(path, data);
    }
    Ok(files)
}

/// A sealed package of files, in path order so one theme packs to the same bytes every time.
///
/// # Errors
/// [`ArchiveProblem::NotWritten`] when the archive cannot be made, or the problem [`unpack`] finds in the result: a
/// package is checked by the same reader that will open it.
pub fn pack(files: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, ArchiveProblem> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, data) in files {
        writer.start_file(path.as_str(), options).map_err(|_| ArchiveProblem::NotWritten)?;
        writer.write_all(data).map_err(|_| ArchiveProblem::NotWritten)?;
    }
    let archive = writer.finish().map_err(|_| ArchiveProblem::NotWritten)?.into_inner();
    let sealed = seal(archive);
    unpack(&sealed)?;
    Ok(sealed)
}
