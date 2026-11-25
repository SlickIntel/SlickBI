//! Performance gate: the full plan → query → scene path over one million rows.
//!
//! The engine test measures the aggregation; this measures what a chart actually does. The
//! measured value is a few milliseconds, so the 300 ms budget catches pathological regressions
//! without failing on a busy CI machine.

use std::time::{Duration, Instant};

use slickbi_app::{Session, Shelf};
use slickbi_calc::ParamValue;
use slickbi_engine::{Engine, SourceFormat};
use slickbi_spec::FieldId;

const BUDGET: Duration = Duration::from_millis(300);

#[test]
fn one_million_rows_build_a_scene_in_budget() {
    let parquet = std::env::temp_dir().join(format!(
        "slickbi-app-perf-{}-{}.parquet",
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
    assert!(
        session.scene().is_some(),
        "warm-up scene: {:?}",
        session.error()
    );

    let started = Instant::now();
    session.refresh();
    let elapsed = started.elapsed();

    let scene = session.scene().expect("the timed scene builds");
    let bars = match &scene.series[0].kind {
        slickbi_scene::SeriesKind::Bars(bars) => bars.len(),
        _ => 0,
    };
    assert_eq!(bars, 100, "one bar per region value");
    assert!(
        elapsed < BUDGET,
        "the one-million-row chart took {elapsed:?}, over the {BUDGET:?} budget"
    );
    eprintln!("one-million-row chart: {elapsed:?}");

    std::fs::remove_file(&parquet).ok();
}
