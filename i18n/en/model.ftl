### The words of the model: names of records and operations, the step names of undo, refusals of the document,
### the rebuild, files, the session and the scene.
### Keys on the left are IDs - do not translate them. Values on the right are what the user sees.

## qymcad-doc - the names of records and of kinds of operation

# The words of a kind of record that has no name of its own.
record-external-ref = Reference to another part
record-sketch-point = Sketch point
record-sketch-curve = Sketch curve
record-constraint = Constraint
record-figure = Figure
record-sketch-pattern = Sketch pattern
record-sketch-mirror = Sketch mirror
record-text = Text
record-note = Note
record-projection = Projection
record-offset = Offset
record-contour = Contour

# A name the program made: the kind of the record as it stands, and its number ("Revolute 2").
name-auto-kind = { $kind } { $ordinal }
name-auto-sketch = Sketch { $ordinal }
name-auto-part = Part { $ordinal }
name-auto-assembly = Assembly { $ordinal }
name-auto-body = Body { $ordinal }
name-auto-node = Operation { $ordinal }
name-auto-plane = Plane { $ordinal }
name-auto-point = Point { $ordinal }
name-auto-axis = Axis { $ordinal }
name-auto-joint = Joint { $ordinal }
name-auto-connector = Connector { $ordinal }
name-auto-mate = Mate { $ordinal }
name-auto-relation = Relation { $ordinal }
name-auto-comp-pattern = Component pattern { $ordinal }
name-auto-param = Parameter { $ordinal }

# The name of a kind of operation of the timeline.
feature-sketch = Sketch
feature-plane = Plane
feature-point = Point
feature-axis = Axis
feature-prism = Extrusion
feature-revolve = Revolution
feature-sweep = Sweep
feature-loft = Loft
feature-primitive = Primitive
feature-fillet = Fillet
feature-chamfer = Chamfer
feature-shell = Shell
feature-draft = Draft
feature-hole = Hole
feature-thread = Thread
feature-auger = Auger
feature-push-face = Push face
feature-remove-face = Remove face
feature-thicken = Thicken
feature-face-copy = Face copy
feature-offset-surface = Offset surface
feature-surface-replace = Replace face
feature-patch = Patch
feature-stitch = Stitch
feature-trim = Trim surface
feature-split-face = Split faces
feature-split-body = Split body
feature-mirror = Mirror
feature-linear-array = Linear pattern
feature-circular-array = Circular pattern
feature-body-boolean = Combine bodies
feature-move = Move
feature-piece = Piece of a part
feature-mirror-part = Mirrored part
feature-instance = Copy of a part
feature-comp-pattern = Component pattern
feature-import = Import
feature-mesh-piece = Mesh from a file
feature-mesh-solid = Solid from a mesh
feature-mesh-recognised = Recognised mesh

# Refusals of the document.
value-not-clearable = This value cannot be left empty: the item needs it. Type a value instead.
world-no-place = This item has no place in space, so it cannot be shown or measured in the viewport.

## qymcad-ops - the step names of undo, one per request

# Sketch
op-sketch-replace-seat = Move sketch "{ $name }" to another plane
op-sketch-plane-where-it-stands = Make a plane where the sketch stands
op-sketch-set-origin = Move sketch "{ $name }" on its plane
op-sketch-note = Place a note
op-sketch-make-driving = Make the dimension driving
op-sketch-make-driven = Make the dimension a reference
op-sketch-cut-at-crossing = Cut two curves where they cross
op-sketch-power-trim = Trim along a path
op-sketch-corner-size = Change the size of a corner
op-sketch-scale = Scale curves
op-sketch-pattern-delete = Delete a pattern of curves
op-sketch-projection-release = Release a projection
op-sketch-projection-remove = Remove a projection
op-sketch-projections-lay = Lay the projected edges
op-sketch-figure-size = Change the size of a figure
op-sketch-accept-found = Accept the plane found for sketch "{ $name }"
op-sketch-reference-point = Place a reference point
op-sketch-switch-dimension = Switch a dimension
op-sketch-move-note = Move a note
op-sketch-node-tangent = Change the tangent of a spline node
op-sketch-stitch = Stitch close points
op-sketch-move-to-component = Move sketch "{ $name }" to another component

# Assembly
op-new-part = New part
op-new-assembly = New assembly
op-clone-component = Duplicate "{ $name }"
op-show-component = Show "{ $name }"
op-hide-component = Hide "{ $name }"
op-show-in-context = Show "{ $name }" in context
op-hide-in-context = Hide "{ $name }" in context
op-refused-not-around = Only a part of the same assembly can be shown or hidden around a part in context
op-add-to-context = Add "{ $name }" to the context
op-remove-from-context = Remove "{ $name }" from the context
op-refused-not-in-context = This component was not added to the context
op-refused-in-context-already = This component is already in the context or holds the part
op-show-all-components = Show all components
op-hide-all-components = Hide all components
op-change-joint = Change joint "{ $name }"
op-change-connector = Change connector "{ $name }"
op-delete-connector = Delete connector "{ $name }"
op-change-mate = Change mate "{ $name }"
op-change-relation = Change relation "{ $name }"
op-change-comp-pattern = Change pattern "{ $name }"
op-delete-comp-pattern = Delete pattern "{ $name }"
op-add-external-ref = Reference another part from "{ $name }"
op-remove-external-ref = Remove the reference of "{ $name }"

# Operations of the timeline
op-change-node = Change "{ $name }"
op-datum-where-it-stands = Fix "{ $name }" where it stands
datum-here-never-placed = The datum was never placed: there is no place to fix it at. Pick its support again.
op-move-body = Move a body
op-delete-body = Delete body "{ $name }"
op-accept-found-by-place = Accept the references found for "{ $name }"
op-set-body-look = Change the look of a body
op-reorder-node = Reorder "{ $name }"
op-set-fill = Change the regions of "{ $name }"

# Values and parameters
op-add-param = New parameter "{ $name }"
op-rename-name = Rename "{ $from }" to "{ $to }"
op-set-named-value = Change "{ $name }"
op-set-value = Change a value
op-name-value = Name a value "{ $name }"
op-unname-value = Remove the name "{ $name }"
op-clear-named-value = Clear "{ $name }"
op-clear-value = Clear a value

# The document
op-set-meta = Change the project properties
op-set-units = Units: { $units }
op-date-created = Date the document
op-free-contour-offset = Offset a contour
op-free-contour-mirror = Mirror a contour
op-free-contour-row = Make a row of a contour
op-free-contour-combine = Combine two contours
op-free-contour-move = Move a contour
op-free-contour-turn = Rotate a contour
op-free-contour-scale = Scale a contour
op-free-contour-delete = Delete contours
units-millimetre = Millimetres
units-inch = Inches

# Files, clipboard and batches of steps
op-land-import = Import "{ $file }"
op-land-drawing = Import the drawing "{ $file }"
op-rescale-import = Change the scale of "{ $file }"
op-remove-source = Remove the file "{ $file }"
op-graft-part = Insert a library part
op-paste-components = { $count ->
    [one] Paste one component
   *[other] Paste { $count } components
}
op-move-components = { $count ->
    [one] Move one component here
   *[other] Move { $count } components here
}
op-paste-sketch = Paste a sketch
op-paste-feature = Paste an operation
op-paste-geometry = { $count ->
    [one] Paste one curve
   *[other] Paste { $count } curves
}
op-move-geometry = { $count ->
    [one] Move one curve here
   *[other] Move { $count } curves here
}
op-batch = Several steps
op-batch-steps = { $steps }

## qymcad-ops - captions of the numbers of an operation

f-step-x = Step X
f-step-y = Step Y
f-step-z = Step Z
f-step-along = Step along the edge
f-step2-x = Step 2 X
f-step2-y = Step 2 Y
f-step2-z = Step 2 Z
f-step2-along = Step 2 along the edge
f-step3-x = Step 3 X
f-step3-y = Step 3 Y
f-step3-z = Step 3 Z
f-step3-along = Step 3 along the edge
f-scale = Scale
f-move-x = Move X
f-move-y = Move Y
f-move-z = Move Z
f-turn-x = Turn about X
f-turn-y = Turn about Y
f-turn-z = Turn about Z
th-starts = Starts
part-at-x = Position X
part-at-y = Position Y
part-at-z = Position Z
part-dir-x = Direction X
part-dir-y = Direction Y
part-dir-z = Direction Z

## qymcad-ops - refusals of the sketch

sketch-shape-no-size = The shape has no size: its points fall together, or lie on one line. Drag the points apart and try again.
sketch-pattern-too-large = A pattern of { $count } instances is more than the program lays. Lower the counts.
sketch-pattern-no-direction = The picked item gives no direction for the pattern row. Pick a straight line of the sketch that no pattern laid.
sketch-pattern-no-path = The picked curves make no single path. Pick curves joined end to end, none of them laid by a pattern.
sketch-mirror-no-axis = The picked item gives no line to mirror about. Pick a straight line or an axis.
sketch-corner-not-two-curves = There is no corner here: two curves must end at one point. Pick two curves that meet at their ends.
sketch-corner-straight-joint = The curves join along one straight line: there is no corner to round or bevel.
sketch-corner-straight-passed = { $count ->
    [one] One joint is straight and was passed over: there is no corner there.
   *[other] { $count } joints are straight and were passed over: there is no corner there.
}
sketch-corner-does-not-fit = The rounding or bevel does not fit the corner, so none of the corners was changed. Make the value smaller.
sketch-not-a-corner = This curve is not a rounding or a bevel of a corner, so it has no corner size.
sketch-figure-size-kind = This size belongs to another kind of figure.
sketch-no-crossing = The curves do not cross.
sketch-extend-meets-nothing = Extended, the curve meets nothing. Draw a curve for it to reach, or pick another end.
sketch-extend-end-joined = This end is joined to another curve: extending it would tear the joint. Pick a free end.
sketch-break-at-end = A break at the end of a curve cuts nothing. Pick a point inside the curve.
sketch-frame-point = The origin and the axes of the sketch cannot be moved or deleted.
sketch-nothing-chosen = Nothing is selected. Select the curves or points to work on.
sketch-constraint-redundant = The sketch already holds this: the constraint would add nothing.
sk-place-held = The constraints of the sketch hold it elsewhere. Remove the constraint that holds it, or type another place.
sketch-constraint-conflicts = The constraint contradicts the constraints and dimensions already in the sketch. Remove one of them, change a value, or make a dimension a reference.
sketch-constraint-measures = This is a dimension, not a constraint. Add it with the dimension tool.
sketch-dimension-measures-nothing = This constraint measures nothing, so it cannot be a dimension.
sketch-not-a-dimension = This constraint is not a dimension.
sketch-reference-no-place = The curve has no such place. Pick the middle of a line or an arc, or a quadrant the curve reaches.
sketch-reference-held = A point already stands there. Use that point.
sketch-dimension-no-switch = This dimension cannot be switched that way.
sketch-not-a-spline-node = This point is not a node of the spline.
sketch-move-same-component = The sketch is already in that component.
sketch-move-on-face = A sketch on a face of a body stays in the component of that body.
free-contour-gone = The contour is no longer in the document.
free-contour-broken = The curves of the contour do not join. Delete the contour and draw it again.
free-contour-not-closed = The contour is open. Select a closed contour.
free-contour-combine-itself = Select two different contours.
sketch-constraint-same-point = A constraint cannot tie a point to itself. Pick two different points.
sketch-text-empty = The text is empty. Type at least one letter.
sketch-note-empty = The note is empty. Type at least one letter.
sketch-too-few-points = At least two points are needed.
sketch-seat-face-of-own-part = This face belongs to the part of the sketch itself, not to another part.
sketch-seat-face-of-other-part = This face belongs to another part. Pick it as a face of another part, so the sketch keeps a reference to it.
sketch-seat-plane-of-other-part = This datum plane belongs to another part. Pick a plane of the sketch's own part, or a face of another part.
sketch-seat-built-on-it = The sketch cannot read what is built from it. Pick another face, plane or body.
sketch-projections-nothing-to-lay = There is nothing to lay: every projected edge already has its curve, or nothing is built for them yet.
sketch-scale-of-nothing = A factor of 1 changes no size. Type a larger or a smaller one.
sketch-rebind-unknown = The sketch does not hold the item named here. Pick it again.
sketch-circle-touches-two = A circle touching curves needs exactly two curves. Pick two.
sketch-arc-not-at-end = The arc must start at an end of a curve. Pick the end of a line or an arc.
sketch-value-not-reached = The sketch cannot reach this value: the geometry gives way before it. Try a value closer to the current one, or remove a constraint that holds the geometry back.
sketch-does-not-solve = The sketch cannot be solved as asked. Undo the last change, or remove a constraint or dimension that holds the geometry back.
name-empty = The name is empty. Type a name.
name-taken-here = The name { $name } is taken here already. Type another name.

## qymcad-ops - refusals of operations of the part

array-step-zero = The step is zero, so all copies would stand in one place. Set a step.
array-of-one = A pattern of one instance is the body alone. Set a count of two or more.
pattern-too-large = A pattern of { $asked } instances is past the limit of { $limit }. Lower the counts.
feature-same-body-twice = The same body is picked twice. Pick a different body.
feature-source-not-part = The source must be a part.
feature-source-own-part = A part cannot take its body from itself. Pick another part.
piece-of-own-part = This body is already a body of this part. Pick a body of another part.
feature-needs-part = This operation works in a part. Open a part, or create one.
feature-body-of-other-part = The operation reads a body of another part. A part is built only on its own bodies: pick a body of this part.
feature-record-held = Another operation already holds this item.
feature-change-other-kind = The change is of another kind of operation than this one.
feature-no-profile = No region is picked. Click a closed contour of a sketch.
fill-not-profiled = This operation takes no regions.
fill-empty = No region is picked. Pick at least one region.
split-body-needs-two-pieces = The split leaves the body whole. Place the plane or the face so it crosses the body.
stitch-needs-two-sheets = Stitching needs at least two surfaces. Pick another surface.
revolve-axis-square-to-plane = The axis is square to the plane of the sketch, so the profile would turn in its own plane. Pick an axis that lies in the plane of the sketch.
sweep-path-in-profile-sketch = The path lies in the sketch of the profile. Draw the path in another sketch, across the profile.
loft-needs-two-sections = A loft needs at least two sections.
loft-sections-share-sketch = Two sections lie in one sketch. Each section of a loft must come from its own sketch.
torus-tube-not-under-ring = The tube radius must be smaller than the ring radius.
delete-piece-alone = This body is the operation's own body. Delete the operation instead.
delete-piece-last = This is the last piece left. Delete the operation instead.
accept-name-not-held = The operation does not hold the reference named here. Pick it again.
datum-axis-direction-zero = The direction is zero. Set at least one of X, Y and Z.
datum-axis-points-same = The axis needs two different points.
datum-assembly-on-body = In an assembly, a datum is placed on a face, an edge or a vertex of one of its parts, on a base plane, on another datum or by values. Pick one of these.
datum-assembly-part-elsewhere = The face, edge or vertex lies on a part outside this assembly. Pick one on a part placed in it.
datum-placed-from-itself = A datum cannot be placed from itself. Pick another reference.
datum-base-built-on-it = The datum cannot stand on what is built from it. Pick another face, edge or datum.
rebuild-face-off-profile = The face does not lie on the plane of the other regions of the profile. Pick a face on that plane.
rebuild-sketch-off-profile = The regions of { $sketch } do not lie on the plane of the other regions of the profile. Pick regions on that plane.
profile-region-off-plane = The region does not lie on the plane of the other regions of the profile. Pick a region on that plane.
rebuild-face-no-outline = The outline of the face closes into no region. Pick another face.
rebuild-face-not-flat = The face is not flat. Pick a flat face.
hole-recess-not-wider = The recess { $recess } is not wider than the hole { $hole }. Set the recess wider than the hole.
thread-pitch-too-small = A pitch of { $pitch } is too small.
thread-too-many-turns = { $turns } turns is too many: at most { $limit }. Increase the pitch or shorten the thread.
auger-flight-not-under-pitch = A flight { $thickness } thick does not fit a pitch of { $pitch }. Make the flight thinner than the pitch.
helix-run-outs-past-length = The run-outs together ({ $ends }) are longer than the thread ({ $length }). Shorten the run-outs or lengthen the thread.

## qymcad-ops - refusals of the assembly

