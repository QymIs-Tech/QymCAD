//! The contract of the chamfer: the block's top front edge clicked, the volumes worked out for every field, form,
//! corner, switch and size given an edge of its own, and the cylinder's rim.

use std::f64::consts::PI;

use qymcad_doc::FeatureCode;
use qymcad_math::Point3;
use qymcad_phrase::key;
use qymcad_tool::{
    Aim, ChoiceKey, FieldCase, FixtureCase, ItemCase, ItemField, Lit, ModeCase, ModeIs, ModeKey, ModeOutcome, Outcome,
    RefusalCase, RefusalKind, SequenceCase, SequenceOutcome, SlotHeld, SwitchCase, SwitchIs, Within, WorkbenchId,
};

use super::super::edges::span::SpanShares;
use super::super::edges::{FILLET_TOO_WIDE, TOP_FRONT, WIDE};
use super::super::kit::{self, BLOCK, Basis, BlockSize, Dressed, Dressing, Size, cylinder};
use super::{CHAMFER_ANGLE, CHAMFER_LEG, CORNER_SETBACK, Chamfer};
use crate::common::PartFault;
use qymcad_tool::kit::builtin;

/// The block with every edge bevelled by the leg `d`, its corners flat: a prism of d^2 / 2 along each edge, less what
/// three prisms take twice at each corner - of the cube of the leg there they take three halves together and a quarter
/// of it is kept, three quarters too much - and less the tetrahedron of the patch of each flat corner, d^3 / 12; 6
/// faces, 12 bevels and 8 patches, 24 edges along the bevels and 3 round each patch. Measured on the kernel's build:
/// 11658.0 mm^3 and 26 faces flat, against 11660.25 and 18 mitred, which the slack tells apart.
fn all_bevelled(d: f64) -> Outcome {
    let BlockSize { width: a, depth: b, height: c } = BLOCK;
    let volume = a * b * c - 2.0 * d * d * (a + b + c) + (6.0 - 2.0 / 3.0) * d.powi(3);
    let body = kit::in_block(Size { volume, faces: 26, edges: 48 }, BLOCK);
    Outcome::Within(Box::new(Within { outcome: body, within: ALL_BEVELLED_WITHIN }))
}

/// How far the block bevelled along every edge may stand off its worked-out volume, mm^3: a quarter of the 2.25 between
/// the flat corners and the mitred ones.
const ALL_BEVELLED_WITHIN: f64 = 0.5;

/// The cylinder of the fixture with the rim of its top chamfered by `d`: the triangle d^2 / 2 swept round the axis at
/// the radius of its centroid, d / 3 in from the side (Pappus).
fn rim_chamfered(d: f64) -> Outcome {
    let swept = 2.0 * PI * (cylinder::RADIUS - d / 3.0);
    cylinder::at_height(cylinder::volume() - swept * d * d / 2.0)
}

/// The block with its top front edge cut by a chamfer of equal setbacks `d`: the triangle d^2 / 2 along the edge.
fn chamfered(size: BlockSize, d: f64) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * d * d / 2.0;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The block with the four edges of its top bevelled by the leg `d` by a rule kept to the top, the upright edges sharp:
/// a prism of d^2 / 2 along each edge, less what two prisms take twice at each corner of the top, d^3 / 3 there.
fn top_bevelled(d: f64) -> Outcome {
    let perimeter = 2.0 * (BLOCK.width + BLOCK.depth);
    let taken = d * d / 2.0 * perimeter - 4.0 * d.powi(3) / 3.0;
    kit::volume_in_block(BLOCK.volume() - taken, BLOCK)
}

/// The rule "every edge" kept to the top clicked bevels its four edges; kept to the features of the top - the block's
/// one - every edge of the block.
fn rule_sequences() -> Result<Vec<SequenceCase>, PartFault> {
    let rule = super::super::rule::Rule::new()?;
    let top = vec![Aim::Face(BLOCK.top())];
    Ok(vec![
        rule.every_on(
            super::super::rule::RuleScope::Faces,
            top.clone(),
            SequenceOutcome::Builds(top_bevelled(CHAMFER_LEG)),
        ),
        rule.every_on(super::super::rule::RuleScope::Features, top, SequenceOutcome::Builds(all_bevelled(CHAMFER_LEG))),
    ])
}

/// The two legs of a bevel, mm.
#[derive(Clone, Copy)]
struct TwoLegs {
    first: f64,
    second: f64,
}

