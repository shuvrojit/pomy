use pomy_core::Activity;
use pomy_platform::{parse_hyprland, parse_sway};

#[test]
fn native_wayland_responses_identify_focused_applications_including_floating_windows() {
    assert_eq!(
        parse_hyprland(r#"{"class":"Editor","title":"Pomy — Rust","pid":42}"#).unwrap(),
        Activity::App {
            name: "Editor".into(),
            title: Some("Pomy — Rust".into())
        }
    );
    let sway = r#"{"focused":false,"nodes":[],"floating_nodes":[{"focused":true,"app_id":null,"window_properties":{"class":"Browser"},"name":"Docs","nodes":[],"floating_nodes":[]}]}"#;
    assert_eq!(
        parse_sway(sway).unwrap(),
        Activity::App {
            name: "Browser".into(),
            title: Some("Docs".into())
        }
    );
    assert!(matches!(
        parse_hyprland("{}").unwrap(),
        Activity::Unknown(_)
    ));
    assert!(parse_sway("invalid").is_err());
}

#[test]
fn an_unknown_wayland_desktop_never_silently_uses_xwayland() {
    use pomy_platform::{Backend, DesktopEnvironment};
    let mut environment = DesktopEnvironment {
        wayland: true,
        display: Some(":0".into()),
        hyprland_socket: None,
        sway_socket: None,
    };
    assert_eq!(environment.backend(), Backend::Unavailable);
    environment.sway_socket = Some("/tmp/sway-ipc.sock".into());
    assert_eq!(environment.backend(), Backend::Sway);
    environment.wayland = false;
    environment.sway_socket = None;
    assert_eq!(environment.backend(), Backend::X11);
}
