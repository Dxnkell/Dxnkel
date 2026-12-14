//! Benchmark recording: `LARP_BENCH_CSV=<file.csv>` writes what the performance
//! panel (F9) shows, whether the panel is shown or not, to two CSV files.
//!
//! - `<file.csv>`, one row a second (each second the host's meter counts): the
//!   title's rendered frame rate, the presented rate with frame generation and
//!   the generated rate between them, the frame time, the card's busy share by
//!   the layer's count, CPU use, card memory, system RAM, and the frame
//!   generator.
//! - `<file>.frames.csv`, one row a rendered frame: its time since the recording
//!   began and its frame time, from which `scripts/bench_summary.py` takes the
//!   1% and 0.1% lows.
//!
//! What is not measured here is left out rather than estimated: end-to-end input
//! latency needs an external tool (NVIDIA FrameView with the Reflex markers this
//! layer sends, or a high-speed camera); the card's busy share is the layer's
//! count of the time nothing of its own was queued, not a driver counter.
//!
//! Off (the variable unset), a frame reads one initialized `OnceLock`. On, the
//! present thread pushes a frame's time under a lock and hands a second's batch
//! to a writer thread, which does the system queries and the file writes. The
//! variable does not change the warm pipeline manifest's identity
//! (`pipeline::manifest::RUNTIME_ONLY`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// The variable naming the per-second file.
pub(crate) const VARIABLE: &str = "LARP_BENCH_CSV";

pub(crate) const SECONDS_HEADER: &str = "elapsed_s,real_fps,presented_fps,generated_fps,frame_ms_avg,frame_ms_max,\
                                         gpu_busy_est_pct,cpu_process_pct,cpu_system_pct,vram_used_mb,vram_budget_mb,\
                                         shared_used_mb,ram_process_mb,ram_available_mb,fg_generator,fg_multiplier";
pub(crate) const FRAMES_HEADER: &str = "elapsed_ms,frame_ms";

/// What the present thread hands over for one second.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Second {
    /// Since the recording began.
    pub elapsed_s: f64,
    /// The meter's second, in seconds (one or a little more).
    pub span_s: f64,
    /// Rendered frames a second, as the host's meter counts them.
    pub real_fps: f64,
    /// Swap chain presents plus the frames Streamline reports it added.
    pub presents: u64,
    pub gpu_busy_pct: f64,
    /// The frame generator and the pictures shown for each rendered frame
    /// (1: none generated).
    pub generator: &'static str,
    pub shown_each: u32,
    /// XeSS FG presents through Intel's swap chain, which shows `shown_each`
    /// pictures for each present it is given.
    pub shown_by_proxy: bool,
    /// (since the recording began, frame time) in milliseconds.
    pub frames: Vec<(f64, f32)>,
}

/// What the writer thread measures itself.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct System {
    pub cpu_process_pct: Option<f64>,
    pub cpu_system_pct: Option<f64>,
    /// Budget, use, shared use of card memory, bytes.
    pub vram: Option<[u64; 3]>,
    /// This process's working set and the system's available physical memory,
    /// bytes. v0.7.2 raises peak RAM well above v0.7.1, so the run records it.
    pub ram: Option<[u64; 2]>,
}

/// The presented frame rate: presents a second, or for XeSS FG (whose swap
/// chain shows several pictures per present it is given) presents times the
/// pictures shown each.
pub(crate) fn presented_fps(s: &Second) -> f64 {
    if s.span_s <= 0.0 {
        return 0.0;
    }
    let rate = s.presents as f64 / s.span_s;
    if s.shown_by_proxy { rate * f64::from(s.shown_each) } else { rate }
}

fn opt(out: &mut String, v: Option<f64>, digits: usize) {
    out.push(',');
    if let Some(v) = v.filter(|v| v.is_finite()) {
        write!(out, "{v:.digits$}").unwrap();
    }
}

