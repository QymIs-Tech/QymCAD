//! The contract of the fillet: the block's top front edge and the vertex at its right end clicked, the volumes worked
//! out for every field, mode, switch and value given its own, and the cylinder's rim.

use std::f64::consts::PI;

use qymcad_doc::FeatureCode;
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{
    Aim, FieldCase, FixtureCase, ItemCase, ItemField, Lit, ModeCase, ModeIs, ModeOutcome, Outcome, RefusalCase,
    RefusalKind, SequenceCase, SequenceOutcome, SwitchCase, SwitchIs, Within, WorkbenchId,
};

use super::super::kit::Dressed;
use super::super::kit::{self, BLOCK, Basis, BlockSize, Dressing, Size, cylinder};
use super::span::{SPAN_END, SPAN_START};
use super::{CORNER_SETBACK, FILLET_CHORD, FILLET_RADIUS, FILLET_RHO, FILLET_VARIED_TOO_WIDE, Fillet, TOP_FRONT, WIDE};
use crate::common::PartFault;
use qymcad_tool::kit::builtin;

/// The right end of the top front edge: the vertex the fillet's contract gives a radius of its own.
const FRONT_RIGHT: Point3 = Point3 { x: 40.0, y: 0.0, z: 10.0 };
/// The radius the fillet's contract gives the vertex at [`FRONT_RIGHT`] apart.
const AT_VERTEX: f64 = 3.0;
/// How far the volume of a fillet whose radius runs from one end of its edge to the other may be from the sum of its
/// sections, mm^3: the kernel carries the radius along the edge by an S-shaped law, flat at both ends, and rolls a ball
/// of that radius, whose section across the edge leans by the slope of the law (1 in 40 here, 0.06 % of the rounding's
/// 54 mm^3), and the rest is the kernel's own approximation of the blend.
const VARIED_WITHIN: f64 = 1.0;
/// The share of the square of a radius a rounding of a right-angled edge takes across it: r^2 - pi r^2 / 4.
const ROUNDING_SHARE: f64 = 1.0 - PI / 4.0;
/// Where the area a rounding of a right-angled edge takes stands from the corner along each face, per radius: the
/// centroid of the square less its quarter disc, (10 - 3 pi) / (3 (4 - pi)).
const ROUNDING_CENTROID: f64 = (10.0 - 3.0 * PI) / (3.0 * (4.0 - PI));

/// The block with its top front edge rounded to `r`: the quarter of a square of the edge's length taken off, less the
/// quarter disc; one face more, three edges more.
fn filleted(size: BlockSize, r: f64) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * r * r * ROUNDING_SHARE;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The block with the middle half of its top front edge rounded to [`FILLET_RADIUS`], as the switch "Span of the edge"
/// opens (0.25 to 0.75): half the section of [`filleted`] taken, the ends of the span cut square by two flat caps - 9
/// faces (the block's 6, the rounding, two caps) and 21 edges (the block's other 11, the two sharp pieces of the edge,
/// the rounding's two lines and two arcs, two lines of each cap across the top and the front).
fn span_filleted() -> Outcome {
    span_by(SpanShares { start: SPAN_START, end: SPAN_END })
}

/// Where a span of an edge runs, shares of its length from its start.
#[derive(Clone, Copy, Debug)]
struct SpanShares {
    start: f64,
    end: f64,
}

/// The block with its top front edge rounded to [`FILLET_RADIUS`] over `span`: the section of [`filleted`] taken
/// along that share of the edge, its ends cut square - 9 faces and 21 edges.
fn span_by(span: SpanShares) -> Outcome {
    let along = (span.end - span.start) * BLOCK.width;
    let volume = BLOCK.volume() - along * FILLET_RADIUS * FILLET_RADIUS * ROUNDING_SHARE;
    kit::in_block(Size { volume, faces: 9, edges: 21 }, BLOCK)
}

