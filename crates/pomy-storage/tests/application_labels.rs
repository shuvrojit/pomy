use pomy_core::{AppState, ApplicationLabels};
use pomy_storage::Store;

#[test]
fn label_import_validates_before_replacing_data_and_accepts_older_backups() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("pomy.db")).unwrap();
    let mut state = AppState::default();
    state.boards.add_board("Keep my work").unwrap();
    state.application_labels.insert(
        "Editor".into(),
        ApplicationLabels::new("Work", vec!["Rust".into()]).unwrap(),
    );
    store.commit(&state, &[]).unwrap();
    let valid: serde_json::Value = serde_json::from_str(&store.export_json().unwrap()).unwrap();
    for labels in [
        serde_json::json!({"Editor": {"class": "x".repeat(81), "tags": []}}),
        serde_json::json!({"Editor": {"class": null, "tags": ["Rust", "rust"]}}),
        serde_json::json!({"Editor": {"class": null, "tags": ["one,two"]}}),
        serde_json::json!({" ": {"class": "Work", "tags": []}}),
    ] {
        let mut bad = valid.clone();
        bad["state"]["application_labels"] = labels;
        assert!(store.restore_json(&bad.to_string()).is_err());
        assert_eq!(
            store.load().unwrap().application_labels,
            state.application_labels
        );
        assert_eq!(store.load().unwrap().boards.boards[0].name, "Keep my work");
    }
    let mut legacy = valid;
    legacy["state"]
        .as_object_mut()
        .unwrap()
        .remove("application_labels");
    store.restore_json(&legacy.to_string()).unwrap();
    assert!(store.load().unwrap().application_labels.is_empty());
    assert_eq!(store.load().unwrap().boards.boards[0].name, "Keep my work");
}
