//! Draws the race into each part of the screen, and draws the cars for the garage.

use crate::camera::Camera;
use crate::effects::Particle;
use crate::garage::{Ride, Topper};
use crate::palette::{Palette, palette};
use crate::shapes::{self, Mesh, Rgb, Vertex, hex, material};
use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4, vec2, vec3};
use speeders_rules::{Biome, Car, CarKind, ItemKind, Land, PatchKind, PropKind, Race, Track, heading, smoothstep};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;
use std::time::Instant;
use wgpu::util::{TextureBlitter, TextureBlitterBuilder};
use wgpu::*;

pub const SAMPLES: u32 = 4;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
const SHADOW_SIDE: u32 = 4096;
/// The size of the picture for the garage. It has six cells, or one large picture.
pub const ROOM: (u32, u32) = (1560, 1040);
/// The largest number of pixels in the 3D picture. More pixels take too much time on a large screen.
const PIXELS: f32 = 3200.0 * 1800.0;
/// The largest number of views: six players and six rooms.
const VIEWS: usize = 12;
const VIEW_STRIDE: u64 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View {
    camera: Mat4,
    shadow: Mat4,
    eye: Vec4,
    forward: Vec4,
    right: Vec4,
    up: Vec4,
    sun: Vec4,
    sunlight: Vec4,
    ambient: Vec4,
    sky_top: Vec4,
    sky_low: Vec4,
    ridge: Vec4,
    road: Vec4,
    line: Vec4,
    curb_a: Vec4,
    curb_b: Vec4,
    water: Vec4,
    flags: Vec4,
    lamps: [Vec4; 12],
}

/// One copy of a shape. The layout must match `Vertex` in the shader.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rows: [Vec4; 3],
    tint: Vec4,
    extra: Vec4,
}

impl Instance {
    fn new(matrix: Mat4, tint: Rgb, opacity: f32) -> Self {
        let m = matrix.transpose();
        Self { rows: [m.x_axis, m.y_axis, m.z_axis], tint: Vec3::from(tint).extend(opacity), extra: Vec4::ZERO }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    Car(CarKind),
    Wheel,
    Topper(Topper),
    Prop(PropKind),
    Trap,
    Balloon,
    Bubble,
    Shadow,
    Oil,
    Ice,
    Boost,
    Mud,
    Puff,
    Spark,
}

const PROPS: [PropKind; 33] = {
    use PropKind::*;
    [
        Tree, Bush, Flowers, Windmill, Palm, Umbrella, Shell, OrangeTree, RedTree, Pumpkin, Cactus, Mesa, Stone, DryBush, Lollipop, Cane, Gumdrop, Cupcake, GiantTree, Fern, Ruin, Pine, Snowman, Crystal, Tower,
        House, Lamp, Spike, DeadTree, Ember, Crater, Dome, Dish,
    ]
};

/// Copies of shapes in the order of the drawing.
#[derive(Default)]
struct Batches {
    instances: Vec<Instance>,
    /// The vertices of a shape, and the copies that use them.
    parts: Vec<(Range<u32>, Range<u32>)>,
}

impl Batches {
    fn push(&mut self, vertices: Range<u32>, instance: Instance) {
        let n = self.instances.len() as u32;
        self.instances.push(instance);
        match self.parts.last_mut() {
            Some((old, copies)) if *old == vertices => copies.end = n + 1,
            _ => self.parts.push((vertices, n..n + 1)),
        }
    }

    /// Puts equal shapes together, so the device needs fewer orders.
    fn grouped(self) -> Self {
        let mut all: Vec<(Range<u32>, Instance)> = self.parts.into_iter().flat_map(|(shape, copies)| copies.map(move |i| (shape.clone(), i))).map(|(shape, i)| (shape, self.instances[i as usize])).collect();
        all.sort_by_key(|(shape, _)| shape.start);
        let mut result = Self::default();
        all.into_iter().for_each(|(shape, instance)| result.push(shape, instance));
        result
    }
}

/// A buffer that grows when the data needs more space.
struct Store {
    buffer: Buffer,
    label: &'static str,
}

impl Store {
    fn new(device: &Device, label: &'static str, size: u64) -> Self {
        Self { buffer: device.create_buffer(&BufferDescriptor { label: Some(label), size: size.max(1024), usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false }), label }
    }

    fn write(&mut self, device: &Device, queue: &Queue, data: &[u8]) {
        if data.len() as u64 > self.buffer.size() {
            *self = Self::new(device, self.label, (data.len() as u64 * 3 / 2).next_multiple_of(4));
        }
        queue.write_buffer(&self.buffer, 0, data);
    }
}

/// A list of copies on the graphics device.
struct Crowd {
    store: Store,
    parts: Vec<(Range<u32>, Range<u32>)>,
}

impl Crowd {
    fn new(device: &Device, label: &'static str) -> Self {
        Self { store: Store::new(device, label, 1 << 16), parts: vec![] }
    }

    fn write(&mut self, device: &Device, queue: &Queue, batches: Batches) {
        self.store.write(device, queue, cast_slice(&batches.instances));
        self.parts = batches.parts;
    }

