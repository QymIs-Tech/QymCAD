//! PARALLEL EQUALS SEQUENTIAL, AND A QUESTION NEVER MOVES ITS BODY: STEP and IGES files read on threads side by side
//! read as they do one after the other; IGES read and written on several threads at once reads its three solids every
//! time; bodies that share a sub-shape (the pieces of one split, two solids meeting at one corner) go to one parcel of
//! a wave and bodies built apart to parcels of their own; cuts run in parcels on threads side by side give, byte for
//! byte, what each gives alone, and leave the bodies they cut as they were; every question and every trial leaves the
//! body asked about byte for byte as it was; a trial beside a build on another thread answers as the build; two blends
//! at once give what each gives alone. The process lives through all of it.
//!
//! Held already by `qymcad-occt/tests/contract/memos.rs::the_volume_asked_twice_is_the_same_and_asking_changes_no_byte`
//! (a volume, the faces and the edges asked) and `qymcad-occt/tests/pool.rs` (the pool of the kernel follows the
//! budget a call holds). Every thread of a probe is drawn from a `ThreadBudget`, as every thread of the program is.

use std::sync::Arc;

use qymcad_kernel_port::{
    Answer, BodyKey, BodyOperation, BooleanAsk, BoxReading, Combine, EdgeChoice, ExactFormat, ExactTree,
    ExchangeSource, ExportNode, ExportTree, FaceOn, FilletAsk, FilletRadius, Intent, Joining, KernelRefusal,
    LengthUnit, NameId, NeverStop, Parcel, ParcelAsk, ParcelPlan, PartKey, PieceCount, PiecesTaken, PlacedBody,
    PrimitiveAsk, PrimitiveShape, Question, SolidIndex, SplitAsk, SplitFacesAsk, TakeSolidAsk, Work,
};
use qymcad_math::{Length, Placement, Plane, Point3, Unit3, Vec3};
use qymcad_mesh::Built;
use qymcad_threads::{ThreadCount, ThreadPool};

use super::files::{holding_parts, written};
use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::invariant::Held;
use crate::contract::kit::landed_nothing;

/// A pool for the items of a probe that run at once: one thread an item.
fn side_by_side(items: usize) -> ThreadPool {
    ThreadPool::start(ThreadCount::new(items)).expect("a pool of threads")
}

/// What a reading gives, told by its counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Reading {
    /// The solids.
    solids: usize,
    /// The nodes of the tree.
    nodes: usize,
    /// The triangles of every display mesh.
    triangles: usize,
}

impl Reading {
    /// The counts of `tree`.
    fn of(tree: &ExactTree) -> Reading {
        Reading {
            solids: tree.solids.len(),
            nodes: tree.nodes.len(),
            triangles: tree.solids.iter().map(|s| s.built.mesh().triangles().len()).sum(),
        }
    }
}

/// The bytes of a file of one format.
#[derive(Clone)]
struct FileOf {
    /// The format.
    format: ExactFormat,
    /// The bytes.
    bytes: Arc<[u8]>,
}

/// `file` read on `k`, a session of its own.
fn reading(k: &mut Kernel, file: &FileOf) -> Reading {
    let source = ExchangeSource::Bytes { bytes: Arc::clone(&file.bytes) };
    Reading::of(&k.session().read(&source, file.format).expect("the file reads"))
}

/// The three parts written as STEP and as IGES.
fn both_files(k: &mut Kernel) -> [FileOf; 2] {
    [ExactFormat::Step, ExactFormat::Iges]
        .map(|format| FileOf { format, bytes: Arc::from(written(k, format, LengthUnit::Millimetre)) })
}

/// A file a thread reads, and the sessions it reads it on: one a reading, each beside the document's on the factory
/// of the document, opened before the threads start (a session is sent to a thread, never shared between two).
struct Readings {
    /// The file.
    file: FileOf,
    /// The sessions.
    sessions: Vec<Kernel>,
}

