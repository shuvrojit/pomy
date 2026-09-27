use pomy_core::{Activity, Preferences};

#[test]
fn tracking_consent_and_exclusions_remove_sensitive_metadata_before_storage() {
    let app = Activity::App {
        name: "Browser".into(),
        title: Some("Private document".into()),
    };
    let mut prefs = Preferences::default();
    assert!(matches!(prefs.protect(app.clone()), Activity::Unknown(_)));
    prefs.capture_activity = true;
    assert_eq!(
        prefs.protect(app.clone()),
        Activity::App {
            name: "Browser".into(),
            title: None
        }
    );
    prefs.capture_titles = true;
    prefs.excluded_apps.push("browser".into());
    assert_eq!(
        prefs.protect(app),
        Activity::Unknown("Excluded application".into())
    );
    prefs.idle_minutes = 0;
    assert!(prefs.validate().is_err());
}

#[test]
fn automatic_backup_settings_default_disabled_and_reject_invalid_enabled_config() {
    let mut preferences = Preferences::default();
    assert!(!preferences.auto_backup.enabled);
    assert!(preferences.auto_backup.directory.is_empty());
    assert_eq!(preferences.auto_backup.interval_minutes, 1_440);
    preferences.auto_backup.enabled = true;
    assert!(preferences.validate().is_err());
    preferences.auto_backup.directory = std::env::temp_dir()
        .join("pomy-backups")
        .to_string_lossy()
        .into_owned();
    assert!(preferences.validate().is_ok());
    preferences.auto_backup.interval_minutes = 0;
    assert!(preferences.validate().is_err());
    preferences.auto_backup.interval_minutes = 525_601;
    assert!(preferences.validate().is_err());
}

#[test]
fn older_preferences_json_loads_with_default_backup_settings() {
    let preferences: Preferences = serde_json::from_str(r#"{"idle_minutes":5}"#).unwrap();
    assert_eq!(preferences, Preferences::default());
}
