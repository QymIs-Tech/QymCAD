//! A FILE OF AN IMPORT READ OFF THE DISK by pieces, the stop of its job asked before each: a file of hundreds of
//! megabytes left by the person is read no further than the piece in hand.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use qymcad_kernel_port::Stop;

/// How much of a file on the disk is read between two asks of the stop, bytes: a tenth of a second of a disk of
/// 160 MB/s.
const READ_PIECE: u64 = 16 << 20;

/// What the disk gave of a file.
pub(super) enum OffDisk {
    /// Every byte of it.
    Whole(Vec<u8>),
    /// The reading was stopped.
    Stopped,
}

/// The bytes of the file at `path`, read by pieces of [`READ_PIECE`], `stop` asked before each.
pub(super) fn off_disk(path: &Path, stop: &dyn Stop) -> io::Result<OffDisk> {
    let mut file = File::open(path)?;
    let length = usize::try_from(file.metadata()?.len()).unwrap_or(usize::MAX);
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
    while !stop.asked() {
        if file.by_ref().take(READ_PIECE).read_to_end(&mut bytes)? == 0 {
            return Ok(OffDisk::Whole(bytes));
        }
    }
    Ok(OffDisk::Stopped)
}
