use crate::{Activity, DistractionRule};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoBackupSettings {
    pub enabled: bool,
    pub directory: String,
    pub interval_minutes: u32,
}

impl Default for AutoBackupSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            directory: String::new(),
            interval_minutes: 1_440,
        }
    }
}

impl AutoBackupSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=525_600).contains(&self.interval_minutes) {
            return Err("Backup interval must be 1–525600 minutes".into());
        }
        if self.enabled
            && (self.directory.trim().is_empty()
                || !std::path::Path::new(&self.directory).is_absolute())
        {
            return Err("Automatic backup folder must be an absolute path".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub capture_activity: bool,
    pub capture_titles: bool,
    pub idle_minutes: u32,
    pub excluded_apps: Vec<String>,
    pub distraction_rules: Vec<DistractionRule>,
    pub theme: Theme,
    pub reduce_motion: bool,
    pub notifications: bool,
    pub sound: bool,
    pub close_to_tray: bool,
    pub launch_at_login: bool,
    pub global_shortcut: Option<String>,
    #[serde(default)]
    pub auto_backup: AutoBackupSettings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            capture_activity: false,
            capture_titles: false,
            idle_minutes: 5,
            excluded_apps: Vec::new(),
            distraction_rules: Vec::new(),
            theme: Theme::System,
            reduce_motion: false,
            notifications: true,
            sound: true,
            close_to_tray: true,
            launch_at_login: false,
            global_shortcut: None,
            auto_backup: AutoBackupSettings::default(),
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=60).contains(&self.idle_minutes) {
            return Err("Idle threshold must be 1–60 minutes".into());
        }
        self.auto_backup.validate()?;
        for rule in &self.distraction_rules {
            rule.validate()?;
        }
        Ok(())
    }
    pub fn protect(&self, activity: Activity) -> Activity {
        if !self.capture_activity {
            return Activity::default();
        }
        match activity {
            Activity::App { name, title } => {
                if self
                    .excluded_apps
                    .iter()
                    .any(|app| app.trim().eq_ignore_ascii_case(&name))
                {
                    return Activity::Unknown("Excluded application".into());
                }
                Activity::App {
                    name,
                    title: if self.capture_titles { title } else { None },
                }
            }
            other => other,
        }
    }
}