/// Where the edge's own span starts and ends in the cases: other than the fillet's span, so a span of the edge that
/// does not reach the kernel shows.
const EDGE_SPAN_START: f64 = 0.1;
const EDGE_SPAN_END: f64 = 0.4;

/// The span of the edge picked, its own while "Span per edge" is ticked: other than the fillet's, rounded over it.
fn span_items(span: &super::span::Span) -> Vec<ItemCase> {
    let item = |field: &qymcad_tool::FieldKey, typical, outcome| ItemCase {
        mode: None,
        switch: Some(SwitchIs { key: span.per_edge.clone(), is: Lit::On }),
        at: ItemField { field: field.clone(), item: 0 },
        typical,
        outcome,
    };
    vec![
        item(&span.own_start, EDGE_SPAN_START, span_by(SpanShares { start: EDGE_SPAN_START, end: SPAN_END })),
        item(&span.own_end, EDGE_SPAN_END, span_by(SpanShares { start: SPAN_START, end: EDGE_SPAN_END })),
    ]
}

/// The typical numbers of the span of the edge and of the edge's own span: where each opens, the middle half of the
/// top front edge rounded ([`span_filleted`]).
fn span_cases(span: &super::span::Span) -> Vec<FieldCase> {
    let case =
        |field: &qymcad_tool::FieldKey, typical| FieldCase { field: field.clone(), typical, outcome: span_filleted() };
    vec![
        case(&span.start, SPAN_START),
        case(&span.end, SPAN_END),
        FieldCase {
            field: span.own_start.clone(),
            typical: EDGE_SPAN_START,
            outcome: span_by(SpanShares { start: EDGE_SPAN_START, end: SPAN_END }),
        },
        FieldCase {
            field: span.own_end.clone(),
            typical: EDGE_SPAN_END,
            outcome: span_by(SpanShares { start: SPAN_START, end: EDGE_SPAN_END }),
        },
    ]
}

/// The share of the square of a radius a rounding of a right-angled edge takes across it with the conic the shoulder
/// field opens with, [`FILLET_RHO`]: the parabola, the triangle of its legs (a half) less its segment (two thirds of
/// the triangle) - a sixth.
const PARABOLA_SHARE: f64 = 1.0 / 6.0;

/// The share of the square of a radius a rounding of a right-angled edge takes across it with the curve continuous in
/// curvature the kernel lays: the area between the corner and its rational quartic of unit legs, measured on the
/// section of a rounding of R2 (0.854829 mm^2 across) and by the integral of the quartic itself (0.2137073).
const CURVATURE_SHARE: f64 = 0.213_707_3;

/// The block with its top front edge rounded to the radius a fillet opens with, [`FILLET_RADIUS`], with a curve across
/// it that takes the share `share` of the square of the radius: as [`filleted`], that share in place of the arc's.
fn sectioned(share: f64) -> Outcome {
    let volume = BLOCK.volume() - BLOCK.width * FILLET_RADIUS * FILLET_RADIUS * share;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, BLOCK)
}

/// The block with its top front edge rounded by the chord `c`: the faces of the edge meet at a right angle, so the
/// rounding is the one of radius c / sqrt 2.
fn chorded(c: f64) -> Outcome {
    filleted(BLOCK, c / std::f64::consts::SQRT_2)
}

/// The block with its top front edge rounded by the legs a fresh take opens on, [`FILLET_RADIUS`] and twice it: the
/// corner of a quarter ellipse, (1 - pi/4) a b a unit of length, what the rounding of the radius sqrt (a b) cuts.
fn legged() -> Outcome {
    filleted(BLOCK, (FILLET_RADIUS * super::size::FILLET_SECOND_LEG).sqrt())
}

/// The tilt of a chord the contract types, deg.
const CHORD_TILT: f64 = 15.0;

