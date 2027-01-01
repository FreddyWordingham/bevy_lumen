//! Read benchmark options and report per-operation timings as CSV.

use std::env;

pub(crate) struct Settings {
    pub(crate) warmup: usize,
    pub(crate) samples: usize,
}

impl Settings {
    pub(crate) fn read() -> Option<Self> {
        // Skip the custom harness when Cargo builds it for `cargo test --all-targets`.
        if !env::args().any(|argument| argument == "--bench") {
            return None;
        }

        let (warmup, samples) = if env::args().any(|argument| argument == "--quick") {
            (16, 32)
        } else {
            (64, 256)
        };

        println!("case,metric,samples,batch,p50_ns,p95_ns,p99_ns");

        Some(Self { warmup, samples })
    }
}

/// Calculate nearest-rank percentiles.
/// Each value is the total elapsed time of a single batch.
pub(crate) fn report(case: &str, metric: &str, batch_size: usize, batch_times_ns: &mut [u128]) {
    batch_times_ns.sort_unstable();

    let sample_count = batch_times_ns.len();
    let percentile = |rank: usize| batch_times_ns[(rank * sample_count).div_ceil(100) - 1] / batch_size as u128;
    println!(
        "{case},{metric},{sample_count},{batch_size},{},{},{}",
        percentile(50),
        percentile(95),
        percentile(99)
    );
}
