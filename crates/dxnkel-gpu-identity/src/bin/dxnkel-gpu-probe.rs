//! `dxnkel-gpu-probe`: print this machine's GPU identity report as JSON.
//!
//! ```text
//! dxnkel-gpu-probe                # real GPUs (the launcher's view)
//! dxnkel-gpu-probe --all          # also software / virtual adapters (diagnostics)
//! dxnkel-gpu-probe --root DIR     # Linux: read sysfs below DIR (fixtures)
//! dxnkel-gpu-probe --technologies # the technology matrix, joined to the first GPU
//! ```
//!
//! The exit status is 0 for every report state; the JSON `status` field says
//! whether GPUs were found. Only bad arguments fail (status 2).

use std::path::PathBuf;
use std::process::ExitCode;

use dxnkel_gpu_identity::registry;
use dxnkel_gpu_identity::report::{self, GpuIdentityReport, GpuIdentityStatus};

fn main() -> ExitCode {
    let mut all = false;
    let mut technologies = false;
    let mut root: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--all" => all = true,
            "--technologies" => technologies = true,
            "--root" => match args.next() {
                Some(dir) => root = Some(PathBuf::from(dir)),
                None => return usage("--root needs a directory"),
            },
            "-h" | "--help" => {
                println!("Usage: dxnkel-gpu-probe [--all] [--technologies] [--root DIR]");
                return ExitCode::SUCCESS;
            }
            other => return usage(&format!("unknown argument: {other}")),
        }
    }

    let report = match (root, all) {
        (None, false) => report::detect_report(),
        // --all: this platform's own detector, software adapters included.
        (None, true) => all_adapters(),
        // --root: the Linux reader against a fixture tree, on any host.
        (Some(dir), all) => linux_report(Some(dir), all),
    };

    // --technologies: join the technology matrix to the first real GPU, or show
    // the matrix with per-card rows deferred when no GPU was detected.
    if technologies {
        let views = match report.status {
            GpuIdentityStatus::Available => report
                .gpus
                .first()
                .map_or_else(registry::views_matrix, |g| registry::views_for(&g.identity)),
            _ => registry::views_matrix(),
        };
        return match serde_json::to_string_pretty(&views) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("dxnkel-gpu-probe: cannot serialize the technologies: {e}");
                ExitCode::FAILURE
            }
        };
    }

    match serde_json::to_string_pretty(&report) {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("dxnkel-gpu-probe: cannot serialize the report: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Every adapter this platform's detector sees, software adapters included.
fn all_adapters() -> GpuIdentityReport {
    #[cfg(windows)]
    {
        use dxnkel_gpu_identity::detect::{dxgi, real_gpus};
        match dxgi::detect_adapters() {
            Ok(adapters) => {
                let mut r = GpuIdentityReport::available(real_gpus(adapters.clone()));
                r.gpus = adapters;
                r.notes.push("--all: software adapters included".to_owned());
                r
            }
            Err(e) => GpuIdentityReport::error(format!("DXGI adapter enumeration failed: {e}")),
        }
    }
    #[cfg(not(windows))]
    {
        linux_report(None, true)
    }
}

/// The Linux detector against `root` (a fixture tree) or `/`.
fn linux_report(root: Option<PathBuf>, all: bool) -> GpuIdentityReport {
    use dxnkel_gpu_identity::detect::{linux, vulkan_probe};
    let det = match root {
        // A fixture root has no Vulkan of its own.
        Some(dir) => linux::detect_at(
            &dir,
            Err(linux::VulkanStatus::Unavailable("--root given".to_owned())),
        ),
        None => linux::detect_at(std::path::Path::new("/"), vulkan_probe()),
    };
    if all {
        let adapters = det.adapters.clone();
        let mut r = report::from_linux(det);
        r.gpus = adapters;
        r.notes
            .push("--all: software and virtual adapters included".to_owned());
        r
    } else {
        report::from_linux(det)
    }
}

fn usage(msg: &str) -> ExitCode {
    eprintln!("dxnkel-gpu-probe: {msg}\nUsage: dxnkel-gpu-probe [--all] [--root DIR]");
    ExitCode::from(2)
}
