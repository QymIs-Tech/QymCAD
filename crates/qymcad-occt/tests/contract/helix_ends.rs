//! A THREAD IN A HOLE IS THE SAME AT EITHER END: an internal thread cut from the rim at one end of a tube and the same
//! thread cut from the rim at the other end take out the same material, and the mesh of each holds the volume of its
//! solid. The run-out at the far end of a blind thread is a relief ring; cut along the axis it ended up inside out.

use std::f64::consts::{PI, TAU};

use qymcad_curve2::thread::{CustomProfile, Hand as ThreadHand, Pitch, ThreadSide, ThreadSpec, ThreadStandard};
use qymcad_curve2::wire::encode_curves;
use qymcad_kernel_port::{
    ChamferAsk, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletRadius, Hand, HelicalAsk, HelixKind, HelixPitch,
    HelixRun, Intent, Junction, Landed, NameId, PrimitiveAsk, PrimitiveShape, RevolveAsk, RevolveTurn, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Length, Placement, Point2, Point3, Span2, Unit3};

use super::fixture::{Ask, Kernel, Lands, on_table, rectangle};

/// The tube: bore radius 17, outer radius 24, 200 long along +Y from the origin.
const TUBE: u64 = 1;
/// The bore radius.
const BORE: f64 = 17.0;
/// The outer radius.
const OUTER: f64 = 24.0;
/// The length.
const LONG: f64 = 200.0;

/// The tube as body [`TUBE`].
fn tube(k: &mut Kernel) {
    let span = Span2 { min: Point2 { x: BORE, y: 0.0 }, max: Point2 { x: OUTER, y: LONG } };
    let work = Work::Revolve(RevolveAsk {
        profiles: on_table(rectangle(span)),
        axis: AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 0.0 }, direction: Unit3::Y },
        turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
        combine: Combine::NewBody,
    });
    k.apply(Ask::new_body(TUBE, work)).expect("the tube");
}

/// A custom internal thread of 40 at a pitch of 5, 3.6 deep at 80 deg with a fit of 0.2: its groove reaches past what
/// the pitch holds and is capped, as a saved document asks it.
fn spec() -> ThreadSpec {
    ThreadSpec {
        standard: ThreadStandard::Custom,
        nominal: Length::mm(40.0),
        pitch: Pitch::Given(Length::mm(5.0)),
        starts: 1,
        hand: ThreadHand::Right,
        side: ThreadSide::Internal,
        fit: Length::mm(0.2),
        crest_radius: None,
        root_radius: None,
        custom: CustomProfile { depth: Some(Length::mm(3.6)), angle: Angle::degrees(80.0) },
    }
}

/// What a thread from one end lands: the volume of its solid and of its mesh.
struct Cut {
    solid: f64,
    mesh: f64,
}

/// The thread cut into the tube from the rim at `from`, running along `direction`, landed as `body`.
fn thread_from(k: &mut Kernel, lands: Lands, from: Point3, direction: Unit3) -> Cut {
    let geom = spec().geometry_in(Some(Length::mm(BORE * 2.0)));
    let work = Work::Helical(HelicalAsk {
        axis: AxisLine { origin: from, direction },
        radius: Length::mm(BORE),
        profile: encode_curves(&geom.groove),
        pitch: HelixPitch { lead: geom.lead, starts: 1, hand: Hand::Right },
        run: HelixRun { length: Length::mm(25.0), lead_in: Length::mm(2.0), lead_out: Length::mm(5.0) },
        kind: HelixKind::Groove,
        crest_relief: spec().radial_relief(),
    });
    let landed: Landed = k.apply(Ask::on(lands, work, Intent::RemovesVolumeInside)).expect("the thread");
    Cut { solid: k.volume(lands.body), mesh: landed.built.mesh().volume() }
}

