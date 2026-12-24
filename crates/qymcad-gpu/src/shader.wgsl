// THE SHADER OF THE 3D VIEW: the bodies (solid, the depth of the ghosts, the colour of the ghosts), the floor, the
// edges, the marks of the overlays a body may hide and the kept lists over everything. Every number comes from the
// frame's uniform block, made on the processor from the camera's own numbers (`Camera::uniforms`), the palette and the
// view's settings, so no formula of the view lives here twice.
//
// The colour written is the share of the standard RGB byte, premultiplied by the coverage: the bytes the processor's
// raster lays down, into a target that converts nothing.

struct Camera {
    // The centre of the view, and the camera's three directions.
    centre: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    // Points per millimetre at the centre, 1 / d_eye (0 in orthographic), half the viewport's width and height (points).
    lens: vec4<f32>,
    // The near plane (mm from the eye), half the orthographic depth range (mm), the perspective floor, unused.
    depth: vec4<f32>,
};

struct Shade {
    // The colour ghosts are led towards (shares) and how much of a pixel a ghost covers.
    ghost: vec4<f32>,
    // The colour a selected body is lifted towards (shares) and the share of the way it is lifted.
    emphasis: vec4<f32>,
    // The share of its own colour a ghost keeps; unused.
    keep: vec4<f32>,
};

struct Ground {
    // The finest step (mm), the reach of the floor (mm), the share of the reach the grid stays whole to, unused.
    grid: vec4<f32>,
    // A level is gone at and whole at (points between its lines); the sine of level the grid fades out under; the
    // sine of level the axes fade in over.
    fade: vec4<f32>,
    // Widths in pixels: a line of the grid, the X and Y axes, the Z axis; the Z axis's share of the reach.
    widths: vec4<f32>,
    // The point the floor fades round (x, y), how much coarser each level is, how many levels.
    around: vec4<f32>,
    // The colours, premultiplied.
    minor: vec4<f32>,
    major: vec4<f32>,
    axis_x: vec4<f32>,
    axis_y: vec4<f32>,
    axis_z: vec4<f32>,
    // The camera read in the frame of the level worked in (`Camera::in_level`): its centre and three directions. The
    // floor is that level's plane Z = 0 and its axes.
    centre: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
};

struct Pixels {
    // Pixels across and down; pixels per point across and down.
    size: vec4<f32>,
    // Pixels per point (the mean of the two); how far a line is lifted towards the eye, pixels; unused.
    lines: vec4<f32>,
};

struct Frame {
    camera: Camera,
    shade: Shade,
    ground: Ground,
    pixels: Pixels,
};

@group(0) @binding(0) var<uniform> frame: Frame;
// THE LOOK TABLE: two numbers per row - the colour, and the bits of its look. A texture and not a storage buffer: a
// device reached through OpenGL has no storage buffers in the fragment stage, and the program died at start there.
@group(0) @binding(1) var looks: texture_2d<u32>;
// THE LIGHT TABLE: how lit a face is for every direction of its normal in the camera's frame, made on the processor by
// the one light rule of the view and read here between its four nearest entries.
@group(0) @binding(2) var lights: texture_2d<f32>;

// Where the edges of a body or a kept list stand: their points are in a frame of their own, carried into the world by
// the columns of its turn and its shift.
struct Place {
    turn_x: vec4<f32>,
    turn_y: vec4<f32>,
    turn_z: vec4<f32>,
    shift: vec4<f32>,
};
@group(1) @binding(0) var<uniform> place: Place;

// A direction of the frame of the place, turned into the world.
fn turned(v: vec3<f32>) -> vec3<f32> {
    return place.turn_x.xyz * v.x + place.turn_y.xyz * v.y + place.turn_z.xyz * v.z;
}

// The bits of a look.
const HOT: u32 = 1u;
const GHOST: u32 = 2u;
const FLAT: u32 = 4u;

// A ray closer than this to level meets the plane Z = 0 nowhere.
const LEVEL_RAY: f32 = 1e-12;
// The smallest scale divided by: a degenerate camera must not divide by zero.
const TINY: f32 = 1e-30;

// THE VERTEX STEP: the camera offset along right, up and forward, the perspective divisor in w and the reversed depth
// in z, so that after the divide a point lands where `Camera::project` puts it with the depth `Camera::depth_ndc`
// gives it. The processor's mirror of this function is `qymcad_gpu::shader_clip`.
fn clip_of(p: vec3<f32>) -> vec4<f32> {
    return clip_from_centre(p - frame.camera.centre.xyz);
}

