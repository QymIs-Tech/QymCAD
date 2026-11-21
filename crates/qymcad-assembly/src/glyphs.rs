//! The glyphs of the joints in the 3D view: a badge with the mark of the joint's kind at the middle of its two ends on
//! the screen, and the line between the ends that shows what is joined to what, as the released view drew them
//! (`draw_joints`, `joint_glyphs`). The one job owned here: lay them once as a value the painters draw and the picker
//! hits, so a click on a badge selects its joint and a double click reopens it.

use qymcad_doc::{AnyId, ComponentRec, Id, JointKind, JointRec, joint_acts_in};
use qymcad_math::Point3;
use qymcad_pick::{ElementId, ElementRole, Hit, HitLayout, HitShape, LayoutElement, LayoutId, Reach, Showing};
use qymcad_raster::{Anchor, DrawLayout, GlyphPiece, GlyphShape, Overlay, OverlayRole, Stroke};
use qymcad_settings::Switched;
use qymcad_tool::{BenchView, Code, SettingRef, ViewOver};
use qymcad_view::{Camera, ScreenPoint, ScreenVec};

/// The number of the layout of the glyphs of the joints among the layouts drawn over the view: the tool's handles are
/// 1, the layouts of the sketch 2 to 6.
pub(crate) const JOINT_GLYPHS: LayoutId = LayoutId { number: 7 };

/// Two ends closer than this on the screen, points, draw no line between them.
const LINE_LEAST: f64 = 2.0;

/// How a glyph is lit: as the released badge, 8 points at rest, 9 under the pointer, 10 selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shine {
    /// At rest.
    Rest,
    /// Under the pointer.
    UnderPointer,
    /// Selected.
    Picked,
}

impl Shine {
    /// The radius of the badge, points.
    fn radius(self) -> f64 {
        match self {
            Shine::Rest => 8.0,
            Shine::UnderPointer => 9.0,
            Shine::Picked => 10.0,
        }
    }

    /// The colour of the badge, its mark and its line.
    fn role(self) -> OverlayRole {
        match self {
            Shine::Rest => OverlayRole::Joint,
            Shine::UnderPointer => OverlayRole::JointHover,
            Shine::Picked => OverlayRole::Active,
        }
    }

    /// The width of the rim of the badge and of the line between the ends, points.
    fn width(self) -> Widths {
        match self {
            Shine::Rest => Widths { rim: 1.4, line: 1.0 },
            Shine::UnderPointer | Shine::Picked => Widths { rim: 2.0, line: 1.8 },
        }
    }
}

/// The widths a glyph is drawn with.
struct Widths {
    rim: f64,
    line: f64,
}

/// The ends of a joint on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ends {
    first: ScreenPoint,
    second: ScreenPoint,
}

impl Ends {
    /// The middle of the two ends, where the badge stands.
    fn middle(self) -> ScreenPoint {
        ScreenPoint { x: f64::midpoint(self.first.x, self.second.x), y: f64::midpoint(self.first.y, self.second.y) }
    }
}

/// One joint laid.
#[derive(Clone, Debug, PartialEq)]
struct Laid {
    ends: Ends,
    kind: JointKind,
    lit: Shine,
}

/// The glyphs of the joints of the assembly worked in, laid on the screen.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct JointGlyphs {
    laid: Vec<Laid>,
    elements: Vec<LayoutElement>,
    /// Where the parts grounded in the assembly have their origin on the screen.
    grounded: Vec<ScreenPoint>,
}

impl JointGlyphs {
    /// The glyphs of the joints acting in the assembly `at` as `camera` lays them, while the setting shows them: a
    /// joint whose connector does not resolve is not laid.
    pub(crate) fn lay(view: &BenchView<'_>, over: &ViewOver<'_>, at: Id<ComponentRec>) -> Option<JointGlyphs> {
        let camera = over.space?;
        if !shown(view) {
            return None;
        }
        let screen = |point: Point3| camera_point(camera, point);
        let mut laid = Vec::new();
        let mut elements = Vec::new();
        let picked = crate::panel::picked_or_held(view);
        for joint in view.doc.joints().iter().filter(|joint| joint_acts_in(view.doc, joint, at)) {
            let Some(first) = view.facts.connector_frame(joint.first) else { continue };
            let Some(second) = view.facts.connector_frame(joint.second) else { continue };
            let ends = Ends { first: screen(first.origin), second: screen(second.origin) };
            elements.push(LayoutElement {
                id: ElementId { number: qymcad_value::count32(elements.len()) },
                shape: HitShape::Dot(ends.middle()),
                reach: Reach::Glyph,
                shown: Showing::Shown,
                role: ElementRole::Glyph(AnyId::Joint(joint.id)),
            });
            laid.push(Laid { ends, kind: joint.kind, lit: lit_of(&picked, over, joint) });
        }
        // the parts grounded in the assembly marked at their origin, as the released view anchored them
        let grounded = view
            .doc
            .components()
            .children(at)
            .filter(|child| child.grounding == qymcad_doc::Grounding::Grounded)
            .filter_map(|child| qymcad_ops::seen_world(view.doc, view.facts, AnyId::Component(child.id)).ok())
            .map(|world| screen(world.point(Point3::ORIGIN)))
            .collect();
        Some(JointGlyphs { laid, elements, grounded })
    }
}

