//! What a workbench, or its tool in hand, lays in the view beside the bodies of the CAD: the copy of a part a machining
//! keeps, what is left of a stock as it is cut and the cutter over it, the table under them. The one job owned here: a
//! laid body made a scene item as a body of the CAD is - placed, cut by the section, picked whole, lit by the selection
//! - its look taken from the palette, never a colour of the code.

use std::sync::Arc;

use qymcad_doc::{ComponentRec, ElementOf, Id, ItemRef, LaidRef, NameId};
use qymcad_kernel_port::{BodyVertex, EdgeLine, FaceKinds, NodeKey};
use qymcad_math::{Placement, Span3};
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
    /// Its vertices as the kernel listed them, in its own frame: picked one by one on a body whose look offers its
    /// elements ([`LaidLook::offers_elements`]); none for the table, a stock, a cutter or a clamp.
    pub vertices: Arc<[BodyVertex]>,
    /// Where it stands in the world.
    pub world: Placement,
    /// How it looks.
    pub look: LaidLook,
}

impl PartialEq for LaidBody {
    /// The same item of the very same mesh and lines, standing and looking alike: what keys the scene
    /// ([`LaidBody::hash_into`]), so two bodies equal are drawn as one.
    fn eq(&self, other: &LaidBody) -> bool {
        self.item == other.item
            && Arc::ptr_eq(&self.built, &other.built)
            && Arc::ptr_eq(&self.lines, &other.lines)
            && Arc::ptr_eq(&self.vertices, &other.vertices)
            && self.world == other.world
            && self.look == other.look
    }
}

/// A PLATE BESIDE WHAT IS LAID: a box in a frame of its own - the table a machining's parts stand on, in the axes of
/// the machine.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidPlate {
    /// The item it is.
    pub item: LaidRef,
    /// Its box, in its own frame.
    pub span: Span3,
    /// Where its frame stands in the world.
    pub world: Placement,
    /// What of it the view is framed on.
    pub framed: PlateFramed,
}

/// WHAT OF A PLATE THE VIEW IS FRAMED ON: a block of 40 mm framed with a table of a metre is a speck on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PlateFramed {
    /// Nothing of it while something stands beside it; the whole of it when it stands alone.
    #[default]
    Alone,
    /// The whole of it, whatever stands beside it: the plate itself is what is looked at.
    Whole,
}

impl LaidPlate {
    /// What keys the scene: the item and the bits of its numbers.
    pub(crate) fn hash_into(&self, hasher: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.item.hash(hasher);
        self.framed.hash(hasher);
        for at in [self.span.min, self.span.max] {
            [at.x.to_bits(), at.y.to_bits(), at.z.to_bits()].hash(hasher);
        }
        for value in self.world.rows().values {
            value.to_bits().hash(hasher);
        }
    }
}

/// The plate drawn last, and the box it was drawn for: a plate of the same box is drawn once, wherever it stands.
#[derive(Debug)]
pub(crate) struct PlateMemo {
    span: Span3,
    built: Arc<Built<NameId>>,
    lines: Arc<[EdgeLine]>,
}

/// THE PLATE `plate` made a laid body; from `memo` while its box is the same. `None` for a box no mesh holds.
pub(crate) fn plate_body(plate: LaidPlate, memo: &mut Option<PlateMemo>) -> Option<LaidBody> {
    let span = plate.span;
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
        vertices: Arc::default(),
        world: plate.world,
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
    /// The body of a part held against its copy, laid beside it to be looked at: the colour of the part, as its copy.
    Against {
        /// The part.
        of: Id<ComponentRec>,
    },
    /// The table of a machine: [`Role::MachineTable`].
    Table,
    /// What is left of a stock as it is cut: [`Role::MachineStock`].
    Stock,
    /// The stock compared with the parts, where it stands on them: [`Role::MachineLeft`].
    StockLeft,
    /// The stock compared with the parts, where it is off them within the tolerance: [`Role::MachineWithin`].
    StockWithin,
    /// The cutter over it: [`Role::MachineCutter`].
    Cutter,
    /// The stock where it is cut into a part: [`Role::MachineGouge`].
    Gouge,
    /// A clamp of a setup: [`Role::MachineFixture`].
    Fixture,
}

/// Whether the pick takes an item of the scene ([`crate::SceneItem::pickable`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pickable {
    /// Under the pointer it is lit and a click picks it, as the wish of the pick asks.
    Taken,
    /// The pointer passes through it: it is drawn only, never lit nor picked.
    Passed,
}

impl LaidLook {
    /// WHETHER ITS FACES, EDGES AND VERTICES ARE PICKED ONE BY ONE, as those of a body of the CAD are: the copy of a
    /// part, whose faces and edges an operation machines and whose vertex a zero is put on; a stock or a clamp is
    /// picked whole only, the table and a body held against a copy not at all ([`LaidLook::pickable`]).
    #[must_use]
    pub fn offers_elements(self) -> bool {
        match self {
            LaidLook::Part { .. } => true,
            LaidLook::Against { .. }
            | LaidLook::Table
            | LaidLook::Stock
            | LaidLook::StockLeft
            | LaidLook::StockWithin
            | LaidLook::Cutter
            | LaidLook::Gouge
            | LaidLook::Fixture => false,
        }
    }