// The vertex step of a point given from the centre of the view.
fn clip_from_centre(rel: vec3<f32>) -> vec4<f32> {
    let cam = frame.camera;
    let side = dot(rel, cam.right.xyz);
    let height = dot(rel, cam.up.xyz);
    let depth = dot(rel, cam.forward.xyz);
    let x = side * cam.lens.x / cam.lens.z;
    let y = height * cam.lens.x / cam.lens.w;
    let inv = cam.lens.y;
    if (inv > 0.0) {
        return vec4<f32>(x, y, cam.depth.x * inv, 1.0 + depth * inv);
    }
    return vec4<f32>(x, y, 0.5 - depth / (2.0 * cam.depth.y), 1.0);
}

// The ray of sight that reaches `p`, as `Camera::facing_triangle` takes it: from the eye in perspective, the shared forward
// direction in orthographic.
fn sight_at(p: vec3<f32>) -> vec3<f32> {
    let cam = frame.camera;
    if (cam.lens.y > 0.0) {
        return p - (cam.centre.xyz - cam.forward.xyz / cam.lens.y);
    }
    return cam.forward.xyz;
}

// A normal out of its four bytes, as `unpack_direction` reads them: two coordinates of 16 bits, the first in the high
// half; zero is no normal.
fn unpacked(bits: u32) -> vec3<f32> {
    if (bits == 0u) {
        return vec3<f32>(0.0);
    }
    let first = (f32(bits >> 16u) - 32768.0) / 32767.0;
    let second = (f32(bits & 0xffffu) - 32768.0) / 32767.0;
    let height = 1.0 - abs(first) - abs(second);
    if (height < 0.0) {
        let x = (1.0 - abs(second)) * select(-1.0, 1.0, first >= 0.0);
        let y = (1.0 - abs(first)) * select(-1.0, 1.0, second >= 0.0);
        return normalize(vec3<f32>(x, y, height));
    }
    return normalize(vec3<f32>(first, second, height));
}

// A direction as the two coordinates of the light table: the octahedron folded onto the square -1..1.
fn octahedral(c: vec3<f32>) -> vec2<f32> {
    let sum = max(abs(c.x) + abs(c.y) + abs(c.z), TINY);
    var u = c.x / sum;
    var v = c.y / sum;
    if (c.z < 0.0) {
        let fu = u;
        let fv = v;
        u = (1.0 - abs(fv)) * select(-1.0, 1.0, fu >= 0.0);
        v = (1.0 - abs(fu)) * select(-1.0, 1.0, fv >= 0.0);
    }
    return vec2<f32>(u, v);
}

// How lit a face with the normal `n` is: the light table read between its four nearest entries.
fn light_level(n: vec3<f32>) -> f32 {
    let cam = frame.camera;
    let seen = vec3<f32>(dot(n, cam.right.xyz), dot(n, cam.up.xyz), -dot(n, cam.forward.xyz));
    let size = vec2<i32>(textureDimensions(lights));
    let side = vec2<f32>(size);
    let t = clamp((octahedral(seen) * 0.5 + 0.5) * side - 0.5, vec2<f32>(0.0), side - 1.0);
    let low = vec2<i32>(floor(t));
    let high = min(low + 1, size - 1);
    let f = t - floor(t);
    let a = textureLoad(lights, low, 0).x;
    let b = textureLoad(lights, vec2<i32>(high.x, low.y), 0).x;
    let c = textureLoad(lights, vec2<i32>(low.x, high.y), 0).x;
    let d = textureLoad(lights, high, 0).x;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// ---- THE BODIES ----

struct MeshOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    // THE VERTEX NORMAL TRAVELS INTERPOLATED, and that is the whole of smooth shading. Zero in flat shading.
    @location(1) normal: vec3<f32>,
    // The row of the look table, the same for the whole triangle.
    @location(2) @interpolate(flat) row: u32,
};

// ONE CALL DRAWS A BODY WHEREVER IT STANDS: which rows of the look table an instance reads, and the columns of its turn
// and its shift, which carry its vertices from the frame of the body into the world (the caps of a section stand in the
// world, turned by none).
struct Stands {
    // The first row and how many.
    @location(3) rows: vec2<u32>,
    @location(4) turn_x: vec3<f32>,
    @location(5) turn_y: vec3<f32>,
    @location(6) turn_z: vec3<f32>,
    @location(7) shift: vec3<f32>,
};

