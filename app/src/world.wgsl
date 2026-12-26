// Draws the sky, the land, the cars, and the effects.

struct View {
    camera: mat4x4f,
    shadow: mat4x4f,
    eye: vec4f,         // w: the time in seconds
    forward: vec4f,
    right: vec4f,       // w: the half width of the picture at the distance 1
    up: vec4f,          // w: the half height
    sun: vec4f,         // w: the power
    sunlight: vec4f,
    ambient: vec4f,     // w: the power
    sky_top: vec4f,     // w: the stars
    sky_low: vec4f,     // w: the fog
    ridge: vec4f,       // w: the height
    road: vec4f,        // w: half of the width
    line: vec4f,        // w: the length of the track
    curb_a: vec4f,
    curb_b: vec4f,
    water: vec4f,       // w: 1 for lava
    flags: vec4f,       // x: night, y: shadows are on, z: showroom
    lamps: array<vec4f, 12>,
}

@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var shadow_map: texture_depth_2d;
@group(1) @binding(1) var shadow_sampler: sampler_comparison;

struct Vertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,      // w: the material
    @location(3) uv: vec2f,
    @location(4) row0: vec4f,
    @location(5) row1: vec4f,
    @location(6) row2: vec4f,
    @location(7) tint: vec4f,
    @location(8) extra: vec4f,
}

struct Point {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec3f,
    @location(3) uv: vec2f,
    @location(4) local: vec3f,
    @location(5) local_normal: vec3f,
    @location(6) @interpolate(flat) material: u32,
    @location(7) @interpolate(flat) tint: vec4f,
    @location(8) @interpolate(flat) extra: vec4f,
    @location(9) @interpolate(flat) opacity: f32,
}

// Small tools

fn linear(c: vec3f) -> vec3f { return pow(c, vec3f(2.2)); }

fn hash(p: vec2f) -> f32 {
    var q = fract(p * vec2f(0.1031, 0.1137));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x * 7.13);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2f(1.0, 0.0)), u.x), mix(hash(i + vec2f(0.0, 1.0)), hash(i + vec2f(1.0, 1.0)), u.x), u.y);
}

fn layers(p: vec2f) -> f32 {
    return noise(p) * 0.55 + noise(p * 2.1 + 7.0) * 0.3 + noise(p * 4.3 + 19.0) * 0.15;
}

// The part of a pixel that is inside a band. The edges stay smooth at each distance.
fn band(x: f32, low: f32, high: f32) -> f32 {
    let w = max(fwidth(x), 0.0001);
    return clamp((x - low) / w + 0.5, 0.0, 1.0) * clamp((high - x) / w + 0.5, 0.0, 1.0);
}

// Vertices

fn place(v: Vertex) -> vec3f {
    let p = vec4f(v.position, 1.0);
    return vec3f(dot(v.row0, p), dot(v.row1, p), dot(v.row2, p));
}

@vertex
fn world_vertex(v: Vertex) -> Point {
    var out: Point;
    var world = place(v);
    let material = u32(v.color.w + 0.5);
    if material == 9u {
        // The leaves move in the wind.
        let sway = max(v.position.y, 0.0) * 0.012;
        world += vec3f(sin(view.eye.w * 1.6 + world.x * 0.3), 0.0, cos(view.eye.w * 1.3 + world.z * 0.3)) * sway;
    }
    out.clip = view.camera * vec4f(world, 1.0);
    out.world = world;
    out.normal = normalize(vec3f(dot(v.row0.xyz, v.normal), dot(v.row1.xyz, v.normal), dot(v.row2.xyz, v.normal)));
    out.color = v.color.xyz;
    out.uv = v.uv;
    out.local = v.position;
    out.local_normal = v.normal;
    out.material = material;
    out.tint = v.tint;
    out.extra = v.extra;
    out.opacity = 1.0;
    // The value 2 marks a car in a race. Such a car becomes thin near the camera, so it does not hide the car of the player.
    if v.extra.w >= 1.5 {
        out.extra.w -= 2.0;
        let center = vec3f(v.row0.w, v.row1.w, v.row2.w);
        out.opacity = mix(0.1, 1.0, smoothstep(4.8, 6.6, distance(center, view.eye.xyz)));
    }
    return out;
}

