//! THE EXCHANGE ROUND TRIP: held bodies written as a STEP or IGES file and read back are the same solids, their names
//! spelled past ASCII and read back as they were; a face coloured in the file lands under the name of that face; a
//! product placed twice reads back as one node carrying its solid and one repeating that node; what is decided before
//! the bridge is asked is decided in words; a body brought in lands clean with nothing said of it, and a stop asked on
//! its way lands nothing; a solid a file holds inside out reads facing out.

use std::path::PathBuf;
use std::sync::Arc;

use qymcad_kernel_port::{
    BodyKey, BooleanAsk, Combine, ExactFormat, ExactTree, ExchangeError, ExchangeSource, ExportNode, ExportTree,
    FaceIndex, ImportAsk, Intent, Joining, LengthUnit, NeverStop, NodeIndex, RefusalReason, Work, WriteFaceColour,
};
use qymcad_math::{Placement, Point3, Relative, Rgb, Vec3};

use super::fixture::{Ask, Asked, Kernel, Within, block_work, near};
use super::kit::landed_nothing;

mod blobs;
mod files;
mod refusals;
mod threads;

/// A tree of one part, `name`, holding body 1.
fn one_part(name: &str) -> ExportTree {
    ExportTree {
        nodes: vec![ExportNode {
            name: name.to_owned(),
            parent: None,
            place: Placement::IDENTITY,
            body: Some(BodyKey::from_bits(1)),
            same_as: None,
            colour: None,
            face_colours: vec![],
        }],
    }
}

/// A session holding the block, and the tree its file read back as.
struct ReadBack {
    /// The session.
    kernel: Kernel,
    /// The tree.
    tree: ExactTree,
}

/// The block written as `format` and read back.
fn round_trip(format: ExactFormat, name: &str) -> ReadBack {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let bytes = k.session().write(&one_part(name), format, LengthUnit::Millimetre).expect("written");
    let tree = k.session().read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, format, &NeverStop).expect("read");
    ReadBack { kernel: k, tree }
}

/// The first solid of `tree` landed as body 5 and its volume.
fn landed_volume(k: &mut Kernel, tree: &ExactTree) -> f64 {
    let shape = tree.solids.first().expect("a solid").shape.clone();
    let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(5, work) }).expect("landed");
    k.volume(5)
}

#[test]
fn a_step_file_written_reads_back_as_the_same_solid_and_name() {
    let ReadBack { kernel: mut k, tree } = round_trip(ExactFormat::Step, "Деталь 1");
    assert_eq!(tree.solids.len(), 1, "one solid written, {} read", tree.solids.len());
    assert!(tree.nodes.iter().any(|n| n.name.as_deref() == Some("Деталь 1")), "the name: {:?}", tree.nodes);
    assert!(
        near(landed_volume(&mut k, &tree), Within { expected: 1000.0, tolerance: 1e-6 }),
        "the solid changed through the file"
    );
}

#[test]
fn an_iges_file_written_reads_back_as_the_same_solid() {
    let ReadBack { kernel: mut k, tree } = round_trip(ExactFormat::Iges, "part");
    assert!(
        near(landed_volume(&mut k, &tree), Within { expected: 1000.0, tolerance: 1e-3 }),
        "the solid changed through the file"
    );
}

#[test]
fn what_is_decided_before_the_bridge_is_said() {
    let mut k = Kernel::new();
    let missing = PathBuf::from("/nowhere/at/all.step");
    let read = k.session().read(&ExchangeSource::File { path: missing.clone() }, ExactFormat::Step, &NeverStop);
    assert_eq!(read, Err(ExchangeError::FileMissing { path: missing }));
    let garbage = ExchangeSource::Bytes { bytes: Arc::from(b"not a file".to_vec()) };
    let read = k.session().read(&garbage, ExactFormat::Step, &NeverStop);
    assert_eq!(read, Err(ExchangeError::NotReadable { format: ExactFormat::Step }));
    let empty = k.session().write(&ExportTree::default(), ExactFormat::Step, LengthUnit::Millimetre);
    assert_eq!(empty, Err(ExchangeError::NothingToWrite));
    let ghost = k.session().write(&one_part("ghost"), ExactFormat::Step, LengthUnit::Millimetre);
    assert_eq!(ghost, Err(ExchangeError::BodyNotHeld { body: BodyKey::from_bits(1) }));
}

