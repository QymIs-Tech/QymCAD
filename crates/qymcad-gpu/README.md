# qymcad-gpu

Layer: 9 UI (egui)

## Owns
The picture of the 3D view on the graphics card, and the choice of the card it is drawn on. `GpuRenderer` is the second
renderer behind the `qymcad_raster::Renderer` contract: it takes the same `FrameInput` the processor draws from and
draws it in the raster's order (the solid bodies, the floor, the edges within their budget with the picked ones first,
the overlay marks a body may hide as laid by `lay_overlays`, the ghosts as one pane) into an offscreen picture, which
is read back for the window to show. The blocks of the scene are uploaded as the scene hands them over; when their
geometry changes and the pieces lie as before only the pieces made anew are written, else all; a piece's vertices
stand in the frame of its body, carried by the placement each piece reads beside its rows, so a part or a whole
assembly dragged writes no vertex; the edges are laid in the frames of their bodies too, in runs of one body each
carried by a placement written after the pieces'; the look table and the placements are rewritten every frame.
`choose_graphics` takes the adapters the toolkit
enumerated, probes each for the sample counts its colour and depth formats take, draws a small square on each in the
order the plan ranks them until one draws, and returns the one plan of the run (adapter, backend, samples, step) with
the events the run journal takes; `GraphicsChoice::among` plans the same way over offers a machine already described.
`GpuDevice` holds the device and its queue with a watch on them: an error no scope caught is kept as a `GpuFault`, and
a device the driver takes away is `Health::Lost`, told once to the journal so the next start draws a step more safely,
never a panic. The crate also holds the shader's vertex step and back-face rule written again on the processor
(`shader_clip`, `shader_facing`). No egui: the window shows the read-back picture through its own toolkit.

## Doors
- `choose_graphics`, `ChoiceAsk`, `ChoiceAsk::after` - probe the adapters and plan the run, after the journal of the run before: the adapter the person picked, the step and the backend kept away from, the samples of the settings
- `GraphicsChoice`, `GraphicsChoice::among` - the graphics of the run; planned among offers already probed, with no device of the toolkit behind them
- `GraphicsChoice::plan`, `GraphicsChoice::adapter`, `GraphicsChoice::journal` - the plan, its adapter, and the events the run journal takes (every adapter offered, then the plan)
- `GraphicsChoice::open`, `GpuDevice`, `GpuDevice::device`, `GpuDevice::queue` - a device on the adapter of the plan with the watch on it; its device and queue handed to the window's toolkit
- `GraphicsChoice::renderer` - a renderer on a device of its own, for a picture drawn without a window
- `GpuRenderer`, `GpuRenderer::new` - the renderer of the card on a device and the plan of the run; it draws through `Renderer::draw` and gives the picture through `Renderer::read_back`
- `GpuRenderer::report_to`, `Health`, `DeviceLost`, `LostWhy` - a lost device told once to the run journal so the next start steps down
- `GpuRefused` - why a device or a renderer of the card was not made, or stopped drawing, with its words and tone

## Must not
- hold a formula of the view twice: the shader projects with `Camera::uniforms`, lights with `Lights::on` and shades with the palette
- keep a sample count, step or adapter outside the one plan from `plan_graphics`
- panic on a lost device or a fault in a frame
- draw the overlays on its own: it draws the marks a body may hide, laid by `lay_overlays`, and the window paints the rest
- depend on a workbench, the session, the shell or `qymcad-occt`