connector-anchor-outside-owner = The connector is placed on geometry outside its component. Pick geometry of the component itself.
connector-axis-no-direction = A point gives no direction. Pick an edge, an axis or a face for the axis of the connector.
joint-connector-taken = This connector already belongs to another joint. Pick another place.
joint-outside-active-assembly = This component is outside the assembly being edited. Open the assembly that holds both components, or pick a component inside this one.
joint-one-connector = Both sides of the joint are the same connector. Pick a second one.
joint-same-part = Both sides are on the same component. Pick a second component.
joint-owner-inside-other = One component stands inside the other. Join components that stand side by side.
copy-insides-in-source = This is a copy of a sub-assembly: what it holds is edited in the source.
joint-in-a-copy = This is a copy of a sub-assembly: its joints and mates are edited in the source.
joint-same-subassembly = Both components are inside one subassembly. Open that subassembly and join them there.
joint-as-built-not-finite = The arrangement as built holds a number that is not finite. Move the components and try again.
mate-change-other-kind = A mate cannot change its kind. Delete it and make a new one.
width-mate-not-distinct = The two walls and the tab must be three different places.
tangent-mate-needs-faces = A tangent mate needs faces. Pick a face of each component.
relation-same-slot = Both sides of the relation are the same motion. Pick a second one.
relation-needs-one-joint = This relation ties two motions of one joint. Pick both on the same joint.
relation-needs-two-joints = This relation ties the motions of two joints. Pick the second on another joint.
relation-slot-not-free = A rigid joint has no motion to tie. Pick a joint that moves.
relation-needs-turn = This motion is not a turn. Pick a joint that turns.
relation-needs-travel = This motion is not a travel. Pick a joint that slides.
comp-pattern-source-fixed = The source of a pattern cannot be changed. Delete the pattern and make a new one.
comp-pattern-too-many = A pattern of { $count } instances is past the limit of { $limit }. Lower the counts.
external-ref-own-part = The face belongs to the part itself: there is nothing to reference.
external-ref-own-sketch = The sketch belongs to the part itself: there is nothing to reference.
external-ref-exists = This reference already exists.
external-ref-face-not-known = The place of the referenced face is not known: the part it is on is not built. Rebuild the part, then try again.
external-ref-sketch-not-known = The place of the referenced sketch is not known: the component it is in is not built. Rebuild it, then try again.
external-ref-edge-not-known = The place of the referenced edge is not known: the part it is on is not built. Rebuild the part, then try again.
component-placement-not-finite = The placement holds a number that is not finite. Type the position again.
component-clone-part-only = Only a part is cloned. Select a part, not an assembly.
component-already-there = The component is already in this assembly.
component-after-itself = A component cannot be placed after itself.
component-not-sibling = The two components stand in different assemblies. Pick a component of the same assembly.
group-too-few = Pick at least two components to group.
group-parents-differ = The components stand in different assemblies. Pick components of one assembly.
pull-nothing-moved = Nothing was moved.
pull-component-twice = The same component is moved twice in one drag.
mirror-source-no-body = There is nothing to mirror: no part with a body stands in it. Pick a part or a sub-assembly holding one.
mirror-into-its-source = A component cannot be mirrored into itself. Pick an assembly outside it.
mirror-image-placed-by-plane = This is the mirror of a sub-assembly: it stands where the plane puts it. Change the plane of the mirror.
mirror-apart-one-body = A part of several bodies is mirrored as a part of its own only as clones. Tick Create clones, or mirror a part of one body.
mirror-plane-not-finite = The mirror plane holds a number that is not finite. Pick the plane again.
mirror-pattern-not-laid = A pattern of components inside the sub-assembly cannot be laid in the mirror: its axis stands nowhere, or its angle is a formula too deep to turn the other way. Mend the axis or the angle of the pattern, then mirror again.
clone-pattern-not-laid = A pattern of components inside the sub-assembly cannot be laid in its copy: its axis stands nowhere. Mend the axis of the pattern, then change the count of the copies again.

## qymcad-ops - refusals of files, the clipboard and batches

land-drawing-no-sketch = The drawing could not be placed: no sketch was made for it.
land-drawing-empty = The drawing holds no curve.
land-drawing-curve-not-finite = A curve of the drawing holds a number that is not finite. The file is damaged.
land-rescale-reads-nothing = Nothing in the model reads this file, so there is nothing to scale.
land-import-empty = The file brings nothing in.
land-import-tree-broken = The structure of the file does not hang together: a part names a parent or a repeated part it does not hold.
land-import-solid-missing = The solid named is not in the file.
paste-feature-not-on-face = The operation cannot be pasted here. Select the face to place it on, then paste.
paste-components-none = The clipboard holds no component.
paste-cut-into-itself = Cut components cannot be pasted into themselves. Pick another assembly.
paste-geometry-empty = Nothing to paste: no curve is picked.
clip-let-go-numberless = What was copied is not kept: a size of it has no value, so it cannot be pasted into another document.
clip-let-go-operation = The copied operation is not kept: an operation is pasted only in its own document.
paste-geometry-not-finite = The place of the paste holds a number that is not finite. Paste again.
paste-geometry-loose = A copied curve names a point that was not copied. Copy the curves with their ends.
paste-sketch-not-made = The sketch could not be made for the paste.
clip-nothing-picked = Nothing is selected to copy.
batch-empty = There is no step to run.
batch-made-step-not-before = A step reads a value made by a later step.
batch-made-record-missing = A step names a point or a curve an earlier step did not make.
batch-made-body-missing = A step names a body an earlier step did not make.

## qymcad-rebuild - what a reference names, in a message about the reference

rebuild-what-anchor = Connector place
rebuild-what-axis-edge = Axis edge
rebuild-what-axis-face = Axis face
rebuild-what-axis-vertex = Axis vertex
rebuild-vertex = Vertex
rebuild-what-plane-face = Face of the plane
rebuild-what-point-vertex = Vertex of the point
rebuild-what-projected-edges = Projected edges
rebuild-what-projected-face = Projected face
rebuild-what-reference = Reference
rebuild-what-sketch-face = Face of the sketch
rebuild-what-fillet-edges = Fillet edges
rebuild-what-fillet-vertex = Fillet vertex
rebuild-what-fillet-face = Fillet reference face
rebuild-what-chamfer-edges = Chamfer edges
rebuild-what-chamfer-face = Chamfer reference face
rebuild-what-shell-faces = Shell faces
rebuild-what-draft-faces = Draft faces
rebuild-what-draft-neutral = Neutral plane
rebuild-what-hole-face = Hole face
rebuild-what-rim = Rim edge
rebuild-what-push-face = Pushed face
rebuild-what-removed-faces = Removed faces
rebuild-what-thicken-face = Thickened face
rebuild-what-up-to-face = Face to extrude up to
rebuild-what-path-edges = Path edges
rebuild-what-cut-face = Face of the cutting plane
rebuild-what-copied-faces = Copied faces
rebuild-what-offset-faces = Offset faces
rebuild-what-replaced-faces = Replaced faces
rebuild-what-patch-edges = Patch edges

## qymcad-rebuild - the rebuild and its refusals

rebuild-found-by-place = A reference of this operation was not found by its name and was taken by its place. Check that the right face or edge is taken, then accept it in the properties, or pick it again.
rebuild-contours-lost = { $lost } of the { $asked } contours of this operation lost their curves in the sketch and were left out; it is built from the rest. Open it and pick the regions again.
rebuild-sketch-seat-lost = The face or the plane of this sketch is not found: the sketch stands where it stood last. Open it and put it on another face or plane.
rebuild-seat-aside = What this stands on is not built now - past the rollback bar, switched off or refused: it stands where it stood last, and goes back onto it once it is built.
rebuild-rebuilt-otherwise = Body { $body } of this operation now comes out otherwise than the file saved it: its volume is { $now } mm³, the file kept { $saved } mm³. Check the operation and what it stands on.
rebuild-saved-body-gone = The file kept body { $body } of this operation ({ $saved } mm³), and the operation no longer makes it. Check the operation and what it stands on.
rebuild-body-not-saved = This operation now makes body { $body } ({ $now } mm³), which the file did not keep. Check the operation and what it stands on.
rebuild-cache-nothing-derived = There is no built model to keep yet.
rebuild-cache-unwritten = The built model could not be kept beside the project. The next opening rebuilds it, which takes longer.
rebuild-cache-unreadable = The built model kept beside the project could not be read. It is rebuilt.
rebuild-cache-version = The built model kept beside the project was written by another version ({ $got }). It is rebuilt.
rebuild-cache-other-document = The built model kept beside the project belongs to another document. It is rebuilt.
rebuild-cache-body-broken = A body of the built model kept beside the project is damaged. It is rebuilt.
rebuild-body-key-too-large = Operation { $node } cannot be built: its number is too large. Save the project and report the problem.
rebuild-input-gone = Something this operation reads ({ $id }) is no longer in the document. Edit the operation and pick it again.
rebuild-input-other-part = The operation reads a body of another part (operation { $node }). A part is built only on its own bodies: pick a body of this part.
rebuild-no-part-body = The part has no body here yet for this operation to work on. Start with an operation that makes a body.
rebuild-input-not-built = A body this operation reads is not built (operation { $node }). Mend that operation first.
rebuild-not-repeatable = The pattern cannot repeat operation { $node }: it makes no body. Pick operations that make a body: a hole, a cut, a boss.
rebuild-part-has-no-body = The part this copy repeats has no body (part { $part }). Mend that part first.
rebuild-datum-not-placed = A datum this operation reads could not be placed ({ $datum }). Mend that datum first.
rebuild-part-not-placed = The part an edge is projected from ({ $part }) stands nowhere in this assembly: { $why }
rebuild-edge-not-round = The edge is not a circle. Pick a round edge.
rebuild-chord-at-vertices = A rounding by a chord takes no radii at vertices. Round by the radius, or remove the radii at vertices.
rebuild-legs-with-law = A rounding of two legs lays each leg at one size along every edge: it takes no radii at vertices, at points or of edges, no chord, no full round and no span of an edge. Round with equal legs, or remove them.
# A fillet refusal: radii of edges with a chord or radii at vertices.
rebuild-edge-radii-mixed = A fillet whose edges have radii of their own takes no chord and no radii at vertices or points. Untick Radius per edge, or round by the radius and remove the radii at vertices and points.
# A refusal of a fillet whose span of each edge ends where it starts or before it.
rebuild-span-backwards = The span of each edge of the fillet ends where it starts or before it: set its end past its start.
# A refusal of a partial fillet whose edge is given a span of its own twice.
rebuild-edge-span-twice = An edge of the fillet is given a span of its own twice: keep one of them.
# A fillet refusal: one edge given a radius of its own twice.
rebuild-edge-radius-twice = One edge of the fillet is given a radius of its own twice. Give it one radius.
rebuild-edge-size-twice = One edge of the chamfer is in two sets of a size of their own. Keep it in one set.
rebuild-edge-turned-twice = One edge of the chamfer is flipped twice. Flip it once.
rebuild-edge-set-off-edges = An edge given a size of its own is not among the edges of the blend. Pick it for the blend, or take its size away.
rebuild-point-off-edges = A point of the fillet stands on an edge it does not round. Pick that edge for the fillet, or take the point off.
rebuild-points-at-one-share = Two points of the fillet stand at one place of an edge. Move one of them, or take it off.
rebuild-face-not-round = The face gives no axis: it is not a cylinder, a cone, a sphere or a torus. Pick a round face.
rebuild-axis-points-meet = The two points of the axis stand in one place. Pick two different points.
rebuild-contour-not-region = The picked contour ({ $contour }) encloses no region as the curves now stand. Close the contour, or pick another one.
contour-lost-waits = The contour is lost: its curves, or its text, were deleted in the sketch. Pick another one.
contour-lost-not-drawn = The contour is lost: a curve of it was turned into a construction aid. Turn the curve back into geometry, or pick another contour.
contour-lost-opens = The contour does not close, so it makes no region. Close it in the sketch, or pick another one.
contour-lost-letter = The letter is lost: its text was turned into a construction aid or rewritten. Pick another letter.
rebuild-contour-not-chain = The curves of the contour ({ $contour }) do not run end to end. Join their ends.
rebuild-curve-unreadable = A curve of the sketch ({ $curve }) has a point missing or no size. Delete it or draw it again.
rebuild-no-lone-points = The sketch has no lone point to place a hole at. Draw a point in the sketch.
rebuild-no-contour = The operation takes no contour. Pick a closed contour of a sketch.
rebuild-sketch-not-placed = The plane of the sketch ({ $sketch }) could not be placed. Edit the sketch and pick its plane again.
rebuild-import-not-read = The imported file ({ $source }) was not read. Rebuild the model.
rebuild-import-format = The imported file ({ $source }) is not of a format that holds exact solids. Import it as a mesh.
rebuild-solid-not-in-file = The file holds { $solids ->
    [one] one solid
   *[other] { $solids } solids
}, and solid { $solid } is not among them. Import the file again.
rebuild-mesh-piece-unread = The mesh of the imported file ({ $source }) could not be read. Import the file again.
rebuild-mesh-body = This body is a mesh ({ $node }), and the operation needs exact surfaces. Turn the mesh into a body with the Recognise tool first.
rebuild-mesh-not-united = Copies of a mesh are not united into one body. Make the copies new bodies.
rebuild-pattern-too-large = A pattern of { $asked } instances is more than the program builds. Lower the counts.
rebuild-parcel-lost = A part of the rebuild running in the background was lost. It is built again on the next rebuild.
rebuild-anchor-not-placed = A connector could not be placed on its geometry ({ $connector }). Edit the connector and pick its place again.
rebuild-mate-not-solvable = This mate cannot hold between the surfaces it names ({ $mate }). Pick other faces.
rebuild-foreign-face-unheld = The sketch ({ $sketch }) stands on a face of another part, and the reference to that face was removed. Pick the plane of the sketch again.
rebuild-foreign-edge-unheld = The axis of { $node } lies along an edge of another part, and the reference to that edge was removed. Pick the axis again.
rebuild-foreign-face-read-unheld = { $node } reads a face of another part, and the reference to that face was removed. Pick the face again.
rebuild-foreign-face-read-unplaced = { $node } reads a face of another part, and the place of one of the two parts is not known.
rebuild-foreign-body-unheld = { $node } takes a body of another part as its tool, and the reference to that body was removed. Pick the body again.
rebuild-foreign-body-unplaced = { $node } takes a body of another part as its tool, and the place of one of the two parts is not known. Place both parts, then rebuild.
rebuild-foreign-sketch-unheld = { $node } is built from a sketch of another part, and the reference to that sketch was removed. Pick the sketch again.
rebuild-foreign-sketch-unplaced = { $node } is built from a sketch of another part, and the place of one of the two parts is not known, or it takes sketches of two other parts. Place both parts, or take the sketches of one part.
rebuild-foreign-edge-unplaced = The axis of { $node } lies along an edge of another part whose place in the assembly is not known yet. Place both parts, then rebuild.

## qymcad-notice - what is said when a rebuild ends

rebuild-panicked = The rebuild stopped on an internal fault. The model is shown as it was. Save the project and report the problem.
rebuild-not-run = The rebuild did not run: { $why }
rebuild-node-failed = An operation was not built: { $why }
rebuild-nodes-failed = { $count ->
    [one] One operation was not built. The red one in the timeline says why.
   *[other] { $count } operations were not built. The red ones in the timeline say why.
}
rebuild-found-by-place-count = { $count ->
    [one] One reference was found by its place, not by its name. Check the result.
   *[other] { $count } references were found by their place, not by their name. Check the result.
}
# A fault: a grounded part lies inside a sub-assembly a joint moves; $part is its name.
asm-grounded-inside-moving = { $part } is grounded but lies inside a sub-assembly a joint moves: it holds still against its neighbours and travels with the sub-assembly. To fix it in the world, ground the sub-assembly itself.
# Said when the rebuild of an edit stopped on an internal fault and the edit was taken back.
session-rebuild-failed-undone = The rebuild stopped on an internal fault, and "{ $what }" is taken back. Redo brings it back; save the project and report the problem.

## qymcad-session - jobs, files and the clipboard

session-op-done = Done: { $what }
session-projection-ties-dropped = An edge projected into { $name } is a curve of another kind now, and these no longer fit it, so they were removed: { $ties }. Put new ones on the curve if they are needed.
session-undone = Undone: { $what }
session-redone = Redone: { $what }
session-sketch-undo-floor = The sketch has no earlier step to undo. To undo the steps before it, finish the sketch
session-context-left = The subassembly being edited is gone. Editing goes on in the assembly above it.
session-context-left-part = The part being edited is gone. Editing goes on in the assembly above it.
session-context-gone = This component is no longer in the document.
session-context-not-here = This component does not stand directly in the assembly being edited. Open the assembly it stands in first.
session-context-at-root = The top assembly is already open: there is nothing to leave.
session-copy-no-shape = The part has no exact shape yet: let it rebuild, then bring it in again.
session-copy-waiting = The part is being copied. It comes in as soon as the copy is ready.
session-copy-busy = The kernel is busy: bring the part in again in a moment.
session-copy-kernel-refused = The kernel could not copy the shape of the part.
session-copy-not-written = The mesh of the part could not be copied. Bring the part in again.
session-copy-overtaken = The project changed while the part was being copied, so the part was not brought in. Bring it in again.
session-sketch-edited = Edit the sketch
session-clip-node = Operation copied
session-clip-geometry = { $count ->
    [one] One curve copied
   *[other] { $count } curves copied
}
session-clip-geometry-cut = { $count ->
    [one] One curve cut
   *[other] { $count } curves cut
}
session-exported = { $count ->
    [one] One body or curve
   *[other] { $count } bodies or curves
} written to { $file }
session-files-written = Files written: { $count } -> { $folder }
session-ledger-unwritten = The list of files written could not be saved in { $folder }: the next write will ask about these files as changed outside the program.
session-files-not-all = { $why } Files written before it: { $written } of { $count }.
session-export-left-out = { $count ->
    [one] One body was
   *[other] { $count } bodies were
} left out of { $file }: a mesh has no exact shape. Export them to a mesh format instead.
session-export-nothing = There is nothing to write in this format: no visible body, no body with an exact shape, no curve.
session-drawing-written = { $format } -> { $file }
session-recovery-looking = Looking for unsaved work…
session-recovery-discarding = Discarding the unsaved work…
session-autosave-removing = Removing the autosave…
session-file-not-imported = { $format } files are not imported: open a project with File -> Open project…, and insert a library part from the Parts library.
session-file-not-exported = What is selected cannot be written as { $format }. Choose another format.
session-file-named-taken = A file { $path } is there already. To write over it, choose it by its full name; or type another name.
session-pending-nothing = No import waits for an answer.
session-pending-other-answer = The answer does not fit the question of the import. Answer the question asked.
session-import-running = Reading the file…
session-drawing-definitions-only = The drawing places nothing and only defines blocks, so the blocks themselves are shown.
session-classify-running = Counting the surfaces of the mesh…
session-draw-copy-running = Drawing the copy of a part…
session-derive-running = Laying out a path…
session-part-saving = Saving the part to the library…
session-part-reading = Reading the library part…
session-part-saved = Part "{ $title }" is saved to the library
session-trial-running = Working out the preview…

## qymcad-io - refusals of files

