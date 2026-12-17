//! What a workbench, or its tool in hand, lays in the view beside the bodies of the CAD: the copy of a part a machining
//! keeps, what is left of a stock as it is cut and the cutter over it, the table under them. The one job owned here: a
//! laid body made a scene item as a body of the CAD is - placed, cut by the section, picked whole, lit by the selection
//! - its look taken from the palette, never a colour of the code.

use std::sync::Arc;

use qymcad_doc::{ComponentRec, ElementOf, Id, ItemRef, LaidRef, NameId};
use qymcad_kernel_port::{EdgeLine, FaceKinds, NodeKey};
use qymcad_math::{Length, Placement, Point3, Relative, Span3};
use qymcad_mesh::Built;
use qymcad_rebuild::Sheetness;
use qymcad_scheme::Role;

use crate::block::BlockSource;
use crate::look::{FaceColours, asked, lifted, look_of};
use crate::scene::{SceneItem, placed_span};
use crate::shown::Rules;
use crate::{SceneCache, Standing};

/// A BODY A WORKBENCH LAYS IN THE VIEW: its mesh, faces and edges in its own frame, its edges as they are drawn, where
/// it stands in the world and how it looks. The mesh and the lines are shared, so a frame that lays it again builds
/// nothing.
#[derive(Clone, Debug)]
pub struct LaidBody {
    /// The item it is: what a pick and a selection hold.
    pub item: LaidRef,
    /// Its display mesh, faces and edges under their names.
    pub built: Arc<Built<NameId>>,
    /// The kind of the surface of each of its faces; none for what no kernel laid.
    pub kinds: FaceKinds,
    /// Its edges as they are drawn, in the order of [`Built::edges`].
    pub lines: Arc<[EdgeLine]>,
    /// Where it stands in the world.
    pub world: Placement,
    /// How it looks.
    pub look: LaidLook,
}

/// A PLATE UNDER WHAT IS LAID: its top where the lowest of the laid bodies stands, `thickness` deep, reaching as
/// `reach` says in its plane - the table a machining's parts stand on. The scene lays it, from the bodies it laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidPlate {
    /// The item it is.
    pub item: LaidRef,
    /// How far it reaches in its plane.
    pub reach: PlateReach,
    /// How deep it is.
    pub thickness: Length,
    /// What it stands under.
    pub under: PlateUnder,
    /// On which side of it.
    pub side: PlateSide,
}

/// The side of what is laid a plate stands on, along the Z of the world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlateSide {
    /// Below: its top where the lowest of it stands.
    #[default]
    Below,
    /// Above: its bottom where the highest of it stands - the table of parts turned over, drawn in a view turned over
    /// with them.
    Above,
}

/// What a plate stands under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlateUnder {
    /// The bodies laid, as they stand.
    Bodies,
    /// This box of the world: a stock that is cut keeps its table, whatever is left of it.
    Box(Span3),
}

/// How far a plate reaches in its plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlateReach {
    /// The box of the bodies grown by a share of its size on every side: a table before a machine says its own.
    AroundBodies {
        /// How far it reaches past the bodies on each side, as a share of their size along that side.
        margin: Relative,
    },
    /// A size of its own, its middle under the middle of the bodies: the table of a machine.
    Fixed {
        /// Along X.
        width: Length,
        /// Along Y.
        depth: Length,
    },
}

impl LaidPlate {
    /// What keys the scene: the item and the bits of its numbers.
    pub(crate) fn hash_into(&self, hasher: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.item.hash(hasher);
        match self.reach {
            PlateReach::AroundBodies { margin } => {
                0_u8.hash(hasher);
                margin.share.to_bits().hash(hasher);
            }
            PlateReach::Fixed { width, depth } => {
                1_u8.hash(hasher);
                width.mm.to_bits().hash(hasher);
                depth.mm.to_bits().hash(hasher);
            }
        }
        self.thickness.mm.to_bits().hash(hasher);
        self.side.hash(hasher);
        match self.under {
            PlateUnder::Bodies => 0_u8.hash(hasher),
            PlateUnder::Box(span) => {
                1_u8.hash(hasher);
                for at in [span.min, span.max] {
                    [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()].hash(hasher);
                }
            }
        }
    }

    /// THE BOX OF THE PLATE UNDER `over`, the box of what stands on it: against the face of `over` on the side it
    /// stands on ([`PlateSide`]), `thickness` deep, reaching in its plane as `reach` says.
    #[must_use]
    pub fn span_under(&self, over: Span3) -> Span3 {
        let deep = self.thickness.mm;
        let bottom = match self.side {
            PlateSide::Below => over.min.z - deep,
            PlateSide::Above => over.max.z,
        };
        let top = bottom + deep;
        match self.reach {
            PlateReach::AroundBodies { margin } => {
                let x = margin.share * (over.max.x - over.min.x);
                let y = margin.share * (over.max.y - over.min.y);
                Span3 {
                    min: Point3 { x: over.min.x - x, y: over.min.y - y, z: bottom },
                    max: Point3 { x: over.max.x + x, y: over.max.y + y, z: top },
                }
            }
            PlateReach::Fixed { width, depth } => {
                let middle = over.centre();
                Span3 {
                    min: Point3 { x: middle.x - width.mm / 2.0, y: middle.y - depth.mm / 2.0, z: bottom },
                    max: Point3 { x: middle.x + width.mm / 2.0, y: middle.y + depth.mm / 2.0, z: top },
                }
            }
        }
    }
}