/// STEP AND IGES READ AT ONCE, from threads side by side, give what they give one after the other. Reported
/// behaviour: reopening a STEP and an IGES assembly side by side died with SIGSEGV in 1 run of 25 and once grew to
/// 24 GB, where the first IGES reader was made while another thread made the first STEP one.
#[test]
fn step_and_iges_read_side_by_side_read_as_one_after_the_other() {
    let mut k = holding_parts();
    let files = both_files(&mut k);
    let alone = files.clone().map(|f| reading(&mut k.beside(), &f));
    let items: Vec<Readings> = (0..8)
        .map(|i| Readings { file: files[i % 2].clone(), sessions: (0..5).map(|_| k.beside()).collect() })
        .collect();
    let got = side_by_side(8).budget().map(items, |item| {
        let Readings { file, sessions } = item;
        let read: Vec<Reading> = sessions.into_iter().map(|mut own| reading(&mut own, &file)).collect();
        let want = if file.format == ExactFormat::Step { alone[0] } else { alone[1] };
        let unlike = read.into_iter().filter(|r| *r != want);
        unlike.map(|r| format!("{:?}: {r:?}, alone {want:?}", file.format)).collect::<Vec<String>>()
    });
    let wrong: Vec<String> = got.into_iter().flat_map(|r| r.unwrap_or_else(|f| vec![format!("{f:?}")])).collect();
    assert!(wrong.is_empty(), "readings beside the others gave otherwise:\n{}", wrong.join("\n"));
}

/// What a thread of the IGES probe does beside reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Beside {
    /// Only reads.
    Reads,
    /// Writes a file of its own first.
    Writes,
}

/// A thread of the IGES probe: what it does beside reading, the session it writes its own file on and the session it
/// reads on, both beside the document's on the factory of the document.
struct IgesThread {
    /// What it does beside reading.
    beside: Beside,
    /// The session it writes on.
    writer: Kernel,
    /// The session it reads on.
    reader: Kernel,
}

/// SEVERAL THREADS READ AND WRITE IGES AT ONCE, and the program stays up: the IGES side of OCCT keeps its state in
/// process-wide statics, and an import runs on a worker thread.
#[test]
fn iges_read_and_written_on_several_threads_at_once_reads_its_solids_every_time() {
    let mut k = holding_parts();
    let bytes = written(&mut k, ExactFormat::Iges, LengthUnit::Millimetre);
    let file = FileOf { format: ExactFormat::Iges, bytes: Arc::from(bytes) };
    let items: Vec<IgesThread> = (0..4)
        .map(|i| IgesThread {
            beside: if i % 2 == 1 { Beside::Writes } else { Beside::Reads },
            writer: k.beside(),
            reader: k.beside(),
        })
        .collect();
    let got = side_by_side(4).budget().map(items, |thread| {
        let IgesThread { beside, mut writer, mut reader } = thread;
        if beside == Beside::Writes {
            writer.block(1, 10.0, Point3::ORIGIN);
            let tree = ExportTree {
                nodes: vec![ExportNode {
                    name: "cube".to_owned(),
                    parent: None,
                    place: Placement::IDENTITY,
                    body: Some(BodyKey::from_bits(1)),
                    same_as: None,
                    colour: None,
                    face_colours: vec![],
                }],
            };
            writer.session().write(&tree, ExactFormat::Iges, LengthUnit::Millimetre).expect("a file of its own");
        }
        reading(&mut reader, &file).solids
    });
    let counts: Vec<String> = got.iter().map(|r| format!("{r:?}")).collect();
    assert!(got.iter().all(|r| *r == Ok(3)), "reading at once gave {counts:?}, not three solids each");
}

/// A body built: the block of 10 at the origin, split, the pieces taken; two blocks meeting at one corner united and
/// their solids taken; two blocks apart.
const SPLIT: u64 = 1;
/// The pieces of the split block.
const PIECES: [u64; 2] = [3, 4];
/// The solids of the two blocks meeting at one corner.
const CORNERS: [u64; 2] = [8, 9];
/// Two blocks built apart.
const APART: [u64; 2] = [10, 11];