    /// WHETHER THE PICK TAKES IT AT ALL: the table under the stock is what everything stands on, never a thing picked -
    /// as large as the view and taken, it lit the whole view as a body under the pointer, off and on again as the
    /// pointer crossed the edges of the parts on it. A body held against a copy is no part brought in: nothing is
    /// machined on it.
    #[must_use]
    pub fn pickable(self) -> Pickable {
        match self {
            LaidLook::Table | LaidLook::Against { .. } => Pickable::Passed,
            LaidLook::Part { .. }
            | LaidLook::Stock
            | LaidLook::StockLeft
            | LaidLook::StockWithin
            | LaidLook::Cutter
            | LaidLook::Gouge
            | LaidLook::Fixture => Pickable::Taken,
        }
    }

    /// WHETHER ONE MORE OF IT FRAMES THE VIEW AGAIN: a copy of a part brought in is to be seen, and a body laid beside
    /// it to be held against it; a clamp put, a stock or a cutter of a simulation laid moves no camera - a clamp put
    /// and taken back by undo left the view zoomed out.
    #[must_use]
    pub fn frames_the_view(self) -> bool {
        match self {
            LaidLook::Part { .. } | LaidLook::Against { .. } => true,
            LaidLook::Table
            | LaidLook::Stock
            | LaidLook::StockLeft
            | LaidLook::StockWithin
            | LaidLook::Cutter
            | LaidLook::Gouge
            | LaidLook::Fixture => false,
        }
    }
}

impl LaidBody {
    /// What its block is laid from with nothing cut away, where it stands.
    pub(crate) fn whole(&self) -> BlockSource<'_> {
        BlockSource {
            item: ItemRef::Laid(self.item),
            built: &self.built,
            lines: &self.lines,
            vertices: if self.look.offers_elements() { &self.vertices } else { &[] },
            world: self.world,
            section: None,
        }
    }

    /// What keys the scene: the item, the very mesh, where it stands and how it looks.
    pub(crate) fn hash_into(&self, hasher: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.item.hash(hasher);
        std::ptr::hash(Arc::as_ptr(&self.built), hasher);
        std::ptr::hash(Arc::as_ptr(&self.vertices), hasher);
        for value in self.world.rows().values {
            value.to_bits().hash(hasher);
        }
        self.look.hash(hasher);
    }
}

/// What the block of `laid` is laid from in the scene of `rules`. A copy the tool in hand carries stands where it
/// carries it, before Enter, as a body a gizmo drags does.
pub(crate) fn source_of<'a>(rules: &Rules<'a>, laid: &'a LaidBody) -> BlockSource<'a> {
    let input = rules.input;
    let world = crate::input::carried_world(input.carried, ItemRef::Laid(laid.item), laid.world);
    BlockSource { world, section: input.section, ..laid.whole() }
}

/// THE SCENE ITEM of `laid`: its block from `cache`, standing in the world of the document beside the root; `None`
/// when the section leaves nothing of it.
pub(crate) fn laid_item(rules: &Rules<'_>, laid: &LaidBody, cache: &mut SceneCache) -> Option<SceneItem> {
    let input = rules.input;
    let item = ItemRef::Laid(laid.item);
    let source = source_of(rules, laid);
    let world = source.world;
    let block = cache.block(&source);
    block.kept?;
    let tint = match laid.look {
        LaidLook::Part { of } | LaidLook::Against { of } => {
            lifted(rules.view.colours().of_part(of, rules.view.components()), input.palette)
        }
        LaidLook::Table => input.palette.colour(Role::MachineTable),
        LaidLook::Stock => input.palette.colour(Role::MachineStock),
        LaidLook::StockLeft => input.palette.colour(Role::MachineLeft),
        LaidLook::StockWithin => input.palette.colour(Role::MachineWithin),
        LaidLook::Cutter => input.palette.colour(Role::MachineCutter),
        LaidLook::Gouge => input.palette.colour(Role::MachineGouge),
        LaidLook::Fixture => input.palette.colour(Role::MachineFixture),
    };
    let wanted = asked(input.tool_looks, &|asked| asked == item);
    Some(SceneItem {
        item,
        body: None,
        elements: laid.look.offers_elements().then_some(ElementOf::Laid(laid.item)),
        pickable: laid.look.pickable(),
        owner: rules.view.root(),
        above: Vec::new(),
        world,
        standing: Standing::Own,
        look: look_of(tint, Standing::Own, &wanted),
        sheet: Sheetness::Solid,
        built: Arc::clone(&laid.built),
        kinds: laid.kinds.clone(),
        colours: Arc::new(FaceColours::default()),
        // the box where it is drawn: a copy carried before Enter is framed, picked and measured where it goes, as a
        // body a gizmo drags
        kept: placed_span(block.kept, world),
        whole: placed_span(block.whole, world),
        block,
    })
}