/// One row of the per-second file. Values not measured are left empty.
pub(crate) fn second_row(s: &Second, sys: &System) -> String {
    let presented = presented_fps(s);
    // Never below zero: a present the meter's second did not count is not a
    // generated frame.
    let generated = (presented - s.real_fps).max(0.0);
    let times = s.frames.iter().map(|f| f64::from(f.1));
    let (sum, max, n) = times.fold((0.0, 0.0f64, 0usize), |(s, m, n), t| (s + t, m.max(t), n + 1));
    let mb = |b: u64| (b as f64) / (1024.0 * 1024.0);
    let mut out = String::new();
    write!(out, "{:.3},{:.2},{presented:.2},{generated:.2}", s.elapsed_s, s.real_fps).unwrap();
    opt(&mut out, (n > 0).then(|| sum / n as f64), 3);
    opt(&mut out, (n > 0).then_some(max), 3);
    opt(&mut out, Some(s.gpu_busy_pct), 1);
    opt(&mut out, sys.cpu_process_pct, 1);
    opt(&mut out, sys.cpu_system_pct, 1);
    opt(&mut out, sys.vram.map(|v| mb(v[1])), 0);
    opt(&mut out, sys.vram.map(|v| mb(v[0])), 0);
    opt(&mut out, sys.vram.map(|v| mb(v[2])), 0);
    opt(&mut out, sys.ram.map(|r| mb(r[0])), 0);
    opt(&mut out, sys.ram.map(|r| mb(r[1])), 0);
    write!(out, ",{},{}", s.generator, s.shown_each).unwrap();
    out
}

/// Rows of the per-frame file for one second's frames.
pub(crate) fn frame_rows(frames: &[(f64, f32)]) -> String {
    let mut out = String::with_capacity(frames.len() * 18);
    for (at, ms) in frames {
        writeln!(out, "{at:.3},{ms:.3}").unwrap();
    }
    out
}

/// The per-frame file beside `seconds`: `run.csv` -> `run.frames.csv`.
pub(crate) fn frames_path(seconds: &Path) -> PathBuf {
    let stem = seconds.file_stem().map(|s| s.to_os_string()).unwrap_or_default();
    let mut name = stem;
    name.push(".frames.csv");
    seconds.with_file_name(name)
}

/// CPU use between two readings, in percent of all logical processors:
/// (`busy` 100-ns ticks of this process or of the system, `wall` 100-ns ticks).
pub(crate) fn cpu_share(busy_delta: u64, wall_delta: u64, processors: usize) -> Option<f64> {
    (wall_delta > 0 && processors > 0)
        .then(|| (100.0 * busy_delta as f64 / (wall_delta as f64 * processors as f64)).clamp(0.0, 100.0))
}

struct Recorder {
    tx: mpsc::Sender<Second>,
    start: Instant,
    last: Option<Instant>,
    frames: Vec<(f64, f32)>,
    presents_at: u64,
}

static ON: OnceLock<bool> = OnceLock::new();
static RECORDER: Mutex<Option<Recorder>> = Mutex::new(None);

fn recorder() -> std::sync::MutexGuard<'static, Option<Recorder>> {
    RECORDER.lock().unwrap_or_else(|e| e.into_inner())
}

fn on() -> bool {
    *ON.get_or_init(start)
}

fn start() -> bool {
    let Some(path) = std::env::var_os(VARIABLE).filter(|p| !p.is_empty()).map(PathBuf::from) else {
        return false;
    };
    let frames = frames_path(&path);
    let open = |p: &Path, header: &str| -> std::io::Result<std::io::BufWriter<std::fs::File>> {
        use std::io::Write as _;
        let mut w = std::io::BufWriter::new(std::fs::File::create(p)?);
        writeln!(w, "{header}")?;
        w.flush()?;
        Ok(w)
    };
    let (seconds_file, frames_file) = match (open(&path, SECONDS_HEADER), open(&frames, FRAMES_HEADER)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => {
            tracing::warn!(path = %path.display(), %e, "benchmark recording: could not create its files; not recording");
            return false;
        }
    };
    let (tx, rx) = mpsc::channel::<Second>();
    let spawned = std::thread::Builder::new()
        .name("dxnkel-bench".into())
        .spawn(move || write_loop(rx, seconds_file, frames_file));
    if let Err(e) = spawned {
        tracing::warn!(%e, "benchmark recording: no writer thread; not recording");
        return false;
    }
    *recorder() = Some(Recorder {
        tx,
        start: Instant::now(),
        last: None,
        frames: Vec::with_capacity(256),
        presents_at: crate::overlay::perf::presents_total(),
    });
    tracing::info!(
        seconds = %path.display(),
        frames = %frames.display(),
        "benchmark recording: on (rendered and presented frames, frame times, card busy share, CPU, card memory, \
         system RAM; no input latency)"
    );
    true
}

