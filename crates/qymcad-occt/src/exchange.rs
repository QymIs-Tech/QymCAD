//! THE EXACT FILES: a STEP or IGES file read from its bytes into its tree, each solid as shape bytes and a display
//! mesh, nothing landed; held bodies in a tree written as the bytes of a file. What is decided before the bridge is
//! asked is decided here - a file that is not there, a tree that is empty or names a body not held - and so is the
//! spelling of names past ASCII in a STEP file (ISO 10303-21: `\X2\` for four hex digits, `\X4\` for eight, `\X0\`
//! to end a run). A STEP file is read from the bytes as they lie, an embedded source from the bytes the document
//! holds. An IGES file is read from a path: OCCT 7.9.3 reads IGES from no stream, so its bytes are written into a file
//! of the program's scratch folder ([`qymcad_kernel_port::KernelSettings::scratch`], never the system's temporary
//! folder) for the read and the file is deleted on every way out. What the kernel said of a refused read or write goes
//! to the session's sink under [`OpKind::ExchangeRead`] or [`OpKind::ExchangeWrite`].

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use qymcad_kernel_port::{
    BodyKey, DiagnosticSink, ExactFormat, ExactTree, ExchangeError, ExchangeSource, ExportTree, GeomQuality,
    ImportNode, LengthUnit, NodeIndex, OpKind, ReadSolid, RefusalReason, ShapeBytes, SolidOfFile,
};

use crate::bridge::{self, Context, ExportRow, FileBytes, FileFault, Refused, Shape, Why};
use crate::door::land;

/// How many names a scratch file is tried under before the read gives up: a name is taken by another read of the same
/// process at the same nanosecond only, so a second try finds a free one.
const SCRATCH_TRIES: u32 = 16;

/// What an exchange works with: the context of the call, the quality of the display meshes of what it reads, the
/// scratch folder, and the sink of developer detail.
#[derive(Clone, Copy)]
pub(crate) struct Exchanging<'a> {
    /// The context of the call.
    pub(crate) cx: &'a Context,
    /// The quality of the display meshes of the solids read.
    pub(crate) quality: GeomQuality,
    /// The folder a file read only from a path is written into for the read.
    pub(crate) scratch: &'a Path,
    /// Where developer detail goes.
    pub(crate) sink: &'a DiagnosticSink,
}

/// What a write is asked.
#[derive(Clone, Copy)]
pub(crate) struct Writing<'a> {
    /// The tree.
    pub(crate) tree: &'a ExportTree,
    /// The format.
    pub(crate) format: ExactFormat,
    /// The unit the file is written in.
    pub(crate) unit: LengthUnit,
}

/// A file of the scratch folder holding the bytes of one read, deleted when this drops: on every way out of the read,
/// a refusal and an unwinding included.
struct ScratchFile {
    /// Where it is.
    path: PathBuf,
}

impl ScratchFile {
    /// `bytes` written into a new file of `folder`, named so no other read's file is taken.
    fn write(folder: &Path, bytes: &[u8]) -> io::Result<ScratchFile> {
        fs::create_dir_all(folder)?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_nanos());
        let process = std::process::id();
        for attempt in 0..SCRATCH_TRIES {
            let path = folder.join(format!("read-{process}-{stamp}-{attempt}.igs"));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    // the guard stands before the bytes are written, so a failed write leaves no file behind either
                    let made = ScratchFile { path };
                    file.write_all(bytes)?;
                    file.flush()?;
                    return Ok(made);
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::from(io::ErrorKind::AlreadyExists))
    }
}

impl Drop for ScratchFile {
    fn drop(&mut self) {
        // a file already gone is no fault: what matters is that none is left behind
        let _gone = fs::remove_file(&self.path);
    }
}

/// The exchange error of a refusal of the bridge, its words noted in `sink` under `op`: a file fault as it says, any
/// other refusal (a fault of the kernel while reading or writing) as the failure of the direction asked.
fn exchange_error(sink: &DiagnosticSink, op: OpKind, refused: &Refused, failed: ExchangeError) -> ExchangeError {
    sink.note(refused.diagnostic(op));
    let format = format_of(&failed);
    match &refused.why {
        Why::File(FileFault::NotReadable) => ExchangeError::NotReadable { format },
        Why::File(FileFault::NothingInside) => ExchangeError::NothingInside { format },
        Why::File(FileFault::WriteFailed) => ExchangeError::WriteFailed { format },
        Why::Kernel(_) => failed,
    }
}

