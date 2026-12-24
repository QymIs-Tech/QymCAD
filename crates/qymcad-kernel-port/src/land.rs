//! What a build gives back: the landed body with its display mesh, its naming facts and its yellow notes, all by
//! value. The one job owned here is "say what landed and how": a note is part of the answer of the build that made
//! it, never a side map to drain later, so a stale note of an earlier build cannot be read as this one's.

use std::sync::Arc;

use qymcad_math::{Length, Point3, Relative};
use qymcad_mesh::{Built, EdgeShape};
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

use crate::{BodyKey, Junction, NameId, NamedAfter, ReadFaceName, RefusalReason};

/// A body built and landed in the session.
#[derive(Clone, Debug, PartialEq)]
pub struct Landed {
    /// The body it landed as.
    pub body: BodyKey,
    /// Its display mesh, faces and edges, each under its name; tessellated by the one rule of
    /// [`crate::GeomQuality::step`].
    pub built: Built<NameId>,
    /// The names absorbed and the names given that the document interns.
    pub names: NamedAfter,
    /// What the person is told in yellow beside the node.
    pub notes: Vec<LandingNote>,
    /// For [`crate::Work::LandImport`]: the name every face of the read solid landed as, by its place among the faces
    /// as read, so the colours the file gives faces by place follow them by name. Empty for every other work, whose
    /// faces have no place in a file.
    pub read_faces: Vec<ReadFaceName>,
    /// Every named edge as it is drawn, in the order of [`Built::edges`]: the display mesh carries an edge as its ends,
    /// middle and circle only, which lays a long curved edge as two chords; this carries its curve.
    pub lines: Vec<EdgeLine>,
    /// Every vertex where a named edge ends, under the name the kernel gives a vertex
    /// ([`crate::VertexName::of_meetings`] of the edges meeting there), so every reader of the body takes the kernel's
    /// vertices and none lays the ends of the edges out again.
    pub vertices: Vec<BodyVertex>,
}

/// AN EXACT SHAPE DRAWN WITH NOTHING LANDED: what [`Landed`] carries of a body for the view - its display mesh with
/// faces and edges under the names the shape's bytes carry, its edges laid as curves and its vertices - for a shape no
/// document holds as a body (the copy of a part a machining keeps).
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// Its display mesh, faces and edges, each under its name; tessellated as finely as asked ([`crate::Fineness`]).
    /// Shared: every frame that shows the shape takes it as it is.
    pub built: Arc<Built<NameId>>,
    /// Every named edge as it is drawn, in the order of [`Built::edges`].
    pub lines: Arc<[EdgeLine]>,
    /// Every vertex where a named edge ends, named as the kernel names a vertex of a landed body
    /// ([`crate::VertexName::of_meetings`]), the edges meeting there ranked with no document ([`crate::NoNames`]): the
    /// same bytes drawn again give the same names. A pick of a vertex of a copy names one of these.
    pub vertices: Arc<[BodyVertex]>,
    /// The kind of surface and the axis of every face, read with the faces; none for a bare mesh cut by angle, those
    /// found in it for one split into its surfaces.
    pub faces: crate::FaceKinds,
    /// How far the mesh may stray from the faces of the shape: the deflection of the step for a drawing of the view,
    /// what was measured for one asked within a length, [`Drawn::rounded`] for a bare mesh; nothing for a shape of flat
    /// faces alone.
    pub strays: Length,
    /// The part of [`Drawn::strays`] the edges alone stray by: how far the chords of a bare mesh stand inside the
    /// circles its round edges are read as. A contour of such a circle passes outside the triangles, which are the
    /// surface itself. Nothing for a shape of the kernel, whose triangles stray from its faces.
    pub rounded: Length,
}

impl Drawn {
    /// HOW FAR THE TRIANGLES MAY STRAY FROM THE SURFACE they are: the triangles of a bare mesh are the surface itself,
    /// whatever circles its round edges are read as.
    #[must_use]
    pub fn surface_strays(&self) -> Length {
        Length::mm(self.strays.mm - self.rounded.mm)
    }

