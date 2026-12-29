//! The window of the game and the keyboard.

use crate::screen::{self, Interface, Screen};
use crate::session::Session;
use crate::settings::{Key, Place};
use crate::ui::{self, Wish};
use crate::update::Step;
use crate::NAME;
use egui::ViewportId;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wgpu::{CurrentSurfaceTexture, Instance, PresentMode, Surface, SurfaceConfiguration, TextureFormat};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Fullscreen, Icon, Window, WindowAttributes, WindowId};

/// The time between two tests of a window that nobody can see.
const HIDDEN_TIME: Duration = Duration::from_millis(100);

struct View {
    window: Arc<Window>,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    screen: Screen,
    input: egui_winit::State,
}

pub struct App {
    session: Session,
    ctx: egui::Context,
    view: Option<View>,
    modifiers: ModifiersState,
    last_picture: Instant,
    /// The system did not give a picture the last time, for example because the window is not visible.
    is_hidden: bool,
    /// The time when the window last asked for a picture.
    last_try: Instant,
    problem: Option<String>,
    pub starts_full_screen: bool,
}

/// The picture for the task bar of Windows and Linux. A Mac uses the icon of the app.
fn icon() -> Option<Icon> {
    let picture = image::load_from_memory(include_bytes!("../assets/window.png")).ok()?.into_rgba8();
    let (width, height) = picture.dimensions();
    Icon::from_rgba(picture.into_raw(), width, height).ok()
}

/// Selects the size and the place of the window. The window must be visible on one of the present screens.
fn attributes(event_loop: &ActiveEventLoop, place: Option<Place>) -> WindowAttributes {
    let attributes = Window::default_attributes().with_title(NAME).with_min_inner_size(LogicalSize::new(960.0, 640.0)).with_window_icon(icon());
    let (width, height) = place.map_or((1440.0, 960.0), |p| p.size);
    let screens: Vec<_> = event_loop.available_monitors().collect();
    let corner = place.and_then(|p| p.corner).filter(|(x, y)| {
        screens.iter().any(|s| {
            let (start, size) = (s.position(), s.size());
            (start.x - 100..start.x + size.width as i32 - 200).contains(x) && (start.y..start.y + size.height as i32 - 100).contains(y)
        })
    });
    let screen = event_loop.primary_monitor().or(screens.first().cloned());
    let Some((area, factor)) = screen.map(|s| (s.size().to_logical::<f64>(s.scale_factor()), s.scale_factor())) else {
        return attributes.with_inner_size(LogicalSize::new(width, height));
    };
    let (width, height) = if corner.is_some() { (width, height) } else { (width.min(area.width * 0.94), height.min(area.height * 0.86)) };
    let attributes = attributes.with_inner_size(LogicalSize::new(width, height));
    match corner {
        Some((x, y)) => attributes.with_position(PhysicalPosition::new(x, y)),
        None if factor > 0.0 => attributes.with_position(LogicalPosition::new((area.width - width) / 2.0, (area.height - height) / 2.6)),
        None => attributes,
    }
}

fn open_view(event_loop: &ActiveEventLoop, ctx: &egui::Context, place: Option<Place>) -> Result<View, String> {
    let attributes = attributes(event_loop, place);
    // The picture also uses the area of the clear title bar.
    #[cfg(target_os = "macos")]
    let attributes = {
        use winit::platform::macos::WindowAttributesExtMacOS;
        attributes.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true)
    };
    // The game does not use dropped files. On Windows, this function can stop the start of the game.
    #[cfg(windows)]
    let attributes = winit::platform::windows::WindowAttributesExtWindows::with_drag_and_drop(attributes, false);
    let window = Arc::new(event_loop.create_window(attributes).map_err(|e| e.to_string())?);
    let instance = Instance::default();
    let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
    let size = window.inner_size();
    let (mut found, mut problems) = (None, vec![]);
    for adapter in screen::adapters(&instance, Some(&surface)) {
        let Some(mut config) = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)) else { continue };
        // The shaders and the interface make the final colors, so the format must not change them.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.iter().find(|f| matches!(f, TextureFormat::Bgra8Unorm | TextureFormat::Rgba8Unorm)) {
            config.format = *format;
        }
        config.present_mode = PresentMode::AutoVsync;
        match Screen::open(&adapter, config.format) {
            Ok(screen) => {
                found = Some((screen, config));
                break;
            }
            Err(problem) => problems.push(screen::problem(&adapter, &problem)),
        }
    }
    let (screen, config) = found.ok_or_else(|| screen::no_device(&problems))?;
    surface.configure(&screen.device, &config);
    let limit = screen.device.limits().max_texture_dimension_2d as usize;
    let input = egui_winit::State::new(ctx.clone(), ViewportId::ROOT, &window, Some(window.scale_factor() as f32), None, Some(limit));
    Ok(View { window, surface, config, screen, input })
}

impl App {
    pub fn new(session: Session) -> Self {
        let ctx = egui::Context::default();
        ui::prepare(&ctx);
        Self {
            session,
            ctx,
            view: None,
            modifiers: ModifiersState::empty(),
            last_picture: Instant::now(),
            is_hidden: false,
            last_try: Instant::now(),
            problem: None,
            starts_full_screen: false,
        }
    }