@vertex
fn vs_mesh(
    @location(0) at: vec3<f32>,
    @location(1) slot: u32,
    @location(2) packed: u32,
    stands: Stands,
) -> MeshOut {
    var out: MeshOut;
    let world = stands.turn_x * at.x + stands.turn_y * at.y + stands.turn_z * at.z + stands.shift;
    let own = unpacked(packed);
    out.position = clip_of(world);
    out.world = world;
    out.normal = stands.turn_x * own.x + stands.turn_y * own.y + stands.turn_z * own.z;
    out.row = stands.rows.x + min(slot, max(stands.rows.y, 1u) - 1u);
    return out;
}

// THE COLOUR OF A BODY: the side turned away was culled by its winding before this runs (the camera's back-face rule,
// see `qymcad_gpu::shader_facing`); the light of the side seen, then the ghost and the selection over it, as the
// processor's raster shades a corner.
@fragment
fn fs_mesh(in: MeshOut) -> @location(0) vec4<f32> {
    // The face's own normal from the derivatives of the position, taken before any branch: a derivative needs every
    // pixel of its quad. Its sign is turned to the eye: each light lights only the side turned to it.
    let across = cross(dpdx(in.world), dpdy(in.world));
    let width = textureDimensions(looks).x;
    let look = textureLoad(looks, vec2<i32>(i32(in.row % width), i32(in.row / width)), 0);
    let tint = vec3<f32>(f32(look.x & 255u), f32((look.x >> 8u) & 255u), f32((look.x >> 16u) & 255u));
    if ((look.y & FLAT) != 0u) {
        // The cap of a section: a cut, not a surface, and not lit.
        return vec4<f32>(tint / 255.0, 1.0);
    }
    var face = normalize(across);
    if (dot(face, sight_at(in.world)) > 0.0) {
        face = -face;
    }
    // A vertex normal pointing into the body (a sheet wound the other way) is turned to the side of its face.
    var normal = face;
    if (dot(in.normal, in.normal) > 0.25) {
        normal = normalize(in.normal);
        if (dot(normal, face) < 0.0) {
            normal = -normal;
        }
    }
    // Each channel cut down to the byte below, as the scheme's `tint` does.
    let own = floor(tint * light_level(normal)) / 255.0;
    var colour = vec4<f32>(own, 1.0);
    if ((look.y & GHOST) != 0u) {
        let alpha = frame.shade.ghost.w;
        let mixed = own + (frame.shade.ghost.xyz - own) * (1.0 - frame.shade.keep.x);
        colour = vec4<f32>(mixed * alpha, alpha);
    }
    if ((look.y & HOT) != 0u) {
        let towards = frame.shade.emphasis.xyz * colour.w;
        colour = vec4<f32>(colour.xyz + (towards - colour.xyz) * frame.shade.emphasis.w, colour.w);
    }
    return colour;
}

// ---- THE FLOOR: the plane Z = 0 under a grid, and the world axes, worked out pixel by pixel from the rays of the
// camera, as the processor's raster works them out ----

struct FloorOut {
    @builtin(position) position: vec4<f32>,
};

