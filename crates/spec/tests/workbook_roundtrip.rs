//! Fixture construction and the contract the workbook format must satisfy.

use std::collections::BTreeMap;

use slickbi_spec::{
    Agg, Canvas, Channel, ChartElement, Column, Connection, ConnectionKind, DataModel, DataType,
    Element, ElementId, ElementKind, Encoding, FORMAT_VERSION, Field, FieldFormat, FieldId,
    FieldSource, Filter, FilterOp, Mark, NamedQuery, Overrides, ParamId, Parameter, QueryId, Rect,
    Report, ReportId, ReportTarget, Role, Scalar, Table, TextAlign, TextElement, Theme,
    ValidationError, Workbook, WorkbookId, WorkbookMeta, Worksheet, WorksheetId,
};

fn column(id: &str, data_type: DataType) -> Column {
    Column {
        id: id.into(),
        name: id.into(),
        data_type,
        nullable: false,
    }
}

fn field(id: &str, name: &str, column: &str, role: Role, data_type: DataType) -> Field {
    Field {
        id: id.into(),
        name: name.into(),
        table: "sales".into(),
        source: FieldSource::Column {
            column: column.into(),
        },
        role,
        data_type,
        format: None,
        hidden: false,
        folder: None,
        description: None,
    }
}

fn worksheet(id: &str, name: &str, mark: Mark) -> Worksheet {
    Worksheet {
        id: id.into(),
        name: name.into(),
        model: "model-sales".into(),
        mark,
        encoding: Encoding {
            x: Some(Channel {
                field: "f-region".into(),
                agg: Agg::None,
                title: None,
                scale: None,
            }),
            y: Some(Channel {
                field: "f-amount".into(),
                agg: Agg::Sum,
                title: None,
                scale: None,
            }),
            ..Encoding::default()
        },
        transforms: Vec::new(),
        filters: Vec::new(),
        scales: Vec::new(),
        sort: Vec::new(),
        limit: None,
        description: None,
    }
}

fn chart_element(id: &str, x: f64, worksheet: &str) -> Element {
    Element {
        id: ElementId::new(id),
        frame: Rect {
            x,
            y: 80.0,
            width: 560.0,
            height: 320.0,
        },
        kind: ElementKind::Chart {
            chart: ChartElement {
                worksheet: WorksheetId::new(worksheet),
                title: Some("Revenue".into()),
                overrides: Overrides {
                    show_legend: Some(false),
                    ..Overrides::default()
                },
            },
        },
    }
}

/// Builds a workbook that exercises every part of the document model.
pub fn sample_workbook() -> Workbook {
    let connection = Connection {
        id: "conn-sales".into(),
        name: "Sales file".into(),
        kind: ConnectionKind::Csv,
        location: "sales.csv".into(),
        read_only: false,
        options: BTreeMap::new(),
    };

    let table = Table {
        id: "sales".into(),
        name: "sales".into(),
        columns: vec![
            column("region", DataType::Text),
            column("month", DataType::Date),
            column("amount", DataType::Number),
        ],
    };

    let model = DataModel {
        id: "model-sales".into(),
        name: "Sales".into(),
        tables: vec![table],
        fields: vec![
            field(
                "f-region",
                "Region",
                "region",
                Role::Dimension,
                DataType::Text,
            ),
            field("f-month", "Month", "month", Role::Dimension, DataType::Date),
            field(
                "f-amount",
                "Amount",
                "amount",
                Role::Measure,
                DataType::Number,
            ),
        ],
        relationships: Vec::new(),
    };

    let worksheets = vec![
        worksheet("ws-revenue", "Revenue by region", Mark::Bar),
        worksheet("ws-trend", "Monthly trend", Mark::Line),
    ];

    let report = Report {
        id: ReportId::new("report-annual"),
        name: "Annual review".into(),
        target: ReportTarget::Screen,
        theme: None,
        canvas: Canvas::standard(),
        elements: vec![
            Element {
                id: ElementId::new("el-title"),
                frame: Rect {
                    x: 40.0,
                    y: 20.0,
                    width: 1200.0,
                    height: 48.0,
                },
                kind: ElementKind::Text {
                    text: TextElement {
                        markdown: "# Annual review".into(),
                        align: TextAlign::Left,
                        style: None,
                    },
                },
            },
            chart_element("el-revenue", 40.0, "ws-revenue"),
            chart_element("el-trend", 640.0, "ws-trend"),
        ],
    };

    Workbook {
        format_version: slickbi_spec::FORMAT_VERSION,
        id: WorkbookId::new("book-annual"),
        meta: WorkbookMeta::new("Annual review"),
        connections: vec![connection],
        models: vec![model],
        worksheets,
        reports: vec![report],
        parameters: vec![],
        queries: vec![],
        theme: Some(Theme::light()),
    }
}

