#![no_std]

extern crate alloc;
extern crate probe_runtime;

use alloc::vec::Vec;

wit_bindgen::generate!({
    world: "metric-plugin",
    path: "../../../../../../wit",
});

use exports::codeint::plugin::metric::{CodeModel, Guest, Measurement};

struct V2MetricProbe;

export!(V2MetricProbe);

impl Guest for V2MetricProbe {
    probe_runtime::metric_metadata!(
        "v2_metric",
        "V2 metric",
        "Reports Metric version 2 to test external Metric version upgrades",
        2
    );

    fn measure(_model: CodeModel) -> Measurement {
        Measurement {
            ratio: 0.0,
            numerator: 0.0,
            denominator: 0.0,
            findings: Vec::new(),
        }
    }
}
