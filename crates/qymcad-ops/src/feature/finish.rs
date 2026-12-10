//! The behaviour of the kinds that change a body in place: fillet, chamfer, shell, draft, hole, thread, auger, push and
//! remove a face, thicken.
//!
//! Spans kept from the tool rows: a fillet radius 0.05 to 1000 mm, a radius at a vertex from 0 (a point) to 1000 mm; a
//! chamfer setback 0.05 to 1000 mm and its angle inside 0 to 90 deg; a shell wall and a plate 0.1 to 1000 mm; a draft
//! within 60 deg either way; a hole and its recess 0.1 mm to [`LONGEST`]; a thread of 0.5 to 1000 mm nominal, 0 to 5 mm
//! of fit, crest and root roundings up to 100 mm, a custom profile of 5 to 170 deg; an auger flight 0.5 to 2000 mm
//! across, a pitch of 0.1 to 1000 mm, a flight 0.1 to 100 mm thick, edges rounded up to 50 mm; up to
//! [`Limits::MAX_HELIX_STARTS`] starts.

use qymcad_curve2::thread::{CustomProfile, Pitch, ThreadSpec, ThreadStandard};
use qymcad_doc::{
    AugerFeature, ByStandard, ChamferCorner, ChamferFeature, ChamferSize, DraftFeature, EdgeSlot, FeatureField,
    FilletBy, FilletCorner, FilletFeature, FilletLegs, FilletPartial, FilletSection, HelixRun, HoleFeature, HolePlace,
    HoleShape, PointSlot, PushFaceFeature, Refusal, RemoveFaceFeature, ShellFeature, ShellSide, ThickenFeature,
    ThreadFeature, ThreadPitch, VertexSlot,
};
use qymcad_kernel_port::Intent;
use qymcad_math::{Angle, Length};
use qymcad_phrase::{Arg, Measure, Phrase, Precision, key};
use qymcad_value::{Limits, ZeroRule};

use super::table::{
    Declared, LONGEST, Number, Read, Span, Takes, angle, count, declared, listed, number, offset, point_or, ratio,
    share, size,
};
use super::{FeatureBehaviour, Trial};

/// A fillet radius.
const FILLET: Span = Span { min: 0.05, max: 1000.0 };

/// A fillet radius at one vertex: the span of the edge, or exactly zero - the rounding brought to a point there, which
/// the kernel takes as a point only at zero itself (`ChFi3d_Builder` compares the end of a section with zero exactly);
/// zero at a corner of a block lands sound (`a_radius_of_zero_at_a_vertex_brings_a_rounding_to_a_point`).
const AT_VERTEX: Span = Span { min: 0.05, max: 1000.0 };

/// Where a radius set along an edge of a fillet stands, a share of the edge's length from its start: strictly inside
/// the edge, a hundredth off either end - nearer, the point is the vertex, which takes a radius of its own.
const ALONG: Span = Span { min: 0.01, max: 0.99 };

/// Where a span of an edge a fillet rounds or a chamfer bevels starts and ends, a share of the edge's length from its
/// start: from the very start of the edge to its very end, so a span may run to a vertex and leave no piece of the edge
/// beside it.
const EDGE_SPAN: Span = Span { min: 0.0, max: 1.0 };

/// The shoulder of a conic section of a fillet: a share of the line from the middle of its chord to the meeting of the
/// tangents, strictly inside it - nought is the chord, one the corner; a hundredth off either end keeps the conic's
/// middle weight within 0.0101 .. 99 (rho / (1 - rho)), which the kernel's section takes.
const RHO: Span = Span { min: 0.01, max: 0.99 };

/// The weight of the tangency of a section continuous in curvature: the kernel lays its second pole 0.15 of the way
/// from where it touches a face to where the tangents meet at the weight 1, and takes that share strictly under 0.5 -
/// 3.2 keeps under it; a tenth lays a section all but square at its faces.
const TANGENCY_WEIGHT: Span = Span { min: 0.1, max: 3.2 };

/// A chamfer setback.
const SETBACK: Span = Span { min: 0.05, max: 1000.0 };

/// How far a corner of a fillet or of a chamfer stands back from its vertex, along each rounding or bevel, from a
/// twentieth of a millimetre: a corner no farther than its radius or its legs reach is refused by the kernel, and one
/// not standing back at all is the corner as the roundings meet or the flat corner of the bevels, which the bar asks
/// without a setback.
const CORNER_SETBACK: Span = Span { min: 0.05, max: 1000.0 };

