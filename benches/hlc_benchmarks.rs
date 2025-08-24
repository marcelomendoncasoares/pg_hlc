// Benchmarks for HLC operations to ensure performance matches expectations
// Run with: cargo bench

use chrono::{DateTime, Duration, Utc};
use criterion::{black_box, criterion_group, criterion_main, Criterion};
use std::collections::HashMap;

// Mock implementations for benchmarking
#[derive(Debug, Clone)]
struct BenchHlcState {
    date_time: DateTime<Utc>,
    counter: i32,
    node_id: String,
}

impl BenchHlcState {
    fn new(node_id: &str) -> Self {
        Self {
            date_time: DateTime::from_timestamp(0, 0).unwrap(),
            counter: 0,
            node_id: node_id.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BenchHlcTimestamp {
    date_time: String,
    counter: i32,
    node_id: String,
}

impl BenchHlcTimestamp {
    fn new(date_time: DateTime<Utc>, counter: i32, node_id: &str) -> Self {
        Self {
            date_time: date_time.to_rfc3339(),
            counter,
            node_id: node_id.to_string(),
        }
    }

    fn parse(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.rsplitn(3, '-').collect();
        if parts.len() != 3 {
            return Err("Invalid format".to_string());
        }

        let node_id = parts[0].to_string();
        let counter = i32::from_str_radix(parts[1], 16).map_err(|_| "Invalid counter")?;
        let date_time = parts[2].to_string();

        DateTime::parse_from_rfc3339(&date_time).map_err(|_| "Invalid datetime")?;

        Ok(Self {
            date_time,
            counter,
            node_id,
        })
    }

    fn to_string(&self) -> String {
        format!("{}-{:04X}-{}", self.date_time, self.counter, self.node_id)
    }

    fn get_datetime(&self) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(&self.date_time)
            .unwrap()
            .with_timezone(&Utc)
    }
}

impl PartialOrd for BenchHlcTimestamp {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for BenchHlcTimestamp {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let self_dt = self.get_datetime();
        let other_dt = other.get_datetime();

        match self_dt.cmp(&other_dt) {
            std::cmp::Ordering::Equal => match self.counter.cmp(&other.counter) {
                std::cmp::Ordering::Equal => self.node_id.cmp(&other.node_id),
                other => other,
            },
            other => other,
        }
    }
}

// Benchmark functions
fn benchmark_parse(c: &mut Criterion) {
    let hlc_strings = vec![
        "2001-09-09T01:46:40.000Z-0042-node1",
        "2021-12-25T10:30:45.123456Z-FFFF-very-long-node-identifier",
        "1970-01-01T00:00:00.000Z-0000-x",
        "2023-06-15T14:22:33.999999Z-7A3B-production-server-01",
        "2024-01-01T00:00:00.000001Z-0001-test",
    ];

    c.bench_function("hlc_parse", |b| {
        b.iter(|| {
            for hlc_str in &hlc_strings {
                black_box(BenchHlcTimestamp::parse(hlc_str).unwrap());
            }
        })
    });
}

fn benchmark_to_string(c: &mut Criterion) {
    let hlcs = vec![
        BenchHlcTimestamp::new(Utc::now(), 0x42, "node1"),
        BenchHlcTimestamp::new(Utc::now(), 0xFFFF, "very-long-node-identifier"),
        BenchHlcTimestamp::new(DateTime::from_timestamp(0, 0).unwrap(), 0, "x"),
        BenchHlcTimestamp::new(
            Utc::now() + Duration::days(365),
            0x7A3B,
            "production-server-01",
        ),
        BenchHlcTimestamp::new(Utc::now() - Duration::days(100), 1, "test"),
    ];

    c.bench_function("hlc_to_string", |b| {
        b.iter(|| {
            for hlc in &hlcs {
                black_box(hlc.to_string());
            }
        })
    });
}

fn benchmark_comparison(c: &mut Criterion) {
    let base_time = Utc::now();
    let hlcs = vec![
        BenchHlcTimestamp::new(base_time, 0, "a"),
        BenchHlcTimestamp::new(base_time, 1, "a"),
        BenchHlcTimestamp::new(base_time + Duration::milliseconds(1), 0, "a"),
        BenchHlcTimestamp::new(base_time, 0, "b"),
        BenchHlcTimestamp::new(base_time, 0, "aa"),
    ];

    c.bench_function("hlc_comparison", |b| {
        b.iter(|| {
            for i in 0..hlcs.len() {
                for j in 0..hlcs.len() {
                    if i != j {
                        black_box(hlcs[i].cmp(&hlcs[j]));
                    }
                }
            }
        })
    });
}

fn benchmark_increment_logic(c: &mut Criterion) {
    let current_time = Utc::now();
    let wall_times = vec![
        current_time - Duration::milliseconds(10),
        current_time,
        current_time + Duration::milliseconds(10),
    ];

    c.bench_function("hlc_increment_logic", |b| {
        b.iter(|| {
            let mut state = BenchHlcState::new("test");
            state.date_time = current_time;
            state.counter = 5;

            for wall_time in &wall_times {
                let (_new_time, _new_counter) = if *wall_time > state.date_time {
                    (*wall_time, 0)
                } else {
                    (state.date_time, state.counter + 1)
                };
                black_box((_new_time, _new_counter));
            }
        })
    });
}

fn benchmark_merge_logic(c: &mut Criterion) {
    let current_time = Utc::now();
    let local_state = BenchHlcState {
        date_time: current_time,
        counter: 5,
        node_id: "local".to_string(),
    };

    let remotes = vec![
        BenchHlcTimestamp::new(current_time - Duration::milliseconds(10), 10, "remote1"),
        BenchHlcTimestamp::new(current_time, 3, "remote2"),
        BenchHlcTimestamp::new(current_time, 7, "remote3"),
        BenchHlcTimestamp::new(current_time + Duration::milliseconds(10), 0, "remote4"),
    ];

    c.bench_function("hlc_merge_logic", |b| {
        b.iter(|| {
            for remote in &remotes {
                let should_keep_local = remote.get_datetime() < local_state.date_time
                    || (remote.get_datetime() == local_state.date_time
                        && remote.counter <= local_state.counter);
                black_box(should_keep_local);
            }
        })
    });
}

fn benchmark_state_management(c: &mut Criterion) {
    c.bench_function("hlc_state_management", |b| {
        b.iter(|| {
            let mut states: HashMap<String, BenchHlcState> = HashMap::new();

            // Simulate accessing multiple nodes
            for i in 0..100 {
                let node_id = format!("node-{}", i);
                let _state = states
                    .entry(node_id.clone())
                    .or_insert_with(|| BenchHlcState::new(&node_id));
                black_box(_state);
            }
        })
    });
}

fn benchmark_round_trip(c: &mut Criterion) {
    let hlc_strings = vec![
        "2001-09-09T01:46:40.000Z-0042-node1",
        "2021-12-25T10:30:45.123456Z-FFFF-production-server-01",
        "1970-01-01T00:00:00.000Z-0000-test",
    ];

    c.bench_function("hlc_round_trip", |b| {
        b.iter(|| {
            for hlc_str in &hlc_strings {
                let parsed = BenchHlcTimestamp::parse(hlc_str).unwrap();
                let regenerated = parsed.to_string();
                let reparsed = BenchHlcTimestamp::parse(&regenerated).unwrap();
                black_box(reparsed);
            }
        })
    });
}

fn benchmark_sorting(c: &mut Criterion) {
    let base_time = Utc::now();
    let mut hlcs = vec![];

    // Create a large number of HLCs with various timestamps
    for i in 0..1000 {
        let time_offset = Duration::milliseconds((i % 100) as i64);
        let counter = (i % 65536) as i32;
        let node_id = format!("node-{}", i % 10);

        hlcs.push(BenchHlcTimestamp::new(
            base_time + time_offset,
            counter,
            &node_id,
        ));
    }

    c.bench_function("hlc_sorting", |b| {
        b.iter(|| {
            let mut hlcs_copy = hlcs.clone();
            hlcs_copy.sort();
            black_box(hlcs_copy);
        })
    });
}

fn benchmark_drift_calculation(c: &mut Criterion) {
    let base_time = Utc::now();
    let test_times = vec![
        base_time - Duration::seconds(30),
        base_time,
        base_time + Duration::seconds(30),
        base_time + Duration::minutes(2),
        base_time - Duration::minutes(2),
    ];

    c.bench_function("hlc_drift_calculation", |b| {
        b.iter(|| {
            for remote_time in &test_times {
                let drift = remote_time.signed_duration_since(base_time);
                let drift_minutes = drift.num_minutes();
                let exceeds_max = drift_minutes > 1;
                black_box(exceeds_max);
            }
        })
    });
}

fn benchmark_counter_formatting(c: &mut Criterion) {
    let counters = vec![0, 1, 15, 255, 4095, 65535];

    c.bench_function("hlc_counter_formatting", |b| {
        b.iter(|| {
            for counter in &counters {
                let formatted = format!("{:04X}", counter);
                black_box(formatted);
            }
        })
    });
}

criterion_group!(
    benches,
    benchmark_parse,
    benchmark_to_string,
    benchmark_comparison,
    benchmark_increment_logic,
    benchmark_merge_logic,
    benchmark_state_management,
    benchmark_round_trip,
    benchmark_sorting,
    benchmark_drift_calculation,
    benchmark_counter_formatting
);

criterion_main!(benches);
