use crate::{Capabilities, Capability, DesktopSource};
use pomy_core::Activity;
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{RemoteDesktop::*, SystemInformation::GetTickCount, Threading::*},
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::*,
        },
    },
    core::PWSTR,
};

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
        // All buffers are owned here, and process handles are closed before returning.
        unsafe {
            let window = GetForegroundWindow();
            if window.0.is_null() {
                return Ok(Activity::Unknown("No focused application".into()));
            }
            let mut pid = 0;
            GetWindowThreadProcessId(window, Some(&mut pid));
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
                .map_err(|_| "Foreground process is unavailable")?;
            let mut path = vec![0_u16; 32768];
            let mut length = path.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &mut length,
            );
            let _ = CloseHandle(process);
            result.map_err(|_| "Foreground application identity is unavailable")?;
            let path = String::from_utf16_lossy(&path[..length as usize]);
            let name = std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Unknown application".into());
            let title = if include_titles {
                let size = GetWindowTextLengthW(window).clamp(0, 32767) as usize + 1;
                let mut text = vec![0_u16; size];
                let count = GetWindowTextW(window, &mut text).max(0) as usize;
                (count > 0).then(|| String::from_utf16_lossy(&text[..count]))
            } else {
                None
            };
            Ok(Activity::App { name, title })
        }
    }
    fn idle_ms(&mut self) -> Option<u64> {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        // Both counters wrap at 32 bits; wrapping subtraction follows the Win32 contract.
        unsafe {
            GetLastInputInfo(&mut info)
                .as_bool()
                .then(|| u64::from(GetTickCount().wrapping_sub(info.dwTime)))
        }
    }
    fn locked(&mut self) -> Option<bool> {
        unsafe {
            let mut buffer = PWSTR::null();
            let mut size = 0;
            WTSQuerySessionInformationW(
                None,
                WTS_CURRENT_SESSION,
                WTSSessionInfoEx,
                &mut buffer,
                &mut size,
            )
            .ok()?;
            let result = if size as usize >= std::mem::size_of::<WTSINFOEXW>() && !buffer.is_null()
            {
                let info = &*buffer.as_ptr().cast::<WTSINFOEXW>();
                if info.Level == 1 {
                    Some(info.Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32)
                } else {
                    None
                }
            } else {
                None
            };
            WTSFreeMemory(buffer.as_ptr().cast());
            result
        }
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            foreground: Capability::Available,
            titles: Capability::Available,
            idle: Capability::Available,
            lock: Capability::Available,
            sleep: Capability::Limited("System clocks detect missed sleep".into()),
        }
    }
}