    fn draw(&self, pass: &mut RenderPass<'_>, vertices: &Buffer) {
        if self.parts.is_empty() {
            return;
        }
        pass.set_vertex_buffer(0, vertices.slice(..));
        pass.set_vertex_buffer(1, self.store.buffer.slice(..));
        for (shape, copies) in &self.parts {
            pass.draw(shape.clone(), copies.clone());
        }
    }
}

/// Selects the size of the 3D picture for a window. The picture in a very large window has fewer pixels than the window.
pub fn picture_size((width, height): (u32, u32)) -> (u32, u32) {
    let scale = (PIXELS / (width as f32 * height as f32)).sqrt().min(1.0);
    let side = |pixels: u32| ((pixels as f32 * scale).round() as u32).max(1);
    (side(width), side(height))
}

/// The textures that have the size of a picture.
struct Targets {
    size: (u32, u32),
    /// The finished picture, when it is smaller than the window.
    small: Option<TextureView>,
    color: TextureView,
    depth: TextureView,
}

impl Targets {
    fn new(device: &Device, format: TextureFormat, size: (u32, u32), is_small: bool) -> Self {
        let make = |format, label, sample_count, usage| {
            let texture = device.create_texture(&TextureDescriptor {
                label: Some(label),
                size: Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | usage,
                view_formats: &[],
            });
            texture.create_view(&Default::default())
        };
        let small = is_small.then(|| make(format, "small picture", 1, TextureUsages::TEXTURE_BINDING));
        Self { size, small, color: make(format, "color", SAMPLES, TextureUsages::empty()), depth: make(DEPTH, "depth", SAMPLES, TextureUsages::empty()) }
    }
}

/// One part of the screen in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Everything that the renderer needs for one picture.
pub struct Scene<'a> {
    pub race: &'a Race,
    /// The number changes when the race has a new track.
    pub world: u64,
    /// The look of each car of the race.
    pub rides: Vec<Ride>,
    pub views: Vec<(Area, Camera)>,
    pub particles: &'a [Particle],
    /// The cars in the garage. More than one car uses the six cells.
    pub rooms: Vec<Ride>,
}

/// A ball around a thing. The renderer skips the things that a view cannot show.
#[derive(Clone, Copy)]
struct Ball {
    center: Vec3,
    radius: f32,
}

impl Ball {
    fn is_visible(self, view: &View) -> bool {
        let offset = self.center - view.eye.truncate();
        let ahead = offset.dot(view.forward.truncate());
        // A very small thing far away has less than one pixel.
        if ahead < -self.radius || self.radius < ahead * 0.0025 {
            return false;
        }
        [view.right, view.up].iter().all(|side| offset.dot(side.truncate()).abs() < ahead.max(0.0) * side.w + self.radius * (1.0 + side.w * side.w).sqrt())
    }
}

/// The things that one view shows.
struct Shot {
    land: Vec<Range<u32>>,
    scenery: Crowd,
}

pub struct Renderer {
    format: TextureFormat,
    sky: RenderPipeline,
    solid: RenderPipeline,
    clear: RenderPipeline,
    puffs: RenderPipeline,
    shade: RenderPipeline,
    copier: TextureBlitter,
    view_buffer: Buffer,
    view_group: BindGroup,
    shadow_group: BindGroup,
    shadow_view: TextureView,
    library: Buffer,
    shapes: HashMap<Shape, Range<u32>>,
    /// The distance from the center of a shape to its farthest point.
    reaches: HashMap<Shape, f32>,
    world: Option<u64>,
    world_vertices: Store,
    world_crowd: Crowd,
    scenery: Crowd,
    land: Vec<(Range<u32>, Ball)>,
    props: Vec<(Range<u32>, Instance, Ball)>,
    shots: Vec<Shot>,
    actors: Crowd,
    marks: Crowd,
    puff_crowd: Crowd,
    bubbles: Crowd,
    room_crowds: Vec<(Crowd, Crowd)>,
    shadow: Mat4,
    targets: Option<Targets>,
    room_targets: Option<Targets>,
    pub room: TextureView,
    views: Vec<Area>,
    start: Instant,
    /// The tests set the time, so each picture is the same.
    pub fixed_time: Option<f32>,
}