#[test]
fn a_face_coloured_in_a_file_lands_under_the_name_of_the_same_face() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let top = k.face(1, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let red = Rgb { r: 200, g: 20, b: 20 };
    let mut tree = one_part("coloured");
    tree.nodes[0].face_colours = vec![WriteFaceColour { face: top, colour: red }];
    let bytes = k.session().write(&tree, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let file = k
        .session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step, &NeverStop)
        .expect("read");
    let coloured: Vec<FaceIndex> =
        file.nodes.iter().flat_map(|n| n.face_colours.iter()).filter(|c| c.colour == red).map(|c| c.face).collect();
    assert_eq!(coloured.len(), 1, "the file gives one face its colour: {:?}", file.nodes);
    let shape = file.solids.first().expect("a solid").shape.clone();
    let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    let landed = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(5, work) }).expect("landed");
    let places: Vec<u32> = landed.read_faces.iter().map(|r| r.face.index).collect();
    assert_eq!(places, (0..6).collect::<Vec<u32>>(), "every face of the read block has its landed name");
    let landed_top = k.face(5, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 5.0, y: 5.0, z: 10.0 });
    let named = landed.read_faces.iter().find(|r| r.face == coloured[0]).map(|r| r.name);
    assert_eq!(named, Some(landed_top), "the coloured place lands as the top face");
    let built = k.apply(Ask::new_body(6, block_work(4.0, Point3::ORIGIN, Combine::NewBody)));
    assert!(built.expect("a block").read_faces.is_empty(), "a body built from nothing has no faces of a file");
}

/// A PRODUCT PLACED TWICE READS BACK AS ITS FIRST NODE AND A REPEAT OF THAT NODE: an assembly holding the block and the
/// same product again 30 along X, written as STEP and read back, has a node repeating another, and the node it names
/// is the one carrying the solid - the reading names the node, as the tree reads it (`ImportNode::repeat_of`).
/// Reported behaviour: the repeat named the place of the solid among the solids, 0, which is the place of the
/// assembly's own node; the import found no solid there, and the second plate of a file never came in.
#[test]
fn a_product_placed_twice_reads_back_as_a_node_and_a_repeat_of_that_node() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let node = |name: &str, parent: Option<NodeIndex>, place: Placement| ExportNode {
        name: name.to_owned(),
        parent,
        place,
        body: None,
        same_as: None,
        colour: None,
        face_colours: vec![],
    };
    let top = Some(NodeIndex { index: 0 });
    let first = ExportNode { body: Some(BodyKey::from_bits(1)), ..node("plate", top, Placement::IDENTITY) };
    let again = ExportNode {
        same_as: Some(NodeIndex { index: 1 }),
        ..node("plate", top, Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 0.0 }))
    };
    let tree = ExportTree { nodes: vec![node("pair", None, Placement::IDENTITY), first, again] };
    let bytes = k.session().write(&tree, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let read = k
        .session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step, &NeverStop)
        .expect("read");
    let repeats: Vec<NodeIndex> = read.nodes.iter().filter_map(|n| n.repeat_of).collect();
    assert_eq!(repeats.len(), 1, "one repeat: {:?}", read.nodes);
    let named = usize::try_from(repeats[0].index).ok().and_then(|i| read.nodes.get(i));
    assert!(named.is_some_and(|n| n.solid.is_some()), "the repeat names the node carrying the solid: {:?}", read.nodes);
}

/// TWO PARTS OF ONE SHAPE KEEP THEIR OWN NAMES AND COLOURS: a block held under two keys, written as two parts called
/// and coloured each its own way, reads back as two solids so called and so coloured.
#[test]
fn two_parts_of_one_shape_are_written_each_under_its_own_name_and_colour() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let again = qymcad_kernel_port::HeldAgain { body: BodyKey::from_bits(2), of: BodyKey::from_bits(1) };
    k.session().hold_again(again).expect("the block held again");
    let part = |name: &str, body: u64, colour: Rgb| {
        let mut node = one_part(name).nodes.remove(0);
        node.parent = Some(NodeIndex { index: 0 });
        node.body = Some(BodyKey::from_bits(body));
        node.colour = Some(colour);
        node
    };
    let (red, blue) = (Rgb { r: 255, g: 0, b: 0 }, Rgb { r: 0, g: 0, b: 255 });
    let top = ExportNode { body: None, ..one_part("pair").nodes.remove(0) };
    let tree = ExportTree { nodes: vec![top, part("left", 1, red), part("right", 2, blue)] };
    let bytes = k.session().write(&tree, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let back = k
        .session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step, &NeverStop)
        .expect("read");
    for (name, colour) in [("left", red), ("right", blue)] {
        let node = back.nodes.iter().find(|n| n.name.as_deref() == Some(name));
        let node = node.unwrap_or_else(|| panic!("no part called {name}: {:?}", back.nodes));
        assert!(node.solid.is_some(), "{name} carries no solid: {:?}", back.nodes);
        assert_eq!(node.colour, Some(colour), "the colour of {name}");
    }
}

