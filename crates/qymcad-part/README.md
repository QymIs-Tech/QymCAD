# qymcad-part

Layer: 8 workbenches

## Owns
The Part workbench: the work inside a part, in 3D. The one job owned here is to say to the program what the Part
contributes and when it is the workbench worked in: active in a part with no sketch open and no add-on chosen, offered
on the path bar in a part otherwise, not offered outside a part. It contributes its command rows (one each, in the
order of the bar; every row takes a tool, none presses a button of a tool: the contours of a shape are clicked in the
view), its tools with their contracts (each contract also run one level
down, in a part of an assembly), three cards of the properties (face, edge, vertex; only
the face card holds a row, a datum plane from the face; a datum's card is the window's), two switches of the path bar (the snap the gizmo steps
by; design in context, the neighbouring parts shown as ghosts and a sketch laid on a face of one), its section of the
settings (the length a fresh extrusion starts with, which the extrusion's field reads; a sketch hidden after its first
operation; how a tool waiting for a face sees through the near faces) and its help section. The tools stand in three
groups, one module each: `profile` (a new sketch on a base plane, a datum plane or a planar face, and a sketch moved
onto another plane, or along its own plane by two arrows and a ring, from the menu of its row; extrude and cut,
revolve and sweep of regions of a sketch, the extrusion and the sweep also of flat faces of bodies clicked in the view,
with the picker of regions on the flat sheet; loft through sections; the six
primitives box, cylinder, sphere, cone, torus and prism; the datum plane, axis and point with their handles and the
preview drawn before Enter), `dress`
(fillet by radius or by chord, of the edges picked or by rule - every edge, the outer or the inner edges of a body, kept as a description - a radius per edge, a radius at vertices and at points along the edges, smooth or straight between, its profile circular, conic of a rho or curvature continuous, and chamfer with flat, mitred or blended corners, its first leg on the face chosen, the other side, or flipped edge by edge, along tangent edges or of the edges picked only, of the edges picked or by the same rule, shell, hole, draft, push face, remove face, thicken, face copy, offset surface, replace face, patch,
stitch, trim surface, recognition of a mesh, split body, split face, and the thread with its auger mode) and `body`
(the boolean of two bodies - its tool a body of another part seen in context too -, mirror, the linear and the circular pattern - of the body, or of features picked as rows of
the tree, `body::copied` - a piece of a split made a part, the section of
the view, the measure in 3D, and the move of a body inside its part at the arrows and rings of a gizmo - the command "Move" of the body bar, a Move node reopened by its row). Every
change a tool makes goes out as an operation request; the workbench holds nothing of the document. Every command
borrows the view while it is in hand (the space in front, the flat sheet while contours are picked) and gives it back
whole when it ends. With "In context" on, the axis of a revolution and of a circular pattern takes an edge of another
part. The sweep picks the contour of its path on the bar ("contour 2/3 - pick"), its profile in the view; the loft lists its
sections one by one, each with the pick of its contour and a cross, and "+ Section" decides whether a pick adds one.

## Doors
- `PartBench`, `PartBench::new` - the workbench the program's list of built-in workbenches holds; `new` fails with a `PartFault` when a code of the crate's own data is no code
- `PartFault` - the fault of the crate's own data (a literal the checked type refuses, a thread groove of a contract that is no closed profile), said through `Said` when the workbench is listed, never at use
- `Workbench::register` - hands the `Registrar` every tool and its contract, the command rows, the cards, the two path-bar switches, the settings section and the help section; the first fault of the crate's own data refuses the whole workbench
- `Workbench::claims` - `Claim::Active` in a part with no sketch open and no add-on chosen, `Claim::Available` in a part otherwise, `Claim::No` outside a part
- `Workbench::card` - the rows of a declared card for what is selected in a part
- `Workbench::id`, `Workbench::kind`, `Workbench::head`, `Workbench::section` - the code `part`, a CAD workbench (always on), its name, icon and help section, and no section of its own in the document file
- `Workbench::act`, `Workbench::panel`, `Workbench::ui_event` - answer nothing: every row takes a tool, the Part registers no panel, no row of its cards answers an event

## Must not
- depend on another workbench, on `qymcad-session`, on `qymcad-shell`, on egui, eframe or wgpu
- depend on `qymcad-words` or `qymcad-occt`: the kernel is reached through `qymcad-kernel-port` types and the operations of `qymcad-ops`
- change the document except by an `OpRequest` a tool hands to the frame
- hold anything of the document: the workbench is a value that says what it contributes
- add a command that runs an action by itself: every row of the Part takes a tool or presses a button of the tool in hand