/// One of the title's frames reached the host's present.
pub(crate) fn frame() {
    if !on() {
        return;
    }
    let now = Instant::now();
    let mut held = recorder();
    let Some(r) = held.as_mut() else { return };
    if let Some(last) = r.last {
        let at = now.duration_since(r.start).as_secs_f64() * 1000.0;
        r.frames.push((at, now.duration_since(last).as_secs_f32() * 1000.0));
    }
    r.last = Some(now);
}

/// The host's meter counted a second: `span_s` long, `real_fps` rendered frames
/// a second, the card `busy_pct` busy by its count.
pub(crate) fn second(span_s: f64, real_fps: f64, busy_pct: f64) {
    if !on() {
        return;
    }
    let (generator, shown_each, shown_by_proxy) = match crate::xefg::status() {
        Some((_, each)) => ("xess", each, true),
        None => match crate::dlssfg::running() {
            Some(g) => (if g.name() == "DLSS" { "dlss" } else { "fsr" }, crate::dlssfg::generated_each() + 1, false),
            None => ("off", 1, false),
        },
    };
    let presents = crate::overlay::perf::presents_total();
    let mut held = recorder();
    let Some(r) = held.as_mut() else { return };
    let second = Second {
        elapsed_s: r.start.elapsed().as_secs_f64(),
        span_s,
        real_fps,
        presents: presents.saturating_sub(r.presents_at),
        gpu_busy_pct: busy_pct,
        generator,
        shown_each,
        shown_by_proxy,
        frames: std::mem::replace(&mut r.frames, Vec::with_capacity(256)),
    };
    r.presents_at = presents;
    if r.tx.send(second).is_err() {
        // The writer stopped (a write failed): stop recording.
        *held = None;
    }
}

fn write_loop(
    rx: mpsc::Receiver<Second>,
    mut seconds: std::io::BufWriter<std::fs::File>,
    mut frames: std::io::BufWriter<std::fs::File>,
) {
    use std::io::Write as _;
    let mut cpu = CpuClock::default();
    for s in rx {
        let sys = System {
            vram: crate::host::host().and_then(|h| h.video_memory()).map(|m| [m[0], m[1], m[3]]),
            ram: memory(),
            ..cpu.read()
        };
        let written = writeln!(seconds, "{}", second_row(&s, &sys))
            .and_then(|()| seconds.flush())
            .and_then(|()| frames.write_all(frame_rows(&s.frames).as_bytes()))
            .and_then(|()| frames.flush());
        if let Err(e) = written {
            tracing::warn!(%e, "benchmark recording: write failed; stopped");
            return;
        }
    }
}

/// CPU readings a second apart: this process's and the system's busy time.
#[derive(Default)]
struct CpuClock {
    last: Option<(u64, u64, u64)>,
}

impl CpuClock {
    fn read(&mut self) -> System {
        let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
        let Some(now) = cpu_times() else { return System::default() };
        let out = match self.last {
            Some((process, busy, wall)) => {
                let wall_delta = now.2.saturating_sub(wall);
                System {
                    cpu_process_pct: cpu_share(now.0.saturating_sub(process), wall_delta, processors),
                    // The system's busy time already sums all processors.
                    cpu_system_pct: cpu_share(now.1.saturating_sub(busy), wall_delta, processors),
                    vram: None,
                    ram: None,
                }
            }
            None => System::default(),
        };
        self.last = Some(now);
        out
    }
}

/// (this process's kernel + user time, the system's kernel + user time minus
/// idle, wall time), in 100-ns ticks.
#[cfg(windows)]
fn cpu_times() -> Option<(u64, u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes};
    let ticks = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    let (mut idle, mut sys_kernel, mut sys_user, mut wall) = (zero, zero, zero, zero);
    // SAFETY: valid out-pointers to locals; the pseudo-handle needs no closing.
    let ok = unsafe {
        GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) != 0
            && GetSystemTimes(&mut idle, &mut sys_kernel, &mut sys_user) != 0
    };
    // SAFETY: a valid out-pointer to a local.
    unsafe { GetSystemTimeAsFileTime(&mut wall) };
    // The system's kernel time includes its idle time.
    let busy = (ticks(sys_kernel) + ticks(sys_user)).saturating_sub(ticks(idle));
    ok.then(|| (ticks(kernel) + ticks(user), busy, ticks(wall)))
}

