//! Structured runtime telemetry (Phase 5.2, Part 3E).
//!
//! The runtime already logs per-second performance (`larp-gpu`'s `bench`,
//! `copystat` and `copyback`) and never estimates what it cannot measure. This
//! module gives those readings one honest, machine-readable shape: every metric
//! is either a recorded [`MetricValue`] or an explicit [`Metric::unavailable`]
//! with a reason. **There is no implicit zero** — a counter that was not
//! collected reads as `unavailable(...)`, never as `0`, so a reader cannot
//! mistake "not measured" for "measured and empty".
//!
//! The runtime fills a [`RuntimeTelemetry`] with whatever it has and leaves the
//! rest unavailable (end-to-end input latency, for instance, needs an external
//! tool and is always unavailable here). [`RuntimeTelemetry::render_lines`]
//! emits one stable `key: value` line per metric for a diagnostics summary.

use std::borrow::Cow;
use std::fmt::Write as _;

/// A telemetry reading's value together with its unit, kept distinct so a count
/// is never rendered or compared as if it were a microsecond or a megabyte.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(rename_all = "camelCase", tag = "unit", content = "value")
)]
pub enum MetricValue {
    /// A plain count (dropped frames, device errors, ...).
    Count(u64),
    /// A duration in microseconds (frame time, GPU execution, copy, ...).
    Micros(u64),
    /// Memory in mebibytes (VRAM, resident set, ...).
    Mib(u64),
    /// A percentage in `0.0..=100.0` (utilization share).
    Percent(f64),
    /// Text that is not a number (the GPU identity line, an error code).
    Text(Cow<'static, str>),
}

impl MetricValue {
    fn render(&self) -> String {
        match self {
            MetricValue::Count(n) => format!("{n} count"),
            MetricValue::Micros(us) => format!("{us} us"),
            MetricValue::Mib(mib) => format!("{mib} mib"),
            // A fixed shape so the string is stable across platforms.
            MetricValue::Percent(p) => format!("{p:.1} percent"),
            MetricValue::Text(t) => t.to_string(),
        }
    }
}

/// One telemetry metric: either a [`MetricValue`] or the reason it is not
/// available. Build it from an [`Option`] with [`Metric::or_unavailable`] so a
/// missing value becomes `unavailable(reason)` instead of a zero.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub enum Metric {
    /// A recorded reading.
    Available(MetricValue),
    /// Not collected; the string says why (e.g. "needs an external tool").
    Unavailable(Cow<'static, str>),
}

impl Metric {
    /// A recorded reading.
    pub fn available(value: MetricValue) -> Self {
        Metric::Available(value)
    }

    /// Mark the metric unavailable, with a reason the reader can act on.
    pub fn unavailable(reason: impl Into<Cow<'static, str>>) -> Self {
        Metric::Unavailable(reason.into())
    }

    /// Wrap a value that may be missing: `Some` is [`Available`], `None` becomes
    /// [`Unavailable`] with `reason`. This is the only correct way to turn an
    /// optional counter into a metric — it never substitutes a zero.
    ///
    /// [`Available`]: Metric::Available
    /// [`Unavailable`]: Metric::Unavailable
    pub fn or_unavailable(
        value: Option<MetricValue>,
        reason: impl Into<Cow<'static, str>>,
    ) -> Self {
        match value {
            Some(v) => Metric::Available(v),
            None => Metric::Unavailable(reason.into()),
        }
    }

    /// `true` when the metric carries a recorded reading.
    pub fn is_available(&self) -> bool {
        matches!(self, Metric::Available(_))
    }

