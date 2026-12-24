//! THE KEPT LISTS OF A FRAME ON THE CARD ([`Overlay::Kept`]): the lines and the glyphs of a drawing as instances of
//! the model ([`qymcad_raster::model_pieces`]), drawn over everything or hidden behind the bodies. The one job owned
//! here: the instances of each list, written when the list or what they were made from changes, and where the frame
//! draws each list moved to - the camera and a drag of the whole drawing move none of them, the shader projects.

use std::sync::Arc;

use qymcad_math::{Length, Placement, Point3, tol};
use qymcad_raster::{
    HeldList, HeldOf, ModelAsk, ModelPiece, OverDepth, Overlay, OverlayList, PieceLook, Space, model_pieces,
};
use qymcad_scene::{Scene, SceneKey};
use qymcad_scheme::Palette;
use qymcad_threads::{ThreadBudget, map_counted};
use qymcad_view::Camera;

use crate::GpuDevice;
use crate::numbers::Bytes;
use crate::overlays::{Grown, packed};

/// The bytes of one piece: both ends from the origin of its list, how far each end is from where it lands (x, y in
/// points), the width in points, the colour, the length of a dash in points (0 for a solid line) and how far along its
/// polyline the piece starts in millimetres, the radius of a ring in points (0 for none).
pub(crate) const KEPT_STRIDE: u64 = 60;

/// What the instances of a list were made from.
#[derive(Clone, Debug)]
struct KeptFrom {
    /// Held, so no other list stands at its address while its instances are on the card.
    marks: Arc<OverlayList>,
    /// The scene, where a mark of it is given in the frame of anything there: a run played and a point of a sketch led
    /// make a scene every frame, and the lines of its paths stand in the world, those of a sketch on a plane they
    /// carry with them.
    scene: Option<SceneKey>,
    palette: u64,
    /// The sag its curves were laid with; `None` for a list of none, the same at any scale.
    sag: Option<Length>,
}

impl KeptFrom {
    /// What the instances of `held` are made from in the frame of `ask`; a list made before, from `made`, is not walked
    /// again to learn whether the scene or the scale matters to it.
    fn of(ask: &KeptAsk<'_>, held: HeldList<'_>, made: Option<&KeptFrom>) -> KeptFrom {
        let marks = held.list.marks();
        let sag = tol::sag_on_screen(ask.camera.scale.px_per_mm);
        let palette = ask.imprint;
        if let Some(made) = made.filter(|made| Arc::ptr_eq(&made.marks, marks)) {
            let marks = Arc::clone(marks);
            return KeptFrom { marks, scene: made.scene.map(|_| ask.scene.key()), palette, sag: made.sag.map(|_| sag) };
        }
        let carried = |mark: &Overlay| match mark {
            Overlay::Lines { space, .. } | Overlay::Curves { space, .. } => match space {
                Space::Item(_) | Space::Sketch(_) => true,
                Space::World | Space::Sheet(_) => false,
            },
            Overlay::ScreenLines { .. }
            | Overlay::Faces { .. }
            | Overlay::Triangles { .. }
            | Overlay::Region { .. }
            | Overlay::Glyph { .. }
            | Overlay::Text { .. }
            | Overlay::Layout { .. }
            | Overlay::Kept(_) => false,
        };
        let of_scene = marks.items.iter().any(carried);
        let curved = marks.items.iter().any(|mark| matches!(mark, Overlay::Curves { .. }));
        KeptFrom {
            marks: Arc::clone(marks),
            scene: of_scene.then(|| ask.scene.key()),
            palette,
            sag: curved.then_some(sag),
        }
    }

    /// Whether the instances made from these are those of `other`.
    fn same(&self, other: &KeptFrom) -> bool {
        Arc::ptr_eq(&self.marks, &other.marks)
            && self.scene == other.scene
            && self.palette == other.palette
            && self.sag == other.sag
    }
}

/// The instances of the marks of one depth of a list, in as many buffers as the card needs to hold them.
#[derive(Debug, Default)]
struct KeptPart {
    /// What they were made from; `None` for none made.
    from: Option<KeptFrom>,
    runs: Vec<PartRun>,
    /// How many of the buffers are written.
    written: usize,
}

/// One buffer of instances.
#[derive(Debug, Default)]
struct PartRun {
    buffer: Grown,
    count: u32,
}

