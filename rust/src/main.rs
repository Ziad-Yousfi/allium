#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod draw;
mod markdown;
mod platform;
mod raster;
mod selftest;
mod sidebar;
mod settings;
mod theme;

use app::App;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

/// Pendant une réponse, 25 images par seconde suffisent.
const STREAM_FRAME: Duration = Duration::from_millis(40);

struct View {
    window: Rc<Window>,
    input: egui_winit::State,
    surface: platform::Surface,
}

struct Shell {
    ctx: egui::Context,
    app: App,
    raster: raster::Raster,
    view: Option<View>,
    minimized: bool,
    /// Image demandée par nous : sinon c'est Windows qui réclame tout le contenu.
    asked: bool,
    next: Option<Instant>,
    last: Instant,
    /// Après le démarrage, on rend une fois la mémoire qui n'a servi qu'à l'initialisation.
    settle: Option<Instant>,
}

impl Shell {
    fn ask(&mut self) {
        if let Some(view) = &self.view
            && !self.minimized
        {
            self.asked = true;
            view.window.request_redraw();
        }
    }

    fn schedule(&mut self, at: Instant) {
        self.next = Some(self.next.map_or(at, |next| next.min(at)));
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let mut attributes = Window::default_attributes()
            .with_title("Allium")
            .with_theme(Some(winit::window::Theme::Dark))
            .with_min_inner_size(LogicalSize::new(900.0, 600.0))
            .with_visible(false);
        let mut size = LogicalSize::new(1180.0_f64, 780.0_f64);
        let monitor = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next());
        if let Some(monitor) = monitor {
            let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
            size.width = size.width.min(screen.width * 0.95).max(900.0);
            size.height = size.height.min(screen.height * 0.88).max(600.0);
            let pixels = size.to_physical::<i32>(monitor.scale_factor());
            let (origin, full) = (monitor.position(), monitor.size());
            attributes = attributes.with_position(PhysicalPosition::new(
                origin.x + (full.width as i32 - pixels.width).max(0) / 2,
                origin.y + (full.height as i32 - pixels.height).max(0) / 2,
            ));
        }
        attributes = attributes.with_inner_size(size);
        #[cfg(windows)]
        {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            let icon = |size: u32| winit::window::Icon::from_resource(1, Some((size, size).into())).ok();
            attributes = attributes.with_window_icon(icon(32)).with_taskbar_icon(icon(48));
        }
        let window = Rc::new(event_loop.create_window(attributes).map_err(|err| err.to_string())?);
        let input = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            &window,
            Some(window.scale_factor() as f32),
            Some(winit::window::Theme::Dark),
            Some(1024), // largeur de l'atlas des caractères
        );
        let surface = platform::Surface::new(&window)?;
        self.view = Some(View { window: window.clone(), input, surface });
        self.paint(event_loop);
        window.set_visible(true);
        self.raster.invalidate();
        self.ask();
        Ok(())
    }

    fn paint(&mut self, event_loop: &ActiveEventLoop) {
        let Some(view) = &mut self.view else { return };
        let size = view.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.next = None;
        self.last = Instant::now();

        let input = view.input.take_egui_input(&view.window);
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.ui(ui));
        view.input.handle_platform_output(&view.window, output.platform_output);

        self.raster.update(&output.textures_delta);
        let shapes = self.ctx.tessellate(output.shapes, output.pixels_per_point);
        let (width, height) = (size.width as usize, size.height as usize);
        let mut frame = view.surface.begin(width, height);
        self.raster.paint(&shapes, output.pixels_per_point, (width, height), theme::BG, |top, rows, pixels| {
            frame.rows(top, rows, pixels);
        });
        frame.end();
        self.raster.free(&output.textures_delta);
        output.textures_delta.clear();

        if let Some(viewport) = output.viewport_output.get(&egui::ViewportId::ROOT)
            && let Some(at) = self.last.checked_add(viewport.repaint_delay)
            && viewport.repaint_delay < Duration::from_secs(3600)
        {
            self.schedule(at.max(self.last + Duration::from_millis(16)));
        }
        if self.app.quit {
            event_loop.exit();
        }
    }
}

impl ApplicationHandler<()> for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_none()
            && let Err(err) = self.open(event_loop)
        {
            platform::fatal(&format!("Impossible de démarrer l'interface.\n\n{err}"));
            event_loop.exit();
        }
    }

    /// Un thread réseau a envoyé quelque chose.
    fn user_event(&mut self, event_loop: &ActiveEventLoop, (): ()) {
        self.app.pump();
        if self.app.quit {
            event_loop.exit();
        }
        self.schedule(self.last + STREAM_FRAME);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(view) = &mut self.view else { return };
        match &event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
                return;
            }
            WindowEvent::RedrawRequested => {
                if !std::mem::take(&mut self.asked) {
                    self.raster.invalidate();
                }
                self.paint(event_loop);
                return;
            }
            WindowEvent::Resized(size) => {
                let minimized = size.width == 0 || size.height == 0;
                self.raster.invalidate();
                if minimized && !self.minimized {
                    self.next = None;
                    platform::trim_memory();
                }
                self.minimized = minimized;
            }
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Focused(_) | WindowEvent::Occluded(_) => {
                self.raster.invalidate();
            }
            _ => {}
        }
        if view.input.on_window_event(&view.window, &event).repaint {
            self.ask();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.settle.is_some_and(|at| at <= now) {
            self.settle = None;
            platform::trim_memory();
        }
        if self.minimized {
            self.next = None;
        }
        if self.next.is_some_and(|at| at <= now) {
            self.next = None;
            self.ask();
        }
        let wake = self.next.into_iter().chain(self.settle).min();
        event_loop.set_control_flow(wake.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

fn run() -> Result<(), String> {
    allium_core::store::ensure_folders().map_err(|err| format!("Dossier de données inaccessible : {err}"))?;
    let db = allium_core::db::Db::open(&allium_core::store::db_path())
        .map_err(|err| format!("Historique illisible : {err}"))?;

    let event_loop = EventLoop::<()>::with_user_event().build().map_err(|err| err.to_string())?;
    let proxy: EventLoopProxy<()> = event_loop.create_proxy();
    let ctx = egui::Context::default();
    if !theme::install(&ctx) {
        return Err("Aucune police Windows trouvée.".into());
    }
    let app = App::new(db, &ctx, Arc::new(move || _ = proxy.send_event(())));
    let now = Instant::now();
    let mut shell = Shell {
        ctx,
        app,
        raster: Default::default(),
        view: None,
        minimized: false,
        asked: false,
        next: None,
        last: now,
        settle: Some(now + Duration::from_secs(4)),
    };
    event_loop.run_app(&mut shell).map_err(|err| err.to_string())
}

fn main() {
    if std::env::args().any(|arg| arg == "--selftest") {
        std::process::exit(selftest::run());
    }
    if let Err(err) = run() {
        platform::fatal(&err);
        std::process::exit(1);
    }
}