@vertex
fn puff_vertex(v: Vertex) -> Point {
    var out: Point;
    let center = vec3f(v.row0.w, v.row1.w, v.row2.w);
    let s = sin(v.extra.x);
    let c = cos(v.extra.x);
    let p = vec2f(v.position.x * c - v.position.z * s, v.position.x * s + v.position.z * c) * v.row0.x;
    let world = center + view.right.xyz * p.x + view.up.xyz * p.y;
    out.clip = view.camera * vec4f(world, 1.0);
    out.world = world;
    out.normal = -view.forward.xyz;
    out.color = v.color.xyz;
    out.uv = v.uv;
    out.local = v.position;
    out.local_normal = v.normal;
    out.material = u32(v.color.w + 0.5);
    out.tint = v.tint;
    out.extra = v.extra;
    return out;
}

@vertex
fn shadow_vertex(v: Vertex) -> @builtin(position) vec4f {
    return view.shadow * vec4f(place(v), 1.0);
}

// Light

fn sunshine(world: vec3f, normal: vec3f) -> f32 {
    if view.flags.y < 0.5 { return 1.0; }
    let p = view.shadow * vec4f(world + normal * 0.12, 1.0);
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = 1.0 / f32(textureDimensions(shadow_map).x);
    var sum = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            sum += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + vec2f(f32(x), f32(y)) * texel * 1.2, p.z - 0.0012);
        }
    }
    let inside = all(uv > vec2f(0.0)) && all(uv < vec2f(1.0));
    return select(1.0, sum / 9.0, inside);
}

fn headlights(world: vec3f, normal: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    if view.flags.x < 0.05 { return sum; }
    for (var i = 0; i < 6; i++) {
        let lamp = view.lamps[i * 2];
        if lamp.w < 0.5 { continue; }
        let direction = view.lamps[i * 2 + 1].xyz;
        let offset = world - lamp.xyz;
        let distance = length(offset);
        let ray = offset / max(distance, 0.01);
        let cone = smoothstep(0.8, 0.97, dot(ray, direction));
        let reach = 1.0 / (1.0 + distance * distance * 0.0045);
        sum += vec3f(1.0, 0.9, 0.68) * cone * reach * (0.35 + 0.65 * max(dot(normal, -ray), 0.0));
    }
    return sum * view.flags.x * 1.5;
}

fn light(albedo: vec3f, world: vec3f, normal: vec3f, wrap: f32) -> vec3f {
    let facing = dot(normal, view.sun.xyz);
    let direct = max((facing + wrap) / (1.0 + wrap), 0.0) * sunshine(world, normal);
    let sky = mix(0.55, 1.0, normal.y * 0.5 + 0.5);
    let sum = linear(view.sunlight.xyz) * view.sun.w * direct * 1.05 + linear(view.ambient.xyz) * view.ambient.w * sky + headlights(world, normal);
    return albedo * sum;
}

fn sky_color(ray: vec3f) -> vec3f {
    let height = clamp(ray.y, 0.0, 1.0);
    var color = mix(linear(view.sky_low.xyz), linear(view.sky_top.xyz), pow(height, 0.55));
    let sun = max(dot(ray, view.sun.xyz), 0.0);
    color += linear(view.sunlight.xyz) * view.sun.w * pow(sun, 12.0) * 0.16;
    return color;
}

fn finish(color: vec3f, world: vec3f) -> vec4f {
    var c = color;
    if view.flags.z < 0.5 {
        let distance = length(world - view.eye.xyz);
        let part = 1.0 - exp(-pow(distance * view.sky_low.w, 1.5));
        c = mix(c, linear(view.sky_low.xyz), clamp(part, 0.0, 1.0));
    }
    return vec4f(tone(c), 1.0);
}

