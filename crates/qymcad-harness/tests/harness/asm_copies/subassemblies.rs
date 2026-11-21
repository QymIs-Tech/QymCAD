//! The mirror and the pattern of a sub-assembly: the copies laid, the joints, mates, patterns and connectors they
//! carry, and the plane moved.

use super::{Aim, Driver, Fixture, Point3, TOP, ToolUse, Typed, code, linear, mirrored, start};

/// The block of the fixture built in a part of a sub-assembly, the program back at the root: the sub-assembly.
fn block_in_subassembly(driver: &mut Driver) -> qymcad_doc::Id<qymcad_doc::ComponentRec> {
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::Block.build_in(driver, setup).expect("the block in a sub-assembly");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components()
                .store()
                .iter()
                .find(|c| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some())
                .map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly")
}

/// The assemblies standing in the root and the parts inside each, in the order of the store.
fn assemblies_at_root(driver: &Driver) -> Vec<Vec<qymcad_doc::Id<qymcad_doc::ComponentRec>>> {
    driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let components = doc.components();
            components
                .store()
                .iter()
                .filter(|c| c.kind == qymcad_doc::ComponentKind::Assembly)
                .filter(|c| c.parent.is_some_and(|p| components.get(p).is_some_and(|p| p.parent.is_none())))
                .map(|a| {
                    components
                        .children(a.id)
                        .filter(|c| c.kind == qymcad_doc::ComponentKind::Part)
                        .map(|c| c.id)
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The box of the body the scene draws for the part `part` where it stands.
fn part_box(driver: &mut Driver, part: qymcad_doc::Id<qymcad_doc::ComponentRec>) -> Option<qymcad_math::Span3> {
    let view = driver.view().ok()?;
    view.scene
        .items()
        .iter()
        .filter(|item| item.owner() == part && item.standing() == qymcad_scene::Standing::Own)
        .find_map(qymcad_scene::SceneItem::full_bounds)
}

/// THE MIRROR OF A SUB-ASSEMBLY IS A MIRRORED SUB-ASSEMBLY: the block 40 x 30 x 10 in a part of a sub-assembly, the
/// sub-assembly selected, the mirror taken and the front of the block (y = 0) clicked as the plane: the root holds a
/// second sub-assembly with one part, a mirror of the block standing at y -30 .. 0, as the released mirror of a
/// sub-assembly did. Reported behaviour: sub-assemblies could not be mirrored.
#[test]
fn the_mirror_of_a_subassembly_is_a_mirrored_subassembly() {
    let mut driver = start("asm-mirror-subassembly");
    let sub = block_in_subassembly(&mut driver);
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(tool, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    let done = driver.use_tool(&using);
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let image = groups.get(1).and_then(|parts| parts.first().copied());
    let span = image.and_then(|part| part_box(&mut driver, part));
    driver.quit();
    let stands =
        span.is_some_and(|s| (s.min.y + 30.0).abs() < 1e-3 && s.max.y.abs() < 1e-3 && (s.max.x - 40.0).abs() < 1e-3);
    assert!(
        done.is_ok() && groups.len() == 2 && groups.iter().all(|parts| parts.len() == 1) && stands,
        "{done:?}; the assemblies at the root and their parts: {groups:?}; the image stands at {span:?}"
    );
}

/// A PATTERN OF A SUB-ASSEMBLY LAYS COPIES OF IT: the block 40 x 30 x 10 in a part of a sub-assembly, the sub-assembly
/// selected, the pattern of components taken, 3 copies 45 apart typed: the root holds three sub-assemblies of one part
/// each, the copies' blocks standing 45 and 90 along X - the parts inside a copy go where the copy goes.
#[test]
fn a_pattern_of_a_subassembly_lays_copies_of_it() {
    let mut driver = start("asm-pattern-subassembly");
    let sub = block_in_subassembly(&mut driver);
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    let values = vec![Typed::number(code!("count"), 3.0), Typed::number(code!("pitch"), 45.0)];
    let done = driver.use_tool(&ToolUse::of(tool, Vec::new(), values));
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let mut starts: Vec<f64> = Vec::new();
    for parts in &groups {
        if let Some(span) = parts.first().and_then(|part| part_box(&mut driver, *part)) {
            starts.push(span.min.x);
        }
    }
    driver.quit();
    starts.sort_by(f64::total_cmp);
    // to the thousandth of a millimetre
    let rounded: Vec<f64> = starts.iter().map(|x| (x * 1e3).round() / 1e3).collect();
    let laid = rounded == [0.0, 45.0, 90.0];
    assert!(
        done.is_ok() && groups.len() == 3 && groups.iter().all(|parts| parts.len() == 1) && laid,
        "{done:?}; the assemblies at the root and their parts: {groups:?}; the blocks start at x {starts:?}"
    );
}

/// THE MIRROR OF A SUB-ASSEMBLY CARRIES ITS JOINTS: three blocks joined by two hinges in a sub-assembly, the
/// sub-assembly selected, the mirror taken and the front of the first block (y = 0) clicked as the plane: the image
/// sub-assembly holds three parts and two joints between them, as the mirrored sub-assembly of a pro-CAD program keeps
/// the mates of its source. Reported behaviour: a sub-assembly mirrored came out with its parts and none of its joints.
#[test]
fn the_mirror_of_a_subassembly_carries_its_joints() {
    let mut driver = start("asm-mirror-subassembly-joints");
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::TwoHingesInAssembly.build_in(&mut driver, setup).expect("two hinges in a sub-assembly");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let sub = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components()
                .store()
                .iter()
                .find(|c| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some())
                .map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly");
    let faults = |driver: &Driver| {
        driver.harness().read(|read| read.faults().iter().map(|f| format!("{:?}", f.notice)).collect::<Vec<_>>())
    };
    let faults_before = faults(&driver).unwrap_or_default();
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(tool, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    let done = driver.use_tool(&using);
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let image: Vec<_> = groups.get(1).cloned().unwrap_or_default();
    let joints = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.joints()
                .iter()
                .filter(|joint| {
                    let owner = |c| doc.connector(c).map(|c| c.owner);
                    [joint.first, joint.second].iter().all(|c| owner(*c).is_some_and(|o| image.contains(&o)))
                })
                .count()
        })
        .unwrap_or_default();
    let new_faults: Vec<String> =
        faults(&driver).unwrap_or_default().into_iter().filter(|f| !faults_before.contains(f)).collect();
    driver.quit();
    assert!(
        done.is_ok() && image.len() == 3 && joints == 2 && new_faults.is_empty(),
        "{done:?}; the image holds {} parts and {joints} joints between them; faults new {new_faults:?}",
        image.len()
    );
}

/// THE MIRROR PLANE OF A SUB-ASSEMBLY CHANGED MOVES ALL ITS PARTS: two blocks 40 x 30 x 10 (x 0..40 and 60..100) in a
/// sub-assembly mirrored through the front of the first (y = 0), the mirror reopened by the row of its first node, the
/// top of the first block (z = 10) clicked as the plane and Enter: both image blocks stand over the top, z 10..20, y
/// 0..30, as one mirror of the whole sub-assembly. Reported behaviour: a new plane moved one part of the image alone.
#[test]
fn the_mirror_plane_of_a_subassembly_changed_moves_all_its_parts() {
    let mut driver = start("asm-mirror-subassembly-plane");
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a sub-assembly");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let sub = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            doc.components()
                .store()
                .iter()
                .find(|c| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some())
                .map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(tool, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let image: Vec<_> = assemblies_at_root(&driver).get(1).cloned().unwrap_or_default();
    let node = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let first = image.first().copied()?;
            doc.timeline().in_order().find(|n| n.part == first).map(|n| n.id)
        })
        .flatten()
        .expect("GUARD: the node of the first image part");
    // the node stands in the timeline of its part: the image sub-assembly stepped into, then the part, then its row
    let image_assembly = driver
        .harness()
        .read(|read| image.first().and_then(|part| read.doc().component(*part)).and_then(|part| part.parent))
        .flatten()
        .expect("GUARD: the image sub-assembly");
    driver.open_row(qymcad_doc::AnyId::Component(image_assembly)).expect("the image sub-assembly stepped into");
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Component(image[0])).expect("the first image part stepped into");
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Node(node)).expect("the mirror reopened by its row");
    driver.settle().expect("settled");
    driver.calm_frames();
    let reopened = driver.tool_in_hand();
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top of the first block");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let mut spans = Vec::new();
    for part in &image {
        spans.push(part_box(&mut driver, *part));
    }
    driver.quit();
    let over = |span: &Option<qymcad_math::Span3>| {
        span.is_some_and(|s| (s.min.z - 10.0).abs() < 1e-3 && (s.max.z - 20.0).abs() < 1e-3 && s.min.y.abs() < 1e-3)
    };
    assert!(
        image.len() == 2 && spans.iter().all(over),
        "reopened with {reopened:?}; the image blocks stand at {spans:?}"
    );
}

