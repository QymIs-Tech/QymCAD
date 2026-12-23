//! A FRAME LAID OUT IN PIXELS: the blocks of the scene as the graphics card takes them, turned into lit triangles
//! cut at the near plane and projected by the camera; the edges within their budget; the caps of the section. The one
//! job owned here: what a frame draws, in pixel coordinates, before a band is filled.
//!
//! The scene is read through [`gpu_blocks`], the very blocks the card draws: the same vertices, the same normals,
//! the same look table, the caps among them. The CPU picture is therefore a picture of what the card is given.

use qymcad_math::{Point3, Unit3, unpack_direction};
use qymcad_mesh::Triangle3;
use qymcad_scene::{
    BlockAsk, BlockCache, BufferLimits, DrawnPiece, Emphasis, GpuBlocks, GpuPiece, GpuPoint, LookRow, PieceOf,
    edge_budget, gpu_blocks,
};
use qymcad_scheme::Role;
use qymcad_settings::FaceShading;
use qymcad_threads::ThreadBudget;
use qymcad_view::{Camera, Facing, Lens};

use crate::grid::PixelGrid;
use crate::ink::Ink;
use crate::light::{Lights, ShadeFrame, shade};
use crate::marks::{Corner, DashRun, LineMark, LinePoint, ScreenTri};
use crate::{DrawStats, EdgeLook, FrameInput, OverDepth, PaintLit, VIEW_NUMBERS, light_whole};

/// The width of an edge with nothing marked on it, logical points ([`crate::LineNumbers::edge_points`]).
const EDGE_POINTS: f64 = VIEW_NUMBERS.lines.edge_points;
/// The width of a picked edge, logical points ([`crate::LineNumbers::picked_edge_points`]).
const PICKED_EDGE_POINTS: f64 = VIEW_NUMBERS.lines.picked_edge_points;
/// How far a line in the model is brought towards the eye, pixels ([`crate::LineNumbers::lift_px`]).
const LINE_LIFT_PX: f64 = VIEW_NUMBERS.lines.lift_px;

/// How the camera puts a point of the world into the picture.
#[derive(Clone, Copy)]
pub(crate) struct Projector<'a> {
    pub(crate) camera: &'a Camera,
    /// The camera worked out once for the points of the picture ([`Camera::lens`]).
    pub(crate) lens: Lens,
    pub(crate) grid: PixelGrid,
    /// The near plane in perspective: mm from the eye, and `1 / d_eye`; none in orthographic.
    near: Option<Near>,
}

/// The near plane of a perspective camera.
#[derive(Clone, Copy, Debug)]
struct Near {
    near: f64,
    inv_d_eye: f64,
}

/// A point of a polygon being cut at the near plane: where it stands and its ink.
#[derive(Clone, Copy, Debug)]
struct Held {
    at: Point3,
    ink: Ink,
}

