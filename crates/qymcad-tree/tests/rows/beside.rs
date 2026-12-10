//! The rows beside the rows of records: the base planes and the origin under the Origin, the kept files under the
//! tree.

use super::*;

/// A level worked in and the kept files it lists.
struct Level {
    worked: Id<ComponentRec>,
    wanted: Vec<Id<qymcad_doc::SourceRec>>,
}

/// THE ROWS BESIDE THE ROWS OF RECORDS: under the Origin the three base planes of the component worked in, each asking a
/// sketch on its plane in that component, then the origin point asking nothing; under the tree each kept file the level
/// shows by its name and size, carrying the file a click brings in again - the root every kept file, a part the files
/// read in it, a part beside it none. Reported behaviour: the list of the sources of imports stood in every part.
#[test]
fn the_origin_offers_a_sketch_on_each_base_plane_and_the_kept_files_are_listed() {
    let mut start = start();
    let part = start.part;
    let origin = qymcad_tree::origin_rows(part);
    let asked: Vec<Option<qymcad_ops::OpRequest>> = origin.iter().map(|row| row.asks.clone()).collect();
    let wanted: Vec<Option<qymcad_ops::OpRequest>> = BasePlane::ALL
        .into_iter()
        .map(|base| Some(qymcad_tree::sketch_on_base_plane(part, base)))
        .chain(std::iter::once(None))
        .collect();
    assert_eq!(asked, wanted, "the base planes ask a sketch each in the part, the origin point nothing");
    let words: Vec<String> = origin.iter().map(|row| phrase_line(&row.words)).collect();
    assert_eq!(words, ["plane-xy", "plane-xz", "plane-yz", "tree-origin"], "the words of the rows under the Origin");
    let root = start.root;
    assert!(
        qymcad_tree::source_rows(start.history.head().view(), root).is_none(),
        "a document keeping no file lists none"
    );
    let file = |name: &str, edit: &mut Edit<'_>| {
        let source = qymcad_doc::SourceRec {
            id: edit.new_id(),
            file_name: String::from(name),
            extension: String::from("dxf"),
            bytes: std::sync::Arc::from(vec![0_u8; 2048]),
            side: Vec::new(),
        };
        edit.sources().insert(source).map_err(Refusal::from)
    };
    let kept = run(&mut start.history, &mut |edit| file("plate.dxf", edit));
    let spare = run(&mut start.history, &mut |edit| file("spare.dxf", edit));
    // a drawing of the part's sketch reads the plate; nothing reads the spare file
    let drawing = sketch(&mut start);
    run(&mut start.history, &mut |edit| {
        let held = edit.view().as_view().node(drawing).and_then(|node| qymcad_doc::held_by(&node.kind));
        let Some(AnyId::Sketch(id)) = held else { return Err(Refusal::gone(AnyId::Node(drawing))) };
        edit.sketches()
            .get_mut(id)
            .map(|sketch| sketch.source = Some(kept))
            .ok_or_else(|| Refusal::gone(AnyId::Sketch(id)))
    });
    // the root shows every kept file, the part the file its sketch reads, the lid beside it none
    let levels = [
        Level { worked: root, wanted: vec![kept, spare] },
        Level { worked: start.part, wanted: vec![kept] },
        Level { worked: start.lid, wanted: Vec::new() },
    ];
    for Level { worked, wanted } in levels {
        let listed = qymcad_tree::source_rows(start.history.head().view(), worked);
        let ids: Vec<Id<qymcad_doc::SourceRec>> =
            listed.iter().flat_map(|listed| listed.rows.iter().map(|row| row.source)).collect();
        assert_eq!(ids, wanted, "the kept files listed at {worked:?}");
    }
    let listed = qymcad_tree::source_rows(start.history.head().view(), start.part).expect("the kept file listed");
    assert!(phrase_line(&listed.rows[0].words).contains("plate.dxf"), "the row names the file");
}
