//! What every ported probe of the port stands on, one helper for the crate: the session, the name table and the bodies
//! of the contract of `qymcad-occt` (`qymcad-occt/tests/contract/fixture.rs`), the invariants of a landed body and the
//! seam round trip of that contract, all read in place by path and never copied; and the few readings and bodies
//! those files lack: what is said when a refusal lands nothing, a block of three sides, the area of a thread's section
//! on one side of the stock's surface with the height of its centre (the oracle by Pappus), a shaft and a sleeve along
//! +Z, a thread of a standard as a helical work, the metal two placed bodies share, a nut screwed by a turn and the
//! travel of that turn, and the radii a fine mesh reaches in a slice across the axis.
//!
//! The contract fixture is the only session over the real kernel the workspace has for checks; this crate sees no
//! kernel of its own (`qymcad-occt` and `qymcad-threads` are dev-dependencies these probes need).

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use qymcad_curve2::thread::{Hand as ThreadHand, Pitch, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_curve2::wire::{EdgeRole, ProfileWire, encode, encode_curves};
use qymcad_curve2::{Contour, Curve, Segment2, TaggedEdge};
use qymcad_kernel_port::{
    Answer, BodyKey, Combine, Hand, HelicalAsk, HelixKind, HelixPitch, HelixRun, Intent, KernelRefusal, NameId,
    Overlap, PartKey, PlacedBody, PrismAsk, PrismReach, Profiles, Question, RefusalReason, ToolEnds, ToolSpan, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Plane, Point2, Point3, Unit3, Vec3};
use qymcad_mesh::{Built, Mesh};

use crate::contract::fixture;
pub(crate) use fixture::Rod;
use fixture::{Ask, Kernel, Lands, rod_at};

/// Whether `body` is held after a refusal: the door lands nothing on a refusal, so the body it was to land as is not
/// held unless an earlier landing put it there. `None` when it is not held, as the door promises; a word otherwise.
pub(crate) fn landed_nothing(k: &mut Kernel, body: u64) -> Option<String> {
    let asked: Result<_, KernelRefusal> = k.session().ask(&Question::Volume { body: BodyKey::from_bits(body) });
    match asked {
        Err(KernelRefusal { reason: RefusalReason::BodyNotHeld { .. }, .. }) => None,
        other => Some(format!("the body {body} is held after a refusal: {other:?}")),
    }
}

/// The key a sleeve's outer cylinder is held under while its bore is cut: far from every body a probe names.
const SLEEVE_STOCK: u64 = 9_000;

/// The sag a section is laid at for its area: 1 um keeps the area of an arc of R0.1 within 1e-6 of exact.
const SECTION_SAG: Length = Length::mm(0.001);

/// Which side of the stock's surface (`y = 0` of a thread's section) the material a section works on lies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Material {
    /// Below it: the shaft an external groove is cut into.
    Below,
    /// Above it: the wall of a hole an internal groove is cut into, and the air a flight stands in.
    Above,
}

/// The part of a section on one side of the surface: its area, mm^2, and the radial height of its centre over the
/// surface, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Section {
    /// The area.
    pub(crate) area: f64,
    /// The height of its centre over `y = 0`, below zero for a part below.
    pub(crate) centre_y: f64,
    /// The extent of the whole section along the axis.
    pub(crate) width: f64,
}

