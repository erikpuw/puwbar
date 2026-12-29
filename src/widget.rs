//! The numbers on the taskbar widgets. The tap draws them (see "The widgets" in puwbar_tap.cpp); this side only measures,
//! and only what is switched on.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;
use std::time::{Duration, Instant};
use windows_sys::Wdk::Graphics::Direct3D::*;
use windows_sys::Win32::Foundation::{FILETIME, LUID};
use windows_sys::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::GetSystemTimes;

pub(crate) const CPU: u32 = 1 << 0;
pub(crate) const RAM: u32 = 1 << 1;
pub(crate) const NETWORK: u32 = 1 << 2;
pub(crate) const GPU: u32 = 1 << 3;
pub(crate) const DISK: u32 = 1 << 4;
/// Compact gauge style (ring, square, or no-ring); off restores the horizontal text style from v1.0.35.
pub(crate) const COMPACT: u32 = 1 << 5;
/// Style selector bits when `COMPACT` is on: 0 = ring, 1 = square, 2 = no ring (with % / GB).
pub(crate) const STYLE_MASK: u32 = 3 << 6;
pub(crate) const ITEMS: u32 = CPU | RAM | NETWORK | GPU | DISK;
pub(crate) const ALL: u32 = ITEMS | COMPACT | STYLE_MASK;

const SAMPLE_EVERY: Duration = Duration::from_secs(2);
/// All but the memory load and the disks are the difference of two readings; the second one comes this soon after switching it on.
const FIRST_SAMPLE: Duration = Duration::from_millis(500);
/// Shown as a dash.
const UNKNOWN: i32 = -1;

/// Same order as `WidgetStat` in the tap.
#[repr(C)]
struct Stats {
    /// Percent.
    cpu: AtomicI32,
    ram: AtomicI32,
    gpu_igpu: AtomicI32,
    gpu_dgpu: AtomicI32,
    /// Bytes per second.
    down: AtomicI32,
    up: AtomicI32,
    /// Free megabytes and used percent of each drive, A: to Z:.
    disks_free: [AtomicI32; 26],
    disks_used_pct: [AtomicI32; 26],
    /// Screen rects `[left, top, right, bottom]` written by the tap for clickable pills (0=CPU, 1=RAM, 2=NET, 3=GPU).
    rects: [[AtomicI32; 4]; 4],
}

static WIDGETS: AtomicU32 = AtomicU32::new(0);
static STATS_PTR: OnceLock<&'static Stats> = OnceLock::new();
static SAMPLER: OnceLock<Option<Thread>> = OnceLock::new();

pub(crate) fn has_clickable() -> bool {
    WIDGETS.load(Ordering::Relaxed) & (CPU | RAM | NETWORK | GPU) != 0
}

pub(crate) fn hit_test(x: i32, y: i32) -> Option<(u32, i32, i32)> {
    let stats = STATS_PTR.get()?;
    for (i, r) in stats.rects.iter().enumerate() {
        let l = r[0].load(Ordering::Relaxed);
        let t = r[1].load(Ordering::Relaxed);
        let ri = r[2].load(Ordering::Relaxed);
        let b = r[3].load(Ordering::Relaxed);
        if ri > l && b > t && x >= l && x <= ri && y >= t && y <= b {
            return Some((i as u32, (l + ri) / 2, t));
        }
    }
    None
}

/// Sets which widgets are on. The measuring thread starts with the first one and sleeps while all are off.
pub(crate) fn set(widgets: u32) {
    let items = widgets & ITEMS;
    WIDGETS.store(items, Ordering::Release);
    if items == 0 && SAMPLER.get().is_none() {
        return;
    }
    let sampler = SAMPLER.get_or_init(|| {
        let view = crate::liquid::shared_section(windows::core::w!("Local\\PuwBar.Stats"), size_of::<Stats>())?;
        // The section stays mapped for as long as the process runs.
        let stats: &'static Stats = unsafe { &*(view as *const Stats) };
        let _ = STATS_PTR.set(stats);
        let thread = std::thread::Builder::new().name("widget".into()).spawn(move || sample(stats)).ok()?;
        Some(thread.thread().clone())
    });
    if let Some(thread) = sampler {
        thread.unpark();
    }
}

/// Counters that only grow, each with the number of the thing it belongs to.
type Counters = Vec<(u64, u64)>;