/// The format an exchange error names; the errors decided before a format is put to the bridge name STEP.
fn format_of(error: &ExchangeError) -> ExactFormat {
    match error {
        ExchangeError::NotReadable { format }
        | ExchangeError::NothingInside { format }
        | ExchangeError::WriteFailed { format } => *format,
        ExchangeError::FileMissing { .. } | ExchangeError::NothingToWrite | ExchangeError::BodyNotHeld { .. } => {
            ExactFormat::Step
        }
    }
}

/// THE IMPORT DOOR: `file` read as `format` into its tree, each solid as shape bytes and a display mesh named by its
/// faces' places.
pub(crate) fn read(
    ex: &Exchanging<'_>,
    file: &ExchangeSource,
    format: ExactFormat,
) -> Result<ExactTree, ExchangeError> {
    let Exchanging { cx, quality, scratch, sink } = *ex;
    let unreadable = ExchangeError::NotReadable { format };
    let refuse = |refused: Refused| exchange_error(sink, OpKind::ExchangeRead, &refused, unreadable.clone());
    let owned;
    let bytes: &[u8] = match file {
        ExchangeSource::Bytes { bytes } => &bytes[..],
        ExchangeSource::File { path } => match fs::read(path) {
            Ok(read) => {
                owned = read;
                &owned
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Err(ExchangeError::FileMissing { path: path.clone() });
            }
            Err(error) => return Err(refuse(Refused::fault("exchange/read/file", &error.to_string()))),
        },
    };
    // the file an IGES read is made from lives until the end of this function, whichever way it ends
    let held = match format {
        ExactFormat::Step => None,
        ExactFormat::Iges => Some(
            ScratchFile::write(scratch, bytes)
                .map_err(|error| refuse(Refused::fault("exchange/read/scratch", &error.to_string())))?,
        ),
    };
    let path =
        match &held {
            Some(file) => Some(file.path.to_str().ok_or_else(|| {
                refuse(Refused::fault("exchange/read/scratch", "the scratch folder's path is no UTF-8"))
            })?),
            None => None,
        };
    let read = bridge::read_file(cx, format, FileBytes { bytes, path }).map_err(refuse)?;
    drop(held);
    let landed = solids_of(cx, &read.solids, quality).map_err(refuse)?;
    // a file of no solid with a face is refused, so an IGES of curves and subfigures is read as a drawing by the
    // caller, which a stored body of loose edges, drawn by its lines, is not
    if landed.solids.is_empty() && !read.solids.is_empty() {
        return Err(refuse(Refused::of(RefusalReason::NotTessellated, "exchange/read/mesh")));
    }
    let renumbered = renumbered(read.nodes, &landed.kept);
    Ok(ExactTree { nodes: renumbered.nodes, solids: landed.solids, skipped: renumbered.skipped })
}

/// The solids of a file read, and the place each shape of the file took among them: none for a shape left out.
struct SolidsLanded {
    solids: Vec<ReadSolid>,
    kept: Vec<Kept>,
}

/// What became of one shape of a file read.
#[derive(Clone, Copy)]
enum Kept {
    /// A solid, at this place among the solids.
    At(u32),
    /// Left out: it gives no face, or none that meshes.
    LeftOut,
}

/// THE SOLIDS OF THE SHAPES OF A FILE, each as shape bytes and a display mesh: a shape that gives no face, or none
/// that meshes, is no solid of a model and is left out, the others read. Reported behaviour: a STEP of 57 solids and
/// one empty product was refused whole as not STEP.
fn solids_of(cx: &Context, shapes: &[Shape], quality: GeomQuality) -> Result<SolidsLanded, Refused> {
    let mut solids = Vec::new();
    let mut kept = Vec::new();
    for shape in shapes {
        let step = land::step(cx, shape, quality)?;
        let built = match land::display(cx, shape, step).and_then(|display| land::indexed(&display)) {
            Ok(built) if !built.faces().is_empty() => built,
            Ok(_) => {
                kept.push(Kept::LeftOut);
                continue;
            }
            Err(refused) if refused.reason() == RefusalReason::NotTessellated => {
                kept.push(Kept::LeftOut);
                continue;
            }
            Err(refused) => return Err(refused),
        };
        let blob = bridge::write_blob(cx, shape)?;
        kept.push(u32::try_from(solids.len()).map_or(Kept::LeftOut, Kept::At));
        solids.push(ReadSolid { shape: ShapeBytes::new(blob), built });
    }
    Ok(SolidsLanded { solids, kept })
}