// One triangle over the whole frame.
@vertex
fn vs_floor(@builtin(vertex_index) index: u32) -> FloorOut {
    var out: FloorOut;
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    out.position = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// A ray of sight: where it starts and where it heads. In perspective it starts at the eye and heads one unit along
// the line of sight per unit, so the distance gone along it is the depth from the eye.
struct Sight {
    origin: vec3<f32>,
    heading: vec3<f32>,
};

// The ray of sight under the middle of a pixel, in the frame of the level worked in.
fn sight_of_pixel(px: vec2<f32>) -> Sight {
    let cam = frame.camera;
    let seat = frame.ground;
    let grid = frame.pixels.size.zw;
    let scale = max(cam.lens.x, TINY);
    let off = vec2<f32>(px.x / grid.x - cam.lens.z, px.y / grid.y - cam.lens.w);
    let side = seat.right.xyz * (off.x / scale) + seat.up.xyz * (-off.y / scale);
    let inv = cam.lens.y;
    if (inv > 0.0) {
        return Sight(seat.centre.xyz - seat.forward.xyz / inv, seat.forward.xyz + side * inv);
    }
    return Sight(seat.centre.xyz + side, seat.forward.xyz);
}

// How the ray of sight changes from one pixel to the next when the screen offset changes by `moved` millimetres.
fn sight_step(moved: vec3<f32>) -> Sight {
    let inv = frame.camera.lens.y;
    if (inv > 0.0) {
        return Sight(vec3<f32>(0.0), moved * inv);
    }
    return Sight(moved, vec3<f32>(0.0));
}

// A fade from nothing at `gone` to the whole at `whole`, smooth at both ends; either way round.
fn fade(gone: f32, whole: f32, x: f32) -> f32 {
    let span = whole - gone;
    var t = 1.0;
    if (abs(span) > 0.0) {
        t = clamp((x - gone) / span, 0.0, 1.0);
    }
    return t * t * (3.0 - 2.0 * t);
}

// How much of a pixel `off` pixels from the middle of a line `width` pixels wide the line covers.
fn covers(width: f32, off: f32) -> f32 {
    return clamp(width * 0.5 + 0.5 - off, 0.0, 1.0);
}

// A premultiplied colour laid over another.
fn over(top: vec4<f32>, under: vec4<f32>) -> vec4<f32> {
    return top + under * (1.0 - clamp(top.w, 0.0, 1.0));
}

// The grid and the axes X and Y where the ray `s` meets the plane; `right` and `down` are its steps a pixel across
// and a pixel down.
fn on_plane(s: Sight, right: Sight, down: Sight) -> vec4<f32> {
    let g = frame.ground;
    let az = s.heading.z;
    if (abs(az) < LEVEL_RAY) {
        return vec4<f32>(0.0);
    }
    let t = -s.origin.z / az;
    if (frame.camera.lens.y > 0.0 && t <= frame.camera.depth.x) {
        return vec4<f32>(0.0);
    }
    let p = s.origin + s.heading * t;
    let reach = g.grid.y;
    let whole_to = g.grid.z;
    let r = length(p.xy - g.around.xy);
    if (r >= 2.0 * reach) {
        return vec4<f32>(0.0);
    }
    // The size of a pixel on the plane: how far the point met moves a pixel to the right and a pixel down.
    let dtx = -(right.origin.z * az - s.origin.z * right.heading.z) / (az * az);
    let dty = -(down.origin.z * az - s.origin.z * down.heading.z) / (az * az);
    let mx = right.origin + right.heading * t + s.heading * dtx;
    let my = down.origin + down.heading * t + s.heading * dty;
    let fw = max(vec2<f32>(abs(mx.x) + abs(my.x), abs(mx.y) + abs(my.y)), vec2<f32>(LEVEL_RAY));
    let level = abs(az / length(s.heading));
    let faded = fade(reach, whole_to * reach, r) * fade(0.0, g.fade.z, level);
    let ppp = frame.pixels.lines.x;
    var colour = vec4<f32>(0.0);
    if (faded > 0.0) {
        var best = 0.0;
        var finest = true;
        var spacing = g.grid.x;
        let levels = u32(g.around.w);
        for (var k = 0u; k < levels; k = k + 1u) {
            let off = abs(p.xy - round(p.xy / spacing) * spacing) / fw;
            for (var axis = 0u; axis < 2u; axis = axis + 1u) {
                let cover = covers(g.widths.x, off[axis]);
                if (cover > 0.0) {
                    let c = cover * fade(g.fade.x, g.fade.y, spacing / (fw[axis] * ppp));
                    if (c > best) {
                        best = c;
                        finest = k == 0u;
                    }
                }
            }
            spacing = spacing * g.around.z;
        }
        if (best > 0.0) {
            colour = select(g.major, g.minor, finest) * (best * faded);
        }
    }
    let near_level = fade(0.0, g.fade.w, level) * fade(2.0 * reach, 2.0 * whole_to * reach, r);
    if (near_level > 0.0) {
        let ax = covers(g.widths.y, abs(p.y) / fw.y);
        if (ax > 0.0) {
            colour = over(g.axis_x * (ax * near_level), colour);
        }
        let ay = covers(g.widths.y, abs(p.x) / fw.x);
        if (ay > 0.0) {
            colour = over(g.axis_y * (ay * near_level), colour);
        }
    }
    return colour;
}

// The Z axis where the ray `s` passes closest to the line standing up from the origin, fading with its height.
fn z_axis(s: Sight) -> vec4<f32> {
    let g = frame.ground;
    let o = s.origin;
    let d = s.heading;
    let aa = dot(d, d);
    let b = d.z;
    let den = aa - b * b;
    if (den <= LEVEL_RAY * aa) {
        return vec4<f32>(0.0);
    }
    let dd = dot(d, o);
    let e = o.z;
    let along_ray = (b * e - dd) / den;
    let up_axis = (aa * e - b * dd) / den;
    let scale = max(frame.camera.lens.x, TINY);
    var per_point = 1.0 / scale;
    let inv = frame.camera.lens.y;
    if (inv > 0.0) {
        if (along_ray <= frame.camera.depth.x) {
            return vec4<f32>(0.0);
        }
        per_point = along_ray * inv / scale;
    }
    if (up_axis < 0.0) {
        return vec4<f32>(0.0);
    }
    let closest = o + d * along_ray;
    let gap = length(vec3<f32>(closest.x, closest.y, closest.z - up_axis));
    let z_reach = g.grid.y * g.widths.w;
    let cover = covers(g.widths.z, gap / per_point * frame.pixels.lines.x) * fade(z_reach, g.grid.z * z_reach, up_axis);
    return g.axis_z * cover;
}

// THE FLOOR LIES BEHIND EVERY BODY: the pass draws at the far end of the depth and passes only where no solid body
// was drawn, seen from above or from below.
@fragment
fn fs_floor(in: FloorOut) -> @location(0) vec4<f32> {
    let cam = frame.camera;
    let grid = frame.pixels.size.zw;
    let scale = max(cam.lens.x, TINY);
    let s = sight_of_pixel(in.position.xy);
    let right = sight_step(frame.ground.right.xyz / (scale * grid.x));
    let down = sight_step(-frame.ground.up.xyz / (scale * grid.y));
    let colour = over(z_axis(s), on_plane(s, right, down));
    if (colour.w <= 0.0) {
        discard;
    }
    return colour;
}

// ---- THE EDGES: each segment a strip a few pixels wide round the line, its coverage worked out per pixel as the
// processor's raster works it out, hidden behind the solid bodies standing in front of it ----

struct EdgeOut {
    @builtin(position) position: vec4<f32>,
    // The first end in pixels, its lifted depth, the width of the line in pixels.
    @location(0) @interpolate(flat) start: vec4<f32>,
    // The second end in pixels, its lifted depth, unused.
    @location(1) @interpolate(flat) end: vec4<f32>,
    // The colour, a byte a channel.
    @location(2) @interpolate(flat) colour: u32,
};

// How far a point stands in front of the near plane, perspective only; positive in front.
fn ahead(p: vec3<f32>) -> f32 {
    return ahead_from_centre(p - frame.camera.centre.xyz);
}

// The same of a point given from the centre of the view.
fn ahead_from_centre(rel: vec3<f32>) -> f32 {
    let cam = frame.camera;
    return dot(rel, cam.forward.xyz) + 1.0 / cam.lens.y - cam.depth.x;
}

// A point after the vertex step as pixels of the frame, y down.
fn pixel_of(clip: vec4<f32>) -> vec2<f32> {
    let ndc = clip.xy / clip.w;
    return vec2<f32>((ndc.x + 1.0) * 0.5 * frame.pixels.size.x, (1.0 - ndc.y) * 0.5 * frame.pixels.size.y);
}

// The reversed depth of a point of a line, brought a few pixels' worth towards the eye: an edge lies exactly where
// its two faces meet, and without the lift every other pixel of it lost the depth test to them.
fn lifted_depth(p: vec3<f32>) -> f32 {
    return lifted_from_centre(p - frame.camera.centre.xyz);
}

// The same of a point given from the centre of the view.
fn lifted_from_centre(rel: vec3<f32>) -> f32 {
    let cam = frame.camera;
    let depth = dot(rel, cam.forward.xyz);
    let inv = cam.lens.y;
    var spread = 1.0;
    if (inv > 0.0) {
        spread = max(1.0 + depth * inv, 0.0);
    }
    let mm_per_px = spread / max(cam.lens.x * frame.pixels.lines.x, TINY);
    let lifted = depth - frame.pixels.lines.y * mm_per_px;
    if (inv > 0.0) {
        let near = cam.depth.x;
        return near / max(lifted + 1.0 / inv, near);
    }
    return 0.5 - lifted / (2.0 * cam.depth.y);
}

@vertex
fn vs_edge(
    @builtin(vertex_index) index: u32,
    @location(0) a_own: vec3<f32>,
    @location(1) b_own: vec3<f32>,
    @location(2) points: f32,
    @location(3) colour: u32,
) -> EdgeOut {
    var out: EdgeOut;
    // the ends stand in the frame of the body, carried into the world by where the body stands (`place`)
    let a = turned(a_own) + place.shift.xyz;
    let b = turned(b_own) + place.shift.xyz;
    var p = a;
    var q = b;
    if (frame.camera.lens.y > 0.0) {
        // The part of the segment in front of the near plane; none of it, and the strip has no area.
        let ha = ahead(a);
        let hb = ahead(b);
        if (ha < 0.0 && hb < 0.0) {
            out.position = vec4<f32>(2.0, 2.0, 0.5, 1.0);
            return out;
        }
        if (ha < 0.0) {
            p = mix(a, b, ha / (ha - hb));
        }
        if (hb < 0.0) {
            q = mix(a, b, ha / (ha - hb));
        }
    }
    let from_px = pixel_of(clip_of(p));
    let to_px = pixel_of(clip_of(q));
    let width = points * frame.pixels.lines.x;
    let grow = width * 0.5 + 1.0;
    let run = to_px - from_px;
    var dir = vec2<f32>(1.0, 0.0);
    if (dot(run, run) > 1e-12) {
        dir = normalize(run);
    }
    let sideways = vec2<f32>(-dir.y, dir.x);
    // The corners of the strip: 0 the start below, 1 the end below, 2 the start above, 3 the end above; the two
    // triangles 0 1 2 and 2 1 3.
    var corners = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let corner = corners[index];
    let at_end = f32(corner & 1u);
    let above = f32(corner >> 1u) * 2.0 - 1.0;
    let px = mix(from_px, to_px, at_end) + dir * grow * (at_end * 2.0 - 1.0) + sideways * grow * above;
    out.position = vec4<f32>(px.x / frame.pixels.size.x * 2.0 - 1.0, 1.0 - px.y / frame.pixels.size.y * 2.0, 0.5, 1.0);
    out.start = vec4<f32>(from_px, lifted_depth(p), width);
    out.end = vec4<f32>(to_px, lifted_depth(q), 0.0);
    out.colour = colour;
    return out;
}

struct EdgeInk {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
};

@fragment
fn fs_edge(in: EdgeOut) -> EdgeInk {
    let at = in.position.xy;
    let run = in.end.xy - in.start.xy;
    let length_sq = dot(run, run);
    var t = 0.0;
    if (length_sq > 0.0) {
        t = clamp(dot(at - in.start.xy, run) / length_sq, 0.0, 1.0);
    }
    let off = length(at - (in.start.xy + run * t));
    let cover = covers(in.start.w, off);
    if (cover <= 0.0) {
        discard;
    }
    var out: EdgeInk;
    out.depth = clamp(mix(in.start.z, in.end.z, t), 0.0, 1.0);
    let c = in.colour;
    let opaque = vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
    out.colour = opaque * cover;
    return out;
}

// THE MARKS OF THE OVERLAYS A BODY MAY HIDE, laid on the processor by the one layout of the overlays: straight pieces
// of lines and filled triangles, already in pixels with the camera's reversed depth number at each end. The shader
// projects nothing of them; it only tests their depth against the bodies drawn before them.

struct MarkLineOut {
    @builtin(position) position: vec4<f32>,
    // The start in pixels, its depth, the width in pixels.
    @location(0) @interpolate(flat) start: vec4<f32>,
    // The end in pixels, its depth, unused.
    @location(1) @interpolate(flat) end: vec4<f32>,
    // The length of a dash in pixels (0 for a solid line), how far along its polyline the piece starts (pixels).
    @location(2) @interpolate(flat) dash: vec2<f32>,
    @location(3) @interpolate(flat) colour: u32,
};

// A point of the picture in pixels as a clip position.
fn clip_of_pixel(px: vec2<f32>, depth: f32) -> vec4<f32> {
    return vec4<f32>(px.x / frame.pixels.size.x * 2.0 - 1.0, 1.0 - px.y / frame.pixels.size.y * 2.0, depth, 1.0);
}

@vertex
fn vs_mark_line(
    @builtin(vertex_index) index: u32,
    @location(0) a: vec3<f32>,
    @location(1) b: vec3<f32>,
    @location(2) width: f32,
    @location(3) colour: u32,
    @location(4) dash: vec2<f32>,
) -> MarkLineOut {
    var out: MarkLineOut;
    let grow = width * 0.5 + 1.0;
    let run = b.xy - a.xy;
    var dir = vec2<f32>(1.0, 0.0);
    if (dot(run, run) > 1e-12) {
        dir = normalize(run);
    }
    let sideways = vec2<f32>(-dir.y, dir.x);
    var corners = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let corner = corners[index];
    let at_end = f32(corner & 1u);
    let above = f32(corner >> 1u) * 2.0 - 1.0;
    let px = mix(a.xy, b.xy, at_end) + dir * grow * (at_end * 2.0 - 1.0) + sideways * grow * above;
    out.position = clip_of_pixel(px, 0.5);
    out.start = vec4<f32>(a.xy, a.z, width);
    out.end = vec4<f32>(b.xy, b.z, 0.0);
    out.dash = dash;
    out.colour = colour;
    return out;
}

// The colour of a mark: its standard RGB bytes, premultiplied by the coverage.
fn mark_colour(c: u32, cover: f32) -> vec4<f32> {
    let opaque = vec4<f32>(f32(c & 255u), f32((c >> 8u) & 255u), f32((c >> 16u) & 255u), 255.0) / 255.0;
    return opaque * cover * (f32(c >> 24u) / 255.0);
}

@fragment
fn fs_mark_line(in: MarkLineOut) -> EdgeInk {
    let at = in.position.xy;
    let run = in.end.xy - in.start.xy;
    let length_sq = dot(run, run);
    var t = 0.0;
    if (length_sq > 0.0) {
        t = clamp(dot(at - in.start.xy, run) / length_sq, 0.0, 1.0);
    }
    let off = length(at - (in.start.xy + run * t));
    let cover = covers(in.start.w, off);
    if (cover <= 0.0) {
        discard;
    }
    if (in.dash.x > 0.0) {
        // A dash and a gap alternate along the polyline, the first a dash: the raster's own rule.
        let along = (in.dash.y + t * sqrt(length_sq)) / in.dash.x;
        if (u32(floor(max(along, 0.0))) % 2u == 1u) {
            discard;
        }
    }
    var out: EdgeInk;
    out.depth = clamp(mix(in.start.z, in.end.z, t), 0.0, 1.0);
    out.colour = mark_colour(in.colour, cover);
    return out;
}

struct MarkFillOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) colour: u32,
    @location(1) @interpolate(flat) cover: f32,
};