impl Renderer {
    pub fn new(device: &Device, _: &Queue, format: TextureFormat) -> Self {
        let module = device.create_shader_module(include_wgsl!("world.wgsl"));
        let entry = |binding, visibility, ty| BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let view_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[entry(0, ShaderStages::VERTEX_FRAGMENT, BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: BufferSize::new(size_of::<View>() as u64) })],
        });
        let shadow_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                entry(0, ShaderStages::FRAGMENT, BindingType::Texture { sample_type: TextureSampleType::Depth, view_dimension: TextureViewDimension::D2, multisampled: false }),
                entry(1, ShaderStages::FRAGMENT, BindingType::Sampler(SamplerBindingType::Comparison)),
            ],
        });
        let layout = |groups: &[Option<&BindGroupLayout>]| device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let (full, simple) = (layout(&[Some(&view_layout), Some(&shadow_layout)]), layout(&[Some(&view_layout)]));

        let vertex_attributes = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2];
        let instance_attributes = vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let buffers = [
            Some(VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: VertexStepMode::Vertex, attributes: &vertex_attributes }),
            Some(VertexBufferLayout { array_stride: size_of::<Instance>() as u64, step_mode: VertexStepMode::Instance, attributes: &instance_attributes }),
        ];
        struct Plan<'a> {
            vertex: &'a str,
            fragment: Option<&'a str>,
            has_buffers: bool,
            writes_depth: bool,
            blends: bool,
            compare: CompareFunction,
        }
        let pipeline = |plan: Plan<'_>| {
            let targets = [Some(ColorTargetState { format, blend: plan.blends.then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })];
            let is_shadow = plan.fragment.is_none();
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(plan.vertex),
                layout: Some(if is_shadow { &simple } else { &full }),
                vertex: VertexState { module: &module, entry_point: Some(plan.vertex), compilation_options: Default::default(), buffers: if plan.has_buffers { &buffers } else { &[] } },
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(plan.writes_depth),
                    depth_compare: Some(plan.compare),
                    stencil: Default::default(),
                    bias: DepthBiasState { constant: if is_shadow { 2 } else { 0 }, slope_scale: if is_shadow { 2.0 } else { 0.0 }, clamp: 0.0 },
                }),
                multisample: MultisampleState { count: if is_shadow { 1 } else { SAMPLES }, ..Default::default() },
                fragment: plan.fragment.map(|name| FragmentState { module: &module, entry_point: Some(name), compilation_options: Default::default(), targets: &targets }),
                multiview_mask: None,
                cache: None,
            })
        };
        let solid = pipeline(Plan { vertex: "world_vertex", fragment: Some("solid_fragment"), has_buffers: true, writes_depth: true, blends: false, compare: CompareFunction::Less });
        let clear = pipeline(Plan { vertex: "world_vertex", fragment: Some("clear_fragment"), has_buffers: true, writes_depth: false, blends: true, compare: CompareFunction::Less });
        let puffs = pipeline(Plan { vertex: "puff_vertex", fragment: Some("clear_fragment"), has_buffers: true, writes_depth: false, blends: true, compare: CompareFunction::Less });
        let sky = pipeline(Plan { vertex: "sky_vertex", fragment: Some("sky_fragment"), has_buffers: false, writes_depth: false, blends: false, compare: CompareFunction::LessEqual });
        let shade = pipeline(Plan { vertex: "shadow_vertex", fragment: None, has_buffers: true, writes_depth: true, blends: false, compare: CompareFunction::Less });

        let view_buffer = device.create_buffer(&BufferDescriptor { label: Some("views"), size: VIEW_STRIDE * VIEWS as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
        let view_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &view_layout,
            entries: &[BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: &view_buffer, offset: 0, size: BufferSize::new(size_of::<View>() as u64) }) }],
        });
        let texture = |label, (width, height), format, usage| {
            let size = Extent3d { width, height, depth_or_array_layers: 1 };
            device.create_texture(&TextureDescriptor { label: Some(label), size, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format, usage, view_formats: &[] }).create_view(&Default::default())
        };
        let side = SHADOW_SIDE.min(device.limits().max_texture_dimension_2d);
        let shadow_view = texture("shadow", (side, side), DEPTH, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING);
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });
        let shadow_group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &shadow_layout,
            entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&shadow_view) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&sampler) }],
        });

        let (library, shapes, reaches) = library(device);
        let crowd = |label| Crowd::new(device, label);
        Self {
            format,
            sky,
            solid,
            clear,
            puffs,
            shade,
            copier: TextureBlitterBuilder::new(device, format).sample_type(FilterMode::Linear).build(),
            view_buffer,
            view_group,
            shadow_group,
            shadow_view,
            library,
            shapes,
            reaches,
            world: None,
            world_vertices: Store::new(device, "world", 1 << 20),
            world_crowd: crowd("world copies"),
            scenery: crowd("scenery"),
            land: vec![],
            props: vec![],
            shots: (0..6).map(|_| Shot { land: vec![], scenery: crowd("view scenery") }).collect(),
            actors: crowd("actors"),
            marks: crowd("marks"),
            puff_crowd: crowd("puffs"),
            bubbles: crowd("bubbles"),
            room_crowds: (0..6).map(|_| (crowd("room"), crowd("room shadow"))).collect(),
            shadow: Mat4::IDENTITY,
            targets: None,
            room_targets: None,
            room: texture("garage", ROOM, format, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING),
            views: vec![],
            start: Instant::now(),
            fixed_time: None,
        }
    }

    fn time(&self) -> f32 {
        self.fixed_time.unwrap_or_else(|| self.start.elapsed().as_secs_f32() % 3600.0)
    }

    /// Sends the scene to the device, and draws the shadows and the garage. Call `draw` after this.
    /// The size of the picture comes from `picture_size`.
    pub fn prepare(&mut self, device: &Device, queue: &Queue, encoder: &mut CommandEncoder, scene: &Scene, size: (u32, u32), window: (u32, u32)) {
        let colors = palette(scene.race.course.biome);
        let is_new = self.world != Some(scene.world);
        if is_new {
            self.world = Some(scene.world);
            self.build_world(device, queue, scene.race, &colors);
        }
        self.build_actors(device, queue, scene);

        let time = self.time();
        self.views = scene.views.iter().take(6).map(|v| v.0).collect();
        for (i, (area, camera)) in scene.views.iter().take(6).enumerate() {
            let view = self.view(camera, area.width / area.height, &colors, scene.race, time);
            queue.write_buffer(&self.view_buffer, VIEW_STRIDE * i as u64, bytes_of(&view));
            let shot = &mut self.shots[i];
            shot.land = self.land.iter().filter(|(_, ball)| ball.is_visible(&view)).map(|(range, _)| range.clone()).collect();
            let mut batches = Batches::default();
            self.props.iter().filter(|(_, _, ball)| ball.is_visible(&view)).for_each(|(shape, copy, _)| batches.push(shape.clone(), *copy));
            shot.scenery.write(device, queue, batches);
        }
        if is_new {
            // The shadow needs only the matrix of the sun, which is equal in all views.
            self.draw_shadow(encoder);
        }
        if !scene.rooms.is_empty() {
            self.draw_rooms(device, queue, encoder, &scene.rooms, time);
        }
        let is_small = size != window;
        if self.targets.as_ref().is_none_or(|t| t.size != size || t.small.is_some() != is_small) {
            self.targets = Some(Targets::new(device, self.format, size, is_small));
        }
    }

    fn view(&self, camera: &Camera, aspect: f32, colors: &Palette, race: &Race, time: f32) -> View {
        let forward = (camera.target - camera.eye).normalize_or(Vec3::X);
        let right = forward.cross(Vec3::Y).normalize_or(Vec3::Z);
        let up = right.cross(forward);
        let (wide, high) = camera.reach(aspect);
        let color = |rgb: Rgb, w: f32| Vec3::from(rgb).extend(w);
        let lamps = std::array::from_fn(|i| {
            let Some(car) = race.cars.get(i / 2) else { return Vec4::ZERO };
            let ahead = heading(car.angle + car.spin_angle());
            let ahead = vec3(ahead.x, car.slope.x - 0.08, ahead.y).normalize();
            if i % 2 == 0 { (crate::effects::place(car) + Vec3::Y * 0.9 + ahead * 1.6).extend(1.0) } else { ahead.extend(0.0) }
        });
        View {
            camera: camera.matrix(aspect),
            shadow: self.shadow,
            eye: camera.eye.extend(time),
            forward: forward.extend(0.0),
            right: right.extend(wide),
            up: up.extend(high),
            sun: colors.sun.normalize().extend(colors.sun_power),
            sunlight: color(colors.sunlight, 0.0),
            ambient: color(colors.ambient, colors.ambient_power),
            sky_top: color(colors.sky_top, colors.stars),
            sky_low: color(colors.sky_low, colors.fog),
            ridge: color(colors.ridge, colors.ridge_height),
            road: color(colors.road, race.track.half_width),
            line: color(colors.line, race.track.length),
            curb_a: color(colors.curbs[0], 0.0),
            curb_b: color(colors.curbs[1], 0.0),
            water: color(colors.water, colors.is_lava as u8 as f32),
            flags: Vec4::new(colors.night, 1.0, 0.0, 0.0),
            lamps,
        }
    }

    // The land and the road

    fn build_world(&mut self, device: &Device, queue: &Queue, race: &Race, colors: &Palette) {
        let mesh = land_mesh(&race.land, &race.track, colors);
        let (vertices, land) = blocks(&mesh.vertices);
        self.land = land;
        self.world_vertices.write(device, queue, cast_slice(&vertices));
        let mut batches = Batches::default();
        batches.push(0..mesh.vertices.len() as u32, Instance::new(Mat4::IDENTITY, [1.0; 3], 1.0));
        self.world_crowd.write(device, queue, batches);

        self.props.clear();
        for prop in &race.land.props {
            let matrix = Mat4::from_scale_rotation_translation(Vec3::splat(prop.size), Quat::from_rotation_y(prop.angle), vec3(prop.position.x, prop.height, prop.position.y));
            let shape = Shape::Prop(prop.kind);
            let ball = Ball { center: vec3(prop.position.x, prop.height, prop.position.y), radius: self.reaches[&shape] * prop.size };
            self.props.push((self.shapes[&shape].clone(), Instance::new(matrix, prop_tint(prop.kind, prop.tint, race.course.biome, colors), 1.0), ball));
        }
        // Equal shapes stay together, so the device needs fewer orders.
        self.props.sort_by_key(|(shape, _, _)| shape.start);
        let mut batches = Batches::default();
        self.props.iter().for_each(|(shape, copy, _)| batches.push(shape.clone(), *copy));
        self.scenery.write(device, queue, batches);

        // The sun sees the complete track.
        let (low, high) = race.track.bounds();
        let (center, reach) = ((low + high) / 2.0, (high - low).length() / 2.0 + 45.0);
        let center = vec3(center.x, 4.0, center.y);
        let eye = center + colors.sun.normalize() * 320.0;
        self.shadow = directx::orthographic(-reach, reach, -reach, reach, 1.0, 700.0) * view::look_at_mat4(eye, center, Vec3::Y);
    }

    fn draw_shadow(&self, encoder: &mut CommandEncoder) {
        let depth = RenderPassDepthStencilAttachment { view: &self.shadow_view, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor { label: Some("shadow"), depth_stencil_attachment: Some(depth), ..Default::default() });
        pass.set_pipeline(&self.shade);
        pass.set_bind_group(0, &self.view_group, &[0]);
        self.world_crowd.draw(&mut pass, &self.world_vertices.buffer);
        self.scenery.draw(&mut pass, &self.library);
    }

    // The things that move

    fn build_actors(&mut self, device: &Device, queue: &Queue, scene: &Scene) {
        let race = scene.race;
        let (mut actors, mut marks, mut puffs, mut bubbles) = (Batches::default(), Batches::default(), Batches::default(), Batches::default());
        let shape = |s: Shape| self.shapes[&s].clone();
        let on_ground = |p: Vec2, angle: f32, size: Vec3, lift: f32| {
            let slope = race.land.slope(p, 0.0);
            let (ahead, height) = (heading(angle), race.land.height(p, 0.0));
            basis(vec3(p.x, height + lift, p.y), ahead, vec2(slope.dot(ahead), slope.dot(ahead.perp()))) * Mat4::from_scale(size)
        };
        for (i, patch) in race.track.patches.iter().enumerate() {
            let (kind, tint, size) = match (patch.kind, race.course.biome) {
                (PatchKind::Boost, _) => (Shape::Boost, [1.0; 3], vec3(patch.radius * 1.15, 1.0, patch.radius)),
                (PatchKind::Slip, Biome::Candy) => (Shape::Ice, hex(0xE0467F), Vec3::splat(patch.radius * 1.2)),
                (PatchKind::Slip, Biome::City) => (Shape::Oil, [1.0; 3], Vec3::splat(patch.radius * 1.2)),
                (PatchKind::Slip, _) => (Shape::Ice, hex(0x9FD8F5), Vec3::splat(patch.radius * 1.2)),
                (PatchKind::Slow, Biome::Beach) => (Shape::Mud, hex(0xB08D55), Vec3::splat(patch.radius * 1.2)),
                (PatchKind::Slow, Biome::Desert) => (Shape::Mud, hex(0xD9964F), Vec3::splat(patch.radius * 1.2)),
                (PatchKind::Slow, _) => (Shape::Mud, hex(0x5B3D26), Vec3::splat(patch.radius * 1.2)),
            };
            let mut copy = Instance::new(on_ground(patch.position, patch.angle, size, 0.1), tint, 1.0);
            copy.extra.y = i as f32 * 1.7;
            marks.push(shape(kind), copy);
        }
        for item in &race.items {
            let grown = smoothstep(0.0, 0.25, item.age);
            let left = smoothstep(0.0, 0.8, item.life - item.age);
            let (kind, tint, size) = match item.kind {
                ItemKind::Ice => (Shape::Ice, hex(0xBDEBFF), item.radius * 1.15),
                ItemKind::Oil => (Shape::Oil, [1.0; 3], item.radius * 1.2),
                ItemKind::Trap => {
                    let matrix = on_ground(item.position, item.angle, Vec3::splat(grown * left.max(0.01) * 1.15), 0.05);
                    actors.push(shape(Shape::Trap), Instance::new(matrix, [1.0; 3], 1.0));
                    continue;
                }
                ItemKind::Smoke => continue,
            };
            let mut copy = Instance::new(on_ground(item.position, item.angle, Vec3::splat(size * grown.max(0.01)), 0.13), tint, left);
            copy.extra.y = item.position.x;
            marks.push(shape(kind), copy);
        }
        for balloon in &race.balloons {
            let matrix = Mat4::from_scale_rotation_translation(vec3(0.5, 0.42, 0.5), Quat::IDENTITY, vec3(balloon.position.x, balloon.height, balloon.position.y));
            actors.push(shape(Shape::Balloon), Instance::new(matrix, hex(0x3DB4F5), 1.0));
        }
        for (car, ride) in race.cars.iter().zip(&scene.rides) {
            let matrix = body(car);
            let flash = if car.shocked > 0.0 { 2.9 } else { 2.0 };
            push_car(&mut actors, &self.shapes, ride, matrix, car.steer * 0.42, car.progress, flash);
            let edge = car.side.abs() - race.track.half_width;
            let ground = race.land.height(car.position, edge);
            let above = (car.height - ground).max(0.0);
            let shadow = basis(vec3(car.position.x, ground + 0.15, car.position.y), heading(car.angle + car.spin_angle()), car.slope) * Mat4::from_scale(vec3(2.6, 1.0, 1.7) * (1.0 + above * 0.12));
            marks.push(shape(Shape::Shadow), Instance::new(shadow, [0.0; 3], 0.62 / (1.0 + above * 0.5)));
            if car.shield > 0.0 {
                let size = Vec3::new(2.5, 1.75, 2.1) * (smoothstep(0.0, 0.3, car.shield) * 0.3 + 0.7);
                let bubble = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, crate::effects::place(car) + Vec3::Y * 0.7);
                bubbles.push(shape(Shape::Bubble), Instance::new(bubble, hex(0x62D9FF), smoothstep(0.0, 0.5, car.shield)));
            }
        }
        for p in scene.particles {
            let left = 1.0 - p.age / p.life;
            let matrix = Mat4::from_scale_rotation_translation(Vec3::splat(p.size), Quat::IDENTITY, p.position);
            let mut copy = Instance::new(matrix, p.color, p.opacity * if p.is_spark { (left * 4.0).min(1.0) } else { left });
            copy.extra.x = p.turn;
            puffs.push(shape(if p.is_spark { Shape::Spark } else { Shape::Puff }), copy);
        }
        self.actors.write(device, queue, actors.grouped());
        self.marks.write(device, queue, marks);
        self.puff_crowd.write(device, queue, puffs);
        self.bubbles.write(device, queue, bubbles);
    }

    /// Draws all the parts of the screen. The areas between them stay black.
    pub fn draw(&self, device: &Device, encoder: &mut CommandEncoder, target: &TextureView) {
        let Some(targets) = &self.targets else { return };
        self.draw_views(encoder, targets, targets.small.as_ref().unwrap_or(target));
        if let Some(small) = &targets.small {
            self.copier.copy(device, encoder, small, target);
        }
    }

    fn draw_views(&self, encoder: &mut CommandEncoder, targets: &Targets, target: &TextureView) {
        let mut pass = begin(encoder, targets, target, Color::BLACK);
        for (i, area) in self.views.iter().enumerate() {
            let limit = |x: f32, size: u32| x.round().clamp(0.0, size as f32);
            let (x, y) = (limit(area.x, targets.size.0), limit(area.y, targets.size.1));
            let (width, height) = (limit(area.x + area.width, targets.size.0) - x, limit(area.y + area.height, targets.size.1) - y);
            if width < 1.0 || height < 1.0 {
                continue;
            }
            pass.set_viewport(x, y, width, height, 0.0, 1.0);
            pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
            pass.set_bind_group(0, &self.view_group, &[(VIEW_STRIDE * i as u64) as u32]);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            pass.set_pipeline(&self.solid);
            self.actors.draw(&mut pass, &self.library);
            self.shots[i].scenery.draw(&mut pass, &self.library);
            pass.set_vertex_buffer(0, self.world_vertices.buffer.slice(..));
            pass.set_vertex_buffer(1, self.world_crowd.store.buffer.slice(..));
            self.shots[i].land.iter().for_each(|range| pass.draw(range.clone(), 0..1));
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.clear);
            self.marks.draw(&mut pass, &self.library);
            pass.set_pipeline(&self.puffs);
            self.puff_crowd.draw(&mut pass, &self.library);
            pass.set_pipeline(&self.clear);
            self.bubbles.draw(&mut pass, &self.library);
        }
    }

    // The garage

    fn draw_rooms(&mut self, device: &Device, queue: &Queue, encoder: &mut CommandEncoder, rides: &[Ride], time: f32) {
        let is_large = rides.len() == 1;
        let (width, height) = if is_large { (ROOM.0 as f32, ROOM.1 as f32) } else { (ROOM.0 as f32 / 3.0, ROOM.1 as f32 / 2.0) };
        for (i, ride) in rides.iter().take(6).enumerate() {
            let turn = if is_large { time * 0.55 + 0.6 } else { 0.62 + (time * 0.7 + i as f32).sin() * 0.16 };
            let (mut cars, mut shadows) = (Batches::default(), Batches::default());
            push_car(&mut cars, &self.shapes, ride, Mat4::from_rotation_y(turn), 0.0, 0.0, 0.0);
            shadows.push(self.shapes[&Shape::Shadow].clone(), Instance::new(Mat4::from_rotation_y(turn) * Mat4::from_scale(vec3(2.7, 1.0, 1.8)), [0.0; 3], 0.4));
            self.room_crowds[i].0.write(device, queue, cars);
            self.room_crowds[i].1.write(device, queue, shadows);
            let camera = if is_large {
                Camera { eye: vec3(0.6, 2.9, 7.4), target: vec3(0.0, 0.9, 0.0), angle: 0.47, wide: 0.0 }
            } else {
                Camera { eye: vec3(0.8, 2.4, 7.2), target: vec3(0.0, 0.72, 0.0), angle: 0.7, wide: 0.0 }
            };
            let studio = Palette { sun: vec3(0.35, 0.75, 0.6), night: 0.0, ..palette(Biome::Meadow) };
            let forward = (camera.target - camera.eye).normalize();
            let right = forward.cross(Vec3::Y).normalize();
            let color = |rgb: Rgb, w: f32| Vec3::from(rgb).extend(w);
            let view = View {
                camera: camera.matrix(width / height),
                eye: camera.eye.extend(time),
                forward: forward.extend(0.0),
                right: right.extend(1.0),
                up: right.cross(forward).extend(1.0),
                sun: studio.sun.normalize().extend(1.0),
                sunlight: color(studio.sunlight, 0.0),
                ambient: color(hex(0xD5DEE8), 0.62),
                sky_top: color(hex(0x9DB8CE), 0.0),
                sky_low: color(hex(0xF2F5F7), 0.0),
                flags: Vec4::new(0.0, 0.0, 1.0, 0.0),
                ..View::zeroed()
            };
            queue.write_buffer(&self.view_buffer, VIEW_STRIDE * (6 + i as u64), bytes_of(&view));
        }
        let targets = self.room_targets.get_or_insert_with(|| Targets::new(device, self.format, ROOM, false));
        let mut pass = begin(encoder, targets, &self.room, Color::TRANSPARENT);
        for i in 0..rides.len().min(6) {
            let (x, y) = ((i % 3) as f32 * width, (i / 3) as f32 * height);
            pass.set_viewport(x, y, width, height, 0.0, 1.0);
            pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
            pass.set_bind_group(0, &self.view_group, &[(VIEW_STRIDE * (6 + i as u64)) as u32]);
            pass.set_bind_group(1, &self.shadow_group, &[]);
            pass.set_pipeline(&self.clear);
            self.room_crowds[i].1.draw(&mut pass, &self.library);
            pass.set_pipeline(&self.solid);
            self.room_crowds[i].0.draw(&mut pass, &self.library);
        }
    }
}

