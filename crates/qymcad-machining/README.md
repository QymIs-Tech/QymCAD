# qymcad-machining

Layer: 8 workbench

## Owns
The Machining workbench: the work of a part on a machine tool. It is an add-on, off until the person ticks it on the
page of the add-ons; switched on, its panel "Work plan" (empty: no setup is made yet), the tick of that panel on its
page of the settings and its section of the help come with it, with no restart. It is worked in when it is the add-on
chosen on the path bar.

## Doors
- `MachiningBench::new`, `MachiningBench` - the workbench, as the program's list of built-in workbenches holds it

## Must not
- depend on another workbench, the session, the shell or egui: what it reads comes through `BenchView`
- change the document itself: every change is an operation request
- take the window from the CAD by itself: it is active only when chosen