/// The block with its top front edge cut by a chamfer of the legs `legs`: the triangle of the two along the edge.
fn two_legged(size: BlockSize, legs: TwoLegs) -> Outcome {
    let volume = size.width * size.depth * size.height - size.width * legs.first * legs.second / 2.0;
    kit::in_block(Size { volume, faces: 7, edges: 15 }, size)
}

/// The second leg of the edge the contract types: not the chamfer's, so the edge's own is seen taken.
const EDGE_SECOND_LEG: f64 = 2.5;
/// The angle of the edge the contract types, deg: not the chamfer's.
const EDGE_ANGLE: f64 = 60.0;

/// The middles of the three edges of the block at its corner (40, 0, 10): the top front, the top right, the front
/// right.
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 20.0, y: 0.0, z: 10.0 }, Point3 { x: 40.0, y: 15.0, z: 10.0 }, Point3 { x: 40.0, y: 0.0, z: 5.0 }];

/// The block with the three edges at its corner bevelled 1.5, mitred: the three prisms d^2 / 2 along 40, 30 and 10,
/// less their overlap at the corner, 0.75 d^3.
const CORNER_MITRED: f64 = 12000.0 - 1.125 * 80.0 + 0.75 * 3.375;
/// The same, the corner flat: the mitre less the tetrahedron of the patch, d^3 / 12.
const CORNER_FLAT: f64 = CORNER_MITRED - 3.375 / 12.0;
/// The same, the corner blended standing back 3: measured on the kernel's build (a stand of the block, 11910.297304).
const CORNER_BLENDED: f64 = 11_910.297_304;
/// How far the blended corner may stand off its measure: the patch is laid by an approximation.
const CORNER_BLEND_WITHIN: f64 = 1e-3;

/// A corner chosen for the block and the body it cuts.
struct CornerRow<'a> {
    choice: &'a ChoiceKey,
    outcome: Outcome,
}

/// A body the corner of the block was cut to: its volume, faces and edges.
struct CornerCut {
    volume: f64,
    faces: u32,
    edges: u32,
}

/// The block with its corner cut to `cut`.
fn cornered(cut: &CornerCut) -> Outcome {
    kit::in_block(Size { volume: cut.volume, faces: cut.faces, edges: cut.edges }, BLOCK)
}

/// The block with its corner blended to `cut`, within the stray of the patch.
fn blended(cut: &CornerCut) -> Outcome {
    Outcome::Within(Box::new(Within { outcome: cornered(cut), within: CORNER_BLEND_WITHIN }))
}

/// The setback the contracts type into a chamfer reopened.
const CHAMFER_REOPENED: f64 = 2.0;

/// What the chamfer's ordinary values make and what the value it is reopened with makes.
struct Outcomes {
    cut: Outcome,
    changed: Outcome,
}

/// The block with its top front edge bevelled by the leg [`CHAMFER_LEG`] over `span`: the triangle d^2 / 2 taken along
/// that share of the edge, its ends cut square - 9 faces (the block's 6, the bevel, two caps) and 21 edges (the block's
/// other 11, the two sharp pieces of the edge, the bevel's two long lines and its two short ones, two lines of each cap
/// across the top and the front).
fn span_bevelled(span: SpanShares) -> Outcome {
    let along = (span.end - span.start) * BLOCK.width;
    let volume = BLOCK.volume() - along * CHAMFER_LEG * CHAMFER_LEG / 2.0;
    kit::in_block(Size { volume, faces: 9, edges: 21 }, BLOCK)
}

/// THE SPAN OF THE EDGE BEVELLED: the switch "Span of the edge" ticked bevels the middle half of the top front edge;
/// The typical values of the chamfer's fields: its legs and angle, the setback, and the sizes of the edge picked of
/// its own.
fn typical_cases(recipe: &Chamfer, outcomes: &Outcomes) -> Vec<FieldCase> {
    let Outcomes { cut, changed } = outcomes;
    vec![
        FieldCase { field: recipe.leg.clone(), typical: CHAMFER_LEG, outcome: cut.clone() },
        FieldCase { field: recipe.leg2.clone(), typical: CHAMFER_LEG, outcome: cut.clone() },
        FieldCase { field: recipe.angle.clone(), typical: CHAMFER_ANGLE, outcome: cut.clone() },
        // one edge has no corner of three: blended it is cut alike
        FieldCase { field: recipe.setback.clone(), typical: CORNER_SETBACK, outcome: cut.clone() },
        // the edge picked given a leg of its own, the switch "Size per edge" ticked
        FieldCase { field: recipe.own.leg.clone(), typical: CHAMFER_REOPENED, outcome: changed.clone() },
        // its second leg and its angle of its own: the leg of the edge at the chamfer's, the other leg as typed
        FieldCase {
            field: recipe.own.leg2.clone(),
            typical: EDGE_SECOND_LEG,
            outcome: two_legged(BLOCK, TwoLegs { first: CHAMFER_LEG, second: EDGE_SECOND_LEG }),
        },
        FieldCase {
            field: recipe.own.angle.clone(),
            typical: EDGE_ANGLE,
            outcome: two_legged(
                BLOCK,
                TwoLegs { first: CHAMFER_LEG, second: CHAMFER_LEG * EDGE_ANGLE.to_radians().tan() },
            ),
        },
    ]
}

