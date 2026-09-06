use pomy_core::{Activity, Preferences};
use pomy_platform::{Capabilities, DesktopSource, Monitor};

struct NoConsent;
impl DesktopSource for NoConsent {
    fn foreground(&mut self, _: bool) -> Result<Activity, String> {
        panic!("Foreground APIs must not be called without consent")
    }
    fn idle_ms(&mut self) -> Option<u64> {
        Some(400_000)
    }
    fn locked(&mut self) -> Option<bool> {
        Some(false)
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
}

#[test]
fn disabled_capture_does_not_touch_foreground_apis() {
    let mut monitor = Monitor::new(NoConsent);
    let snapshot = monitor.poll(&Preferences::default());
    assert!(matches!(snapshot.activity, Activity::Unknown(_)));
    assert_eq!(snapshot.locked, Some(false));
}

#[test]
fn native_capability_probes_work_without_enabling_capture() {
    use pomy_platform::{NativeSource, stamp};
    let before = stamp();
    let mut monitor = Monitor::new(NativeSource::new());
    let snapshot = monitor.poll(&Preferences::default());
    assert!(matches!(snapshot.activity, Activity::Unknown(_)));
    assert!(stamp().monotonic_ms >= before.monotonic_ms);
}
