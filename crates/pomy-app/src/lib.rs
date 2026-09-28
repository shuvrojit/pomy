mod engine;
mod usage;
pub use engine::{AutoBackupStatus, Command, Engine, Snapshot};
mod auto_backup;
mod ui;
pub use ui::UiState;
mod runtime;
pub use runtime::Runtime;
mod alerts;
mod data;
pub use alerts::{AlertStatus, CompletionAlert};
mod desktop;
#[cfg(target_os = "linux")]
pub use desktop::install_login_entry;
pub use desktop::portal_shortcut_trigger;
pub use desktop::{DesktopAction, DesktopControls, DesktopStatus, icon_rgba, tray_icon_rgba};