// Keeps bright colors in the range of the display.
fn tone(c: vec3f) -> vec3f {
    let x = max(c, vec3f(0.0));
    let limited = select(x, 0.8 + 0.2 * (1.0 - exp(-(x - 0.8) / 0.2)), x > vec3f(0.8));
    return pow(limited, vec3f(1.0 / 2.2));
}

// Surfaces

fn flat_place(p: vec3f, n: vec3f) -> vec2f {
    let a = abs(n);
    if a.y > 0.55 { return p.xz; }
    if a.z > 0.45 { return p.xy; }
    return p.zy;
}

fn star(p: vec2f, size: f32) -> f32 {
    let angle = atan2(p.y, p.x);
    let k = abs(fract(angle / 6.2832 * 5.0 + 0.25) - 0.5) * 2.0;
    return length(p) - size * mix(0.42, 1.0, k * k);
}

fn paint(in: Point) -> vec3f {
    let p = in.local;
    let n = in.local_normal;
    let q = flat_place(p, n);
    var mask = 0.0;
    switch u32(in.tint.w + 0.5) {
        case 1u: { mask = band(abs(p.z), 0.1, 0.32) * step(0.3, n.y + abs(n.x)); }
        case 2u: { mask = band(p.y + p.x * 0.05, -9.0, 0.66); }
        case 3u: {
            let edge = 0.15 + 1.25 * abs(fract(q.y * 1.7 + 0.25) * 2.0 - 1.0) - 0.25 * sin(q.y * 9.0);
            mask = band(p.x - edge, 0.0, 9.0);
        }
        case 4u: { mask = band(-length(fract(q / 0.46) - 0.5), -0.3, 9.0); }
        case 5u: { let c = floor(q / 0.36); mask = abs(fract((c.x + c.y) * 0.5) * 2.0); }
        case 6u: { mask = band(sin(q.x * 8.0 + sin(q.y * 6.0) * 1.5), 0.2, 9.0); }
        case 7u: { mask = band(-star(fract(q / 0.62) - 0.5, 0.42), 0.0, 9.0); }
        default: {}
    }
    return mix(linear(in.tint.xyz), linear(in.extra.xyz), mask);
}

fn road(in: Point) -> vec3f {
    let side = abs(in.uv.x);
    let along = in.uv.y;
    let half = view.road.w;
    let grain = noise(in.world.xz * 7.0) * 0.5 + layers(in.world.xz * 0.35) * 0.5;
    var c = linear(view.road.xyz) * (0.82 + 0.36 * grain);
    // The cars make the middle of the road a little darker.
    c *= 1.0 - 0.1 * band(side, half * 0.15, half * 0.55);
    let paint = linear(view.line.xyz);
    let glow = 1.0 + view.flags.x * 1.4;
    c = mix(c, paint * glow, band(side, half - 1.0, half - 0.78) * 0.9);
    c = mix(c, paint * glow, band(side, -1.0, 0.11) * band(abs(fract(along / 7.0) - 0.5), -1.0, 0.22) * 0.75);
    let curb = mix(linear(view.curb_a.xyz), linear(view.curb_b.xyz), band(abs(fract(along / 4.0) - 0.5), -1.0, 0.25));
    c = mix(c, curb * (1.0 + view.flags.x * 0.9), band(side, half - 0.55, 99.0));
    // The start line
    let start = select(along, along - view.line.w, along > view.line.w * 0.5);
    let cell = floor(vec2f(start, in.uv.x + 40.0) / 0.8);
    let check = abs(fract((cell.x + cell.y) * 0.5) * 2.0);
    c = mix(c, mix(vec3f(0.02), vec3f(0.92), check), band(start, 0.0, 2.4) * (1.0 - band(side, half - 0.55, 99.0)));
    return c;
}