/// THE MIRROR PLANE OF A PART CHANGED BY ITS ROW: the block 40 x 30 x 10 in an assembly mirrored through its front
/// (y = 0), the mirror reopened by a double click on its row - which steps to the assembly the mirror is changed from -
/// the top of the block (z = 10) clicked as the plane and Enter: the image block stands over the top, z 10..20.
/// Reported behaviour: reopened from inside the image part, the source part was lost and Enter asked for a part, and a
/// click on the block was not taken as the plane.
#[test]
fn the_mirror_plane_of_a_part_changed_by_its_row_moves_the_image() {
    let mut driver = start("asm-mirror-part-plane");
    Fixture::BlockInAssemblyPicked.build(&mut driver).expect("the block in an assembly, picked");
    let using = mirrored(&driver);
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let qymcad_doc::AnyId::Node(node) =
        driver.last_node(Some(qymcad_doc::FeatureCode::MirrorPart)).expect("GUARD: the node of the mirror")
    else {
        panic!("GUARD: the mirror is a node");
    };
    let image =
        driver.harness().read(|read| read.doc().node(node).map(|n| n.part)).flatten().expect("GUARD: the image part");
    driver.open_row(qymcad_doc::AnyId::Node(node)).expect("the mirror reopened by its row");
    driver.settle().expect("settled");
    driver.calm_frames();
    let reopened = driver.tool_in_hand();
    driver.click_aim(&Aim::Face(Point3 { x: 20.0, y: 15.0, z: 10.0 })).expect("the top of the block");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let span = part_box(&mut driver, image);
    driver.quit();
    let over = span.is_some_and(|s| (s.min.z - 10.0).abs() < 1e-3 && (s.max.z - 20.0).abs() < 1e-3);
    assert!(over, "reopened with {reopened:?}; the image block stands at {span:?}");
}