#[test]
fn sample_workbook_is_valid() {
    sample_workbook().validate().expect("sample must be valid");
}

#[test]
fn workbook_round_trips_through_json_with_identical_semantics() {
    let workbook = sample_workbook();
    let json = workbook.to_json_string().expect("serialise");
    let loaded = Workbook::load_str(&json).expect("load");

    assert_eq!(loaded, workbook);
    assert_eq!(loaded.worksheets.len(), 2);
    assert_eq!(loaded.reports.len(), 1);
    assert_eq!(loaded.reports[0].elements.len(), 3);
}

#[test]
fn report_references_resolve_to_worksheets() {
    let workbook = sample_workbook();
    let referenced = workbook.reports[0].referenced_worksheets();
    let ids: Vec<&str> = referenced.iter().map(|id| id.as_str()).collect();
    assert_eq!(ids, vec!["ws-revenue", "ws-trend"]);
}

#[test]
fn referencing_reports_finds_every_user_of_a_worksheet() {
    let workbook = sample_workbook();
    let reports = workbook.referencing_reports(&WorksheetId::new("ws-trend"));
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].id.as_str(), "report-annual");

    let unused = workbook.referencing_reports(&WorksheetId::new("ws-missing"));
    assert!(unused.is_empty());
}

#[test]
fn a_report_can_outlive_its_worksheet() {
    let mut workbook = sample_workbook();
    workbook
        .worksheets
        .retain(|ws| ws.id.as_str() != "ws-trend");

    // Deleting a worksheet must not make the report invalid: the report keeps its reference and
    // the product renders a placeholder (T05, ARCHITECTURE.md: "a missing worksheet resolves to a
    // placeholder element, not an error state that destroys the report").
    workbook
        .validate()
        .expect("a dangling report reference is allowed");

    let ids: Vec<&str> = workbook.reports[0]
        .referenced_worksheets()
        .iter()
        .map(|id| id.as_str())
        .collect();
    assert!(ids.contains(&"ws-trend"), "the reference survives: {ids:?}");
}

#[test]
fn duplicate_worksheet_ids_are_rejected() {
    let mut workbook = sample_workbook();
    let mut duplicate = workbook.worksheets[0].clone();
    duplicate.name = "Duplicate".into();
    workbook.worksheets.push(duplicate);

    let error = workbook.validate().expect_err("must fail");
    assert_eq!(
        error,
        ValidationError::DuplicateId {
            entity: "worksheet",
            id: "ws-revenue".into(),
        }
    );
}

#[test]
fn a_field_without_its_table_is_rejected() {
    let mut workbook = sample_workbook();
    workbook.models[0].tables.clear();

    let error = workbook.validate().expect_err("must fail");
    match error {
        ValidationError::UnknownTable { field, table, .. } => {
            assert_eq!(field, "f-region");
            assert_eq!(table, "sales");
        }
        other => panic!("expected an unknown table, got {other:?}"),
    }
}

#[test]
fn a_worksheet_using_an_unknown_field_is_rejected() {
    let mut workbook = sample_workbook();
    workbook.worksheets[0].encoding.y = Some(Channel {
        field: "f-nope".into(),
        agg: Agg::Sum,
        title: None,
        scale: None,
    });

    let error = workbook.validate().expect_err("must fail");
    assert_eq!(
        error,
        ValidationError::UnknownField {
            worksheet: "ws-revenue".into(),
            field: "f-nope".into(),
        }
    );
}

#[test]
fn load_rejects_a_document_that_breaks_invariants() {
    let mut workbook = sample_workbook();
    // Two worksheets with the same id is an invariant violation.
    let duplicate = workbook.worksheets[0].clone();
    workbook.worksheets.push(duplicate);

    let json = workbook.to_json_string().expect("serialise");
    let error = Workbook::load_str(&json).expect_err("must fail");
    assert!(matches!(
        error,
        slickbi_spec::FormatError::Invalid(ValidationError::DuplicateId {
            entity: "worksheet",
            ..
        })
    ));
}

