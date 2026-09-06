#![cfg(target_os = "linux")]
use pomy_platform::{Capability, DesktopSource, NativeSource};
use std::time::{Duration, Instant};

#[test]
#[ignore = "Run scripts/test-wayland.sh inside its own headless compositor"]
fn native_wayland_idle_is_available_independently_of_application_capture() {
    let mut source = NativeSource::new();
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        if source.idle_ms().is_some_and(|ms| ms >= 1_000) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Native Wayland idle detection did not respond"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(source.capabilities().idle, Capability::Available);
}