impl<'a> Projector<'a> {
    /// The projector of `camera` over pixels laid by `grid`.
    pub(crate) fn new(camera: &'a Camera, grid: PixelGrid) -> Projector<'a> {
        let inv = camera.inv_d_eye();
        let near = (inv > 0.0).then(|| Near { near: camera.near(), inv_d_eye: inv });
        Projector { camera, lens: camera.lens(), grid, near }
    }

    /// How far a point stands in front of the near plane; positive in front. Always in front in orthographic.
    fn ahead(&self, p: Point3) -> f64 {
        match self.near {
            None => 1.0,
            Some(n) => (p - self.camera.target).dot(self.lens.forward().get()) + 1.0 / n.inv_d_eye - n.near,
        }
    }

    /// Whether a point stands in front of the eye.
    pub(crate) fn in_front(&self, p: Point3) -> bool {
        self.ahead(p) >= 0.0
    }

    /// A point of the world as a corner of the picture.
    fn corner(&self, held: Held) -> Corner {
        let projected = self.lens.project(held.at);
        let pixel = self.grid.pixel(self.camera, projected.screen);
        Corner { x: pixel.x, y: pixel.y, z: self.lens.depth_ndc(projected.depth), ink: held.ink }
    }

    /// A point of the world as an end of a line: in the picture, its depth taken a hair towards the eye.
    pub(crate) fn line_point(&self, p: Point3) -> LinePoint {
        let lifted = self.lifted(p);
        let pixel = self.grid.pixel(self.camera, lifted.screen);
        LinePoint { x: pixel.x, y: pixel.y, z: lifted.z }
    }

    /// A point of the world on the screen, logical points, with the reversed depth number of a line through it: the
    /// point brought [`LINE_LIFT_PX`] pixels' worth towards the eye, at the pixels per point of this projector.
    pub(crate) fn lifted(&self, p: Point3) -> Lifted {
        let projected = self.lens.project(p);
        let spread = match self.near {
            None => 1.0,
            Some(n) => (1.0 + projected.depth.mm * n.inv_d_eye).max(0.0),
        };
        let mm_per_px = spread / (self.camera.scale.px_per_mm * self.grid.mean()).max(f64::MIN_POSITIVE);
        let lifted = qymcad_view::Depth { mm: projected.depth.mm - LINE_LIFT_PX * mm_per_px };
        Lifted { screen: projected.screen, z: self.lens.depth_ndc(lifted) }
    }

    /// The part of a segment in front of the near plane; `None` when none of it is.
    pub(crate) fn clip_segment(&self, segment: DrawnPiece) -> Option<DrawnPiece> {
        let DrawnPiece { from, to } = segment;
        let a = self.ahead(from);
        let b = self.ahead(to);
        match (a >= 0.0, b >= 0.0) {
            (true, true) => Some(DrawnPiece { from, to }),
            (false, false) => None,
            (true, false) => Some(DrawnPiece { from, to: from.lerp(to, a / (a - b)) }),
            (false, true) => Some(DrawnPiece { from: from.lerp(to, a / (a - b)), to }),
        }
    }

    /// THE PART OF A TRIANGLE IN FRONT OF THE NEAR PLANE, fanned into triangles of the picture.
    ///
    /// In perspective a point behind the eye has no place on the screen, and projected all the same it landed far
    /// out with the nearest depth there is: a part standing behind the eye, 5 m along the line of sight from the one
    /// looked at 100 mm away, smeared 139 128 pixels of its colour over the frame. The card clips at the near plane;
    /// the raster does the same. In orthographic nothing is behind the eye.
    fn triangles(&self, corners: [Held; 3], out: &mut Vec<ScreenTri>) {
        let depth = corners.map(|c| self.ahead(c.at));
        if depth.iter().all(|d| *d >= 0.0) {
            out.push(ScreenTri { corners: corners.map(|c| self.corner(c)) });
            return;
        }
        let mut kept: Vec<Held> = Vec::with_capacity(4);
        for here in 0..3 {
            let next = (here + 1) % 3;
            let (p, q) = (corners[here], corners[next]);
            let (dp, dq) = (depth[here], depth[next]);
            if dp >= 0.0 {
                kept.push(p);
            }
            if (dp >= 0.0) != (dq >= 0.0) {
                let t = dp / (dp - dq);
                let share = qymcad_math::single(t);
                kept.push(Held { at: p.at.lerp(q.at, t), ink: p.ink.times(1.0 - share).plus(q.ink.times(share)) });
            }
        }
        for k in 1..kept.len().saturating_sub(1) {
            out.push(ScreenTri { corners: [kept[0], kept[k], kept[k + 1]].map(|c| self.corner(c)) });
        }
    }
}

/// A point of the world on the screen with the depth a line through it is compared at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lifted {
    /// Where it lands, logical points.
    pub(crate) screen: qymcad_view::ScreenPoint,
    /// The reversed depth number, lifted towards the eye.
    pub(crate) z: f32,
}

/// The triangles of the scene in the picture, by pass.
#[derive(Debug, Default)]
pub(crate) struct SceneTris {
    /// Written to depth: the bodies standing in the context and the caps.
    pub(crate) solid: Vec<ScreenTri>,
    /// Blended as one pane.
    pub(crate) ghosts: Vec<ScreenTri>,
}

/// The point of a vertex of the card.
fn point(p: GpuPoint) -> Point3 {
    Point3 { x: f64::from(p.x), y: f64::from(p.y), z: f64::from(p.z) }
}

/// What the triangles of every piece are made from besides the piece.
struct PieceWork<'a> {
    projector: Projector<'a>,
    looks: &'a [LookRow],
    frame: ShadeFrame<'a>,
    shading: FaceShading,
}

/// The lit triangles of one piece of the blocks, in the picture.
fn piece_tris(piece: &GpuPiece, work: &PieceWork<'_>) -> SceneTris {
    let mut out = SceneTris::default();
    let caps = matches!(piece.of, PieceOf::Caps);
    let (triangles, _) = piece.indices.as_chunks::<3>();
    for [i0, i1, i2] in triangles {
        let vertex = |i: &u32| usize::try_from(*i).ok().and_then(|i| piece.vertices.get(i));
        let (Some(a), Some(b), Some(c)) = (vertex(i0), vertex(i1), vertex(i2)) else { continue };
        // the vertices of a piece stand in the frame of its body, carried into the world by the piece's placement
        let at = [point(a.at), point(b.at), point(c.at)].map(|p| piece.world.point(p));
        let Some(face) = (at[1] - at[0]).cross(at[2] - at[0]).unit() else { continue };
        if !caps && work.projector.lens.facing_triangle(Triangle3 { corners: at }) == Facing::Back {
            continue;
        }
        let row = |slot: u32| {
            let index = piece.first_row.saturating_add(slot.min(piece.rows.saturating_sub(1)));
            usize::try_from(index).ok().and_then(|i| work.looks.get(i)).copied()
        };
        let Some(look) = row(a.slot) else { continue };
        let lights = &work.frame.lights;
        let ink_of = |v: &qymcad_scene::GpuVertex| {
            let normal = match work.shading {
                FaceShading::Flat => face,
                FaceShading::Smooth => {
                    turned_to(unpack_direction(v.normal).map(|n| piece.world.rotation.apply_unit(n)), face)
                }
            };
            let look = row(v.slot).unwrap_or(look);
            shade(look, lights.on(normal), &work.frame)
        };
        let corners = [
            Held { at: at[0], ink: ink_of(a) },
            Held { at: at[1], ink: ink_of(b) },
            Held { at: at[2], ink: ink_of(c) },
        ];
        match look.pass {
            qymcad_scene::Pass::Solid => work.projector.triangles(corners, &mut out.solid),
            qymcad_scene::Pass::Ghost => work.projector.triangles(corners, &mut out.ghosts),
        }
    }
    out
}