fn begin<'a>(encoder: &'a mut CommandEncoder, targets: &Targets, target: &TextureView, background: Color) -> RenderPass<'a> {
    let color = RenderPassColorAttachment { view: &targets.color, depth_slice: None, resolve_target: Some(target), ops: Operations { load: LoadOp::Clear(background), store: StoreOp::Discard } };
    let depth = RenderPassDepthStencilAttachment { view: &targets.depth, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: None };
    encoder.begin_render_pass(&RenderPassDescriptor { label: Some("world"), color_attachments: &[Some(color)], depth_stencil_attachment: Some(depth), ..Default::default() })
}

/// Makes a matrix from a place, a direction on the map, and the slope in that direction and to the right.
fn basis(place: Vec3, ahead: Vec2, slope: Vec2) -> Mat4 {
    let side = ahead.perp();
    let x = vec3(ahead.x, slope.x, ahead.y).normalize();
    let z = vec3(side.x, slope.y, side.y).normalize();
    let y = z.cross(x).normalize();
    Mat4::from_cols(x.extend(0.0), y.extend(0.0), x.cross(y).extend(0.0), place.extend(1.0))
}

/// The matrix of a car body.
fn body(car: &Car) -> Mat4 {
    let mut slope = car.slope;
    if car.is_flying {
        slope.x += (car.climb * 0.03).clamp(-0.25, 0.25);
    }
    // The body leans to the outside of a turn.
    let lean = -car.steer * (car.speed() / 40.0).min(1.0) * 0.09;
    let shake = if car.held > 0.0 { (car.held * 50.0).sin() * 0.05 } else { 0.0 };
    basis(crate::effects::place(car) + Vec3::Y * 0.02, heading(car.angle + car.spin_angle() + car.drift() * 0.006 + shake), slope + vec2(0.0, lean))
}

