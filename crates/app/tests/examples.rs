//! Every launch example must load and build every worksheet and report scene.

use slickbi_app::Session;
use slickbi_examples::{Scale, catalog};

fn check_every_scene(scale: Scale) {
    for info in catalog() {
        let mut session = Session::new();
        session
            .load_example(info.id, scale)
            .unwrap_or_else(|error| panic!("{:?} loads: {error}", info.id));
        let (worksheet_ids, report_count) = {
            let workbook = session.workbook();
            (
                workbook
                    .worksheets
                    .iter()
                    .map(|worksheet| worksheet.id.clone())
                    .collect::<Vec<_>>(),
                workbook.reports.len(),
            )
        };
        for worksheet in worksheet_ids {
            session
                .scene_for(&worksheet, (700.0, 420.0))
                .unwrap_or_else(|error| panic!("{:?} worksheet {worksheet:?}: {error}", info.id));
        }
        for report in 0..report_count {
            let element_count = session.workbook().reports[report].elements.len();
            for element in 0..element_count {
                session
                    .scene_for_element(report, element, (700.0, 420.0), Default::default())
                    .unwrap_or_else(|error| {
                        panic!("{:?} report {report} element {element}: {error}", info.id)
                    });
            }
        }
    }
}

#[test]
fn every_example_builds_every_scene() {
    check_every_scene(Scale::Test);
}

/// A release check: every playable workbook, at the size the gallery loads.
#[test]
#[ignore]
fn every_playable_example_builds_every_scene() {
    check_every_scene(Scale::Playable);
}
