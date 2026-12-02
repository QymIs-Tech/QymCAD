//! The dressing tools of the Part: what works the faces and edges of the body there is. Fillet, chamfer, shell, hole,
//! draft, push face, remove face, thicken, face copy, offset surface, replace face, patch, stitch, trim surface,
//! recognition of a mesh, split body, split face and the thread (the auger is its mode). The one job owned here:
//! these tools, their specs, hooks and contracts.

mod arrow;
mod chamfer;
mod edges;
mod groove;
mod hole;
mod kit;
mod live;
mod per_item;
mod recognise;
mod rim;
mod rule;
mod sheets;
mod splits;
mod taken;
mod thread;
mod turning;
mod walls;

use qymcad_tool::WorkbenchId;

use crate::common::{PartFault, ToolGroup, bench};

/// The fillet of edges and vertices.
pub(crate) const FILLET: &str = "fillet";
/// The chamfer of edges.
pub(crate) const CHAMFER: &str = "chamfer";
/// The shell.
pub(crate) const SHELL: &str = "shell";
/// The hole.
pub(crate) const HOLE: &str = "hole";
/// The draft of faces.
pub(crate) const DRAFT: &str = "draft";
/// The push of a face.
pub(crate) const PUSH_FACE: &str = "push-face";
/// The removal of faces.
pub(crate) const REMOVE_FACE: &str = "remove-face";
/// The thickening of sheets.
pub(crate) const THICKEN: &str = "thicken";
/// The copy of faces into a sheet.
pub(crate) const FACE_COPY: &str = "face-copy";
/// The offset of a surface.
pub(crate) const OFFSET_SURFACE: &str = "offset-surface";
/// The replacement of faces by a sheet.
pub(crate) const SURFACE_REPLACE: &str = "surface-replace";
/// The patch closing a boundary of edges.
pub(crate) const PATCH: &str = "patch";
/// The stitch of sheets.
pub(crate) const STITCH: &str = "stitch";
/// The trim of a surface.
pub(crate) const TRIM: &str = "trim";
/// The recognition of a mesh.
pub(crate) const RECOGNISE: &str = "recognise";
/// The split of a body.
pub(crate) const SPLIT_BODY: &str = "split-body";
/// The split of faces.
pub(crate) const SPLIT_FACE: &str = "split-face";
/// The thread, and the auger as its mode.
pub(crate) const THREAD: &str = "thread";

/// What makes one dressing tool and its contract for the workbench.
type Maker = fn(&WorkbenchId) -> Result<kit::Dressing, PartFault>;

/// The makers of the dressing tools, in the order of the bar.
const MAKERS: [Maker; 18] = [
    edges::fillet,
    chamfer::chamfer,
    walls::shell,
    hole::hole,
    walls::draft,
    walls::push_face,
    walls::remove_face,
    walls::thicken,
    sheets::face_copy,
    sheets::offset_surface,
    sheets::surface_replace,
    sheets::patch,
    sheets::stitch,
    sheets::trim,
    recognise::recognise,
    splits::split_body,
    splits::split_face,
    thread::thread,
];

/// The dressing tools and their contracts; a tool whose data holds a fault is left out and its fault listed.
#[must_use]
pub(crate) fn group() -> ToolGroup {
    let mut group = ToolGroup::default();
    let bench = match bench() {
        Ok(bench) => bench,
        Err(fault) => {
            group.faults.push(fault);
            return group;
        }
    };
    for make in MAKERS {
        match make(&bench) {
            Ok(made) => {
                group.tools.push(made.tool);
                group.contracts.push(made.contract);
            }
            Err(fault) => group.faults.push(fault),
        }
    }
    group
}