/// Whether the settings show the glyphs of the joints.
fn shown(view: &BenchView<'_>) -> bool {
    switched_on(view, crate::declared::JOINTS)
}

/// Whether the switch `name` of the Assembly's settings stands on; on while the settings do not hold it.
pub(crate) fn switched_on(view: &BenchView<'_>, name: &str) -> bool {
    let Ok(name) = Code::new(name) else { return true };
    let Ok(bench) = crate::common::bench() else { return true };
    view.settings.setting_switch(&SettingRef { bench, name }) != Some(Switched::Off)
}

/// The point of the screen a point of the model stands at.
fn camera_point(camera: &Camera, point: Point3) -> ScreenPoint {
    camera.project(point).screen
}

/// How the glyph of `joint` is lit: among `picked` - selected or held by the tool in hand, as its row in the list
/// ([`crate::panel::picked_or_held`]) - else under the pointer, else at rest. Reported behaviour: a joint the relation
/// took by its row stood lit in the list and plain in the view.
fn lit_of(picked: &[AnyId], over: &ViewOver<'_>, joint: &JointRec) -> Shine {
    let record = AnyId::Joint(joint.id);
    let picked = picked.contains(&record);
    // under the pointer in the view, or its row in the list under the pointer, as the released glyph and row lit each
    // other
    let glyph =
        matches!(over.hover.hit, Some(Hit::Glyph { layout: JOINT_GLYPHS, element: _, record: r }) if r == record);
    let under = glyph || over.listed == Some(record);
    if picked {
        Shine::Picked
    } else if under {
        Shine::UnderPointer
    } else {
        Shine::Rest
    }
}

impl HitLayout for JointGlyphs {
    fn id(&self) -> LayoutId {
        JOINT_GLYPHS
    }

    fn elements(&self) -> &[LayoutElement] {
        &self.elements
    }
}

impl DrawLayout for JointGlyphs {
    /// Each joint: the line between its ends with a dot at each, then the backing of its badge, its rim, and the mark
    /// of its kind over it, all over the bodies.
    fn marks(&self) -> Vec<Overlay> {
        let on_top = |width: f64| Stroke { depth: qymcad_raster::OverDepth::OnTop, ..Stroke::solid(width) };
        let mut marks = Vec::new();
        for one in &self.laid {
            let role = one.lit.role();
            let widths = one.lit.width();
            let radius = one.lit.radius();
            let Ends { first, second } = one.ends;
            if first.distance(second) > LINE_LEAST {
                marks.push(Overlay::ScreenLines { points: vec![first, second], role, stroke: on_top(widths.line) });
                let dot = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: 2.0 }] };
                let dot = std::sync::Arc::new(dot);
                marks.push(Overlay::Glyph { at: Anchor::Screen(first), glyph: dot.clone(), role });
                marks.push(Overlay::Glyph { at: Anchor::Screen(second), glyph: dot, role });
            }
            let at = Anchor::Screen(one.ends.middle());
            let backing = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius }] };
            marks.push(Overlay::Glyph { at, glyph: std::sync::Arc::new(backing), role: OverlayRole::GlyphBacking });
            let mut pieces = vec![GlyphPiece::Ring { centre: ScreenVec::ZERO, radius, width: widths.rim }];
            pieces.extend(kind_mark(one.kind, radius * 0.62));
            marks.push(Overlay::Glyph { at, glyph: std::sync::Arc::new(GlyphShape { pieces }), role });
        }
        marks.extend(self.grounded.iter().flat_map(|origin| grounded_mark(*origin)));
        marks
    }
}

/// The width of the strokes of the mark of a kind, points.
const MARK: f64 = 1.8;

/// Where an arrowhead of a mark stands and the way it points.
#[derive(Clone, Copy)]
struct Arrowhead {
    tip: ScreenVec,
    along: ScreenVec,
}

/// The two strokes of an arrowhead, `s` the half size of the mark.
fn head(arrow: &Arrowhead, s: f64) -> Vec<GlyphPiece> {
    let Arrowhead { tip, along: dir } = *arrow;
    let length = (dir.x * dir.x + dir.y * dir.y).sqrt().max(f64::EPSILON);
    let d = ScreenVec { x: dir.x / length, y: dir.y / length };
    let n = ScreenVec { x: -d.y, y: d.x };
    let barb = |side: f64| ScreenVec {
        x: tip.x - d.x * s * 0.55 + n.x * s * 0.4 * side,
        y: tip.y - d.y * s * 0.55 + n.y * s * 0.4 * side,
    };
    vec![
        GlyphPiece::Line { points: vec![tip, barb(1.0)], width: MARK },
        GlyphPiece::Line { points: vec![tip, barb(-1.0)], width: MARK },
    ]
}