/// The part of the closed section `curves` on the `material` side of `y = 0`.
pub(crate) fn section(curves: &[Curve], material: Material) -> Section {
    let edges = curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: () }).collect();
    let laid = Contour::new(edges).expect("a section is one closed contour").points(SECTION_SAG);
    let keep = |p: Point2| match material {
        Material::Below => p.y <= 0.0,
        Material::Above => p.y >= 0.0,
    };
    let mut kept: Vec<Point2> = Vec::new();
    for (i, a) in laid.iter().enumerate() {
        let b = laid[(i + 1) % laid.len()];
        if keep(*a) {
            kept.push(*a);
        }
        if keep(*a) != keep(b) {
            let t = a.y / (a.y - b.y);
            kept.push(Point2 { x: a.x + (b.x - a.x) * t, y: 0.0 });
        }
    }
    let mut area = 0.0;
    let mut moment = 0.0;
    for (i, a) in kept.iter().enumerate() {
        let b = kept[(i + 1) % kept.len()];
        let cross = a.x * b.y - b.x * a.y;
        area += cross;
        moment += (a.y + b.y) * cross;
    }
    area *= 0.5;
    let centre_y = if area.abs() > 1e-12 { moment / (6.0 * area) } else { 0.0 };
    let least = laid.iter().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let most = laid.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
    Section { area: area.abs(), centre_y, width: most - least }
}

/// A section carried round a helix: on the surface of which radius, how far along the axis, at which lead, by how
/// many starts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Carried {
    /// The radius of the stock's surface.
    pub(crate) radius: f64,
    /// The length run along the axis.
    pub(crate) length: f64,
    /// The rise of one turn.
    pub(crate) lead: f64,
    /// How many starts.
    pub(crate) starts: u32,
}

/// THE VOLUME A HELICAL SECTION SWEEPS, by Pappus: a helical motion is a turn plus a travel in the plane of the
/// section, which sweeps nothing, so the volume is the area times the path of its centre, `2 pi (r + y_c)` a turn,
/// for every start.
pub(crate) fn pappus(part: Section, carried: Carried) -> f64 {
    let turns = carried.length / carried.lead * f64::from(carried.starts.max(1));
    part.area * turns * TAU * (carried.radius + part.centre_y)
}

/// `rod` landed as `body` on z = 0.
pub(crate) fn rod(k: &mut Kernel, body: u64, rod: Rod) {
    k.apply(Ask::new_body(body, rod_at(rod, Point3::ORIGIN, Combine::NewBody))).expect("a rod");
}

/// A tube standing on z = 0 along +Z: its bore radius, its outer radius and its height.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sleeve {
    /// The radius of the bore.
    pub(crate) bore: f64,
    /// The outer radius.
    pub(crate) outer: f64,
    /// The height.
    pub(crate) height: f64,
}

/// `sleeve` landed as `body`: its outer cylinder with a bore cut 10 past each face.
pub(crate) fn sleeve(k: &mut Kernel, body: u64, sleeve: Sleeve) {
    rod(k, SLEEVE_STOCK, Rod { radius: sleeve.outer, height: sleeve.height });
    let bore = rod_at(
        Rod { radius: sleeve.bore, height: sleeve.height + 20.0 },
        Point3 { x: 0.0, y: 0.0, z: -10.0 },
        Combine::Cut,
    );
    let lands = Lands { body, from: SLEEVE_STOCK };
    k.apply(Ask::on(lands, bore, Intent::RemovesVolumeInside)).expect("a sleeve");
    k.session().drop_body(BodyKey::from_bits(SLEEVE_STOCK));
}

/// Where a thread runs: from a point along a direction, on the surface of a radius, over a run.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Along {
    /// Where the helix starts.
    pub(crate) from: Point3,
    /// Which way it runs.
    pub(crate) direction: Unit3,
    /// The radius of the surface it is cut into.
    pub(crate) radius: f64,
    /// How far, with its lead-in and run-out.
    pub(crate) run: HelixRun,
}

/// A run of `length` with no lead-in and no run-out.
pub(crate) fn bare(length: f64) -> HelixRun {
    HelixRun { length: Length::mm(length), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) }
}

/// A run of `length` easing in over `lead_in` and out over `lead_out`, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eased {
    /// The length along the axis.
    pub(crate) length: f64,
    /// The lead-in at the start.
    pub(crate) lead_in: f64,
    /// The run-out at the end.
    pub(crate) lead_out: f64,
}