#[test]
fn unknown_fields_are_rejected_so_typos_never_load_silently() {
    let workbook = sample_workbook();
    let json = workbook.to_json_string().expect("serialise");
    let mut value: serde_json::Value = serde_json::from_str(&json).expect("parse");
    value["worksheets"][0]["encodings"] = serde_json::json!({});

    let error = Workbook::from_json_str(&value.to_string()).expect_err("must fail");
    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn the_schema_describes_the_document_it_serialises() {
    let schema = slickbi_spec::workbook_schema();
    assert_eq!(schema["title"], "Workbook");
    assert!(schema["properties"]["worksheets"].is_object());
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );

    let defs = &schema["$defs"];
    for definition in ["Worksheet", "Report", "DataModel", "Connection"] {
        assert!(
            defs.get(definition).is_some_and(|value| value.is_object()),
            "schema is missing a definition for {definition}"
        );
    }
}

#[test]
fn the_schema_validates_the_workbook_it_serialises() {
    let workbook = sample_workbook();
    let schema = slickbi_spec::workbook_schema();
    let validator = jsonschema::validator_for(&schema).expect("the schema compiles");
    let instance = serde_json::to_value(&workbook).expect("the workbook serialises");

    let errors: Vec<String> = validator
        .iter_errors(&instance)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "schema errors: {errors:?}");
}

#[test]
fn the_committed_schema_matches_the_generated_one() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/workbook.schema.json"
    );
    let committed: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the schema file is committed"))
            .expect("the schema file is JSON");
    assert_eq!(committed, slickbi_spec::workbook_schema());
}

#[test]
fn a_parameter_and_a_filter_binding_round_trip() {
    let parameter = Parameter {
        id: ParamId::new("param_1"),
        name: "Region".into(),
        data_type: DataType::Text,
        value: Scalar::Text("EMEA".into()),
    };
    let mut book = sample_workbook();
    book.parameters.push(parameter.clone());

    let json = serde_json::to_string(&book).expect("serialize");
    let back: Workbook = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back.parameters, vec![parameter]);

    let filter = Filter {
        field: "region".into(),
        op: FilterOp::Equal,
        values: vec![],
        parameter: Some(ParamId::new("param_1")),
    };
    let json = serde_json::to_string(&filter).expect("serialize");
    let back: Filter = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(back, filter);
}

#[test]
fn a_filter_must_bind_an_existing_parameter() {
    let mut book = sample_workbook();
    let field = book.worksheets[0]
        .encoding
        .x
        .as_ref()
        .or(book.worksheets[0].encoding.y.as_ref())
        .expect("the sample has a field")
        .field
        .clone();
    book.worksheets[0].filters.push(Filter {
        field,
        op: FilterOp::Equal,
        values: vec![],
        parameter: Some(ParamId::new("missing")),
    });
    let error = book
        .validate()
        .expect_err("an unknown parameter is refused");
    assert!(matches!(error, ValidationError::UnknownParameter { .. }));

    book.parameters.push(Parameter {
        id: ParamId::new("param_1"),
        name: "Region".into(),
        data_type: DataType::Text,
        value: Scalar::Text("EMEA".into()),
    });
    book.worksheets[0].filters[0].parameter = Some(ParamId::new("param_1"));
    book.validate().expect("the binding now resolves");
}

#[test]
fn duplicate_parameter_names_are_rejected() {
    let mut book = sample_workbook();
    for id in ["param_1", "param_2"] {
        book.parameters.push(Parameter {
            id: ParamId::new(id),
            name: "Rate".into(),
            data_type: DataType::Number,
            value: Scalar::Number(1.0),
        });
    }
    let error = book.validate().expect_err("a duplicate name is refused");
    assert!(matches!(
        error,
        ValidationError::DuplicateParameterName { .. }
    ));
}

#[test]
fn a_0_0_2_workbook_opens_with_todays_defaults() {
    let workbook = Workbook::load_str(include_str!("fixtures/workbook-0.0.2.json"))
        .expect("the older workbook opens");
    assert_eq!(workbook.format_version, slickbi_spec::FORMAT_VERSION);
    assert_eq!(workbook.worksheets.len(), 1);
    assert!(workbook.parameters.is_empty(), "parameters did not exist");

    let region = workbook.models[0]
        .fields
        .iter()
        .find(|field| field.name == "Region")
        .expect("Region");
    assert_eq!(region.id, FieldId::new("region"));
    assert!(region.folder.is_none(), "folder defaults to none");
    assert!(!region.hidden, "hidden defaults to false");
    assert!(region.format.is_none());
    assert!(region.description.is_none());

    let encoding = &workbook.worksheets[0].encoding;
    assert_eq!(
        encoding.x.as_ref().expect("x shelf").field,
        FieldId::new("region")
    );
    assert_eq!(
        encoding.y.as_ref().expect("y shelf").field,
        FieldId::new("amount")
    );
    assert_eq!(encoding.y.as_ref().expect("y shelf").agg, Agg::Sum);
}

