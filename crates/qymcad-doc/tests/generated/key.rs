//! Generated documents written record by record in two different orders, with the same ids: one key and one file,
//! whatever the order; and a document that differs from them in one number has another key.

use proptest::prelude::*;
use qymcad_doc::{
    ComponentKind, ComponentRec, Grounding, History, Id, IdAlloc, Name, ParamRec, Producer, Value, Visibility, to_file,
};

use crate::strategies::{Branch, Draft, change, config, draft, empty_history, param_name, tree};

/// The records of a generated document: parameters and a tree of components.
#[derive(Clone, Debug)]
struct Records {
    drafts: Vec<Draft>,
    tree: Vec<Branch>,
    /// The order the parameters are written in.
    params_order: Vec<usize>,
    /// The order the components are written in, each after its parent.
    tree_order: Vec<usize>,
}

fn records() -> impl Strategy<Value = Records> {
    (proptest::collection::vec(draft(6), 0..6), tree())
        .prop_flat_map(|parts| {
            let params = Just((0..parts.0.len()).collect::<Vec<usize>>()).prop_shuffle();
            let components = Just((0..parts.1.len()).collect::<Vec<usize>>()).prop_shuffle();
            (Just(parts.0), Just(parts.1), params, components)
        })
        .prop_map(|parts| {
            let tree = parts.1;
            let mut tree_order = parts.3;
            tree_order.sort_by_key(|k| depth(&tree, *k));
            Records { drafts: parts.0, tree, params_order: parts.2, tree_order }
        })
}

/// How deep a component of a generated tree stands below the root.
fn depth(tree: &[Branch], k: usize) -> usize {
    let mut depth = 1;
    let mut at = tree[k].parent;
    while at > 0 {
        depth += 1;
        at = tree[at - 1].parent;
    }
    depth
}

/// The id of the record at a place: past the root, parameters first, then components.
fn id_at<T>(place: usize) -> Id<T> {
    IdAlloc::past(u64::try_from(place).unwrap() + 2, None).fresh()
}

/// Whether a component of the tree holds others.
fn holds_others(tree: &[Branch], k: usize) -> bool {
    tree.iter().any(|branch| branch.parent == k + 1)
}

/// The orders records are written in: of the parameters, and of the components.
struct Orders<'a> {
    params: &'a [usize],
    tree: &'a [usize],
}

/// The records written in the orders `orders` say.
fn written(records: &Records, orders: &Orders<'_>) -> History {
    let mut history = empty_history();
    let params = records.drafts.len();
    change(&mut history, |edit| {
        for k in orders.params {
            let rec = ParamRec {
                id: id_at(*k),
                name: param_name(*k),
                value: Value::formula(records.drafts[*k].formula()),
                comment: String::new(),
            };
            edit.params().insert(rec)?;
        }
        let root = edit.view().as_view().root();
        for k in orders.tree {
            let branch = &records.tree[*k];
            let parent = if branch.parent == 0 { root } else { id_at(params + branch.parent - 1) };
            let kind = if holds_others(&records.tree, *k) { ComponentKind::Assembly } else { ComponentKind::Part };
            edit.components().insert(ComponentRec {
                id: id_at(params + k),
                name: Name::Given(format!("c{k}")),
                kind,
                parent: Some(parent),
                order: branch.order,
                placement: branch.placement,
                visibility: Visibility::Shown,
                grounding: Grounding::Free,
                context_hidden: qymcad_doc::HiddenInContext::default(),
            })?;
        }
        Ok(())
    })
    .unwrap();
    history
}

proptest! {
    #![proptest_config(config(128))]

    #[test]
    fn the_same_records_written_in_any_order_have_one_key_and_one_file(records in records()) {
        let plain: Vec<usize> = (0..records.drafts.len()).collect();
        let mut by_depth: Vec<usize> = (0..records.tree.len()).collect();
        by_depth.sort_by_key(|k| depth(&records.tree, *k));
        let first = written(&records, &Orders { params: &plain, tree: &by_depth });
        let second = written(&records, &Orders { params: &records.params_order, tree: &records.tree_order });
        prop_assert!(first.head().doc.audit().is_empty(), "{:?}", first.head().doc.audit());
        prop_assert_eq!(first.head().key, second.head().key);
        prop_assert_eq!(first.head().doc.authored_key(), second.head().key);
        let producer = Producer { build: "generated".to_owned() };
        let file = to_file(&first.head().doc, &producer, first.ids());
        prop_assert_eq!(file, to_file(&second.head().doc, &producer, second.ids()));
    }

    #[test]
    fn a_document_moved_in_one_placement_has_another_key(records in records(), which in any::<prop::sample::Index>()) {
        let plain: Vec<usize> = (0..records.drafts.len()).collect();
        let first = written(&records, &Orders { params: &plain, tree: &records.tree_order });
        let mut moved = records.clone();
        let k = which.index(moved.tree.len());
        moved.tree[k].placement.shift.x += 0.5;
        let second = written(&moved, &Orders { params: &plain, tree: &records.tree_order });
        prop_assert_ne!(first.head().key, second.head().key);
    }
}