/// The pieces of a block of 10 split halfway up, taken as bodies `PIECES`.
fn pieces(k: &mut Kernel) {
    k.block(SPLIT, 10.0, Point3::ORIGIN);
    let plane = Plane { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, normal: Unit3::Z };
    let intent = Intent::SplitsInto { pieces: PieceCount::of(2) };
    k.apply(Ask::on(Lands { body: 2, from: SPLIT }, Work::SplitBody(SplitAsk { plane }), intent)).expect("the split");
    taken(k, 2, PIECES);
}

/// The two solids of `from` taken as bodies `into`.
fn taken(k: &mut Kernel, from: u64, into: [u64; 2]) {
    for (index, body) in into.into_iter().enumerate() {
        let solid = SolidIndex { index: u32::try_from(index).expect("a small index") };
        let work = Work::TakeSolid(TakeSolidAsk { solid, pieces: PiecesTaken::AsCarried });
        k.apply(Ask::on(Lands { body, from }, work, Intent::ChangesFaces)).expect("a solid taken");
    }
}

/// The block of 10 at the origin and the block of 10 at (10, 10, 10) united: two solids meeting in the one vertex
/// (10, 10, 10), and no face or edge between them; taken as bodies `CORNERS`.
fn corners(k: &mut Kernel) {
    k.block(5, 10.0, Point3::ORIGIN);
    k.block(6, 10.0, Point3 { x: 10.0, y: 10.0, z: 10.0 });
    let work =
        Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(6), joining: Joining::Add, carry: Placement::IDENTITY });
    k.apply(Ask::on(Lands { body: 7, from: 5 }, work, Intent::AddsVolume)).expect("the union");
    taken(k, 7, CORNERS);
}

/// Two blocks of 10 built apart, as bodies `APART`.
fn apart(k: &mut Kernel) {
    k.block(APART[0], 10.0, Point3 { x: 200.0, y: 0.0, z: 0.0 });
    k.block(APART[1], 10.0, Point3 { x: 300.0, y: 0.0, z: 0.0 });
}

/// The plan of one parcel a body.
fn one_each(bodies: &[u64]) -> ParcelPlan {
    ParcelPlan { parcels: bodies.iter().map(|b| ParcelAsk { bodies: vec![BodyKey::from_bits(*b)] }).collect() }
}

/// Whether one parcel of `parcels` holds every body of `bodies`.
fn together(parcels: &[Parcel], bodies: [u64; 2]) -> bool {
    parcels.iter().any(|p| bodies.iter().all(|b| p.bodies().contains(&BodyKey::from_bits(*b))))
}