/// The block with its top front edge rounded by the chord a fresh take opens on, [`FILLET_CHORD`], turned
/// [`CHORD_TILT`]: legs c sin(45 deg + tilt) and c sin(45 deg - tilt) across the right angle, the corner of a quarter
/// ellipse cut as the rounding of the radius sqrt of their product.
fn chord_turned() -> Outcome {
    let first = FILLET_CHORD * (45.0 + CHORD_TILT).to_radians().sin();
    let second = FILLET_CHORD * (45.0 - CHORD_TILT).to_radians().sin();
    filleted(BLOCK, (first * second).sqrt())
}

/// The radii along the rounded edge: at its left end, at the point in its middle, at its right end.
#[derive(Clone, Copy, Debug)]
struct Ends {
    left: f64,
    middle: f64,
    right: f64,
}

/// The share of the square of the radius a rounding takes across the edge, integrated over `length` of it while the
/// radius runs from `a` to `b` by the kernel's S-shaped law a + (b - a) (3 t^2 - 2 t^3): length (a^2 + a (b - a) +
/// 13/35 (b - a)^2) (1 - pi/4) (measured 81.4259 mm^3 against 81.4261 of a block 40 long rounded 2 to 4).
fn s_law_taken(piece: LawPiece) -> f64 {
    let LawPiece { from: a, to: b, length } = piece;
    length * ROUNDING_SHARE * (a * a + a * (b - a) + 13.0 / 35.0 * (b - a) * (b - a))
}

/// One piece of a law along the edge: the radius at its two ends and its length.
#[derive(Clone, Copy, Debug)]
struct LawPiece {
    from: f64,
    to: f64,
    length: f64,
}

/// The block with its top front edge rounded from `ends.left` at its left end through `ends.middle` at the point in its
/// middle to `ends.right` at its right, each half by the S-shaped law ([`s_law_taken`]); the faces and edges of a
/// constant rounding, within [`VARIED_WITHIN`].
fn varied(ends: Ends) -> Outcome {
    let Ends { left, middle, right } = ends;
    let half = BLOCK.width / 2.0;
    let taken = s_law_taken(LawPiece { from: left, to: middle, length: half })
        + s_law_taken(LawPiece { from: middle, to: right, length: half });
    let body = kit::in_block(Size { volume: BLOCK.volume() - taken, faces: 7, edges: 15 }, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: VARIED_WITHIN }))
}

/// The block with every edge rounded to `r`, its corners balls: the block shrunk by `r` on every side, swept by a ball
/// of `r` - the inner block, its faces pushed out by `r`, its edges quarter cylinders, its corners eighths of the ball;
/// 6 faces, 12 roundings and 8 corners, 24 lines and 24 arcs.
fn all_rounded(r: f64) -> Outcome {
    let [a, b, c] = [BLOCK.width - 2.0 * r, BLOCK.depth - 2.0 * r, BLOCK.height - 2.0 * r];
    let volume = a * b * c + 2.0 * r * (a * b + b * c + a * c) + PI * r * r * (a + b + c) + 4.0 / 3.0 * PI * r.powi(3);
    let body = kit::in_block(Size { volume, faces: 26, edges: 48 }, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: VARIED_WITHIN }))
}

/// The radius the fillet's contract gives the point in the middle of the edge apart, and where it moves the point.
const AT_POINT: f64 = 3.0;
const POINT_MOVED: f64 = 0.25;

/// The cylinder of the fixture with the rim of its top rounded to `r`: the area the rounding takes across the rim
/// swept round the axis at the radius of its centroid (Pappus), 2 pi (R - c r) (1 - pi/4) r^2.
fn rim_filleted(r: f64) -> Outcome {
    let swept = 2.0 * PI * (cylinder::RADIUS - ROUNDING_CENTROID * r);
    cylinder::at_height(cylinder::volume() - swept * ROUNDING_SHARE * r * r)
}

/// The radius the contracts type into a fillet reopened.
const FILLET_REOPENED: f64 = 3.0;