/// The nodes of a tree read with their solids renumbered, and the nodes left with none.
struct Renumbered {
    nodes: Vec<ImportNode>,
    skipped: Vec<NodeIndex>,
}

/// THE NODES WITH THEIR SOLIDS RENUMBERED after shapes were left out: a node of a shape left out carries none and is
/// named skipped, as is a repeat of it; a place the file does not hold stays as it is, for the landing to refuse.
fn renumbered(mut nodes: Vec<ImportNode>, kept: &[Kept]) -> Renumbered {
    let mut skipped = Vec::new();
    for (at, node) in nodes.iter_mut().enumerate() {
        let Some(solid) = node.solid else { continue };
        match usize::try_from(solid.index).ok().and_then(|index| kept.get(index)) {
            Some(Kept::At(index)) => node.solid = Some(SolidOfFile { index: *index }),
            Some(Kept::LeftOut) => {
                node.solid = None;
                skipped.extend(u32::try_from(at).ok().map(|index| NodeIndex { index }));
            }
            None => {}
        }
    }
    // a repeat of a product left out names itself too: each occurrence is a part the person misses
    let left: Vec<NodeIndex> = skipped.clone();
    for (at, node) in nodes.iter().enumerate() {
        if node.repeat_of.is_some_and(|of| left.contains(&of)) {
            skipped.extend(u32::try_from(at).ok().map(|index| NodeIndex { index }));
        }
    }
    Renumbered { nodes, skipped }
}

/// THE EXACT EXPORT DOOR: the held bodies of a tree written as the bytes of a file.
pub(crate) fn write(
    ex: &Exchanging<'_>,
    shapes: &HashMap<BodyKey, Shape>,
    writing: Writing<'_>,
) -> Result<Vec<u8>, ExchangeError> {
    let Writing { tree, format, unit } = writing;
    if tree.nodes.is_empty() {
        return Err(ExchangeError::NothingToWrite);
    }
    let mut rows: Vec<ExportRow<'_>> = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        let body = match node.body {
            Some(key) => Some(shapes.get(&key).ok_or(ExchangeError::BodyNotHeld { body: key })?),
            None => None,
        };
        let name = match format {
            ExactFormat::Step => spelled(&node.name),
            ExactFormat::Iges => node.name.clone(),
        };
        rows.push(ExportRow {
            name,
            parent: node.parent,
            place: node.place,
            body,
            same_as: node.same_as,
            colour: node.colour,
            face_colours: &node.face_colours,
        });
    }
    bridge::write_file(ex.cx, format, unit, &rows).map_err(|refused| {
        exchange_error(ex.sink, OpKind::ExchangeWrite, &refused, ExchangeError::WriteFailed { format })
    })
}

/// A name as ISO 10303-21 holds it: ASCII as it is, a run of characters of the Basic Multilingual Plane as `\X2\`
/// and four hex digits each, a run past it as `\X4\` and eight, each run ended by `\X0\`.
pub(crate) fn spelled(text: &str) -> String {
    /// The run a character belongs to.
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Run {
        /// ASCII.
        Plain,
        /// Four hex digits a character.
        Narrow,
        /// Eight.
        Wide,
    }
    let mut out = String::with_capacity(text.len().saturating_mul(2));
    let mut run = Run::Plain;
    for ch in text.chars() {
        let code = u32::from(ch);
        let want = if ch.is_ascii() {
            Run::Plain
        } else if code > 0xFFFF {
            Run::Wide
        } else {
            Run::Narrow
        };
        if want != run {
            if run != Run::Plain {
                out.push_str("\\X0\\");
            }
            match want {
                Run::Plain => {}
                Run::Narrow => out.push_str("\\X2\\"),
                Run::Wide => out.push_str("\\X4\\"),
            }
            run = want;
        }
        // writing into a String does not fail
        let _written = match want {
            Run::Plain => {
                out.push(ch);
                Ok(())
            }
            Run::Narrow => write!(out, "{code:04X}"),
            Run::Wide => write!(out, "{code:08X}"),
        };
    }
    if run != Run::Plain {
        out.push_str("\\X0\\");
    }
    out
}