    /// Opens the window, and returns when the player closes it.
    pub fn run(mut self) -> Result<(), String> {
        let mut builder = EventLoop::builder();
        #[cfg(target_os = "macos")]
        winit::platform::macos::EventLoopBuilderExtMacOS::with_default_menu(&mut builder, false);
        let event_loop = builder.build().map_err(|e| e.to_string())?;
        #[cfg(target_os = "macos")]
        crate::mac::prepare();
        event_loop.run_app(&mut self).map_err(|e| e.to_string())?;
        self.problem.map_or(Ok(()), Err)
    }

    fn quit(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        {
            let _ = event_loop;
            crate::mac::quit();
        }
        #[cfg(not(target_os = "macos"))]
        event_loop.exit();
    }

    fn change_full_screen(&self) {
        if let Some(view) = &self.view {
            let is_full = view.window.fullscreen().is_some();
            view.window.set_fullscreen((!is_full).then_some(Fullscreen::Borderless(None)));
        }
    }

    /// Keeps the size and the place of the window for the next start. A full-screen window does not change them.
    fn remember_place(&mut self) {
        let Some(view) = self.view.as_ref().filter(|v| v.window.fullscreen().is_none() && !v.window.is_maximized() && v.window.is_minimized() != Some(true)) else { return };
        let size = view.window.inner_size().to_logical::<f64>(view.window.scale_factor());
        if size.width >= 1.0 && size.height >= 1.0 {
            let corner = view.window.outer_position().ok().map(|p| (p.x, p.y));
            self.session.settings.window = Some(Place { size: (size.width.round(), size.height.round()), corner });
        }
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_os = "macos")]
        if crate::mac::stops_drawing() {
            return self.session.shut_down();
        }
        let Some(view) = &mut self.view else { return };
        let texture = match view.surface.get_current_texture() {
            CurrentSurfaceTexture::Success(texture) => texture,
            CurrentSurfaceTexture::Suboptimal(texture) => {
                drop(texture);
                return view.surface.configure(&view.screen.device, &view.config);
            }
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                view.surface.configure(&view.screen.device, &view.config);
                self.is_hidden = true;
                return;
            }
            _ => {
                self.is_hidden = true;
                return;
            }
        };
        self.is_hidden = false;
        let dt = self.last_picture.elapsed().as_secs_f32().min(0.1);
        self.last_picture = Instant::now();
        self.session.advance(dt);

        let input = view.input.take_egui_input(&view.window);
        let (output, wish) = ui::run(&self.ctx, input, &mut self.session, view.screen.room);
        let points = output.pixels_per_point;
        let interface = Interface { shapes: self.ctx.tessellate(output.shapes, points), textures: output.textures_delta, points };
        let target = texture.texture.create_view(&Default::default());
        view.screen.draw(&self.session, interface, &target, (view.config.width, view.config.height));
        view.window.pre_present_notify();
        view.screen.queue.present(texture);
        view.input.handle_platform_output(&view.window, output.platform_output);
        match wish {
            Some(Wish::FullScreen) => self.change_full_screen(),
            Some(Wish::Quit) => self.quit(event_loop),
            None => {}
        }
    }

    /// Gives a key to the game. Returns true when the game used it.
    fn key(&mut self, event: &KeyEvent) -> bool {
        let PhysicalKey::Code(code) = event.physical_key else { return false };
        if event.state == ElementState::Released {
            self.session.key_up(code);
            return false;
        }
        if code == KeyCode::F11 {
            if !event.repeat {
                self.change_full_screen();
            }
            return true;
        }
        // The shortcuts of the system stay with the system.
        if self.modifiers.super_key() {
            return false;
        }
        self.session.key_down(Key::new(code, &event.logical_key), event.repeat)
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        match open_view(event_loop, &self.ctx, self.session.settings.window) {
            Ok(view) => {
                self.view = Some(view);
                if self.starts_full_screen {
                    self.change_full_screen();
                }
            }
            Err(problem) => {
                self.problem = Some(problem);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match &event {
            WindowEvent::CloseRequested => return self.quit(event_loop),
            WindowEvent::RedrawRequested => return self.draw(event_loop),
            WindowEvent::Resized(size) => {
                if let Some(view) = self.view.as_mut().filter(|_| size.width > 0 && size.height > 0) {
                    (view.config.width, view.config.height) = (size.width, size.height);
                    view.surface.configure(&view.screen.device, &view.config);
                }
                self.remember_place();
            }
            WindowEvent::Moved(_) => self.remember_place(),
            WindowEvent::Focused(false) => self.session.window_lost_focus(),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                // The system repeats the keys that are down when the window becomes active. The game ignores these events.
                if (*is_synthetic && event.state == ElementState::Pressed) || self.key(event) {
                    return;
                }
            }
            _ => {}
        }
        if let Some(view) = &mut self.view {
            let _ = view.input.on_window_event(&view.window, &event);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // This is not in the interface, because a hidden window does not draw the interface.
        if self.session.updates.step() == Step::Installed {
            self.session.updates.start_again();
            self.session.updates.close();
            return self.quit(event_loop);
        }
        let Some(view) = &self.view else { return };
        if self.is_hidden {
            // Without this pause, a hidden window uses a complete processor core.
            let next = self.last_try + HIDDEN_TIME;
            if Instant::now() < next {
                return event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            }
        }
        self.last_try = Instant::now();
        view.window.request_redraw();
        event_loop.set_control_flow(ControlFlow::Poll);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.session.shut_down();
    }
}