/// The angle of a chamfer from its reference face: a bevel lies strictly between the two faces.
const BEVEL: Span = Span { min: 0.01, max: 89.99 };

/// The tilt of a chord either way, zero the chord laid evenly: a leg of a chord turned to a right angle with its face
/// is gone, so the tilt stays short of it; past what the faces of an edge allow the kernel refuses in words.
const CHORD_TILT: Span = Span::both_ways(89.0);

/// A shell wall and a thickened plate.
const WALL: Span = Span { min: 0.1, max: 1000.0 };

/// A draft either way. Reported behaviour: a draft of 0 stood green with the body as it was, so zero is refused.
const DRAFT: Span = Span::both_ways(60.0);

/// A hole's diameter and depth, and its recess's.
const BORE: Span = Span { min: 0.1, max: LONGEST };

/// The nominal diameter of a thread.
const NOMINAL: Span = Span { min: 0.5, max: 1000.0 };

/// A pitch chosen by hand. The thread is refused under 0.05 mm, where the groove is too fine to build.
const THREAD_PITCH: Span = Span { min: 0.05, max: 100.0 };

/// What the pitch field of a thread takes: 0 stands for the standard coarse pitch of the size, as the released field
/// took it (`th-pitch-std`, 0 to 100); a pitch of one's own under [`THREAD_PITCH`] is refused by the thread itself.
const THREAD_PITCH_FIELD: Span = Span { min: 0.0, max: THREAD_PITCH.max };

/// The fit clearance per side of a thread.
const FIT: Span = Span { min: 0.0, max: 5.0 };

/// A crest or root rounding set by hand.
const ROUNDING: Span = Span { min: 0.0, max: 100.0 };

/// The flank angle of a custom thread profile.
const FLANKS: Span = Span { min: 5.0, max: 170.0 };

/// The depth of a custom thread profile set by hand.
const PROFILE_DEPTH: Span = Span { min: 0.0, max: 1000.0 };

/// The length a helix runs along its axis.
const RUN: Span = Span { min: 0.1, max: LONGEST };

/// A run-in or a run-out.
const RUN_OUT: Span = Span { min: 0.0, max: LONGEST };

/// The starts of a helix.
const STARTS: Span = Span { min: 1.0, max: 64.0 };

/// The outer diameter of an auger flight.
const FLIGHT_OUTER: Span = Span { min: 0.5, max: 2000.0 };

/// The pitch of an auger.
const AUGER_PITCH: Span = Span { min: 0.1, max: 1000.0 };

/// The thickness of an auger flight.
const FLIGHT: Span = Span { min: 0.1, max: 100.0 };

/// The rounding of the outer edges of an auger flight.
const FLIGHT_EDGE: Span = Span { min: 0.0, max: 50.0 };

/// How far a face is pushed, either way; zero moves nothing.
const PUSH: Span = Span::both_ways(LONGEST);

/// What a field of a fillet takes, as [`FilletFeature`] declares it.
pub(super) fn fillet_takes(field: FeatureField) -> Option<Takes> {
    if field == FeatureField::ChordTilt {
        return Some(angle(CHORD_TILT, ZeroRule::Takes));
    }
    // the second leg of a rounding of two legs spans what its first does
    if field == FeatureField::Radius || field == FeatureField::FilletSecond {
        Some(size(FILLET))
    } else if field == FeatureField::Distance {
        Some(size(CORNER_SETBACK))
    } else if field == FeatureField::Rho {
        Some(ratio(RHO))
    } else if field == FeatureField::TangencyWeight {
        Some(ratio(TANGENCY_WEIGHT))
    } else if let Some(span) = span_takes(field) {
        Some(span)
    } else if matches!(field, FeatureField::OwnRadius(_) | FeatureField::PointRadius(_)) {
        // a radius along an edge is above zero: a rounding brought to a point in the middle of its edge is refused, as
        // the bar refuses it
        Some(size(FILLET))
    } else if matches!(field, FeatureField::PointShare(_)) {
        Some(share(ALONG, ZeroRule::Refused))
    } else {
        matches!(field, FeatureField::VertexRadius(_)).then_some(point_or(AT_VERTEX))
    }
}