/// Adds a car. The mark is 0 in the garage and 2 in a race. A part above 2 makes the car bright.
fn push_car(batches: &mut Batches, shapes: &HashMap<Shape, Range<u32>>, ride: &Ride, matrix: Mat4, steer: f32, distance: f32, mark: f32) {
    let paint = |matrix: Mat4| Instance { extra: Vec3::from(ride.accent_rgb()).extend(mark), ..Instance::new(matrix, ride.rgb(), ride.pattern as u8 as f32) };
    batches.push(shapes[&Shape::Car(ride.kind)].clone(), paint(matrix));
    if ride.topper != Topper::Nothing {
        let spin = if ride.topper == Topper::Propeller { distance * 1.5 } else { 0.0 };
        // Only the propeller turns, but its hat is round, so the complete hat can turn.
        batches.push(shapes[&Shape::Topper(ride.topper)].clone(), paint(matrix * Mat4::from_translation(shapes::roof(ride.kind)) * Mat4::from_rotation_y(spin)));
    }
    let wheels = shapes::wheels(ride.kind);
    for (x, radius, angle) in [(wheels.front, wheels.front_radius, steer), (wheels.rear, wheels.rear_radius, 0.0)] {
        for side in [-1.0, 1.0] {
            let place = Mat4::from_translation(vec3(x, radius, wheels.side * side)) * Mat4::from_rotation_y(-angle) * Mat4::from_rotation_z(-(distance / radius) % std::f32::consts::TAU);
            let wheel = Instance::new(matrix * place * Mat4::from_scale(Vec3::splat(radius)), [1.0; 3], 1.0);
            batches.push(shapes[&Shape::Wheel].clone(), Instance { extra: Vec3::ZERO.extend(if mark >= 2.0 { 2.0 } else { 0.0 }), ..wheel });
        }
    }
}