@vertex
fn vs_mark_fill(@location(0) at: vec3<f32>, @location(1) colour: u32, @location(2) cover: f32) -> MarkFillOut {
    var out: MarkFillOut;
    out.position = clip_of_pixel(at.xy, clamp(at.z, 0.0, 1.0));
    out.colour = colour;
    out.cover = cover;
    return out;
}

@fragment
fn fs_mark_fill(in: MarkFillOut) -> @location(0) vec4<f32> {
    return mark_colour(in.colour, in.cover);
}

// THE KEPT LISTS: the lines and glyphs of a drawing, laid once from the first point of their list and carried by
// where the frame draws that point from the centre of the view (`place`): worked out on the processor, so a drawing far
// from the origin of the world keeps its places. Drawn over everything, or hidden where a body stands in front. A piece
// whose ends are one is a disc of its width, or a ring.

struct KeptOut {
    @builtin(position) position: vec4<f32>,
    // The start and the end in pixels.
    @location(0) @interpolate(flat) ends: vec4<f32>,
    // The width, the radius of a ring (0 for none) and the length of a dash (0 for a solid line), all in pixels.
    @location(1) @interpolate(flat) look: vec3<f32>,
    @location(2) @interpolate(flat) colour: u32,
    // How far along its polyline the piece starts and ends, pixels.
    @location(3) @interpolate(flat) along: vec2<f32>,
    // The lifted depth at its two ends.
    @location(4) @interpolate(flat) depth: vec2<f32>,
};

