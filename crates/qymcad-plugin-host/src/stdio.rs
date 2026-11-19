//! WASI with no ambient authority, for a plugin built for `wasm32-wasip2`: the standard library of such a build
//! imports the WASI command interfaces (its streams, the clocks, the environment, exit), and the host links them so the
//! plugin loads, granting nothing through them. No folder is opened to it, no variable of the environment or argument is
//! handed over, no socket may be made or name looked up; the clocks and the random numbers are the machine's. What it
//! writes to its standard output and error goes to its lines of the program's journal when the person granted it the
//! journal ([`crate::Capability::Log`]), and nowhere otherwise. The one job owned here: the WASI context of one plugin.

use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use qymcad_phrase::PluginId;
use wasmtime_wasi::cli::{IsTerminal, StdoutStream};
use wasmtime_wasi::p2::{OutputStream, Pollable, StreamResult};
use wasmtime_wasi::{WasiCtx, WasiCtxBuilder};

use crate::state::JournalPace;
use crate::talk::{LINE_BYTES, cut};
use crate::{JournalDoor, LogLevel, PluginLine};

/// The most a plugin is let write in one go: what WASI's own streams allow (64 KiB).
const WRITE_PERMIT: usize = 64 << 10;

/// The WASI context of a plugin: no preopens, no environment, no arguments, no network, stdin closed; stdout and
/// stderr written to `journal` as lines of `plugin` (stdout as information, stderr as warnings) at the plugin's one
/// `pace`, dropped when it is `None`.
pub(crate) fn wasi_of(plugin: &PluginId, journal: Option<&Arc<dyn JournalDoor>>, pace: &JournalPace) -> WasiCtx {
    let to = |level| Lines {
        plugin: plugin.clone(),
        level,
        journal: journal.cloned(),
        pending: Vec::new(),
        pace: pace.clone(),
    };
    let out = StdLines::new(to(LogLevel::Info));
    let err = StdLines::new(to(LogLevel::Warn));
    let mut builder = WasiCtxBuilder::new();
    builder.stdout(out).stderr(err).allow_tcp(false).allow_udp(false).allow_ip_name_lookup(false);
    builder.build()
}

/// One standard stream of a plugin, cut into lines of its journal.
#[derive(Clone)]
struct StdLines {
    lines: Arc<Mutex<Lines>>,
}

/// What a standard stream of a plugin holds: whose it is, at which level its lines are written, where, the end of a
/// line not finished yet and the pace of the plugin's journal, shared with its other stream and its `log` calls.
struct Lines {
    plugin: PluginId,
    level: LogLevel,
    journal: Option<Arc<dyn JournalDoor>>,
    pending: Vec<u8>,
    pace: JournalPace,
}

impl Lines {
    /// Takes `bytes`: every line ended, or grown past the longest line of the journal, is written out.
    fn take(&mut self, bytes: &[u8]) {
        for byte in bytes {
            if *byte == b'\n' {
                self.write_pending();
            } else {
                self.pending.push(*byte);
                if self.pending.len() >= LINE_BYTES {
                    self.write_pending();
                }
            }
        }
    }

    /// The line held written to the journal, at the pace of the plugin's journal.
    fn write_pending(&mut self) {
        let text = String::from_utf8_lossy(&std::mem::take(&mut self.pending)).into_owned();
        let Some(journal) = &self.journal else { return };
        let Some(dropped_before) = self.pace.admit() else { return };
        journal.write(PluginLine { plugin: self.plugin.clone(), level: self.level, text: cut(text), dropped_before });
    }
}

impl StdLines {
    fn new(lines: Lines) -> StdLines {
        StdLines { lines: Arc::new(Mutex::new(lines)) }
    }
}

impl IsTerminal for StdLines {
    fn is_terminal(&self) -> bool {
        false
    }
}

impl StdoutStream for StdLines {
    fn p2_stream(&self) -> Box<dyn OutputStream> {
        Box::new(self.clone())
    }

    /// The host links WASI's synchronous bindings of 0.2 alone, which write through [`StdLines::p2_stream`]; the
    /// writer of the asynchronous bindings is never asked for, and writes nowhere.
    fn async_stream(&self) -> Box<dyn tokio::io::AsyncWrite + Send + Sync> {
        StdoutStream::async_stream(&std::io::empty())
    }
}

#[wasmtime_wasi::async_trait]
impl Pollable for StdLines {
    async fn ready(&mut self) {}
}

#[wasmtime_wasi::async_trait]
impl OutputStream for StdLines {
    fn write(&mut self, bytes: Bytes) -> StreamResult<()> {
        self.lines.lock().unwrap_or_else(PoisonError::into_inner).take(&bytes);
        Ok(())
    }

    /// A line not ended yet stays held: the journal takes whole lines.
    fn flush(&mut self) -> StreamResult<()> {
        Ok(())
    }

    fn check_write(&mut self) -> StreamResult<usize> {
        Ok(WRITE_PERMIT)
    }
}
