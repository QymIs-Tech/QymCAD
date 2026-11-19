//! A TREE OF ANY DEPTH IS FREED WITHOUT RECURSION: a chain of elements far deeper than a thread's stack could hold one
//! call per level of is dropped on the thread of the check and the check goes on.

use super::XmlNode;

/// How deep the chain is: freed by one nested call per level, 200 000 levels would take well past the 2 MB stack of
/// a thread of the checks.
const DEPTH: usize = 200_000;

/// An element named `name` holding `children`.
fn element(name: &str, children: Vec<XmlNode>) -> XmlNode {
    XmlNode { name: name.to_owned(), attrs: Vec::new(), children, text: String::new(), line: 1 }
}

#[test]
fn a_tree_of_any_depth_is_freed_without_recursion() {
    let mut chain = element("leaf", Vec::new());
    for _ in 0..DEPTH {
        chain = element("object", vec![chain]);
    }
    drop(chain);
    let wide = element("model", (0..DEPTH).map(|_| element("object", Vec::new())).collect());
    assert_eq!(wide.children.len(), DEPTH, "GUARD: the wide tree holds every element");
    drop(wide);
}