io-not-this-format = The file is not in { $format } format. Check that its extension matches its content.
io-not-read-here = { $format } files are not read here. Open the file with the command for that kind of file.
io-not-written-here = { $format } files are not written here. Use the command for that kind of file.
io-truncated = The { $format } file ends before what it announces: it was cut short. Get a whole copy of the file.
io-broken = The { $format } file does not hold what its format says ({ $at }). The file is damaged.
io-not-finite = The { $format } file holds a number that is not finite ({ $at }). The file is damaged.
io-index-out-of-range = The { $format } file refers to an item it does not have ({ $at }). The file is damaged.
io-too-deep = The { $format } file nests deeper than { $limit } levels. The program does not read so deep a file.
io-too-many = The file holds more { $what } than the program takes: at most { $limit }.
io-empty = The { $format } file holds nothing to draw.
io-unknown-unit = The { $format } file names a unit the program does not know: "{ $word }".
io-side-file-outside = The file "{ $name }" it needs lies outside its folder, so it is not read. Put it beside the file.
io-side-file-missing = The file "{ $name }" it needs was not found beside it. Put it in the same folder and open the file again.
io-mesh-refused = The mesh of the file was not taken: { $why }
io-tree-broken = The structure of the model does not hang together at item { $node }: { $why }
io-document-refused = The project was not read: { $why }
io-empty-over-full = { $count ->
    [one] The file on the disk holds work (one record),
   *[other] The file on the disk holds work ({ $count } records),
} and an empty document would be written over it. Nothing is written.
io-disk = The disk refused: { $why }
io-schema-refused = The project was not opened: { $why }
upgrade-newer = The file was made by a newer version of the program (file format { $schema }; this version reads formats up to { $current }). Open it in that version, or update the program.
upgrade-older = The file names format { $schema }, older than any released version of the program wrote (the earliest read is { $earliest }). The file is damaged or comes from another program.
upgrade-not-text = The project of format { $schema } is damaged: its document is not text.
upgrade-unreadable = The project of format { $schema } could not be read: { $detail }
upgrade-broken = The project of format { $schema } is damaged: record { $record } refers to something it does not hold.
upgrade-brought = The project was saved by an earlier version of the program (file format { $from }) and was brought to format { $to }. Saving writes it in the new format.
upgrade-brought-left-out = The project was saved by an earlier version of the program (file format { $from }) and was brought to format { $to }. Some of what it held has no place in this version and was left out: { $left }.
upgrade-left-body-name = names of bodies: { $count }
upgrade-left-body-without-step = bodies brought in from a mesh with no step that makes them: { $count }
upgrade-left-step-without-body = steps that read a body, a datum or a part that is gone: { $count }
upgrade-left-step-without-profile = steps whose sketch contours are gone: { $count }
upgrade-left-dimension = sketch dimensions of zero size or past their range: { $count }
upgrade-left-formula = formulas this version does not read (their numbers are kept): { $count }
upgrade-left-formula-without-place = formulas of numbers that have no place now: { $count }
upgrade-left-value-name = names of values that are gone or already taken: { $count }
upgrade-left-param-name = parameters whose name a formula cannot read: { $count }
upgrade-left-point-at-vertex = datum points at a vertex, kept where they stood: { $count }
upgrade-left-projection-without-body = projections whose body is gone, their curves kept: { $count }
upgrade-left-projection-of-later-body = projections of a body built after their sketch, their curves kept: { $count }
upgrade-left-pattern-without-source = sketch patterns whose curves are gone, their copies kept: { $count }
upgrade-left-figure-without-curves = sketch figures whose points or curves are gone, their other curves kept: { $count }
upgrade-left-sketch-without-face = sketches on a face that is gone, placed on XY: { $count }
upgrade-left-placed-mark = marks of references found by place: { $count }
upgrade-left-assembly-record = connectors, joints, mates and references standing on something gone: { $count }
io-spot-whole = the file as a whole
io-spot-element-at = { $kind } { $number }, byte { $offset }
io-spot-item-at = item { $item } of { $kind } { $number }, byte { $offset }
io-spot-element-on-line = { $kind } on line { $line }
io-spot-named = { $kind } "{ $name }"
io-spot-line = line { $line }
io-spot-byte = byte { $offset }
io-spot-element = { $kind } { $number }
io-spot-entry = entry "{ $name }"
io-element-vertex = vertex
io-element-transform = transform
io-element-model-part = model part
io-element-triangle = triangle
io-element-accessor = accessor
io-element-node = node
io-element-buffer = buffer
io-element-object = object
io-element-component = component
io-element-constellation = constellation
io-element-header = header
io-element-curve = curve
io-count-pieces = pieces and placements
io-count-triangles = triangles
io-count-curves = curves
io-count-bytes = bytes in one entry
io-tree-parent-not-before = its parent does not come before it
io-tree-repeat-not-a-piece = the item it repeats does not come before it or carries no shape
io-tree-colours-mismatched = it has { $colours } colours for { $triangles } triangles

## qymcad-kernel-port, qymcad-occt - the geometry library

# A refusal of the kernel: the operation that refused, then why.
kernel-refused-in = { $op }: { $why }
kernel-op-process-start = Starting the program
kernel-op-exchange-read = Reading a file
kernel-op-exchange-write = Writing a file
kernel-hole-wider-than-face = A hole of { $diameter } is wider than the face ({ $face }). Make the hole smaller.
kernel-auger-outer-not-above-shaft = The outer diameter { $outer } is not larger than the shaft ({ $shaft }). Make the outer diameter larger.
kernel-thread-not-of-face = A thread of { $nominal } does not fit a face of { $face }. Choose the size of the face, or the face of the size.
kernel-thread-too-deep = Thread depth { $depth } mm is at or beyond the radius { $radius } mm: for Ø{ $dia } the pitch { $pitch } is too coarse
kernel-thread-longer-than-face = A thread { $length } mm long is longer than the cylinder ({ $face } mm). Shorten the thread
kernel-built-without-exceptions = This build of the program cannot catch a failed modelling operation, and one bad shape would close it with the work unsaved. Install an official build of QymCAD.

## qymcad-scene - why an item is not shown

scene-hidden-gone = Not shown: it is no longer in the model.
scene-hidden-not-built = Not shown: it is not built yet, or its operation failed.
scene-hidden-empty = Not shown: the body is empty.
scene-hidden-consumed = Not shown: a later operation took this body in.
scene-hidden-suppressed = Not shown: its operation is switched off.
scene-hidden-past-bar = Not shown: its operation stands below the rollback bar.
scene-hidden-edited-away = Not shown while the operation it was built from is being edited.
scene-hidden-component-hidden = Not shown: a component it stands in is hidden.
scene-hidden-outside-context = Not shown: it is outside the component being edited.
scene-hidden-while-sketching = Not shown while a sketch is open.
scene-hidden-by-hand = Hidden. Tick it in the tree to show it.
scene-hidden-used-by-operation = Hidden: an operation is made of it. Tick it in the tree to show it.
scene-hidden-outlines-off = Not shown: sketches are switched off in the 3D view.
scene-hidden-cut-away = Not shown: the section cuts all of it away.
scene-hidden-no-place = It has no place in space to be shown.
scene-hidden-aside-for-add-on = Not shown while another section is worked in. Press its button on the path bar again to go back to the CAD.

## qymcad-select - what leaves the selection

select-dropped-gone = A selected item is no longer in the model and has left the selection.
select-dropped-not-built = A selected item is not built (its operation is switched off or below the rollback bar) and has left the selection.
select-dropped-split = A selected item was split into pieces and has left the selection. Select the piece needed.
select-dropped-merged = A selected face merged into a neighbour and has left the selection.
select-dropped-rejoined = A selected piece of a cut face is whole again and has left the selection.
select-dropped-unnamed = A selected item can no longer be found in the model and has left the selection.
select-left-by-tool = { $count ->
    [one] One selected item does not fit this tool and was left out.
   *[other] { $count } selected items do not fit this tool and were left out.
}

## qymcad-threads

threads-no-service-started = The program could not start one of its background tasks. Close other programs to free memory and start QymCAD again.

## qymcad - the program window

app-name = QymCAD
commands-search = Search commands
file-filter = { $name } files
recovery-title = Unsaved work found
recovery-offer = Work that was not saved was found from a session that ended unexpectedly: { $path }. Open it to go on with it, or discard it.
recovery-open = Open
recovery-discard = Discard

## qymcad-doc - faults of a document, refusals of its structure and values, and of a project file

# A fault of a document, listed when a project file or a change would break it.
fault-id-mismatch = An item is stored under a number that is not its own.
fault-id-twice = Two items share one number.
fault-dangling = An item refers to another item that is not in the document.
fault-elsewhere-in-sketch = An item of a sketch refers to an item of another sketch.
fault-dimension-mismatch = A constraint and its value do not match: a dimension carries no value, or a constraint that is not a dimension carries one.
fault-figure-frame = A curve of the frame of a figure is not among the curves of the figure.
fault-spline-too-short = A spline has { $found ->
    [one] one point
   *[other] { $found } points
}, and it needs at least two.
fault-offset-dimension = The dimension that drives an offset is not a distance between curves.
fault-contour-loop = A contour lies inside itself through the contours around it.
fault-free-contour-broken = The curves of a free contour do not join into a contour.
fault-holder-nodes = A sketch, a datum or a component pattern must belong to exactly one operation of the timeline. Operations it belongs to: { $found }.
fault-timeline-order = The order of the timeline does not list every operation exactly once.
fault-reads-later = An item reads another item that stands later in the timeline.
fault-body-in-assembly = An operation that makes or changes a body belongs to an assembly, and an assembly holds no body of its own.
fault-name-misfiled = { $count ->
    [one] One name of a face or an edge is
   *[other] { $count } names of faces or edges are
} filed under a wrong number.
fault-absorption-dangling = The table of names of faces and edges records { $count ->
    [one] a merge of a name
   *[other] merges of { $count } names
} it does not hold.
fault-name-unknown = A reference holds { $count ->
    [one] a name of a face or an edge
   *[other] { $count } names of faces or edges
} that the document does not know.
fault-query-too-deep = A reference is nested too deep: depth { $depth }, and the program reads at most { $limit }.
fault-not-finite = A stored number is not finite.
fault-param-name-twice = Two parameters have the same name.
fault-limits-crossed = The lower limit of a motion of a joint stands above its upper limit.
fault-palette-unsound = The colours of the triangles of a part name a colour that is not in its palette, or the palette is too large.
fault-root-count = A document has one top assembly, and this one has { $found }.
fault-root-not-assembly = The top component is a part, not an assembly.
fault-parent-loop = A component stands inside itself through the components around it.
fault-tree-too-deep = Components nest { $found } levels deep; a document holds 256 at the most.
fault-parent-not-assembly = A component stands in a part. Components stand only in assemblies.
fault-of-joint-use = A connector made for one joint or one width mate must be used by exactly one of them. Joints and mates that use it: { $found }.
fault-joint-same-connector = A joint joins a connector to itself.
fault-group-too-few = A group mate holds { $found ->
    [one] one component
   *[other] { $found } different components
}, and it needs at least two.
fault-width-not-distinct = The two walls and the tab of a width mate are not three different connectors.
fault-relation-slots-same = A relation ties a motion to itself.
fault-relation-joints = A relation ties motions of one joint where its kind ties two joints, or the other way round.
fault-pattern-parent = The source or a copy of a component pattern does not stand in the assembly of the pattern.
fault-pattern-source = The source of a component pattern is the top assembly.
fault-pattern-copies = The copies of a component pattern repeat one another, or include the source.
fault-pattern-count = A component pattern holds { $found ->
    [one] one copy
   *[other] { $found } copies
}, and its counts ask for { $expected }.
fault-external-own-source = A reference to another part reads the geometry of the part that holds the reference.

# Why a project file was not read.
file-not-finite = The project file holds a number that is not finite, at { $at }. The file is damaged.
file-value-out-of-range = The project file holds a value out of range, at { $at }: { $limit }. The file is damaged.
file-too-deep = The project file nests too deep at { $at }: the program reads a depth of at most { $limit }.
file-broken = The project file does not hang together: { $count ->
    [one] one fault was found
   *[other] { $count } faults were found
}. The file is damaged.
file-unreadable = The file is not a project of this program, or it is damaged: { $detail }

# A change refused because the document after it would not hang together.
refused-would-break-document = The change is not made: it would break the document ({ $count ->
    [one] one fault
   *[other] { $count } faults
}). Save the project and report the problem.

# A fault of the program found while a change is made.
edit-id-taken = An item was added under number { $id }, which another item already holds. Nothing is changed. Save the project and report the problem.

# The step name of undo when a component is saved to the library as a document of its own.
op-save-subtree = Save a component to the library

# A reference whose geometry was not found, picked with no place to tell.
ref-not-found = { $what }: the geometry was not found. Pick it again.
# A reference that matched several elements where it names one.
ref-many-found = { $what }: { $count ->
    [one] { $count } element was
   *[other] { $count } elements were
} found instead of one. Pick it again.
# A reference whose geometry was not found, with where it stood when it was picked.
ref-lost-was-at = { $what }: the geometry was not found. When picked, it stood at X { $x }, Y { $y }, Z { $z }. Pick it again.

# Refusals of the structure of the document.
structure-cycle = A component cannot be moved into itself or into a component inside it. Pick another assembly.
structure-part-target = A part holds no components. Pick an assembly.
structure-past-the-bar = An operation built on this would read what stands past the rollback bar. Move the bar below what it would read and try again.
timeline-reorder-out-of-history = A sketch and a datum stand out of the order of building: they are read wherever they stand. To change what one stands on, pick another plane or face for it.
structure-root = The top assembly cannot be moved or deleted.
structure-in-use = { $count ->
    [one] One other item uses this one.
   *[other] { $count } other items use this one.
} Delete it together with what depends on it, or remove those uses first.
structure-order-breaks-inputs = In this order an operation would stand before something it reads. Pick another place.
structure-gone = This item is no longer in the document.

# Refusals of the table of names of faces and edges: faults of the program.
topo-name-collision = Two faces or edges were given one name, and a reference to them would be ambiguous. Save the project and report the problem.
topo-name-misfiled = The name of a face or an edge was filed under a wrong number. Save the project and report the problem.

# Refusals of values and parameters.
value-gone = This value is no longer in the document: its item was deleted.
value-limits-crossed = The lower limit { $min } stands above the upper limit { $max }. Set the lower limit below the upper one.
value-drive-outside-limits = The value stands outside the limits of this motion, from { $min } to { $max }. Enter a value within them, or change the limits.
value-name-taken = The name "{ $name }" is already given to another value. Choose another name.
value-name-without-value = "{ $name }" has no value. Give it a value, or use another name.
value-param-keeps-name = Parameter "{ $name }" cannot lose its name: the name is the parameter. Delete the parameter instead.
value-reads-itself = The formula comes back to itself: { $chain }. Write it through other names.

# Why an item has no place in space.
world-item-gone = This item is no longer in the document, so it has no place in space.
world-no-owner = This item belongs to no operation of the timeline, so it has no place in space.
world-parent-loop = The components around this item stand inside one another in a loop, so it has no place in space. The document is damaged.

## qymcad-value - refusals of a formula, a name and a range

# A formula typed in a value field.
error-expr-bad-number = «{ $what }» is not a number
error-expr-comma = A comma here is neither a decimal comma nor between the arguments of a function: write 1.5 or 1,5
error-expr-unit-of-other-quantity = «{ $what }» does not measure this value: a length takes mm, cm, m or in, an angle deg

# A name typed for a value or a parameter.
ident-empty = the name is empty: type a name
ident-bad-start = a name cannot start with «{ $found }»: start it with a letter
ident-bad-char = a name cannot hold «{ $found }»: use letters, digits and _

# A number outside the range of its field.
value-below-min = the value must be at least { $min }
value-above-max = the value must be at most { $max }

## qymcad-math - how a calculation ended

# A system of equations with no answer: a fault of the program, not of the model.
math-linalg-not-positive-definite = The calculation came to no answer: the equations do not have one single solution. Report the problem.
math-linalg-not-finite = The calculation came to no answer: an input number is not finite. Report the problem.
math-linalg-singular = The calculation came to no answer: the equations depend on one another too closely. Report the problem.
math-linalg-mismatched = The calculation came to no answer: a table of { $first-rows } x { $first-columns } numbers does not fit one of { $second-rows } x { $second-columns }. Report the problem.

# An iterative calculation: how it ended.
math-lm-converged = The calculation settled.
math-lm-steps-spent = The calculation used all its steps without settling. The result is the closest reached.
math-lm-out-of-time = The calculation ran out of time. The result is the closest reached.
math-lm-not-finite = The calculation met a number that is not finite and stopped. Report the problem.
math-lm-mismatched = The calculation stopped: it expected { $first-rows } x { $first-columns } numbers and was given { $second-rows } x { $second-columns }. Report the problem.

## qymcad-solver - what the assembly and the sketch come to when they are solved

# The verdict of the assembly.
assembly-held = Every joint holds.
assembly-not-held = Not every joint holds: the components miss by { $residual }. They stay where they stood. Look for joints or mates that contradict one another.
assembly-stuck = The assembly could not be solved: the calculation came to numbers that are not finite. The components stay where they stood.

# What became of a component dragged with the pointer.
assembly-pull-moved = The component moved.
assembly-pull-held = The joints hold the component where it is: no free motion brings it nearer.
assembly-pull-grounded = The component is fixed in place. Release it to drag it.
assembly-pull-unknown-body = The dragged component is not in the assembly being solved.

# What of the assembly is left out of the solve; the rest is solved.
assembly-refused-unknown-body = A joint or a width mate names a component that is not in the assembly. It is left out.
assembly-refused-one-body = A joint or a width mate has all its sides on one component. It is left out. Pick a second component.
assembly-refused-not-of-slot = A joint is given a value or a limit for a motion its kind does not have. The value is left out.
assembly-refused-loose-relation = A relation names a joint that is not solved, or a motion that the joint does not have. The relation is left out.
assembly-refused-duplicate-body = One component is given twice. The second is left out.

# The verdict of the sketch.
sketch-solved = Every constraint holds.
sketch-not-solved = Not every constraint holds: the geometry misses by { $residual }. Remove a constraint or a dimension that contradicts the others.
sketch-out-of-time = The sketch ran out of time: { $count ->
    [one] one part of it was
   *[other] { $count } parts of it were
} not solved to the end. The geometry is the closest reached.