/// The three edges of the block meeting at its front top right corner: the top front, the top right, the upright.
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 20.0, y: 0.0, z: 10.0 }, Point3 { x: 40.0, y: 15.0, z: 10.0 }, Point3 { x: 40.0, y: 0.0, z: 5.0 }];

/// The radius of a corner of three roundings and the setback of its corner, mm.
#[derive(Clone, Copy, Debug)]
struct CornerRounded {
    radius: f64,
    setback: f64,
}

/// The block with the three edges at its front top right corner rounded to `r`, their corner a ball: each edge a prism
/// of the rounding's section from `r` off the corner to its far end, (1 - pi/4) r^2 (40 + 30 + 10 - 3 r), and the cube
/// of `r` at the corner keeping its eighth of the ball, r^3 (1 - pi/6). A corner set back by `setback` changes the body
/// only inside the cube of `setback` at the corner: the outcome holds within that cube's volume.
fn corner_rounded(corner: CornerRounded) -> Outcome {
    let CornerRounded { radius: r, setback } = corner;
    let edges = BLOCK.width + BLOCK.depth + BLOCK.height - 3.0 * r;
    let taken = ROUNDING_SHARE * r * r * edges + r.powi(3) * (1.0 - PI / 6.0);
    let body = kit::volume_in_block(BLOCK.volume() - taken, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: setback.powi(3) }))
}

/// THE CORNER OF THREE ROUNDINGS SET BACK: the three edges at the front top right corner of the block clicked, "Set
/// corners back" ticked - the sweep of the setback is typed here, where it acts.
fn corner_set_back(recipe: &Fillet) -> Result<FixtureCase, PartFault> {
    Ok(FixtureCase {
        fixture: kit::block_fixture()?,
        picks: AT_THE_CORNER.iter().map(|at| Aim::Edge(*at)).collect(),
        outcome: ModeOutcome::Builds(corner_rounded(CornerRounded { radius: FILLET_RADIUS, setback: CORNER_SETBACK })),
        mode: None,
        setup: qymcad_tool::FixtureSetup {
            switch: Some(SwitchIs { key: recipe.corners.clone(), is: Lit::On }),
            items: Vec::new(),
            sweeps: vec![recipe.setback.clone()],
        },
    })
}

/// THE POINT OF A RADIUS MOVED ALONG AN EDGE WHOSE ENDS DIFFER: the ordinary picks, the vertex at the right end given
/// [`AT_VERTEX`] - the point in the middle keeps the field's radius, so where it stands changes the body; the sweep of
/// its share is typed here. At the middle: 2 to 2 over the left half, 2 to 3 over the right.
fn point_moved(recipe: &Fillet) -> Result<FixtureCase, PartFault> {
    Ok(FixtureCase {
        fixture: kit::block_fixture()?,
        picks: point_picks(recipe),
        outcome: ModeOutcome::Builds(varied(Ends { left: FILLET_RADIUS, middle: FILLET_RADIUS, right: AT_VERTEX })),
        mode: None,
        setup: qymcad_tool::FixtureSetup {
            switch: None,
            items: vec![qymcad_tool::ItemNumber {
                at: ItemField { field: recipe.at_vertex.clone(), item: 0 },
                value: AT_VERTEX,
            }],
            sweeps: vec![recipe.at_point.share.clone()],
        },
    })
}

/// The block with the four edges of its top rounded to `r` by a rule kept to the top, the upright edges sharp: each
/// edge the section of the rounding along it, the mitres at the corners taking 2 r of each edge's length and giving
/// back r^3 / 3: (1 - pi/4) r^2 (140 - 8 r) + 4 r^3 / 3 - 117.1 at r = 2.
fn top_rounded(r: f64) -> Outcome {
    let perimeter = 2.0 * (BLOCK.width + BLOCK.depth);
    let taken = ROUNDING_SHARE * r * r * (perimeter - 8.0 * r) + 4.0 * r.powi(3) / 3.0;
    kit::volume_in_block(BLOCK.volume() - taken, BLOCK)
}