/// THE MARK OF A KIND inside its badge, `s` its half size, as the released badge drew it (`paint_joint_glyph`): a
/// diamond fastened, an arc with a head turning, a double arrow sliding, a circle on an axis turning and sliding, a
/// slanted parallelogram on a plane, a ball, a pin in its slot, two strokes parallel.
fn kind_mark(kind: JointKind, s: f64) -> Vec<GlyphPiece> {
    let line = |points: Vec<ScreenVec>| GlyphPiece::Line { points, width: MARK };
    match kind {
        JointKind::Rigid => vec![GlyphPiece::Fill {
            corners: vec![
                ScreenVec { x: 0.0, y: -s },
                ScreenVec { x: s, y: 0.0 },
                ScreenVec { x: 0.0, y: s },
                ScreenVec { x: -s, y: 0.0 },
            ],
        }],
        JointKind::Revolute => {
            let arc: Vec<ScreenVec> = (0..=24)
                .map(|i| {
                    let a = std::f64::consts::PI * (0.2 + 1.6 * f64::from(i) / 24.0);
                    ScreenVec { x: a.cos() * s, y: a.sin() * s }
                })
                .collect();
            let tip = arc[arc.len() - 1];
            let before = arc[arc.len() - 2];
            let mut pieces = vec![line(arc)];
            pieces.extend(head(&Arrowhead { tip, along: ScreenVec { x: tip.x - before.x, y: tip.y - before.y } }, s));
            pieces
        }
        JointKind::Slider => {
            let mut pieces = vec![line(vec![ScreenVec { x: -s, y: 0.0 }, ScreenVec { x: s, y: 0.0 }])];
            pieces
                .extend(head(&Arrowhead { tip: ScreenVec { x: -s, y: 0.0 }, along: ScreenVec { x: -1.0, y: 0.0 } }, s));
            pieces.extend(head(&Arrowhead { tip: ScreenVec { x: s, y: 0.0 }, along: ScreenVec { x: 1.0, y: 0.0 } }, s));
            pieces
        }
        JointKind::Cylindrical => vec![
            GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: s * 0.7, width: MARK },
            line(vec![ScreenVec { x: -s, y: 0.0 }, ScreenVec { x: s, y: 0.0 }]),
        ],
        JointKind::Planar => {
            vec![line(vec![
                ScreenVec { x: -s, y: s * 0.55 },
                ScreenVec { x: s * 0.45, y: s * 0.55 },
                ScreenVec { x: s, y: -s * 0.55 },
                ScreenVec { x: -s * 0.45, y: -s * 0.55 },
                ScreenVec { x: -s, y: s * 0.55 },
            ])]
        }
        JointKind::Ball => vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: s * 0.85 }],
        JointKind::PinSlot => vec![
            line(vec![
                ScreenVec { x: -s, y: -s * 0.525 },
                ScreenVec { x: s, y: -s * 0.525 },
                ScreenVec { x: s, y: s * 0.525 },
                ScreenVec { x: -s, y: s * 0.525 },
                ScreenVec { x: -s, y: -s * 0.525 },
            ]),
            GlyphPiece::Disc { centre: ScreenVec { x: -s * 0.45, y: 0.0 }, radius: s * 0.32 },
        ],
        JointKind::Parallel => {
            vec![
                line(vec![ScreenVec { x: -s, y: -s * 0.45 }, ScreenVec { x: s, y: -s * 0.45 }]),
                line(vec![ScreenVec { x: -s, y: s * 0.45 }, ScreenVec { x: s, y: s * 0.45 }]),
            ]
        }
    }
}

/// The radius of the mark of a part grounded, points: the released 8.
const GROUNDED_RADIUS: f64 = 8.0;

/// THE MARK OF A PART GROUNDED at its origin on the screen: a backed ring with an anchor in it, its stem, its stock and
/// its arms, in the colour of what is grounded.
fn grounded_mark(origin: ScreenPoint) -> Vec<Overlay> {
    let at = Anchor::Screen(origin);
    let r = GROUNDED_RADIUS;
    let p = |x: f64, y: f64| ScreenVec { x: x * r, y: y * r };
    let backing = GlyphShape { pieces: vec![GlyphPiece::Disc { centre: ScreenVec::ZERO, radius: r }] };
    let arms: Vec<ScreenVec> = (0..=12)
        .map(|k| {
            let turn = std::f64::consts::PI * (0.15 + 0.7 * f64::from(k) / 12.0);
            p(-turn.cos() * 0.5, turn.sin() * 0.5)
        })
        .collect();
    let anchor = GlyphShape {
        pieces: vec![
            GlyphPiece::Ring { centre: ScreenVec::ZERO, radius: r, width: 1.4 },
            GlyphPiece::Line { points: vec![p(0.0, -0.55), p(0.0, 0.5)], width: MARK },
            GlyphPiece::Line { points: vec![p(-0.3, -0.3), p(0.3, -0.3)], width: MARK },
            GlyphPiece::Line { points: arms, width: MARK },
        ],
    };
    vec![
        Overlay::Glyph { at, glyph: std::sync::Arc::new(backing), role: OverlayRole::GlyphBacking },
        Overlay::Glyph { at, glyph: std::sync::Arc::new(anchor), role: OverlayRole::Grounded },
    ]
}