/// The run of `eased`.
pub(crate) fn eased(eased: Eased) -> HelixRun {
    HelixRun {
        length: Length::mm(eased.length),
        lead_in: Length::mm(eased.lead_in),
        lead_out: Length::mm(eased.lead_out),
    }
}

/// A thread of a nominal diameter, a pitch and a fit, mm.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Size {
    /// The nominal diameter.
    pub(crate) nominal: f64,
    /// The pitch.
    pub(crate) pitch: f64,
    /// The clearance per side.
    pub(crate) fit: f64,
}

/// The spec of `standard` at `size` on `side`, one start, right-handed.
pub(crate) fn spec(standard: ThreadStandard, size: Size, facing: ThreadSide) -> ThreadSpec {
    ThreadSpec {
        standard,
        nominal: Length::mm(size.nominal),
        pitch: Pitch::Given(Length::mm(size.pitch)),
        side: facing,
        fit: Length::mm(size.fit),
        ..ThreadSpec::default()
    }
}

/// The hand of a thread as the port says it.
pub(crate) fn hand_of(hand: ThreadHand) -> Hand {
    match hand {
        ThreadHand::Right => Hand::Right,
        ThreadHand::Left => Hand::Left,
    }
}

/// The groove of `spec` cut `along`: its section, lead, starts and hand from the standard, its radial relief taking
/// up the clearance the pitch has no room for.
pub(crate) fn thread_ask(spec: &ThreadSpec, along: Along) -> HelicalAsk {
    let geom = spec.geometry();
    HelicalAsk {
        axis: AxisLine { origin: along.from, direction: along.direction },
        radius: Length::mm(along.radius),
        profile: encode_curves(&geom.groove),
        pitch: HelixPitch { lead: geom.lead, starts: spec.starts, hand: hand_of(spec.hand) },
        run: along.run,
        kind: HelixKind::Groove,
        crest_relief: spec.radial_relief(),
    }
}

/// The work of `ask`.
pub(crate) fn helical(ask: HelicalAsk) -> Work {
    Work::Helical(ask)
}

/// The groove of `ask` cut from `lands.from` and landed as `lands.body`, or why it was refused.
pub(crate) fn cut(k: &mut Kernel, lands: Lands, ask: HelicalAsk) -> Result<(), String> {
    k.apply(Ask::on(lands, helical(ask), Intent::RemovesVolumeInside))
        .map(|_| ())
        .map_err(|r| format!("{:?}", r.reason))
}

/// A held body standing where a placement puts it, for the metal it shares with another.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stand {
    /// The body.
    pub(crate) body: u64,
    /// Where it stands.
    pub(crate) place: Placement,
}

/// Two bodies stood side by side.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pair {
    /// One.
    pub(crate) first: Stand,
    /// The other.
    pub(crate) second: Stand,
}

/// HOW MUCH METAL TWO BODIES SHARE where they stand, mm^3: zero when the kernel finds them clear (it tells a clash only
/// past 1e-3 mm^3), and a fault when it could not measure, which is not "clear".
pub(crate) fn shared(k: &Kernel, pair: Pair) -> Result<f64, String> {
    let placed = |stand: Stand, part: u64| PlacedBody {
        body: BodyKey::from_bits(stand.body),
        part: PartKey::from_bits(part),
        place: stand.place,
    };
    let bodies = vec![placed(pair.first, 1), placed(pair.second, 2)];
    match k.ask(&Question::Clashes { bodies }) {
        Answer::Clashes(clashes) => clashes.iter().try_fold(0.0, |sum, clash| match clash.overlap {
            Overlap::Volume { volume } => Ok(sum + volume.mm3),
            Overlap::Unmeasured => Err(String::from("the kernel could not measure the shared metal")),
        }),
        other @ (Answer::FaceAxis(_)
        | Answer::Edges(_)
        | Answer::FaceEdges(_)
        | Answer::BlendChain(_)
        | Answer::EdgeCurvature(_)
        | Answer::BlendRibbon(_)
        | Answer::ChamferLegs(_)
        | Answer::Validity(_)
        | Answer::Volume(_)
        | Answer::Solids(_)
        | Answer::SolidCount(_)
        | Answer::Tolerance(_)
        | Answer::Faces(_)
        | Answer::Kind(_)
        | Answer::Topology(_)
        | Answer::Bounds(_)
        | Answer::BlendKept
        | Answer::Marks(_)
        | Answer::ExportMesh(_)) => Err(format!("a clash question answered {other:?}")),
    }
}

