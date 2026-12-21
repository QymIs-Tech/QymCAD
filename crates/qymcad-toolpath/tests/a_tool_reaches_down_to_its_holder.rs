//! THE WHOLE TOOL AND HOW DEEP IT REACHES. A holder told in steps stands over the tip of its cutter by the stick-out
//! and the steps under it, and is refused with no step, with too many or with a size not above zero. A tool plunged
//! into a block meets it by its flutes as deep as the tip goes, and past them by its shank from the top of its flutes
//! and by its holder from its stick-out - never sooner. Plunged down a round hole, a piece narrower than the hole
//! passes it and the lowest piece wider meets the top as deep as the tip goes past the bottom of that piece; a step
//! narrowing upward is held as a cylinder of its bottom, one widening meets where its cone grows wider than the hole.
//! Over seeded cutters, shanks, stick-outs and holders the depth met never falls as the tip goes deeper, and the
//! outline drawn is as wide as the widest piece checked, and its pieces drawn apart are that outline cut at each
//! piece, every kind of tip standing on the tip; every step of seeded cones, widening or narrowing, is drawn
//! from its bottom to its top as told. The nose of the spindle stands over the top of the holder and is met as the
//! spindle where it goes into a body; with no holder known it is not placed.

use proptest::prelude::*;
use qymcad_math::{Angle, Box2, Length, Point2, Point3, Span3};
use qymcad_phrase::{Said, Tone};
use qymcad_toolpath::{
    BlockAsk, BlockLeft, Bottom, ConeSize, Course, CutterShape, CutterSwept, FlatEndMillSize, Ground, Holder,
    HolderStep, InputRefusal, Known, Pieces, Reached, RecordName, RoundTipSize, SpindleNose, Sweep3, TOUCHED, ToolBody,
    ToolPiece, ToolReach,
};

/// The diameter of every cutter here, mm.
const CUTTER: f64 = 6.0;

/// The half side of the block about the origin, mm.
const HALF: f64 = 60.0;

/// How far a size of a piece is kept from the radius of a hole, mm: more than the diagonal of a cell of 0.5, so a
/// piece wider meets a cell left standing and a narrower one meets none.
const CLEAR: f64 = 1.0;

/// How far the depth met may stand off the law, mm: the rounding of a height held as `f32` at 100 mm, and a hair.
const HELD: f64 = 1e-4;

/// A holder of `steps`, with no name.
fn holder(steps: Vec<HolderStep>) -> Holder {
    Holder { name: RecordName::Described, steps }
}

/// The sizes of a cylinder, mm.
#[derive(Clone, Copy)]
struct Cylinder {
    height: f64,
    diameter: f64,
}

/// A piece of a tool of `diameter` down a hole of the radius `hole`, mm.
#[derive(Clone, Copy)]
struct PieceInHole {
    diameter: f64,
    hole: f64,
}

/// What a tool met and what the law says it meets.
#[derive(Clone, Copy)]
struct MetAndLaw {
    met: Option<Reached>,
    law: Option<Reached>,
}

/// A step of `height`, as wide as `diameter` from its bottom to its top.
fn cylinder(sizes: Cylinder) -> HolderStep {
    let Cylinder { height, diameter } = sizes;
    HolderStep { height: Length::mm(height), bottom: Length::mm(diameter), top: Length::mm(diameter) }
}

/// A flat end mill of 6 mm with flutes `flutes` long.
fn mill(flutes: f64) -> CutterShape {
    CutterShape::FlatEnd(FlatEndMillSize { diameter: Length::mm(CUTTER), flutes: 2, flute_length: Length::mm(flutes) })
}

/// A whole tool as asked: the length of the flutes, the diameter of the shank, the stick-out and the steps of the
/// holder, every step a cylinder.
#[derive(Clone, Debug)]
struct Asked {
    /// How long the flutes are.
    flutes: f64,
    /// The diameter of the shank.
    shank: f64,
    /// How far the cutter stands out of the holder.
    stickout: f64,
    /// The steps, the lowest first: their heights and diameters.
    steps: Vec<HolderStep>,
}

impl Asked {
    /// The tool asked.
    fn reach(&self) -> ToolReach {
        let body =
            ToolBody { shank: Some(Length::mm(self.shank)), length: None, stickout: Some(Length::mm(self.stickout)) };
        ToolReach::of(&mill(self.flutes), body, Some(&holder(self.steps.clone())))
    }