#[cfg(not(windows))]
fn cpu_times() -> Option<(u64, u64, u64)> {
    None
}

/// (this process's working set, the system's available physical memory), bytes.
#[cfg(windows)]
fn memory() -> Option<[u64; 2]> {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    counters.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: valid out-pointers to locals with their sizes set; the pseudo-handle
    // needs no closing.
    let ok = unsafe {
        GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb) != 0
            && GlobalMemoryStatusEx(&mut status) != 0
    };
    ok.then_some([counters.WorkingSetSize as u64, status.ullAvailPhys])
}

#[cfg(not(windows))]
fn memory() -> Option<[u64; 2]> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn second(real_fps: f64, presents: u64) -> Second {
        Second {
            elapsed_s: 12.5,
            span_s: 1.0,
            real_fps,
            presents,
            gpu_busy_pct: 97.25,
            generator: "off",
            shown_each: 1,
            shown_by_proxy: false,
            frames: vec![(12_480.0, 33.0), (12_513.5, 34.5)],
        }
    }

    #[test]
    fn without_frame_generation_nothing_is_generated() {
        let s = second(30.0, 30);
        assert_eq!(presented_fps(&s), 30.0);
        let row = second_row(&s, &System::default());
        assert_eq!(row, "12.500,30.00,30.00,0.00,33.750,34.500,97.2,,,,,,,,off,1");
        assert_eq!(row.split(',').count(), SECONDS_HEADER.split(',').count());
    }

    #[test]
    fn dlss_4x_counts_generated_frames_apart_from_rendered_ones() {
        let s = Second { generator: "dlss", shown_each: 4, presents: 120, ..second(30.0, 0) };
        let sys = System {
            cpu_process_pct: Some(41.0),
            cpu_system_pct: Some(55.5),
            vram: Some([8 << 30, 6 << 30, 512 << 20]),
            ram: Some([2 << 30, 5 << 30]),
        };
        assert_eq!(
            second_row(&s, &sys),
            "12.500,30.00,120.00,90.00,33.750,34.500,97.2,41.0,55.5,6144,8192,512,2048,5120,dlss,4"
        );
    }

    #[test]
    fn xess_presents_are_multiplied_by_the_pictures_its_swap_chain_shows() {
        let s = Second { generator: "xess", shown_each: 2, shown_by_proxy: true, presents: 40, ..second(40.0, 0) };
        assert_eq!(presented_fps(&s), 80.0);
        assert!(second_row(&s, &System::default()).starts_with("12.500,40.00,80.00,40.00,"));
    }

    #[test]
    fn generated_never_goes_below_zero_and_an_empty_second_leaves_times_empty() {
        let s = Second { frames: Vec::new(), ..second(31.0, 30) };
        assert_eq!(second_row(&s, &System::default()), "12.500,31.00,30.00,0.00,,,97.2,,,,,,,,off,1");
        assert_eq!(presented_fps(&Second { span_s: 0.0, ..second(1.0, 5) }), 0.0);
    }

    #[test]
    fn frame_rows_and_paths() {
        assert_eq!(frame_rows(&[(0.0, 16.667), (16.667, 8.333)]), "0.000,16.667\n16.667,8.333\n");
        assert_eq!(frames_path(Path::new("/r/run.csv")), Path::new("/r/run.frames.csv"));
        assert_eq!(frames_path(Path::new("run")), Path::new("run.frames.csv"));
    }

    #[test]
    fn cpu_share_is_a_percentage_of_all_processors() {
        assert_eq!(cpu_share(5_000_000, 10_000_000, 4), Some(12.5));
        assert_eq!(cpu_share(80_000_000, 10_000_000, 4), Some(100.0));
        assert_eq!(cpu_share(1, 0, 4), None);
    }
}