# Why a part of the sketch has no answer; it is left as it stood.
sketch-part-not-finite = A part of the sketch came to numbers that are not finite and is left as it stood.
sketch-part-radius-not-positive = A radius came out at zero or below, and that part of the sketch is left as it stood. Change the dimension or the constraint that shrinks it.
sketch-part-unwound = A part of the sketch could not be solved and is left as it stood. The rest of the sketch is solved.

# What of the sketch is left out of the solve.
sketch-refused-unknown-point = A constraint names a point that is not in the sketch. The constraint is left out.
sketch-refused-no-radius = A constraint needs the radius of a circle that has none. The constraint is left out.
sketch-refused-unreadable-spline = A constraint names a spline of fewer than two points. The constraint is left out.
sketch-refused-duplicate-point = One point is given twice. The second is left out.
sketch-refused-duplicate-radius = The radius of one circle is given twice. The second is left out.
sketch-refused-radius-without-point = A radius has no centre point in the sketch. It is left as it stands.
sketch-refused-point-not-finite = A point has coordinates that are not finite. It is left out, with every constraint on it.

## qymcad-curve2 - refusals of contours, regions, splines, offsets and text

# A chain of curves that should close into a contour.
curve-contour-no-edges = The contour has no curves.
curve-contour-not-finite = Curve { $edge } of the contour holds a number that is not finite, or has no size.
curve-contour-whole-among-others = Curve { $edge } is closed on itself and has no ends to join the other curves of the contour. Make it a contour of its own.
curve-contour-gap = The end of curve { $edge } stands { $gap } away from the start of the next one. Join their ends.
curve-contour-not-closed = The region at curve { $edge } does not close where the curves meet. Move the curves that meet there or draw them again.

# A curve left out when the regions of a sketch are found.
curve-region-curve-not-finite = A curve holds a number that is not finite, or has no size, and is left out of the regions.
curve-region-curve-out-of-range = A curve lies too far from the origin and is left out of the regions. Move it nearer to the origin.
curve-region-curve-too-small = A curve is so small that it is one point, and is left out of the regions.

# A spline that cannot be made.
curve-spline-too-few-poles = A spline needs at least four control points, and this one has { $poles }.
curve-spline-knot-count = The spline has { $knots ->
    [one] one knot
   *[other] { $knots } knots
}, and it needs four more than its control points. The spline is damaged.
curve-spline-not-finite = A knot or a control point of the spline is not a finite number. The spline is damaged.
curve-spline-knots-decrease = Knot { $at } of the spline is smaller than the one before it. The spline is damaged.
curve-spline-unclamped = The spline does not start and end at its end control points. The spline is damaged.
curve-spline-knot-repeated = Inner knot { $at } of the spline repeats four times or more, and the curve would break there. The spline is damaged.
curve-spline-too-few-nodes = A spline through points needs at least two points, and this one has { $nodes }.
curve-spline-not-closed = The spline is to be closed, but it does not come back to its start.
curve-spline-empty-piece = The piece of the spline asked for lies outside it or has no length.
curve-spline-no-fit = No single spline passes through these points. Move apart the points that lie on top of each other.

# Points joined where they fall together.
curve-weld-bad-cell = The distance { $cell } at which points are joined is not a size above zero. Report the problem.
curve-weld-not-finite = A point holds a number that is not finite.
curve-weld-out-of-range = A point lies farther than { $limit } from the origin. Move it nearer to the origin.

# An offset of a curve that cannot be laid.
offset-past-radius = The offset reaches the radius { $radius }: nothing of the curve is left on that side. Make the distance smaller than the radius.
offset-collapses-to-nothing = Nothing is left of the offset: the distance overruns the curve. Make the distance smaller.
offset-not-finite = The curve or the distance is not a finite number. Type the distance again.

# A text that cannot be outlined.
text-font-unreadable = The font could not be read: the file is not a font, or it does not hold this face. Choose another font.
text-missing-glyph = The font has no letter for "{ $character }". Choose another font, or remove the character.

## qymcad-mesh - refusals of meshes, subdivision cages, cylinders on a mesh and of filling an outline with triangles

# A mesh that cannot be taken.
mesh-too-many-vertices = The mesh has more vertices than the program holds ({ $count }).
mesh-too-many-triangles = The mesh has more triangles than the program holds ({ $count }).
mesh-vertex-not-finite = Vertex { $vertex } of the mesh holds a number that is not finite. The mesh is damaged.
mesh-vertex-too-far = Vertex { $vertex } of the mesh lies too far from the origin. The mesh is damaged, or it was moved too far.
mesh-corner-out-of-range = Triangle { $triangle } of the mesh names vertex { $corner }, and the mesh has { $vertices ->
    [one] one vertex
   *[other] { $vertices } vertices
}. The mesh is damaged.
mesh-normals-mismatched = The mesh gives { $normals ->
    [one] one normal
   *[other] { $normals } normals
} for { $vertices ->
    [one] one vertex
   *[other] { $vertices } vertices
}. The mesh is damaged.
mesh-triangle-out-of-range = A face of the mesh names triangle { $triangle }, and the mesh has { $triangles ->
    [one] one triangle
   *[other] { $triangles } triangles
}. The mesh is damaged.
mesh-empty-face = A face of the mesh holds no triangle. The mesh is damaged.
mesh-map-singular = The move flattens the mesh, or holds a number that is not finite. Check the scale and the move.

# A mesh cut by a plane into two.
mesh-split-plane-misses = The plane does not cut the mesh: all of it lies on one side. Move the plane.
mesh-split-stopped = The cut of the mesh was stopped.

# A subdivision cage that cannot be taken.
mesh-cage-too-many-points = The subdivided cage has more points than the program holds ({ $count }). Subdivide fewer times.
mesh-cage-point-not-finite = Point { $point } of the cage holds a number that is not finite.
mesh-cage-too-few-corners = Face { $face } of the cage has { $corners ->
    [one] one corner
   *[other] { $corners } corners
}, and a face needs at least three.
mesh-cage-corner-out-of-range = Face { $face } of the cage names point { $corner }, and the cage has { $points ->
    [one] one point
   *[other] { $points } points
}.

# A cylinder found on the triangles of a mesh.
mesh-cylinder-triangle-out-of-range = The face names triangle { $triangle }, and the mesh has { $triangles ->
    [one] one triangle
   *[other] { $triangles } triangles
}.
mesh-cylinder-too-few-triangles = { $found ->
    [one] Only one triangle lies
   *[other] Only { $found } triangles lie
} on the cylinder, and at least three are needed. Pick a larger round area.
mesh-cylinder-on-the-axis = The triangles lie on the axis itself, or the rim has no radius. Pick a round area of the mesh.
mesh-cylinder-no-length = The triangles lie as much on one side of the rim as on the other, so the direction along the axis cannot be told. Pick the area on one side of the rim.

# An outline with holes filled with triangles; the outline or a hole is named first.
mesh-ring-outer = The outline
mesh-ring-hole = Hole { $number }
mesh-triangulate-too-few-points = { $ring }: { $points ->
    [one] one distinct point
   *[other] { $points } distinct points
}, and at least three are needed.
mesh-triangulate-not-finite = { $ring }: a point holds a number that is not finite.
mesh-triangulate-no-area = { $ring }: the points lie on one line and enclose no area.
mesh-triangulate-hole-outside = Hole { $number } does not lie inside the outline.
mesh-triangulate-hole-not-bridged = Hole { $number } crosses the outline or another hole.
mesh-triangulate-crossing = The outline or a hole crosses itself or another one.

## qymcad-meshfit - recognising the surfaces of a mesh

meshfit-stopped = The work on the mesh is stopped.
meshfit-nothing-left = No surface is left to recognise: { $dropped ->
    [one] the only triangle of the mesh has no area.
   *[other] all { $dropped } triangles of the mesh have no area or repeat one another.
}
meshfit-free-form = A free form was found, not a part made of surfaces: a relief, a scan or a carving. It would come apart into about { $regions } faces, and such a body cannot be worked with. Bring the mesh into the Machining as it is. If it is a part after all, raise "Simplify" or "Tolerance".

## qymcad-kernel-port - what the geometry kernel answers

# A fillet or chamfer refusal: every edge picked is a smooth joint of an earlier fillet.
kernel-all-edges-smooth = Every selected edge is a smooth joint of an earlier fillet: there is nothing to round or chamfer. Select sharp edges.
# A revolve refusal: the axis does not lie in the plane of the profile.
kernel-axis-across-profile-plane = The axis of revolution does not lie in the plane of the profile. Select an axis in the plane of the sketch.
# A fillet or chamfer refusal; $scope is kernel-scope-every-edge or kernel-scope-these-edges.
kernel-blend-not-built = At this size the edges cannot be rounded or chamfered { $scope }: { $why }{ $named ->
        [0] { "" }
        [one] , at one edge
       *[other] , at { $named } edges
    }. { $builds }
# Part of kernel-blend-not-built: the largest share of the size asked that builds.
kernel-blend-builds-at = It builds at { $percent } % of the size asked: make the size smaller or select fewer edges.
# Part of kernel-blend-not-built: no smaller size was found that builds.
kernel-blend-builds-smaller = Make the size smaller or select fewer edges.
kernel-blend-stage-unsaid = the kernel gave no reason
kernel-blend-stage-no-start = the faces cannot hold a rounding this large
kernel-blend-stage-walk-stopped = the rounding stopped along an edge
kernel-blend-stage-twisted = the surface of the rounding came out twisted
kernel-blend-stage-corner = the roundings cannot be joined at a vertex where they meet
kernel-blend-stage-not-sound = the body made is not a sound solid
kernel-blend-stage-over-ceiling = the body made holds its faces apart by more than the body it was made of allows
kernel-blend-stage-crossing = the roundings of neighbouring edges cross one another
kernel-blend-stage-face-eaten = the roundings meet across a face they eat whole and leave no sound body
# A fillet or chamfer fault: the result stands past the body it was made from.
kernel-blend-past-body = The rounded body came out { $beyond } past the body it was made from, which is not a valid result. Try another size, or round fewer edges at once.
# A fillet or chamfer fault: an edge lies on the seam of a round face.
kernel-blend-seam-stuck = An edge lies on the seam of a round face and cannot be rounded or chamfered there. Select the edges in smaller groups, or change the size.
# A fillet or chamfer fault: the result has an impossible volume, in mm^3.
kernel-blend-volume-wrong = The rounded body came out with a volume that cannot be right ({ $before } -> { $after } mm³). Try another size, or round fewer edges at once.
# A fillet or chamfer refusal: the body has no edges at all.
kernel-body-has-no-edges = The body has no edges to round or chamfer.
# An operation fault: a body it reads is not built; $input is one of kernel-input-*.
kernel-body-not-held = A body this operation needs is not built: { $input }. Fix the operation that makes it.
# An operation fault: the result is not a sound solid.
kernel-broken-solid = The result is not a sound solid and could not be repaired. Try another size, or move the operation before the fillets and chamfers next to it.
# A chamfer refusal: the leg is larger than a face beside the edge.
kernel-chamfer-too-big = { $named ->
        [0] A chamfer leg of { $leg } is larger than a face beside the edge
        [one] A chamfer leg of { $leg } is larger than a face beside one edge
       *[other] A chamfer leg of { $leg } is larger than a face beside { $named } edges
    }: { $takes }.
# Part of kernel-chamfer-too-big: the largest leg the chamfer builds at.
kernel-chamfer-takes-up-to = the largest leg that builds is { $leg }. Make the leg smaller
# Part of kernel-chamfer-too-big: no leg was found that builds.
kernel-chamfer-takes-smaller = make the leg smaller
# A draft refusal: one face cannot be tilted from this neutral plane.
kernel-draft-face-cannot-tilt = One of the faces cannot be tilted by { $angle }° from this neutral plane. Use a smaller angle or another neutral face.
# A draft refusal: the faces cannot be tilted at this angle.
kernel-draft-failed = The faces cannot be tilted by { $angle }°. A thin wall is usually in the way: apply the draft before the shell, or use a smaller angle.
# A refusal: none of the edges picked is on the body; $held is how many named edges the body has.
kernel-edges-not-found = { $asked ->
        [one] The selected edge is no longer on the body
       *[other] None of the { $asked } selected edges is on the body any more
    }: an operation above in the timeline has changed it. { $held ->
        [0] Fix that operation, then select the edges again.
       *[other] Select the edges again.
    }
# An operation refusal: it produced nothing.
kernel-empty-result = The operation produced nothing. Check its values and the bodies it works on.
# A fillet refusal: its corners cannot stand back so far from their vertices.
kernel-corner-setback-not-built = The corners cannot be set back { $setback }: nearer than the largest radius or leg at a corner, or past an edge beside a corner, they do not fit. Set a setback longer than the largest radius or leg and shorter than the edges, or untick Set corners back, or choose the Flat corner.
# A chamfer refusal: the reference face borders none of the edges.
kernel-chamfer-reference-apart = The reference face does not border any of the chamfered edges. Pick a face beside an edge, or clear the reference face.
# A chamfer refusal: the angle runs the bevel past the other face of an edge.
kernel-chamfer-angle-open = At { $angle } the chamfer does not reach the other face of the edge. Make the angle smaller than { $most }.
kernel-full-round-not-found = A full round needs a flat face between two flat faces that run the same way along it, as the top of a rib: pick the middle face of such a rib.
# A fillet refusal: the faces of an edge rounded by a chord meet smoothly along it.
kernel-chord-faces-tangent = The faces of an edge meet smoothly along it: no rounding there can be as wide as the chord. Round that edge by a radius, or leave it out.
kernel-chord-tilt-past-faces = The chord is turned further than the faces of an edge leave room for: one of its legs would lie on nothing. Lower the tilt.
# A fillet refusal: two radii given along one chain of tangent edges.
kernel-fillet-radii-along-one-chain = Edges that go on smoothly from one another are given different radii: such a chain is rounded at one radius. Give its edges one radius, or round them in separate operations.
# A chamfer refusal: two sizes given along one chain of tangent edges.
kernel-chamfer-sizes-along-one-chain = Edges that go on smoothly from one another are given different chamfer sizes: such a chain is bevelled at one size. Give its edges one size, or bevel them in separate operations.
# A chamfer refusal: its bevels mitred at a corner were not built there.
kernel-chamfer-mitre-not-built = A mitre is built where the chamfered edges meeting at a corner are straight or arcs round the axis of their faces, all going one way or two one way and one straight edge the other, and a bevel ends on a flat face. Choose another Corner, or chamfer these edges apart.
# A refusal: the result was made sound only by a repair that left gaps wider than a result may hold.
kernel-tolerance-over-ceiling = The result holds together only with gaps up to { $tolerance } micrometres; a result may hold at most { $ceiling } micrometres. Change the size or build it another way.
# A refusal of the input: the body worked on is looser than a result may be, and the work builds on its copy held to the ceiling.
kernel-body-too-loose = The body holds its edges up to { $tolerance } micrometres apart; an operation reads at most { $ceiling } micrometres. Repair the body or import it again with a finer tolerance.
# An extrude refusal: the face it should reach up to is behind its start.
kernel-face-not-ahead = The face the extrusion should reach does not lie ahead of the profile. Select a face in the direction of the extrusion, or flip the direction.
# A refusal: none of the faces picked is on the body; $held is how many named faces the body has.
kernel-faces-not-found = { $asked ->
        [one] The selected face is no longer on the body
       *[other] None of the { $asked } selected faces is on the body any more
    }: an operation above in the timeline has changed it. { $held ->
        [0] Fix that operation, then select the faces again.
       *[other] Select the faces again.
    }
# An operation fault inside the geometry library.
kernel-fault = The geometry could not be built because of an internal fault. Save the project and report the problem.
# A refusal of every door: the geometry kernel did not start on this machine.
# An import refusal: the file is not there.
kernel-file-missing = The file is not found: { $path }. Check that it is still in that folder.
# An import refusal; $format is kernel-format-step or kernel-format-iges.
kernel-file-not-readable = The file cannot be read as { $format }. Check that the file is whole and really of this format.
# An import refusal: the file was read and holds no shape.
kernel-file-nothing-inside = The { $format } file holds no geometry to import.
# A fillet refusal: each edge takes the radius alone, not together.
kernel-fillet-edges-one-by-one = A fillet of { $radius } takes these edges one at a time, but not together: neighbouring fillets cross. Make the radius smaller or round the edges in separate operations.
# A fillet refusal; $takes is kernel-fillet-takes-up-to, -nothing or -no-radius, $smooth the smooth joints passed over.
kernel-fillet-radius-too-big = { $edges ->
        [one] A fillet of { $radius } does not take on one edge
       *[other] A fillet of { $radius } does not take on { $edges } edges
    }: { $takes }.{ $smooth ->
        [0] { "" }
        [one] { " " }One smooth joint of an earlier fillet was passed over.
       *[other] { " " }{ $smooth } smooth joints of earlier fillets were passed over.
    }
