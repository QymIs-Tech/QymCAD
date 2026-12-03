# Components

An assembly is made of components: parts and sub-assemblies.

![An assembly of two parts: each has its own colour and its own place in the parent.](img/assembly-components.png)

- **New part** (key **N**) — creates an empty part and **goes inside** it: from there you draw as
  usual and the result ends up in the assembly.
- **New subassembly** (key **U**) — the same, but a container for other components: a unit of
  several parts is convenient to build separately and insert as a whole.
- **Insert a component** (key **I**) - bring a file in as a part: STEP, IGES, STL, OBJ, PLY, glTF, 3MF or AMF - bought
  items, fasteners, someone else's models. A file holding one product many times becomes one part and copies of it.

## Going in and out

A double click on a component in the tree goes inside it. The path at the top shows where you are:
`Assembly -> Bracket -> Sketch`. Clicking any link of the path returns to that level, the **Finish**
button goes up by one.

Tools act **in the current context**. Draw a sketch after going into a part and you get
it inside the part, not in the assembly.

## Position

A click on a body takes its component - at the level of the assembly you are working in: a click inside a
subassembly takes the subassembly as a whole. The gizmo **Move** stands on it:

- **A component nothing holds** gets three arrows and three rings, and six numbers in its box: where it stands in its
  parent - the shift along X, Y, Z and the turns. Drag an arrow or a ring, or type the numbers; **Enter** moves it,
  **Esc** lets it go.
- **A component a joint places** gets a handle only for the freedoms of that joint - a ring for a turn, an arrow for a
  travel. Dragging it drives that joint, within its limits.
- **A grounded component** gets no handles; the plate says why.

With **Snap** on in the path bar the handles go by the grid step and the rotation step.

**Shift and a left drag** begun on a part pulls it - or the mechanism holding it - toward the pointer, and lays it
where it stands when the button is let go: one undo step. A part a joint places drives that joint: the first move of
the pointer picks the freedom whose axis runs most along it.

The card of the component in the properties holds **Placement in the assembly** - the shift and the **Rotation**
typed by hand - **Reset the placement**, the tick **Grounded (fixed)**, **Step inside (make it active)**, **Go one level
up** and **Remove the part from the assembly**.

## Visibility and context

The checkbox next to a component hides it entirely. Inside a part, the bodies of the other parts do not get in the
way: **In context** in the path bar shows them as ghosts, so that you can refer to their geometry.

## If it did not work

- "This part does not move: it is grounded, or it lies outside the assembly being edited" - release the grounding, or
  step into its assembly.
- "The joint placing this part does not follow the drag" - its motion is set by a formula, or the pointer has not
  moved yet: drag farther, or change the values of the joint.