/// The color that multiplies a thing. Trees get small differences, and candy gets clear colors.
fn prop_tint(kind: PropKind, tint: f32, biome: Biome, colors: &Palette) -> Rgb {
    let shade = 0.86 + 0.24 * tint;
    match kind {
        PropKind::Stone | PropKind::Crater => colors.stone.map(|c| c * shade),
        PropKind::Gumdrop => [hex(0xFF7FB0), hex(0x7FD8FF), hex(0xFFD94A), hex(0x9BE27A), hex(0xC79BFF)][(tint * 4.99) as usize],
        PropKind::Lollipop | PropKind::Cane | PropKind::Cupcake => [1.0; 3],
        PropKind::Crystal if biome == Biome::Moon => [hex(0x8AF0FF), hex(0xC79BFF)][(tint * 1.99) as usize],
        PropKind::Crystal => hex(0xA9DCFF),
        PropKind::Tower => [hex(0xFF2E88), hex(0x35E0FF), hex(0xFFC83D), hex(0x9B5CFF), hex(0x3BFF9E)][(tint * 4.99) as usize],
        PropKind::House if biome == Biome::City => hex(0x8A86B8),
        PropKind::Pine if biome != Biome::Snow => hex(0x8FB08A),
        _ => [shade; 3],
    }
}