fn water(in: Point) -> vec3f {
    let p = in.world.xz;
    let t = view.eye.w;
    if view.water.w > 0.5 {
        let flow = layers(p * 0.11 + vec2f(t * 0.05, t * 0.03) + layers(p * 0.05 - t * 0.02) * 2.0);
        let crust = smoothstep(0.42, 0.62, flow);
        return mix(vec3f(2.1, 0.62, 0.06), vec3f(0.16, 0.03, 0.02), crust) * (0.9 + 0.1 * sin(t * 1.3 + p.x * 0.1));
    }
    let wave = noise(p * 0.5 + vec2f(t * 0.6, t * 0.25)) + noise(p * 0.9 - vec2f(t * 0.3, t * 0.5));
    let normal = normalize(vec3f((wave - 1.0) * 0.16, 1.0, (noise(p * 0.7 + t * 0.4) - 0.5) * 0.2));
    let ray = normalize(in.world - view.eye.xyz);
    let mirror = reflect(ray, normal);
    let edge = pow(1.0 - max(dot(-ray, normal), 0.0), 3.0);
    var c = light(linear(view.water.xyz), in.world, normal, 0.4);
    c = mix(c, sky_color(vec3f(mirror.x, abs(mirror.y), mirror.z)), 0.15 + 0.6 * edge);
    return c + linear(view.sunlight.xyz) * smoothstep(1.52, 1.7, wave) * 0.4 * view.sun.w;
}

fn windows(in: Point) -> vec3f {
    let q = flat_place(in.local, in.local_normal);
    let base = linear(in.color);
    if abs(in.local_normal.y) > 0.5 { return light(base, in.world, in.normal, 0.0); }
    let size = vec2f(1.15, 1.5);
    let cell = floor(q / size);
    let f = fract(q / size);
    let mask = band(f.x, 0.2, 0.8) * band(f.y, 0.25, 0.78);
    let chance = hash(cell + floor(in.tint.xy * 91.0) + in.local_normal.xz * 13.0);
    let warm = mix(vec3f(1.0, 0.72, 0.3), vec3f(0.45, 0.8, 1.0), step(0.75, fract(chance * 17.0)));
    let day = light(vec3f(0.08, 0.13, 0.19), in.world, in.normal, 0.0) + sky_color(reflect(normalize(in.world - view.eye.xyz), in.normal)) * 0.25;
    let glass = mix(day, warm * step(0.45, chance) + vec3f(0.02, 0.03, 0.06), view.flags.x);
    return mix(light(base, in.world, in.normal, 0.0), glass, mask);
}

@fragment
fn solid_fragment(in: Point) -> @location(0) vec4f {
    if in.opacity < 0.99 {
        // Some pixels of a thin car are open, so the road is visible through it.
        let p = vec2u(in.clip.xy) % 4u;
        let steps = array<f32, 16>(0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0);
        if in.opacity < (steps[p.y * 4u + p.x] + 0.5) / 16.0 { discard; }
    }
    let n = normalize(in.normal);
    let ray = normalize(in.world - view.eye.xyz);
    let mirror = reflect(ray, n);
    let edge = pow(1.0 - max(dot(-ray, n), 0.0), 4.0);
    let shine = pow(max(dot(mirror, view.sun.xyz), 0.0), 40.0) * view.sun.w;
    let base = linear(in.color) * linear(in.tint.xyz);
    var c: vec3f;
    switch in.material {
        case 1u: {
            let albedo = paint(in);
            c = light(albedo, in.world, n, 0.2) + sky_color(mirror) * (0.05 + 0.35 * edge) + shine * 0.5;
            c += albedo * 0.05;
        }
        case 2u: { c = light(base, in.world, n, 0.2) * 0.8 + sky_color(vec3f(mirror.x, abs(mirror.y), mirror.z)) * (0.22 + 0.5 * edge) + shine; }
        case 3u: { c = light(base, in.world, n, 0.2) * 0.75 + sky_color(mirror) * base * 0.45 + shine * 0.8; }
        case 4u: { c = linear(in.color) * (1.1 + view.flags.x * 0.8); }
        case 5u: { c = light(road(in), in.world, n, 0.1); }
        case 6u: {
            let grain = 0.86 + 0.28 * layers(in.world.xz * 0.9);
            c = light(base * grain, in.world, n, 0.25);
        }
        case 7u: { c = water(in); }
        case 8u: { c = windows(in); }
        case 9u: { c = light(base, in.world, n, 0.55); }
        case 10u: {
            let cell = floor(in.uv);
            c = light(mix(vec3f(0.025), vec3f(0.85), abs(fract((cell.x + cell.y) * 0.5) * 2.0)), in.world, n, 0.4);
        }
        case 27u: { c = linear(in.tint.xyz) * mix(0.55, 1.5, view.flags.x); }
        default: { c = light(base, in.world, n, 0.15); }
    }
    // A hit makes the car bright for a moment.
    if in.extra.w > 0.0 && in.material != 6u { c = mix(c, vec3f(1.0, 0.95, 0.5), in.extra.w * (0.5 + 0.5 * sin(view.eye.w * 40.0))); }
    return finish(c, in.world);
}

