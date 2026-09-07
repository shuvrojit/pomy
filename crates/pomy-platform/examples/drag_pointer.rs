//! Send a real click or drag only to test-wayland.sh's disposable compositor.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::{
        thread::sleep,
        time::{Duration, Instant},
    };
    use wayland_client::{
        Connection, globals::registry_queue_init, protocol::wl_pointer::ButtonState,
    };
    use wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1;

    let runtime = std::env::var("XDG_RUNTIME_DIR")?;
    if !runtime.starts_with("/tmp/pomy-wayland.")
        || std::env::var("POMY_PRIVATE_POINTER").as_deref() != Ok("1")
    {
        return Err("Run only through the private Pomy native validation script".into());
    }
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 5 {
        return Err("Usage: drag_pointer <from-x> <from-y> <to-x> <to-y> <preview.png>".into());
    }
    let coords: Vec<u32> = args[..4]
        .iter()
        .map(|v| v.parse())
        .collect::<Result<_, _>>()?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<PointerState>(&connection)?;
    let qh = queue.handle();
    let manager: ZwlrVirtualPointerManagerV1 = globals.bind(&qh, 1..=2, ())?;
    let pointer = manager.create_virtual_pointer(None, &qh, ());
    let mut state = PointerState;
    queue.roundtrip(&mut state)?;
    sleep(Duration::from_millis(500));
    let clock = Instant::now();
    let time = || clock.elapsed().as_millis() as u32;
    pointer.motion_absolute(time(), coords[0], coords[1], 1280, 900);
    pointer.frame();
    queue.roundtrip(&mut state)?;
    sleep(Duration::from_millis(500));
    pointer.button(time(), 272, ButtonState::Pressed); // Linux BTN_LEFT
    pointer.frame();
    queue.roundtrip(&mut state)?;
    if coords[0] == coords[2] && coords[1] == coords[3] {
        sleep(Duration::from_millis(60));
        pointer.button(time(), 272, ButtonState::Released);
        pointer.frame();
        queue.roundtrip(&mut state)?;
        sleep(Duration::from_millis(700));
        if !std::process::Command::new("grim")
            .arg(&args[4])
            .status()?
            .success()
        {
            return Err("Could not capture the click preview".into());
        }
        pointer.destroy();
        manager.destroy();
        connection.flush()?;
        return Ok(());
    }
    sleep(Duration::from_millis(300));
    for step in 1..=15 {
        let x = (coords[0] as i64 + (coords[2] as i64 - coords[0] as i64) * step / 15) as u32;
        let y = (coords[1] as i64 + (coords[3] as i64 - coords[1] as i64) * step / 15) as u32;
        pointer.motion_absolute(time(), x, y, 1280, 900);
        pointer.frame();
        queue.roundtrip(&mut state)?;
        sleep(Duration::from_millis(60));
    }
    sleep(Duration::from_millis(700));
    if !std::process::Command::new("grim")
        .arg(&args[4])
        .status()?
        .success()
    {
        return Err("Could not capture the drag preview".into());
    }
    pointer.button(time(), 272, ButtonState::Released);
    pointer.frame();
    queue.roundtrip(&mut state)?;
    sleep(Duration::from_millis(700));
    pointer.destroy();
    manager.destroy();
    connection.flush()?;
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {}

#[cfg(target_os = "linux")]
struct PointerState;

#[cfg(target_os = "linux")]
impl
    wayland_client::Dispatch<
        wayland_client::protocol::wl_registry::WlRegistry,
        wayland_client::globals::GlobalListContents,
    > for PointerState
{
    fn event(
        _: &mut Self,
        _: &wayland_client::protocol::wl_registry::WlRegistry,
        _: wayland_client::protocol::wl_registry::Event,
        _: &wayland_client::globals::GlobalListContents,
        _: &wayland_client::Connection,
        _: &wayland_client::QueueHandle<Self>,
    ) {
    }
}

#[cfg(target_os = "linux")]
wayland_client::delegate_noop!(PointerState: ignore wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_manager_v1::ZwlrVirtualPointerManagerV1);
#[cfg(target_os = "linux")]
wayland_client::delegate_noop!(PointerState: ignore wayland_protocols_wlr::virtual_pointer::v1::client::zwlr_virtual_pointer_v1::ZwlrVirtualPointerV1);
