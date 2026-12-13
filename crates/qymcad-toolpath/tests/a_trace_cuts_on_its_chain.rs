//! A TRACE CUTS ON ITS CHAIN: the cutter's centre run on a chain of plane curves - generated open runs of lines and
//! arcs, an open L, an ellipse, a circle - at any depth and step: every point it cuts lies on the chain within the sag
//! of its laying, at a level of the division of the depth, and an open chain is cut from its start to its end once at
//! every level.

use proptest::prelude::*;
use qymcad_curve2::{Bulge, Closure, Contour};
use qymcad_math::{Length, Point2, tol};
use qymcad_toolpath::{Direction, Heights, HeightsSpec, ProfileJob, RunKind, Side, StepDown};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// A chain to trace.
#[derive(Clone, Debug)]
struct Traced {
    chain: Contour<usize>,
}

/// An open run of two to five pieces from (-30, -20) on, each a line or an arc bulging up to a quarter turn.
fn open_run() -> impl Strategy<Value = Traced> {
    prop::collection::vec((5.0..20.0f64, -1.5..1.5f64, -0.4..0.4f64), 2..6).prop_filter_map(
        "a run that is a contour",
        |pieces| {
            let mut at = Point2 { x: -30.0, y: -20.0 };
            let mut vertices = Vec::new();
            for (length, turn, bulge) in pieces {
                vertices.push(Bulge { at, bulge });
                at = Point2 { x: at.x + length * turn.cos(), y: at.y + length * turn.sin() };
            }
            vertices.push(Bulge { at, bulge: 0.0 });
            Contour::of_bulges(&vertices, Closure::Open).ok().map(|chain| Traced { chain })
        },
    )
}

fn traced() -> impl Strategy<Value = Traced> {
    prop_oneof![
        3 => open_run(),
        1 => Just(Traced { chain: kit::open_ell() }),
        1 => Just(Traced { chain: kit::ellipse() }),
        1 => Just(Traced { chain: kit::circle(Point2 { x: 0.0, y: 0.0 }, 12.0) }),
    ]
}

/// Where a chain begins and ends.
#[derive(Clone, Copy, Debug)]
struct Ends {
    start: Point2,
    end: Point2,
}

fn ends_of(chain: &Contour<usize>) -> Ends {
    let edges = chain.edges();
    let start = edges.first().map_or(Point2 { x: 0.0, y: 0.0 }, |edge| edge.curve.at(0.0));
    let end = edges.last().map_or(start, |edge| edge.curve.at(1.0));
    Ends { start, end }
}

/// How deep a trace cuts, and in what steps.
#[derive(Clone, Copy, Debug)]
struct Cut {
    depth: f64,
    step: f64,
}

fn traced_as_it_should(traced: &Traced, cut: Cut) -> Result<(), TestCaseError> {
    let Cut { depth, step } = cut;
    let heights = Heights::new(HeightsSpec { clearance: 10.0, retract: 3.0, top: 0.0, bottom: -depth })
        .map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let step = StepDown::new(Length::mm(step)).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let chains = std::slice::from_ref(&traced.chain);
    let job = ProfileJob { heights, step_down: step, ..kit::job(chains, Side::On, Direction::Climb, kit::direct()) };
    let path = job.toolpath().map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let levels = heights.levels(step).map_err(|refused| TestCaseError::fail(format!("{refused:?}")))?;
    let sag = tol::SAG_MIN.mm + tol::SAG_MAX.mm + tol::SAME_POINT.mm;
    let cuts: Vec<_> = path.drawn(tol::SAG_MAX).into_iter().filter(|run| run.kind == RunKind::Cut).collect();
    for run in &cuts {
        for p in &run.points {
            let off = traced.chain.distance_to(Point2 { x: p.x, y: p.y }).unwrap_or(f64::INFINITY);
            prop_assert!(off <= sag, "a cut {} off its chain at {:?}", off, p);
            prop_assert!(
                levels.iter().any(|z| (p.z - z).abs() <= tol::SAME_POINT.mm),
                "a cut off every level: {:?}",
                p
            );
        }
    }
    if traced.chain.closure() == Closure::Open {
        prop_assert_eq!(cuts.len(), levels.len(), "an open chain not cut once a level");
        let Ends { start, end } = ends_of(&traced.chain);
        for run in &cuts {
            let (Some(first), Some(last)) = (run.points.first(), run.points.last()) else { continue };
            let first = Point2 { x: first.x, y: first.y };
            let last = Point2 { x: last.x, y: last.y };
            prop_assert!(first.distance(start) <= sag, "a course begun off the start of its chain: {:?}", first);
            prop_assert!(last.distance(end) <= sag, "a course ended off the end of its chain: {:?}", last);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn every_cut_of_a_trace_lies_on_its_chain_at_a_level_and_an_open_chain_is_cut_end_to_end_once_a_level(
        traced in traced(),
        depth in 0.1..3.0f64,
        step in 0.1..3.0f64,
    ) {
        traced_as_it_should(&traced, Cut { depth, step })?;
    }
}