/// The numbers of the span of each edge a blend works, a fillet's or a chamfer's: where it starts and ends, and the
/// start and the end of each edge given a span of its own; none for whole edges.
fn span_numbers<'a>(partial: &'a FilletPartial, own: &'a [qymcad_doc::EdgeOwnSpan]) -> Vec<Number<'a>> {
    let FilletPartial::Span { start, end } = partial else { return Vec::new() };
    let mut numbers = vec![
        listed(span_takes, FeatureField::PartStart, key!("f-part-start"), start),
        listed(span_takes, FeatureField::PartEnd, key!("f-part-end"), end),
    ];
    for (index, one) in (0_u32..).zip(own) {
        let slot = EdgeSlot { index };
        numbers.push(listed(span_takes, FeatureField::OwnPartStart(slot), key!("f-part-start-of-edge"), &one.start));
        numbers.push(listed(span_takes, FeatureField::OwnPartEnd(slot), key!("f-part-end-of-edge"), &one.end));
    }
    numbers
}

/// What a field of the span of an edge a blend rounds or bevels takes, the same for a fillet and a chamfer: a span runs
/// from anywhere on its edge to anywhere after, its very ends among them, in per cent as its field shows it; the start
/// before the end is checked where the record enters the kernel (the rebuild's translation). `None` for any other
/// field.
fn span_takes(field: FeatureField) -> Option<Takes> {
    matches!(
        field,
        FeatureField::PartStart | FeatureField::PartEnd | FeatureField::OwnPartStart(_) | FeatureField::OwnPartEnd(_)
    )
    .then_some(share(EDGE_SPAN, ZeroRule::Takes))
}

/// What a field of a chamfer takes whatever its size is given by. The second number has no spec of the kind alone: it
/// is a leg of two distances or the angle of a distance and an angle.
pub(super) fn chamfer_takes(field: FeatureField) -> Option<Takes> {
    if field == FeatureField::Distance {
        Some(size(CORNER_SETBACK))
    } else if let Some(span) = span_takes(field) {
        Some(span)
    } else {
        matches!(field, FeatureField::ChamferDistance | FeatureField::OwnChamferDistance(_)).then_some(size(SETBACK))
    }
}

/// What a field of a shell takes: a wall above zero.
pub(super) fn wall_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Thickness).then_some(size(WALL))
}

/// What a field of a thickened face takes: a plate of a wall's size either way, its sign the side it grows to.
pub(super) fn plate_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Thickness).then_some(size(Span::both_ways(WALL.max)))
}

/// What a field of a draft takes.
pub(super) fn draft_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Angle).then_some(angle(DRAFT, ZeroRule::Refused))
}

/// What a field of a hole takes, a recess included.
pub(super) fn hole_takes(field: FeatureField) -> Option<Takes> {
    if matches!(
        field,
        FeatureField::Diameter | FeatureField::HoleDepth | FeatureField::SecondDiameter | FeatureField::SecondDepth
    ) {
        Some(size(BORE))
    } else {
        matches!(field, FeatureField::ShiftU | FeatureField::ShiftV).then_some(offset(Span::both_ways(LONGEST)))
    }
}

/// What a field of a thread takes, its helix run included.
pub(super) fn thread_takes(field: FeatureField) -> Option<Takes> {
    let own = [
        Declared { field: FeatureField::Nominal, takes: size(NOMINAL) },
        Declared { field: FeatureField::Pitch, takes: offset(THREAD_PITCH_FIELD) },
        Declared { field: FeatureField::Fit, takes: offset(FIT) },
        Declared { field: FeatureField::CrestRadius, takes: offset(ROUNDING) },
        Declared { field: FeatureField::RootRadius, takes: offset(ROUNDING) },
        Declared { field: FeatureField::ProfileAngle, takes: angle(FLANKS, ZeroRule::Refused) },
        Declared { field: FeatureField::ThreadDepth, takes: size(PROFILE_DEPTH) },
        Declared { field: FeatureField::Starts, takes: count(STARTS) },
    ];
    declared(&own, field).or_else(|| run_takes(field))
}

/// What a field of an auger takes, its helix run included.
pub(super) fn auger_takes(field: FeatureField) -> Option<Takes> {
    let own = [
        Declared { field: FeatureField::Pitch, takes: size(AUGER_PITCH) },
        Declared { field: FeatureField::OuterDiameter, takes: size(FLIGHT_OUTER) },
        Declared { field: FeatureField::FlightThickness, takes: size(FLIGHT) },
        Declared { field: FeatureField::EdgeRadius, takes: offset(FLIGHT_EDGE) },
        Declared { field: FeatureField::Starts, takes: count(STARTS) },
    ];
    declared(&own, field).or_else(|| run_takes(field))
}