@vertex
fn vs_kept(
    @builtin(vertex_index) index: u32,
    @location(0) a_own: vec3<f32>,
    @location(1) b_own: vec3<f32>,
    @location(2) shifts: vec4<f32>,
    @location(3) points: f32,
    @location(4) colour: u32,
    @location(5) look: vec3<f32>,
) -> KeptOut {
    var out: KeptOut;
    let a = turned(a_own) + place.shift.xyz;
    let b = turned(b_own) + place.shift.xyz;
    var p = a;
    var q = b;
    if (frame.camera.lens.y > 0.0) {
        // The part of the piece in front of the near plane; none of it, and the strip has no area.
        let ha = ahead_from_centre(a);
        let hb = ahead_from_centre(b);
        if (ha <= 0.0 && hb <= 0.0) {
            out.position = vec4<f32>(2.0, 2.0, 0.5, 1.0);
            return out;
        }
        if (ha < 0.0) {
            p = mix(a, b, ha / (ha - hb));
        }
        if (hb < 0.0) {
            q = mix(a, b, ha / (ha - hb));
        }
    }
    let per_point = frame.pixels.lines.x;
    let from_px = pixel_of(clip_from_centre(p)) + shifts.xy * per_point;
    let to_px = pixel_of(clip_from_centre(q)) + shifts.zw * per_point;
    let width = points * per_point;
    let ring = look.z * per_point;
    let grow = width * 0.5 + ring + 1.0;
    let run = to_px - from_px;
    var dir = vec2<f32>(1.0, 0.0);
    if (dot(run, run) > 1e-12) {
        dir = normalize(run);
    }
    let sideways = vec2<f32>(-dir.y, dir.x);
    var corners = array<u32, 6>(0u, 1u, 2u, 2u, 1u, 3u);
    let corner = corners[index];
    let at_end = f32(corner & 1u);
    let above = f32(corner >> 1u) * 2.0 - 1.0;
    let px = mix(from_px, to_px, at_end) + dir * grow * (at_end * 2.0 - 1.0) + sideways * grow * above;
    out.position = clip_of_pixel(px, 0.5);
    out.ends = vec4<f32>(from_px, to_px);
    out.look = vec3<f32>(width, ring, look.x * per_point);
    // The way along the polyline is kept in millimetres and read at the one scale of the view: by the scale of each
    // piece of a line seen aslant, a piece would begin elsewhere in the dash than the one before it ended.
    let start = look.y + distance(a, p);
    out.along = vec2<f32>(start, start + distance(p, q)) * frame.camera.lens.x * per_point;
    out.colour = colour;
    out.depth = vec2<f32>(lifted_from_centre(p), lifted_from_centre(q));
    return out;
}

