//! `dxnkel-gpu-probe`: print this machine's GPU identity report as JSON.
//!
//! ```text
//! dxnkel-gpu-probe            # real GPUs (the launcher's view)
//! dxnkel-gpu-probe --all      # also software / virtual adapters (diagnostics)
//! dxnkel-gpu-probe --root DIR # Linux: read sysfs below DIR (fixtures)
//! ```
//!
//! The exit status is 0 for every report state; the JSON `status` field says
//! whether GPUs were found. Only bad arguments fail (status 2).

use std::path::PathBuf;
use std::process::ExitCode;

use dxnkel_gpu_identity::report::{self, GpuIdentityReport};

fn main() -> ExitCode {
    let mut all = false;
    let mut root: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--all" => all = true,
            "--root" => match args.next() {
                Some(dir) => root = Some(PathBuf::from(dir)),
                None => return usage("--root needs a directory"),
            },
            "-h" | "--help" => {
                println!("Usage: dxnkel-gpu-probe [--all] [--root DIR]");
                return ExitCode::SUCCESS;
            }
            other => return usage(&format!("unknown argument: {other}")),
        }
    }

    let report = match (root, all) {
        (None, false) => report::detect_report(),
        (root, all) => linux_report(root, all),
    };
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

/// `--root` / `--all`: run the Linux detector explicitly (any host OS), so
/// fixture trees and software adapters can be inspected.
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
