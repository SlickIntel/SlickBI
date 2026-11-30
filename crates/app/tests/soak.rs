//! Soak harnesses for the long-session release checks.
//!
//! BI work is bursty, not eight hours of continuous chart building. The gates are:
//!
//! 1. **20,000 chart rebuilds with periodic report renders and save/reopen cycles** — the stress
//!    signal for per-query leaks. Run with:
//!    ```sh
//!    SLICKBI_SOAK_CYCLES=20000 cargo test --release -p slickbi-app --test soak \
//!      -- --ignored --nocapture
//!    ```
//! 2. **A two-hour intermittent session** — 30-second bursts of chart/report work separated by
//!    30-second idle periods, a save/reopen every ten minutes. Run with:
//!    ```sh
//!    SLICKBI_SOAK_SECONDS=7200 cargo test --release -p slickbi-app --test soak \
//!      -- --ignored a_two_hour --nocapture
//!    ```
//!
//! Both warm up first, then assert resident memory grows less than 10% and stays under 1 GB.

use std::time::{Duration, Instant};

use slickbi_app::{Session, Shelf};
use slickbi_calc::ParamValue;
use slickbi_engine::{Engine, SourceFormat};
use slickbi_spec::FieldId;

const MEMORY_BUDGET_KB: u64 = 1_048_576; // 1 GB

#[test]
#[ignore = "release stress; run with --release -- --ignored"]
fn twenty_thousand_chart_rebuilds_stay_within_the_memory_budget() {
    let cycles: u64 = std::env::var("SLICKBI_SOAK_CYCLES")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(20_000);
    let (mut session, parquet, project) = setup();
    let warm = (cycles / 2).max(1);

    for index in 0..warm {
        session.refresh();
        if index.is_multiple_of(100) {
            render(&session);
        }
        if index.is_multiple_of(2_000) {
            save_and_reopen(&mut session, &project);
        }
    }
    let baseline = resident_kb().expect("samples memory");
    let started = Instant::now();
    let mut peak = baseline;
    for index in warm..cycles {
        session.refresh();
        if index.is_multiple_of(100) {
            render(&session);
        }
        if index.is_multiple_of(2_000) {
            save_and_reopen(&mut session, &project);
        }
        if index.is_multiple_of(500) {
            peak = peak.max(resident_kb().unwrap_or(0));
        }
    }
    peak = peak.max(resident_kb().unwrap_or(0));
    report_and_assert("20,000-cycle stress", baseline, peak, started.elapsed());
    cleanup(&parquet, &project);
}

#[test]
#[ignore = "release soak; run with --release -- --ignored a_two_hour"]
fn a_two_hour_intermittent_session_stays_within_the_memory_budget() {
    let seconds: u64 = std::env::var("SLICKBI_SOAK_SECONDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(7_200);
    let (mut session, parquet, project) = setup();
    let total = Duration::from_secs(seconds);
    let started = Instant::now();
    let warmup = Duration::from_secs((seconds / 2).min(600));

    while started.elapsed() < warmup {
        session.refresh();
        render(&session);
    }
    let baseline = resident_kb().expect("samples memory");
    let mut peak = baseline;
    let mut iterations = 0u64;
    let mut next_save = Instant::now() + Duration::from_secs(600);
    let burst = Duration::from_secs(30);
    let idle = Duration::from_secs(30);

    while started.elapsed() < total {
        // A burst of real chart/report work.
        let burst_end = (Instant::now() + burst).min(started + total);
        while Instant::now() < burst_end && started.elapsed() < total {
            session.refresh();
            iterations += 1;
            if iterations.is_multiple_of(100) {
                render(&session);
                peak = peak.max(resident_kb().unwrap_or(0));
            }
        }
        // Then the user leaves the report open for a while.
        let idle_end = (Instant::now() + idle).min(started + total);
        while Instant::now() < idle_end && started.elapsed() < total {
            std::thread::sleep(Duration::from_secs(1));
        }
        if Instant::now() >= next_save && started.elapsed() < total {
            save_and_reopen(&mut session, &project);
            next_save = Instant::now() + Duration::from_secs(600);
        }
    }
    let final_rss = resident_kb().expect("samples memory");
    peak = peak.max(final_rss);
    eprintln!("two-hour session: {iterations} chart rebuilds in {total:?}");
    report_and_assert(
        "2-hour intermittent session",
        baseline,
        peak,
        started.elapsed(),
    );
    cleanup(&parquet, &project);
}

fn setup() -> (Session, std::path::PathBuf, std::path::PathBuf) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let parquet = std::env::temp_dir().join(format!("slickbi-soak-{stamp}.parquet"));
    let project = std::env::temp_dir().join(format!("slickbi-soak-{stamp}"));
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
    (session, parquet, project)
}

fn render(session: &Session) {
    let scene = session.scene().expect("the chart scene builds");
    let png = slickbi_render::render_png(scene, 1.0).expect("renders the chart");
    assert!(png.len() > 100, "the PNG has content");
}

fn save_and_reopen(session: &mut Session, project: &std::path::Path) {
    session.save(project).expect("saves the workbook");
    let mut reopened = Session::new();
    reopened.open(project).expect("reopens the saved workbook");
    assert!(reopened.scene().is_some(), "the reopened chart builds");
}

fn report_and_assert(label: &str, baseline: u64, peak: u64, elapsed: Duration) {
    let growth = (peak as f64 / baseline as f64 - 1.0) * 100.0;
    eprintln!(
        "{label}: {elapsed:?}; baseline {:.1} MB, peak {:.1} MB, growth {growth:.2}%",
        baseline as f64 / 1024.0,
        peak as f64 / 1024.0
    );
    assert!(
        growth < 10.0,
        "{label}: memory grew {growth:.2}% (baseline {baseline} KB, peak {peak} KB)"
    );
    assert!(
        peak < MEMORY_BUDGET_KB,
        "{label}: peak RSS {peak} KB is over the 1 GB budget"
    );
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

fn cleanup(parquet: &std::path::Path, project: &std::path::Path) {
    std::fs::remove_file(parquet).ok();
    std::fs::remove_dir_all(project).ok();
}
