use std::env;

pub(crate) struct Settings {
    pub(crate) warmup: usize,
    pub(crate) samples: usize,
}

impl Settings {
    pub(crate) fn read() -> Option<Self> {
        // Cargo also runs custom harnesses under
        // cargo test --all-targets.
        if !env::args().any(|a| a == "--bench") {
            return None;
        }

        let (warmup, samples) = if env::args().any(|a| a == "--quick") {
            (16, 32)
        } else {
            (64, 256)
        };

        println!("case,metric,samples,batch,p50_ns,p95_ns,p99_ns");

        Some(Self { warmup, samples })
    }
}

/// Calculate nearest-rank percentiles.
///
/// Each value is the total elapsed time of a single batch.
pub(crate) fn report(case: &str, metric: &str, batch: usize, ns: &mut [u128]) {
    ns.sort_unstable();

    let n = ns.len();

    let p = |q: usize| ns[(q * n).div_ceil(100) - 1] / batch as u128;

    println!("{case},{metric},{n},{batch},{},{},{}", p(50), p(95), p(99),);
}
