#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use pomy::{Command, DesktopAction, DesktopControls, Runtime, UiState};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let mut directory = None;
    let mut smoke = None;
    let mut diagnostics = false;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--help" | "-h") => {
                println!(
                    "Pomy — a private desktop focus timer\n\nUsage: pomy [--data-dir PATH] [--diagnostics]\n\n  --data-dir PATH       Store records in this directory\n  --diagnostics         Print desktop capabilities without recording activity\n  --smoke-seconds N     Close this instance after N seconds (UI validation)\n  --help               Show this help"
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
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join("pomy.lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock)
        .map_err(|_| "Pomy is already using this data directory. Open it from the system tray.")?;
    let database = directory.join("pomy.db");
    let options = eframe::NativeOptions {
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
    };
    eframe::run_native(
        "Pomy",
        options,
        Box::new(move |context| {
            let repaint = context.egui_ctx.clone();
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || repaint.request_repaint());
            let runtime = Runtime::start(database, Some(wake.clone()))?;
            let desktop = DesktopControls::new(wake, directory.clone());
            Ok(Box::new(DesktopApp {
                runtime,
                view: UiState::default(),
                error: None,
                stop_at: smoke.map(|s| Instant::now() + Duration::from_secs(s)),
                closing: false,
                desktop,
                hidden: false,
                quit: false,
            }))
        }),
    )?;
    drop(lock);
    Ok(())
}

struct DesktopApp {
    runtime: Runtime,
    view: UiState,
    error: Option<String>,
    stop_at: Option<Instant>,
    closing: bool,
    desktop: DesktopControls,
    hidden: bool,
    quit: bool,
}

impl eframe::App for DesktopApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let snapshot = self.runtime.snapshot();
        self.desktop.update(&snapshot);
        for action in self.desktop.poll() {
            if let Some(command) = action.command() {
                if let Err(error) = self.runtime.send(command) {
                    self.error = Some(error);
                }
            }
            match action {
                DesktopAction::Show | DesktopAction::Settings => {
                    if matches!(action, DesktopAction::Settings) {
                        self.view.open_settings();
                    }
                    self.reveal(ctx);
                }
                DesktopAction::TrayLost if self.hidden => self.reveal(ctx),
                DesktopAction::Quit => {
                    self.quit = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }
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
        if self.stop_at.is_some_and(|at| Instant::now() >= at) {
            self.stop_at = None;
            self.quit = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !self.closing && ctx.input(|i| i.viewport().close_requested()) {
            if !self.quit && status.can_hide_window(&snapshot.state.preferences) {
                self.hidden = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                match self.runtime.request(Command::Pause) {
                    Ok(_) => self.closing = true,
                    Err(error) => {
                        self.error = Some(error);
                        self.reveal(ctx);
                        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                    }
                }
            }
        }
        ctx.request_repaint_after(Duration::from_secs(1));
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        for command in self.view.show(ui, &self.runtime.snapshot()) {
            if let Err(error) = self.runtime.send(command) {
                self.error = Some(error);
            }
        }
    }
}

impl DesktopApp {
    fn reveal(&mut self, ctx: &egui::Context) {
        self.hidden = false;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}