/// The chamfer and its contract: its three sizes start at the same cut, so each makes the same body of the clicks.
pub(in crate::dress) fn chamfer(bench: &WorkbenchId) -> Result<Dressing, PartFault> {
    let recipe = Chamfer::new(bench)?;
    let cut = chamfered(BLOCK, CHAMFER_LEG);
    let changed = chamfered(BLOCK, CHAMFER_REOPENED);
    let mut contract = kit::contract(Basis {
        tool: recipe.spec.id.clone(),
        fixture: "block",
        picks: vec![Aim::Edge(TOP_FRONT)],
        result: cut.clone(),
        wider: chamfered(WIDE, CHAMFER_LEG),
        followed: kit::followed(&changed),
        node: FeatureCode::Chamfer,
        undo: key!("f-chamfer"),
    })?;
    contract.reopened =
        vec![FieldCase { field: recipe.leg.clone(), typical: CHAMFER_REOPENED, outcome: changed.clone() }];
    // The swap chooses the face the first setback is measured on; two equal setbacks cut the same either way.
    // The edges picked only cut the top front edge alike: no tangent edge runs on from it.
    contract.switches = vec![
        // "Side" is offered off the symmetric chamfer: two distances chosen first
        SwitchCase {
            mode: Some(ModeIs { group: recipe.size.clone(), choice: recipe.two.clone() }),
            switch: SwitchIs { key: recipe.swap.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.tangent.clone(), is: Lit::Off },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
        // the bevel of the edge picked stays on its faces: kept on the surface past an edge it cuts alike
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.surface.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
        // the edge picked takes the size of its own fields, which open at the chamfer's
        SwitchCase {
            mode: None,
            switch: SwitchIs { key: recipe.per_edge.clone(), is: Lit::On },
            outcome: ModeOutcome::Builds(cut.clone()),
        },
    ];
    contract.typical = typical_cases(&recipe, &Outcomes { cut: cut.clone(), changed: changed.clone() });
    contract.items = edge_items(&recipe);
    let spans = super::super::edges::span::cases(&recipe.span, span_bevelled);
    contract.switches.push(spans.switch);
    contract.typical.extend(spans.typical);
    contract.items.extend(spans.items);
    // one edge has no corner of three: mitred or blended it is cut alike; the corner of three below tells them apart
    let mode = |group: &ModeKey, choice: &ChoiceKey| ModeIs { group: group.clone(), choice: choice.clone() };
    contract.modes = [&recipe.symmetric, &recipe.two, &recipe.angled]
        .map(|choice| mode(&recipe.size, choice))
        .into_iter()
        .chain([&recipe.corner.flat, &recipe.corner.mitre, &recipe.corner.blend].map(|c| mode(&recipe.corner.group, c)))
        .map(|mode| ModeCase { mode, outcome: ModeOutcome::Builds(cut.clone()) })
        .collect();
    contract.modes.extend(rule_cases(&recipe));
    contract.sequences = flip_sequences(&recipe);
    contract.sequences.push(kit::chain_sequence()?);
    contract.sequences.extend(rule_sequences()?);
    // a click on a corner of the body takes the edge nearest it, as the released chamfer took it (`pick_edge_3d`:
    // only the fillet ranks a corner over an edge), so a corner is no wrong pick of the chamfer
    let mut fixtures = vec![FixtureCase {
        fixture: kit::cylinder_fixture()?,
        picks: vec![Aim::Edge(cylinder::TOP_RIM)],
        outcome: ModeOutcome::Builds(rim_chamfered(CHAMFER_LEG)),
        mode: None,
        setup: qymcad_tool::FixtureSetup::default(),
    }];
    // the three edges at the corner (40, 0, 10) of the block: flat, mitred and blended corners cut three bodies
    let rows = [
        CornerRow {
            choice: &recipe.corner.flat,
            outcome: cornered(&CornerCut { volume: CORNER_FLAT, faces: 10, edges: 21 }),
        },
        CornerRow {
            choice: &recipe.corner.mitre,
            outcome: cornered(&CornerCut { volume: CORNER_MITRED, faces: 9, edges: 21 }),
        },
        CornerRow {
            choice: &recipe.corner.blend,
            outcome: blended(&CornerCut { volume: CORNER_BLENDED, faces: 10, edges: 24 }),
        },
    ];
    for row in rows {
        fixtures.push(FixtureCase {
            fixture: kit::block_fixture()?,
            picks: AT_THE_CORNER.iter().map(|at| Aim::Edge(*at)).collect(),
            outcome: ModeOutcome::Builds(row.outcome),
            mode: Some(mode(&recipe.corner.group, row.choice)),
            setup: qymcad_tool::FixtureSetup::default(),
        });
    }
    contract.fixtures = fixtures;
    contract.kernel_refusal =
        Some(RefusalCase { field: recipe.leg.clone(), value: FILLET_TOO_WIDE, refused: RefusalKind::Kernel });
    Ok(Dressing { tool: Dressed::tool(recipe), contract })
}

/// THE SIZE OF EACH EDGE TYPED AT ITS FIELDS: the fields of each edge stand while "Size per edge" is ticked, the second
/// leg and the angle in their forms; the leg of the edge reopened, its second leg and its angle against the chamfer's
/// leg.
fn edge_items(recipe: &Chamfer) -> Vec<ItemCase> {
    let changed = chamfered(BLOCK, CHAMFER_REOPENED);
    // the fields of each edge stand while "Size per edge" is ticked, the second leg and the angle in their forms
    let per_edge = Some(SwitchIs { key: recipe.per_edge.clone(), is: Lit::On });
    let in_form = |choice: &ChoiceKey| Some(ModeIs { group: recipe.size.clone(), choice: choice.clone() });
    vec![
        ItemCase {
            mode: None,
            switch: per_edge.clone(),
            at: ItemField { field: recipe.own.leg.clone(), item: 0 },
            typical: CHAMFER_REOPENED,
            outcome: changed,
        },
        ItemCase {
            mode: in_form(&recipe.two),
            switch: per_edge.clone(),
            at: ItemField { field: recipe.own.leg2.clone(), item: 0 },
            typical: EDGE_SECOND_LEG,
            outcome: two_legged(BLOCK, TwoLegs { first: CHAMFER_LEG, second: EDGE_SECOND_LEG }),
        },
        ItemCase {
            mode: in_form(&recipe.angled),
            switch: per_edge,
            at: ItemField { field: recipe.own.angle.clone(), item: 0 },
            typical: EDGE_ANGLE,
            outcome: two_legged(
                BLOCK,
                TwoLegs { first: CHAMFER_LEG, second: CHAMFER_LEG * EDGE_ANGLE.to_radians().tan() },
            ),
        },
    ]
}

/// THE EDGE FLIPPED: with two distances chosen, the top front edge clicked and the arrow of its first leg clicked, the
/// edge lies picked and flipped; the arrow clicked once more, it lies as asked again, still picked.
fn flip_sequences(recipe: &Chamfer) -> Vec<SequenceCase> {
    let mode = Some(ModeIs { group: recipe.size.clone(), choice: recipe.two.clone() });
    let edge = || Aim::Edge(TOP_FRONT);
    let flip = || Aim::Handle { handle: recipe.turning.arrow(), near: TOP_FRONT };
    let held = |flipped| {
        SequenceOutcome::Holds(vec![
            SlotHeld { slot: recipe.edges.clone(), count: 1 },
            SlotHeld { slot: recipe.turning.slot.clone(), count: flipped },
        ])
    };
    let case = |clicks, outcome| SequenceCase { fixture: None, mode: mode.clone(), clicks, outcome, switch: None };
    vec![case(vec![edge(), flip()], held(1)), case(vec![edge(), flip(), flip()], held(0))]
}

/// The rules of the edges and what each makes of the ordinary clicks.
fn rule_cases(recipe: &Chamfer) -> Vec<ModeCase> {
    // by rule the edge clicked names the body: every edge of the block, all of them outer, bevelled; it has no inner
    // edge to bevel
    vec![
        ModeCase { mode: recipe.rule.choice_every(), outcome: ModeOutcome::Builds(all_bevelled(CHAMFER_LEG)) },
        ModeCase { mode: recipe.rule.choice_outer(), outcome: ModeOutcome::Builds(all_bevelled(CHAMFER_LEG)) },
        ModeCase {
            mode: recipe.rule.choice_inner(),
            outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("ref-not-found")))),
        },
    ]
}