/// What a field of a face pushed takes.
pub(super) fn push_takes(field: FeatureField) -> Option<Takes> {
    (field == FeatureField::Distance).then_some(size(PUSH))
}

/// What a field of a helix run takes.
fn run_takes(field: FeatureField) -> Option<Takes> {
    if field == FeatureField::Length {
        Some(size(RUN))
    } else {
        matches!(field, FeatureField::LeadIn | FeatureField::LeadOut).then_some(offset(RUN_OUT))
    }
}

/// The number of the legs of a fillet: the second leg of two, or the tilt of its chord; none for equal legs, or where
/// its way of size reads no such number (a full round).
fn leg_number(fillet: &FilletFeature) -> Option<Number<'_>> {
    match &fillet.legs {
        FilletLegs::Two { second, .. } if fillet.by != FilletBy::FullRound => {
            Some(listed(fillet_takes, FeatureField::FilletSecond, key!("f-fillet-second-leg"), second))
        }
        FilletLegs::Tilted { tilt, .. } if fillet.by == FilletBy::Chord => {
            Some(listed(fillet_takes, FeatureField::ChordTilt, key!("f-chord-tilt"), tilt))
        }
        FilletLegs::Equal | FilletLegs::Two { .. } | FilletLegs::Tilted { .. } => None,
    }
}

impl FeatureBehaviour for FilletFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        // a full round has no radius of its own to list: the kernel finds the one its faces hold
        let mut numbers = Vec::new();
        if self.by != FilletBy::FullRound {
            numbers.push(listed(fillet_takes, FeatureField::Radius, key!("f-radius"), &self.radius));
        }
        numbers.extend(leg_number(self));
        for (index, vertex) in (0_u32..).zip(&self.at_vertices) {
            numbers.push(listed(
                fillet_takes,
                FeatureField::VertexRadius(VertexSlot { index }),
                key!("f-radius-at-vertex"),
                &vertex.radius,
            ));
        }
        if let FilletCorner::Setback { distance } = &self.corner {
            numbers.push(listed(fillet_takes, FeatureField::Distance, key!("f-corner-setback"), distance));
        }
        if let FilletSection::Conic { rho } = &self.section {
            numbers.push(listed(fillet_takes, FeatureField::Rho, key!("f-rho"), rho));
        }
        if let FilletSection::CurvatureContinuous = &self.section {
            numbers.push(listed(fillet_takes, FeatureField::TangencyWeight, key!("f-tangency-weight"), &self.tangency));
        }
        numbers.extend(span_numbers(&self.partial, &self.edge_spans));
        for (index, own) in (0_u32..).zip(&self.edge_radii) {
            numbers.push(listed(
                fillet_takes,
                FeatureField::OwnRadius(EdgeSlot { index }),
                key!("f-radius-of-edge"),
                &own.radius,
            ));
        }
        for (index, point) in (0_u32..).zip(&self.along) {
            let slot = PointSlot { index };
            numbers.push(listed(fillet_takes, FeatureField::PointShare(slot), key!("f-share-at-point"), &point.share));
            numbers.push(listed(
                fillet_takes,
                FeatureField::PointRadius(slot),
                key!("f-radius-at-point"),
                &point.radius,
            ));
        }
        numbers
    }

    /// A radius the edges and their faces take is the body's: a fillet bigger than its edge allows is refused by the
    /// trial.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for ChamferFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        let mut numbers = match &self.size {
            ChamferSize::Symmetric { distance } => {
                vec![listed(chamfer_takes, FeatureField::ChamferDistance, key!("f-leg"), distance)]
            }
            ChamferSize::TwoDistances { first, second } => vec![
                listed(chamfer_takes, FeatureField::ChamferDistance, key!("f-leg"), first),
                number(FeatureField::ChamferSecond, key!("cmd-leg2"), size(SETBACK), second),
            ],
            ChamferSize::DistanceAngle { distance, angle: bevel } => vec![
                listed(chamfer_takes, FeatureField::ChamferDistance, key!("f-leg"), distance),
                number(FeatureField::ChamferSecond, key!("cmd-angle-deg"), angle(BEVEL, ZeroRule::Refused), bevel),
            ],
        };
        if let ChamferCorner::Blend { setback } = &self.corner {
            numbers.push(listed(chamfer_takes, FeatureField::Distance, key!("f-corner-setback"), setback));
        }
        for (index, own) in (0_u32..).zip(&self.edge_sizes) {
            let slot = EdgeSlot { index };
            let first = FeatureField::OwnChamferDistance(slot);
            let second = FeatureField::OwnChamferSecond(slot);
            match &own.size {
                ChamferSize::Symmetric { distance } => {
                    numbers.push(listed(chamfer_takes, first, key!("f-leg-of-set"), distance));
                }
                ChamferSize::TwoDistances { first: leg, second: leg2 } => {
                    numbers.push(listed(chamfer_takes, first, key!("f-leg-of-set"), leg));
                    numbers.push(number(second, key!("f-second-leg-of-set"), size(SETBACK), leg2));
                }
                ChamferSize::DistanceAngle { distance, angle: bevel } => {
                    numbers.push(listed(chamfer_takes, first, key!("f-leg-of-set"), distance));
                    numbers.push(number(second, key!("f-angle-of-set"), angle(BEVEL, ZeroRule::Refused), bevel));
                }
            }
        }
        numbers.extend(span_numbers(&self.partial, &self.edge_spans));
        numbers
    }

    /// A setback the faces take is the body's.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for ShellFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(wall_takes, FeatureField::Thickness, key!("f-thickness"), &self.thickness)]
    }

    /// A wall the body takes is its geometry's: a wall as thick as the part, or past a curved face's radius.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    /// An inward shell takes the inside of the body out; a wall laid outward or across the faces changes the volume
    /// either way.
    fn intent(&self) -> Option<Intent> {
        Some(match self.side {
            ShellSide::Inward => Intent::RemovesVolumeInside,
            ShellSide::Outward | ShellSide::Centred => Intent::ChangesFaces,
        })
    }
}

