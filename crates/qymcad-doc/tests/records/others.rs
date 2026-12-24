//! The rows of the datums, parameters, sources, free contours and assembly records.

use super::*;

#[expect(clippy::too_many_lines, reason = "one row per shape of a datum, parameter, source and assembly record")]
pub(super) fn other_cases() -> Vec<Case> {
    let offset_plane = |m: &mut Make, from: OffsetBase| PlaneRec {
        id: m.own(),
        name: named(),
        def: PlaneDef::Offset(Box::new(PlaneOffset {
            from,
            offset: v(),
            shift: PlaneShift { x: v(), y: v() },
            tilt: PlaneTilt { about_x: v(), about_y: v() },
            body: DatumBody::OfPart,
        })),
        turn: v(),
    };
    let slot = || SlotRec { drive: Some(v()), limits: SlotLimits { min: None, max: Some(v()) } };
    let face_anchor = |m: &mut Make| ConnectorAnchor::FaceCentre { body: m.body(), face: m.face() };
    let connector = |m: &mut Make, anchor: ConnectorAnchor, secondary: SecondaryAxis| ConnectorRec {
        id: m.own(),
        name: named(),
        life: ConnectorLife::Standalone,
        owner: m.r(),
        anchor,
        point: AttachPoint::Middle,
        facing: ConnectorFacing::AsAnchor,
        offset: xyz(),
        turn: v(),
        secondary,
    };
    let row = || CompRow { direction: up(), step: v(), count: v(), along: None };
    vec![
        case("parameter", |m| ParamRec {
            id: m.own(),
            name: Ident::new("w").expect("a name"),
            value: v(),
            comment: String::new(),
        }),
        case("source", |m| SourceRec {
            id: m.own(),
            file_name: "a.dxf".to_owned(),
            extension: "dxf".to_owned(),
            bytes: Vec::new().into(),
            side: Vec::new(),
        }),
        case("free contour", |m| FreeContourRec {
            id: m.own(),
            edges: vec![qymcad_curve2::Curve::Line(qymcad_curve2::Segment2 {
                from: Point2 { x: 0.0, y: 0.0 },
                to: Point2 { x: 1.0, y: 0.0 },
            })],
        }),
        case("manual plane", |m| PlaneRec {
            id: m.own(),
            name: named(),
            def: PlaneDef::Manual { origin: Point3::default(), normal: up(), carried: Vec3 { x: 1.0, y: 2.0, z: 0.0 } },
            turn: v(),
        }),
        case("plane offset from a world plane", |m| offset_plane(m, OffsetBase::World(BasePlane::Yz))),
        case("plane offset from a face", |m| {
            let from = OffsetBase::Face(m.face());
            offset_plane(m, from)
        }),
        case("plane offset from a plane", |m| {
            let from = OffsetBase::Plane(m.r());
            offset_plane(m, from)
        }),
        case("manual point", |m| PointRec { id: m.own(), name: named(), def: PointDef::Manual { at: xyz() } }),
        case("point at a vertex", |m| PointRec {
            id: m.own(),
            name: named(),
            def: PointDef::AtVertex { vertex: m.face(), body: DatumBody::OfPart },
        }),
        case("manual axis", |m| AxisRec {
            id: m.own(),
            name: named(),
            def: AxisDef::Manual { origin: Box::new(xyz()), direction: Box::new(xyz()) },
        }),
        case("axis through two points", |m| AxisRec {
            id: m.own(),
            name: named(),
            def: AxisDef::TwoPoints { from: m.r(), to: m.r() },
        }),
        case("axis along an edge", |m| AxisRec {
            id: m.own(),
            name: named(),
            def: AxisDef::FromEdge { edge: m.face(), body: DatumBody::OfPart },
        }),
        case("axis of a face", |m| AxisRec {
            id: m.own(),
            name: named(),
            def: AxisDef::FromFace { face: m.face(), body: DatumBody::OfPart },
        }),
        case("component", |m| ComponentRec {
            id: m.own(),
            name: named(),
            kind: ComponentKind::Part,
            parent: Some(m.r()),
            order: 0,
            placement: Placement::IDENTITY,
            visibility: Visibility::Shown,
            grounding: Grounding::Free,
            context_hidden: HiddenInContext::default(),
        }),
        case("connector at a vertex along a face", |m| {
            let anchor = ConnectorAnchor::Vertex { body: m.body(), edge: m.face(), end: AnchorEnd::Start };
            let along = SecondaryAxis::Along(face_anchor(m));
            connector(m, anchor, along)
        }),
        case("connector at the middle of an edge", |m| {
            let anchor = ConnectorAnchor::EdgeMiddle { body: m.body(), edge: m.face() };
            connector(m, anchor, SecondaryAxis::Derived)
        }),
        case("connector at the origin", |m| connector(m, ConnectorAnchor::Origin, SecondaryAxis::Derived)),
        case("connector on a base plane", |m| {
            connector(m, ConnectorAnchor::BasePlane(BasePlane::Xy), SecondaryAxis::Derived)
        }),
        case("joint", |m| JointRec {
            id: m.own(),
            name: named(),
            kind: JointKind::Revolute,
            first: m.r(),
            second: m.r(),
            slots: JointSlots { first: slot(), second: slot(), third: slot() },
            side: JointSide::Undecided,
            scope: JointScope::Local,
            hold: JointHold::Align,
            slide: Axis3::Z,
        }),
        case("group mate", |m| MateRec {
            id: m.own(),
            name: named(),
            kind: MateKind::Group { members: vec![m.r(), m.r()] },
        }),
        case("width mate", |m| MateRec {
            id: m.own(),
            name: named(),
            kind: MateKind::Width(WidthMate { first_wall: m.r(), second_wall: m.r(), tab: m.r() }),
        }),
        case("tangent mate", |m| {
            let id = m.own();
            let first = TangentSurface { owner: m.r(), surface: face_anchor(m) };
            let second = TangentSurface { owner: m.r(), surface: face_anchor(m) };
            MateRec { id, name: named(), kind: MateKind::Tangent(TangentMate { first, second }) }
        }),
        case("relation", |m| RelationRec {
            id: m.own(),
            name: named(),
            kind: RelationKind::Gear,
            first: RelationSlot { joint: m.r(), slot: JointSlot::First },
            second: RelationSlot { joint: m.r(), slot: JointSlot::First },
            ratio: v(),
            sense: RelationSense::Same,
            phase: 0.0,
        }),
        case("linear pattern of components", |m| CompPatternRec {
            id: m.own(),
            name: named(),
            parent: m.r(),
            source: m.r(),
            layout: CompPatternLayout::Linear(Box::new(CompRows { first: row(), second: row(), third: row() })),
            copies: vec![m.r(), m.r()],
            made: CopiesMade::Clones,
        }),
        case("linear pattern of components along a datum axis, a line of a sketch and an edge", |m| {
            let first = CompRow { along: Some(CompPatternAxis::Datum(m.r())), ..row() };
            let second = CompRow { along: Some(CompPatternAxis::Line(m.r())), ..row() };
            let edge = AxisOnBody { body: m.body(), axis: BodyAxis::Edge(m.face()) };
            let third = CompRow { along: Some(CompPatternAxis::Body(Box::new(edge))), ..row() };
            CompPatternRec {
                id: m.own(),
                name: named(),
                parent: m.r(),
                source: m.r(),
                layout: CompPatternLayout::Linear(Box::new(CompRows { first, second, third })),
                copies: vec![m.r()],
                made: CopiesMade::Clones,
            }
        }),
        case("circular pattern of components about a datum", |m| CompPatternRec {
            id: m.own(),
            name: named(),
            parent: m.r(),
            source: m.r(),
            layout: CompPatternLayout::Circular { axis: CompPatternAxis::Datum(m.r()), angle: v(), count: v() },
            copies: vec![m.r()],
            made: CopiesMade::Parts,
        }),
        case("circular pattern of components about an edge of a body", |m| CompPatternRec {
            id: m.own(),
            name: named(),
            parent: m.r(),
            source: m.r(),
            layout: CompPatternLayout::Circular {
                axis: CompPatternAxis::Body(Box::new(AxisOnBody { body: m.body(), axis: BodyAxis::Edge(m.face()) })),
                angle: v(),
                count: v(),
            },
            copies: vec![m.r()],
            made: CopiesMade::Clones,
        }),
        case("external reference", |m| ExternalRefRec {
            id: m.own(),
            consumer: m.r(),
            source: ExternalSource::Face { body: m.body(), face: m.face() },
        }),
    ]
}
