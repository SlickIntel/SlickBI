//! Soak harness for the 8-hour release gate.
//!
//! Ignored by default. Run it on the release machine with the full duration:
//!
//! ```sh
//! SLICKBI_SOAK_SECONDS=28800 cargo test --release -p slickbi-app --test soak \
//!   -- --ignored --nocapture
//! ```
//!
//! It creates a one-million-row Parquet, builds the chart repeatedly and samples resident memory.
//! The acceptance is less than 10% growth after warm-up over eight hours. A short run
//! (`SLICKBI_SOAK_SECONDS=120`) is a useful smoke test that the harness itself works.

use std::time::{Duration, Instant};

use slickbi_app::{Session, Shelf};
use slickbi_calc::ParamValue;
use slickbi_engine::{Engine, SourceFormat};
use slickbi_spec::FieldId;

#[test]
#[ignore = "8-hour release soak; run with --release -- --ignored"]
fn a_million_row_chart_stays_within_the_memory_budget() {
    let seconds: u64 = std::env::var("SLICKBI_SOAK_SECONDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(28_800);
    let parquet = std::env::temp_dir().join(format!(
        "slickbi-soak-{}-{}.parquet",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    {
        let engine = Engine::open().expect("opens");
        engine
            .execute(
                "COPY (SELECT (i % 100)::VARCHAR AS region, (i * 0.5)::DOUBLE AS amount \
                 FROM range(1000000) t(i)) TO ? (FORMAT PARQUET)",
                &[ParamValue::Text(parquet.to_string_lossy().into_owned())],
            )
            .expect("writes the fixture");
    }

    let mut session = Session::new();
    session
        .load_file(&parquet, SourceFormat::Parquet)
        .expect("loads the fixture");
    session.assign(Shelf::X, &FieldId::new("region"));
    session.assign(Shelf::Y, &FieldId::new("amount"));

    // Warm up so the baseline is steady-state memory, not first-query and allocator growth.
    // Ten minutes on the 8-hour run, half the run on a short smoke.
    let warmup = Duration::from_secs((seconds / 2).min(600));
    let warm_started = Instant::now();
    while warm_started.elapsed() < warmup {
        session.refresh();
    }
    let baseline = resident_kb().expect("samples memory");
    let started = Instant::now();
    let measure_for = Duration::from_secs(seconds.saturating_sub(warmup.as_secs()));
    let mut iterations = 0u64;
    let mut peak = baseline;
    while started.elapsed() < measure_for {
        session.refresh();
        iterations += 1;
        if iterations.is_multiple_of(100)
            && let Some(rss) = resident_kb()
        {
            peak = peak.max(rss);
            eprintln!(
                "soak: {:>6.1}s, {iterations} charts, RSS {:.1} MB (baseline {:.1} MB)",
                started.elapsed().as_secs_f64(),
                rss as f64 / 1024.0,
                baseline as f64 / 1024.0
            );
        }
    }
    let final_rss = resident_kb().expect("samples memory");
    peak = peak.max(final_rss);
    let growth = (final_rss as f64 / baseline as f64 - 1.0) * 100.0;
    eprintln!(
        "soak complete: {iterations} charts in {:?}; final RSS {:.1} MB, peak {:.1} MB, growth {growth:.2}%",
        started.elapsed(),
        final_rss as f64 / 1024.0,
        peak as f64 / 1024.0,
    );
    assert!(
        growth < 10.0,
        "memory grew {growth:.2}% (baseline {baseline} KB, final {final_rss} KB), over 10%"
    );

    std::fs::remove_file(&parquet).ok();
}

fn resident_kb() -> Option<u64> {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}