# Part of kernel-fillet-radius-too-big: the edges take no radius at all.
kernel-fillet-takes-nothing = they take no radius, as their ends run into the smooth joint of an earlier fillet. Remove these edges from the selection or round their neighbours first
kernel-fillet-takes-no-radius = the kernel builds no radius of them, even far smaller than the one asked. Remove these edges from the selection or round them in a fillet of their own
# Part of kernel-fillet-radius-too-big: the largest radius the edges take.
kernel-fillet-takes-up-to = the largest radius they take is { $radius }. Make the radius smaller
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-iges = IGES
# The name of a file format, in kernel-file-* and kernel-write-failed.
kernel-format-step = STEP
# A helical feature refusal; $stage is one of kernel-helix-stage-*.
kernel-helix-not-built = The helical feature could not be built: { $stage }. Change the pitch, the depth or the profile.
# A helical feature refusal: the profile reaches past the axis.
kernel-helix-profile-past-axis = The profile reaches past the axis: it is deeper than the radius it is cut into. Make the depth smaller than the radius.
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-cap = an end cap did not close
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-face = two neighbouring guide curves did not span a face
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-pipe = the profile could not be carried along the helix
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-profile = the profile did not stay a closed loop at the start of the helix
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-rail = a guide curve of the helical surface could not be built
# Part of kernel-helix-not-built: the step that did not come out.
kernel-helix-stage-sew = the faces did not join into a closed body
# A helical feature refusal: the helix is too short to build.
kernel-helix-too-short = The helix is too short to build. Make the length larger.
# Part of kernel-body-not-held: which body is missing.
kernel-input-asked = the body asked about
# Part of kernel-body-not-held: which body is missing.
kernel-input-join = the body the plate joins
# Part of kernel-body-not-held: which body is missing.
kernel-input-path-body = the body that holds the edges of the path
# Part of kernel-body-not-held: which body is missing.
kernel-input-sheet = a sheet to stitch
# Part of kernel-body-not-held: which body is missing.
kernel-input-source = the body it works on
# Part of kernel-body-not-held: which body is missing.
kernel-input-surface = the surface that replaces the faces
# Part of kernel-body-not-held: which body is missing.
kernel-input-tool = the tool body
# A loft refusal: fewer than two sections are given.
kernel-loft-needs-two-sections = { $given ->
    [0] A loft needs at least two sections, and none is selected. Select the section sketches in order.
    [1] A loft needs at least two sections, and only one is selected. Select one more section sketch.
   *[other] A loft needs at least two sections, and { $given } are selected. Select the section sketches again.
}
# A loft refusal: no surface runs through the sections.
kernel-loft-not-built = No surface could be run through these sections. Check that the sections are closed, follow one another and are not twisted against each other.
# A mesh recognition refusal; $stage is one of kernel-recognise-stage-*.
kernel-mesh-not-recognised = The mesh could not be turned into exact surfaces: { $stage }. Import it as it is, as a body of flat faces.
# A mesh that is no part; $faces is a count.
kernel-mesh-free-form = A free form was found, not a part made of surfaces: a relief, a scan or a carving. It would come apart into about { $faces } faces, and such a body cannot be worked with. Bring the mesh into the Machining as it is. If it is a part after all, raise "Simplify" or "Tolerance".
# A mesh refusal: the triangles do not sew into a closed body.
kernel-mesh-not-sewn = The mesh could not be sewn into a closed body: most often it has holes or loose triangles. Repair the mesh, or import it as a mesh.
# A mirror refusal: a hollow body mirrored about its own face and kept with its image.
kernel-mirror-of-hollow-body = A hollow body mirrored about one of its own faces and kept with its image leaves extra walls inside. Mirror the body before the shell, or select another plane.
# Part of kernel-nothing-named: what was to be selected.
kernel-named-boundary-edges = edges of the boundary
# Part of kernel-nothing-named: what was to be selected.
kernel-named-copies = positions of the copies
# Part of kernel-nothing-named: what was to be selected.
kernel-named-edges = edges
# Part of kernel-nothing-named: what was to be selected.
kernel-named-faces = faces
# Part of kernel-nothing-named: what was to be selected.
kernel-named-path-edges = edges of the path
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sheets = sheets to stitch
# Part of kernel-nothing-named: what was to be selected.
kernel-named-sites = positions of the holes
# An operation refusal: it needs a solid and the body is a surface.
kernel-needs-solid = This operation works on a solid, and the body is a surface. Give the surface a thickness first.
# An operation refusal: it works on a body and there is none.
kernel-needs-source-body = The operation works on a body, and there is none yet. Make a body first.
# A profile operation refusal: there is no profile.
kernel-no-profile = There is no profile to build from. Select a closed contour of a sketch.
# An operation refusal: a size is zero or below; $size is one of kernel-size-*.
kernel-not-above-zero = The value must be above zero: { $size }.
# A display fault: the body could not be turned into triangles for the view.
kernel-not-tessellated = The body could not be prepared for display. Save the project and report the problem.
# A warning on a built fillet or chamfer: some edges were left out.
kernel-note-edges-dropped = { $dropped ->
    [one] One of the { $asked } edges could not be taken and is left sharp; the rest are done. Double-click the operation to select other edges or another size.
   *[other] { $dropped } of the { $asked } edges could not be taken and are left sharp; the rest are done. Double-click the operation to select other edges or another size.
}
# A warning on an imported body; $why is the refusal that kept it from being cleaned.
kernel-note-kept-as-it-came = The imported body could not be cleaned up and is kept as it came from the file. { $why }
# A warning on a built body: it was built a hair short of the size asked; $by is the share.
kernel-note-stepped-back = The size could not be built exactly, so the body is built a hair short of it (by one part in { $parts }). Check the result.
# A warning on a built body: a rounding ran out to nothing at an end; $percent is the share of the end edge.
kernel-note-ran-out = The fillet could not end at its radius, so it runs out to nothing over up to { $percent } % of the end edge. Check the result.
kernel-note-inner-rounding-sharp = The wall is thinner than a rounding it takes in, and { $edges } inner { $edges ->
    [one] edge stays
   *[other] edges stay
} sharp: their rounding by what is left of the radius could not be built. Make the wall thicker than the rounding, or round those edges yourself.
# A warning on a built body: a rounding asked to roll along its edges closed an end on no face there and was built
# keeping to the surface of its faces; $contours is how many of its contours.
kernel-note-kept-on-surface = Rolled along its edges, { $contours ->
    [one] the rounding
   *[other] { $contours } contours of the rounding
} could not close { $contours ->
    [one] its end
   *[other] their ends
} on the faces there, so { $contours ->
    [one] it was
   *[other] they were
} built keeping to the surface of the faces past their edges. Check the end of the rounding; reopen it and apply it to let the rounding choose, or tick "Keep surface".
# A warning on the bodies of a split: a mesh is open where the plane cuts it; $ends is how many places its walls end at.
kernel-note-cut-left-open = The mesh is open where the plane cuts it, so the cut is not closed ({ $ends ->
    [one] { $ends } break
   *[other] { $ends } breaks
} in its outline). Move the plane past the hole, or mend the mesh.
# A warning on a body made of a mesh: it is a skin with holes, not a solid; $sides is how many of its sides one face alone
# stands at.
kernel-note-left-open = The body did not close: { $sides ->
    [one] { $sides } side of it stays open
   *[other] { $sides } sides of it stay open
}, marked red. Operations that need a solid refuse it. Mend the holes of the mesh, or select another tolerance.
# An operation refusal: it was to add material and added none; volumes in mm^3.
kernel-nothing-added = The operation added no material ({ $before } -> { $after } mm³). Check the values of the operation and where it stands against the body.
# An intersection refusal: the bodies share no volume.
kernel-nothing-in-common = The bodies share no volume: they stand apart or only touch. Select another body or another kind of operation.
# A pattern of features refusal: what a feature changed of its body is not found.
kernel-feature-change-not-found = What the feature changed on this body is not found, so it cannot be repeated. Pattern the whole body instead.
# An operation refusal: nothing was selected for it; $what is one of kernel-named-*.
kernel-nothing-named = Nothing is selected for the operation: { $what }. Select them and apply again.
# An operation refusal: it was to remove material and removed none; volumes in mm^3.
kernel-nothing-removed = The operation removed no material ({ $before } -> { $after } mm³): the tool does not reach into the body. Check where the tool stands and how deep it goes.
# An export refusal: the tree to write is empty.
kernel-nothing-to-write = There is nothing to write: the export holds no body. Select the bodies to export and try again.
# A face offset refusal: a round face moved to or past its axis.
kernel-offset-past-radius = A round face moved towards its axis by its radius ({ $radius }) or more closes on the axis and turns inside out. Use a distance smaller than { $radius }, or move it the other way.
# The name of the operation a refusal was given for.
kernel-op-ask = Measuring the model
# The name of the operation a refusal was given for.
kernel-op-boolean = Combining bodies
# The name of the operation a refusal was given for.
kernel-op-chamfer = Chamfering edges
# The name of the operation a refusal was given for.
kernel-op-copy-faces = Copying faces
# The name of the operation a refusal was given for.
kernel-op-draft = Drafting faces
# The name of the operation a refusal was given for.
kernel-op-fillet = Filleting edges
# The name of the operation a refusal was given for.
kernel-op-from-mesh = Making a body from a mesh
# The name of the operation a refusal was given for.
kernel-op-helical = Building a helical feature
# The name of the operation a refusal was given for.
kernel-op-hole = Drilling holes
# The name of the operation a refusal was given for.
kernel-op-land-import = Placing an imported body
# The name of the operation a refusal was given for.
kernel-op-load-bodies = Loading the geometry
# The name of the operation a refusal was given for.
kernel-op-loft = Building a loft
# The name of the operation a refusal was given for.
kernel-op-mirror = Mirroring the body
# The name of the operation a refusal was given for.
kernel-op-move = Moving the body
# The name of the operation a refusal was given for.
kernel-op-offset-faces = Offsetting faces
# The name of the operation a refusal was given for.
kernel-op-patch = Building a patch
# The name of the operation a refusal was given for.
kernel-op-pattern = Building a pattern
# The name of the operation a refusal was given for.
kernel-op-feature-pattern = Building a pattern of features
# The name of the operation a refusal was given for.
kernel-op-primitive = Building a primitive
# The name of the operation a refusal was given for.
kernel-op-prism = Extruding
# The name of the operation a refusal was given for.
kernel-op-push-face = Moving a face
# The name of the operation a refusal was given for.
kernel-op-recognise = Recognising a mesh
# The name of the operation a refusal was given for.
kernel-op-remove-faces = Removing faces
# The name of the operation a refusal was given for.
kernel-op-replace-faces = Replacing faces
# The name of the operation a refusal was given for.
kernel-op-revolve = Revolving
# The name of the operation a refusal was given for.
kernel-op-save-bodies = Saving the geometry
# The name of the operation a refusal was given for.
kernel-op-shell = Shelling the body
# The name of the operation a refusal was given for.
kernel-op-split-body = Splitting the body
# The name of the operation a refusal was given for.
kernel-op-split-faces = Splitting faces
# The name of the operation a refusal was given for.
kernel-op-stitch = Stitching sheets
# The name of the operation a refusal was given for.
kernel-op-sweep = Sweeping
# The name of the operation a refusal was given for.
kernel-op-take-solid = Taking one solid of several
# The name of the operation a refusal was given for.
kernel-op-tessellate = Preparing the display
# The name of the operation a refusal was given for.
kernel-op-thicken = Thickening
# The name of the operation a refusal was given for.
kernel-op-trim = Trimming
# A patch refusal: too few boundary edges are on the body to close the boundary.
kernel-patch-boundary-open = { $found ->
    [0] None of the { $asked } boundary edges is on the body, and an open boundary does not bound a patch. Select the edges of a closed boundary again.
    [one] Only one of the { $asked } boundary edges is on the body, and an open boundary does not bound a patch. Select the edges of a closed boundary again.
   *[other] Only { $found } of the { $asked } boundary edges are on the body, and an open boundary does not bound a patch. Select the edges of a closed boundary again.
}
# A patch refusal: no face spans these edges.
kernel-patch-not-built = No surface could be spanned across these edges. Select edges that form one closed boundary.
# A sweep refusal; $fault is one of kernel-path-not-joined, kernel-path-no-start-direction, kernel-path-too-short.
kernel-path-broken = The path of the sweep cannot be used: { $fault }. Select the path again.
# A sweep refusal: the edges of the path do not join into one chain.
kernel-path-edges-apart = The edges of the path do not join end to end into one chain. Select edges that follow one another.
# A sweep refusal: edges of the path are no longer on the body.
kernel-path-edges-lost = { $lost ->
    [one] One edge of the path is no longer on the body: the body was rebuilt without it. Select the edges of the path again.
   *[other] { $lost } edges of the path are no longer on the body: the body was rebuilt without them. Select the edges of the path again.
}
# Part of kernel-path-broken: the first piece of the path has zero length.
kernel-path-no-start-direction = its first piece has zero length, so it has no direction at its start
# Part of kernel-path-broken: the curves of the path do not join.
kernel-path-not-joined = its curves do not join end to end into one chain
# Part of kernel-path-broken: the path is too short.
kernel-path-too-short = it is too short
# A split refusal: the plane crosses no face of the body.
kernel-plane-crosses-no-face = The plane does not cross any face of the body. Move the plane so that it cuts the body.
# A thicken refusal: the plate did not join the body.
kernel-plate-not-joined = The plate did not join the body. Check that the face touches the body and the thickness goes the right way.
# A revolve refusal: the profile crosses the axis.
kernel-profile-crosses-axis = The profile crosses the axis of revolution. Move the profile off the axis, or draw the half of the section that lies against it.
# A profile operation refusal: the profile does not close into a face.
kernel-profile-not-closed = The profile does not close into a face. Close the contour in the sketch.
# A push of a face refusal: a curved face moves only between flat neighbours.
kernel-push-curved-face = A curved face moves only between flat neighbours. Select a flat face, or a curved face between flat ones.
# A push of a face refusal; $stage is one of kernel-push-stage-*.
kernel-push-not-built = The face could not be moved: { $stage }. Use a smaller distance.
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-offset = the offset of the curved face did not close into a body
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-result = the body came back empty after the face moved
# Part of kernel-push-not-built: the step that did not come out.
kernel-push-stage-tool = the body that moves the face could not be made from it
# A hole refusal: the counterbore or countersink is not wider than the hole.
kernel-recess-not-wider = The counterbore or countersink of { $recess } is not wider than the hole of { $hole }, so there is no step to cut. Make it wider than the hole.
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-faces = no face could be built on the outlines found
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-regions = the mesh did not split into surfaces
# Part of kernel-mesh-not-recognised: the step that did not come out.
kernel-recognise-stage-sew = the faces did not join into a body
# A removal of faces refusal: the body could not be closed after it.
kernel-remove-faces-not-closed = After removing the faces the body could not be closed: the neighbouring faces do not extend to meet. Remove a whole feature at once (a hole with its bottom, a boss with its top), or fewer faces.
# A removal of faces refusal: the body has as many faces as before.
kernel-removed-no-face = No face was removed: the body came back with as many faces as before. Select the faces again.
# Part of kernel-blend-not-built: which edges.
kernel-scope-every-edge = on every edge of the body
# Part of kernel-blend-not-built: which edges.
kernel-scope-these-edges = on the selected edges
# A loft refusal: one section does not close; $section counts from 1.
kernel-section-not-closed = Section { $section } of { $of } does not close into a loop. Close the contour in its sketch.
# A fault: the saved geometry of a body cannot be read.
kernel-shape-bytes-unreadable = The saved geometry of a body cannot be read. Rebuild the model; if it repeats, save the project and report the problem.
# A shell refusal; $stage is one of kernel-shell-stage-*.
kernel-shell-not-built = The shell could not be built: { $stage }{ $cause }. Try another wall thickness, or make the shell earlier in the timeline while the body is simpler.
# A shell refusal: the body is made of several closed shells.
kernel-shell-of-multi-shell-body = { $shells ->
    [one] A body made of { $shells } shell cannot be shelled whole. Make the shell earlier, before a pattern, a mirror or another shell.
   *[other] A body made of { $shells } shells cannot be shelled whole: it is already hollow or made of copies. Make the shell earlier, before a pattern, a mirror or another shell.
}
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-halves = the two halves of a centred wall did not join
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-offset = the faces could not be offset into a wall
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-opening = a face to open could not be cut through the wall
# Part of kernel-shell-not-built: the step that did not come out.
kernel-shell-stage-wall = the wall could not be cut out of the body
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-unsaid = ; the kernel did not say why
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-bad-normals = ; a face has no direction out at some point, where its surface folds or pinches
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-c0 = ; a face has a crease inside it
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-not-connected = ; what is left after the openings does not hang together
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-trim-edges = ; the offset faces could not be cut where they meet
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-fuse-vertices = ; the corners of the offset faces could not be brought together
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-extend-edge = ; an offset face could not be extended to its neighbour
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-mixed = ; along one edge two faces meet partly smoothly and partly at an angle
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-degenerated-face = ; a face would fold over itself: the wall is thicker than its tightest bend
# Part of kernel-shell-not-built: why the kernel could not offset the faces, after the step.
kernel-offset-cause-no-faces = ; no face of the wall came out
# A shell refusal: the wall is at least as thick as the smallest rounding of the body.
kernel-shell-thickness-over-round = A wall of { $thickness } is not thinner than the smallest rounding of the body ({ $round }): the offset eats it whole and the shell cannot be built. Use a wall thinner than { $round }, or make the rounding larger.
# Part of kernel-not-above-zero: which size.
kernel-size-angle = angle
# Part of kernel-not-above-zero: which size.
kernel-size-depth = depth
# Part of kernel-not-above-zero: which size.
kernel-size-diameter = diameter
# Part of kernel-not-above-zero: which size.
kernel-size-distance = distance
# Part of kernel-not-above-zero: which size.
kernel-size-height = height
# Part of kernel-not-above-zero: which size.
kernel-size-lead = lead of the helix
# Part of kernel-not-above-zero: which size.
kernel-size-leg = chamfer leg
# Part of kernel-not-above-zero: which size.
kernel-size-length = length
# Part of kernel-not-above-zero: which size.
kernel-size-radius = radius
# Part of kernel-not-above-zero: which size.
kernel-size-starts = number of starts
# Part of kernel-not-above-zero: which size.
kernel-size-chord = chord
# Part of kernel-not-above-zero: which size.
kernel-size-surface-radius = radius of the surface the helix runs on
# Part of kernel-not-above-zero: which size.
kernel-size-thickness = thickness
# A refusal: the body has no solid at the place asked; $solid counts from 1.
kernel-solid-missing = { $solids ->
    [one] The body has no piece number { $solid }: it has only one piece. Select a piece that exists.
   *[other] The body has no piece number { $solid }: it has { $solids } pieces. Select a piece that exists.
}
# A fault: an operation that makes a body from nothing was given a body.
kernel-source-unused = The operation was given a body it does not use. Save the project and report the problem.
# A split refusal: the body fell into another number of pieces than asked.
kernel-split-piece-count = { $got ->
    [one] The body falls into one piece instead of { $asked }. Move the plane or set the number of pieces again.
   *[other] The body falls into { $got } pieces instead of { $asked }. Move the plane or set the number of pieces again.
}
# A stitch refusal: the sheets do not touch.
kernel-stitch-nothing-joined = Nothing was stitched: the selected sheets share no edges and do not touch. Select sheets that meet edge to edge.
# Said when the person stopped the work.
kernel-stopped = The operation was stopped.
# A replacement of faces refusal: the sheet does not close the opening.
kernel-surface-does-not-close = { $free ->
    [one] The surface does not close the opening: one edge is left free. Build the patch on the same edges that bound the replaced faces.
   *[other] The surface does not close the opening: { $free } edges are left free. Build the patch on the same edges that bound the replaced faces.
}
# A sweep refusal: the profile could not be carried along the path.
kernel-sweep-not-built = The profile could not be carried along the path. Check that the profile stands at the start of the path, across it.
# A sweep refusal: the profile stopped being a face when carried to the start of the path.
kernel-sweep-profile-lost = Carried to the start of the path, the profile no longer forms a face. Move the profile to the start of the path.
# A thicken refusal: the face cannot be made a plate of this thickness.
kernel-thicken-not-built = The face cannot be made a plate of this thickness. Use a smaller thickness.
# A helical feature refusal: more starts than can be built.
kernel-too-many-starts = { $starts ->
    [one] One start is asked, and at most { $limit } can be built. Make the number of starts smaller.
   *[other] { $starts } starts are asked, and at most { $limit } can be built. Make the number of starts smaller.
}
# A primitive refusal: the tube of a torus is not thinner than its ring.
kernel-torus-through-itself = The tube is not thinner than the ring, so the torus passes through itself. Make the tube radius smaller than the ring radius.
# A trim refusal: the tool does not divide the body.
kernel-trim-divides-nothing = The tool does not divide the body: there is nothing to trim away. Move the tool so that it cuts through the body.
# A trim refusal: no piece lies on the side to keep.
kernel-trim-keeps-nothing = No piece of the sheet lies where it was clicked. Reopen the trim and click the part of the sheet that should stay.
# A fault: the profile came in a layout of another version.
kernel-wire-version = The profile came in a layout of version { $got }, which this program does not read. Save the project and report the problem.
# An export fault: a body to write is not built.
kernel-write-body-not-held = A body to export is not built. Rebuild the model and export again.
# An export fault: the file could not be written.
kernel-write-failed = The { $format } file could not be written. Check that the folder can be written to and the disk has free space.

