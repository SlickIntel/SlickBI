//! A generated example must save to `.scz` and open offline with the same content.

use slickbi_app::Session;
use slickbi_examples::{ExampleId, Scale};

#[test]
fn a_multi_table_example_round_trips() {
    let mut session = Session::new();
    session
        .load_example(ExampleId::Ds01, Scale::Test)
        .expect("example loads");
    let path = std::env::temp_dir().join(format!(
        "slickbi-example-roundtrip-{}.scz",
        std::process::id()
    ));
    session.save(&path).expect("example saves");
    let mut reopened = Session::new();
    reopened.open(&path).expect("example reopens");
    assert_eq!(
        reopened.workbook().models.len(),
        session.workbook().models.len()
    );
    assert_eq!(
        reopened.workbook().worksheets.len(),
        session.workbook().worksheets.len()
    );
    assert_eq!(
        reopened.workbook().reports.len(),
        session.workbook().reports.len()
    );
    let id = reopened.workbook().worksheets[0].id.clone();
    assert!(
        reopened
            .scene_for(&id, (700.0, 420.0))
            .expect("scene builds")
            .is_some(),
        "the first worksheet has a scene"
    );
    std::fs::remove_file(path).ok();
}
