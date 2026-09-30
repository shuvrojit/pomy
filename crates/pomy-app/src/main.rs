#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod instance;

use eframe::egui;
use instance::Instance;
use pomy::{Command, DesktopAction, DesktopControls, Runtime, UiState};
use std::{
    cell::RefCell,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let mut directory = None;
    let mut smoke = None;
    let mut diagnostics = false;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--version" | "-V") => {
                println!("pomy {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some("--help" | "-h") => {
                println!(
                    "Pomy — a private desktop focus timer\n\nUsage: pomy [--data-dir PATH] [--diagnostics]\n\n  --data-dir PATH       Store records in this directory\n  --diagnostics         Print desktop capabilities without recording activity\n  --smoke-seconds N     Close this instance after N seconds (UI validation)\n  --help, -h            Show this help\n  --version, -V         Show the application version"
                );
                return Ok(());
            }
            Some("--data-dir") => {
                directory = Some(PathBuf::from(
                    arguments.next().ok_or("--data-dir needs a path")?,
                ))
            }
            Some("--diagnostics") => diagnostics = true,
            Some("--smoke-seconds") => {
                smoke = Some(
                    arguments
                        .next()
                        .ok_or("--smoke-seconds needs a duration")?
                        .to_string_lossy()
                        .parse::<u64>()?,
                )
            }
            _ => return Err(format!("Unknown argument: {}", argument.to_string_lossy()).into()),
        }
    }
    if diagnostics {
        let mut monitor = pomy_platform::Monitor::new(pomy_platform::NativeSource::new());
        let sample = monitor.poll(&pomy_core::Preferences::default());
        println!(
            "Pomy desktop capabilities (activity recording off)\n{:#?}",
            sample.capabilities
        );
        return Ok(());
    }
    let directory = directory
        .or_else(|| {
            directories::ProjectDirs::from("org", "pomy", "Pomy")
                .map(|p| p.data_local_dir().to_path_buf())
        })
        .ok_or("Cannot locate the application data directory; use --data-dir")?;
    std::fs::create_dir_all(&directory)?;
    let Some(instance) = Instance::acquire(&directory)? else {
        return Ok(());
    };
    let session: Rc<RefCell<Option<DesktopApp>>> = Rc::new(RefCell::new(None));
    let context: Arc<Mutex<Option<egui::Context>>> = Arc::new(Mutex::new(None));
    let (sender, receiver) = mpsc::sync_channel(1);
    let repaint = context.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        if let Some(context) = repaint.lock().unwrap().as_ref() {
            context.request_repaint();
        }
        let _ = sender.try_send(());
    });
    let instance = Rc::new(instance);
    let stop_at = smoke.map(|s| Instant::now() + Duration::from_secs(s));
    loop {
        let shared = session.clone();
        let window_context = context.clone();
        let wake = wake.clone();
        let directory = directory.clone();
        let instance = instance.clone();
        eframe::run_native(
            "Pomy",
            window_options(),
            Box::new(move |creation| {
                *window_context.lock().unwrap() = Some(creation.egui_ctx.clone());
                let mut session = shared.borrow_mut();
                if session.is_none() {
                    let runtime = Runtime::start(directory.join("pomy.db"), Some(wake.clone()))?;
                    let desktop = DesktopControls::new(wake, directory);
                    *session = Some(DesktopApp {
                        runtime,
                        view: UiState::default(),
                        error: None,
                        stop_at,
                        closing: false,
                        desktop,
                        quit: false,
                        window_request: None,
                        hidden: false,
                        instance,
                    });
                }
                let app = session.as_mut().unwrap();
                app.closing = false;
                app.window_request = None;
                app.hidden = false;
                drop(session);
                Ok(Box::new(WindowApp { session: shared }))
            }),
        )?;
        // Linux cannot hide a Wayland window. Keep the session and tray alive while
        // dropping only the window, then create a new window when requested.
        *context.lock().unwrap() = None;
        loop {
            let mut session = session.borrow_mut();
            let Some(app) = session.as_mut() else {
                return Ok(());
            };
            if app.quit {
                return Ok(());
            }
            app.poll();
            if app.quit {
                return Ok(());
            }
            if matches!(app.window_request, Some(WindowRequest::Show)) {
                break;
            }
            drop(session);
            let _ = receiver.recv_timeout(Duration::from_secs(1));
        }
    }
}

fn window_options() -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 780.0])
            .with_min_inner_size([760.0, 560.0])
            .with_icon(egui::IconData {
                rgba: pomy::icon_rgba(64),
                width: 64,
                height: 64,
            })
            .with_app_id("org.pomy.Pomy"),
        ..Default::default()
    }
}

#[derive(Clone, Copy)]
enum WindowRequest {
    Show,
    Hide,
}

