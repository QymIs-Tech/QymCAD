# qymcad-gpu

Layer: 9 UI (egui)

## Owns
The picture of the 3D view on the graphics card, and the choice of the card it is drawn on. `GpuRenderer` is the second
renderer behind the `qymcad_raster::Renderer` contract: it takes the same `FrameInput` the processor draws from and
draws it in the raster's order (the solid bodies, the floor, the edges within their budget with the picked ones first,
the overlay marks a body may hide as laid by `lay_overlays`, the ghosts as one pane, the kept lists - their lines a body may hide tested against its own depth, the rest over everything -
from buffers in the model's own coordinates, written again only when a list changes) into an offscreen picture, which
is read back for the window to show. The blocks of the scene are uploaded as the scene hands them over; when their
geometry changes only the pieces the card does not hold are written, those it holds carried on the card itself into
buffers made longer; the bodies a scene brings go whole before the frame, or so many bytes a frame (`Pace`), the frame
drawn without those still on their way and saying how much waits; a piece's vertices
stand in the frame of its body, carried by the placement each instance of it reads beside its rows, so a part or a
whole assembly dragged writes no vertex, and the bodies of one shape drawn alike are one call wherever each stands;
the edges are laid in the frames of their bodies too, in runs of one body each carried by a placement of its own,
the runs of the bodies of one shape over the same straight pieces, written once; the look table and the placements
are rewritten every frame.
`choose_graphics` takes the adapters the toolkit
enumerated that draw into the window's surface (the adapter says so and gives the surface a format),
probes each for the sample counts its colour and depth formats take, draws a small square on each in the
order the plan ranks them until one draws, and returns the one plan of the run (adapter, backend, samples, step) with
the events the run journal takes; `GraphicsChoice::among` plans the same way over offers a machine already described.
`GpuDevice` holds the device and its queue with a watch on them: an error no scope caught is kept as a `GpuFault`, and
a device the driver takes away is `Health::Lost`, told once to the journal so the next start draws a step more safely,
never a panic. The crate also holds the shader's vertex step and back-face rule written again on the processor
(`shader_clip`, `shader_facing`). No egui: the window shows the read-back picture through its own toolkit.

## Doors
- `choose_graphics`, `ChoiceAsk`, `ChoiceAsk::after`, `ChoiceAsk::named_by` - probe the adapters and plan the run, after the journal of the run before: the adapter the person picked, the one that drew last, the system, the adapter the environment names, the step and the backend kept away from, the samples of the settings
- `WindowChoice`, `WindowChoice::new`, `WindowChoice::select`, `WindowChoice::refuse`, `WindowChoice::choice`, `WindowChoice::refused` - the choice of the adapter of the windows of a run, asked by the toolkit with the window's surface; a window that did not open on the adapter chosen leaves it out of the next
- `WindowChoice::lost`, `AfterLoss` - where the next window opens after one lost its device: as before after a first loss, without the adapter after a soon or a second one, and from the second on drawn by the processor where the system offers it
- `GraphicsChoice`, `GraphicsChoice::among` - the graphics of the run; planned among offers already probed, with no device of the toolkit behind them
- `GraphicsChoice::plan`, `GraphicsChoice::adapter`, `GraphicsChoice::journal` - the plan, its adapter, and the events the run journal takes (every adapter offered, then the plan)
- `GraphicsChoice::open`, `GpuDevice`, `GpuDevice::descriptor`, `GpuDevice::adopt`, `GpuDevice::device`, `GpuDevice::queue` - a device on the adapter of the plan with the watch on it, asked as every device of the program is (the window's toolkit asks the same); the window's device adopted for the 3D view
- `GraphicsChoice::renderer` - a renderer on a device of its own, for a picture drawn without a window
- `GpuRenderer`, `GpuRenderer::new`, `GpuRenderer::on` - the renderer of the card on a device and the plan of the run, the blocks of its scenes laid on the threads given; it draws through `Renderer::draw` and gives the picture through `Renderer::read_back`
- `GpuRenderer::paced`, `Pace` - how fast the geometry a scene brings goes to the card: whole before the frame, or at most so many bytes a frame, a body already in the picture never waiting
- `GpuDevice::asked` - whether the device still draws, asked of the driver now
- `GpuDevice::report_to`, `GpuRenderer::report_to`, `Health`, `DeviceLost`, `LostWhy` - a lost device told once to the run journal so the next start steps down
- `GpuRefused` - why a device or a renderer of the card was not made, or stopped drawing, with its words and tone

## Must not
- hold a formula of the view twice: the shader projects with `Camera::uniforms`, lights with `Lights::on` and shades with the palette
- keep a sample count, step or adapter outside the one plan from `plan_graphics`
- panic on a lost device or a fault in a frame
- draw the overlays on its own: it draws the marks a body may hide and the fills under a kept list, laid by `lay_overlays`, and the marks of the kept lists it holds (`model_pieces`), written once and projected by the shader; the window paints the rest
- depend on a workbench, the session, the shell or `qymcad-occt`