# The toolpath of the machining: what a refusal of a toolpath, a cutter or a program says.
toolpath-not-finite = A value of the job is not a number. Enter a number.
toolpath-feed-not-positive = A feed of { $feed } mm/min moves nothing. Enter a feed above zero.
toolpath-speed-not-positive = A spindle speed of { $speed } rpm cuts nothing. Enter a speed above zero.
toolpath-diameter-not-positive = A cutter of diameter { $diameter } cuts nothing. Enter a diameter above zero.
toolpath-no-flutes = A cutter with no flutes cuts nothing. Enter at least one flute.
toolpath-flute-length-not-positive = A flute length of { $length } cuts nothing. Enter a length above zero.
toolpath-block-no-box = The stock has no size. Check the parts of the setup.
toolpath-block-no-cell = The stock could not be prepared for the simulation. Check its size.
toolpath-tool-number-zero = Tool number 0 empties the spindle. Enter a tool number from 1.
toolpath-tool-number-past-most = A tool number goes up to { $most }. Enter a lower one.
toolpath-step-down-not-positive = A step down of { $step } never reaches the bottom. Enter a step above zero.
toolpath-lead-out-of-range = A lead of { $size } is not taken. Enter a lead above zero and at most { $most }.
toolpath-slope-out-of-range = A slope of { $slope }° is not taken. Enter an angle from { $least }° to { $most }°.
toolpath-helix-out-of-range = A helix of radius { $radius } is not taken. Enter a radius from { $least } to { $most }.
toolpath-run-out-out-of-range = A run-out of { $size } is not taken. Enter zero or more, at most { $most }.
toolpath-dwell-zero = A pause of no time does nothing. Enter a time above zero.
toolpath-clearance-below-retract = The clearance height { $clearance } stands below the retract height { $retract }. Raise the clearance height.
toolpath-retract-not-above-top = The retract height { $retract } does not stand above the top { $top }. Raise the retract height.
toolpath-feed-above-retract = The feed height { $feed } stands above the retract height { $retract }. Lower the feed height.
toolpath-feed-not-above-top = The feed height { $feed } does not stand above the top { $top }. Raise the feed height.
toolpath-bottom-not-below-top = The bottom { $bottom } does not stand below the top { $top }. Lower the bottom.
toolpath-too-many-passes = A depth of { $depth } at { $step } a step takes too many passes. Enter a larger step.
toolpath-no-holes = A drilling cycle has no hole. Select at least one hole.
toolpath-drill-retract-not-above-bottom = The retract plane { $retract } of the drilling does not stand above its bottom { $bottom }. Raise the retract plane.
toolpath-drill-start-below-retract = The start { $start } of the drilling stands below its retract plane { $retract }. Raise the start.
toolpath-peck-not-positive = A peck of { $peck } never reaches the bottom. Enter a peck above zero.
toolpath-kind-rapid = rapid
toolpath-kind-cut = cut
toolpath-kind-plunge = plunge
toolpath-kind-ramp = ramp
toolpath-kind-lead-in = lead-in
toolpath-kind-lead-out = lead-out
toolpath-kind-retract = retract
toolpath-motion-rapid = a rapid
toolpath-motion-line = a straight move
toolpath-motion-arc = an arc
toolpath-move-not-finite = The toolpath laid a move to a place that is not a number. Report this fault.
toolpath-move-kind-and-motion = The toolpath laid a { $kind } as { $motion }. Report this fault.
toolpath-move-fed-from-nowhere = The toolpath laid a { $kind } before the cutter was placed. Report this fault.
toolpath-move-compensation-off-straight = The toolpath turned cutter compensation on or off along a { $kind } that is not a straight move. Report this fault.
toolpath-move-rapid-compensated = The toolpath laid a rapid move while cutter compensation is on. Report this fault.
toolpath-move-compensation-twice = The toolpath turned cutter compensation on while it was on. Report this fault.
toolpath-move-compensation-not-on = The toolpath turned cutter compensation off while it was off. Report this fault.
toolpath-move-told-off-span = The toolpath laid the line of the part off its compensated stretch. Report this fault.
toolpath-move-z-still-twice = The toolpath moves along Z twice in a row while compensation is on. Report this fault.
toolpath-move-whole-turn = The toolpath laid a whole circle as one move. Report this fault.
toolpath-move-arc-off-circle = The toolpath laid an arc that starts { $start } and ends { $end } from its centre. Report this fault.
toolpath-program-no-tool = The program cuts before a tool is put in. Add a tool change first.
toolpath-program-spindle-off = The program cuts with the spindle stopped. Start the spindle first.
toolpath-profile-no-chains = Nothing to cut along. Select a contour.
toolpath-profile-side-of-open-chain = Contour { $chain } is open and has no outside or inside. Choose left, right or on the contour.
toolpath-profile-tool-too-big = A cutter of { $diameter } leaves nothing of contour { $chain }. Choose a smaller cutter or less stock.
toolpath-profile-stock-on-centreline = A cutter on the contour leaves no stock; { $stock } is not taken. Set the stock to 0 or cut beside the contour.
toolpath-deeper-than-flutes = A depth of { $depth } runs past the flutes ({ $length }). Choose a longer tool or a shallower bottom.
toolpath-profile-lead-on-centreline = A cutter on the contour has no side to lead in from. Choose no lead, or cut beside the contour.
toolpath-profile-piece-not-laid = The path round contour { $chain } was not laid. Report this fault.
toolpath-profile-lead-hits-part = A lead of contour { $chain } cuts into the part. Choose a shorter lead or another entry point.
toolpath-profile-helix-on-centreline = A cutter on the contour has no room for a helix. Choose a ramp, or cut beside the contour.
toolpath-profile-helix-hits-part = The helix of radius { $radius } beside contour { $chain } cuts into the part. Enter a smaller radius, choose a ramp or another entry point.
toolpath-tip-angle-out-of-range = A point angle of { $angle }° is not a drill's. Enter an angle above 0° and under 180°.
toolpath-not-end-mill = This operation cuts with an end mill - flat, ball or bull nose: choose one for it.
toolpath-not-twist-drill = A drilling cuts with a twist drill: choose one for it.
toolpath-not-cone = A V-carving and a chamfer cut with a cone - a V-bit or a chamfer mill: choose one for it.
toolpath-not-hole-cutter = A drilling feeds a cutter down an axis - a drill, a spot drill, a countersink, a tap, a reamer or a counterbore: choose one for it.
toolpath-not-thread-mill = A thread milling cuts with a thread mill: choose one for it.
toolpath-cycle-not-of-cutter = This cycle does not suit the tool: a tap is fed by tapping, a reamer fed out, a spot drill in one stroke. Choose the cycle by the tool.
toolpath-pitch-out-of-range = The pitch { $pitch } does not fit a cutter of { $diameter }. Enter a pitch above zero and under the diameter.
toolpath-no-rows = A thread mill of rows has at least one row of teeth. Enter the number of rows.
toolpath-across-out-of-cone = A cone of { $diameter } cannot stand { $across } wide at the mouth. Enter a width past the flat of its point and up to its diameter, or choose a wider cutter.
toolpath-pitch-not-of-cutter = The teeth of this thread mill are { $cutter } apart and cut no thread of pitch { $thread }. Choose a single-point thread mill or one of that pitch.
toolpath-chamfer-not-positive = A chamfer { $width } wide cuts nothing. Enter a width above zero.
toolpath-tip-offset-below-zero = The tip cannot stay { $offset } above the chamfer. Enter zero or more.
toolpath-corner-past-radius = A corner of { $corner } does not fit a bull nose of radius { $radius }. Enter a corner above 0 and at most the radius.
toolpath-included-angle-out-of-range = An angle of { $angle }° between the flanks is not a cone cutter's. Enter an angle above 0° and under 180°.
toolpath-face-lead-out-of-range = A lead of { $angle }° is not a face mill's. Enter an angle from 10° to 90°.
toolpath-tip-past-diameter = A flat of { $tip } at the point does not fit a cutter { $diameter } across. Enter a flat from 0 to under the diameter.
toolpath-no-cutting-data = The material holds no cutting data for { $class } of this cutter material. Choose another material or type the speed and the feed.
toolpath-no-spindle-max = The material asks a share of the highest spindle speed, and the machine does not say it. Choose a machine or type the speed.
toolpath-rates-not-positive = The depth, the width of the cut or the numbers of the material give no speed or feed above zero. Check them.
toolpath-tap-past-feed = A tap of { $pitch } pitch goes down that much a turn: at the slowest turns of the spindle it would be fed faster than the machine feeds down, { $feed } mm/min, and tear the thread. Mill the thread with a thread mill, or choose a machine with slower turns.
toolpath-material-no-cutting = The material holds no cutting data: give it the data of at least one class of cutters.
toolpath-material-table = The table of the chip per tooth for { $class } does not read: give rows by rising diameter, each low not past its high, every number above 0.
toolpath-material-spindle = The spindle for { $class } is asked as a number not above 0, or a share past 1: enter a speed, turns above 0 or a share up to 1.
toolpath-material-plunge = The plunge for { $class } is not a share of the feed: enter a share above 0 and up to 1.
toolpath-material-twice = The material holds two data for { $class } of one cutter material: keep one.
toolpath-material-no-source = The data for { $class } name no source: name where the numbers come from.
toolpath-class-end-mill = end mills
toolpath-class-cone = cone cutters
toolpath-class-drill = drills
toolpath-class-tap = taps
toolpath-class-reamer = reamers
toolpath-class-thread-mill = thread mills
toolpath-stepover-not-positive = A stepover of { $stepover } clears nothing. Enter a stepover above zero.
toolpath-stepover-past-ring = A stepover of { $stepover } leaves ridges between the rings: this cutter takes up to { $most }, half of the flat of its tip.
toolpath-stepover-past-row = A stepover of { $stepover } leaves strips between the rows: this cutter takes up to { $most }, the flat of its tip.
toolpath-stock-past-tool = A stock of { $stock } takes the cutter's centre past the walls (radius { $radius }). Enter a stock above minus the radius.
toolpath-pocket-tool-too-big = A cutter of { $diameter } fits nowhere in the pocket. Choose a smaller cutter or less stock.
toolpath-pocket-helix-too-wide = The helix of radius { $radius } does not fit in the pocket. Enter a smaller radius or choose a ramp.
toolpath-pocket-lead-hits-wall = The lead does not fit beside the walls of the pocket. Enter a smaller lead, or choose none.
toolpath-pocket-compensation-needs-lead = Cutter compensation goes on along the lead-in and off along the lead-out. Choose a straight or arc lead-in and lead-out.
toolpath-pocket-compensation-with-relief = Cutter compensation cannot cut relieved inner corners. Choose rounded corners, or compensation in computer.
toolpath-pocket-compensation-gouges = The control cannot offset the walls of the pocket by the radius of a { $diameter } cutter: an inner arc or corner is tighter than the cutter. Choose a smaller cutter, or compensation in computer.
toolpath-pocket-no-room-to-enter = The pocket has no room for the cutter to go down round a circle of radius { $radius }. Choose clearing by rings.
toolpath-pocket-no-regions = Nothing to clear. Select a closed contour.
toolpath-pocket-too-many-rings = The pocket would take more than { $most } rings. Enter a larger stepover.
toolpath-pocket-too-many-steps = An adaptive clearing would take more than { $most } steps. Enter a larger optimal load.
toolpath-pocket-piece-not-laid = The path of the pocket was not laid. Report this fault.
toolpath-rest-nothing-left = The operations before left nothing here to cut. Take a smaller cutter, go deeper, or cut all of it.
toolpath-rest-not-reached = A cutter of { $diameter } gets into none of what is left here. Take a narrower cutter.
toolpath-rest-no-finish = A finishing pass goes round the whole wall, and only what is left is cut here. Switch off the finishing pass, or cut all of it.
toolpath-rest-no-leads = Leads are laid for whole rings, and only what is left is cut here. Choose no lead-in and no lead-out, or cut all of it.
toolpath-rest-no-compensation = Compensation follows whole walls, and only what is left is cut here. Choose compensation in CAM, or cut all of it.
toolpath-rest-no-relief = Relieved corners are cut round the whole wall, and only what is left is cut here. Switch off the relief, or cut all of it.
toolpath-carve-no-regions = Nothing to carve. Select a closed contour, a region or a text.
toolpath-carve-too-many-places = The outlines would be walked at more than { $most } places. Report this fault.
toolpath-carve-floor-too-wide = The floor wider than the cone would take more than { $most } rings. Enter a smaller depth, or clear the floor with a pocket and carve the letters alone.
toolpath-bore-no-holes = No hole to bore. Select round holes.
toolpath-bore-tool-not-narrower = A cutter of { $tool } does not go round in a hole of { $hole }. Choose a narrower end mill, or drill the hole.
toolpath-bore-core-stands = Boring the wall alone would leave a core standing on the floor of the blind hole of { $hole }. Bore the whole hole, or choose a wider end mill.
toolpath-bore-too-steep = A pitch of { $pitch } on a circle of radius { $radius } is steeper than the cutter goes down. Enter a smaller pitch.
toolpath-bore-too-many-rings = The hole would take more than { $most } rings. Choose a wider end mill.
toolpath-bore-too-many-turns = The boring would take more than { $most } turns. Enter a larger pitch.
toolpath-thread-no-threads = No thread to mill. Select round holes.
toolpath-thread-cutter-too-wide = A thread mill of { $cutter } does not go round in a hole of { $hole }. Choose a narrower thread mill.
toolpath-thread-no-depth = A thread of { $major } is no wider than the hole of { $hole }. Enter a larger thread, or drill a smaller hole.
toolpath-thread-rod-too-thin = The rod { $rod } is no wider than the bottom of the thread { $minor }. Enter a smaller thread or select a wider rod.
toolpath-thread-tip-fills-hole = The end of the thread mill stands { $tip } under its teeth, and there is { $depth } down to the bottom. Choose a thread mill with teeth nearer its end.
toolpath-thread-passes-out-of-range = { $passes } passes are out of range. Enter from 1 to { $most }.
toolpath-thread-too-many-turns = The thread would take more than { $most } turns. Enter a coarser pitch or a shorter thread.
toolpath-face-too-many-rows = The facing would take more than { $most } rows. Enter a larger stepover.
toolpath-finish-not-positive = A finishing pass needs a thickness above 0 to take. { $stock } is given.
toolpath-finish-past-ring = A layer of { $stock } for the finishing pass leaves a ridge on the floor along the walls: this cutter takes up to { $most }, half of the flat of its tip.
toolpath-slot-narrower-than-tool = A slot { $width } wide is narrower than its cutter of { $diameter }: take a narrower cutter or a wider slot.
toolpath-wide-slot-needs-flat = This cutter is a ball: it leaves ridges on the floor of a slot wider than itself. Take an end mill with a flat tip, or type the diameter of the cutter as the slot width.
toolpath-overcut-below-zero = A cut goes 0 or more below its bottom. { $overcut } is given.
toolpath-tabs-of-nothing = Tabs need a count of 1 or more, a width and a height above 0.
toolpath-tabs-past-depth = Tabs { $height } high leave nothing cut in a depth of { $depth }. Enter a smaller height.
toolpath-profile-tabs-too-many = The tabs take more than half of the contour. Enter fewer or narrower tabs, or choose a thinner cutter.
toolpath-profile-too-many-aside = The side passes would take more than { $most } rings. Enter a larger stepover.
toolpath-profile-compensation-on-centreline = Cutter compensation needs the cutter beside the contour. Choose outside, inside, left or right, or choose compensation in computer.
toolpath-profile-compensation-needs-lead = Cutter compensation goes on along the lead-in and off along the lead-out. Choose a straight or arc lead-in and lead-out.
toolpath-profile-compensation-with-relief = Cutter compensation cannot cut relieved inner corners. Choose rounded corners, or compensation in computer.
toolpath-profile-compensation-with-tabs = Compensation in control cannot rise over a tab at the corner where the contour begins. Choose another entry point, make the tabs narrower, or choose compensation in computer or by wear.
toolpath-profile-compensation-gouges = The control cannot offset contour { $chain } by the radius of a { $diameter } cutter: an inner arc or corner is tighter than the cutter. Choose a smaller cutter, or compensation in computer.