impl FeatureBehaviour for DraftFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(draft_takes, FeatureField::Angle, key!("f-angle"), &self.angle)]
    }

    /// Whether the faces tilt about their neutral face is the body's.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for HoleFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        let mut numbers = vec![
            listed(hole_takes, FeatureField::Diameter, key!("f-diameter"), &self.diameter),
            listed(hole_takes, FeatureField::HoleDepth, key!("f-depth"), &self.depth),
        ];
        if let HolePlace::Face { shift, .. } = &self.place {
            numbers.push(listed(hole_takes, FeatureField::ShiftU, key!("f-hole-u"), &shift.u));
            numbers.push(listed(hole_takes, FeatureField::ShiftV, key!("f-hole-v"), &shift.v));
        }
        match &self.shape {
            HoleShape::Simple => {}
            HoleShape::Counterbore { diameter, depth } | HoleShape::Countersink { diameter, depth } => {
                numbers.push(listed(hole_takes, FeatureField::SecondDiameter, key!("f-recess-d"), diameter));
                numbers.push(listed(hole_takes, FeatureField::SecondDepth, key!("f-recess-depth"), depth));
            }
        }
        numbers
    }

    /// A counterbore or a countersink whose recess is not wider than the hole has no step to cut, and the kernel
    /// drilled a plain hole for it. Reported behaviour: a hole of 14 with the recess left at 12 came out a plain hole
    /// of 14, the node green and still called a counterbore.
    ///
    /// A hole at the points of a sketch with no lone point drills nothing: it is refused before it is laid, not left to
    /// turn red at the rebuild.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        if let HolePlace::SketchPoints { sketch, .. } = &self.place
            && read.view.sketch(*sketch).is_some_and(|held| held.lone_points().next().is_none())
        {
            return Some(read.refuse(Phrase::new(key!("rebuild-no-lone-points"))));
        }
        let recess = read.get(FeatureField::SecondDiameter)?;
        let hole = read.get(FeatureField::Diameter)?;
        (recess <= hole).then(|| {
            read.refuse_at(
                FeatureField::SecondDiameter,
                Phrase::new(key!("hole-recess-not-wider"))
                    .with("recess", length_arg(recess))
                    .with("hole", length_arg(hole)),
            )
        })
    }

    /// A hole wider than its face, or shifted off it, is the body's to say (#302, #314).
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    /// A hole takes the volume inside its drill out: one that cuts nothing (shifted off its face) is refused by the
    /// door that builds it.
    fn intent(&self) -> Option<Intent> {
        Some(Intent::RemovesVolumeInside)
    }
}