    /// How far a contour of the edges of `face` may stand off the triangles: a bare mesh by the rounding of those edges
    /// alone, not by that of the widest circle of the part.
    #[must_use]
    pub fn strays_about(&self, face: NameId) -> Length {
        if self.rounded.mm <= 0.0 {
            return self.strays;
        }
        let rounded = chords_inside(&self.built, &self.lines, &|line| line.faces.contains(&face));
        Length::mm(self.surface_strays().mm + rounded.mm)
    }
}

/// HOW FAR THE CHORDS OF THE ROUND EDGES of `built`, drawn as `lines` in their order, stand inside their circles: the
/// farthest of those `counts` takes.
#[must_use]
pub fn chords_inside(built: &Built<NameId>, lines: &[EdgeLine], counts: &dyn Fn(&EdgeLine) -> bool) -> Length {
    let drawn = built.edges().iter().zip(lines).filter(|(_, line)| counts(line));
    let circles = drawn.filter_map(|(edge, line)| match edge.shape {
        EdgeShape::Circular(circle) => Some((circle, line)),
        EdgeShape::Straight | EdgeShape::Other => None,
    });
    let sags = circles.flat_map(|(circle, line)| {
        let sag = move |chord: &[Point3]| circle.radius.mm - circle.centre.distance(chord[0].lerp(chord[1], 0.5));
        line.points.windows(2).map(sag)
    });
    Length::mm(sags.fold(0.0, f64::max))
}

/// An edge of a body as it is drawn: its name, its curve laid as points in the frame of the body (24 on an analytic
/// curve, 8 per span of a B-spline, the kernel's own sampling) and how the faces beside it meet, so a seam is not
/// drawn and a smooth junction is drawn as the tangent line it is.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeLine {
    /// The name of the edge.
    pub name: NameId,
    /// Its curve as points, in order along it.
    pub points: Vec<Point3>,
    /// How its faces meet.
    pub junction: Junction,
    /// The faces on its sides as the body holds them now, each once - two, one for a seam: the outline of a face is the
    /// edges that list it here, whatever faces the name of an edge was made between.
    pub faces: Vec<NameId>,
}

/// A vertex of a body as the kernel lists it: its name, where it stands in the frame of the body, and the named edges
/// that end there. A vertex no named edge ends at (the apex of a cone with no edge drawn there) is not listed.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyVertex {
    /// Its name: [`NameId::of_vertex`] of [`crate::VertexName::of_meetings`] the edges meeting here.
    pub name: NameId,
    /// Where it stands, in the frame of the body.
    pub at: Point3,
    /// The named edges that end here, each once.
    pub edges: Vec<MeetingEdge>,
}

/// A named edge that ends at a vertex and how many of its ends stand there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeetingEdge {
    /// The name of the edge.
    pub edge: NameId,
    /// Which of its ends stand at the vertex.
    pub ends: EdgeEnds,
}

/// Which ends of an edge stand at one vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeEnds {
    /// Its start: the edge runs on from here to another vertex.
    Start,
    /// Its finish: the edge runs here from another vertex.
    Finish,
    /// Both ends: the edge closes on itself here (a whole circle), the vertex is its seam.
    Both,
}

/// A build carried out, but not wholly as asked.
#[derive(Clone, Debug, PartialEq)]
pub enum LandingNote {
    /// Refused exactly at its size and no exact construction of the limiting case known, the body was built a hair
    /// short of it: a fillet of R5 on a 10 mm cube took at 1 - 2e-8, a chamfer leg needed 1 - 1e-5.
    SteppedBack {
        /// The share of the size it was built short by.
        by: Relative,
    },
    /// A blend that could not take some edges built the rest.
    EdgesDropped {
        /// How many edges were asked.
        asked: u32,
        /// The edges left out.
        dropped: Vec<NameId>,
    },
    /// A rounding that could not end at its radius where an edge goes on from its end, or a face closes to a point
    /// there, was run out to nothing at that end.
    RanOut {
        /// The share of the end edge the radius runs out over.
        over: Relative,
    },
    /// An imported body the door could not clean landed as it came from the file.
    KeptAsItCame {
        /// Why the door refused the cleaned copy.
        why: RefusalReason,
    },
    /// A shell whose wall is thinner than a rounding it swallowed stands with the inner edges of the wall there sharp:
    /// their rounding by the radius left (the rounding less the wall) was not built.
    InnerRoundingSharp {
        /// How many inner edges stay sharp.
        edges: u32,
    },
    /// A rounding asked rolled along its edges whose end closes on no face there was built kept to the surface of its
    /// faces past their edges: an edge R3 between the rounded feet of two bosses holds its end only with the ball on
    /// the plate's side extended into the boss.
    KeptOnSurface {
        /// How many of its contours were built so.
        contours: u32,
    },
    /// A mesh split where it is open: the walls of the cut do not meet round it, and it was left open there.
    CutLeftOpen {
        /// How many places the walls end at without meeting.
        ends: u32,
    },
    /// A body made of a mesh is a skin, not a solid: it stays open along sides of one face each.
    LeftOpen {
        /// How many sides.
        sides: u32,
    },
}