fn sample(stats: &Stats) {
    let mut processor: Option<(u64, u64)> = None;
    let mut network: Option<(Instant, Counters, Counters)> = None;
    let mut graphics: Option<(Instant, Counters, Counters)> = None;
    loop {
        let on = WIDGETS.load(Ordering::Acquire);
        let first = on & CPU != 0 && processor.is_none()
            || on & NETWORK != 0 && network.is_none()
            || on & GPU != 0 && graphics.is_none();

        let now = (on & CPU != 0).then(processor_times);
        let load = processor.zip(now).and_then(|(before, now)| processor_load(before, now));
        stats.cpu.store(load.unwrap_or(UNKNOWN), Ordering::Relaxed);
        processor = now;

        stats.ram.store(if on & RAM != 0 { memory_load() } else { UNKNOWN }, Ordering::Relaxed);
        let (free, used_pct) = if on & DISK != 0 { disks_info() } else { ([UNKNOWN; 26], [UNKNOWN; 26]) };
        for (slot, val) in stats.disks_free.iter().zip(free) {
            slot.store(val, Ordering::Relaxed);
        }
        for (slot, val) in stats.disks_used_pct.iter().zip(used_pct) {
            slot.store(val, Ordering::Relaxed);
        }

        let now = if on & NETWORK != 0 { network_bytes() } else { None };
        let (down, up) = match (&network, &now) {
            (Some((then, down0, up0)), Some((at, down1, up1))) => {
                let secs = at.duration_since(*then).as_secs_f64();
                let rate = |before, now| (growth(before, now).sum::<u64>() as f64 / secs) as i32;
                (rate(down0, down1), rate(up0, up1))
            }
            _ => (UNKNOWN, UNKNOWN),
        };
        stats.down.store(down, Ordering::Relaxed);
        stats.up.store(up, Ordering::Relaxed);
        network = now;

        let now = if on & GPU != 0 { graphics_times() } else { None };
        let (igpu_load, dgpu_load) = match (&graphics, &now) {
            (Some((then, igpu0, dgpu0)), Some((at, igpu1, dgpu1))) => {
                let ticks = at.duration_since(*then).as_nanos() as f64 / 100.0;
                let class_load = |before: &Counters, after: &Counters| {
                    if after.is_empty() || ticks <= 0.0 {
                        return UNKNOWN;
                    }
                    let busy = growth(before, after).max().unwrap_or(0) as f64;
                    (busy / ticks * 100.0).round().min(100.0) as i32
                };
                (class_load(igpu0, igpu1), class_load(dgpu0, dgpu1))
            }
            _ => (UNKNOWN, UNKNOWN),
        };
        stats.gpu_igpu.store(igpu_load, Ordering::Relaxed);
        stats.gpu_dgpu.store(dgpu_load, Ordering::Relaxed);
        graphics = now;

        if on == 0 {
            std::thread::park();
        } else {
            std::thread::park_timeout(if first { FIRST_SAMPLE } else { SAMPLE_EVERY });
        }
    }
}

/// How much each counter grew. One that is new, gone or was reset counts for nothing.
fn growth<'a>(before: &'a Counters, now: &'a Counters) -> impl Iterator<Item = u64> + 'a {
    now.iter().filter_map(|(id, value)| {
        let (_, old) = before.iter().find(|(old_id, _)| old_id == id)?;
        value.checked_sub(*old)
    })
}

/// Bytes received and sent by each network card that is up. Filters and tunnels carry the same bytes again, so only the
/// hardware counts.
fn network_bytes() -> Option<(Instant, Counters, Counters)> {
    const HARDWARE: u8 = 1 << 0;
    const FILTER: u8 = 1 << 1;
    let (mut down, mut up) = (Vec::new(), Vec::new());
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table) != 0 {
            return None;
        }
        let rows = std::slice::from_raw_parts((&raw const (*table).Table).cast(), (*table).NumEntries as usize);
        for row in rows {
            let row: &windows_sys::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2 = row;
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            if row.OperStatus == IfOperStatusUp && flags & (HARDWARE | FILTER) == HARDWARE {
                down.push((row.InterfaceLuid.Value, row.InOctets));
                up.push((row.InterfaceLuid.Value, row.OutOctets));
            }
        }
        FreeMibTable(table.cast());
    }
    Some((Instant::now(), down, up))
}