    /// THE LAW OF THE BANDS: the flutes from the tip, the shank from the top of the flutes where they end inside the
    /// stick-out, every step of the holder from the stick-out and the steps under it - each with how high its bottom
    /// stands over the tip and how far it reaches from the axis.
    fn bands(&self) -> Vec<Band> {
        let mut bands = vec![Band { piece: ToolPiece::Flutes, lift: 0.0, radius: CUTTER / 2.0 }];
        if self.flutes < self.stickout {
            bands.push(Band { piece: ToolPiece::Shank, lift: self.flutes, radius: self.shank / 2.0 });
        }
        let mut lift = self.stickout;
        for step in &self.steps {
            bands.push(Band { piece: ToolPiece::Holder, lift, radius: step.bottom.mm / 2.0 });
            lift += step.height.mm;
        }
        bands
    }
}

/// A band of the tool as the law reads it.
#[derive(Clone, Copy, Debug)]
struct Band {
    /// The piece.
    piece: ToolPiece,
    /// How high its bottom stands over the tip.
    lift: f64,
    /// How far it reaches from the axis.
    radius: f64,
}

/// WHAT THE LAW SAYS A TOOL OF `bands` PLUNGED `depth` UNDER THE TOP MEETS, of `pieces`, where a round hole of
/// `hole` stands about its axis (none for zero): the lowest band wider than the hole whose bottom goes under the top,
/// as deep as the tip goes past its bottom.
fn by_the_law(hole: f64, bands: &[Band], depth: f64, pieces: Pieces) -> Option<Reached> {
    let named = |band: &&Band| match pieces {
        Pieces::All => true,
        Pieces::PastFlutes => band.piece != ToolPiece::Flutes,
    };
    let met = bands.iter().filter(named).find(|band| band.radius > hole && depth - band.lift > TOUCHED)?;
    Some(Reached { piece: met.piece, depth: depth - met.lift })
}

/// A block of 120 x 120 x 80 about the origin, its top at 0, in cells of 0.5; with a round hole of `hole` through it
/// about the origin where `hole` is above zero.
fn block(hole: f64) -> BlockLeft {
    let span = Span3 { min: Point3 { x: -HALF, y: -HALF, z: -80.0 }, max: Point3 { x: HALF, y: HALF, z: 0.0 } };
    let mut left = BlockLeft::whole(BlockAsk { span, cell: Length::mm(0.5) }).expect("a block");
    if hole > 0.0 {
        let from = Point3 { x: 0.0, y: 0.0, z: 10.0 };
        let through = Course::Straight { from, to: Point3 { x: 0.0, y: 0.0, z: -100.0 } };
        left.cut(&Sweep3::new(through, CutterSwept { radius: Length::mm(hole), bottom: Bottom::Flat }));
    }
    left
}

/// The block `left` as a check reads it.
fn ground(left: &BlockLeft) -> Ground<'_> {
    let plan = Box2::of_points([Point2 { x: -HALF, y: -HALF }, Point2 { x: HALF, y: HALF }]);
    Ground { left, plan, top: 0.0 }
}

/// The tool coming down the axis from over the block to its tip `depth` under the top.
fn plunge(depth: f64) -> Course {
    Course::Straight { from: Point3 { x: 0.0, y: 0.0, z: 5.0 }, to: Point3 { x: 0.0, y: 0.0, z: -depth } }
}