/// Makes all the shapes one time.
fn library(device: &Device) -> (Buffer, HashMap<Shape, Range<u32>>, HashMap<Shape, f32>) {
    let mut list: Vec<(Shape, Mesh)> = vec![
        (Shape::Wheel, shapes::wheel()),
        (Shape::Trap, shapes::trap()),
        (Shape::Balloon, shapes::ball(material::GLASS)),
        (Shape::Bubble, shapes::ball(material::BUBBLE)),
        (Shape::Shadow, shapes::sheet(material::SHADOW)),
        (Shape::Oil, shapes::sheet(material::OIL)),
        (Shape::Ice, shapes::sheet(material::ICE)),
        (Shape::Boost, shapes::sheet(material::BOOST)),
        (Shape::Mud, shapes::sheet(material::MUD)),
        (Shape::Puff, shapes::puff(material::PUFF)),
        (Shape::Spark, shapes::puff(material::SPARK)),
    ];
    list.extend(CarKind::ALL.map(|k| (Shape::Car(k), shapes::car(k))));
    list.extend(Topper::ALL.map(|t| (Shape::Topper(t), shapes::topper(t))));
    list.extend(PROPS.map(|p| (Shape::Prop(p), shapes::prop(p))));
    let (mut vertices, mut ranges, mut reaches) = (vec![], HashMap::new(), HashMap::new());
    for (shape, mesh) in list {
        let start = vertices.len() as u32;
        reaches.insert(shape, mesh.vertices.iter().map(|v| v.position.length()).fold(0.0, f32::max));
        vertices.extend(mesh.vertices);
        ranges.insert(shape, start..vertices.len() as u32);
    }
    let data: &[u8] = cast_slice(&vertices);
    let buffer = device.create_buffer(&BufferDescriptor { label: Some("shapes"), size: data.len() as u64, usage: BufferUsages::VERTEX, mapped_at_creation: true });
    buffer.get_mapped_range_mut(..).expect("The buffer is new.").copy_from_slice(data);
    buffer.unmap();
    (buffer, ranges, reaches)
}

