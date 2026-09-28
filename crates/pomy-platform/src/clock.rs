use pomy_core::Stamp;

pub fn stamp() -> Stamp {
    let before = native_ms(false).unwrap_or_else(fallback_ms);
    let continuous_ms = native_ms(true);
    let awake_ms = native_ms(false).unwrap_or_else(fallback_ms);
    // If this thread was stalled between reads, discard the comparison rather
    // than mistake sampling skew for sleep. Awake time still counts correctly.
    let continuous_ms = awake_ms
        .checked_sub(before)
        .filter(|span| *span <= 50)
        .and(continuous_ms);
    let unix_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(0);
    Stamp {
        monotonic_ms: awake_ms,
        unix_ms,
        continuous_ms,
    }
}

#[cfg(target_os = "linux")]
fn native_ms(include_suspend: bool) -> Option<u64> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // Compare clocks that include/exclude suspend, without using adjustable wall time.
    // https://man7.org/linux/man-pages/man2/clock_gettime.2.html
    let clock = if include_suspend {
        libc::CLOCK_BOOTTIME
    } else {
        libc::CLOCK_MONOTONIC
    };
    let result = unsafe { libc::clock_gettime(clock, &mut time) };
    if result == 0 {
        Some(time.tv_sec as u64 * 1_000 + time.tv_nsec as u64 / 1_000_000)
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn native_ms(include_suspend: bool) -> Option<u64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryUnbiasedInterruptTime(interrupt_time: *mut u64) -> i32;
        fn QueryInterruptTime(interrupt_time: *mut u64);
    }
    let mut time = 0;
    // Unbiased interrupt time excludes sleep/hibernation; units are 100 ns.
    // https://learn.microsoft.com/windows/win32/api/realtimeapiset/nf-realtimeapiset-queryunbiasedinterrupttime
    if include_suspend {
        unsafe {
            QueryInterruptTime(&mut time);
        }
        Some(time / 10_000)
    } else if unsafe { QueryUnbiasedInterruptTime(&mut time) } != 0 {
        Some(time / 10_000)
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn native_ms(include_suspend: bool) -> Option<u64> {
    #[repr(C)]
    struct Timebase {
        numerator: u32,
        denominator: u32,
    }
    unsafe extern "C" {
        fn mach_absolute_time() -> u64;
        fn mach_continuous_time() -> u64;
        fn mach_timebase_info(info: *mut Timebase) -> i32;
    }
    let mut base = Timebase {
        numerator: 0,
        denominator: 0,
    };
    // mach_absolute_time excludes sleep. Convert platform ticks without overflow.
    // https://developer.apple.com/documentation/driverkit/mach_absolute_time
    unsafe {
        if mach_timebase_info(&mut base) == 0 && base.denominator != 0 {
            let ticks = if include_suspend {
                mach_continuous_time()
            } else {
                mach_absolute_time()
            };
            Some(
                (u128::from(ticks) * u128::from(base.numerator)
                    / u128::from(base.denominator)
                    / 1_000_000) as u64,
            )
        } else {
            None
        }
    }
}

fn fallback_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}
