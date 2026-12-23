//! The process: OCCT's handlers chained, its pool sized and the build checked, once per process, and the version the
//! bridge was built against. Wraps `signals.cpp`.

#![expect(unsafe_code, reason = "the process entries of `crate::ffi`, called with records that live for the call")]

use crate::ffi::{
    QymProcessInit, QymVersionOut, qym_occt_version, qym_pool_fit, qym_pool_threads, qym_process_heaps,
    qym_process_init, qym_process_leave,
};

use super::status::{Refused, check};

/// The version of the OCCT the bridge was built against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OcctVersion {
    /// The major number.
    pub(crate) major: u32,
    /// The minor number.
    pub(crate) minor: u32,
    /// The maintenance number.
    pub(crate) maintenance: u32,
}

/// Set the process up: the pool of `pool_threads` threads, the handlers, and the check of the build (one known
/// failure of OCCT and one converted fault must come back as typed reasons). The first call decides; a later one
/// gives the same answer. A refusal is a kernel that would fail silently on a real body.
pub(crate) fn init(pool_threads: u32) -> Result<(), Refused> {
    let init = QymProcessInit { pool_threads };
    // SAFETY: the record lives for the call and is only read.
    let status = unsafe { qym_process_init(&raw const init) };
    check(&status, "process/init")
}

/// The heaps of the C library bounded for the whole process (`qym_process_heaps`).
pub(crate) fn heaps() -> Result<(), Refused> {
    // SAFETY: the entry takes nothing and only sets an option of the C library.
    let status = unsafe { qym_process_heaps() };
    check(&status, "process/heaps")
}

/// The process ended at once (`qym_process_leave`).
pub(crate) fn leave() -> ! {
    // SAFETY: the entry takes nothing, writes the streams out and ends the process; it never comes back.
    unsafe { qym_process_leave() }
}

/// The version of OCCT the bridge was built against.
pub(crate) fn version() -> Result<OcctVersion, Refused> {
    let mut out = QymVersionOut { major: 0, minor: 0, maintenance: 0 };
    // SAFETY: `out` is a local the entry writes once.
    let status = unsafe { qym_occt_version(&raw mut out) };
    check(&status, "process/version")?;
    Ok(OcctVersion { major: out.major, minor: out.minor, maintenance: out.maintenance })
}

/// OCCT's pool sized to `threads`: the size the first start set follows the budget a call holds whole. The released
/// program sized the pool by the setting before every rebuild (`qym_set_threads`); set once, a change of the setting
/// left the pool at the size of the first kernel of the process.
pub(crate) fn fit_pool(threads: u32) -> Result<(), Refused> {
    // SAFETY: a plain number in, nothing kept.
    let status = unsafe { qym_pool_fit(threads) };
    check(&status, "process/pool")
}

/// How many threads OCCT's pool stands at.
pub(crate) fn pool_threads() -> Result<u32, Refused> {
    let mut out = 0_u32;
    // SAFETY: `out` is a local the entry writes once.
    let status = unsafe { qym_pool_threads(&raw mut out) };
    check(&status, "process/pool")?;
    Ok(out)
}
