use super::*;
use std::path::{Path, PathBuf};

pub(super) fn worker(
    directory: PathBuf,
    status: SharedStatus,
    action: ActionSink,
) -> mpsc::Sender<bool> {
    let (sender, receiver) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("pomy-login-settings".into())
        .spawn(move || {
            while let Ok(enabled) = receiver.recv() {
                let result = configure(&directory, enabled);
                if let Ok(mut state) = status.lock() {
                    state.autostart = match result {
                        Ok(()) if enabled => Capability::Available,
                        Ok(()) => Capability::Unavailable("Disabled".into()),
                        Err(error) => Capability::Error(error),
                    };
                }
                action(DesktopAction::StatusChanged);
            }
        });
    sender
}

fn configure(directory: &Path, enabled: bool) -> Result<(), String> {
    let executable = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| std::env::current_exe().ok())
        .ok_or("Cannot locate the Pomy executable")?;
    #[cfg(target_os = "linux")]
    {
        let config =
            directories::BaseDirs::new().ok_or("Cannot locate the configuration directory")?;
        install_login_entry(config.config_dir(), &executable, directory, enabled)
    }
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        let mut builder = auto_launch::AutoLaunchBuilder::new();
        builder
            .set_app_name("Pomy")
            .set_app_path(
                executable
                    .to_str()
                    .ok_or("Executable path is not valid Unicode")?,
            )
            .set_args(&[
                "--data-dir",
                directory.to_str().ok_or("Data path is not valid Unicode")?,
            ]);
        #[cfg(target_os = "windows")]
        builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
        #[cfg(target_os = "macos")]
        builder.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
        let launcher = builder.build().map_err(|e| e.to_string())?;
        if enabled {
            launcher.enable()
        } else if launcher.is_enabled().map_err(|e| e.to_string())? {
            launcher.disable()
        } else {
            Ok(())
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
pub fn install_login_entry(
    config: &Path,
    executable: &Path,
    data: &Path,
    enabled: bool,
) -> Result<(), String> {
    use std::io::Write;
    let path = config.join("autostart/org.pomy.Pomy.desktop");
    if !enabled {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        };
    }
    let executable = executable
        .to_str()
        .ok_or("Executable path is not valid Unicode")?;
    let data = data.to_str().ok_or("Data path is not valid Unicode")?;
    let command = [executable, "--data-dir", data]
        .map(desktop_argument)
        .join(" ");
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Pomy\nComment=Private focus timer\nExec={command}\nTerminal=false\nStartupNotify=false\n"
    );
    let parent = path.parent().unwrap();
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn desktop_argument(value: &str) -> String {
    let argument = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('`', "\\`")
        .replace('$', "\\$")
        .replace('%', "%%");
    format!(
        "\"{}\"",
        argument
            .replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}