// How far along the piece its place nearest to the pixel is, 0..1.
fn kept_share(in: KeptOut) -> f32 {
    let run = in.ends.zw - in.ends.xy;
    let length_sq = dot(run, run);
    if (length_sq > 0.0) {
        return clamp(dot(in.position.xy - in.ends.xy, run) / length_sq, 0.0, 1.0);
    }
    return 0.0;
}

// The colour of the piece at the pixel, `t` along it.
fn kept_colour(in: KeptOut, t: f32) -> vec4<f32> {
    let at = in.position.xy;
    let run = in.ends.zw - in.ends.xy;
    var off = length(at - (in.ends.xy + run * t));
    if (in.look.y > 0.0) {
        off = abs(off - in.look.y);
    }
    let cover = covers(in.look.x, off);
    if (cover <= 0.0) {
        discard;
    }
    if (in.look.z > 0.0) {
        // A dash and a gap alternate along the polyline, the first a dash: the raster's own rule.
        let along = mix(in.along.x, in.along.y, t) / in.look.z;
        if (u32(floor(max(along, 0.0))) % 2u == 1u) {
            discard;
        }
    }
    return mark_colour(in.colour, cover);
}

@fragment
fn fs_kept(in: KeptOut) -> @location(0) vec4<f32> {
    return kept_colour(in, kept_share(in));
}

// A line a body may hide: its depth written, so it is tested against the bodies drawn before it.
@fragment
fn fs_kept_hidden(in: KeptOut) -> EdgeInk {
    let t = kept_share(in);
    var out: EdgeInk;
    out.colour = kept_colour(in, t);
    out.depth = clamp(mix(in.depth.x, in.depth.y, t), 0.0, 1.0);
    return out;
}