#[test]
fn an_internal_thread_takes_as_much_from_either_end_and_its_mesh_holds_its_volume() {
    let mut k = Kernel::new();
    tube(&mut k);
    let stock = PI * (OUTER * OUTER - BORE * BORE) * LONG;
    let start = Point3 { x: 0.0, y: 0.0, z: 0.0 };
    let end = Point3 { x: 0.0, y: LONG, z: 0.0 };
    let up = thread_from(&mut k, Lands { body: 2, from: TUBE }, start, Unit3::Y);
    let down = thread_from(&mut k, Lands { body: 3, from: TUBE }, end, Unit3::Y.reversed());
    let both = thread_from(&mut k, Lands { body: 4, from: 3 }, start, Unit3::Y);
    let mut wrong = Vec::new();
    for (end, cut) in [("from the start", &up), ("from the end", &down), ("at both ends", &both)] {
        if cut.solid > stock - 1000.0 {
            wrong.push(format!("{end}: the thread took {:.1} mm^3 of {stock:.1}", stock - cut.solid));
        }
        if (cut.mesh - cut.solid).abs() > 0.005 * cut.solid {
            wrong.push(format!("{end}: the mesh holds {:.1} mm^3, the solid {:.1}", cut.mesh, cut.solid));
        }
    }
    if (up.solid - down.solid).abs() > 1.0 {
        wrong.push(format!("the two ends took {:.1} and {:.1} mm^3", stock - up.solid, stock - down.solid));
    }
    let twice = stock - 2.0 * (stock - up.solid);
    if (both.solid - twice).abs() > 1.0 {
        wrong.push(format!("both ends took {:.1} mm^3, each alone {:.1}", stock - both.solid, stock - up.solid));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A shaft of its stock diameter, 30 long on the origin along +Z, threaded 20 from its lower rim.
#[derive(Clone, Copy)]
struct Shaft {
    /// The standard of the thread.
    standard: ThreadStandard,
    /// The nominal diameter.
    nominal: f64,
    /// The pitch.
    pitch: f64,
    /// The fit.
    fit: f64,
    /// The length of the shaft.
    long: f64,
}

/// The volumes of a shaft before and after its thread.
struct Threaded {
    /// The shaft before the thread.
    stock: f64,
    /// The threaded shaft.
    solid: f64,
    /// The mesh of the threaded shaft.
    mesh: f64,
}

/// The length of the shaft.
const SHAFT_LONG: f64 = 30.0;
/// The body of the threaded shaft.
const THREADED: u64 = 2;

/// `shaft` landed as [`TUBE`] and threaded as [`THREADED`], or why the thread was refused.
fn thread_a_shaft(k: &mut Kernel, shaft: Shaft) -> Result<Threaded, String> {
    thread_a_shaft_after(k, shaft, |_| TUBE)
}

/// `shaft` landed as [`TUBE`], worked on by `before`, which answers the body it left, and that body threaded as
/// [`THREADED`], or why the thread was refused.
fn thread_a_shaft_after(
    k: &mut Kernel,
    shaft: Shaft,
    before: impl FnOnce(&mut Kernel) -> u64,
) -> Result<Threaded, String> {
    let spec = ThreadSpec {
        standard: shaft.standard,
        nominal: Length::mm(shaft.nominal),
        pitch: Pitch::Given(Length::mm(shaft.pitch)),
        starts: 1,
        hand: ThreadHand::Right,
        side: ThreadSide::External,
        fit: Length::mm(shaft.fit),
        crest_radius: None,
        root_radius: None,
        custom: CustomProfile { depth: None, angle: Angle::degrees(60.0) },
    };
    let geom = spec.geometry();
    let radius = 0.5 * geom.stock.mm;
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(radius), height: Length::mm(shaft.long) };
    let work = Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    k.apply(Ask::new_body(TUBE, work)).expect("the shaft");
    let worked = before(k);
    let stock = k.volume(worked);
    let work = Work::Helical(HelicalAsk {
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
        radius: Length::mm(radius),
        profile: encode_curves(&geom.groove),
        pitch: HelixPitch { lead: geom.lead, starts: 1, hand: Hand::Right },
        run: HelixRun { length: Length::mm(20.0), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
        kind: HelixKind::Groove,
        crest_relief: spec.radial_relief(),
    });
    let lands = Lands { body: THREADED, from: worked };
    let landed = k.apply(Ask::on(lands, work, Intent::RemovesVolumeInside)).map_err(|r| format!("refused {r:?}"))?;
    Ok(Threaded { stock, solid: k.volume(THREADED), mesh: landed.built.mesh().volume() })
}

/// The shafts of M12 x 1.75 with a fit of 0.15 in each standard.
fn small_shafts() -> Vec<Shaft> {
    [ThreadStandard::MetricIso, ThreadStandard::TrapezoidalTr, ThreadStandard::Buttress]
        .into_iter()
        .map(|standard| Shaft { standard, nominal: 12.0, pitch: 1.75, fit: 0.15, long: SHAFT_LONG })
        .collect()
}

#[test]
fn a_thread_on_a_small_shaft_lands_whatever_the_rough_volume_reads() {
    // M12 x 1.75 with a fit of 0.15, 20 long from the lower rim of a shaft of its stock diameter, 30 long: OCCT's rough
    // integrator read the threaded shaft at -192 to -661 mm^3 for every standard, its exact volume 2842 to 2945, and the
    // door refused it as empty. The released program built them all.
    let mut wrong = Vec::new();
    for shaft in small_shafts() {
        let standard = shaft.standard;
        let mut k = Kernel::new();
        match thread_a_shaft(&mut k, shaft) {
            Ok(Threaded { stock, solid, mesh }) => {
                if !(solid > 0.0 && solid < stock) || (mesh - solid).abs() > 0.005 * solid {
                    wrong.push(format!(
                        "{standard:?}: the shaft of {stock:.1} mm^3 threaded is {solid:.1}, its mesh {mesh:.1}"
                    ));
                }
            }
            Err(why) => wrong.push(format!("{standard:?}: {why}")),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The rim of the top face of the threaded shaft: the edge whose middle lies on its plane. The edge whose middle is
/// nearest the centre of the top face is not it on a coarse thread: on the buttress M30 x 5 the end of the groove at
/// z 20.17, 11.14 off the axis, stands 14.85 from the centre and the rim 15.00.
fn top_rim(k: &Kernel) -> NameId {
    k.edges(THREADED)
        .into_iter()
        .find(|e| e.junction != Junction::Seam && (e.edge.middle.z - SHAFT_LONG).abs() < 1e-6)
        .map(|e| e.edge.name)
        .expect("the rim of the top face")
}

/// A blend of the plain rim of a threaded shaft.
struct RimBlend {
    /// The name a fault is told under.
    name: &'static str,
    /// The work on the rim.
    work: fn(NameId) -> Work,
}

/// A rounding R1 and a bevel of 1 of the rim.
fn rim_blends() -> [RimBlend; 2] {
    [
        RimBlend {
            name: "a rounding R1",
            work: |edge| {
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    radius: FilletRadius::Constant { radius: Length::mm(1.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
        },
        RimBlend {
            name: "a bevel of 1",
            work: |edge| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(1.0) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            },
        },
    ]
}

#[test]
fn a_blend_of_the_plain_rim_of_a_threaded_shaft_lands() {
    // The blend's check of its result judges a volume above zero and within the box of the body by OCCT's rough
    // integrator, which on a threaded shaft says nothing of the body: measured on 71 roundings and bevels of the plain
    // rim (three standards, M12 x 1.75 at 30 to 33 long, M30 x 3.5 and x 5 at 30 to 80) it read -1285 to +50 109 against
    // an exact 2840 to 53 740, and a rounding R2 moved it by up to +678 while the exact went down by 30. No blend was
    // refused by it: on M12 the source reads below zero and the check stands aside, on M30 both stay far above zero.
    // Each lands taking off no more than a ring of 1 x 1 round the rim, and its mesh holds its solid.
    //
    // On M30 x 5 and x 3.5 with a fit of 0.2 the released program took both on every standard (stand
    // `bench-old/src/bin/rim_blend.rs`, its own crates): the rounding took 20.40 to 21.08 mm^3, the bevel 46.40 to
    // 46.89. This build takes them alike; the refusal of the buttress M30 x 5 (`FilletRadiusTooBig`, `ChamferTooBig`)
    // was the blend of the end of its groove, picked as the edge nearest the centre of the top face (`top_rim`).
    let mut shafts = small_shafts();
    for standard in [ThreadStandard::MetricIso, ThreadStandard::TrapezoidalTr, ThreadStandard::Buttress] {
        for pitch in [5.0, 3.5] {
            shafts.push(Shaft { standard, nominal: 30.0, pitch, fit: 0.2, long: SHAFT_LONG });
        }
    }
    let mut wrong = Vec::new();
    for shaft in shafts {
        for blend in rim_blends() {
            let told = format!("{:?} M{} x {}, {}", shaft.standard, shaft.nominal, shaft.pitch, blend.name);
            let mut k = Kernel::new();
            let threaded = match thread_a_shaft(&mut k, shaft) {
                Ok(threaded) => threaded,
                Err(why) => {
                    wrong.push(format!("{told}: the thread {why}"));
                    continue;
                }
            };
            let rim = top_rim(&k);
            let ring = TAU * 0.5 * shaft.nominal;
            match k.apply(Ask::on(Lands { body: 3, from: THREADED }, (blend.work)(rim), Intent::ChangesFaces)) {
                Ok(landed) => {
                    let solid = k.volume(3);
                    let mesh = landed.built.mesh().volume();
                    let taken = threaded.solid - solid;
                    if !(taken > 0.0 && taken < ring) || (mesh - solid).abs() > 0.005 * solid {
                        wrong.push(format!(
                            "{told}: the shaft of {:.1} mm^3 blended is {solid:.1} (took {taken:.2}, a ring holds \
                             {ring:.2}), its mesh {mesh:.1}",
                            threaded.solid
                        ));
                    }
                }
                Err(refusal) => wrong.push(format!("{told}: refused {:?}", refusal.reason)),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The sleeve an ISO nut is cut in: bore 17.5 across, outer radius 15, 20 long along +Y from the origin.
const SLEEVE: u64 = 10;
/// The nut cut in the sleeve.
const NUT: u64 = 11;

/// AN ISO NUT TAKES THE ROOM OF THE BOLT'S TOOTH IN PROPORTION TO ITS LENGTH, as the released kernel cut it
/// (`an_inner_thread_takes_the_iso_groove`): M20 x 2.5 inside the sleeve's bore of 17.5 with no clearance and no
/// run-out, over 8 and over 4, takes the room of a tooth 3/4 of the pitch wide at the basic minor diameter narrowing to
/// P/8 at the major, summed radius by radius by Pappus, within 2 per cent.
#[test]
fn an_iso_nut_takes_the_room_of_the_bolts_tooth_in_proportion_to_its_length() {
    const STEPS: u32 = 4000;
    let (major, pitch, hole) = (20.0, 2.5, 17.5);
    let minor = major - 1.082_532 * pitch;
    let width = |r: f64| pitch * (0.75 - 0.625 * (r - minor / 2.0) / ((major - minor) / 2.0));
    let step = (major - hole) / 2.0 / f64::from(STEPS);
    let per_pitch: f64 =
        (0..STEPS).map(|i| hole / 2.0 + (f64::from(i) + 0.5) * step).map(|r| width(r).max(0.0) * TAU * r * step).sum();
    let nut = ThreadSpec {
        standard: ThreadStandard::MetricIso,
        nominal: Length::mm(major),
        pitch: Pitch::Standard,
        starts: 1,
        hand: ThreadHand::Right,
        side: ThreadSide::Internal,
        fit: Length::mm(0.0),
        crest_radius: None,
        root_radius: None,
        custom: CustomProfile { depth: None, angle: Angle::degrees(60.0) },
    };
    let geom = nut.geometry_in(Some(Length::mm(hole)));
    let mut wrong = Vec::new();
    for length in [8.0, 4.0] {
        let mut k = Kernel::new();
        let span = Span2 { min: Point2 { x: hole / 2.0, y: 0.0 }, max: Point2 { x: 15.0, y: 20.0 } };
        let work = Work::Revolve(RevolveAsk {
            profiles: on_table(rectangle(span)),
            axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
            turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
            combine: Combine::NewBody,
        });
        k.apply(Ask::new_body(SLEEVE, work)).expect("the sleeve");
        let stock = k.volume(SLEEVE);
        let work = Work::Helical(HelicalAsk {
            axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Y },
            radius: Length::mm(hole / 2.0),
            profile: encode_curves(&geom.groove),
            pitch: HelixPitch { lead: geom.lead, starts: 1, hand: Hand::Right },
            run: HelixRun { length: Length::mm(length), lead_in: Length::mm(0.0), lead_out: Length::mm(0.0) },
            kind: HelixKind::Groove,
            crest_relief: nut.radial_relief(),
        });
        k.apply(Ask::on(Lands { body: NUT, from: SLEEVE }, work, Intent::RemovesVolumeInside)).expect("the nut");
        let took = stock - k.volume(NUT);
        let want = per_pitch * length / pitch;
        if (took - want).abs() > want * 0.02 {
            wrong.push(format!("over {length}: took {took:.1} mm^3, the room of the tooth {want:.1}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The body the bevel of the lower rim lands as, before the thread takes it.
const BEVELLED: u64 = 3;

#[test]
fn a_thread_on_a_shaft_bevelled_at_its_end_lands() {
    // M12 x 1.75 with a fit of 0.15, its shaft bevelled 1 at the lower rim before the thread runs 20 up from it: the
    // thread cuts into the bevel and lands, taking volume and no more than the shaft held.
    let shaft = Shaft { standard: ThreadStandard::MetricIso, nominal: 12.0, pitch: 1.75, fit: 0.15, long: SHAFT_LONG };
    let mut k = Kernel::new();
    let bevel = |k: &mut Kernel| {
        let rim = k
            .edges(TUBE)
            .into_iter()
            .find(|e| e.junction != Junction::Seam && e.edge.middle.z.abs() < 1e-6)
            .map(|e| e.edge.name)
            .expect("the rim of the bottom face");
        let work = Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![rim] },
            size: ChamferSize::Equal { leg: Length::mm(1.0) },
            sets: Vec::new(),
            turned: Vec::new(),
            chain: qymcad_kernel_port::ChainReach::Tangent,
            corner: qymcad_kernel_port::ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: BEVELLED, from: TUBE }, work, Intent::ChangesFaces)).expect("the bevel");
        BEVELLED
    };
    match thread_a_shaft_after(&mut k, shaft, bevel) {
        Ok(Threaded { stock, solid, mesh }) => {
            assert!(solid > 0.0 && solid < stock, "the bevelled shaft of {stock:.1} mm^3 threaded is {solid:.1}");
            assert!((mesh - solid).abs() <= 0.005 * solid, "the mesh holds {mesh:.1}, the solid {solid:.1}");
        }
        Err(why) => panic!("the thread on the bevelled shaft: {why}"),
    }
}