# The writing of G-code (qymcad-post): the names of what a controller file holds, why a file was not read and why
# a program was not written.
post-number-axis = coordinate
post-number-feed = feed
post-number-spindle = spindle speed
post-number-dwell = dwell time
post-block-start = start block
post-block-safe-start = safe start block
post-block-tool-change = tool change block
post-block-end = end block
post-plane-xy = XY
post-plane-xz = XZ
post-plane-yz = YZ
post-cycle-drill = drilling
post-cycle-drill-dwell = drilling with a dwell
post-cycle-peck = peck drilling
post-cycle-chip-break = chip-breaking drilling
post-cycle-tap = tapping
post-cycle-tap-left = left-hand tapping
post-cycle-feed-out = reaming, fed out
post-cycle-feed-out-dwell = reaming with a pause, fed out
post-coolant-flood = flood coolant
post-coolant-mist = mist coolant
post-controller-not-a-file = A controller is one file, not a folder. Choose the controller file itself.
post-controller-too-big = The controller file is larger than { $limit } bytes. Choose a controller file, not another file.
post-controller-not-text = The controller file is not text. Choose a controller file saved as text.
post-controller-not-ron = The controller file cannot be read, line { $line }, column { $column }: { $wrong }.
ron-file-unknown-word = there is no word { $word } here, only { $known }
ron-file-missing-field = the record that ends here lacks { $field }
ron-file-field-twice = { $field } is given twice
ron-file-spelling = check the brackets, the commas, the quotes and the value itself
ron-file-too-big = The file is larger than { $limit } bytes: it is not read.
ron-file-not-text = The file is not text: open it in a text editor and save it as UTF-8.
ron-file-not-ron = The file does not read at line { $line }, column { $column }: { $wrong }.
post-controller-bad-id = The controller has no id to know it by. Give it an id in the file.
post-controller-bad-extension = The file extension of the controller may hold only letters and digits. Correct the extension in the file.
post-controller-bad-file-name = The names of the files must begin with two Latin letters or more and leave room for eight characters after them. Correct `file_name` in the file.
post-controller-bad-number-format = The { $role } format asks more than six decimals or no digits before the point. Correct the format in the file.
post-controller-template-unclosed = In the { $block }, line { $line }: a brace at character { $at } is not closed. Close the brace in the file.
post-controller-template-stray-brace = In the { $block }, line { $line }: a closing brace at character { $at } has no opening one. Remove the brace from the file.
post-controller-template-unknown = In the { $block }, line { $line }: there is no placeholder { $name }. Correct the name in the file.
post-controller-call-unclosed = In the call of the cycle "{ $cycle }": a brace at character { $at } is not closed. Close the brace in the file.
post-controller-call-stray-brace = In the call of the cycle "{ $cycle }": a closing brace at character { $at } has no opening one. Remove the brace from the file.
post-controller-call-unknown = In the call of the cycle "{ $cycle }": the cycle has no value { $name }. Correct the name in the file.
post-controller-sweep-out-of-range = The widest arc of one block must be above 0 and at most 360 degrees. Correct it in the file.
post-controller-sag-not-positive = The deviation of arcs written as lines must be above zero. Correct it in the file.
post-controller-bad-line-numbers = Line numbers need a step above zero and a first number under the highest. Correct them in the file.
post-controller-bad-program-number = The program number takes at most ten digits and a highest number above zero. Correct it in the file.
post-controller-bad-replacement = The replacement of a refused comment character must be printable and not refused itself. Correct it in the file.
post-controller-bad-offsets = The numbered work offsets need a count above zero and numbers up to 65535. Correct them in the file.
cam-machine-generic-router = Router (any size)
cam-machine-generic-mill = Mill (any size)
cam-machine-typical-3018 = Desktop router 3018 (typical)
cam-machine-typical-hobby = Hobby router (typical)
cam-machine-typical-workshop = Workshop router (typical)
cam-machine-typical-bench-mill = Bench-top mill (typical)
cam-machine-typical-vmc = Machining centre (typical)
toolpath-class-single-flute = single flute end mills
toolpath-class-compression = compression end mills
toolpath-class-ball = ball end mills
toolpath-remark-from-preset = The feeds and speeds are the cutter's own preset.
toolpath-remark-spindle-held = The cutter asks { $asked } rpm, the machine gives { $held }: the feed is worked out by its speed.
toolpath-remark-spindle-assumed = The speeds of the machine are not known: the material asks { $asked } rpm, { $held } is offered. Choose the machine with "Choose machine".
toolpath-remark-too-fast = The spindle turns { $held } rpm at its slowest, and this material takes { $asked }: the cutter will burn. Choose a smaller cutter or a slower spindle.
toolpath-remark-feed-held = The cutter asks a feed of { $asked } mm/min, the machine gives { $held }.
toolpath-remark-chip-thin = The chip is { $chip }, thinner than { $low }: the cutter rubs instead of cutting. Lower the speed of the spindle or raise the feed.
toolpath-body-not-positive = A size of the tool is { $size }. Enter a size above 0.
toolpath-shorter-than-flutes = The tool is { $length } long, shorter than its flutes of { $flutes }. Enter a greater length.
toolpath-preset-twice = Two presets of the cutter are for one stock. Choose another stock for one of them.
toolpath-preset-refused = A preset of the cutter does not read. Type its numbers again.
toolpath-preset-chip = The chip of a preset of the cutter does not read: give the thinnest not past the thickest, both above 0.
toolpath-preset-spindle = The speed of a preset of the cutter does not read: give a speed or turns above 0, or a share above 0 and at most 1.
toolpath-preset-plunge = The plunge of a preset of the cutter does not read: give a share of the feed above 0 and at most 1.
machine-problem-not-a-file = A machine is one file, not a folder. Choose the machine file itself.
machine-problem-too-big = The machine file is larger than { $limit } bytes. Choose a machine file, not another file.
machine-problem-not-text = The machine file is not text. Choose a machine file saved as text.
machine-problem-not-ron = The machine file cannot be read, line { $line }, column { $column }: { $wrong }.
machine-problem-newer = The machine file is of format { $format }, written by a newer program. Update the program to read it.
machine-problem-bad-id = The machine has no id to know it by. Give it an id in the file.
machine-problem-bad-controller = The machine names no controller. Give the id of its controller in the file.
machine-problem-travel-not-positive = A travel of an axis must be above zero. Correct it in the file.
machine-problem-plate-not-positive = A size of the table must be above zero. Correct it in the file.
machine-problem-spindle-range-bad = The speeds of the spindle must be above zero, the slowest not above the fastest. Correct them in the file.
machine-problem-rate-not-positive = A rapid or a fastest feed must be above zero. Correct it in the file.
machine-problem-no-pockets = A tool changer needs at least one pocket. Correct it in the file.
machine-problem-change-time = The time of a tool change must be above zero seconds. Correct it in the file.
machine-problem-nose-bad = The spindle nose in the file: { $why } Correct it in the file.
cam-path-past-travel = The path runs { $path } along { $axis }, past the { $travel } the axis travels. Split the work into setups, or choose a larger machine.
cam-speed-past-spindle = The spindle is asked { $speed } rpm, outside its range of { $min }-{ $max } rpm. Change the speed of the operation.
cam-feed-past-machine = The feed of { $feed } mm/min along { $way } is faster than the machine feeds there, { $most } mm/min. Lower the feed of the operation.
cam-tool-past-pockets = Tool { $number } is past the { $pockets ->
    [one] one pocket
   *[other] { $pockets } pockets
} of the changer. Choose a tool number up to { $pockets }.
post-refused-arc-not-writable = The controller cannot write an arc in the { $plane } plane. Choose a controller that writes arcs there, or let it write arcs as lines.
post-refused-arc-too-many-pieces = An arc would take more than { $most } blocks. Allow a wider arc in one block, or a larger deviation for arcs written as lines.
post-refused-out-of-order = The program of the operation breaks the order of its moves. Report this fault.
post-refused-cycle-not-writable = The controller does not run { $cycle }. Let the controller write the cycle as moves.
post-refused-number-out-of-format = The { $role } { $value } has more digits than the controller reads. Choose a controller that reads more digits, or move the part nearer the origin.
post-refused-line-too-long = Line { $line } has { $length } characters; the controller reads at most { $max }. Shorten the name of the operation or the block of the controller.
post-refused-line-numbers-exhausted = The program has more blocks than line numbers up to { $max }. Let the line numbers start again, or split the operation.
post-refused-program-number = Program number { $number } is above the highest the controller takes, { $max }. Choose a program number up to { $max }.
post-refused-coolant-not-writable = The controller has no word for { $coolant }. Turn the coolant off, or choose a controller that has a word for it.
post-refused-offset-not-writable = The controller has no work offset number { $index }. Choose a work offset the controller has.
post-refused-compensation-not-read = The controller does not read cutter compensation (G41, G42). Choose compensation in computer for the contour, or a controller that reads it.
post-refused-compensation-no-room = The lead is shorter than the last digit the controller reads, so cutter compensation (G41, G42) cannot go on or off along it. Make the lead longer.
post-refused-no-tool = The { $block } names the tool, and the program changes no tool. Add a tool change, or take the tool out of the { $block }.
post-refused-no-spindle-speed = The { $block } names the spindle speed, and the program does not start the spindle. Start the spindle, or take the speed out of the { $block }.

cam-nothing-to-import = Select a body of a part to bring into the machining.
cam-part-already-imported = This body is already in the machining.
cam-part-twice = The same body is selected twice: select each body once.
cam-no-such-part = The part is no longer in the machining.
cam-copy-no-shape = The body has no exact shape: select a solid body of a part.
cam-part-unchanged = The part is as it was brought in: there is nothing to bring in again.
cam-section-unreadable = The machining data of this file does not read. It is kept as it is.
cam-section-unwritable = The machining data could not be written.
cam-section-newer = The machining data was written by a newer version of the program (version { $found }; this one reads up to { $reads }). Update the program to work with it.
cam-setup-no-parts = A setup needs at least one part: select the parts to machine.
cam-setup-part-twice = A part is named twice in the setup.
cam-no-such-setup = This setup is no longer in the machining.
cam-setup-unchanged = The setup is as asked: there is nothing to change.
cam-order-unchanged = The operations of the setup already stand in the order of their tools.
cam-kit-empty = The copy of the machine or of its controller is empty. Choose the machine again.
cam-kit-unchanged = The project is written for this machine and controller already.
cam-setup-place-out-of-range = A place on the table must be within 10 m of its middle.
cam-kit-not-held = This setup takes the machine of the project and keeps none of its own. Change the machine with "Choose machine".
cam-no-chain = The contour runs along no chain: select an edge or a face of a part.
cam-no-rows-named = Select rows of the work plan.
cam-chains-at-levels = The chains lie at two heights of the setup: one operation cuts chains of one height. Make an operation for each height.
cam-part-in-setup = The part is machined in a setup: remove the setup first.
cam-setup-part-cut = An operation of the setup cuts this part or has its Z zero on it: remove the operation first, or keep the part in the setup.
cam-setup-margin-out-of-range = A margin of the stock must be from 0 to 1000 mm.
cam-setup-box-under-parts = The box of the stock is smaller than the parts. Make it larger, or choose Around the parts.
cam-setup-bar-under-parts = The bar is thinner than the parts, or shorter than them with the top margin. Type larger sizes, or clear them.
cam-setup-body-under-parts = The body taken as stock does not hold the parts: a piece of them would stand in the air. Take a body round the parts, or another kind of stock.
cam-setup-stock-is-part = The body of the stock is one of the parts to machine. Select another body.
cam-setup-rest-not-before = The rest must be of a setup worked before this one.
cam-setup-zero-off-parts = The zero is on a part that is not in this setup. Select the zero again.
cam-setup-face-off-parts = The face is on a part that is not in this setup. Select a face of a part of the setup.
cam-sheet-thickness-out-of-range = A sheet must be from 0.01 to 1000 mm thick.
cam-sheet-no-outline = The sketch cuts no sheet: no contour of it is closed.
cam-sheet-gone = The sketch of this sheet is deleted in the CAD.
cam-setup-no-such-offset = The work offset must be G54 or later.
cam-no-such-operation = This row is no longer in the work plan.
cam-sim-stopped = The calculation of the machining was stopped: a new one is being computed.
cam-operation-unchanged = Nothing to change: the plan already holds it so.
cam-operation-kind-changed = The operation is of another kind: change it with its own tool.
cam-curves-cross = The contours cross each other. Select them one at a time.
cam-no-such-tool = An operation names a tool the table of tools does not hold: choose a tool for it.
cam-tool-not-fit = The tool does not cut what the operation asks: choose an end mill for a contour or a slot, one with a flat tip for a pocket, flat areas or a facing, any but a drill for an engraving, a drill for a drilling.
cam-tool-in-use = An operation cuts with this tool: choose another tool for that operation first.
cam-tool-unchanged = The tool is already like this: change a size or choose another cutter.
cam-tool-number-held = Another cutter of the table is T{ $number }: give this one a free number.
cam-tool-twice = The table holds this tool already, under the same number: choose it for the operations instead.
cam-nothing-to-add = Nothing to add: no operation is asked.
cam-curves-broken = The curves do not run end to end: select a curve of one run.
sketch-runs-nothing = Select curves, a text or a contour of a sketch.
sketch-runs-two-sketches = The curves lie in two sketches: select curves of one sketch.
sketch-runs-unseated = The sketch is not placed yet: wait for the rebuild.
sketch-runs-construction = A construction curve is not cut: select a curve of the geometry.
sketch-runs-broken = The curves do not run end to end: select a curve of one run.
sketch-runs-not-a-spot = A hole stands at a point or at a whole circle: select points, circles or the sketch.
cam-holes-two-diameters = The holes are of two diameters: one drill makes one, select holes of one diameter.
cam-drill-wider-than-hole = The drill { $drill } is wider than the hole { $hole }: it would spoil the part.
cam-tap-not-of-hole = A tap of { $tap } does not go into a hole of { $hole }: it is drilled for another thread. Choose the tap of the hole, or drill the hole for this tap first.
cam-holes-not-of-copy = The holes were taken from a copy of the part that is no longer in the machining: select them again.
cam-hole-not-along-z = A hole does not run down the axis Z of the setup: drill it in a setup that stands it upright.
cam-part-not-in-setup = The operation cuts a part its setup does not machine: add the part to the setup.
cam-chain-not-of-copy = The contour was taken from a copy of the part that is no longer in the machining: pick the contour again.
cam-chain-not-closed = The contour does not close: pick edges that go round.
cam-chamfer-past-outline = The point of the cone stands { $off } off the edges and does not fit inside this outline. Enter a smaller tip offset, or choose a cone with a smaller flat at its point.
cam-chain-not-level = The contour does not lie level in the setup: pick a contour parallel to the table.
cam-no-more-ids = The machining holds as many parts as it can count: remove parts that are not needed.
cam-pick-not-a-part-body = Select a body of a part.
cam-body-not-built = The body of the part is not built yet: let the part rebuild, then try again.
cam-part-not-brought-in = The part is not in the machining.
cam-step-machine = Choose the machine
cam-step-import = Bring parts into the machining
cam-step-reimport = Bring part in again
cam-step-remove = Take part out of the machining
# The step that lays a part again.
cam-step-lay-part = Lay part
# A refusal.
cam-part-not-laid = The part is moved or turned by what is no number. Type a number.
cam-step-setup-add = Make setup
cam-step-setup-change = Change setup
cam-step-setup-remove = Remove setup
cam-no-setup-picked = Select a setup.
cam-no-controller = The controller chosen is neither built in nor among your controller files: press "Choose machine" and choose another.
cam-machine-gone = The machine chosen is neither built in nor among your machine files, and the project keeps no copy of it: press "Choose machine" and choose another.
cam-machine-controller-gone = The controller the machine names is neither built in nor among your controller files: put its file back or correct the machine.
cam-kit-unread = The copy of the machine kept with the project cannot be read: press "Choose machine" and choose the machine again.
cam-gcode-file = G-code program
cam-no-operation-picked = Select a row of the work plan.
cam-write-no-operation = Select an operation of the work plan to write its program.
cam-setup-not-written = { $operation }: { $why } No program of the setup is written.
cam-setup-no-operations = The setup has no operations to write. Add an operation first.
cam-nothing-worked = Every operation of the setup is suppressed: enable one first.
cam-write-left-out = The operation is suppressed: enable it first to write its program.
cam-no-row-picked = Select one setup or one operation in the Work plan first.
cam-no-tool-picked = Select a tool of the table.
cam-move-no-place = Drop the row above or below another row, or on a setup.
cam-step-contour-change = Change contour
cam-step-operation-remove = Remove from the work plan
cam-step-operation-move = Change the order of work
cam-step-setup-move = Change the order of setups
cam-pick-not-a-copy = Select a part on the table: what is picked is no part brought into the machining.
cam-setup-margin-not-number = Type a margin as a number.
cam-setup-material-gone = The material chosen is in no library any more. Choose another, or put its library back.
cam-step-contour = Add contour
cam-step-pocket = Add pocket
cam-step-pocket-change = Change pocket
cam-step-slot = Add slot
cam-step-slot-change = Change slot
cam-step-face = Add facing
cam-step-face-change = Change facing
cam-step-flats = Add flat areas
cam-step-flats-change = Change flat areas
cam-holes-not-a-hole = What is selected is no hole drilled from the top of the setup: select the wall or the rim of a hole.
cam-holes-free-form = The part is a free form, and no round holes can be found in it. Place the centres of the holes as points of a sketch and select them.
cam-thread-not-a-rod = This is not a round rod standing along the tool. Select the wall or the rim of a rod, or choose a thread in a hole.
cam-step-drill = Add drilling
cam-step-drill-change = Change drilling
cam-find-holes-none = The part has no hole to drill from the top of this setup.
cam-step-find-holes = Find holes
cam-step-tool-remove = Take a tool out of the table
cam-step-tool-update = Update a tool from its library
cam-step-tool-number = Number a tool
cam-step-engrave = Add engraving
cam-step-engrave-change = Change engraving
cam-step-v-carve = Add V-carving
cam-step-v-carve-change = Change V-carving
cam-step-rough-3d = Rough 3D
cam-step-rough-3d-change = Change a 3D roughing
cam-step-waterline = Waterline
cam-step-waterline-change = Change a waterline
cam-step-parallel = Parallel
cam-step-parallel-change = Change parallel rows
cam-step-project = Engrave on a surface
cam-step-project-change = Change an engraving on a surface
cam-step-pencil = Pencil
cam-step-pencil-change = Change a pencil
cam-surface-no-part = No part is chosen to go over, or one is chosen twice: select the parts
cam-surface-not-meshed = The surface of the part cannot be read: bring the part in again
cam-surface-too-many = The copies of the part take more than { $most } triangles together, too many to compute at once. Lay fewer copies, or divide them between operations
cam-surface-coarse = The part is read with facets { $strays } off its surface, coarser than the tolerance { $tolerance }: type a tolerance of { $least } or more
cam-step-chamfer = Add chamfer
cam-step-chamfer-change = Change chamfer
cam-step-manual = Add manual step
cam-step-manual-change = Change manual step
cam-manual-no-setup = Set up a part first: a manual step stands in a setup.
cam-manual-blank = Type what to do: the manual step has no words.
cam-op-setup-gone = The setup chosen is gone: choose another on the bar.
cam-op-setup-not-of-part = The setup chosen does not hold this part: choose a setup with it on the bar.
cam-lack-part = Bring a part in first: press "Bring part in".
cam-step-setup-activate = Activate setup
cam-step-order-by-tools = Order operations by tools
cam-step-rows-carry = Move to another setup
cam-step-rename = Rename in the work plan
cam-step-leave-out = Suppress in the work plan
cam-step-work = Enable in the work plan
cam-step-operation-copy = Duplicate operation
cam-step-setup-copy = Duplicate setup
cam-op-setup-several = The active setup does not hold this part, and several others do: choose the setup on the bar.
cam-write-old-copy = { $why } To write by the old copy, right-click the row in the Work plan and choose “Write the program of the copy as it was brought in”.
cam-write-clashes = { $operations }: { $why } To write it anyway, press “Write with clashes” beside the program in the Programs window.
cam-write-clashes-checking = The paths are still being checked for clashes. Press again in a moment.
cam-manual-too-long = The words of a manual step are too long: { $most } characters at most.
cam-change-by-hand = Change the tool to T{ $number } by hand and touch it off for Z
cam-touch-on-faced = Touch this tool off on the faced top and set Z zero there
cam-touch-face-not-of-copy = The part has changed and the face for the Z zero is of its earlier copy: open the operation and click the face again
cam-touch-face-not-up = A tool cannot be touched off on this face: click a flat face that looks at the spindle
cam-touch-face-covered = The face for the Z zero is still under material: no operation above goes down to it. Move this operation below the one that uncovers the face, or choose another zero
cam-touch-face-cut-away = The face for the Z zero is cut away by a facing before this operation: choose another zero
cam-touch-on-face = Touch this tool off on the face that stands at Z { $level } from the zero of the setup and set Z zero there
cam-touch-set-back = The Z zero is the one of the setup again: set it back there
cam-touch-set-back-faced = The Z zero is the one of the setup again: touch this tool off on the faced top and set Z { $level } there
cam-sheet-touch-on-face = Operation { $number }: touch the tool off on the face that stands at Z { $level } from the zero of the setup and set Z zero there
cam-sheet-touch-set-back = Operation { $number }: the Z zero is the one of the setup again, set it back there
cam-sheet-touch-set-back-faced = Operation { $number }: the Z zero is the one of the setup again, touch the tool off on the faced top and set Z { $level } there
cam-before-this = Before this: { $words }
cam-after-this = After this: { $words }
cam-sketch-not-of-part = The sketch is not on a part brought in: bring its part into the machining first.
cam-cut-no-setup = The part has no setup: make a setup of it first.
cam-cut-parts-of-no-setup = The parts selected are of no one setup: select parts of one setup, or make a setup of them all.
cam-cut-not-number = Type the depth, the cutter and the step as numbers.
cam-cut-into-part = The cutter goes { $into } into the part. To stop at its face, set the depth to { $depth }.
cam-cut-into-bare-part = The cutter goes { $into } into the part, and there is no stock over it to take away. To cut the part out, take «Cut contour» outside; to make a pocket, select its edges.
cam-cut-leaves-foot = The tip of the cutter is rounded: it leaves a foot { $high } high along the bottom of the wall. For a straight wall set «Cut below the bottom» to { $below }.
cam-piece-let-go = { $cut } cuts this place out through the stock earlier and leaves no tabs: nothing holds it any more. Put this operation above it in the plan, or, if a contour cut it, leave tabs on that contour.
cam-pocket-leaves-foot = The tip of the cutter is rounded: it leaves a foot { $high } high along the bottom of the wall. For a straight wall set the depth to { $depth }.
cam-pocket-own-bottoms = Each part is cleared to its own depth, the depth shown is that of the first. Type a depth to clear all of them to one level.
cam-pocket-levelled = The parts are cleared to depths of their own now. Enter clears all of them to the one depth shown.
cam-chain-pick-copy = Select a face or edges of a part on the table, or a contour of its sketch.
cam-chain-two-copies = The faces and edges are of two parts: select them on one part.
cam-chain-one-face = Select one level face, or edges and walls: a contour runs along one of the two.
cam-flats-not-up = Select level faces open to the spindle: this one is tilted, upright or looks down.
cam-flats-covered = The part hangs over the selected face: the cutter cannot get to it from above.
cam-flats-none = The part has no level areas open from above in this setup. Turn the part over or choose another operation.
cam-flats-free-form = The part is a free form and has no flat areas. Cut it with Rough 3D, Waterline or Parallel, or draw the place to clear as a sketch and use Clear pocket.
cam-flats-open = The body of the part is open at the level of an area, so what stands around it is unknown. Mend the body in the CAD and bring the part in again.
cam-flats-unreached = Areas too narrow for this cutter or its helix, left uncut whole or in part: { $count }. Take a narrower cutter for them, or another way down.
cam-path-rooms-uncut = Places the cutter does not get into, left uncut: { $count }. Take a narrower cutter, or cut them by another operation.
cam-path-drawing-off-part = A part of the drawing { $length } long stands off the part and is not cut.
cam-rest-after-uncut = An operation before this one in the setup has no path, so what it leaves is not known. Mend that operation, or leave it out of the work.
cam-rest-coarse = The stock is counted in cells of { $cell }, too coarse for this cutter to find the rest by. Take a cutter of at least { $least }, or cut all of it.
cam-flats-no-face = Select the level faces to clear: the whole part is selected.
cam-flats-left-covered = Level faces the part hangs over, left out: { $count }.
cam-flats-hangs = The part hangs beside a flat area, and the cutter goes into it there. Take other areas with «Only the selected», or turn the part over in another setup.
cam-flats-neighbour = Another part of the setup stands beside a flat area, and the cutter goes into it past the edge. Take a narrower cutter or move the parts apart.
cam-aside-neighbour = Another part of the setup stands in the stock, and passes to its edge cut into it. Set «Side passes» to «One».
cam-curves-open = The contour is open. Close it in the sketch, or cut a slot along it.
cam-curves-mixed = Take either a sketch or the part itself for one operation.
cam-copy-drawing = The part is still being drawn: wait a moment.
cam-copy-undrawn = The part could not be drawn: bring it in again.
cam-chain-face-not-flat = The face is not flat: select a flat face, or the edges round it.
cam-chain-free-form = The part is a free form, and the selected face has no flat place with a contour of its own. Draw the place to cut as a sketch, or cut the part with Rough 3D, Waterline or Parallel.

