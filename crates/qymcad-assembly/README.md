# qymcad-assembly

Layer: 8 workbenches

## Owns
The Assembly workbench: the work inside an assembly, in 3D. The one job owned here is to say to the program what the
Assembly contributes and when it is the workbench worked in: active in an assembly with no sketch open and no add-on
chosen on the path bar, offered on the path bar in an assembly otherwise, not offered outside one. It contributes its
command rows in the order of the bar (the datum plane, point and axis and the measure, which take the Part's tools by
their codes, the measure reading between parts;
a new part and a new subassembly, each entered at once as one undo step; a component inserted from a file chosen by the
program's chooser; the linear and the circular pattern of components (every number with its "ref."); the mirrored part, following its part or a part of its own; the section of the view; the
joint and the rigid joint on the key J; the grounding; the group, width and tangent mates; the relation), its tools
with their contracts (each contract also run in a subassembly), the press of the view on a body that takes the drag of
a part and the click on a body that takes the gizmo of its component, the panel of joints (the start of a joint, the
new connector, the parts grounded or free, the connectors made on their own, one list of the joints, mates and
relations with what the last solve left of each, the stops of a freedom, and the count of clashes), the switches of
the path bar (the snap the gizmo and the drag step by; the parts of the assemblies above shown in context; the
interference check; the contours of the parts' sketches and the datums of the parts shown; the glyphs of the joints),
its section of the settings (the contours of the parts' sketches shown, the datums of the parts shown, the glyphs of
the joints, the interference check) and its help section; and it paints
the bodies that clash in the colour of a clash while the interference switch is on. The tools stand in modules under
`all`: `components` (the insert of a copy of a part brought from a file, reopened), `pattern`, `mirror`, `section` (the
one section tool of the view under the Assembly's id), `joint` (two anchors on two parts, its kind, values and limits of
its freedoms, the numbers of each end, the play of a freedom over its range), `connector` (one made ahead of the joints
standing on it), `ground`, `group`, `width`, `tangent`, `relation` (the freedoms of two joints tied by a named ratio),
`gizmo` (the arrows and rings of a component, or the drives of the joint placing it) and `drag` (a part pulled with
nothing in hand, or the freedom of the joint holding it led); `interference` and `break_ref` hold no tool. Every change
a tool makes goes out as an operation request; the workbench holds nothing of the document.

## Doors
- `AssemblyBench`, `AssemblyBench::new` - the workbench the program's list of built-in workbenches holds; `new` fails with a `KitFault` when a code of the crate's own data is no code
- `Workbench::id`, `Workbench::kind`, `Workbench::head` of `AssemblyBench` - its id `assembly`, a CAD workbench (`BenchKind::Cad`), its name, icon and help section
- `Workbench::register` of `AssemblyBench` - hands the `Registrar` every tool and its contract, the presses of the view that take the drag and the gizmo, the command rows, the panel, the three path-bar switches, the settings section and the help section; the first fault of the crate's own data refuses the whole workbench
- `Workbench::claims` of `AssemblyBench` - `Claim::Active` in an assembly with no sketch open and no add-on chosen, `Claim::Available` in an assembly otherwise, `Claim::No` outside one
- `Workbench::act` of `AssemblyBench` - the rows that take no tool: a new part, a new subassembly, the chooser of a file to insert and the file chosen
- `Workbench::card` of `AssemblyBench` - none: the card of a component is the program's own
- `Workbench::record_card` of `AssemblyBench` - the card of a joint selected: the value of every slot its kind holds, captioned by what the slot is for the kind
- `Workbench::layouts` of `AssemblyBench` - the glyphs of the joints of the assembly worked in, in the 3D view, at the middle of their ends, drawn and hit from one layout: a click selects a joint, a double click reopens it
- `Workbench::panel`, `Workbench::ui_event` of `AssemblyBench` - the declared panel of joints and what a row of it asks: a part fixed or freed, a rule or connector reopened in its tool or deleted, a freedom put on a stop
- `Workbench::looks` of `AssemblyBench` - the bodies of the clashes painted in the colour of a clash while the interference switch asks for them
- `Workbench::section` of `AssemblyBench` - `SectionUse::None`: a CAD workbench keeps no section of the document
- tool codes `joint`, `connector`, `ground`, `group`, `width`, `tangent`, `relation`, `comp-pattern`, `mirror-part`, `section`, `insert`, `gizmo`, `drag` under the workbench `assembly` - the tools as the registry and a check take them
- `grounding_turned`, `GroundingTurned` - a component's grounding turned over with its words: the one door of the ground tool, the list of grounding and the tick of the card of a component

## Must not
- depend on another workbench, on `qymcad-session`, on `qymcad-shell`, on egui, eframe or wgpu
- depend on `qymcad-words` or `qymcad-occt`: what it reads of the session comes through the door traits (`OpDoor`, `ClipDoor`, `DerivedFacts`)
- change the document except by an `OpRequest` a tool hands to the frame
- hold anything of the document: the workbench is a value that says what it contributes
- run the solver itself: a solve is the rebuild's, and the workbench reads its facts