    fn render(&self) -> String {
        match self {
            Metric::Available(v) => v.render(),
            Metric::Unavailable(why) => format!("unavailable({why})"),
        }
    }
}

/// The Phase 5.2 Part 3E telemetry categories, each an honest [`Metric`].
///
/// A field left at its [`Default`] is `unavailable("not collected")`, so a
/// telemetry summary built field by field never silently reports a zero for a
/// metric the runtime did not fill in.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "camelCase"))]
pub struct RuntimeTelemetry {
    /// The adapter the runtime selected (its `runtime adapter:` identity line).
    pub gpu_identity: Metric,
    /// GPU utilization share, when a counter is available.
    pub gpu_utilization: Metric,
    /// Dedicated video memory in use.
    pub vram_in_use: Metric,
    /// CPU time preparing a frame.
    pub cpu_frame_prep: Metric,
    /// GPU execution time for a frame.
    pub gpu_execution: Metric,
    /// Time copying title memory to the card.
    pub copy_time: Metric,
    /// Time copying card memory back.
    pub copyback_time: Metric,
    /// Shader compilation time this session.
    pub shader_compilation: Metric,
    /// Frame pacing interval.
    pub frame_pacing: Metric,
    /// Frames dropped.
    pub dropped_frames: Metric,
    /// Device errors seen (0 is a real reading here; absence is unavailable).
    pub device_errors: Metric,
    /// End-to-end input latency — always unavailable in-process.
    pub input_latency: Metric,
}

impl Default for RuntimeTelemetry {
    fn default() -> Self {
        let absent = || Metric::unavailable("not collected");
        RuntimeTelemetry {
            gpu_identity: absent(),
            gpu_utilization: absent(),
            vram_in_use: absent(),
            cpu_frame_prep: absent(),
            gpu_execution: absent(),
            copy_time: absent(),
            copyback_time: absent(),
            shader_compilation: absent(),
            frame_pacing: absent(),
            dropped_frames: absent(),
            device_errors: absent(),
            // Not a runtime counter: FrameView with the layer's Reflex markers,
            // or a high-speed camera, measures this.
            input_latency: Metric::unavailable("needs an external tool (FrameView or a camera)"),
        }
    }
}

impl RuntimeTelemetry {
    /// `(key, metric)` pairs in a fixed order, for rendering and for tests.
    pub fn metrics(&self) -> [(&'static str, &Metric); 12] {
        [
            ("gpu_identity", &self.gpu_identity),
            ("gpu_utilization", &self.gpu_utilization),
            ("vram_in_use", &self.vram_in_use),
            ("cpu_frame_prep", &self.cpu_frame_prep),
            ("gpu_execution", &self.gpu_execution),
            ("copy_time", &self.copy_time),
            ("copyback_time", &self.copyback_time),
            ("shader_compilation", &self.shader_compilation),
            ("frame_pacing", &self.frame_pacing),
            ("dropped_frames", &self.dropped_frames),
            ("device_errors", &self.device_errors),
            ("input_latency", &self.input_latency),
        ]
    }

    /// One `key: value` line per metric, in a stable order. Unavailable metrics
    /// render as `key: unavailable(reason)` so the summary is complete and no
    /// metric is silently dropped or zeroed.
    pub fn render_lines(&self) -> String {
        let mut out = String::new();
        for (key, metric) in self.metrics() {
            let _ = writeln!(out, "{key}: {}", metric.render());
        }
        out
    }

    /// How many of the metrics carry a recorded reading.
    pub fn available_count(&self) -> usize {
        self.metrics()
            .iter()
            .filter(|(_, m)| m.is_available())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_value_is_unavailable_never_zero() {
        // The whole point of Part 3E: None must not become 0.
        let m = Metric::or_unavailable(None, "not collected");
        assert_eq!(m, Metric::Unavailable("not collected".into()));
        assert!(!m.is_available());
        assert_eq!(m.render(), "unavailable(not collected)");

        let present = Metric::or_unavailable(Some(MetricValue::Count(0)), "not collected");
        // A genuine zero reading is available and distinct from "unavailable".
        assert!(present.is_available());
        assert_eq!(present.render(), "0 count");
        assert_ne!(present, m);
    }

    #[test]
    fn each_value_renders_with_its_unit() {
        assert_eq!(
            Metric::available(MetricValue::Micros(8333)).render(),
            "8333 us"
        );
        assert_eq!(
            Metric::available(MetricValue::Mib(12288)).render(),
            "12288 mib"
        );
        assert_eq!(Metric::available(MetricValue::Count(3)).render(), "3 count");
        assert_eq!(
            Metric::available(MetricValue::Percent(97.5)).render(),
            "97.5 percent"
        );
        assert_eq!(
            Metric::available(MetricValue::Text("RTX 4070".into())).render(),
            "RTX 4070"
        );
    }

    #[test]
    fn a_default_summary_is_entirely_unavailable_and_complete() {
        let t = RuntimeTelemetry::default();
        assert_eq!(t.available_count(), 0);
        assert_eq!(t.metrics().len(), 12);
        let lines = t.render_lines();
        // Every category is present, each explicitly unavailable, none zeroed.
        assert_eq!(lines.lines().count(), 12);
        assert!(lines.lines().all(|l| l.contains(": unavailable(")));
        assert!(lines.contains("input_latency: unavailable(needs an external tool"));
        assert!(!lines.contains(": 0 "));
    }

    #[test]
    fn a_partly_filled_summary_keeps_the_rest_unavailable() {
        let t = RuntimeTelemetry {
            gpu_identity: Metric::available(MetricValue::Text("NVIDIA GeForce RTX 4070".into())),
            frame_pacing: Metric::or_unavailable(Some(MetricValue::Micros(8333)), "not collected"),
            dropped_frames: Metric::or_unavailable(Some(MetricValue::Count(0)), "not collected"),
            ..RuntimeTelemetry::default()
        };
        assert_eq!(t.available_count(), 3);
        let lines = t.render_lines();
        assert!(lines.contains("gpu_identity: NVIDIA GeForce RTX 4070"));
        assert!(lines.contains("frame_pacing: 8333 us"));
        assert!(lines.contains("dropped_frames: 0 count"));
        // A metric the runtime did not fill stays unavailable, not 0.
        assert!(lines.contains("gpu_utilization: unavailable(not collected)"));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn it_round_trips_through_serde() {
        let t = RuntimeTelemetry {
            vram_in_use: Metric::available(MetricValue::Mib(4096)),
            gpu_utilization: Metric::available(MetricValue::Percent(88.0)),
            ..RuntimeTelemetry::default()
        };
        let json = serde_json::to_string(&t).unwrap();
        let back: RuntimeTelemetry = serde_json::from_str(&json).unwrap();
        assert_eq!(t, back);
        // Unavailable survives the round trip as unavailable, not as a zero.
        assert_eq!(back.cpu_frame_prep, Metric::unavailable("not collected"));
    }
}
