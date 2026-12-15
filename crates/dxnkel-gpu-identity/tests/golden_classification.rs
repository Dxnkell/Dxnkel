//! Golden classification table shared with the Linux launcher (Phase 4.6).
//!
//! `tests/golden/classification.json` holds, for a broad set of (vendor id,
//! device id, name) inputs, the vendor, architecture, confidence and every
//! capability this crate produces. This test fails when the crate's output and
//! the file disagree; the Linux launcher's Python port is tested against the
//! same file, so the two implementations cannot drift apart.
//!
//! After an intended model change, regenerate with
//! `DXNKEL_BLESS=1 cargo test -p dxnkel-gpu-identity --test golden_classification`
//! and review the diff.

use std::path::Path;

use dxnkel_gpu_identity::{GpuIdentity, Support};
use serde_json::{Value, json};

/// Inputs covering every classification branch: verified ids, name
/// fallbacks, known false-positive traps and unknown hardware.
const INPUTS: &[(u16, u16, &str)] = &[
    // AMD
    (0x1002, 0x73BF, "AMD Radeon RX 6800 XT"),
    (0x1002, 0x73DF, "AMD Radeon RX 6700 XT"),
    (0x1002, 0x743F, "AMD Radeon RX 6500 XT"),
    (0x1002, 0x73F0, "AMD Radeon RX 6800M"),
    (0x1002, 0x744C, "AMD Radeon RX 7900 XTX"),
    (0x1002, 0x7480, "AMD Radeon RX 7600"),
    (
        0x1002,
        0x744C,
        "AMD Navi 31 [Radeon RX 7900 XT/7900 XTX/7900M]",
    ),
    (0x1002, 0x7550, "AMD Radeon RX 9070 XT"),
    (0x1002, 0x7590, "AMD Radeon RX 9060 XT"),
    (0x1002, 0x7550, "PCI 1002:7550"),
    (0x1002, 0x0001, "AMD Radeon RX 9070"),
    (0x1002, 0x0001, "AMD Radeon HD 7700 Series"),
    (0x1002, 0x15BF, "AMD Radeon 780M Graphics"),
    (
        0x1002,
        0x0001,
        "AMD Navi 21 [Radeon RX 6800/6800 XT / 6900 XT]",
    ),
    (
        0x1002,
        0x0001,
        "AMD Navi 48 [Radeon RX 9070/9070 XT/9070 GRE]",
    ),
    (
        0x1002,
        0x0001,
        "AMD Navi 10 [Radeon RX 5600 OEM/5600 XT / 5700/5700 XT]",
    ),
    (0x1002, 0x0001, "AMD Radeon RX 7600S"),
    (0x1002, 0x0001, "AMD Radeon RX 590"),
    (0x1002, 0x0001, "AMD Radeon Pro W7900"),
    // NVIDIA
    (0x10DE, 0x2182, "NVIDIA GeForce GTX 1660 Ti"),
    (0x10DE, 0x1F08, "NVIDIA GeForce RTX 2060"),
    (0x10DE, 0x2484, "NVIDIA GeForce RTX 3070"),
    (0x10DE, 0x2786, "NVIDIA GeForce RTX 4070"),
    (0x10DE, 0x2786, "NVIDIA AD104 [GeForce RTX 4070]"),
    (0x10DE, 0x2C02, "NVIDIA GeForce RTX 5080"),
    (0x10DE, 0x1EB0, "Quadro RTX 5000"),
    (0x10DE, 0x24B0, "NVIDIA RTX A4000"),
    (0x10DE, 0x27B0, "NVIDIA RTX 4000 Ada Generation"),
    (0x10DE, 0x1B80, "NVIDIA GeForce GTX 1080"),
    (0x10DE, 0x1EB1, "Quadro RTX 4000"),
    (0x10DE, 0x1EB0, "NVIDIA TU104GL [Quadro RTX 5000]"),
    (0x10DE, 0x2204, "NVIDIA GA102 [GeForce RTX 3090]"),
    (0x10DE, 0x28E0, "NVIDIA GeForce RTX 4060 Laptop GPU"),
    (
        0x10DE,
        0x2BB1,
        "NVIDIA RTX PRO 6000 Blackwell Workstation Edition",
    ),
    (0x10DE, 0x2B85, "NVIDIA GB202 [GeForce RTX 5090]"),
    (0x10DE, 0x0001, "NVIDIA RTX 5000"),
    (0x10DE, 0x1F9D, "NVIDIA GeForce MX450"),
    (0x10DE, 0x1C30, "NVIDIA Quadro P2000"),
    // Intel
    (0x8086, 0x56A0, "Intel(R) Arc(TM) A770 Graphics"),
    (0x8086, 0xE20B, "Intel(R) Arc(TM) B580 Graphics"),
    (0x8086, 0x7D55, "Intel(R) Arc(TM) Graphics"),
    (0x8086, 0x64A0, "Intel(R) Arc(TM) 140V GPU (16GB)"),
    (0x8086, 0x4680, "Intel(R) UHD Graphics 770"),
    (0x8086, 0x9A49, "Intel(R) Iris(R) Xe Graphics"),
    (0x8086, 0x3E92, "Intel(R) UHD Graphics 630"),
    (0x8086, 0x0001, "Intel(R) Iris(R) Xe Graphics"),
    (0x8086, 0x0001, "Intel(R) Arc(TM) A380 Graphics"),
    (0x8086, 0x0001, "Intel(R) Arc(TM) Graphics"),
    (0x8086, 0x0001, "Intel Arc"),
    // Vendor from the name, unknown hardware
    (0x0000, 0x0000, "NVIDIA GeForce RTX 4090"),
    (0x0000, 0x0000, "AMD Radeon RX 6600"),
    (0x0000, 0x0000, "Some architecture demo device"),
    (0x1234, 0x5678, "Totally Unknown Accelerator 9000"),
    (0x1414, 0x008C, "Microsoft Basic Render Driver"),
];