/// Sorts the triangles of the land into square blocks, so a view can skip the blocks that it does not show.
fn blocks(vertices: &[Vertex]) -> (Vec<Vertex>, Vec<(Range<u32>, Ball)>) {
    const SIZE: f32 = 40.0;
    let mut groups: BTreeMap<(i32, i32), Vec<Vertex>> = BTreeMap::new();
    for triangle in vertices.chunks(3) {
        let center = triangle.iter().map(|v| v.position).sum::<Vec3>() / 3.0;
        groups.entry(((center.x / SIZE).floor() as i32, (center.z / SIZE).floor() as i32)).or_default().extend(triangle);
    }
    let (mut all, mut list) = (vec![], vec![]);
    for group in groups.into_values() {
        let place = |v: &Vertex| v.position;
        let (low, high) = group.iter().map(place).fold((Vec3::MAX, Vec3::MIN), |(low, high), p| (low.min(p), high.max(p)));
        let center = (low + high) / 2.0;
        let radius = group.iter().map(|v| place(v).distance(center)).fold(0.0, f32::max);
        let start = all.len() as u32;
        all.extend(group);
        list.push((start..all.len() as u32, Ball { center, radius }));
    }
    (all, list)
}

/// Makes the ground, the road, the start arch, and the water.
fn land_mesh(land: &Land, track: &Track, colors: &Palette) -> Mesh {
    const CELL: f32 = 3.2;
    let mut mesh = Mesh::default();
    let columns = ((land.high.x - land.low.x) / CELL) as usize;
    let rows = ((land.high.y - land.low.y) / CELL) as usize;
    let rim = land.biome.water().map_or(2.0, |w| w - 5.0);
    let points: Vec<(Vec3, f32)> = (0..(columns + 1) * (rows + 1))
        .map(|i| {
            let p = land.low + vec2((i % (columns + 1)) as f32, (i / (columns + 1)) as f32) * CELL;
            let edge = land.edge(p);
            // The land becomes flat at the end, so it meets the plane that goes to the horizon.
            let border = (p - land.low).min(land.high - p).min_element();
            let height = rim + (land.height(p, edge) - rim) * smoothstep(0.0, 45.0, border);
            // The ground is a little lower under the road, so it does not come through.
            (vec3(p.x, height - 0.12 * smoothstep(2.5, 0.0, edge), p.y), edge)
        })
        .collect();
    let color = |a: Vec3, b: Vec3, c: Vec3| {
        let center = (a + b + c) / 3.0;
        let steep = 1.0 - (b - a).cross(c - a).normalize_or(Vec3::Y).y.abs();
        let spot = ((center.x * 0.061).sin() + (center.z * 0.053 + center.x * 0.02).cos() + (center.x * 0.21 + center.z * 0.17).sin() * 0.5) * 0.25 + 0.5;
        let mut color = Vec3::from(colors.ground[0]).lerp(Vec3::from(colors.ground[1]), smoothstep(0.35, 0.65, spot));
        color = color.lerp(Vec3::from(colors.cliff), smoothstep(0.16, 0.34, steep));
        if let Some(water) = land.biome.water() {
            color = color.lerp(Vec3::from(colors.shore), smoothstep(water + 1.3, water + 0.4, center.y));
        }
        color.into()
    };
    for y in 0..rows {
        for x in 0..columns {
            let at = |x: usize, y: usize| points[y * (columns + 1) + x];
            let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1));
            for [p, q, r] in [[a.0, d.0, c.0], [a.0, c.0, b.0]] {
                mesh.tint(color(p, q, r), material::GROUND).triangle([p, q, r], [Vec2::ZERO; 3]);
            }
        }
    }
    // Four large squares go from the end of the land to the horizon.
    let (low, high, far) = (land.low, land.low + vec2(columns as f32, rows as f32) * CELL, 1500.0);
    mesh.tint(colors.ground[1], material::GROUND);
    for (from, to) in [
        (vec2(low.x - far, low.y - far), vec2(high.x + far, low.y)),
        (vec2(low.x - far, high.y), vec2(high.x + far, high.y + far)),
        (vec2(low.x - far, low.y), vec2(low.x, high.y)),
        (vec2(high.x, low.y), vec2(high.x + far, high.y)),
    ] {
        mesh.quad([vec3(from.x, rim, to.y), vec3(to.x, rim, to.y), vec3(to.x, rim, from.y), vec3(from.x, rim, from.y)]);
    }
    if let Some(water) = land.biome.water() {
        let (from, to) = (low - far, high + far);
        mesh.tint(colors.water, material::WATER).quad([vec3(from.x, water, to.y), vec3(to.x, water, to.y), vec3(to.x, water, from.y), vec3(from.x, water, from.y)]);
    }

    // The road has some strips from side to side, so it follows the ground.
    let half = track.half_width + 0.35;
    let sides: Vec<f32> = (0..=6).map(|i| half * (i as f32 / 3.0 - 1.0)).collect();
    let n = track.samples.len();
    mesh.tint([1.0; 3], material::ROAD);
    let point = |i: usize, side: f32| {
        let sample = &track.samples[i % n];
        let p = sample.position + sample.direction.perp() * side;
        (vec3(p.x, land.height(p, 0.0) + 0.05, p.y), vec2(side, i as f32 * track.step))
    };
    for i in 0..n {
        for pair in sides.windows(2) {
            let (a, b, c, d) = (point(i, pair[0]), point(i, pair[1]), point(i + 1, pair[1]), point(i + 1, pair[0]));
            mesh.triangle([a.0, b.0, c.0], [a.1, b.1, c.1]);
            mesh.triangle([a.0, c.0, d.0], [a.1, c.1, d.1]);
        }
    }

    let start = &track.samples[0];
    let matrix = basis(vec3(start.position.x, land.height(start.position, 0.0), start.position.y), start.direction, Vec2::ZERO);
    mesh.vertices.extend(shapes::arch(track.half_width).vertices.into_iter().map(|v| Vertex { position: matrix.transform_point3(v.position), normal: matrix.transform_vector3(v.normal), ..v }));
    mesh
}