#[test]
fn a_corpus_of_twenty_workbook_shapes_round_trips() {
    let filter = |field: &str, op: FilterOp, values: Vec<Scalar>| Filter {
        field: FieldId::new(field),
        op,
        values,
        parameter: None,
    };
    let with_filter = |filter: Filter| {
        let mut book = sample_workbook();
        book.worksheets[0].filters.push(filter);
        book
    };

    let mut corpus: Vec<(&str, Workbook)> = vec![("base", sample_workbook())];
    for (label, mark) in [
        ("bar", Mark::Bar),
        ("line", Mark::Line),
        ("area", Mark::Area),
        ("point", Mark::Point),
        ("rect", Mark::Rect),
        ("pie", Mark::Arc),
        ("donut", Mark::Donut),
        ("kpi", Mark::Text),
        ("table", Mark::Table),
    ] {
        let mut book = sample_workbook();
        book.worksheets[0].mark = mark;
        corpus.push((label, book));
    }
    corpus.push((
        "equal",
        with_filter(filter(
            "f-region",
            FilterOp::Equal,
            vec![Scalar::Text("EMEA".into())],
        )),
    ));
    corpus.push((
        "not-equal",
        with_filter(filter(
            "f-region",
            FilterOp::NotEqual,
            vec![Scalar::Text("EMEA".into())],
        )),
    ));
    corpus.push((
        "in",
        with_filter(filter(
            "f-region",
            FilterOp::In,
            vec![Scalar::Text("EMEA".into()), Scalar::Text("APAC".into())],
        )),
    ));
    corpus.push((
        "contains",
        with_filter(filter(
            "f-region",
            FilterOp::Contains,
            vec![Scalar::Text("EM".into())],
        )),
    ));
    corpus.push((
        "between",
        with_filter(filter(
            "f-amount",
            FilterOp::Between,
            vec![Scalar::Number(1.0), Scalar::Number(10.0)],
        )),
    ));
    corpus.push((
        "is-null",
        with_filter(filter("f-region", FilterOp::IsNull, vec![])),
    ));

    let mut sorted = sample_workbook();
    sorted.worksheets[0].sort.push(slickbi_spec::SortKey {
        field: FieldId::new("f-amount"),
        agg: Agg::Sum,
        descending: true,
    });
    sorted.worksheets[0].limit = Some(50);
    corpus.push(("sort-limit", sorted));

    let mut parameterized = sample_workbook();
    parameterized.parameters.push(Parameter {
        id: ParamId::new("p-region"),
        name: "Region choice".into(),
        data_type: DataType::Text,
        value: Scalar::Text("EMEA".into()),
    });
    parameterized.worksheets[0].filters.push(Filter {
        field: FieldId::new("f-region"),
        op: FilterOp::Equal,
        values: vec![],
        parameter: Some(ParamId::new("p-region")),
    });
    corpus.push(("parameter-filter", parameterized));

    let mut presented = sample_workbook();
    presented.models[0].fields[0].folder = Some("Geography".into());
    presented.models[0].fields[1].hidden = true;
    presented.models[0].fields[2].format = Some(FieldFormat::Number {
        decimals: 2,
        thousands: true,
        currency: Some("$".into()),
    });
    presented.models[0].fields[0].description = Some("Sales region".into());
    corpus.push(("presentation", presented));

    let mut reported = sample_workbook();
    reported.reports[0].theme = Some("slate".into());
    if let ElementKind::Chart { chart } = &mut reported.reports[0].elements[1].kind {
        chart.overrides.show_axes = Some(false);
        chart.overrides.padding = Some(8.0);
    }
    corpus.push(("report-overrides", reported));

    assert_eq!(corpus.len(), 20, "the corpus has twenty shapes");
    for (label, book) in &corpus {
        book.validate()
            .unwrap_or_else(|error| panic!("{label}: {error}"));
        let json = book.to_json_string().expect("serialises");
        let back = Workbook::load_str(&json).unwrap_or_else(|error| panic!("{label}: {error}"));
        assert_eq!(&back, book, "{label} round-trips without changing");
    }
}