/// The rule "every edge" kept to the top clicked rounds its four edges; kept to the features of the top - the block's
/// one - every edge of the block.
fn rule_sequences() -> Result<Vec<SequenceCase>, PartFault> {
    let rule = super::super::rule::Rule::new()?;
    let top = vec![Aim::Face(BLOCK_TOP)];
    Ok(vec![
        rule.every_on(
            super::super::rule::RuleScope::Faces,
            top.clone(),
            SequenceOutcome::Builds(top_rounded(FILLET_RADIUS)),
        ),
        rule.every_on(
            super::super::rule::RuleScope::Features,
            top,
            SequenceOutcome::Builds(all_rounded(FILLET_RADIUS)),
        ),
    ])
}

/// The middle of the top of the block.
const BLOCK_TOP: Point3 = BLOCK.top();

/// The ordinary picks of the fillet: the top front edge, its right corner, then "Add a point" pressed and the middle
/// of the edge clicked - the point stands there.
fn point_picks(recipe: &Fillet) -> Vec<Aim> {
    vec![Aim::Edge(TOP_FRONT), Aim::Vertex(FRONT_RIGHT), Aim::Press(recipe.add_point.clone()), Aim::Edge(TOP_FRONT)]
}

/// The fields of the fillet and what each typed makes of the ordinary clicks.
fn typical_cases(recipe: &Fillet) -> Vec<FieldCase> {
    vec![
        FieldCase { field: recipe.radius.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        FieldCase { field: recipe.at_vertex.clone(), typical: FILLET_RADIUS, outcome: filleted(BLOCK, FILLET_RADIUS) },
        // one edge has no corner of three: a setback typed rounds it alike
        FieldCase { field: recipe.setback.clone(), typical: CORNER_SETBACK, outcome: filleted(BLOCK, FILLET_RADIUS) },
        FieldCase { field: recipe.chord.clone(), typical: FILLET_CHORD, outcome: chorded(FILLET_CHORD) },
        // either leg typed with the other at its opening value: legs 2 and 4, the rounding of the radius sqrt (2 x 4)
        // the chord turned 15 deg: legs 3 sin 60 deg and 3 sin 30 deg across the right angle of the block
        FieldCase { field: recipe.legs.tilt.clone(), typical: CHORD_TILT, outcome: chord_turned() },
        FieldCase { field: recipe.legs.keys.first.clone(), typical: FILLET_RADIUS, outcome: legged() },
        FieldCase {
            field: recipe.legs.keys.second.clone(),
            typical: super::size::FILLET_SECOND_LEG,
            outcome: legged(),
        },
        FieldCase { field: recipe.rho.clone(), typical: FILLET_RHO, outcome: sectioned(PARABOLA_SHARE) },
        // the weight of the tangency the curve continuous in curvature opens with: the kernel's own curve
        FieldCase { field: recipe.profile.weight.clone(), typical: 1.0, outcome: sectioned(CURVATURE_SHARE) },
        // the edge picked given a radius of its own, the switch "Radius per edge" ticked
        FieldCase { field: recipe.own.clone(), typical: FILLET_REOPENED, outcome: filleted(BLOCK, FILLET_REOPENED) },
        // the point set in the middle of the edge holds the radius along: moved or given it, the edge rounds alike
        FieldCase {
            field: recipe.at_point.share.clone(),
            typical: POINT_MOVED,
            outcome: filleted(BLOCK, FILLET_RADIUS),
        },
        FieldCase {
            field: recipe.at_point.radius.clone(),
            typical: FILLET_RADIUS,
            outcome: filleted(BLOCK, FILLET_RADIUS),
        },
    ]
}

/// The fillet and its contract: the top front edge of the block and the vertex at its right end clicked, and a point
/// put in the middle of the edge by "Add a point" and a click there. The radius runs from the field's number at the
/// left end, which no vertex was clicked at, through the point's - the field's until one is typed at it - to the
/// vertex's own number at the right; all 2 on a fresh take, so the edge is rounded to 2 along. The vertex given 3 apart
/// makes a rounding running from 2 to 3 over the right half, the point given 3 one from 2 to 3 and back, and the field
/// reopened at 3 one running from 3 to 2 over the right half. On the cylinder the rim of its top is rounded.
pub(in crate::dress) fn fillet(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Fillet::new(bench)?;
    // the point takes the fillet's radius until one is typed at it: reopened at 3, 3 at the left and the middle
    let changed = varied(Ends { left: FILLET_REOPENED, middle: FILLET_REOPENED, right: FILLET_RADIUS });
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: point_picks(&recipe),
        result: filleted(BLOCK, FILLET_RADIUS),
        wider: filleted(WIDE, FILLET_RADIUS),
        followed: kit::followed(&changed),
        node: FeatureCode::Fillet,
        undo: key!("f-fillet"),
    })?;
    contract.reopened = vec![FieldCase { field: recipe.radius.clone(), typical: FILLET_REOPENED, outcome: changed }];
    contract.typical = typical_cases(&recipe);
    contract.typical.extend(span_cases(&recipe.span));
    contract.modes = mode_cases(&recipe);
    // the edge picked given a radius of its own, the switch "Radius per edge" ticked: rounded at it, not at the
    // fillet's
    contract.items = vec![
        ItemCase {
            mode: None,
            switch: None,
            at: ItemField { field: recipe.at_vertex.clone(), item: 0 },
            typical: AT_VERTEX,
            outcome: varied(Ends { left: FILLET_RADIUS, middle: FILLET_RADIUS, right: AT_VERTEX }),
        },
        // the point in the middle given 3: the radius runs from 2 at each end to 3 there
        ItemCase {
            mode: None,
            switch: None,
            at: ItemField { field: recipe.at_point.radius.clone(), item: 0 },
            typical: AT_POINT,
            outcome: varied(Ends { left: FILLET_RADIUS, middle: AT_POINT, right: FILLET_RADIUS }),
        },
        // the radius of the edge stands while "Radius per edge" is ticked
        ItemCase {
            mode: None,
            switch: Some(SwitchIs { key: recipe.per_edge.clone(), is: Lit::On }),
            at: ItemField { field: recipe.own.clone(), item: 0 },
            typical: FILLET_REOPENED,
            outcome: filleted(BLOCK, FILLET_REOPENED),
        },
    ];
    contract.items.extend(span_items(&recipe.span));
    contract.fixtures = vec![
        FixtureCase {
            fixture: kit::cylinder_fixture()?,
            picks: vec![Aim::Edge(cylinder::TOP_RIM)],
            outcome: ModeOutcome::Builds(rim_filleted(FILLET_RADIUS)),
            mode: None,
            setup: qymcad_tool::FixtureSetup::default(),
        },
        corner_set_back(&recipe)?,
        point_moved(&recipe)?,
    ];
    // the top front edge of the block has no tangent edge running on from it: the edges picked only round it alike;
    // nor a corner of three roundings, so its corners set back round it alike - the switch is tried here, the corner
    // set back is checked by the kernel's probe `a_corner_set_back_stops_each_rounding_at_its_distance`
    contract.switches = vec![
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.tangent.clone(), is: Lit::Off },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.corners.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        // the rounding of the top front edge of the block stays on its faces: kept on the surface past an edge it
        // rounds alike - the overflow itself is checked by the kernel's GTest of a lip it runs off
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.surface.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.span.switch.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(span_filleted()),
        },
    ];
    // "Radius per edge" ticked hides "Add a point" the ordinary picks press: the switch is cased by the field and the
    // item of the edge's own radius, which set it
    contract.sequences.push(kit::chain_sequence()?);
    contract.sequences.extend(by_sequences(&recipe));
    contract.sequences.extend(rule_sequences()?);
    // the vertex at the right end is clicked and holds 2: the radius typed runs to it
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.radius.clone(), value: FILLET_VARIED_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// The ways "by" whose "Add a point" is hidden, each a sequence of its own: the edge alone clicked.
fn by_sequences(recipe: &Fillet) -> Vec<SequenceCase> {
    vec![
        // by a chord "Add a point" is hidden, a law of the radius: the edge alone clicked, across the right angle of
        // the block rounded to the radius c / sqrt 2
        SequenceCase {
            fixture: None,
            mode: Some(ModeIs { group: recipe.by.group.clone(), choice: recipe.by.chord.clone() }),
            clicks: vec![Aim::Edge(TOP_FRONT)],
            outcome: SequenceOutcome::Builds(chorded(FILLET_CHORD)),
            switch: None,
        },
        // two legs hide "Add a point", a law of the radius: the edge alone clicked, legs 2 and 4 across the right angle
        // of the block cut off the corner of a quarter ellipse, (1 - pi/4) x 2 x 4 a unit of length - the rounding of
        // the radius sqrt (2 x 4)
        SequenceCase {
            fixture: None,
            mode: Some(ModeIs { group: recipe.by.group.clone(), choice: recipe.by.legs.clone() }),
            clicks: vec![Aim::Edge(TOP_FRONT)],
            outcome: SequenceOutcome::Builds(legged()),
            switch: None,
        },
        // a full round hides "Add a point" too: the edge alone clicked has no face between two sides to replace,
        // refused by the kernel
        SequenceCase {
            fixture: None,
            mode: Some(ModeIs { group: recipe.by.group.clone(), choice: recipe.by.full.clone() }),
            clicks: vec![Aim::Edge(TOP_FRONT)],
            outcome: SequenceOutcome::Refuses(RefusalKind::Kernel),
            switch: None,
        },
    ]
}