tooling-not-a-file = A library of cutters or materials is one file, not a folder.
tooling-too-big = The library is larger than { $limit } bytes: it is not read.
tooling-not-text = The library is not text: open it in a text editor and save it as UTF-8.
tooling-not-ron = The library does not read at line { $line }, column { $column }: { $wrong }.
tooling-newer = The library is of format { $format }, newer than this program reads: update the program.
tooling-bad-id = The id of the library is empty or has spaces at its ends: give it an id.
tooling-bad-key = The key "{ $key }" is no key: use lower-case letters, digits and dashes.
tooling-key-twice = Two records of the library have the key "{ $key }": give each its own.
tooling-not-written = The library could not be written as text.
tooling-cutter-refused = The cutter "{ $key }": { $why }
tooling-material-unread = The material "{ $key }": { $why }
cam-tool-gone = The tool chosen is no longer in the table or on the shelf: choose another.
cam-tool-not-of-library = The tool was not taken from a library: change it on the bar of an operation instead.
cam-tool-library-gone = The library this tool came from, or its cutter, is no longer on the shelf.

## Clamps, holders and collisions of the Machining

cam-no-such-fixture = This clamp is no longer in the machining.
cam-fixture-unchanged = The clamp is as asked: there is nothing to change.
cam-part-is-fixture = This part holds the stock as a clamp. Remove the clamp first.
cam-fixture-size-out-of-range = The size { $size } does not fit: it must be above zero and at most { $most }.
cam-fixture-too-far = The clamp stands { $off } from the stock: farther than any table. Move it closer.
cam-fixture-inside-stock = The clamp stands inside the stock. Put a strap on the stock, a jaw or a bolt beside it.
cam-fixture-copy-machined = This part is machined in a setup, so it cannot be a clamp. Bring the clamp body in separately.
cam-step-fixture-add = Add clamp
cam-step-fixture-change = Change clamp
cam-step-fixture-remove = Remove clamps
toolpath-holder-empty = The holder has no steps.
toolpath-holder-too-many-steps = The holder has { $count } steps; at most { $most } are allowed.
toolpath-holder-step-not-positive = A size of the holder, { $size }, must be above zero.

## Programs of the Machining

cam-program-number-range = The number { $number } does not fit: a program number is from 1 to 99999.
cam-program-empty = The program has no operation: tick at least one, or remove the program.
cam-program-not-of-setup = This operation belongs to another setup: a program holds the operations of its own setup only.
cam-program-gone = This program is no longer in the machining.
cam-program-unchanged = The program is as asked: there is nothing to change.
cam-program-setup-changed = A program stays with its setup: add a program in the other setup instead.
cam-programs-folder-not-beside = The folder of the programs must lie beside the project file, at most eight folders up from it.
cam-programs-folder-unchanged = The programs are already written into this folder.
cam-step-program-add = Add program
cam-step-program-change = Change program
cam-step-program-remove = Remove programs
cam-step-programs-folder = Choose folder of programs

## The setup sheet of the Machining

cam-sheet-file = Setup sheet
cam-sheet-title = { $setup } - setup sheet
cam-sheet-project = Project
cam-sheet-machine = Machine
cam-sheet-controller = Controller
cam-sheet-programs = Programs
cam-sheet-day = Written on
cam-sheet-language = en
cam-sheet-waits = The setup sheet is written by itself as soon as its paths and pictures are drawn.
cam-sheet-drawing = Setup sheet: { $done } of { $of } paths and pictures
cam-sheet-busy = The setup sheet of another setup is still being drawn ({ $done } of { $of }). Write this one after it.
cam-sheet-picture-refused = The picture of the setup could not be drawn: { $why }
cam-sheet-stock-zero = Stock and zero
cam-sheet-stock-size = Stock
cam-sheet-length = { $value }
cam-sheet-material = Material
cam-sheet-material-none = Not chosen
cam-sheet-zero = Work zero
cam-sheet-offset = Work offset
cam-sheet-side = Cut from
cam-sheet-side-top = The top of the part
cam-sheet-side-bottom = The bottom of the part, turned over
cam-sheet-picture-corner = The stock on the table, from the front corner
cam-sheet-picture-top = The stock on the table, from above
cam-sheet-operations = Operations
cam-sheet-tools = Tools
cam-sheet-operation-count = Operations
cam-sheet-tool-count = Tools
cam-sheet-time-total = Estimated time
cam-sheet-time-cutting = Cutting
cam-sheet-time-rapids = Rapids
cam-sheet-time-not-counted = Not counted
cam-sheet-time-changes = Tool changes
cam-sheet-changes-told = { $count }, { $time } in all
cam-sheet-changes-untold = { $count }, their time is not counted: the machine does not say how long a change takes
cam-sheet-changes-no-machine = { $count }, their time is not counted: no machine is chosen
cam-sheet-not-counted = Manual steps
cam-sheet-col-number = No.
cam-sheet-col-operation = Operation
cam-sheet-col-tool = Tool
cam-sheet-col-spindle = Spindle
cam-sheet-col-feed = Feed
cam-sheet-col-plunge = Plunge
cam-sheet-col-bottom = Lowest Z
cam-sheet-col-coolant = Coolant
cam-sheet-col-time = Time
cam-sheet-col-tool-number = No.
cam-sheet-col-cutter = Cutter
cam-sheet-col-reach = Reach below the top
cam-sheet-col-stickout = Stick-out
cam-sheet-col-operations = Operations
cam-sheet-rpm = { $value } rpm
cam-sheet-feed = { $value } mm/min
cam-sheet-tool-number = T{ $number }
cam-sheet-stickout-untold = Not given
cam-sheet-stickout-short = T{ $number } stands out { $told } and cuts { $reach } below the top of the stock: set it further out of the collet
cam-sheet-before = Before operation { $number }: { $words }
cam-sheet-touch-on-faced = Operation { $number }: touch the tool off on the faced top and set Z zero there
cam-sheet-change-by-hand = The tools are changed by hand: touch every new tool off for Z, its length in the collet is another
cam-sheet-checked-by = Set up by
cam-sheet-count = { $count }
cam-sheet-setup = Setup
cam-sheet-side-face = A face of the part picked
cam-sheet-stock-kind = Kind of stock
cam-sheet-nothing-worked = The setup has no operation to cut: the setup sheet would be empty. Add an operation, or take one back into the work.
cam-sheet-path-missing = The path of an operation of the setup is not made yet: the setup sheet waits for it.

## Templates of operations
tooling-record-refused = The record "{ $key }": { $why }
cam-template-no-operation = A template holds one operation at least: select operations of the plan.
cam-template-too-many = A template holds { $most } steps at most.
cam-template-holds-geometry = Step { $step } of the template holds the geometry of a part.
cam-template-step-refused = Step { $step } of the template: { $why }
cam-step-lay-template = Apply template

## Copies of operations
cam-copies-bad = Copies of an operation: from 2 to { $most }, with a step or an angle of some size.
cam-aside-copied = A contour with passes to the edge of the stock is cut once: at a copy it would cut the other copies away. Set «Side passes» to «One», or clear the stock with another operation.
cam-step-change-copies = Pattern
toolpath-moved-mirrored = A copy of a path cannot be mirrored: climb would turn into conventional.

# The surface of the parts a cutter is dropped onto
toolpath-surface-no-triangles = The parts of the setup have no surface to cut. Choose a part with a body.
toolpath-surface-not-finite = Triangle { $triangle } of the part has a broken corner. Import the part again.
toolpath-surface-no-cutter = A stock to leave this far below zero takes the whole cutter. Enter a value closer to zero.
toolpath-surface-no-tolerance = The tolerance must be above zero.
toolpath-surface-no-box = The area to cut has no size. Check the part and the stock.
toolpath-surface-too-fine = A tolerance of { $tolerance } is too fine for an area this large. Enter a larger tolerance.
toolpath-surface-loop = The contour of a level could not be closed. Change the tolerance a little and report the part.
toolpath-stopped = The path was stopped before it was laid.

# The finishing of a surface by levels and along its joints
toolpath-slopes-out-of-range = The slopes from { $from } to { $to } are not a range. Enter them in order, from 0 to 90 degrees.
toolpath-scallop-out-of-range = A ridge height of { $height } is out of range. Enter a value from { $least } to { $most }.
toolpath-leave-below-zero = The stock left { $leave } is below zero: type 0 or more
toolpath-passes-past-most = At most { $most } passes are laid beside a corner
toolpath-corner-out-of-range = A corner of { $corner } cannot be asked for. Enter an angle from { $least } to { $most }.
toolpath-part-over-retract = The part rises to { $part }, above the height the cutter feeds from, { $feed }. Raise the retract height.
toolpath-waterline-nothing-steep = No wall between { $from } and { $to } stands within the heights. Widen the slopes or lower the bottom.
toolpath-waterline-piece-not-laid = A contour of a level could not be laid. Change the tolerance a little and report the part.
toolpath-pencil-no-joint = The cutter reaches into every inner corner. Take a larger cutter or enter a wider corner.
toolpath-stepover-past-tool = A stepover of { $stepover } leaves strips between the rows: this cutter takes up to { $most }.
toolpath-engraved-depth-not-positive = An engraving depth of { $depth } cuts nothing. Enter a depth greater than zero.
toolpath-taper-out-of-range = A taper of { $taper } does not fit a ball of { $ball }. Enter an angle greater than 0 and less than 90 degrees, and a ball smaller than the diameter of the cutter.
toolpath-parallel-nothing = Nothing of the surface lies within the chosen slopes. Widen the range of slopes.
toolpath-parallel-too-many-rows = The surface takes more than { $most } rows. Make the step or the ridge height larger.
toolpath-project-off-part = No curve lies over the part. Select curves above its surface.
toolpath-rough-nothing-to-cut = No stock stands over the part between the heights. Check the heights, the stock and what is left on the part.
toolpath-rough-not-reached = A cutter of { $diameter } gets into none of the stock left. Choose a smaller cutter.
toolpath-rough-fine-step-past-step = The fine step down of { $fine } is no finer than the step down of { $step }. Enter a smaller one.
toolpath-rough-too-many-levels = The roughing has over { $most } levels. Enter a larger step down.
toolpath-rough-stepover-leaves-ridges = With a stepover of { $stepover } the round of the cutter leaves high ridges. Enter { $most } or less.