/// The plate drawn last, and the box it was drawn for: a plate under the same box is drawn once.
#[derive(Debug)]
pub(crate) struct PlateMemo {
    span: Span3,
    built: Arc<Built<NameId>>,
    lines: Arc<[EdgeLine]>,
}

/// THE PLATE `plate` UNDER THE BODIES LAID among `items`, or under the box it names, made a laid body; from `memo`
/// while the box is the same. `None` while nothing is laid, or for a box no mesh holds.
pub(crate) fn plate_under(plate: LaidPlate, items: &[SceneItem], memo: &mut Option<PlateMemo>) -> Option<LaidBody> {
    let over = match plate.under {
        PlateUnder::Box(span) => span,
        PlateUnder::Bodies => items
            .iter()
            .filter(|item| matches!(item.item(), ItemRef::Laid(_)))
            .filter_map(SceneItem::full_bounds)
            .reduce(Span3::union)?,
    };
    let span = plate.span_under(over);
    if memo.as_ref().is_none_or(|held| held.span != span) {
        let mesh = qymcad_mesh::Mesh::cuboid(span).ok()?;
        let drawn = qymcad_rebuild::drawn_mesh(mesh, NodeKey::from_bits(plate.item.raw())).ok()?;
        *memo = Some(PlateMemo { span, built: drawn.built, lines: drawn.lines });
    }
    let held = memo.as_ref()?;
    Some(LaidBody {
        item: plate.item,
        built: Arc::clone(&held.built),
        kinds: FaceKinds::default(),
        lines: Arc::clone(&held.lines),
        world: Placement::IDENTITY,
        look: LaidLook::Table,
    })
}

/// How a laid body looks: a colour of the palette or of the document, never one of the code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LaidLook {
    /// The copy of a part: the colour of the part it was copied from, as the CAD draws that part.
    Part {
        /// The part.
        of: Id<ComponentRec>,
    },
    /// The table of a machine: [`Role::MachineTable`].
    Table,
    /// What is left of a stock as it is cut: [`Role::MachineStock`].
    Stock,
    /// The cutter over it: [`Role::MachineCutter`].
    Cutter,
    /// The stock where it is cut into a part: [`Role::MachineGouge`].
    Gouge,
}

impl LaidLook {
    /// WHETHER ITS FACES AND EDGES ARE PICKED ONE BY ONE, as those of a body of the CAD are: the copy of a part, whose
    /// faces and edges an operation machines; the table is picked whole only, no geometry of a part.
    #[must_use]
    pub fn offers_elements(self) -> bool {
        match self {
            LaidLook::Part { .. } => true,
            LaidLook::Table | LaidLook::Stock | LaidLook::Cutter | LaidLook::Gouge => false,
        }
    }
}

impl LaidBody {
    /// What keys the scene: the item, the very mesh, where it stands and how it looks.
    pub(crate) fn hash_into(&self, hasher: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.item.hash(hasher);
        std::ptr::hash(Arc::as_ptr(&self.built), hasher);
        for value in self.world.rows().values {
            value.to_bits().hash(hasher);
        }
        self.look.hash(hasher);
    }
}

/// THE SCENE ITEM of `laid`: its block from `cache`, standing in the world of the document beside the root; `None`
/// when the section leaves nothing of it.
pub(crate) fn laid_item(rules: &Rules<'_>, laid: &LaidBody, cache: &mut SceneCache) -> Option<SceneItem> {
    let input = rules.input;
    let item = ItemRef::Laid(laid.item);
    let block = cache.block(&BlockSource {
        item,
        built: &laid.built,
        lines: &laid.lines,
        vertices: &[],
        world: laid.world,
        section: input.section,
    });
    block.kept?;
    let tint = match laid.look {
        LaidLook::Part { of } => lifted(rules.view.colours().of_part(of, rules.view.components()), input.palette),
        LaidLook::Table => input.palette.colour(Role::MachineTable),
        LaidLook::Stock => input.palette.colour(Role::MachineStock),
        LaidLook::Cutter => input.palette.colour(Role::MachineCutter),
        LaidLook::Gouge => input.palette.colour(Role::MachineGouge),
    };
    let wanted = asked(input.tool_looks, &|asked| asked == item);
    Some(SceneItem {
        item,
        body: None,
        elements: laid.look.offers_elements().then_some(ElementOf::Laid(laid.item)),
        owner: rules.view.root(),
        above: Vec::new(),
        world: laid.world,
        standing: Standing::Own,
        look: look_of(tint, Standing::Own, &wanted),
        sheet: Sheetness::Solid,
        built: Arc::clone(&laid.built),
        kinds: laid.kinds.clone(),
        colours: Arc::new(FaceColours::default()),
        kept: placed_span(block.kept, laid.world),
        whole: placed_span(block.whole, laid.world),
        block,
    })
}