/// BODIES THAT SHARE A SUB-SHAPE ARE KEPT ON ONE THREAD: meshing or writing the tolerance of a shared face, edge or
/// vertex on two threads at once rewrites it twice over. Two solids of a union meeting at one corner share its vertex
/// (the check by faces and edges let them go to two threads); two blocks built apart share nothing, and neither do
/// the two pieces of one split, which the split lays apart (no edge of one is an edge of the other), so each goes to
/// a thread of its own. Every body comes back when the parcels are joined.
#[test]
fn bodies_that_share_a_sub_shape_go_to_one_parcel_and_bodies_apart_to_their_own() {
    let mut k = Kernel::new();
    pieces(&mut k);
    corners(&mut k);
    apart(&mut k);
    let asked = [PIECES[0], PIECES[1], CORNERS[0], CORNERS[1], APART[0], APART[1]];
    let parcels = k.session().split(&one_each(&asked));
    let mut wrong: Vec<String> = Vec::new();
    let held: Vec<Vec<BodyKey>> = parcels.iter().map(|p| p.bodies().to_vec()).collect();
    if together(&parcels, PIECES) {
        wrong.push(format!("the two pieces of one split, laid apart, went to one parcel: {held:?}"));
    }
    if !together(&parcels, CORNERS) {
        wrong.push(format!("two solids meeting at one corner went to two parcels: {held:?}"));
    }
    if together(&parcels, APART) {
        wrong.push(format!("two blocks built apart went to one parcel: {held:?}"));
    }
    if parcels.len() != 5 {
        wrong.push(format!("{} parcels, not 5: {held:?}", parcels.len()));
    }
    k.session().join(parcels);
    for body in asked {
        if k.session().mesh(BodyKey::from_bits(body)).is_err() {
            wrong.push(format!("body {body} did not come back from its parcel"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A pin of radius 3 and height 30 whose surface runs through the vertex a body shares with its neighbour (13 along X,
/// 10 along Y, from 5 below): its surface through the vertex makes a boolean raise the tolerance of that vertex, so a
/// cut in place changed both bodies holding it (a pin centred on the corner changed neither). `shift` moves it to
/// the body it is put to. The pin only touches the lower solid along a line, so the cut is asked to change faces, not
/// judged by the volume it removes.
fn pin_cut(source: u64, shift: Vec3) -> Ask {
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(3.0), height: Length::mm(30.0) };
    let at = Vec3 { x: 13.0, y: 10.0, z: -5.0 } + shift;
    let work = Work::Primitive(PrimitiveAsk { shape, placement: Placement::shift(at), combine: Combine::Cut });
    Ask::on(Lands { body: source + 100, from: source }, work, Intent::ChangesFaces)
}

/// The cuts of the probe: each solid of the corner by the pin through its vertex, and one block apart by a pin of its
/// own.
fn cuts() -> [Ask; 3] {
    [
        pin_cut(CORNERS[0], Vec3::ZERO),
        pin_cut(CORNERS[1], Vec3::ZERO),
        pin_cut(APART[0], Vec3 { x: 192.0, y: -5.0, z: 0.0 }),
    ]
}

/// A session holding the corner and the blocks apart.
fn cut_ground() -> Kernel {
    let mut k = Kernel::new();
    corners(&mut k);
    apart(&mut k);
    k
}

/// The work of one parcel of a wave: its session and the operations its nodes run on it.
struct Wave {
    /// The parcel.
    parcel: Parcel,
    /// The operations of its nodes.
    ops: Vec<BodyOperation>,
}

/// A parcel back from its thread, and what its nodes were refused.
struct Done {
    /// The parcel.
    parcel: Parcel,
    /// The refusals.
    refused: Vec<KernelRefusal>,
}

/// TWO CUTS AT ONCE ON BODIES SHARING A VERTEX GIVE WHAT EACH GIVES ALONE: the bodies sharing the vertex go to one
/// parcel and are cut one after the other there, beside a parcel cutting a block apart on another thread; every cut
/// saves the bytes it saves when it is the only work of a session, and no body cut changes under its cut.
#[test]
fn cuts_in_parcels_on_threads_side_by_side_give_what_each_gives_alone() {
    let alone: Vec<Vec<u8>> = cuts()
        .into_iter()
        .map(|op| {
            let mut k = cut_ground();
            let out = op.body;
            k.apply(op).expect("a cut alone");
            let saved = k.session().save_bodies(&[BodyKey::from_bits(out)]).expect("the cut is saved");
            saved.blobs[0].shape.bytes().to_vec()
        })
        .collect();
    let mut k = cut_ground();
    let sources: Vec<u64> = cuts().iter().filter_map(|op| op.source).collect();
    let before = Held::read(&mut k, &sources);
    let ops: Vec<BodyOperation> = cuts().into_iter().map(|op| k.operation(op)).collect();
    let parcels = k.session().split(&one_each(&[CORNERS[0], CORNERS[1], APART[0]]));
    let waves: Vec<Wave> = parcels
        .into_iter()
        .map(|parcel| {
            let mine =
                ops.iter().filter(|op| op.source.is_some_and(|s| parcel.bodies().contains(&s))).cloned().collect();
            Wave { parcel, ops: mine }
        })
        .collect();
    let done = side_by_side(waves.len()).budget().map(waves, |mut wave| {
        let refused = wave.ops.iter().filter_map(|op| wave.parcel.session().apply(op, &NeverStop).err()).collect();
        Done { parcel: wave.parcel, refused }
    });
    let mut wrong: Vec<String> = Vec::new();
    let mut back = Vec::new();
    for item in done {
        match item {
            Ok(Done { parcel, refused }) => {
                wrong.extend(refused.iter().map(|r| format!("a cut in a parcel was refused: {r:?}")));
                back.push(parcel);
            }
            Err(failed) => wrong.push(format!("a parcel failed: {failed:?}")),
        }
    }
    k.session().join(back);
    for (op, want) in cuts().iter().zip(&alone) {
        let saved = k.session().save_bodies(&[BodyKey::from_bits(op.body)]).expect("the cut is saved");
        let got = saved.blobs[0].shape.bytes().to_vec();
        if got != *want {
            wrong.push(format!("the cut of {:?} beside the others differs from the cut alone", op.source));
        }
    }
    if let Some(changed) = before.changed(&mut k) {
        wrong.push(format!("a body cut changed under its cut: {changed}"));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Whether a trial is to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    /// It builds.
    Builds,
    /// It is refused.
    Refused,
}

/// A trial asked of the block, and what it answers.
struct Tried {
    /// What it is.
    what: &'static str,
    /// The operation.
    op: Ask,
    /// What it answers.
    answers: Outcome,
}

/// A plane across X at `x`.
fn across_x(x: f64) -> Plane {
    Plane { origin: Point3 { x, y: 0.0, z: 0.0 }, normal: Unit3::X }
}

/// `work` on block 1, landing as 20.
fn on_first(work: Work, intent: Intent) -> Ask {
    Ask::on(Lands { body: 20, from: 1 }, work, intent)
}

/// A QUESTION OR A TRIAL LEAVES THE BODY IT ASKS ABOUT AS IT WAS, byte for byte, and answers as the operation would:
/// every question of the port asked of a block of 10, and the trials a tool asks before it builds - a plane through
/// the middle cuts the block in two and a plane beside it cuts nothing, a plane through the middle divides faces and
/// one beside it none, blocks that only touch have nothing in common, an overlapping cut removes something.
#[test]
fn a_question_or_a_trial_leaves_the_body_it_asks_about_as_it_was() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3::ORIGIN);
    k.block(2, 10.0, Point3 { x: 10.0, y: 0.0, z: 0.0 });
    k.block(3, 10.0, Point3 { x: 5.0, y: 0.0, z: 0.0 });
    let top_face = k.face(1, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let top = FaceOn { body: BodyKey::from_bits(1), face: top_face };
    let placed = |body: u64| PlacedBody {
        body: BodyKey::from_bits(body),
        part: PartKey::from_bits(body),
        place: Placement::IDENTITY,
    };
    let body = BodyKey::from_bits(1);
    let questions = vec![
        Question::Clashes { bodies: vec![placed(1), placed(3)] },
        Question::FaceAxis { face: top },
        Question::Edges { body },
        Question::FaceEdges { face: top },
        Question::Validity { body },
        Question::Volume { body },
        Question::Solids { body },
        Question::SolidCount { body },
        Question::Faces { body },
        Question::Kind { body },
        Question::Bounds { body, reading: BoxReading::Exact },
        Question::ExportMesh { body, deflection: Length::mm(0.1) },
    ];
    let before = Held::read(&mut k, &[1, 2, 3]);
    let mut wrong: Vec<String> = Vec::new();
    for question in &questions {
        match k.session().ask(question) {
            Ok(Answer::Clashes(clashes)) if clashes.len() != 1 => {
                wrong.push(format!("overlapping blocks of two parts clash {clashes:?}"));
            }
            Ok(_) => {}
            Err(refused) => wrong.push(format!("{question:?} was refused: {refused:?}")),
        }
        if let Some(changed) = before.changed(&mut k) {
            wrong.push(format!("{question:?} moved a body: {changed}"));
        }
    }
    let two = Intent::SplitsInto { pieces: PieceCount::of(2) };
    let tried = [
        Tried {
            what: "a plane through the middle splits the block",
            op: on_first(Work::SplitBody(SplitAsk { plane: across_x(5.0) }), two),
            answers: Outcome::Builds,
        },
        Tried {
            what: "a plane beside the block splits nothing",
            op: on_first(Work::SplitBody(SplitAsk { plane: across_x(50.0) }), two),
            answers: Outcome::Refused,
        },
        Tried {
            what: "a plane through the middle divides faces",
            op: on_first(Work::SplitFaces(SplitFacesAsk { plane: across_x(5.0) }), Intent::ChangesFaces),
            answers: Outcome::Builds,
        },
        Tried {
            what: "a plane beside the block divides none",
            op: on_first(Work::SplitFaces(SplitFacesAsk { plane: across_x(50.0) }), Intent::ChangesFaces),
            answers: Outcome::Refused,
        },
        Tried {
            what: "blocks that only touch have nothing in common",
            op: on_first(
                Work::Boolean(BooleanAsk {
                    tool: BodyKey::from_bits(2),
                    joining: Joining::Intersect,
                    carry: Placement::IDENTITY,
                }),
                Intent::KeepsVolumeInside,
            ),
            answers: Outcome::Refused,
        },
        Tried {
            what: "an overlapping cut removes something",
            op: on_first(
                Work::Boolean(BooleanAsk {
                    tool: BodyKey::from_bits(3),
                    joining: Joining::Cut,
                    carry: Placement::IDENTITY,
                }),
                Intent::RemovesVolumeInside,
            ),
            answers: Outcome::Builds,
        },
    ];
    for t in tried {
        let got = if k.trial(t.op).is_ok() { Outcome::Builds } else { Outcome::Refused };
        if got != t.answers {
            wrong.push(format!("{}: the trial answered {got:?}", t.what));
        }
        if let Some(changed) = before.changed(&mut k) {
            wrong.push(format!("{}: the trial moved a body: {changed}", t.what));
        }
        if let Some(landed) = landed_nothing(&mut k, 20) {
            wrong.push(format!("{}: the trial landed a body: {landed}", t.what));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The top right edge of a block of 10 at the origin rounded R2, landing as body 2.
fn rounding(edge: NameId) -> Ask {
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        radius: FilletRadius::Constant { radius: Length::mm(2.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    Ask::on(Lands { body: 2, from: 1 }, work, Intent::ChangesFaces)
}

/// Which door a thread of the trial probe goes through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    /// The build.
    Builds,
    /// The trial.
    Tries,
}

/// A thread of the trial probe: the door it goes through and the session it goes through it on, beside the
/// document's on the factory of the document.
struct Turn {
    /// The door.
    door: Door,
    /// The session.
    own: Kernel,
}

/// A TRIAL BESIDE A BUILD ANSWERS AS THE BUILD: the preview of a tool asks a trial on a session of its own while the
/// rebuild builds on the document's, on another thread, and both answer the mesh one session gives alone. The
/// question of a released preview beside a rebuild was not waited for and had no answer; here each session is its own
/// lock, so the trial is answered at once and answers the same.
#[test]
fn a_trial_beside_a_build_on_another_thread_answers_as_the_build() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3::ORIGIN);
    let edge = k.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 });
    let blobs = k.session().save_bodies(&[BodyKey::from_bits(1)]).expect("the block is saved");
    let through = |turn: Turn| -> Result<Built<NameId>, KernelRefusal> {
        let Turn { door, mut own } = turn;
        own.session().load_bodies(&blobs)?;
        match door {
            Door::Builds => own.apply(rounding(edge)).map(|l| l.built),
            Door::Tries => own.trial(rounding(edge)).map(|t| t.built),
        }
    };
    let alone = through(Turn { door: Door::Builds, own: k.beside() }).expect("the rounding alone");
    let doors = [Door::Builds, Door::Tries, Door::Builds, Door::Tries];
    let turns: Vec<Turn> = doors.into_iter().map(|door| Turn { door, own: k.beside() }).collect();
    let got = side_by_side(turns.len()).budget().map(turns, through);
    let wrong = got.iter().filter(|r| **r != Ok(Ok(alone.clone()))).count();
    assert_eq!(wrong, 0, "{wrong} of 4 answers beside one another differ from the rounding alone");
}

/// A blend the guard of blends at once builds on a body of its own.
#[derive(Clone, Copy, Debug)]
enum AtOnce {
    /// The top right edge of a block of 10 rounded R2.
    Rounding,
    /// The same edge bevelled 1.
    Bevel,
    /// The foot of a boss R3, 5 high, standing on the top of the block, rounded R1: a rounding on the junction of a
    /// cylinder and a plane.
    Foot,
}

/// The bytes the blend `blend` saves, built on a session of a factory of its own.
fn saved_alone(blend: AtOnce) -> Vec<u8> {
    let mut own = Kernel::new();
    own.block(1, 10.0, Point3::ORIGIN);
    let ask = match blend {
        AtOnce::Rounding => rounding(own.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 })),
        AtOnce::Bevel => {
            let edges = EdgeChoice::Named { edges: vec![own.edge(1, Point3 { x: 10.0, y: 5.0, z: 10.0 })] };
            Ask::on(
                Lands { body: 2, from: 1 },
                crate::contract::cross_shapes::chamfer(edges, 1.0),
                Intent::ChangesFaces,
            )
        }
        AtOnce::Foot => {
            let rod = crate::contract::fixture::Rod { radius: 3.0, height: 5.0 };
            let boss = crate::contract::fixture::rod_at(rod, Point3 { x: 5.0, y: 5.0, z: 10.0 }, Combine::Add);
            own.apply(Ask::on(Lands { body: 3, from: 1 }, boss, Intent::AddsVolume)).expect("the boss");
            let foot = own.edge(3, Point3 { x: 8.0, y: 5.0, z: 10.0 });
            let rounded = crate::contract::cross_shapes::fillet(EdgeChoice::Named { edges: vec![foot] }, 1.0);
            Ask::on(Lands { body: 2, from: 3 }, rounded, Intent::ChangesFaces)
        }
    };
    own.apply(ask).expect("the blend");
    let saved = own.session().save_bodies(&[BodyKey::from_bits(2)]).expect("the blend is saved");
    saved.blobs[0].shape.bytes().to_vec()
}

/// BLENDS AT ONCE GIVE WHAT EACH GIVES ALONE - a guard, not a fault found red: 4 and 16 sessions - past the threads of
/// a machine of the gate, so the kernel's builds of blends overlap - each of a factory of its own so no memory of
/// blends is shared, build the same blend at once and each saves the bytes the blend alone saves; for a rounding and a
/// bevel of a block's edge and a rounding of the foot of a boss on it.
#[test]
fn blends_at_once_on_sessions_of_their_own_give_what_one_gives_alone() {
    for blend in [AtOnce::Rounding, AtOnce::Bevel, AtOnce::Foot] {
        let alone = saved_alone(blend);
        for at_once in [4, 16] {
            let got = side_by_side(at_once).budget().map(vec![blend; at_once], saved_alone);
            let wrong = got.iter().filter(|r| r.as_ref() != Ok(&alone)).count();
            assert_eq!(wrong, 0, "{blend:?}: {wrong} of {at_once} at once differ from the blend alone");
        }
    }
}