/// THE MIRROR OF A SUB-ASSEMBLY CARRIES ITS MATES: two blocks in a sub-assembly held by a group made with clicks on
/// both, the sub-assembly mirrored through the front of the first block (y = 0): one group stands over the two image
/// parts, as the mirrored sub-assembly of a pro-CAD program keeps the mates of its source. Reported behaviour: the
/// mates of a sub-assembly were left behind by its mirror.
#[test]
fn the_mirror_of_a_subassembly_carries_its_mates() {
    let mut driver = start("asm-mirror-subassembly-mates");
    let setup =
        qymcad_harness::Setup { place: qymcad_harness::Place::Subassembly, parameter: qymcad_harness::Parameter::None };
    Fixture::TwoBlocksInAssembly.build_in(&mut driver, setup).expect("two blocks in a sub-assembly");
    let group = driver.tool("assembly", code!("group")).expect("the group");
    driver.take(&group).expect("the group taken");
    driver.click_aim(&Aim::Face(crate::assembly::FIRST_TOP)).expect("the first block");
    driver.click_aim(&Aim::Face(crate::assembly::SECOND_TOP)).expect("the second block");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let sub = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let sub =
                |c: &&qymcad_doc::ComponentRec| c.kind == qymcad_doc::ComponentKind::Assembly && c.parent.is_some();
            doc.components().store().iter().find(sub).map(|c| c.id)
        })
        .flatten()
        .expect("the sub-assembly");
    let groups_of = |driver: &Driver, parts: &[qymcad_doc::Id<qymcad_doc::ComponentRec>]| {
        driver
            .harness()
            .read(|read| {
                read.doc()
                    .mates()
                    .iter()
                    .filter(|mate| match &mate.kind {
                        qymcad_doc::MateKind::Group { members } => {
                            members.len() == 2 && members.iter().all(|m| parts.contains(m))
                        }
                        qymcad_doc::MateKind::Width(_) | qymcad_doc::MateKind::Tangent(_) => false,
                    })
                    .count()
            })
            .unwrap_or_default()
    };
    let source: Vec<_> = assemblies_at_root(&driver).first().cloned().unwrap_or_default();
    let before = groups_of(&driver, &source);
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(tool, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let image: Vec<_> = assemblies_at_root(&driver).get(1).cloned().unwrap_or_default();
    let carried = groups_of(&driver, &image);
    driver.quit();
    assert_eq!(before, 1, "GUARD: the group of the two blocks, over {source:?}");
    assert_eq!(image.len(), 2, "GUARD: the image parts");
    assert_eq!(carried, 1, "the groups over the image parts");
}

