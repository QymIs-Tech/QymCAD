//! The row of the mirror of a sub-assembly: the sub-assembly and its image under it.

use super::*;

/// THE MIRROR OF A SUB-ASSEMBLY HOLDS THE SUB-ASSEMBLY AND ITS IMAGE as the mirror of a part does: a sub-assembly of
/// the root holding a part, its image an assembly of the root holding the part mirrored as its member; the row of the
/// mirror stands where the sub-assembly stood, the sub-assembly one level in with the glyph of a source, its image
/// beside it. Reported behaviour: a mirrored sub-assembly stood apart from its source.
#[test]
fn the_mirror_of_a_sub_assembly_holds_it_and_its_image_as_the_mirror_of_a_part() {
    let mut start = start();
    let root = start.root;
    let assemblies = run(&mut start.history, &mut |edit| {
        let sub = component(edit, root, auto(NameKind::Assembly))?;
        edit.components().set_kind(sub, ComponentKind::Assembly)?;
        let inner = component(edit, sub, auto(NameKind::Part))?;
        let image = component(edit, root, auto(NameKind::Assembly))?;
        edit.components().set_kind(image, ComponentKind::Assembly)?;
        let member = component(edit, image, auto(NameKind::Part))?;
        let kind =
            FeatureKind::MirrorPart(MirrorPartFeature { source: inner, normal: Unit3::X, of: Some(sub), plane: None });
        let node = held(edit, member, kind)?;
        Ok(MirroredAssembly { node, sub, image })
    });
    let tree = drawn(&start, &Facts::default(), root);
    let at = tree.rows.iter().position(|row| row.id == AnyId::Node(assemblies.node));
    let group: Vec<AnyId> =
        at.map(|at| tree.rows.iter().skip(at).take(3).map(|row| row.id).collect()).unwrap_or_default();
    assert_eq!(
        group,
        [AnyId::Node(assemblies.node), AnyId::Component(assemblies.sub), AnyId::Component(assemblies.image)],
        "the rows {:?}",
        tree.rows.iter().map(|row| row.id).collect::<Vec<_>>()
    );
    let glyph = at.and_then(|at| tree.looks.get(at + 1)).map(|look| look.glyph);
    assert_eq!(glyph, Some(Glyph::Source), "the sub-assembly told as the source");
}

/// A sub-assembly mirrored in a tree: the node of its first member, the sub-assembly and its image.
struct MirroredAssembly {
    node: Id<Node>,
    sub: Id<ComponentRec>,
    image: Id<ComponentRec>,
}