#[test]
fn malformed_workbooks_are_refused() {
    let base = serde_json::to_value(sample_workbook()).expect("json");

    let mut missing_version = base.clone();
    missing_version
        .as_object_mut()
        .expect("object")
        .remove("format_version");
    assert!(Workbook::from_json_str(&missing_version.to_string()).is_err());

    let mut unknown = base.clone();
    unknown["unexpected"] = serde_json::json!(true);
    assert!(Workbook::from_json_str(&unknown.to_string()).is_err());

    let mut duplicate = sample_workbook();
    duplicate.worksheets[1].id = duplicate.worksheets[0].id.clone();
    assert!(
        matches!(
            duplicate.validate(),
            Err(ValidationError::DuplicateId { .. })
        ),
        "duplicate worksheet ids are refused"
    );

    let mut unknown_model = sample_workbook();
    unknown_model.worksheets[0].model = "missing".into();
    assert!(
        matches!(
            unknown_model.validate(),
            Err(ValidationError::UnknownModel { .. })
        ),
        "a missing model is refused"
    );

    let mut unknown_parameter = sample_workbook();
    unknown_parameter.worksheets[0].filters.push(Filter {
        field: FieldId::new("f-region"),
        op: FilterOp::Equal,
        values: vec![],
        parameter: Some(ParamId::new("missing")),
    });
    assert!(
        matches!(
            unknown_parameter.validate(),
            Err(ValidationError::UnknownParameter { .. })
        ),
        "a missing parameter binding is refused"
    );
}

#[test]
fn a_query_round_trips_with_its_sql_and_name() {
    let mut book = sample_workbook();
    book.queries.push(NamedQuery {
        id: QueryId::new("q1"),
        name: "Top regions".into(),
        sql: "SELECT region\nFROM sales\nORDER BY amount DESC;".into(),
    });

    let json = book.to_json_string().expect("serialise");
    let loaded = Workbook::load_str(&json).expect("load");

    assert_eq!(loaded.queries.len(), 1);
    assert_eq!(loaded.queries[0].name, "Top regions");
    assert_eq!(
        loaded.queries[0].sql,
        "SELECT region\nFROM sales\nORDER BY amount DESC;"
    );
    assert_eq!(loaded.queries[0].id, QueryId::new("q1"));
}

#[test]
fn query_names_must_be_unique_without_regard_to_case() {
    let mut book = sample_workbook();
    for (id, name) in [("q1", "Top regions"), ("q2", "top REGIONS")] {
        book.queries.push(NamedQuery {
            id: QueryId::new(id),
            name: name.into(),
            sql: String::new(),
        });
    }

    match book.validate().expect_err("must fail") {
        ValidationError::DuplicateQueryName { name } => assert_eq!(name, "top REGIONS"),
        other => panic!("expected a duplicate name error, got {other:?}"),
    }
}

#[test]
fn a_query_needs_a_name_and_an_id() {
    let mut book = sample_workbook();
    book.queries.push(NamedQuery {
        id: QueryId::new("q1"),
        name: "   ".into(),
        sql: "SELECT 1;".into(),
    });
    assert!(matches!(
        book.validate(),
        Err(ValidationError::EmptyName {
            entity: "query",
            ..
        })
    ));

    let mut duplicate = sample_workbook();
    duplicate.queries.push(NamedQuery {
        id: QueryId::new("q1"),
        name: "One".into(),
        sql: String::new(),
    });
    duplicate.queries.push(NamedQuery {
        id: QueryId::new("q1"),
        name: "Two".into(),
        sql: String::new(),
    });
    assert!(matches!(
        duplicate.validate(),
        Err(ValidationError::DuplicateId {
            entity: "query",
            ..
        })
    ));
}

#[test]
fn a_version_one_document_migrates_and_gains_no_queries() {
    let json = include_str!("fixtures/workbook-0.0.2.json");
    let book = Workbook::load_str(json).expect("a version 1 workbook still opens");

    assert_eq!(book.format_version, FORMAT_VERSION);
    assert_eq!(FORMAT_VERSION, 2);
    assert!(book.queries.is_empty());
    assert_eq!(book.worksheets.len(), 1);
    assert_eq!(book.worksheets[0].name, "Sheet 1");
}