/// A nut screwed about +Z: turned by `turn` and carried along the axis by `base` plus the travel of that turn at
/// `lead` (the only motion a helix allows).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Screw {
    /// The turn.
    pub(crate) turn: Angle,
    /// The rise of a whole turn; zero turns it in place.
    pub(crate) lead: f64,
    /// Where it stands along the axis before turning.
    pub(crate) base: f64,
}

/// The placement of `screw`.
pub(crate) fn screwed(screw: Screw) -> Placement {
    let axis = AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z };
    let travel = screw.base + screw.lead * screw.turn.to_radians() / TAU;
    Placement::about_line(axis, screw.turn).then(Placement::shift(Vec3 { x: 0.0, y: 0.0, z: travel }))
}

/// The triangles of `body` at `deflection`, as an export asks them.
pub(crate) fn export_mesh(k: &Kernel, body: u64, deflection: f64) -> Built<NameId> {
    let question = Question::ExportMesh { body: BodyKey::from_bits(body), deflection: Length::mm(deflection) };
    match k.ask(&question) {
        Answer::ExportMesh(built) => built,
        other @ (Answer::Clashes(_)
        | Answer::FaceAxis(_)
        | Answer::Edges(_)
        | Answer::FaceEdges(_)
        | Answer::BlendChain(_)
        | Answer::EdgeCurvature(_)
        | Answer::BlendRibbon(_)
        | Answer::ChamferLegs(_)
        | Answer::Validity(_)
        | Answer::Volume(_)
        | Answer::Solids(_)
        | Answer::SolidCount(_)
        | Answer::Tolerance(_)
        | Answer::Faces(_)
        | Answer::Kind(_)
        | Answer::Topology(_)
        | Answer::Bounds(_)
        | Answer::BlendKept
        | Answer::Marks(_)) => panic!("an export mesh question answered {other:?}"),
    }
}

/// The least and the largest distance from the Z axis the vertices of a slice reach.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reach {
    /// The least.
    pub(crate) least: f64,
    /// The largest.
    pub(crate) most: f64,
}

/// A slice across the Z axis: its middle height and half its thickness.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Slice {
    /// The middle height.
    pub(crate) at: f64,
    /// Half the thickness.
    pub(crate) half: f64,
}

/// The radii the vertices of `built` reach within `slice`; `None` for a slice with no vertex.
pub(crate) fn reach(built: &Built<NameId>, slice: Slice) -> Option<Reach> {
    let radii: Vec<f64> = built
        .mesh()
        .vertices()
        .iter()
        .filter(|v| (v.z - slice.at).abs() < slice.half)
        .map(|v| v.x.hypot(v.y))
        .collect();
    let least = radii.iter().copied().fold(f64::INFINITY, f64::min);
    let most = radii.iter().copied().fold(0.0, f64::max);
    (!radii.is_empty()).then_some(Reach { least, most })
}

/// The radii the section of `built` by the level plane at height `at` reaches: the corners of the triangles of its
/// cap, which lie on its outline. A round face of a ring, laid by the mesher as long strips, has no vertex between its
/// two ends, so a slice of the vertices across its middle finds none.
pub(crate) fn section_reach(built: &Built<NameId>, at: f64) -> Option<Reach> {
    let plane = Plane { origin: Point3 { x: 0.0, y: 0.0, z: at }, normal: Unit3::Z };
    let radii: Vec<f64> =
        built.mesh().section(plane).triangles.iter().flat_map(|t| t.corners).map(|v| v.x.hypot(v.y)).collect();
    let least = radii.iter().copied().fold(f64::INFINITY, f64::min);
    let most = radii.iter().copied().fold(0.0, f64::max);
    (!radii.is_empty()).then_some(Reach { least, most })
}