/// A vertex normal for the light, turned to the side of its face: a sheet wound the other way carries normals into
/// the body, and the side seen is the side lit. The face's own normal where the vertex has none.
fn turned_to(normal: Option<Unit3>, face: Unit3) -> Unit3 {
    match normal {
        Some(n) if n.get().dot(face.get()) < 0.0 => n.reversed(),
        Some(n) => n,
        None => face,
    }
}

/// THE SCENE IN THE PICTURE: the blocks of the card made or taken from `cache`, every piece lit and projected on the
/// threads of `threads`.
pub(crate) fn scene_tris(
    input: &FrameInput<'_>,
    projector: Projector<'_>,
    cache: &mut BlockCache,
    threads: &ThreadBudget,
) -> PreparedScene {
    let ask = BlockAsk { limits: BufferLimits { max_buffer_bytes: u64::MAX }, shading: input.faces.shading };
    let mut blocks: GpuBlocks = gpu_blocks(input.scene, ask, cache);
    light_whole(&mut blocks, &PaintLit { overlays: input.overlays, scene: input.scene, palette: input.palette });
    let work = PieceWork {
        projector,
        looks: &blocks.looks,
        frame: ShadeFrame { lights: Lights::of(input.camera), palette: input.palette, ghost: input.faces.ghost },
        shading: input.faces.shading,
    };
    let pieces: Vec<&GpuPiece> = blocks.pieces.iter().collect();
    let made = threads.map(pieces, |piece| piece_tris(piece, &work));
    let mut tris = SceneTris::default();
    let mut lost = 0_u32;
    for answer in made {
        match answer {
            Ok(mut piece) => {
                tris.solid.append(&mut piece.solid);
                tris.ghosts.append(&mut piece.ghosts);
            }
            Err(_) => lost = lost.saturating_add(1),
        }
    }
    PreparedScene { tris, blocks: blocks.stats, lost }
}

/// The scene in the picture and what making it did.
#[derive(Debug)]
pub(crate) struct PreparedScene {
    pub(crate) tris: SceneTris,
    pub(crate) blocks: qymcad_scene::BlockStats,
    /// Pieces whose work unwound.
    pub(crate) lost: u32,
}

/// The colour and the width an edge is drawn with.
struct EdgePen {
    role: Role,
    points: f64,
}

/// THE EDGES OF THE FRAME: the scene's edges within the budget, every picked one first and thicker, each hidden
/// behind the bodies in front of it.
pub(crate) fn edge_lines(input: &FrameInput<'_>, projector: Projector<'_>, stats: &mut DrawStats) -> Vec<LineMark> {
    let EdgeLook::On { picked, budget } = input.edges else { return Vec::new() };
    let draw = edge_budget(input.scene, picked, budget);
    stats.edges = qymcad_value::count32(draw.edges.len());
    stats.edges_left_out = draw.left_out;
    let mut out = Vec::new();
    for drawn in &draw.edges {
        let pen = match drawn.emphasis {
            Emphasis::Picked => EdgePen { role: Role::Selected, points: PICKED_EDGE_POINTS },
            Emphasis::Idle => EdgePen { role: Role::EdgeIdle, points: EDGE_POINTS },
        };
        let ink = Ink::opaque(input.palette.colour(pen.role));
        let width = pen.points * projector.grid.mean();
        for pair in drawn.edge.points().windows(2) {
            let (Some(from), Some(to)) = (pair.first(), pair.get(1)) else { continue };
            // the edge stands in the frame of its body: its ends carried into the world by where the body stands
            let piece = DrawnPiece { from: drawn.world.point(*from), to: drawn.world.point(*to) };
            let Some(kept) = projector.clip_segment(piece) else { continue };
            out.push(LineMark {
                from: projector.line_point(kept.from),
                to: projector.line_point(kept.to),
                ink,
                width,
                depth: OverDepth::Hidden,
                dash: DashRun::Solid,
            });
        }
    }
    out
}