/// THE MIRROR OF A SUB-ASSEMBLY CARRIES ITS PATTERN OF COMPONENTS: the block in a part of a sub-assembly, inside it a
/// pattern of 3 copies 45 apart along X, the sub-assembly mirrored through the front of the block (y = 0): the image
/// sub-assembly holds the image of the block and the 2 copies of a pattern of its own over it, the blocks standing
/// from x 0, 45 and 90 at y -30 .. 0. Reported behaviour: the copies of a pattern inside a sub-assembly were mirrored
/// as parts of their own, or not at all for clones, and no pattern stood in the image.
#[test]
fn the_mirror_of_a_subassembly_carries_its_pattern_of_components() {
    let mut driver = start("asm-mirror-subassembly-pattern");
    let sub = block_in_subassembly(&mut driver);
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
    driver.settle().expect("settled");
    driver.use_tool(&linear(&driver)).expect("the pattern in the sub-assembly");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let tool = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(tool, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let image: Vec<_> = groups.get(1).cloned().unwrap_or_default();
    let image_assembly = driver
        .harness()
        .read(|read| image.first().and_then(|part| read.doc().component(*part)).and_then(|part| part.parent))
        .flatten();
    let patterns = driver
        .harness()
        .read(|read| read.doc().comp_patterns().iter().filter(|p| Some(p.parent) == image_assembly).count())
        .unwrap_or_default();
    let mut starts: Vec<f64> = Vec::new();
    let mut fronts = Vec::new();
    for part in &image {
        if let Some(span) = part_box(&mut driver, *part) {
            starts.push((span.min.x * 1e3).round() / 1e3);
            fronts.push((span.min.y * 1e3).round() / 1e3);
        }
    }
    driver.quit();
    starts.sort_by(f64::total_cmp);
    assert_eq!(patterns, 1, "the patterns over the image of the block, the image parts {image:?}");
    assert_eq!(starts, [0.0, 45.0, 90.0], "where the image blocks start along X");
    assert!(fronts.iter().all(|y| (y + 30.0).abs() < 1e-3), "the image blocks start along Y at {fronts:?}");
}

/// THE MIRROR OF A SUB-ASSEMBLY REFLECTS THE OFFSET AND TURN OF ITS CONNECTORS: the block in a part of a sub-assembly,
/// a connector on its top (centre (20, 15, 10)) shifted 8 along Y and turned 30 deg, the sub-assembly mirrored through
/// the front of the block (y = 0): the connector of the image stands at (20, -23, 10), its zero along (cos 30, -sin 30,
/// 0), its axis up - the reflection of the source's. Reported behaviour: the offset and turn went over as they were,
/// the image's connector standing at y -7 and turned +30.
#[test]
fn the_mirror_of_a_subassembly_reflects_the_offset_and_turn_of_its_connectors() {
    let mut driver = start("asm-mirror-subassembly-connector");
    let sub = block_in_subassembly(&mut driver);
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
    driver.settle().expect("settled");
    let tool = driver.tool("assembly", code!("connector")).expect("the connector");
    driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(qymcad_phrase::key!("j-conn-new"))).expect("taken");
    driver.click_aim(&Aim::Face(TOP)).expect("the top of the block");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("y")), "8").expect("8 along Y");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("turn")), "30").expect("turned 30");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(mirror, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let image: Vec<_> = assemblies_at_root(&driver).get(1).cloned().unwrap_or_default();
    let frame = driver
        .harness()
        .read(|read| {
            let connector = read.doc().connectors().iter().find(|c| image.contains(&c.owner)).map(|c| c.id)?;
            qymcad_ops::DerivedFacts::connector_frame(&read.facts(), connector)
        })
        .flatten();
    driver.quit();
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    let stands = frame.is_some_and(|f| {
        f.origin.distance(Point3 { x: 20.0, y: -23.0, z: 10.0 }) < 1e-6
            && (f.x.get() - qymcad_math::Vec3 { x: cos, y: -sin, z: 0.0 }).length() < 1e-6
            && (f.normal().get() - qymcad_math::Vec3 { x: 0.0, y: 0.0, z: 1.0 }).length() < 1e-6
    });
    assert!(stands, "the connector of the image stands at {frame:?}");
}