@fragment
fn clear_fragment(in: Point) -> @location(0) vec4f {
    let p = in.uv * 2.0 - 1.0;
    let r = length(p);
    let t = view.eye.w;
    let n = normalize(in.normal);
    var c = linear(in.tint.xyz);
    var a = in.tint.w;
    let wobble = r + 0.12 * sin(atan2(p.y, p.x) * 5.0 + in.extra.y) + 0.06 * sin(atan2(p.y, p.x) * 9.0 + in.extra.y * 3.0);
    let blob = 1.0 - smoothstep(0.86 - fwidth(wobble), 0.88 + fwidth(wobble), wobble);
    switch in.material {
        case 20u: {
            a *= smoothstep(1.0, 0.25, r);
            c = c * (0.7 + 0.45 * p.y * -0.4 + 0.3);
        }
        case 21u: {
            let q = abs(p) - vec2f(0.45, 0.35);
            a *= smoothstep(0.55, 0.0, length(max(q, vec2f(0.0))));
            c = vec3f(0.0);
        }
        case 22u: {
            let shine = sin(vec3f(0.0, 2.1, 4.2) + r * 9.0 + noise(p * 3.0) * 5.0) * 0.5 + 0.5;
            c = light(vec3f(0.012), in.world, n, 0.0) + shine * 0.11;
            a *= blob * 0.95;
        }
        case 23u: {
            let streak = smoothstep(0.5, 0.75, noise(in.world.xz * vec2f(1.3, 2.1)));
            c = light(c, in.world, n, 0.3) + 0.12 + streak * 0.18;
            a *= blob * 0.82;
        }
        case 24u: {
            let ray = normalize(in.world - view.eye.xyz);
            let edge = pow(1.0 - abs(dot(-ray, n)), 2.0);
            c = c * 1.3 + vec3f(0.2);
            a *= 0.12 + 0.75 * edge + 0.12 * step(0.93, fract(in.local.y * 2.0 - t));
        }
        case 25u: {
            let v = fract(p.x * 1.5 - abs(p.y) * 0.8 - t * 2.2);
            let arrow = smoothstep(0.42, 0.5, v) * step(abs(p.y), 0.86);
            c = mix(linear(vec3f(0.95, 0.45, 0.05)), vec3f(1.5, 1.05, 0.12), arrow);
            a *= band(max(abs(p.x), abs(p.y)), -1.0, 0.95) * mix(0.75, 1.0, arrow);
        }
        case 26u: {
            let grain = layers(in.world.xz * 2.0);
            if view.water.w > 0.5 {
                c = mix(vec3f(2.0, 0.55, 0.05), vec3f(0.25, 0.05, 0.03), smoothstep(0.4, 0.65, layers(in.world.xz * 0.9 + t * 0.15)));
            } else {
                c = light(c * (0.7 + 0.6 * grain), in.world, n, 0.0);
            }
            a *= blob * 0.95;
        }
        default: { c = c * 1.1; }
    }
    if a < 0.004 { discard; }
    let done = finish(c, in.world);
    return vec4f(done.xyz * a, a);
}