/// The three numbers of the colour of the pin of the reference assembly OCCT wrote.
const PIN_NUMBERS: &str = "9.999999991362E-02,0.199999998682,0.899999998185";

/// Every `COLOUR_RGB` of the STEP text `step` given the numbers of the pin (`PIN_NUMBERS`).
fn recoloured(step: &str) -> String {
    const HEAD: &str = "COLOUR_RGB('',";
    let mut out = String::new();
    let mut rest = step;
    while let Some(at) = rest.find(HEAD) {
        let (before, from) = rest.split_at(at + HEAD.len());
        out.push_str(before);
        out.push_str(PIN_NUMBERS);
        rest = from.find(");").map_or("", |end| &from[end..]);
    }
    out.push_str(rest);
    out
}

/// A colour a file stores a hair below a tenth comes in as the released program read it: in single precision, so
/// 0.0999999999 is byte 26 (25.4999 in double), 0.1999999987 is 51 and 0.8999999982 is 230 (229.4999 in double) -
/// the numbers of the reference assembly OCCT wrote (`qymcad-testkit/tests/data/assembly.step`, the pin).
#[test]
fn a_colour_a_hair_below_a_tenth_comes_in_as_released() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let mut tree = one_part("pin");
    tree.nodes[0].colour = Some(Rgb { r: 26, g: 51, b: 230 });
    let bytes = k.session().write(&tree, ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let text = String::from_utf8(bytes).expect("a STEP file is text");
    let step = recoloured(&text);
    assert!(step.contains("0.899999998185"), "the file holds no colour to change: {text}");
    let file =
        k.session().read(&ExchangeSource::Bytes { bytes: Arc::from(step.into_bytes()) }, ExactFormat::Step, &NeverStop);
    let colours: Vec<Rgb> = file.expect("read").nodes.iter().filter_map(|n| n.colour).collect();
    assert_eq!(colours, vec![Rgb { r: 26, g: 51, b: 230 }], "the colour of the pin");
}

/// A BODY BROUGHT IN PASSES THE DOOR CLEAN, OR A STOP CANCELS IT WHOLE: the block read back from its STEP file lands
/// with no note beside it and its volume of 1 000; brought in with a stop asked, the stop is told as it is and nothing
/// lands, the rebuild it breaks off cancelled whole.
#[test]
fn a_body_brought_in_lands_clean_with_nothing_said_and_a_stop_lands_nothing() {
    let ReadBack { kernel: mut k, tree } = round_trip(ExactFormat::Step, "part");
    let shape = tree.solids.first().expect("a solid").shape.clone();
    let brought = |body: u64| {
        let work = Work::LandImport(ImportAsk { shape: shape.clone(), scale: Relative::of(1.0) });
        Ask { intent: Intent::ChangesFaces, ..Ask::new_body(body, work) }
    };
    let landed = k.apply(brought(5)).expect("the block brought in lands");
    assert!(landed.notes.is_empty(), "a clean block brought in was landed with {:?}", landed.notes);
    assert!(near(k.volume(5), Within { expected: 1000.0, tolerance: 1e-6 }), "the block changed at the door");
    let op = k.operation(brought(6));
    let stopped = k.session().apply(&op, &Asked).err().map(|refused| refused.reason);
    assert_eq!(stopped, Some(RefusalReason::Stopped), "a stop on the way of a body brought in");
    assert_eq!(landed_nothing(&mut k, 6), None, "a body brought in with a stop asked landed");
}

/// The STEP text `step` with the first face taken out of the closed shell of its solid: a solid left open.
fn opened_shell(step: &str) -> String {
    const HEAD: &str = "CLOSED_SHELL('',(";
    let Some(at) = step.find(HEAD) else { return step.to_owned() };
    let from = at + HEAD.len();
    let rest = &step[from..];
    let cut = rest.find(',').map_or(0, |comma| comma + 1);
    format!("{}{}", &step[..from], &rest[cut..])
}