/// `span` to the thousandth of a millimetre, -0 written as 0.
fn rounded(span: qymcad_math::Span3) -> qymcad_math::Span3 {
    let mm = |v: f64| (v * 1e3).round() / 1e3 + 0.0;
    let point = |p: Point3| Point3 { x: mm(p.x), y: mm(p.y), z: mm(p.z) };
    qymcad_math::Span3 { min: point(span.min), max: point(span.max) }
}

/// `spans` in the order of their lower corners, X first.
fn in_order(mut spans: Vec<qymcad_math::Span3>) -> Vec<qymcad_math::Span3> {
    spans.sort_by(|a, b| {
        a.min.x.total_cmp(&b.min.x).then(a.min.y.total_cmp(&b.min.y)).then(a.min.z.total_cmp(&b.min.z))
    });
    spans
}

/// The boxes of the bodies of `parts` where they stand, rounded and in order: what two sets of blocks are compared by.
fn boxes_of(driver: &mut Driver, parts: &[qymcad_doc::Id<qymcad_doc::ComponentRec>]) -> Vec<qymcad_math::Span3> {
    in_order(parts.iter().filter_map(|part| part_box(driver, *part)).map(rounded).collect())
}

/// THE MIRROR OF A SUB-ASSEMBLY TURNS ITS PATTERN ABOUT THE IMAGE OF A DATUM AXIS: the block in a part of a
/// sub-assembly, a datum axis laid along its upright edge at (40, 30), inside the sub-assembly a circular pattern of 2
/// over 90 deg about that axis (the copy a quarter turn off, so a copy turned the wrong way stands elsewhere), the
/// sub-assembly mirrored through the front of the block (y = 0): the image part holds a datum axis of its own, the
/// image's pattern turns about it, and the image blocks stand where the source's stand reflected across y = 0.
/// Reported behaviour: the copies of a pattern about a datum axis were lost by the mirror without a word.
#[test]
fn the_mirror_of_a_subassembly_turns_its_pattern_about_the_image_of_a_datum_axis() {
    let mut driver = start("asm-mirror-subassembly-datum-pattern");
    let sub = block_in_subassembly(&mut driver);
    let block = assemblies_at_root(&driver).first().and_then(|parts| parts.first().copied()).expect("GUARD: the block");
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Component(block)).expect("the part of the block stepped into");
    driver.settle().expect("settled");
    let edge = Point3 { x: 40.0, y: 30.0, z: 5.0 };
    let datum = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&datum).expect("taken");
    driver.click_aim(&Aim::Edge(edge)).expect("the upright edge at (40, 30)");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into again");
    driver.settle().expect("settled");
    let tool = driver.tool("assembly", code!("comp-pattern")).expect("the pattern of components");
    let circular = qymcad_tool::ModeIs {
        group: qymcad_tool::ModeKey::new("layout").expect("a key"),
        choice: qymcad_tool::ChoiceKey::new("circular").expect("a key"),
    };
    let values = vec![Typed::number(code!("round-count"), 2.0), Typed::number(code!("angle"), 90.0)];
    // the datum of the part is clicked above the block, where it runs alone: on the edge the edge is met first
    let above = Point3 { z: 25.0, ..edge };
    let picks = vec![Aim::Face(TOP), Aim::DatumAxis(above)];
    let using = ToolUse { modes: vec![circular], ..ToolUse::of(tool, picks, values) };
    driver.use_tool(&using).expect("the pattern about the datum axis");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    let about_datum = |driver: &Driver| {
        driver
            .harness()
            .read(|read| {
                read.doc()
                    .comp_patterns()
                    .iter()
                    .filter(|p| {
                        matches!(
                            p.layout,
                            qymcad_doc::CompPatternLayout::Circular { axis: qymcad_doc::CompPatternAxis::Datum(_), .. }
                        )
                    })
                    .count()
            })
            .unwrap_or_default()
    };
    assert_eq!(about_datum(&driver), 1, "GUARD: the pattern turns about the datum axis");
    driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
    let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
    let using = ToolUse::of(mirror, vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 })], Vec::new());
    driver.use_tool(&using).expect("mirrored");
    driver.settle().expect("settled");
    let groups = assemblies_at_root(&driver);
    let source: Vec<_> = groups.first().cloned().unwrap_or_default();
    let image: Vec<_> = groups.get(1).cloned().unwrap_or_default();
    let image_axes = driver
        .harness()
        .read(|read| {
            read.doc()
                .timeline()
                .in_order()
                .filter(|n| matches!(n.kind, qymcad_doc::FeatureKind::Axis(_)) && image.contains(&n.part))
                .count()
        })
        .unwrap_or_default();
    let patterns_about_datum = about_datum(&driver);
    let source_boxes = boxes_of(&mut driver, &source);
    let image_boxes = boxes_of(&mut driver, &image);
    driver.quit();
    // the source's blocks reflected across y = 0: y from -max to -min
    let across = |s: &qymcad_math::Span3| {
        rounded(qymcad_math::Span3 { min: Point3 { y: -s.max.y, ..s.min }, max: Point3 { y: -s.min.y, ..s.max } })
    };
    let reflected = in_order(source_boxes.iter().map(across).collect());
    assert_eq!(source_boxes.len(), 2, "GUARD: the block and its copy, {source_boxes:?}");
    assert_eq!(image_axes, 1, "the datum axes on the image parts {image:?}");
    assert_eq!(patterns_about_datum, 2, "the patterns about a datum axis, the source's and the image's");
    assert_eq!(image_boxes, reflected, "the image blocks against the source's {source_boxes:?} reflected");
}