// Sky

struct SkyPoint {
    @builtin(position) clip: vec4f,
    @location(0) place: vec2f,
}

@vertex
fn sky_vertex(@builtin(vertex_index) i: u32) -> SkyPoint {
    let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    return SkyPoint(vec4f(p, 1.0, 1.0), p);
}

@fragment
fn sky_fragment(in: SkyPoint) -> @location(0) vec4f {
    let ray = normalize(view.forward.xyz + view.right.xyz * view.right.w * in.place.x + view.up.xyz * view.up.w * in.place.y);
    let t = view.eye.w;
    let stars = view.sky_top.w;
    var c = sky_color(ray);
    let azimuth = atan2(ray.z, ray.x);
    if stars > 0.0 {
        let q = vec2f(azimuth * 60.0, ray.y * 70.0);
        let chance = hash(floor(q));
        let spot = 1.0 - smoothstep(0.05, 0.22, length(fract(q) - 0.5));
        c += vec3f(0.9, 0.95, 1.0) * spot * step(0.93, chance) * stars * smoothstep(0.02, 0.2, ray.y) * (0.7 + 0.3 * sin(t * 2.0 + chance * 90.0));
    }
    // The sun, or the moon at night
    let sun = dot(ray, view.sun.xyz);
    c += linear(view.sunlight.xyz) * smoothstep(0.9988, 0.9993, sun) * 2.0;
    if stars > 0.9 {
        // The Earth, as seen from the Moon
        let center = normalize(vec3f(-0.7, 0.32, -0.5));
        let axis = normalize(cross(center, vec3f(0.0, 1.0, 0.0)));
        let q = vec2f(dot(ray, axis), dot(ray, cross(axis, center))) / 0.13;
        if dot(ray, center) > 0.0 && dot(q, q) < 1.0 {
            let ball = vec3f(q, sqrt(1.0 - dot(q, q)));
            let map = layers(ball.xy * 2.2 / (0.6 + ball.z) + vec2f(t * 0.01, 3.0));
            var land = mix(vec3f(0.02, 0.16, 0.5), vec3f(0.08, 0.36, 0.12), smoothstep(0.5, 0.56, map));
            land = mix(land, vec3f(0.9), smoothstep(0.55, 0.7, layers(ball.xy * 3.0 + vec2f(t * 0.02, 9.0))));
            c = land * (0.12 + max(dot(ball, normalize(vec3f(0.7, 0.4, 0.5))), 0.0)) + vec3f(0.1, 0.25, 0.6) * pow(1.0 - ball.z, 3.0);
        }
    } else if ray.y > 0.03 {
        let q = ray.xz / (ray.y + 0.12) * 0.9 + t * 0.006;
        let cloud = smoothstep(0.52, 0.72, layers(q));
        let tint = mix(linear(view.sky_low.xyz) * 1.15, linear(view.sunlight.xyz), 0.5) * (1.0 - stars * 0.8);
        c = mix(c, tint, cloud * 0.75 * smoothstep(0.03, 0.22, ray.y) * (1.0 - stars * 0.6));
    }
    for (var i = 0; i < 2; i++) {
        let k = f32(i);
        let q = vec2f(cos(azimuth), sin(azimuth)) * (3.0 + k * 2.0) + k * 9.0;
        let height = view.ridge.w * (0.95 - 0.45 * k) * (0.25 + 1.1 * layers(q * 1.3));
        let mask = band(height - ray.y, 0.0, 9.0);
        c = mix(c, mix(linear(view.ridge.xyz), linear(view.sky_low.xyz), 0.55 - 0.3 * k), mask);
    }
    return vec4f(tone(c), 1.0);
}
