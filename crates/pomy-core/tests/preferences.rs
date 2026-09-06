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
