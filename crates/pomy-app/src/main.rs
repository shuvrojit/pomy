#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use eframe::egui;
use pomy::{Command, Runtime, UiState};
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
            .with_app_id("org.pomy.Pomy"),
        ..Default::default()
    };
    eframe::run_native(
        "Pomy",
        options,
        Box::new(move |context| {
            let repaint = context.egui_ctx.clone();
            let runtime =
                Runtime::start(database, Some(Arc::new(move || repaint.request_repaint())))?;
            Ok(Box::new(DesktopApp {
                runtime,
                view: UiState::default(),
                error: None,
                stop_at: smoke.map(|s| Instant::now() + Duration::from_secs(s)),
                closing: false,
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
}

impl eframe::App for DesktopApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.stop_at.is_some_and(|at| Instant::now() >= at) {
            self.stop_at = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !self.closing && ctx.input(|i| i.viewport().close_requested()) {
            match self.runtime.request(Command::Pause) {
                Ok(_) => self.closing = true,
                Err(error) => {
                    self.error = Some(error);
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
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
