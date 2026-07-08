// Server-side latency aggregation for loadgen (--server-stats).
// Measures service time from recv-complete to send-complete (microseconds).

use std::collections::BTreeMap;
use std::f32::INFINITY;
use std::sync::{Arc, Mutex, Once};

/// Thread-safe aggregator shared by all connection workers.
pub struct ServerStatsAggregator {
    inner: Mutex<WindowStats>,
}

/// One reporting window; cleared after each print_and_reset().
struct WindowStats {
    /// Exact latency (us) -> occurrence count (histogram).
    buckets: BTreeMap<u64, usize>,
    count: usize,
}

impl ServerStatsAggregator {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(WindowStats {
                buckets: BTreeMap::new(),
                count: 0,
            }),
        })
    }

    /// Called once per completed request from socket_worker.
    pub fn record(&self, latency_us: u64) {
        let mut w = self.inner.lock().unwrap();
        *w.buckets.entry(latency_us).or_insert(0) += 1;
        w.count += 1;
    }

    /// Print percentiles for the current window, then reset.
    pub fn print_and_reset(&self) {
        let mut w = self.inner.lock().unwrap();
        if w.count == 0 {
            println!("SERVER, 0, 0, -, -, -, -, -, -, -");
            return;
        }
        print_window(&w.buckets, w.count);
        w.buckets.clear();
        w.count = 0;
    }
}

/// Same percentile logic as client process_result_final in main.rs.
fn percentile(buckets: &BTreeMap<u64, usize>, count: usize, p: f32) -> f32 {
    let idx = (count as f32 * p / 100.0) as usize;
    if idx >= count {
        return INFINITY;
    }
    let mut seen = 0;
    for (k, v) in buckets {
        seen += v;
        if seen >= idx {
            return *k as f32;
        }
    }
    INFINITY
}

/// One line of output per interval (aligned with client latency table).
fn print_window(buckets: &BTreeMap<u64, usize>, count: usize) {
    static HEADER: Once = Once::new();
    HEADER.call_once(|| {
        println!(
            "ServerStats(mlx5_hw), Requests, Min, Median, 90th, 99th, 99.9th, 99.99th, Max"
        );
    });

    let min = percentile(buckets, count, 0.0);
    let med = percentile(buckets, count, 50.0);
    let p90 = percentile(buckets, count, 90.0);
    let p99 = percentile(buckets, count, 99.0);
    let p999 = percentile(buckets, count, 99.9);
    let p9999 = percentile(buckets, count, 99.99);
    let max = buckets.keys().next_back().copied().unwrap_or(0) as f32;
    println!(
        "server, {count}, {min:.1}, {med:.1}, {p90:.1}, {p99:.1}, {p999:.1}, {p9999:.1}, {max:.1}"
    );
}
