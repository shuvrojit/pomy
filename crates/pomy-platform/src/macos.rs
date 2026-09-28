use crate::{Capabilities, Capability, DesktopSource};
use objc2_app_kit::NSWorkspace;
use pomy_core::Activity;
use std::{ffi::c_void, ptr};

type Cf = *const c_void;
const UTF8: u32 = 0x0800_0100;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: Cf) -> u8;
    static kAXTrustedCheckOptionPrompt: Cf;
    fn AXUIElementCreateApplication(pid: i32) -> Cf;
    fn AXUIElementCopyAttributeValue(element: Cf, attribute: Cf, value: *mut Cf) -> i32;
    fn AXUIElementSetMessagingTimeout(element: Cf, timeout_seconds: f32) -> i32;
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    fn CGSessionCopyCurrentDictionary() -> Cf;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Cf);
    fn CFGetTypeID(value: Cf) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(value: Cf) -> u8;
    fn CFStringCreateWithBytes(
        allocator: Cf,
        bytes: *const u8,
        length: isize,
        encoding: u32,
        external: u8,
    ) -> Cf;
    fn CFStringGetLength(value: Cf) -> isize;
    fn CFStringGetMaximumSizeForEncoding(length: isize, encoding: u32) -> isize;
    fn CFStringGetCString(value: Cf, buffer: *mut i8, size: isize, encoding: u32) -> u8;
    fn CFDictionaryGetValue(dictionary: Cf, key: Cf) -> Cf;
    fn CFDictionaryCreate(
        allocator: Cf,
        keys: *const Cf,
        values: *const Cf,
        count: isize,
        key_callbacks: Cf,
        value_callbacks: Cf,
    ) -> Cf;
    static kCFBooleanTrue: Cf;
}

struct OwnedCf(Cf);
impl Drop for OwnedCf {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CFRelease(self.0);
            }
        }
    }
}

fn cf_string(value: &str) -> OwnedCf {
    OwnedCf(unsafe {
        CFStringCreateWithBytes(ptr::null(), value.as_ptr(), value.len() as isize, UTF8, 0)
    })
}

fn attribute(element: Cf, name: &str) -> Option<OwnedCf> {
    let name = cf_string(name);
    let mut value = ptr::null();
    if element.is_null() || name.0.is_null() {
        return None;
    }
    if unsafe { AXUIElementCopyAttributeValue(element, name.0, &mut value) } == 0
        && !value.is_null()
    {
        Some(OwnedCf(value))
    } else {
        None
    }
}

fn text(value: Cf) -> Option<String> {
    unsafe {
        if value.is_null() || CFGetTypeID(value) != CFStringGetTypeID() {
            return None;
        }
        let length = CFStringGetMaximumSizeForEncoding(CFStringGetLength(value), UTF8) + 1;
        if !(1..=1_048_576).contains(&length) {
            return None;
        }
        let mut buffer = vec![0_u8; length as usize];
        if CFStringGetCString(value, buffer.as_mut_ptr().cast(), length, UTF8) == 0 {
            return None;
        }
        let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
        String::from_utf8(buffer[..end].to_vec())
            .ok()
            .filter(|s| !s.is_empty())
    }
}

pub fn request_accessibility_permission() -> bool {
    unsafe {
        let key = kAXTrustedCheckOptionPrompt;
        let value = kCFBooleanTrue;
        let options = OwnedCf(CFDictionaryCreate(
            ptr::null(),
            &key,
            &value,
            1,
            ptr::null(),
            ptr::null(),
        ));
        !options.0.is_null() && AXIsProcessTrustedWithOptions(options.0) != 0
    }
}

pub struct NativeSource;
impl Default for NativeSource {
    fn default() -> Self {
        Self::new()
    }
}
impl NativeSource {
    pub fn new() -> Self {
        Self
    }
}

impl DesktopSource for NativeSource {
    fn foreground(&mut self, include_titles: bool) -> Result<Activity, String> {
        objc2::rc::autoreleasepool(|_| {
            let Some(app) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
                return Ok(Activity::Unknown("No focused application".into()));
            };
            let name = app
                .localizedName()
                .or_else(|| app.bundleIdentifier())
                .map(|s| s.to_string())
                .unwrap_or_else(|| "Unknown application".into());
            let title = if include_titles && unsafe { AXIsProcessTrusted() } != 0 {
                let element =
                    OwnedCf(unsafe { AXUIElementCreateApplication(app.processIdentifier()) });
                if !element.0.is_null() {
                    unsafe {
                        AXUIElementSetMessagingTimeout(element.0, 0.5);
                    }
                }
                attribute(element.0, "AXFocusedWindow")
                    .and_then(|window| attribute(window.0, "AXTitle"))
                    .and_then(|title| text(title.0))
            } else {
                None
            };
            Ok(Activity::App { name, title })
        })
    }
    fn idle_ms(&mut self) -> Option<u64> {
        let seconds = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
        (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1_000.0) as u64)
    }
    fn locked(&mut self) -> Option<bool> {
        // This dictionary hint is not a stable Apple API; the UI reports it as limited.
        let session = OwnedCf(unsafe { CGSessionCopyCurrentDictionary() });
        if session.0.is_null() {
            return None;
        }
        let key = cf_string("CGSSessionScreenIsLocked");
        let value = unsafe { CFDictionaryGetValue(session.0, key.0) };
        if value.is_null() {
            return Some(false);
        }
        unsafe {
            (CFGetTypeID(value) == CFBooleanGetTypeID()).then(|| CFBooleanGetValue(value) != 0)
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            foreground: Capability::Available,
            titles: if unsafe { AXIsProcessTrusted() } != 0 {
                Capability::Available
            } else {
                Capability::PermissionRequired(
                    "Enable Pomy in System Settings → Privacy & Security → Accessibility".into(),
                )
            },
            idle: Capability::Available,
            lock: Capability::Limited(
                "System screen-lock hint; verify on your macOS release".into(),
            ),
            sleep: Capability::Limited("System clocks detect missed sleep".into()),
        }
    }
}
