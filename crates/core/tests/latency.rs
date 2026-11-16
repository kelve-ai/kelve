//! How long matching takes: a moment's words against 300 lines' examples,
//! on one core, which the hook must do well within its second. In a
//! release build it must take no more than 50 ms
//! (`cargo test --release -p kelve-core --test latency -- --nocapture`);
//! in a debug build, which is many times slower, only that it ends.

#![allow(clippy::unwrap_used, clippy::print_stdout)]

use std::time::{Duration, Instant};

use kelve_core::embed::{self, Vector};
use kelve_core::matching::{self, Matchable};

/// The most matching may take for 300 lines, in a release build.
const BUDGET: Duration = Duration::from_millis(50);

/// A long moment: a person's message of several sentences.
const SAID: &str = "The export's totals are off by a penny again. I think the rounding happens per row; \
can you look at src/export/csv.rs and fix it so it rounds once at the end? Don't change the public API. \
Also the test in billing_spec fails now after my change, and I'm not sure whether that test is still right. \
Ask me before you touch the migrations, and keep the commit small.";

fn percentile(times: &mut [Duration], p: f64) -> Duration {
    times.sort();
    times[((times.len() - 1) as f64 * p).round() as usize]
}

#[test]
fn matching_300_lines_takes_no_more_than_50_ms_on_one_core() {
    // The model reads its files the first time it's used, as the hook's
    // process does.
    let load = Instant::now();
    assert!(embed::ready());
    let load = load.elapsed();
    // 300 lines of 25 examples each: 20 moments, 4 situations, a sentence.
    let texts: Vec<String> = (0..25).map(|i| format!("{SAID} {i}")).collect();
    let base: Vec<Vector> = texts.iter().map(|t| embed::embed(t)).collect();
    let owners: Vec<Matchable<usize>> = (0..300)
        .map(|n| Matchable {
            owner: n,
            examples: base
                .iter()
                .map(|v| {
                    let mut v = *v;
                    v[n % embed::DIM] += 0.01;
                    v
                })
                .collect(),
            floor: matching::FLOOR,
        })
        .collect();
    let ordinary: Vec<Vector> = (0..400).map(|i| base[i % 25]).collect();
    let mut times = Vec::new();
    for _ in 0..40 {
        let start = Instant::now();
        let m = matching::moment(SAID);
        let found = matching::find(&m, &owners, &ordinary);
        times.push(start.elapsed());
        assert!(found.len() <= matching::MOST_FOUND);
    }
    let (p50, p95) = (percentile(&mut times, 0.5), percentile(&mut times, 0.95));
    println!(
        "loading the model: {load:?}; matching a moment of {} clauses against 300 lines: p50 {p50:?}, p95 {p95:?}",
        matching::clauses(SAID).len()
    );
    if cfg!(debug_assertions) {
        assert!(p50 < Duration::from_secs(5));
    } else {
        assert!(p95 <= BUDGET, "p95 {p95:?}, over {BUDGET:?}");
    }
}