struct DesktopApp {
    runtime: Runtime,
    view: UiState,
    error: Option<String>,
    stop_at: Option<Instant>,
    closing: bool,
    desktop: DesktopControls,
    quit: bool,
    window_request: Option<WindowRequest>,
    hidden: bool,
    instance: Rc<Instance>,
}

struct WindowApp {
    session: Rc<RefCell<Option<DesktopApp>>>,
}

impl eframe::App for WindowApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.session.borrow_mut().as_mut().unwrap().logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.session.borrow_mut().as_mut().unwrap().ui(ui);
    }
}

impl DesktopApp {
    fn poll(&mut self) {
        for command in self.view.save_pending_logs(&self.runtime.snapshot()) {
            if let Err(error) = self.runtime.send(command) {
                self.error = Some(error);
            }
        }
        self.desktop.update(&self.runtime.snapshot());
        for action in self.desktop.poll() {
            if let Some(command) = action.command()
                && let Err(error) = self.runtime.send(command)
            {
                self.error = Some(error);
            }
            match action {
                DesktopAction::Show | DesktopAction::Settings => {
                    if matches!(action, DesktopAction::Settings) {
                        self.view.open_settings();
                    }
                    self.request_window(WindowRequest::Show);
                }
                DesktopAction::QuickNote => {
                    self.view.open_quick_note();
                    self.request_window(WindowRequest::Show);
                }
                DesktopAction::ToggleWindow => self.request_window(if self.hidden {
                    WindowRequest::Show
                } else {
                    WindowRequest::Hide
                }),
                DesktopAction::Quit => self.request_quit(),
                _ => {}
            }
        }
        match self.instance.take_show_request() {
            Ok(true) => self.request_window(WindowRequest::Show),
            Ok(false) => {}
            Err(error) => self.error = Some(format!("Cannot receive launcher requests: {error}")),
        }
        if self.stop_at.is_some_and(|at| Instant::now() >= at) {
            self.stop_at = None;
            self.request_quit();
        }
    }

    fn request_window(&mut self, request: WindowRequest) {
        // Track the requested state immediately, so queued clicks toggle in order.
        self.hidden = matches!(request, WindowRequest::Hide);
        self.window_request = Some(request);
    }

    fn request_quit(&mut self) {
        let saved = (|| {
            // A synchronous request also waits for earlier queued log saves.
            let mut snapshot = self.runtime.request(Command::Pause)?;
            loop {
                let commands = self.view.save_pending_logs(&snapshot);
                if commands.is_empty() {
                    return Ok::<(), String>(());
                }
                for command in commands {
                    snapshot = self.runtime.request(command)?;
                }
            }
        })();
        match saved {
            Ok(_) => self.quit = true,
            Err(error) => {
                self.error = Some(error);
                self.request_window(WindowRequest::Show);
            }
        }
    }

    fn logic(&mut self, ctx: &egui::Context) {
        self.poll();
        if ctx.input_mut(|input| {
            input.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::Q,
            ))
        }) {
            self.request_quit();
        }
        if self.quit {
            self.closing = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if let Some(request) = self.window_request.take() {
            // Recreating also brings an already-open Wayland window forward;
            // the platform does not implement the Focus viewport command.
            #[cfg(target_os = "linux")]
            {
                self.closing = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                // A Show request recreates the window immediately; Hide waits
                // in the background for another tray or launcher request.
                if matches!(request, WindowRequest::Show) {
                    self.window_request = Some(request);
                }
            }
            #[cfg(not(target_os = "linux"))]
            {
                let show = matches!(request, WindowRequest::Show);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(show));
                if show {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        let snapshot = self.runtime.snapshot();
        let status = self.desktop.status();
        self.view.desktop_status = vec![
            ("Tray".into(), status.tray.to_string()),
            ("Global shortcut".into(), status.shortcut.to_string()),
            ("Launch at login".into(), status.autostart.to_string()),
        ];
        let alerts = self.runtime.alert_status();
        for (name, result) in [
            ("Last notification", alerts.notification),
            ("Last completion sound", alerts.sound),
        ] {
            if let Some(result) = result {
                self.view.desktop_status.push((
                    name.into(),
                    result
                        .map(|_| "Delivered".into())
                        .unwrap_or_else(|e| format!("Unavailable: {e}")),
                ));
            }
        }
        if !self.closing && ctx.input(|i| i.viewport().close_requested()) {
            if status.can_hide_window(&snapshot.state.preferences) {
                self.hidden = true;
                #[cfg(target_os = "linux")]
                {
                    self.closing = true;
                }
                #[cfg(not(target_os = "linux"))]
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                }
            } else {
                self.request_quit();
                if self.quit {
                    self.closing = true;
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        for command in self.view.show(ui, &self.runtime.snapshot()) {
            if let Err(error) = self.runtime.send(command) {
                self.error = Some(error);
            }
        }
        if self.view.take_quit_request() {
            self.request_quit();
            ui.ctx().request_repaint();
        }
    }
}