/// What a connector of the table stands on: an edge or a vertex clicked at a point of the block, or the origin of the
/// block's part, clicked by its row.
#[derive(Clone, Copy, Debug)]
enum OnAnchor {
    /// The edge nearest the point.
    Edge(Point3),
    /// The vertex at the point.
    Vertex(Point3),
    /// The origin of the part.
    Origin,
}

/// A connector of the table: what it stands on, and the words a fault names it by.
struct AnchorCase {
    name: &'static str,
    on: OnAnchor,
}

/// A connector made for a case of the table, by the name it was given; `None` when none was made.
struct MadeOn<'c> {
    anchor: &'c AnchorCase,
    name: Option<qymcad_doc::Name>,
}

/// A mirror of the table: the face of the block clicked as its plane, that plane, and the words a fault names it by.
struct MirrorCase {
    name: &'static str,
    face: Point3,
    plane: qymcad_math::Plane,
}

/// A connector made on `on` of the block `block`, in the sub-assembly stepped into: shifted 5 along its X and 8 along
/// its Y and turned 30 deg, typed at once.
fn connector_on(driver: &mut Driver, block: qymcad_doc::Id<qymcad_doc::ComponentRec>, on: OnAnchor) {
    let aim = match on {
        OnAnchor::Edge(at) => Aim::Edge(at),
        OnAnchor::Vertex(at) => Aim::Vertex(at),
        OnAnchor::Origin => {
            Aim::Named(driver.row_words(qymcad_doc::AnyId::Component(block)).expect("the row of the block"))
        }
    };
    let tool = driver.tool("assembly", code!("connector")).expect("the connector");
    driver.take_by_panel(&tool, &qymcad_phrase::MessageKey::Builtin(qymcad_phrase::key!("j-conn-new"))).expect("taken");
    driver.click_aim(&aim).expect("the anchor clicked");
    driver.settle().expect("settled");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("x")), "5").expect("5 along X");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("y")), "8").expect("8 along Y");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("turn")), "30").expect("turned 30");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
}