/// Time each engine of each hardware graphics card has been running, split into integrated (iGPU) and discrete (dGPU),
/// in units of 100 ns. Asking does not wake a sleeping card.
fn graphics_times() -> Option<(Instant, Counters, Counters)> {
    const RENDER_SUPPORTED: u32 = 1 << 0;
    const SOFTWARE_DEVICE: u32 = 1 << 2;
    const HYBRID_DISCRETE: u32 = 1 << 4;
    const HYBRID_INTEGRATED: u32 = 1 << 5;
    const INDIRECT_DISPLAY: u32 = 1 << 6;
    const DETACHABLE: u32 = 1 << 10;
    const INTEGRATED_VRAM_MAX: u64 = 512 * 1024 * 1024;

    let mut igpu = Vec::new();
    let mut dgpu = Vec::new();
    unsafe {
        let mut cards: [D3DKMT_ADAPTERINFO; 16] = std::mem::zeroed();
        let mut list = D3DKMT_ENUMADAPTERS2 { NumAdapters: cards.len() as u32, pAdapters: cards.as_mut_ptr() };
        if D3DKMTEnumAdapters2(&mut list) < 0 {
            return None;
        }
        for card in &cards[..list.NumAdapters as usize] {
            let mut adapter_type: D3DKMT_ADAPTERTYPE = std::mem::zeroed();
            let mut q_type = D3DKMT_QUERYADAPTERINFO {
                hAdapter: card.hAdapter,
                Type: KMTQAITYPE_ADAPTERTYPE,
                pPrivateDriverData: (&raw mut adapter_type).cast(),
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTERTYPE>() as u32,
            };
            let has_type = D3DKMTQueryAdapterInfo(&mut q_type) >= 0;
            let flags = adapter_type.Anonymous.Value;
            if has_type && (flags & RENDER_SUPPORTED == 0 || flags & (SOFTWARE_DEVICE | INDIRECT_DISPLAY) != 0) {
                D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: card.hAdapter });
                continue;
            }
            let is_integrated = if has_type && flags & HYBRID_INTEGRATED != 0 {
                true
            } else if has_type && flags & (HYBRID_DISCRETE | DETACHABLE) != 0 {
                false
            } else {
                let mut seg: D3DKMT_SEGMENTSIZEINFO = std::mem::zeroed();
                let mut q_seg = D3DKMT_QUERYADAPTERINFO {
                    hAdapter: card.hAdapter,
                    Type: KMTQAITYPE_GETSEGMENTSIZE,
                    pPrivateDriverData: (&raw mut seg).cast(),
                    PrivateDriverDataSize: size_of::<D3DKMT_SEGMENTSIZEINFO>() as u32,
                };
                D3DKMTQueryAdapterInfo(&mut q_seg) >= 0 && seg.DedicatedVideoMemorySize <= INTEGRATED_VRAM_MAX
            };
            D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: card.hAdapter });

            let target = if is_integrated { &mut igpu } else { &mut dgpu };
            let Some(info) = graphics_statistics(card.AdapterLuid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else { continue };
            for engine in 0..info.AdapterInformation.NodeCount {
                if let Some(info) = graphics_statistics(card.AdapterLuid, D3DKMT_QUERYSTATISTICS_NODE, engine) {
                    let id = u64::from(card.AdapterLuid.LowPart) << 32 | u64::from(engine);
                    target.push((id, info.NodeInformation.GlobalInformation.RunningTime as u64));
                }
            }
        }
    }
    Some((Instant::now(), igpu, dgpu))
}

unsafe fn graphics_statistics(card: LUID, kind: D3DKMT_QUERYSTATISTICS_TYPE, engine: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let mut query: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
    query.Type = kind;
    query.AdapterLuid = card;
    query.Anonymous.QueryNode.NodeId = engine;
    // The answer is written into the query, whatever the binding's `const` says.
    (D3DKMTQueryStatistics(&raw mut query) >= 0).then(|| std::ptr::read_volatile(&raw const query.QueryResult))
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

/// Free megabytes and used percent on each drive, A: to Z:. Only hard disks and SSDs count: no USB sticks, discs or network drives.
fn disks_info() -> ([i32; 26], [i32; 26]) {
    const DRIVE_FIXED: u32 = 3;
    let drives = unsafe { GetLogicalDrives() };
    let mut free_out = [UNKNOWN; 26];
    let mut used_out = [UNKNOWN; 26];
    for i in 0..26 {
        let root = [u16::from(b'A') + i as u16, u16::from(b':'), u16::from(b'\\'), 0];
        let mut free = 0u64;
        let mut total = 0u64;
        let ok = drives & 1 << i != 0
            && unsafe {
                GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED
                    && GetDiskFreeSpaceExW(root.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) != 0
            };
        if ok {
            free_out[i] = i32::try_from(free >> 20).unwrap_or(i32::MAX);
            used_out[i] = if total > 0 {
                ((total.saturating_sub(free) as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as i32
            } else {
                0
            };
        }
    }
    (free_out, used_out)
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
    fn growth_skips_what_is_new_gone_or_reset() {
        let before = vec![(1, 100), (2, 500), (3, 7)];
        let now = vec![(1, 130), (2, 20), (4, 9000)];
        assert_eq!(growth(&before, &now).collect::<Vec<_>>(), [30]);
    }

    #[test]
    fn windows_reports_plausible_numbers() {
        assert!((1..=100).contains(&memory_load()));
        let (free, used_pct) = disks_info();
        assert!(free.iter().zip(used_pct).any(|(f, p)| *f > 0 && (0..=100).contains(&p)));
        let (idle, total) = processor_times();
        assert!(total > 0 && idle <= total);
        assert!(network_bytes().is_some());
        assert!(graphics_times().is_some());
    }
}