impl KeptPart {
    /// The instances `bytes` written, in as many buffers as they take.
    fn write(&mut self, gpu: &GpuDevice, bytes: &[u8]) {
        let stride = usize::try_from(KEPT_STRIDE).unwrap_or(usize::MAX);
        let most = usize::try_from(gpu.device().limits().max_buffer_size).unwrap_or(usize::MAX) / stride;
        self.written = 0;
        for part in bytes.chunks(most.max(1).saturating_mul(stride)) {
            if self.runs.len() == self.written {
                self.runs.push(PartRun::default());
            }
            if let Some(run) = self.runs.get_mut(self.written) {
                run.buffer.write(gpu, part, KEPT_STRIDE, "qymcad-kept-marks");
                run.count = u32::try_from(part.len() / stride).unwrap_or(u32::MAX);
                self.written += 1;
            }
        }
    }

    /// Its instances written.
    fn drawn(&self) -> impl Iterator<Item = KeptDrawn<'_>> {
        let written = self.runs.iter().take(self.written).filter(|run| run.count > 0);
        written.filter_map(|run| run.buffer.buffer().map(|buffer| KeptDrawn { buffer, count: run.count }))
    }
}

/// The instances of one list on the card.
#[derive(Debug)]
struct KeptRun {
    /// What of the list the frame draws.
    of: HeldOf,
    /// The lines a body may hide.
    hidden: KeptPart,
    /// The marks over everything: made once a frame draws them, and kept while it leaves them to the window.
    on_top: KeptPart,
    /// The point its instances are written from: the first of them, so a drawing far from the origin of the world
    /// keeps its places on the card - 0.004 mm apart at 50 m in the numbers of a card, 1.6 pixels close by.
    origin: Option<Point3>,
    /// Where that point is drawn, from the centre of the view.
    stands: Placement,
}

/// What the lists of a frame are written from.
#[derive(Clone, Copy)]
pub(crate) struct KeptAsk<'a> {
    /// The display list of the frame.
    pub(crate) overlays: &'a OverlayList,
    /// The scene.
    pub(crate) scene: &'a Scene,
    /// The colours.
    pub(crate) palette: &'a Palette,
    /// The imprint of the colours ([`Palette::fingerprint`]), read once for every list of the frame.
    pub(crate) imprint: u64,
    /// The camera: the sag of exact curves, and the centre the lists are carried from.
    pub(crate) camera: &'a Camera,
    /// The threads a list is laid on.
    pub(crate) threads: Option<&'a ThreadBudget>,
}

/// The kept lists of a frame on the card.
#[derive(Debug, Default)]
pub(crate) struct KeptBuffers {
    runs: Vec<KeptRun>,
}

/// The look of a piece as the shader reads it ([`KEPT_STRIDE`]).
#[derive(Clone, Copy, Default)]
struct LookBytes {
    dash: f64,
    along: f64,
    radius: f64,
}

/// One piece written as an instance, its ends from `origin`.
fn piece_bytes(out: &mut Bytes, piece: &ModelPiece, origin: Point3) {
    let single = qymcad_math::single;
    for end in [piece.from, piece.to] {
        let own = end.at - origin;
        out.f32(single(own.x));
        out.f32(single(own.y));
        out.f32(single(own.z));
    }
    for end in [piece.from, piece.to] {
        out.f32(single(end.shift.x));
        out.f32(single(end.shift.y));
    }
    out.f32(single(piece.width));
    out.u32(packed(piece.colour, piece.cover));
    let look = match piece.look {
        PieceLook::Solid => LookBytes::default(),
        PieceLook::Dashed { length, along } => LookBytes { dash: length, along, ..LookBytes::default() },
        PieceLook::Ring { radius } => LookBytes { radius, ..LookBytes::default() },
    };
    out.f32(single(look.dash));
    out.f32(single(look.along));
    out.f32(single(look.radius));
}

impl KeptRun {
    /// The run of no list.
    fn empty() -> KeptRun {
        let [hidden, on_top] = [KeptPart::default(), KeptPart::default()];
        KeptRun { of: HeldOf::HiddenAlone, hidden, on_top, origin: None, stands: Placement::IDENTITY }
    }

    /// The instances of `held`: as they are when they were made from the same, written anew otherwise.
    fn write(&mut self, gpu: &GpuDevice, ask: &KeptAsk<'_>, held: HeldList<'_>) {
        let from = KeptFrom::of(ask, held, self.hidden.from.as_ref());
        let same = |part: &KeptPart| part.from.as_ref().is_some_and(|made| made.same(&from));
        if !same(&self.hidden) {
            // the lines a body may hide are always drawn: made anew, they put the origin of the list where they start,
            // and the marks over everything, written from the origin let go, are made anew when a frame draws them
            self.origin = None;
            self.on_top.from = None;
            self.make(gpu, ask, &from, OverDepth::Hidden);
        }
        if held.of == HeldOf::Whole && !same(&self.on_top) {
            self.make(gpu, ask, &from, OverDepth::OnTop);
        }
        self.of = held.of;
        let by = held.list.by();
        let origin = by.point(self.origin.unwrap_or(Point3::ORIGIN));
        self.stands = Placement { rotation: by.rotation, shift: origin - ask.camera.target };
    }

