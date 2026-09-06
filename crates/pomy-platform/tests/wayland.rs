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

#[cfg(unix)]
#[test]
fn sway_capture_uses_real_ipc_and_reports_disconnects() {
    use pomy_platform::{DesktopEnvironment, WaylandSource};
    use std::{
        io::{Read, Write},
        os::unix::net::UnixListener,
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sway.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut connection, _) = listener.accept().unwrap();
        let mut request = [0; 14];
        connection.read_exact(&mut request).unwrap();
        assert_eq!(&request, b"i3-ipc\0\0\0\0\x04\0\0\0");
        let payload = br#"{"focused":true,"app_id":"Editor","name":"Pomy"}"#;
        let mut response = b"i3-ipc".to_vec();
        response.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        response.extend_from_slice(&4_u32.to_le_bytes());
        response.extend_from_slice(payload);
        connection.write_all(&response).unwrap();
    });
    let mut source = WaylandSource::new(DesktopEnvironment {
        wayland: true,
        display: None,
        hyprland_socket: None,
        sway_socket: Some(path),
    });
    assert_eq!(
        source.sample().unwrap(),
        Activity::App {
            name: "Editor".into(),
            title: Some("Pomy".into())
        }
    );
    server.join().unwrap();
    assert!(source.sample().is_err());
}
