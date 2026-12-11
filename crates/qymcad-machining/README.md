# qymcad-machining

Layer: 8 workbench

## Owns
The Machining workbench: the work of a part on a machine tool. It is an add-on, off until the person ticks it on the
page of the add-ons; switched on, it is worked in when it is chosen on the path bar (the button of its name), and its
panel "Work plan", the tick of that panel on its page of the settings, its section of the help and its commands come
with it, with no restart. It keeps the parts brought in in its own section of the document (`SectionUse::Own`): its
three operations of that section - bring bodies in as one step, bring a part in again, take it out - turn a request
into an operation of the data of the CAM (`qymcad-cam`), the bodies brought in copied by the program as the kernel
saves them. The tool "Bring part in" takes the bodies selected before it at once, or waits for a click on a body.
The plan lists the parts brought in, each marked when its part changed in the CAD or is gone there, with its button
that brings it in again and its cross that takes it out.

## Doors
- `MachiningBench::new`, `MachiningBench` - the workbench, as the program's list of built-in workbenches holds it

## Must not
- depend on another workbench, the session, the shell or egui: what it reads comes through `BenchView`
- change the document itself: every change is an operation request
- take the window from the CAD by itself: it is active only when chosen