/// AN OPEN SOLID WEIGHS NOTHING: the block 10 standing at (5, 5, 5), written to STEP with one face taken out of its
/// closed shell and brought in as it came - its volume is 0, as a sheet's is, not the sum the faces left would give as
/// if they closed it. Reported behaviour: a body brought in open weighed a number that meant nothing, and every check
/// of what an operation took off or added read it.
#[test]
fn an_open_solid_weighs_nothing() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 5.0, y: 5.0, z: 5.0 });
    let bytes = k.session().write(&one_part("open"), ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let opened = opened_shell(&String::from_utf8(bytes).expect("a STEP of text"));
    let read = k.session().read(
        &ExchangeSource::Bytes { bytes: Arc::from(opened.into_bytes()) },
        ExactFormat::Step,
        &NeverStop,
    );
    let shape = read.expect("the open solid read").solids.first().expect("a solid of the open shell").shape.clone();
    let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(5, work) }).expect("the body lands");
    let volume = k.volume(5);
    assert!(volume.abs() < 1e-9, "the open solid weighs {volume} mm^3");
}

/// A BODY BROUGHT IN THAT DOES NOT PASS THE DOOR LANDS AS IT CAME AND IS SAID: the block written to STEP with one face
/// taken out of its closed shell, read back and brought in: the check of the door refuses the open solid, and the
/// body lands as it came with the refusal said beside it - the file is all there is of it.
#[test]
fn a_body_brought_in_that_does_not_pass_the_door_lands_as_it_came_and_is_said() {
    let mut k = Kernel::new();
    k.block(1, 10.0, Point3 { x: 0.0, y: 0.0, z: 0.0 });
    let bytes = k.session().write(&one_part("open"), ExactFormat::Step, LengthUnit::Millimetre).expect("written");
    let opened = opened_shell(&String::from_utf8(bytes).expect("a STEP of text"));
    let read = k.session().read(
        &ExchangeSource::Bytes { bytes: Arc::from(opened.into_bytes()) },
        ExactFormat::Step,
        &NeverStop,
    );
    let tree = read.expect("the open solid read");
    let shape = tree.solids.first().expect("a solid of the open shell").shape.clone();
    let work = Work::LandImport(ImportAsk { shape, scale: Relative::of(1.0) });
    let landed = k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(5, work) }).expect("the body lands");
    let kept = landed.notes.iter().any(|note| {
        matches!(note, qymcad_kernel_port::LandingNote::KeptAsItCame { why } if !matches!(why, RefusalReason::Stopped))
    });
    assert!(kept && !landed.built.faces().is_empty(), "the open solid landed with {:?}", landed.notes);
}

/// A SOLID A FILE HOLDS INSIDE OUT READS FACING OUT, AND A CUT TAKES OFF WHAT IT CUTS: `tests/data/inside_out_block.step`
/// (a block of 10 on the origin whose shell its writer was handed facing in, `tests/data/gen_inside_out_step.cpp`)
/// lands as 1000 mm^3, and a block of 10 cut from its corner at (5, 5, 5) leaves 875. Reported behaviour: such a block
/// stored by the released kernel read as -1000, and a cut of it landed the volume of the union.
#[test]
fn a_solid_a_file_holds_inside_out_reads_facing_out_and_a_cut_takes_off_what_it_cuts() {
    let bytes = include_bytes!("../data/inside_out_block.step").to_vec();
    let mut k = Kernel::new();
    let tree = k
        .session()
        .read(&ExchangeSource::Bytes { bytes: Arc::from(bytes) }, ExactFormat::Step, &NeverStop)
        .expect("read");
    let read = landed_volume(&mut k, &tree);
    k.apply(Ask::new_body(6, block_work(10.0, Point3 { x: 5.0, y: 5.0, z: 5.0 }, Combine::NewBody))).expect("the cube");
    let cut =
        Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(6), joining: Joining::Cut, carry: Placement::IDENTITY });
    k.apply(Ask::on(super::fixture::Lands { body: 7, from: 5 }, cut, Intent::RemovesVolumeInside)).expect("the cut");
    let left = k.volume(7);
    assert!(
        (read - 1000.0).abs() < 1e-6 && (left - 875.0).abs() < 1e-6,
        "the block read {read} mm^3 and cut left {left}, not 1000 and 875"
    );
}
