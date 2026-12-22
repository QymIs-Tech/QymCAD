//! WHAT THE VIEW OF THE MACHINING LAYS, as a check reads it: the bodies of the CAD drawn and the bodies a workbench
//! lays (the copies, the table), each with its box and its mesh, and the table told from the copies.

use qymcad_harness::Driver;

/// What the view lays now: the bodies of the CAD drawn, and the bodies a workbench lays (the copy, the table), each
/// with its box in the world and its mesh.
pub(crate) struct Laid {
    pub(crate) cad: usize,
    pub(crate) laid: Vec<LaidSeen>,
}

/// One body a workbench lays, as the view draws it.
pub(crate) struct LaidSeen {
    pub(crate) whole: qymcad_math::Span3,
    pub(crate) built: std::sync::Arc<qymcad_mesh::Built<qymcad_doc::NameId>>,
}

/// THE BOX OF `item` AS IT IS DRAWN: of every corner of its mesh where it stands. The box the scene keeps is that of
/// its box turned, a little wider for a body tipped over.
fn box_drawn(item: &qymcad_scene::SceneItem) -> qymcad_math::Span3 {
    let world = item.world();
    let corners = item.built().mesh().vertices().iter().map(|corner| world.point(*corner));
    let qymcad_math::Box3::Spanned(drawn) = qymcad_math::Box3::of_points(corners) else {
        panic!("a laid body has a mesh")
    };
    drawn
}

/// What the view lays now.
pub(crate) fn laid(driver: &mut Driver) -> Laid {
    let view = driver.view().expect("the view");
    let items = view.scene.items();
    let laid = items
        .iter()
        .filter(|item| matches!(item.item(), qymcad_doc::ItemRef::Laid(_)))
        .map(|item| LaidSeen { whole: box_drawn(item), built: std::sync::Arc::clone(item.built()) })
        .collect();
    Laid { cad: items.iter().filter(|item| item.body().is_some()).count(), laid }
}

/// The box of the one copy the view lays over its table, as it is drawn now: a preview of a tool in hand included.
pub(crate) fn the_copy(driver: &mut Driver) -> qymcad_math::Span3 {
    let seen = laid(driver);
    copy_and_table(&seen).copy.whole
}

/// The copy and the table of a view that lays one part.
pub(crate) struct OnTable<'a> {
    pub(crate) copy: &'a LaidSeen,
    pub(crate) table: &'a LaidSeen,
}

/// The copy and the table of a view that lays one part: the copy the higher of the two.
pub(crate) fn copy_and_table(seen: &Laid) -> OnTable<'_> {
    let Spread { table, copies } = spread(seen);
    let [copy] = copies.as_slice() else { panic!("one copy and its table are laid: {} laid", seen.laid.len()) };
    OnTable { copy, table }
}

/// The copies laid over the table and the table, the lowest of what a view lays.
pub(crate) struct Spread<'a> {
    pub(crate) table: &'a LaidSeen,
    pub(crate) copies: Vec<&'a LaidSeen>,
}

/// What `seen` lays, the table told from the copies: the lowest of all, its top under the parts.
pub(crate) fn spread(seen: &Laid) -> Spread<'_> {
    let table = seen.laid.iter().min_by(|a, b| a.whole.max.z.total_cmp(&b.whole.max.z)).expect("the table is laid");
    let copies = seen.laid.iter().filter(|one| !std::ptr::eq(*one, table)).collect();
    Spread { table, copies }
}
