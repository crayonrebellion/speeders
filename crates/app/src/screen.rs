//! Opens the graphics device, and draws the race and the interface into one texture.

use crate::NAME;
use crate::renderer::{Renderer, picture_size};
use crate::session::Session;
use egui::{ClippedPrimitive, TextureId, TexturesDelta};
use egui_wgpu::{RendererOptions, ScreenDescriptor};
use image::RgbaImage;
use wgpu::*;

pub struct Screen {
    pub device: Device,
    pub queue: Queue,
    pub format: TextureFormat,
    pub world: Renderer,
    /// The picture of the garage for the interface.
    pub room: TextureId,
    ui: egui_wgpu::Renderer,
}

/// The shapes of the interface for one picture.
pub struct Interface {
    pub shapes: Vec<ClippedPrimitive>,
    pub textures: TexturesDelta,
    /// The number of pixels in one point.
    pub points: f32,
}

/// Finds the graphics devices of the computer. The best device is the first in the list.
pub fn adapters(instance: &Instance, surface: Option<&Surface<'_>>) -> Vec<Adapter> {
    let options = RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, compatible_surface: surface, ..Default::default() };
    let mut adapters: Vec<Adapter> = pollster::block_on(instance.request_adapter(&options)).into_iter().collect();
    let mut others = pollster::block_on(instance.enumerate_adapters(Backends::all()));
    others.retain(|a| surface.is_none_or(|s| a.is_surface_supported(s)));
    others.sort_by_key(|a| match a.get_info().device_type {
        DeviceType::DiscreteGpu => 0,
        DeviceType::IntegratedGpu => 1,
        DeviceType::VirtualGpu => 2,
        DeviceType::Other => 3,
        DeviceType::Cpu => 4,
    });
    adapters.extend(others);
    adapters
}

pub fn problem(adapter: &Adapter, problem: &str) -> String {
    let info = adapter.get_info();
    format!("{} with {}: {problem}", info.name, info.backend)
}

pub fn no_device(problems: &[String]) -> String {
    if problems.is_empty() { "The game did not find a graphics device.".into() } else { format!("No graphics device started.\n{}", problems.join("\n")) }
}

impl Screen {
    /// Starts a graphics device, and makes sure that it accepts all the programs of the game.
    pub fn open(adapter: &Adapter, format: TextureFormat) -> Result<Self, String> {
        let required_limits = Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let descriptor = DeviceDescriptor { label: Some(NAME), required_limits, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor)).map_err(|e| e.to_string())?;
        let (incorrect, internal) = (device.push_error_scope(ErrorFilter::Validation), device.push_error_scope(ErrorFilter::Internal));
        let (world, mut ui) = (Renderer::new(&device, &queue, format), egui_wgpu::Renderer::new(&device, format, RendererOptions::default()));
        let room = ui.register_native_texture(&device, &world.room, FilterMode::Linear);
        let problems = [pollster::block_on(internal.pop()), pollster::block_on(incorrect.pop())];
        problems.into_iter().flatten().next().map_or(Ok(Self { device, queue, format, world, room, ui }), |problem| Err(problem.to_string()))
    }

    /// Starts a graphics device without a window. The second value is the name of the device.
    pub fn without_window() -> Result<(Self, String), String> {
        let mut problems = vec![];
        for adapter in adapters(&Instance::default(), None) {
            match Self::open(&adapter, TextureFormat::Rgba8Unorm) {
                Ok(screen) => return Ok((screen, problem(&adapter, "ready"))),
                Err(text) => problems.push(problem(&adapter, &text)),
            }
        }
        Err(no_device(&problems))
    }

    pub fn draw(&mut self, session: &Session, mut interface: Interface, view: &TextureView, size: (u32, u32)) {
        for (id, changes) in interface.textures.set.iter().flat_map(|(id, list)| list.iter().map(move |c| (id, c))) {
            self.ui.update_texture(&self.device, &self.queue, *id, changes);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let small = picture_size(size);
        self.world.prepare(&self.device, &self.queue, &mut encoder, &session.scene(small), small, size);
        self.world.draw(&self.device, &mut encoder, view);
        let screen = ScreenDescriptor { size_in_pixels: [size.0, size.1], pixels_per_point: interface.points };
        let mut commands = self.ui.update_buffers(&self.device, &self.queue, &mut encoder, &interface.shapes, &screen);
        {
            let ops = Operations { load: LoadOp::Load, store: StoreOp::Store };
            let color = RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops };
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor { label: Some("interface"), color_attachments: &[Some(color)], ..Default::default() }).forget_lifetime();
            self.ui.render(&mut pass, &interface.shapes, &screen);
        }
        commands.push(encoder.finish());
        self.queue.submit(commands);
        for id in &interface.textures.free {
            self.ui.free_texture(id);
        }
        interface.textures.clear();
    }

    /// Draws one picture into a new texture, and waits until it is ready.
    pub fn render(&mut self, session: &Session, interface: Interface, (width, height): (u32, u32)) -> Result<Texture, String> {
        let size = Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        self.draw(session, interface, &texture.create_view(&Default::default()), (width, height));
        self.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        Ok(texture)
    }

    /// Draws one picture and copies it from the graphics device. The tests use it.
    pub fn capture(&mut self, session: &Session, interface: Interface, (width, height): (u32, u32)) -> Result<RgbaImage, String> {
        let texture = self.render(session, interface, (width, height))?;
        let row = (width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&BufferDescriptor { label: None, size: row as u64 * height as u64, usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), TexelCopyBufferInfo { buffer: &buffer, layout }, texture.size());
        self.queue.submit([encoder.finish()]);
        buffer.map_async(MapMode::Read, .., |_| {});
        self.device.poll(PollType::wait_indefinitely()).map_err(|e| e.to_string())?;
        let data = buffer.get_mapped_range(..).map_err(|e| e.to_string())?;
        let mut bytes: Vec<u8> = data.chunks(row as usize).flat_map(|line| &line[..width as usize * 4]).copied().collect();
        bytes.chunks_mut(4).for_each(|pixel| pixel[3] = 255);
        RgbaImage::from_raw(width, height, bytes).ok_or_else(|| "The picture has an incorrect size.".into())
    }
}