/// The modes of the fillet and what each makes of the ordinary clicks.
fn mode_cases(recipe: &Fillet) -> Vec<ModeCase> {
    // by the radius the edge rounds to the field's radius; the chord and the full round are sequences of their own
    // (their "Add a point" hidden)
    vec![
        ModeCase {
            mode: ModeIs { group: recipe.by.group.clone(), choice: recipe.by.radius.clone() },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        // the profile is the curve across the rounding between the same lines: circular the arc, conic of the shoulder
        // the field opens with (the parabola, a sixth of the square of the radius), curvature continuous the quartic
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.circular.clone() },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.conic.clone() },
            outcome: ModeOutcome::Builds(sectioned(PARABOLA_SHARE)),
        },
        ModeCase {
            mode: ModeIs { group: recipe.profile.group.clone(), choice: recipe.profile.curvature.clone() },
            outcome: ModeOutcome::Builds(sectioned(CURVATURE_SHARE)),
        },
        // by rule the edge clicked names the body: every edge of the block, all of them outer, rounded; it has no inner
        // edge to round
        ModeCase { mode: recipe.rule.choice_every(), outcome: ModeOutcome::Builds(all_rounded(FILLET_RADIUS)) },
        ModeCase { mode: recipe.rule.choice_outer(), outcome: ModeOutcome::Builds(all_rounded(FILLET_RADIUS)) },
        ModeCase {
            mode: recipe.rule.choice_inner(),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("ref-not-found")))),
        },
        // the vertex clicked holds the radius along: straight or smooth, the radius goes from 2 to 2
        ModeCase {
            mode: ModeIs { group: recipe.transition.group.clone(), choice: recipe.transition.straight.clone() },
            outcome: ModeOutcome::Builds(filleted(BLOCK, FILLET_RADIUS)),
        },
    ]
}