fn camel<T: std::fmt::Debug>(v: T) -> String {
    let s = format!("{v:?}");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_ascii_lowercase().to_string() + c.as_str())
        .unwrap_or_default()
}

fn support(s: &Support) -> Value {
    match s {
        Support::Supported => json!("supported"),
        Support::Unknown => json!("unknown"),
        Support::Unsupported(r) => json!({ "unsupported": r }),
        Support::NeedsRuntimeCheck(r) => json!({ "needsRuntimeCheck": r }),
    }
}

fn table() -> Value {
    let rows: Vec<Value> = INPUTS
        .iter()
        .map(|&(vendor_id, device_id, name)| {
            let id = GpuIdentity::classify(vendor_id, device_id, name);
            let c = &id.capabilities;
            json!({
                "vendorId": vendor_id,
                "deviceId": device_id,
                "name": name,
                "vendor": camel(id.class.vendor),
                "architecture": camel(id.class.architecture),
                "confidence": camel(id.class.confidence),
                "capabilities": {
                    "fsrUpscaling": support(&c.fsr_upscaling),
                    "fsrFrameGeneration": support(&c.fsr_frame_generation),
                    "dlssFrameGeneration": support(&c.dlss_frame_generation),
                    "dlssMultiFrameGeneration": support(&c.dlss_multi_frame_generation),
                    "dlssNeuralRendering": support(&c.dlss_neural_rendering),
                    "xessUpscaling": support(&c.xess_upscaling),
                    "xessFrameGeneration": support(&c.xess_frame_generation),
                    "rayTracing": support(&c.ray_tracing),
                },
            })
        })
        .collect();
    json!({ "cases": rows })
}

#[test]
fn classification_matches_the_golden_table() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/classification.json");
    let actual = table();
    if std::env::var_os("DXNKEL_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_string_pretty(&actual).unwrap() + "\n").unwrap();
        return;
    }
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).expect("golden file; regenerate with DXNKEL_BLESS=1"),
    )
    .unwrap();
    let (a, e) = (
        actual["cases"].as_array().unwrap(),
        expected["cases"].as_array().unwrap(),
    );
    assert_eq!(a.len(), e.len(), "case count");
    for (got, want) in a.iter().zip(e) {
        assert_eq!(got, want, "classification of {}", want["name"]);
    }
}
