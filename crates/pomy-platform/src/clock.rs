use pomy_core::Stamp;

pub fn stamp() -> Stamp {
    let unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0);
    Stamp {
        monotonic_ms: continuous_ms(),
        unix_ms,
    }
}

#[cfg(target_os = "linux")]
fn continuous_ms() -> u64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // CLOCK_BOOTTIME includes suspend, unlike std::time::Instant on Linux.
    let result = unsafe { libc::clock_gettime(libc::CLOCK_BOOTTIME, &mut time) };
    if result == 0 {
        time.tv_sec as u64 * 1_000 + time.tv_nsec as u64 / 1_000_000
    } else {
        fallback_ms()
    }
}

#[cfg(target_os = "windows")]
fn continuous_ms() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryInterruptTime(interrupt_time: *mut u64);
    }
    let mut time = 0;
    // The Win32 interrupt clock includes time spent asleep; units are 100 ns.
    unsafe {
        QueryInterruptTime(&mut time);
    }
    time / 10_000
}

#[cfg(target_os = "macos")]
fn continuous_ms() -> u64 {
    #[repr(C)]
    struct Timebase {
        numerator: u32,
        denominator: u32,
    }
    unsafe extern "C" {
        fn mach_continuous_time() -> u64;
        fn mach_timebase_info(info: *mut Timebase) -> i32;
    }
    let mut base = Timebase {
        numerator: 0,
        denominator: 0,
    };
    // mach_continuous_time includes sleep. Convert platform ticks without overflow.
    unsafe {
        if mach_timebase_info(&mut base) == 0 && base.denominator != 0 {
            (u128::from(mach_continuous_time()) * u128::from(base.numerator)
                / u128::from(base.denominator)
                / 1_000_000) as u64
        } else {
            fallback_ms()
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn fallback_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
