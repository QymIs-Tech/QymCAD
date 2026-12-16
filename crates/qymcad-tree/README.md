# qymcad-tree

Layer: 6 session

## Owns
What the tree of a document and the property cards beside it say, read from one revision and its derived data, as
phrases and kinds the window draws. The rows: which rows the tree of the context worked in holds, in which group and
order (a part shows its bodies that are built, not consumed and solid, then its sketches, datums and operations; an
assembly its sketches, datums and operations, then its components, a pattern of components or the mirror of a part
where its source stands, with the source, told by a glyph of its own, and the copies or the image under it), what each
row says (glyph, words, red or yellow with the rebuild's words, switched off or past the rollback bar, the part a
clone repeats), the rows under the Origin and the kept files of the imports, where the rollback bar stands, and the order a Shift range runs in. An operation reads as what it does with its main numbers
("Extrude h=8"), the numbers the revision's evaluation worked out, passed as number arguments for the words crate to
write; a body reads the name the document keeps for it, else the one it gets when first built. The requests a row
makes: the entries of an operation's menu (rollback bar, switch off and on, move up and down), a new sketch on a base
plane, the acceptance of references the rebuild found by place, and what a switch, a pick or a number on a datum's card
asks. The words before a delete and what deleting a body takes. The cards of a component, a body, an operation, a
sketch (with its line of degrees of freedom) and a datum plane, axis or point. No egui and no words, no state between
frames.

## Doors
- `TreeInput`, `Facts::of`, `Facts::is_piece`, `Facts::bodies_of`, `PartBody`, `MadeBody` - what the tree is drawn from: the revision, its numbers, the context worked in, the bodies and node marks of the derived data; whether a body is a piece that may become a part; the bodies of a part (a part whose bodies stand apart is marked)
- `rows`, `TreeRow`, `TreeRow::stands`, `Group`, `Shows`, `Mark` - the rows of the context, top to bottom, each with its group, what it stands for, what it picks and the rebuild's mark; a part worked in with its neighbours shown (`TreeInput` carries the scene's `Neighbours`) lists them under `Group::Context`, each a row of `Shows::Around` whose tick hides it around that part
- `look`, `RowLook`, `Glyph`, `Tail`, `Building`, `CloneMark` - what a row says: glyph, words, what follows them, whether it builds, the part a clone repeats
- `built_above_bar` - how many rows of operations the rollback bar leaves built above it
- `RowsInOrder::of`, `RowsInOrder::of_picks` - the order a range picked with Shift runs in: the rows of the tree, the items of a list
- `origin_rows`, `OriginRow` - the three base planes and the origin point under the Origin, each with the request a click makes and the base plane a tool in hand that takes a plane is given
- `sketch_on_base_plane` - the request of a new sketch on a base plane of a part, at the plane's origin
- `source_rows`, `SourceRows`, `SourceRow` - the kept files of the imports the level worked in shows (the root every one, an assembly or a part the files read inside it), their sizes in words and the file a click brings in again
- `body_names`, `body_words` - what every body is called: the kept name, else the one it gets when first built
- `node_menu_request`, `NodeMenu` - the request an entry of an operation's row menu makes (the rollback bar of the row's part here, above, cleared; switch off or on; move up or down)
- `deletion`, `Deletion`, `DeleteQuestion` - what a delete of the records and bodies selected takes (the own body of
  a node by the earliest node of its chain, a boolean walked through its base, the walk stopping at a further piece of
  a cut and at a split; every piece of a split and a further piece of a cut alone; a copy of a pattern of components
  with its pattern) and the words before it: what goes and what is built on it
- `component_card`, `ComponentCard`, `CardRef`, `RefKind`, `Naming`, `Standing`, `Placed` - the card of a picked component: name, whether worked in, counts, whether placed in a parent and grounded there, references to the faces, edges, vertices, bodies and sketches of other components (where it stands as seen is the assembly's derived data, `Placements::placement_of`)
- `body_card`, `BodyCard` - the card of a picked body: name, maker, users, size, triangle count
- `node_card`, `NodeCard`, `CardNumber`, `Editing`, `node_words` - the card of a picked operation: kind, name, what it is built on and what is built on it, state, numbers
- `sketch_found`, `SketchFound` - what the last rebuild says of a picked sketch's node (its yellow words, the request that accepts what it found by place), under the Sketch workbench's card
- `accept_found` - the request that accepts the references the rebuild of an operation found by place
- `plane_card`, `PlaneCard`, `PlaneFrom`, `axis_card`, `AxisCard`, `AxisFrom`, `point_card`, `PointCard`, `DatumAt` - the cards of a picked datum plane, axis and point
- `datum_change`, `DatumChange`, `PlaneChange`, `PlaneAt`, `AxisChange`, `Through` - the request a switch, a base plane, a face picked for a plane, the points of an axis, a plane given outright or an axis set along a world axis on a datum's card makes
- `axis_points`, `PointChoice` - the datum points a datum axis may run through

## Must not
- depend on egui, eframe, wgpu or `qymcad-words`: rows and cards are phrases and kinds, the window says and draws them
- change the document: a menu entry, a delete or a card change is an `OpRequest` the window sends to the session
- write the digits of a number itself: a length or an angle goes out as its argument, the words crate writes it
- keep state between frames: everything is read from the revision asked
