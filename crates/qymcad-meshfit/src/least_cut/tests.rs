//! THE CUT FOUND IS THE LEAST THERE IS: over generated graphs of a few places the border of the sides given is no
//! longer than that of any other choice of sides, every one of them tried.

use proptest::prelude::*;
use qymcad_kernel_port::NeverStop;

use super::{Held, Link, Side, sides};

/// The most places a generated graph has: 256 choices of sides are tried for each.
const PLACES: usize = 8;

/// A graph of a few places.
#[derive(Clone, Debug)]
struct Graph {
    held: Vec<Held>,
    links: Vec<Link>,
}

/// The border between the sides `on`.
fn border(graph: &Graph, on: &[Side]) -> f64 {
    let held = graph.held.iter().zip(on).map(|(held, side)| match side {
        Side::First => held.by_second,
        Side::Second => held.by_first,
    });
    let cut = graph.links.iter().filter(|link| on[link.one] != on[link.other]).map(|link| link.length);
    held.chain(cut).sum()
}

fn graphs() -> impl Strategy<Value = Graph> {
    // lengths of a few whole steps, zero among them: cuts of one length and places held by nobody come up
    let length = || (0_u8..6).prop_map(f64::from);
    let held = (length(), length()).prop_map(|(by_first, by_second)| Held { by_first, by_second });
    let link = (0..PLACES, 0..PLACES, length()).prop_map(|(one, other, length)| Link { one, other, length });
    (prop::collection::vec(held, 1..=PLACES), prop::collection::vec(link, 0..20)).prop_map(|(held, links)| {
        let within = |link: &Link| link.one.max(link.other) < held.len() && link.one != link.other;
        let links = links.into_iter().filter(within).collect();
        Graph { held, links }
    })
}

proptest! {
    #[test]
    fn no_choice_of_sides_has_a_shorter_border(graph in graphs()) {
        let found = sides(&graph.held, &graph.links, &NeverStop).expect("nobody stops it");
        prop_assert_eq!(found.len(), graph.held.len());
        let least = (0..1_usize << graph.held.len())
            .map(|choice| {
                let side = |k: usize| if choice >> k & 1 == 0 { Side::First } else { Side::Second };
                border(&graph, &(0..graph.held.len()).map(side).collect::<Vec<_>>())
            })
            .fold(f64::INFINITY, f64::min);
        prop_assert!(border(&graph, &found) <= least + 1e-9, "a border of {} against {least}", border(&graph, &found));
    }
}
