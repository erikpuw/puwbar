//! The numbers on the taskbar widget. The tap draws them (see "The widget" in puwbar_tap.cpp); this side only measures,
//! and only what is switched on.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

pub(crate) const CPU: u32 = 1 << 0;
pub(crate) const RAM: u32 = 1 << 1;
pub(crate) const ALL: u32 = CPU | RAM;

const SAMPLE_EVERY: Duration = Duration::from_secs(2);
/// The processor load is the difference of two readings; the second one comes this soon after switching it on.
const FIRST_SAMPLE: Duration = Duration::from_millis(500);
/// Shown as a dash.
const UNKNOWN: i32 = -1;

/// Same layout as `WidgetStats` in the tap.
#[repr(C)]
struct Stats {
    cpu: AtomicI32,
    ram: AtomicI32,
}

static WIDGETS: AtomicU32 = AtomicU32::new(0);
static SAMPLER: OnceLock<Option<Thread>> = OnceLock::new();

/// Sets which widgets are on. The measuring thread starts with the first one and sleeps while all are off.
pub(crate) fn set(widgets: u32) {
    WIDGETS.store(widgets & ALL, Ordering::Release);
    if widgets & ALL == 0 && SAMPLER.get().is_none() {
        return;
    }
    let sampler = SAMPLER.get_or_init(|| {
        let view = crate::liquid::shared_section(windows::core::w!("Local\\PuwBar.Stats"), size_of::<Stats>())?;
        // The section stays mapped for as long as the process runs.
        let stats: &'static Stats = unsafe { &*(view as *const Stats) };
        let thread = std::thread::Builder::new().name("widget".into()).spawn(move || sample(stats)).ok()?;
        Some(thread.thread().clone())
    });
    if let Some(thread) = sampler {
        thread.unpark();
    }
}

fn sample(stats: &Stats) {
    let mut last: Option<(u64, u64)> = None;
    loop {
        let on = WIDGETS.load(Ordering::Acquire);
        let mut wait = SAMPLE_EVERY;
        if on & CPU != 0 {
            let now = processor_times();
            match last.and_then(|before| processor_load(before, now)) {
                Some(load) => stats.cpu.store(load, Ordering::Relaxed),
                None => {
                    stats.cpu.store(UNKNOWN, Ordering::Relaxed);
                    wait = FIRST_SAMPLE;
                }
            }
            last = Some(now);
        } else {
            stats.cpu.store(UNKNOWN, Ordering::Relaxed);
            last = None;
        }
        stats.ram.store(if on & RAM != 0 { memory_load() } else { UNKNOWN }, Ordering::Relaxed);
        if on == 0 {
            std::thread::park();
        } else {
            std::thread::park_timeout(wait);
        }
    }
}

/// Idle time and total time of all processors since Windows started.
fn processor_times() -> (u64, u64) {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (zero, zero, zero);
    unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    // Windows counts the idle time as kernel time too.
    (ticks(idle), ticks(kernel) + ticks(user))
}

/// Percent of the time between two readings that was not idle; `None` when no time passed.
fn processor_load(before: (u64, u64), now: (u64, u64)) -> Option<i32> {
    let total = now.1.checked_sub(before.1).filter(|t| *t > 0)?;
    let idle = now.0.saturating_sub(before.0).min(total);
    Some(((total - idle) as f64 / total as f64 * 100.0).round() as i32)
}

fn memory_load() -> i32 {
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return UNKNOWN;
    }
    status.dwMemoryLoad as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processor_load_is_the_time_not_idle() {
        assert_eq!(processor_load((0, 0), (75, 100)), Some(25));
        assert_eq!(processor_load((50, 100), (50, 200)), Some(100));
        assert_eq!(processor_load((50, 100), (150, 200)), Some(0));
        assert_eq!(processor_load((50, 100), (50, 100)), None, "no time passed");
        assert_eq!(processor_load((500, 900), (1, 2)), None, "the clock went back");
    }

    #[test]
    fn windows_reports_plausible_numbers() {
        assert!((1..=100).contains(&memory_load()));
        let (idle, total) = processor_times();
        assert!(total > 0 && idle <= total);
    }
}
