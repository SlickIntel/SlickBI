//! The suite contract: every example is complete, consistent and deterministic.

use std::collections::HashSet;

use slickbi_examples::{ExampleId, Scale, build, catalog};

#[test]
fn the_catalog_has_fifteen_distinct_examples() {
    assert_eq!(catalog().len(), 15);
    let ids: HashSet<ExampleId> = catalog().iter().map(|info| info.id).collect();
    assert_eq!(ids.len(), 15);
    let slugs: HashSet<&str> = catalog().iter().map(|info| info.slug).collect();
    assert_eq!(slugs.len(), 15);
    for info in catalog() {
        assert!(!info.name.is_empty());
        assert!(!info.description.is_empty());
        assert!(!info.playable.is_empty());
        assert!(!info.full.is_empty());
    }
}

#[test]
fn every_example_builds_complete_content_at_test_scale() {
    for info in catalog() {
        let example = build(info.id, Scale::Test);
        assert_eq!(example.id, info.id);
        assert!(!example.tables.is_empty(), "{:?} has tables", info.id);
        assert!(
            !example.worksheets.is_empty(),
            "{:?} has worksheets",
            info.id
        );
        assert!(!example.reports.is_empty(), "{:?} has reports", info.id);
        assert!(
            example.worksheets.len() >= 4,
            "{:?} has at least four worksheets",
            info.id
        );
        assert!(
            !example.parameters.is_empty(),
            "{:?} has a parameter",
            info.id
        );

        let models: HashSet<_> = example
            .tables
            .iter()
            .map(|table| table.model.id.clone())
            .collect();
        let table_names: HashSet<_> = example
            .tables
            .iter()
            .flat_map(|table| table.model.tables.iter().map(|table| table.name.clone()))
            .collect();
        assert_eq!(
            table_names.len(),
            example.tables.len(),
            "{:?} has globally unique table names",
            info.id
        );
        let parameters: HashSet<_> = example
            .parameters
            .iter()
            .map(|parameter| parameter.id.clone())
            .collect();
        let worksheets: HashSet<_> = example
            .worksheets
            .iter()
            .map(|worksheet| worksheet.id.clone())
            .collect();

        for table in &example.tables {
            assert_eq!(
                table.model.tables.len(),
                1,
                "{:?} has one table per model",
                info.id
            );
            let model_table = &table.model.tables[0];
            assert_eq!(
                model_table.columns.len(),
                table.columns.len(),
                "{:?} column count",
                info.id
            );
            assert_eq!(
                table.model.fields.len(),
                table.columns.len(),
                "{:?} field count",
                info.id
            );
            assert!(!table.rows.is_empty(), "{:?} rows", info.id);
            for row in &table.rows {
                assert_eq!(row.len(), table.columns.len(), "{:?} row width", info.id);
            }
            let field_ids: HashSet<_> = table
                .model
                .fields
                .iter()
                .map(|field| field.id.clone())
                .collect();
            assert_eq!(
                field_ids.len(),
                table.model.fields.len(),
                "{:?} field ids are unique",
                info.id
            );
        }

        for worksheet in &example.worksheets {
            assert!(
                models.iter().any(|model| model == &worksheet.model),
                "{:?} worksheet {:?} has a model",
                info.id,
                worksheet.id
            );
            let model = example
                .tables
                .iter()
                .find(|table| table.model.id == worksheet.model)
                .map(|table| &table.model)
                .expect("worksheet model is in the example");
            for channel in worksheet.encoding.channels() {
                assert!(
                    model.fields.iter().any(|field| field.id == channel.field),
                    "{:?} worksheet {:?} channel {:?} is a field",
                    info.id,
                    worksheet.id,
                    channel.field
                );
            }
            for filter in &worksheet.filters {
                assert!(
                    model.fields.iter().any(|field| field.id == filter.field),
                    "{:?} worksheet {:?} filter {:?} is a field",
                    info.id,
                    worksheet.id,
                    filter.field
                );
                if let Some(parameter) = &filter.parameter {
                    assert!(
                        parameters.contains(parameter),
                        "{:?} worksheet {:?} filter parameter {:?} exists",
                        info.id,
                        worksheet.id,
                        parameter
                    );
                }
            }
            for sort in &worksheet.sort {
                assert!(
                    model.fields.iter().any(|field| field.id == sort.field),
                    "{:?} worksheet {:?} sort {:?} is a field",
                    info.id,
                    worksheet.id,
                    sort.field
                );
            }
            assert!(
                worksheet.encoding.y.is_some(),
                "{:?} worksheet {:?} has a y channel",
                info.id,
                worksheet.id
            );
        }

        for report in &example.reports {
            for element in &report.elements {
                if let Some(worksheet) = element.worksheet() {
                    assert!(
                        worksheets.contains(worksheet),
                        "{:?} report {:?} element {:?} references a worksheet",
                        info.id,
                        report.id,
                        worksheet
                    );
                }
            }
        }
    }
}

#[test]
fn generation_is_deterministic() {
    for info in catalog() {
        assert_eq!(
            build(info.id, Scale::Test),
            build(info.id, Scale::Test),
            "{:?} is deterministic",
            info.id
        );
    }
}