/// A connector of the document: its name, the component it stands on and its frame in the world.
struct SeenConnector {
    name: qymcad_doc::Name,
    owner: qymcad_doc::Id<qymcad_doc::ComponentRec>,
    frame: Option<qymcad_math::Frame3>,
}

/// Every connector of the document, where the last rebuild and solve put it.
fn connectors_seen(driver: &Driver) -> Vec<SeenConnector> {
    driver
        .harness()
        .read(|read| {
            let facts = read.facts();
            read.doc()
                .connectors()
                .iter()
                .map(|c| SeenConnector {
                    name: c.name.clone(),
                    owner: c.owner,
                    frame: qymcad_ops::DerivedFacts::connector_frame(&facts, c.id),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `frame` reflected through `plane` and turned over: its origin and its zero reflected, its secondary axis across the
/// zero, so its main axis is the reflection of the source's - where a connector of a mirrored part stands.
fn reflected_frame(frame: qymcad_math::Frame3, plane: qymcad_math::Plane) -> qymcad_math::Frame3 {
    let n = plane.normal.get();
    let flip = |v: qymcad_math::Unit3| (v.get() - n * (2.0 * v.get().dot(n))).unit().expect("a reflected unit");
    let origin = frame.origin - n * (2.0 * plane.depth(frame.origin));
    qymcad_math::Frame3 { origin, x: flip(frame.x), y: flip(frame.y).reversed() }
}

/// A frame found and the frame it should be.
#[derive(Clone, Copy)]
struct Frames {
    got: qymcad_math::Frame3,
    wanted: qymcad_math::Frame3,
}

/// Whether two frames stand at one place with the same axes, within a millionth.
fn same_frame(frames: Frames) -> bool {
    let Frames { got, wanted } = frames;
    got.origin.distance(wanted.origin) < 1e-6
        && (got.x.get() - wanted.x.get()).length() < 1e-6
        && (got.y.get() - wanted.y.get()).length() < 1e-6
}

/// THE MIRROR OF A SUB-ASSEMBLY REFLECTS CONNECTORS ON EDGES, VERTICES AND THE ORIGIN: the block in a part of a
/// sub-assembly, a connector on each of an edge along X, an edge along Y, the far top corner and the origin of the
/// part, each shifted (5, 8) and turned 30 deg; the sub-assembly mirrored through the front (y = 0) and, again, through
/// the top (z = 10): every connector of the image stands at the reflection of its source's frame - its origin and zero
/// reflected, its main axis the reflected one (the origin's Z across the top turned over by the facing). Reported
/// behaviour: a connector anywhere but on a flat face went over with the offset and turn of the source, standing off
/// the reflection.
#[test]
fn the_mirror_of_a_subassembly_reflects_connectors_on_edges_vertices_and_the_origin() {
    let planes = [
        MirrorCase {
            name: "through the front (y = 0)",
            face: Point3 { x: 20.0, y: 0.0, z: 5.0 },
            plane: qymcad_math::Plane { origin: Point3::ORIGIN, normal: qymcad_math::Unit3::Y },
        },
        MirrorCase {
            name: "through the top (z = 10)",
            face: Point3 { x: 10.0, y: 10.0, z: 10.0 },
            plane: qymcad_math::Plane { origin: Point3 { x: 0.0, y: 0.0, z: 10.0 }, normal: qymcad_math::Unit3::Z },
        },
    ];
    let anchors = [
        AnchorCase { name: "the top edge along X", on: OnAnchor::Edge(Point3 { x: 20.0, y: 30.0, z: 10.0 }) },
        AnchorCase { name: "the top edge along Y", on: OnAnchor::Edge(Point3 { x: 40.0, y: 15.0, z: 10.0 }) },
        AnchorCase { name: "the far top corner", on: OnAnchor::Vertex(Point3 { x: 40.0, y: 30.0, z: 10.0 }) },
        AnchorCase { name: "the origin of the part", on: OnAnchor::Origin },
    ];
    let mut faults: Vec<String> = Vec::new();
    for case in &planes {
        let mut driver = start("asm-mirror-subassembly-anchors");
        let sub = block_in_subassembly(&mut driver);
        let block =
            assemblies_at_root(&driver).first().and_then(|parts| parts.first().copied()).expect("GUARD: the block");
        driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
        driver.settle().expect("settled");
        let mut made = Vec::new();
        for anchor in &anchors {
            let before: Vec<qymcad_doc::Name> = connectors_seen(&driver).into_iter().map(|c| c.name).collect();
            connector_on(&mut driver, block, anchor.on);
            let name = connectors_seen(&driver).into_iter().map(|c| c.name).find(|name| !before.contains(name));
            made.push(MadeOn { anchor, name });
        }
        while driver.finish_open().is_ok() {}
        driver.settle().expect("settled");
        driver.select_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly selected");
        let mirror = driver.tool("assembly", code!("mirror-part")).expect("the mirror");
        let done = driver.use_tool(&ToolUse::of(mirror, vec![Aim::Face(case.face)], Vec::new()));
        driver.settle().expect("settled");
        let image: Vec<_> = assemblies_at_root(&driver).get(1).cloned().unwrap_or_default();
        let seen = connectors_seen(&driver);
        driver.quit();
        if let Err(error) = done {
            faults.push(format!("{}: the mirror: {error}", case.name));
            continue;
        }
        for one in made {
            let Some(name) = one.name else {
                faults.push(format!("{}: no connector made on {}", case.name, one.anchor.name));
                continue;
            };
            let source = seen.iter().find(|c| c.owner == block && c.name == name).and_then(|c| c.frame);
            let copy = seen.iter().find(|c| image.contains(&c.owner) && c.name == name).and_then(|c| c.frame);
            let wanted = source.map(|frame| reflected_frame(frame, case.plane));
            if !copy.is_some_and(|got| wanted.is_some_and(|wanted| same_frame(Frames { got, wanted }))) {
                faults.push(format!("{}, {}: the image at {copy:?}, wanted {wanted:?}", case.name, one.anchor.name));
            }
        }
    }
    assert!(faults.is_empty(), "the connectors of the image: {faults:#?}");
}

/// THE SWITCH "DATUMS" OF AN ASSEMBLY HIDES THE DATUMS OF ITS PARTS AND SHOWS THEM BACK, as "Contours" does their
/// sketches: a datum axis made in the part of the block stands drawn from the sub-assembly; the switch of the path bar
/// pressed, it is not drawn, and no step is made; pressed again, it is drawn. Red before: an assembly had no such switch.
#[test]
fn the_switch_of_the_datums_of_an_assembly_hides_the_datums_of_its_parts_and_shows_them_back() {
    let mut driver = start("asm-datums-switch");
    let sub = block_in_subassembly(&mut driver);
    let block = assemblies_at_root(&driver).first().and_then(|parts| parts.first().copied()).expect("GUARD: the block");
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into");
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Component(block)).expect("the part of the block stepped into");
    driver.settle().expect("settled");
    let datum = driver.tool("part", code!("datum-axis")).expect("the datum axis");
    driver.take(&datum).expect("taken");
    driver.click_aim(&Aim::Edge(Point3 { x: 40.0, y: 30.0, z: 5.0 })).expect("the upright edge at (40, 30)");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    while driver.finish_open().is_ok() {}
    driver.settle().expect("settled");
    driver.open_row(qymcad_doc::AnyId::Component(sub)).expect("the sub-assembly stepped into again");
    driver.settle().expect("settled");
    let drawn = |driver: &mut Driver| driver.view().expect("the view").scene.datums().len();
    let steps = crate::undo_steps(&driver);
    let switch = driver.say(qymcad_phrase::key!("tree-datums-toggle"));
    let mut faults = Vec::new();
    if drawn(&mut driver) != 1 {
        faults.push(format!("at first: {} datums drawn, wanted 1", drawn(&mut driver)));
    }
    driver.press_words(&switch).expect("the switch of the datums");
    driver.settle().expect("settled");
    if drawn(&mut driver) != 0 {
        faults.push(format!("switched off: {} datums drawn, wanted 0", drawn(&mut driver)));
    }
    driver.press_words(&switch).expect("the switch of the datums again");
    driver.settle().expect("settled");
    if drawn(&mut driver) != 1 {
        faults.push(format!("switched on: {} datums drawn, wanted 1", drawn(&mut driver)));
    }
    if crate::undo_steps(&driver) != steps {
        faults.push(format!("the switch made steps: {} -> {}", steps, crate::undo_steps(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}