/// A number measured and the number it should be.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Off {
    pub(crate) got: f64,
    pub(crate) want: f64,
}

impl Off {
    /// The share of the number measured off the one it should be, in per cent.
    pub(crate) fn percent(self) -> f64 {
        (self.got - self.want) / self.want * 100.0
    }
}

/// The wire of the loop of the curves `outer` less the loops of `holes`, every edge positional.
pub(crate) fn wire(outer: &[Curve], holes: &[Vec<Curve>]) -> ProfileWire {
    let contour = |curves: &[Curve]| {
        let edges = curves.iter().map(|curve| TaggedEdge { curve: curve.clone(), tag: 0_u32 }).collect();
        Contour::new(edges).expect("a closed loop")
    };
    let holes: Vec<Contour<u32>> = holes.iter().map(|hole| contour(hole)).collect();
    encode(&contour(outer), &holes, &|_| EdgeRole::Positional)
}

/// A prism of `profile`, `height` high, met with its body as `combine` says.
pub(crate) fn prism(profile: ProfileWire, height: f64, combine: Combine) -> Work {
    let reach = PrismReach::Span(ToolSpan { start: Length::mm(0.0), length: Length::mm(height), ends: ToolEnds::Kept });
    let profiles = Profiles { plane: Frame3::WORLD, regions: vec![profile] };
    Work::Prism(PrismAsk { profiles, reach, combine })
}

/// A whole circle of `radius` about `centre`.
pub(crate) fn circle(centre: Point2, radius: f64) -> Curve {
    Curve::Round(qymcad_curve2::Arc2 { centre, radius, start: Angle::radians(0.0), sweep: qymcad_curve2::Sweep::Whole })
}

/// The four sides of the square of `side` from `at`, counter-clockwise.
pub(crate) fn square(at: Point2, side: f64) -> Vec<Curve> {
    let corners = [
        at,
        Point2 { x: at.x + side, y: at.y },
        Point2 { x: at.x + side, y: at.y + side },
        Point2 { x: at.x, y: at.y + side },
    ];
    (0..4).map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] })).collect()
}

/// The same loop run the other way.
pub(crate) fn backwards(curves: &[Curve]) -> Vec<Curve> {
    curves.iter().rev().map(Curve::reversed).collect()
}

/// The way a loop of a drawing runs.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Way {
    CounterClockwise,
    Clockwise,
}

/// The four sides of the square of `side` from `at`, run the way asked.
pub(crate) fn square_run(at: Point2, side: f64, way: Way) -> Vec<Curve> {
    match way {
        Way::CounterClockwise => square(at, side),
        Way::Clockwise => backwards(&square(at, side)),
    }
}

/// The sides of a drawn mesh one triangle only stands on, its corners told apart by where they stand.
pub(crate) fn open_sides(mesh: &Mesh) -> usize {
    let places: Vec<_> =
        mesh.vertices().iter().map(|p| [p.x, p.y, p.z].map(|c| ((c * 1e5).round() + 0.0).to_bits())).collect();
    let mut sides = BTreeMap::new();
    for triangle in mesh.triangles() {
        let corners = triangle.corners.map(|corner| places[usize::try_from(corner.get()).expect("a corner")]);
        for k in 0..3 {
            let mut side = [corners[k], corners[(k + 1) % 3]];
            side.sort_unstable();
            if side[0] != side[1] {
                *sides.entry(side).or_insert(0_usize) += 1;
            }
        }
    }
    sides.values().filter(|&&count| count == 1).count()
}