impl FeatureBehaviour for ThreadFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        let size_of = &self.size;
        let mut numbers = vec![listed(thread_takes, FeatureField::Nominal, key!("th-nominal-d"), &size_of.nominal)];
        if let ThreadPitch::Given(pitch) = &size_of.pitch {
            numbers.push(listed(thread_takes, FeatureField::Pitch, key!("th-pitch"), pitch));
        }
        numbers.push(listed(thread_takes, FeatureField::Fit, key!("th-fit-clearance"), &size_of.fit));
        if let ByStandard::Given(crest) = &size_of.crest_radius {
            numbers.push(listed(thread_takes, FeatureField::CrestRadius, key!("th-crest-fillet"), crest));
        }
        if let ByStandard::Given(root) = &size_of.root_radius {
            numbers.push(listed(thread_takes, FeatureField::RootRadius, key!("th-root-fillet"), root));
        }
        numbers.push(listed(
            thread_takes,
            FeatureField::ProfileAngle,
            key!("th-profile-angle"),
            &size_of.profile_angle,
        ));
        if let ByStandard::Given(depth) = &size_of.depth {
            numbers.push(listed(thread_takes, FeatureField::ThreadDepth, key!("th-depth"), depth));
        }
        numbers.push(listed(thread_takes, FeatureField::Starts, key!("th-starts"), &size_of.starts));
        numbers.extend(run_numbers(&self.run));
        numbers
    }

    /// What refuses a thread before the kernel is asked, from its own numbers: the pitch cut too fine to build, more
    /// turns than are built and named (both at the pitch), run-outs longer than the thread. The size against the face
    /// it is cut on is the geometry's. A clearance the pitch has no room for and a groove wider than the pitch at its
    /// depth are built, as the released program built them: the clearance capped and the rest taken radially, the
    /// flanks meeting short of the depth; the tool says both on its plate.
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        let spec = thread_spec(self, read)?;
        let geometry = spec.geometry();
        // the pitch sets the depth, the fineness and the turns: both refusals stand at it, as the released verdict put
        // them (`trial_refusal`: everything but the length and the size at "pitch"); a pitch of the standard, with no
        // field of its own, is refused at the thread as a whole
        if geometry.pitch.mm < THREAD_PITCH.min {
            let words = Phrase::new(key!("thread-pitch-too-small")).with("pitch", length_arg(geometry.pitch.mm));
            return Some(read.refuse_at(FeatureField::Pitch, words));
        }
        let length = read.get(FeatureField::Length)?;
        let turns = length / geometry.lead.mm.max(THREAD_PITCH.min);
        if turns > f64::from(Limits::MAX_THREAD_TURNS) {
            return Some(
                read.refuse_at(
                    FeatureField::Pitch,
                    Phrase::new(key!("thread-too-many-turns"))
                        .with("turns", Arg::Number(Measure { value: turns, precision: Precision::Whole }))
                        .with("limit", Arg::count(Limits::MAX_THREAD_TURNS)),
                ),
            );
        }
        run_outs_fit(read)
    }

    /// A thread not of its face's size, or longer than its face, is the body's to say.
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    /// A thread cuts a groove: one that cuts nothing is refused by the door that builds it.
    fn intent(&self) -> Option<Intent> {
        Some(Intent::RemovesVolumeInside)
    }
}

impl FeatureBehaviour for AugerFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        let size_of = &self.size;
        let mut numbers = vec![
            listed(auger_takes, FeatureField::Pitch, key!("th-pitch"), &size_of.pitch),
            listed(auger_takes, FeatureField::OuterDiameter, key!("th-outer-d"), &size_of.outer_diameter),
            listed(auger_takes, FeatureField::FlightThickness, key!("th-flight-thickness"), &size_of.flight_thickness),
            listed(auger_takes, FeatureField::EdgeRadius, key!("th-edge-fillet"), &size_of.edge_radius),
            listed(auger_takes, FeatureField::Starts, key!("th-starts"), &size_of.starts),
        ];
        numbers.extend(run_numbers(&self.run));
        numbers
    }

    /// The flights of neighbouring turns stand a pitch apart: a flight as thick as the pitch fills the gap and makes a
    /// tube. The outer diameter against the shaft is the geometry's (the shaft is read from the rim).
    fn relation(&self, read: &Read<'_>) -> Option<Refusal> {
        let pitch = read.get(FeatureField::Pitch)?;
        let thickness = read.get(FeatureField::FlightThickness)?;
        if thickness >= pitch {
            return Some(
                read.refuse_at(
                    FeatureField::FlightThickness,
                    Phrase::new(key!("auger-flight-not-under-pitch"))
                        .with("thickness", length_arg(thickness))
                        .with("pitch", length_arg(pitch)),
                ),
            );
        }
        run_outs_fit(read)
    }

    /// A flight whose outer diameter is not above the shaft it is welded on is the body's to say (#303).
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::AddsVolume)
    }
}