/// Whether what a tool met is what the law says.
fn alike(both: MetAndLaw) -> bool {
    match (both.met, both.law) {
        (None, None) => true,
        (Some(met), Some(law)) => met.piece == law.piece && (met.depth - law.depth).abs() <= HELD,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

/// The diameter `diameter` of a piece kept `CLEAR` off the radius `hole` of a hole: one whose radius stands nearer is
/// made wider, its radius twice that past the hole.
fn clear_of(of: PieceInHole) -> f64 {
    let PieceInHole { diameter, hole } = of;
    if (diameter / 2.0 - hole).abs() < CLEAR { 2.0 * (hole + 2.0 * CLEAR) } else { diameter }
}

/// A seeded tool: flutes of 5 to 40, a shank of 4 to 12, a stick-out of 10 to 50 and one to four cylinders of 5 to
/// 25 tall and 8 to 40 across.
fn asked() -> impl Strategy<Value = Asked> {
    let steps = proptest::collection::vec((5.0..25.0_f64, 8.0..40.0_f64), 1..=4);
    (5.0..40.0_f64, 4.0..12.0_f64, 10.0..50.0_f64, steps).prop_map(|seed| {
        let (flutes, shank, stickout, steps) = seed;
        let steps = steps.into_iter().map(|step| cylinder(Cylinder { height: step.0, diameter: step.1 })).collect();
        Asked { flutes, shank, stickout, steps }
    })
}

/// How far from the axis the outline `outline` stands at the height `y`: on the first of its sides that rises through
/// that height; `None` where none does.
fn drawn_at(outline: &[Point2], y: f64) -> Option<f64> {
    outline.windows(2).find_map(|side| {
        let [low, high] = side else { return None };
        (high.y > low.y && low.y <= y && y <= high.y).then(|| low.x + (high.x - low.x) * (y - low.y) / (high.y - low.y))
    })
}

/// Seeded steps of a holder: one to four cones of 5 to 25 tall, each from 8 to 40 across at its bottom to 8 to 40 at
/// its top - widening, narrowing or straight.
fn cones() -> impl Strategy<Value = Vec<HolderStep>> {
    proptest::collection::vec((5.0..25.0_f64, 8.0..40.0_f64, 8.0..40.0_f64), 1..=4).prop_map(|seeds| {
        seeds
            .into_iter()
            .map(|seed| HolderStep { height: Length::mm(seed.0), bottom: Length::mm(seed.1), top: Length::mm(seed.2) })
            .collect()
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    /// Reported behaviour: the nut of an ER11 collet was drawn cut off over the stock, a hat with nothing over it.
    #[test]
    fn a_tool_tells_how_high_its_holder_and_the_nose_over_it_reach_and_is_drawn_up_to_there(
        tool in asked(),
        nose_steps in cones(),
    ) {
        let holder_top = tool.stickout + tool.steps.iter().map(|step| step.height.mm).sum::<f64>();
        let reach = tool.reach();
        prop_assert!(reach.told_top().is_some_and(|top| (top.mm - holder_top).abs() <= HELD), "{:?}", reach.told_top());
        let nose = SpindleNose::of(nose_steps.clone()).expect("a nose");
        let nose_top = holder_top + nose_steps.iter().map(|step| step.height.mm).sum::<f64>();
        let under = reach.under(&nose);
        let top = under.told_top().expect("the top told");
        prop_assert!((top.mm - nose_top).abs() <= HELD, "the nose ends at {nose_top}, told {}", top.mm);
        let outline = under.outline(top);
        let highest = outline.iter().map(|at| at.y).fold(f64::NEG_INFINITY, f64::max);
        prop_assert!((highest - nose_top).abs() <= HELD, "drawn up to {highest}, the nose ends at {nose_top}");
        // a tool of no holder tells no top
        let shank = Some(Length::mm(tool.shank));
        let bare = ToolBody { shank, length: None, stickout: Some(Length::mm(tool.stickout)) };
        prop_assert_eq!(ToolReach::of(&mill(tool.flutes), bare, None).told_top(), None);
    }

    #[test]
    fn every_step_of_a_holder_is_drawn_from_its_bottom_to_its_top_as_it_is_told(
        tool in asked(),
        steps in cones(),
    ) {
        let tool = Asked { steps, ..tool };
        let reach = tool.reach();
        let tall = tool.stickout + tool.steps.iter().map(|step| step.height.mm).sum::<f64>();
        let outline = reach.outline(Length::mm(tall + 10.0));
        let mut lift = tool.stickout;
        for step in &tool.steps {
            for share in [0.1, 0.5, 0.9] {
                let y = lift + share * step.height.mm;
                let law = step.bottom.mm / 2.0 + (step.top.mm - step.bottom.mm) / 2.0 * share;
                let drawn = drawn_at(&outline, y);
                prop_assert!(
                    drawn.is_some_and(|x| (x - law).abs() <= HELD),
                    "{step:?} at {share} of its height: drawn {drawn:?}, told {law}"
                );
            }
            lift += step.height.mm;
        }
    }

    #[test]
    fn a_tool_plunged_into_a_block_meets_it_by_its_flutes_then_past_them_from_the_flutes_or_the_stick_out(
        tool in asked(),
    ) {
        let solid = block(0.0);
        let reach = tool.reach();
        let bands = tool.bands();
        let mut deepest = 0.0_f64;
        for half in 1..=150_u32 {
            let depth = f64::from(half) / 2.0 + 0.01;
            if bands.iter().any(|band| (depth - band.lift).abs() < 0.05) {
                continue;
            }
            let all = reach.met(plunge(depth), ground(&solid), Pieces::All);
            let law = by_the_law(0.0, &bands, depth, Pieces::All);
            prop_assert!(alike(MetAndLaw { met: all, law }), "{depth}, every piece: met {all:?}, the law {law:?}");
            let past = reach.met(plunge(depth), ground(&solid), Pieces::PastFlutes);
            let law = by_the_law(0.0, &bands, depth, Pieces::PastFlutes);
            let both = MetAndLaw { met: past, law };
            prop_assert!(alike(both), "{depth}, past the flutes: met {past:?}, the law {law:?}");
            let reaches = tool.flutes.min(tool.stickout);
            prop_assert_eq!(past.is_some(), depth > reaches, "{} deep, the flutes reach {}", depth, reaches);
            let now = past.map_or(0.0, |met| met.depth);
            prop_assert!(now >= deepest - HELD, "{depth}: met {now} after {deepest}");
            deepest = now;
        }
    }

    #[test]
    fn a_tool_plunged_down_a_hole_meets_its_top_by_the_lowest_piece_wider_than_the_hole(
        tool in asked(),
        hole in 5.0..14.0_f64,
    ) {
        let cleared = |step: &HolderStep| Cylinder {
            height: step.height.mm,
            diameter: clear_of(PieceInHole { diameter: step.bottom.mm, hole }),
        };
        let steps = tool.steps.iter().map(|step| cylinder(cleared(step))).collect();
        let tool = Asked { shank: clear_of(PieceInHole { diameter: tool.shank, hole }), steps, ..tool };
        let drilled = block(hole);
        let reach = tool.reach();
        let bands = tool.bands();
        let mut deepest = 0.0_f64;
        for depth in (1..=75_u32).map(|whole| f64::from(whole) + 0.01) {
            if bands.iter().any(|band| (depth - band.lift).abs() < 0.05) {
                continue;
            }
            let met = reach.met(plunge(depth), ground(&drilled), Pieces::All);
            let law = by_the_law(hole, &bands, depth, Pieces::All);
            prop_assert!(alike(MetAndLaw { met, law }), "{depth} down a hole of {hole}: met {met:?}, the law {law:?}");
            let now = met.map_or(0.0, |met| met.depth);
            prop_assert!(now >= deepest - HELD, "{depth}: met {now} after {deepest}");
            deepest = now;
        }
    }

    #[test]
    fn the_outline_drawn_is_as_wide_as_the_widest_piece_checked(tool in asked()) {
        let reach = tool.reach();
        let bands = tool.bands();
        let widest = bands.iter().map(|band| band.radius).fold(0.0, f64::max);
        prop_assert!((reach.widest().mm - widest).abs() <= HELD, "widest {} against {}", reach.widest().mm, widest);
        let tall = bands.iter().map(|band| band.lift).fold(0.0, f64::max) + 10.0;
        let outline = reach.outline(Length::mm(tall));
        let drawn = outline.iter().map(|at| at.x).fold(0.0, f64::max);
        prop_assert!((drawn - widest).abs() <= HELD, "drawn {} wide against {}", drawn, widest);
        prop_assert_eq!(reach.known(), Known::Whole);
    }

    #[test]
    fn the_pieces_drawn_apart_are_the_outline_cut_at_each_piece_closed_on_the_axis_and_rising(
        tool in asked(),
        steps in cones(),
    ) {
        let tool = Asked { steps, ..tool };
        let reach = tool.reach();
        let tall = Length::mm(tool.stickout + tool.steps.iter().map(|step| step.height.mm).sum::<f64>() + 10.0);
        let pieces = reach.pieces(tall);
        // the flutes first, the holder last, its steps one piece each, in the order they stand
        let order: Vec<ToolPiece> = pieces.iter().map(|drawn| drawn.piece).collect();
        prop_assert!(order.is_sorted(), "{order:?}");
        prop_assert_eq!(order.iter().filter(|piece| **piece == ToolPiece::Holder).count(), tool.steps.len());
        let mut sides = Vec::new();
        for drawn in &pieces {
            let ends = [drawn.outline.first(), drawn.outline.last()];
            prop_assert!(ends.iter().all(|end| end.is_some_and(|at| at.x == 0.0)), "{drawn:?} not closed on the axis");
            let rising = drawn.outline.windows(2).all(|pair| pair[1].y >= pair[0].y - HELD);
            prop_assert!(rising, "{:?} falls", drawn.piece);
            let inner = drawn.outline.len().saturating_sub(1);
            sides.extend(drawn.outline.get(1..inner).unwrap_or_default().iter().copied());
        }
        let outline = reach.outline(tall);
        let inner = outline.len().saturating_sub(1);
        prop_assert_eq!(sides.as_slice(), outline.get(1..inner).unwrap_or_default());
    }

    #[test]
    fn every_step_of_a_holder_stands_over_the_tip_by_the_stick_out_and_the_steps_under_it(
        tool in asked(),
    ) {
        let held = holder(tool.steps.clone());
        prop_assert_eq!(held.refused(), None);
        let over = held.over_tip(Length::mm(tool.stickout));
        prop_assert_eq!(over.len(), tool.steps.len());
        let mut lift = tool.stickout;
        for (step, stood) in tool.steps.iter().zip(&over) {
            prop_assert_eq!(stood.step, *step);
            prop_assert!((stood.lift.mm - lift).abs() <= HELD, "a step at {} for {}", stood.lift.mm, lift);
            lift += step.height.mm;
        }
        prop_assert!((held.height().mm + tool.stickout - lift).abs() <= HELD, "tall {}", held.height().mm);
    }
}

#[test]
fn the_pieces_of_every_kind_of_tip_stand_one_on_another_from_the_tip_none_of_them_lost() {
    let cone = |tip: f64| ConeSize {
        diameter: Length::mm(CUTTER),
        included: Angle::degrees(90.0),
        tip: Length::mm(tip),
        flutes: 2,
    };
    let round = RoundTipSize { diameter: Length::mm(CUTTER), flutes: 2, flute_length: Length::mm(15.0) };
    let shapes =
        [mill(15.0), CutterShape::BallEnd(round), CutterShape::VBit(cone(0.0)), CutterShape::Chamfer(cone(1.0))];
    let body = ToolBody { shank: Some(Length::mm(CUTTER)), length: None, stickout: Some(Length::mm(30.0)) };
    let held = holder(vec![cylinder(Cylinder { height: 20.0, diameter: 30.0 })]);
    for shape in shapes {
        let pieces = ToolReach::of(&shape, body, Some(&held)).pieces(Length::mm(60.0));
        let mut below = Point2 { x: 0.0, y: 0.0 };
        for drawn in &pieces {
            let bottom = drawn.outline.first().copied();
            assert_eq!(bottom, Some(below), "{shape:?}: {:?} does not stand on the piece under it", drawn.piece);
            let top = drawn.outline.last().map_or(below.y, |last| last.y);
            let wide = drawn.outline.iter().map(|at| at.x).fold(0.0, f64::max);
            assert!(top > below.y && wide > 0.0, "{shape:?}: {:?} is drawn as nothing", drawn.piece);
            below = Point2 { x: 0.0, y: top };
        }
        let kinds: Vec<ToolPiece> = pieces.iter().map(|drawn| drawn.piece).collect();
        assert_eq!(kinds, [ToolPiece::Flutes, ToolPiece::Shank, ToolPiece::Holder], "{shape:?}");
    }
}

#[test]
fn a_tool_is_checked_as_far_as_it_is_known_and_says_so() {
    let solid = block(0.0);
    let deep = plunge(40.0);
    let short = ToolBody { shank: Some(Length::mm(8.0)), length: None, stickout: None };
    let flutes_only =
        ToolReach::of(&mill(20.0), short, Some(&holder(vec![cylinder(Cylinder { height: 20.0, diameter: 30.0 })])));
    assert_eq!(flutes_only.known(), Known::NoStickout);
    let past = flutes_only.met(deep, ground(&solid), Pieces::PastFlutes);
    assert_eq!(past, None, "no stick-out: nothing past the flutes is known");
    assert!((flutes_only.widest().mm - CUTTER / 2.0).abs() <= HELD, "the cutter alone");
    let out = ToolBody { shank: Some(Length::mm(8.0)), length: None, stickout: Some(Length::mm(30.0)) };
    let no_holder = ToolReach::of(&mill(20.0), out, None);
    assert_eq!(no_holder.known(), Known::NoHolder);
    let met = no_holder.met(deep, ground(&solid), Pieces::PastFlutes).expect("the shank meets the block");
    assert_eq!(met.piece, ToolPiece::Shank, "no holder: the shank from the top of the flutes");
    assert!((met.depth - 20.0).abs() <= HELD, "40 deep, 20 of flutes: {}", met.depth);
    assert!((no_holder.widest().mm - 4.0).abs() <= HELD, "the shank of 8");
    let long =
        ToolReach::of(&mill(35.0), out, Some(&holder(vec![cylinder(Cylinder { height: 20.0, diameter: 30.0 })])));
    assert_eq!(long.known(), Known::Whole);
    let met = long.met(deep, ground(&solid), Pieces::PastFlutes).expect("the holder meets the block");
    assert_eq!(met.piece, ToolPiece::Holder, "flutes past the stick-out: no shank out of the holder");
    assert!((met.depth - 10.0).abs() <= HELD, "40 deep, 30 out: {}", met.depth);
}

#[test]
fn a_step_narrowing_upward_is_held_as_its_bottom_and_one_widening_meets_where_its_cone_outgrows_the_hole() {
    let drilled = block(12.0);
    let out = ToolBody { shank: Some(Length::mm(6.0)), length: None, stickout: Some(Length::mm(30.0)) };
    let narrowing = HolderStep { height: Length::mm(15.0), bottom: Length::mm(30.0), top: Length::mm(10.0) };
    let tapered = ToolReach::of(&mill(20.0), out, Some(&holder(vec![narrowing])));
    let straight =
        ToolReach::of(&mill(20.0), out, Some(&holder(vec![cylinder(Cylinder { height: 15.0, diameter: 30.0 })])));
    for depth in (1..=70_u32).map(f64::from) {
        let one = tapered.met(plunge(depth), ground(&drilled), Pieces::All);
        let other = straight.met(plunge(depth), ground(&drilled), Pieces::All);
        assert!(
            alike(MetAndLaw { met: one, law: other }),
            "{depth}: narrowing {one:?}, a cylinder of its bottom {other:?}"
        );
    }
    // radius 5 at its bottom to 15 at 20 over it: wider than the hole of 12 from 14 over its bottom, the cells left
    // standing within a cell of the hole - 15.4 over it at most
    let widening = HolderStep { height: Length::mm(20.0), bottom: Length::mm(10.0), top: Length::mm(30.0) };
    let cone = ToolReach::of(&mill(20.0), out, Some(&holder(vec![widening])));
    for under in [2.0, 8.0, 13.0] {
        assert_eq!(cone.met(plunge(30.0 + under), ground(&drilled), Pieces::All), None, "{under} under the top");
    }
    for under in [17.0, 25.0] {
        let met = cone.met(plunge(30.0 + under), ground(&drilled), Pieces::All).expect("the cone meets the top");
        assert_eq!(met.piece, ToolPiece::Holder);
        assert!(met.depth > under - 15.5 && met.depth <= under - 14.0 + HELD, "{under} under: {}", met.depth);
    }
}

/// One refusal of a holder: the holder, the refusal, its key.
struct Refused {
    /// What is refused.
    what: String,
    /// The holder.
    holder: Holder,
    /// The refusal.
    refusal: InputRefusal,
    /// Its key.
    key: &'static str,
}

/// Every refusal of a holder, by the input that reaches it; a size not above zero in each place of a step.
fn refused() -> Vec<Refused> {
    let sound = cylinder(Cylinder { height: 10.0, diameter: 20.0 });
    let mut rows = vec![
        Refused {
            what: "no step".to_owned(),
            holder: holder(Vec::new()),
            refusal: InputRefusal::HolderEmpty,
            key: "toolpath-holder-empty",
        },
        Refused {
            what: "seventeen steps".to_owned(),
            holder: holder(vec![sound; 17]),
            refusal: InputRefusal::HolderTooManySteps { count: 17, most: 16 },
            key: "toolpath-holder-too-many-steps",
        },
    ];
    for bad in [0.0, -1.0, f64::INFINITY] {
        let size = Length::mm(bad);
        let wrong = [
            HolderStep { height: size, ..sound },
            HolderStep { bottom: size, ..sound },
            HolderStep { top: size, ..sound },
        ];
        for step in wrong {
            rows.push(Refused {
                what: format!("{step:?} after a sound step"),
                holder: holder(vec![sound, step]),
                refusal: InputRefusal::HolderStepNotPositive { size },
                key: "toolpath-holder-step-not-positive",
            });
        }
    }
    rows
}

#[test]
fn every_refusal_of_a_holder_is_reached_by_its_input_and_says_its_own_key() {
    for row in refused() {
        let refusal = row.holder.refused().unwrap_or_else(|| panic!("{} is taken", row.what));
        assert_eq!(refusal, row.refusal, "{}", row.what);
        assert_eq!(refusal.phrase().key.text(), row.key, "the key of {}", row.what);
        assert_eq!(refusal.tone(), Tone::Refusal, "the tone of {}", row.what);
    }
    let unknown = holder(vec![HolderStep {
        height: Length::mm(f64::NAN),
        ..cylinder(Cylinder { height: 10.0, diameter: 20.0 })
    }]);
    assert!(matches!(unknown.refused(), Some(InputRefusal::HolderStepNotPositive { size }) if size.mm.is_nan()));
    assert_eq!(
        holder(vec![cylinder(Cylinder { height: 10.0, diameter: 20.0 }); 16]).refused(),
        None,
        "sixteen steps are taken"
    );
    assert_eq!(
        holder(vec![cylinder(Cylinder { height: 1e-6, diameter: 1e-6 })]).refused(),
        None,
        "any size above zero is taken"
    );
}

/// A nose of one cylinder of 40 tall and 80 across.
fn nose() -> SpindleNose {
    SpindleNose::of(vec![cylinder(Cylinder { height: 40.0, diameter: 80.0 })]).expect("a nose of one step")
}

#[test]
fn the_nose_of_the_spindle_stands_over_the_holder_and_is_met_as_the_spindle() {
    // a hole of 40 across: the holder of 30 goes down it, the nose of 80 meets its top
    let drilled = block(20.0);
    let out = ToolBody { shank: Some(Length::mm(6.0)), length: None, stickout: Some(Length::mm(30.0)) };
    let held = holder(vec![cylinder(Cylinder { height: 20.0, diameter: 30.0 })]);
    let bare = ToolReach::of(&mill(20.0), out, Some(&held));
    let under = bare.clone().under(&nose());
    assert!((under.widest().mm - 40.0).abs() <= HELD, "the nose is the widest: {}", under.widest().mm);
    for depth in [10.0, 30.0, 49.0] {
        assert_eq!(under.met(plunge(depth), ground(&drilled), Pieces::PastFlutes), None, "{depth} deep");
    }
    for depth in [55.0, 65.0] {
        let met = under.met(plunge(depth), ground(&drilled), Pieces::PastFlutes).expect("the nose meets the top");
        assert_eq!(met.piece, ToolPiece::Spindle, "{depth} deep");
        assert!((met.depth - (depth - 50.0)).abs() <= HELD, "{depth} deep: {}", met.depth);
        assert_eq!(bare.met(plunge(depth), ground(&drilled), Pieces::PastFlutes), None, "no nose, {depth} deep");
    }
    let outline = under.outline(Length::mm(100.0));
    assert_eq!(drawn_at(&outline, 70.0).map(|x| (x - 40.0).abs() <= HELD), Some(true), "the nose drawn over 50");
    let unheld = ToolReach::of(&mill(20.0), out, None);
    assert_eq!(unheld.clone().under(&nose()).widest(), unheld.widest(), "no holder: where the nose stands is unknown");
}

#[test]
fn a_nose_is_refused_as_a_holder_is() {
    assert_eq!(SpindleNose::of(Vec::new()).err(), Some(InputRefusal::HolderEmpty));
    let sound = cylinder(Cylinder { height: 10.0, diameter: 20.0 });
    assert_eq!(SpindleNose::of(vec![sound; 17]).err(), Some(InputRefusal::HolderTooManySteps { count: 17, most: 16 }));
    let flat = HolderStep { height: Length::mm(0.0), ..sound };
    assert_eq!(
        SpindleNose::of(vec![sound, flat]).err(),
        Some(InputRefusal::HolderStepNotPositive { size: Length::mm(0.0) })
    );
    assert_eq!(SpindleNose::of(vec![sound; 16]).map(|nose| nose.steps().len()), Ok(16));
}