/// The most parts a step back is said in: one part in 10^12 lies far past the finest step the kernel takes (2e-8 of a
/// fillet of R5 on a 10 mm cube, 1e-5 of a chamfer leg), and a share of zero, which is no step, is not said as an
/// endless number.
const MOST_PARTS: f64 = 1e12;

/// A step back said as "one part in N": the steps the kernel takes (2e-8 to 1e-5 of the size) are far under the
/// thousandth a number is shown to, so the share itself would read 0.000; its inverse, a whole number from 100 000 to
/// 50 000 000 on those steps, never reads 0 (at least 1, at most [`MOST_PARTS`]).
fn parts_in(by: Relative) -> f64 {
    let parts = (1.0 / by.share).round();
    if parts.is_finite() { parts.clamp(1.0, MOST_PARTS) } else { MOST_PARTS }
}

impl Said for LandingNote {
    fn phrase(&self) -> Phrase {
        match self {
            LandingNote::SteppedBack { by } => Phrase::new(key!("kernel-note-stepped-back"))
                .with("parts", Arg::Number(Measure { value: parts_in(*by), precision: Precision::Whole })),
            LandingNote::EdgesDropped { asked, dropped } => Phrase::new(key!("kernel-note-edges-dropped"))
                .with("asked", Arg::count(*asked))
                .with("dropped", Arg::count(dropped.len())),
            LandingNote::RanOut { over } => Phrase::new(key!("kernel-note-ran-out"))
                .with("percent", Arg::Number(Measure { value: 100.0 * over.share, precision: Precision::Whole })),
            LandingNote::KeptAsItCame { why } => {
                Phrase::new(key!("kernel-note-kept-as-it-came")).with("why", Arg::Phrase(Box::new(why.phrase())))
            }
            LandingNote::InnerRoundingSharp { edges } => {
                Phrase::new(key!("kernel-note-inner-rounding-sharp")).with("edges", Arg::count(*edges))
            }
            LandingNote::KeptOnSurface { contours } => {
                Phrase::new(key!("kernel-note-kept-on-surface")).with("contours", Arg::count(*contours))
            }
            LandingNote::CutLeftOpen { ends } => {
                Phrase::new(key!("kernel-note-cut-left-open")).with("ends", Arg::count(*ends))
            }
            LandingNote::LeftOpen { sides } => {
                Phrase::new(key!("kernel-note-left-open")).with("sides", Arg::count(*sides))
            }
        }
    }

    fn tone(&self) -> Tone {
        match self {
            LandingNote::SteppedBack { .. }
            | LandingNote::EdgesDropped { .. }
            | LandingNote::RanOut { .. }
            | LandingNote::KeptAsItCame { .. }
            | LandingNote::InnerRoundingSharp { .. }
            | LandingNote::KeptOnSurface { .. }
            | LandingNote::CutLeftOpen { .. }
            | LandingNote::LeftOpen { .. } => Tone::Warning,
        }
    }
}

/// What a trial of an operation gives: the body it would land and the notes it would carry, nothing landed. A tool's
/// preview draws the mesh; a field asks only whether the trial refused.
#[derive(Clone, Debug, PartialEq)]
pub struct TrialOutcome {
    /// The display mesh of the body it would land.
    pub built: Built<NameId>,
    /// The notes it would carry.
    pub notes: Vec<LandingNote>,
}