impl FeatureBehaviour for PushFaceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(push_takes, FeatureField::Distance, key!("f-offset2"), &self.distance)]
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for RemoveFaceFeature {
    fn numbers(&self) -> Vec<Number<'_>> {
        Vec::new()
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::ChangesFaces)
    }
}

impl FeatureBehaviour for ThickenFeature {
    /// A plate's thickness either way, never zero: its sign is the side it grows to.
    fn numbers(&self) -> Vec<Number<'_>> {
        vec![listed(plate_takes, FeatureField::Thickness, key!("f-thickness"), &self.thickness)]
    }

    /// A plate that grows into the body on the side asked, or does not build, is the body's to say (#301).
    fn trial(&self, _read: &Read<'_>) -> Trial {
        Trial::AsksGeometry
    }

    fn intent(&self) -> Option<Intent> {
        Some(Intent::AddsVolume)
    }
}

/// The numbers of a helix run.
fn run_numbers(run: &HelixRun) -> Vec<Number<'_>> {
    vec![
        listed(run_takes, FeatureField::Length, key!("th-length"), &run.length),
        listed(run_takes, FeatureField::LeadIn, key!("th-lead-in"), &run.lead_in),
        listed(run_takes, FeatureField::LeadOut, key!("th-lead-out"), &run.lead_out),
    ]
}

/// The run-in and the run-out together fit the length they fade over.
fn run_outs_fit(read: &Read<'_>) -> Option<Refusal> {
    let length = read.get(FeatureField::Length)?;
    let ends = read.get(FeatureField::LeadIn)? + read.get(FeatureField::LeadOut)?;
    (ends > length).then(|| {
        read.refuse_at(
            FeatureField::LeadOut,
            Phrase::new(key!("helix-run-outs-past-length"))
                .with("ends", length_arg(ends))
                .with("length", length_arg(length)),
        )
    })
}

/// The thread a node's numbers describe, by the standard's own tables.
fn thread_spec(thread: &ThreadFeature, read: &Read<'_>) -> Option<ThreadSpec> {
    let size_of = &thread.size;
    let given = |by: &ByStandard, field: FeatureField| match by {
        ByStandard::Standard => None,
        ByStandard::Given(_) => read.get(field).map(Length::mm),
    };
    let starts = read.get(FeatureField::Starts)?;
    Some(ThreadSpec {
        standard: size_of.standard,
        nominal: Length::mm(read.get(FeatureField::Nominal)?),
        pitch: match size_of.pitch {
            ThreadPitch::Standard => Pitch::Standard,
            ThreadPitch::Given(_) => Pitch::Given(Length::mm(read.get(FeatureField::Pitch)?)),
        },
        starts: qymcad_value::count_of(starts, starts_range())?,
        hand: size_of.hand,
        side: size_of.side,
        fit: Length::mm(read.get(FeatureField::Fit)?),
        crest_radius: given(&size_of.crest_radius, FeatureField::CrestRadius),
        root_radius: given(&size_of.root_radius, FeatureField::RootRadius),
        custom: CustomProfile {
            depth: match size_of.standard {
                ThreadStandard::Custom => given(&size_of.depth, FeatureField::ThreadDepth),
                ThreadStandard::MetricIso
                | ThreadStandard::TrapezoidalTr
                | ThreadStandard::Acme
                | ThreadStandard::RoundRd
                | ThreadStandard::Buttress => None,
            },
            angle: Angle::degrees(read.get(FeatureField::ProfileAngle)?),
        },
    })
}

/// The counts the starts of a helix take, as a whole number.
fn starts_range() -> qymcad_value::CountRange {
    qymcad_value::CountRange { min: 1, max: Limits::MAX_HELIX_STARTS }
}

/// A length as a phrase argument.
fn length_arg(mm: f64) -> Arg {
    Arg::length(mm)
}
