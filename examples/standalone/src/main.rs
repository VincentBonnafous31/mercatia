mod pointer;
#[path = "../../validation_view.rs"]
mod validation_view;

use mercatia_core::{camera::Viewport, globe::Globe};
use mercatia_wgpu::renderer::{OUTPUT_FORMAT, RenderMode, Renderer};
use pointer::Pointer;
use std::{path::PathBuf, sync::Arc};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};
type AnyError = Box<dyn std::error::Error + Send + Sync>;
use validation_view::Orbit;
const CONTROL_VIEWS: [(f64, f64, f64); 3] = [
    (6.0, 45.0, 30_000.0),
    (180.0, 10.0, 80_000.0),
    (0.0, 89.9, 500_000.0),
];
struct View {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
    blitter: wgpu::util::TextureBlitter,
    globe: Globe,
    pointer: Pointer,
    click: Option<[f64; 2]>,
    tilt: bool,
    frames: u64,
    trace_picks: bool,
}
impl View {
    fn new(
        event_loop: &ActiveEventLoop,
        data: &std::path::Path,
        cache: &std::path::Path,
        focus: Option<(f64, f64, f64)>,
        orbit: Option<&Orbit>,
        trace_picks: bool,
        mode: RenderMode,
    ) -> Result<Self, AnyError> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("Mercatia — globe autonome")
                    .with_inner_size(winit::dpi::PhysicalSize::new(1280, 720)),
            )?,
        );
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        println!("Adapter: {:?}", adapter.get_info());
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("unsupported surface")?;
        // Use unorm so the offscreen and egui paths present the same encoded colours.
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .iter()
            .find(|f| !f.is_srgb())
        {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let mut globe = Globe::open(data, cache, Viewport::new(config.width, config.height)?)?;
        if let Some((longitude, latitude, distance)) = focus {
            globe.focus(longitude, latitude, distance)?;
        }
        if let Some(orbit) = orbit {
            orbit.apply(&mut globe)?;
        }
        let mut renderer = Renderer::new(
            &device,
            &queue,
            [config.width, config.height],
            OUTPUT_FORMAT,
            256 * 1024 * 1024,
        )?;
        renderer.configure_render_mode(&mut globe, mode)?;
        let blitter = wgpu::util::TextureBlitter::new(&device, config.format);
        Ok(Self {
            window,
            surface,
            config,
            renderer,
            blitter,
            globe,
            pointer: Pointer::default(),
            click: None,
            tilt: false,
            frames: 0,
            trace_picks,
        })
    }
    fn resize(&mut self, width: u32, height: u32) -> Result<(), AnyError> {
        if width == 0 || height == 0 {
            return Ok(());
        }
        self.renderer
            .resize(&self.renderer.device().clone(), [width, height])?;
        self.globe.camera.resize(Viewport::new(width, height)?)?;
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(self.renderer.device(), &self.config);
        Ok(())
    }
    fn draw(&mut self) -> Result<(), AnyError> {
        if self.window.inner_size().width == 0 || self.window.inner_size().height == 0 {
            return Ok(());
        }
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(self.renderer.device(), &self.config);
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("surface validation failure".into());
            }
        };
        let (ready, visible) = self.globe.update()?;
        for tile in ready {
            if let Err(error) = self
                .renderer
                .upload(tile.key.clone(), &tile.mesh, &tile.imagery)
            {
                self.globe.reject(&tile.key);
                return Err(error.into());
            }
        }
        let before = (self.globe.scene.hovered(), self.globe.scene.selected());
        if let Some(pixel) = self.pointer.position {
            self.globe.point(pixel, false)?;
        } else {
            self.globe.scene.hover(None)?;
        }
        if let Some(pixel) = self.click.take() {
            let result = self.globe.point(pixel, true)?;
            if self.trace_picks {
                validation_view::trace_pick(pixel, &self.globe.camera, &result);
            }
        }
        let after = (self.globe.scene.hovered(), self.globe.scene.selected());
        if before != after {
            self.window.set_title(&format!(
                "Mercatia — Survol {:?} · Sélection {:?}",
                after.0.map(|id| id.0),
                after.1.map(|id| id.0),
            ));
        }
        self.renderer
            .render_globe(&mut self.globe, &visible, 16 * 1024 * 1024)?;
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self
            .renderer
            .device()
            .create_command_encoder(&Default::default());
        self.blitter.copy(
            self.renderer.device(),
            &mut encoder,
            self.renderer.output(),
            &view,
        );
        self.renderer.queue().submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.renderer.queue().present(frame);
        self.frames += 1;
        Ok(())
    }
}
struct App {
    data: PathBuf,
    cache: PathBuf,
    focus: Option<(f64, f64, f64)>,
    orbit: Option<Orbit>,
    trace_picks: bool,
    mode: RenderMode,
    view: Option<View>,
    error: Option<String>,
    limit: Option<u64>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_none() {
            match View::new(
                event_loop,
                &self.data,
                &self.cache,
                self.focus,
                self.orbit.as_ref(),
                self.trace_picks,
                self.mode,
            ) {
                Ok(view) => {
                    view.window.request_redraw();
                    self.view = Some(view);
                }
                Err(e) => {
                    self.error = Some(e.to_string());
                    event_loop.exit();
                }
            }
        }
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_mut() else {
            return;
        };
        let result: Result<(), AnyError> = (|| {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::Resized(size) => view.resize(size.width, size.height)?,
                WindowEvent::RedrawRequested => {
                    view.draw()?;
                    if self.limit.is_some_and(|n| view.frames >= n) {
                        event_loop.exit();
                    } else {
                        view.window.request_redraw();
                    }
                }
                WindowEvent::MouseInput { state, button, .. } => {
                    if button == MouseButton::Left {
                        if state == ElementState::Pressed {
                            view.pointer.primary_pressed();
                        } else {
                            view.click = view.pointer.primary_released();
                        }
                    }
                    if button == MouseButton::Right {
                        view.tilt = state == ElementState::Pressed;
                    }
                }
                WindowEvent::CursorMoved { position, .. } => {
                    let current = [position.x, position.y];
                    let previous = view.pointer.position;
                    if let Some(start) = view.pointer.moved(current) {
                        let dx = current[0] - start[0];
                        let dy = current[1] - start[1];
                        let speed = (view.globe.camera.distance() / 16_000_000.0)
                            .clamp(0.00001, 1.0)
                            * 0.25;
                        view.globe
                            .camera
                            .navigate(-dx * speed, dy * speed, 1.0, 0.0)?;
                    }
                    if view.tilt
                        && let Some(previous) = previous
                    {
                        view.globe.camera.navigate(
                            0.0,
                            0.0,
                            1.0,
                            (current[1] - previous[1]) * 0.2,
                        )?;
                    }
                }
                WindowEvent::CursorLeft { .. } | WindowEvent::Focused(false) => {
                    view.pointer.cancel();
                    view.click = None;
                    view.tilt = false;
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => f64::from(y) * 60.0,
                        MouseScrollDelta::PixelDelta(p) => p.y,
                    };
                    view.globe
                        .camera
                        .navigate(0.0, 0.0, (-scroll * 0.002).exp(), 0.0)?;
                }
                WindowEvent::KeyboardInput { event, .. }
                    if event.state == ElementState::Pressed =>
                {
                    match event.logical_key {
                        Key::Character(c) if c.eq_ignore_ascii_case("r") => view.globe.reset()?,
                        Key::Character(c) if matches!(c.as_str(), "1" | "2" | "3") => {
                            let (longitude, latitude, distance) =
                                CONTROL_VIEWS[usize::from(c.as_bytes()[0] - b'1')];
                            view.globe.focus(longitude, latitude, distance)?;
                        }
                        Key::Named(NamedKey::Escape) => event_loop.exit(),
                        _ => {}
                    }
                }
                _ => {}
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.error = Some(error.to_string());
            event_loop.exit();
        }
    }
}
fn run() -> Result<(), AnyError> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") {
        println!(
            "mercatia-standalone --data PATH --cache PATH [--frames N] [--focus region|dateline|pole]"
        );
        println!("Click to select, drag to rotate, right drag to tilt, wheel to zoom.");
        println!("1: regional controls, 2: antimeridian, 3: pole, R: reset, Esc: close.");
        println!("Validation options: --orbit LON,LAT,DISTANCE,HEADING,TILT --trace-picks");
        println!("Object render mode: --render-mode s5|geometry|textures|hybrid");
        return Ok(());
    }
    let value = |name: &str| {
        args.windows(2)
            .find(|a| a[0] == name)
            .map(|a| a[1].clone())
            .ok_or_else(|| format!("missing {name}"))
    };
    let data = value("--data")?.into();
    let cache = value("--cache")?.into();
    let limit = args
        .windows(2)
        .find(|a| a[0] == "--frames")
        .map(|a| a[1].parse())
        .transpose()?;
    let focus = if args.iter().any(|a| a == "--focus") {
        let index = match value("--focus")?.as_str() {
            "region" => 0,
            "dateline" => 1,
            "pole" => 2,
            _ => return Err("unknown focus; expected region, dateline or pole".into()),
        };
        Some(CONTROL_VIEWS[index])
    } else {
        None
    };
    let mut app = App {
        data,
        cache,
        focus,
        orbit: args
            .iter()
            .any(|a| a == "--orbit")
            .then(|| -> Result<_, AnyError> { Ok(Orbit::parse(&value("--orbit")?)?) })
            .transpose()?,
        trace_picks: args.iter().any(|a| a == "--trace-picks"),
        mode: args
            .iter()
            .any(|a| a == "--render-mode")
            .then(|| value("--render-mode"))
            .transpose()?
            .map(|mode| mode.parse())
            .transpose()?
            .unwrap_or_default(),
        view: None,
        error: None,
        limit,
    };
    EventLoop::new()?.run_app(&mut app)?;
    if let Some(error) = app.error {
        return Err(error.into());
    }
    Ok(())
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