    /// The instances of the marks of the depth `over` of the list of `from` written anew, laid on the threads of `ask`:
    /// the rough path over a relief lays its 900 000 arcs again for every other scale of the view.
    fn make(&mut self, gpu: &GpuDevice, ask: &KeptAsk<'_>, from: &KeptFrom, over: OverDepth) {
        let of = ModelAsk {
            marks: &from.marks.items,
            scene: ask.scene,
            palette: ask.palette,
            sag: from.sag.unwrap_or(Length::mm(0.0)),
            over,
        };
        let origin = self.origin.or_else(|| first_place(&of));
        let runs: Vec<&[Overlay]> = of.marks.chunks(MARKS_A_RUN).collect();
        let laid = map_counted(ask.threads, &runs, 1, |marks| {
            let mut out = Bytes::default();
            model_pieces(&ModelAsk { marks, ..of }, &mut |piece| {
                piece_bytes(&mut out, &piece, origin.unwrap_or(Point3::ORIGIN));
            });
            out.done()
        });
        self.origin = origin;
        let part = match over {
            OverDepth::Hidden => &mut self.hidden,
            OverDepth::OnTop => &mut self.on_top,
        };
        part.write(gpu, &laid.concat());
        part.from = Some(from.clone());
    }
}

/// How many marks of a list are laid as one piece of work for a thread.
const MARKS_A_RUN: usize = 64;

/// Where the first piece of the marks of `ask` starts.
fn first_place(ask: &ModelAsk<'_>) -> Option<Point3> {
    ask.marks.iter().find_map(|mark| {
        let mut first = None;
        model_pieces(&ModelAsk { marks: std::slice::from_ref(mark), ..*ask }, &mut |piece| {
            first.get_or_insert(piece.from.at);
        });
        first
    })
}

impl KeptBuffers {
    /// The kept lists of a frame on the card, in their order: a list written before is found by itself, whatever its
    /// place, and one laid anew takes the buffers of a list gone.
    pub(crate) fn write(&mut self, gpu: &GpuDevice, ask: &KeptAsk<'_>) {
        let lists: Vec<HeldList<'_>> = ask.overlays.held_lists().collect();
        let of = |run: &KeptRun, held: &HeldList<'_>| {
            run.hidden.from.as_ref().is_some_and(|from| Arc::ptr_eq(&from.marks, held.list.marks()))
        };
        let mut before = std::mem::take(&mut self.runs);
        for held in &lists {
            let own = before.iter().position(|run| of(run, held));
            let free = || before.iter().position(|run| !lists.iter().any(|held| of(run, held)));
            let mut run = own.or_else(free).map_or_else(KeptRun::empty, |at| before.swap_remove(at));
            run.write(gpu, ask, *held);
            self.runs.push(run);
        }
    }

    /// Where the origin of each list is drawn, from the centre of the view, in their order: what the card carries each
    /// by.
    pub(crate) fn stands(&self) -> impl Iterator<Item = Placement> + '_ {
        self.runs.iter().map(|run| run.stands)
    }

    /// The instances of the marks of the depth `over`, each with the place of its list among them.
    pub(crate) fn instances(&self, over: OverDepth) -> impl Iterator<Item = KeptDrawnOf<'_>> {
        self.runs.iter().enumerate().flat_map(move |(list, run)| {
            let part = match (over, run.of) {
                (OverDepth::Hidden, _) => Some(&run.hidden),
                (OverDepth::OnTop, HeldOf::Whole) => Some(&run.on_top),
                (OverDepth::OnTop, HeldOf::HiddenAlone) => None,
            };
            part.into_iter().flat_map(KeptPart::drawn).map(move |drawn| KeptDrawnOf { list, drawn })
        })
    }
}

/// Instances of a list, and its place among the kept lists of the frame.
#[derive(Clone, Copy)]
pub(crate) struct KeptDrawnOf<'a> {
    /// The place of the list.
    pub(crate) list: usize,
    /// The instances.
    pub(crate) drawn: KeptDrawn<'a>,
}

/// The instances of one list.
#[derive(Clone, Copy)]
pub(crate) struct KeptDrawn<'a> {
    /// The buffer.
    pub(crate) buffer: &'a wgpu::Buffer,
    /// How many instances.
    pub(crate) count: u32,
}
