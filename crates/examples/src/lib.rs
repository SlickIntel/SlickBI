#![forbid(unsafe_code)]
#![deny(missing_docs)]

//! Deterministic example datasets, models, charts and reports.
//!
//! Every example is generated from a fixed seed. The data is synthetic but shaped: the reports
//! reveal the planted trends documented in `docs/EXAMPLE_DATASETS.md`. `Scale::Test` keeps the
//! suite fast, `Scale::Playable` is what the Start-screen gallery loads, and `Scale::Full` targets
//! the published row counts.

use slickbi_engine::{Cell, StorageType};
use slickbi_spec::{
    Agg, Canvas, Channel, ChartElement, Column, DataModel, DataModelId, DataType, Element,
    ElementId, ElementKind, Encoding, Field, FieldFormat, FieldId, FieldSource, Filter, FilterOp,
    Mark, Overrides, ParamId, Parameter, Rect, Report, ReportId, ReportTarget, Role, Scalar,
    SortKey, Table, TableId, TextAlign, TextElement, Worksheet, WorksheetId,
};

mod corporate;
mod extreme;
mod personal;
mod startup;

/// One of the fifteen launch examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExampleId {
    /// Household ledger.
    Ds01,
    /// Messy bank exports.
    Ds02,
    /// Coffee shop.
    Ds03,
    /// Fitness and sleep.
    Ds04,
    /// Startup pulse.
    Ds05,
    /// E-commerce orders.
    Ds06,
    /// Marketing attribution.
    Ds07,
    /// Support desk.
    Ds08,
    /// Sensor fleet.
    Ds09,
    /// Corporate sales.
    Ds10,
    /// Multi-table sales preview.
    Ds11,
    /// Fortune 100 consumer research.
    Ds12,
    /// Hospital operations.
    Ds13,
    /// Global supply chain.
    Ds14,
    /// Airline operations.
    Ds15,
}

/// Display metadata for one example.
#[derive(Debug, Clone, Copy)]
pub struct ExampleInfo {
    /// The identifier.
    pub id: ExampleId,
    /// A stable file name.
    pub slug: &'static str,
    /// The display name.
    pub name: &'static str,
    /// Tiny, Small, Medium or Extreme.
    pub tier: &'static str,
    /// Who the example is for.
    pub audience: &'static str,
    /// One sentence about the data and the questions it answers.
    pub description: &'static str,
    /// A short description of the playable size.
    pub playable: &'static str,
    /// A short description of the full published size.
    pub full: &'static str,
}

/// Every launch example, in ladder order.
pub const CATALOG: [ExampleInfo; 15] = [
    ExampleInfo {
        id: ExampleId::Ds01,
        slug: "household-ledger",
        name: "Household ledger",
        tier: "Tiny",
        audience: "One person",
        description: "Two years of transactions and daily balances for five accounts: where the money went and how the balance moves between paydays.",
        playable: "5,000 transactions · 3,650 balances",
        full: "5,000 transactions · 3,650 balances",
    },
    ExampleInfo {
        id: ExampleId::Ds02,
        slug: "messy-bank-exports",
        name: "Messy bank exports",
        tier: "Tiny",
        audience: "Anyone importing bank files",
        description: "The household data as a bank or spreadsheet would export it: currency text, slash dates and a formula column.",
        playable: "500 transactions",
        full: "500 transactions in CSV, TSV, XLSX, ODS and Numbers",
    },
    ExampleInfo {
        id: ExampleId::Ds03,
        slug: "coffee-shop",
        name: "Coffee shop",
        tier: "Tiny",
        audience: "A small shop owner",
        description: "Three years of daily sales by category: weekday rhythm, weather and a price rise.",
        playable: "1,000 daily rows",
        full: "1,000 daily rows",
    },
    ExampleInfo {
        id: ExampleId::Ds04,
        slug: "fitness-sleep",
        name: "Fitness & sleep",
        tier: "Tiny",
        audience: "An individual",
        description: "Two years of sleep, resting heart rate, steps and workouts, with a stressful month and a holiday break.",
        playable: "2,000 days",
        full: "2,000 days",
    },
    ExampleInfo {
        id: ExampleId::Ds05,
        slug: "startup-pulse",
        name: "Startup pulse",
        tier: "Small",
        audience: "Founder / ops lead",
        description: "Eighteen months of product events: growth, acquisition channels, MRR, support and churn.",
        playable: "250,000 events",
        full: "250,000 events",
    },
    ExampleInfo {
        id: ExampleId::Ds06,
        slug: "ecommerce-orders",
        name: "E-commerce orders",
        tier: "Small",
        audience: "Small retailer",
        description: "Two years of order lines: revenue, margin, categories, countries and returns.",
        playable: "150,000 lines",
        full: "150,000 lines",
    },
    ExampleInfo {
        id: ExampleId::Ds07,
        slug: "marketing-attribution",
        name: "Marketing attribution",
        tier: "Small",
        audience: "Marketing lead",
        description: "Two years of channel and campaign performance: spend, clicks, signups, CAC and ROAS.",
        playable: "120,000 rows",
        full: "500,000 rows",
    },
    ExampleInfo {
        id: ExampleId::Ds08,
        slug: "support-desk",
        name: "Support desk",
        tier: "Small",
        audience: "Support lead",
        description: "A year of tickets: volume, priority, response time, resolution and satisfaction.",
        playable: "120,000 tickets",
        full: "300,000 tickets",
    },
    ExampleInfo {
        id: ExampleId::Ds09,
        slug: "sensor-fleet",
        name: "Sensor fleet",
        tier: "Medium",
        audience: "Operations / IoT team",
        description: "Fifty machines reporting temperature, pressure, vibration and status, with a drifting device and a firmware change.",
        playable: "200,000 readings",
        full: "5,000,000 readings",
    },
    ExampleInfo {
        id: ExampleId::Ds10,
        slug: "corporate-sales",
        name: "Corporate sales",
        tier: "Medium",
        audience: "Sales ops, CFO",
        description: "Three years of order lines across regions, reps, products and segments, with a Q4 push and a discount problem.",
        playable: "250,000 lines",
        full: "2,000,000 lines",
    },
    ExampleInfo {
        id: ExampleId::Ds11,
        slug: "multi-table-sales",
        name: "Multi-table sales preview",
        tier: "Medium",
        audience: "Analyst team",
        description: "The denormalised preview of the five-table sales model; the normalised customers/products/orders/targets version is the 0.2.0 flagship.",
        playable: "200,000 lines",
        full: "1M orders · 3M lines · 5 tables at 0.2.0",
    },
    ExampleInfo {
        id: ExampleId::Ds12,
        slug: "consumer-research",
        name: "Fortune 100 consumer research",
        tier: "Extreme",
        audience: "Board and research team",
        description: "Fifteen million consumer signals: brand awareness, consideration, NPS, campaigns, segments and review text.",
        playable: "200,000 signals",
        full: "15,000,000 signals",
    },
    ExampleInfo {
        id: ExampleId::Ds13,
        slug: "hospital-operations",
        name: "Hospital operations",
        tier: "Extreme",
        audience: "Hospital board and analysts",
        description: "Ten million synthetic encounters: admissions, occupancy, waits, length of stay, readmissions and cost.",
        playable: "200,000 encounters",
        full: "10,000,000 encounters",
    },
    ExampleInfo {
        id: ExampleId::Ds14,
        slug: "supply-chain",
        name: "Global supply chain",
        tier: "Extreme",
        audience: "Logistics team",
        description: "Eight million shipments: lanes, carriers, promised versus actual days, cost and damage.",
        playable: "200,000 shipments",
        full: "8,000,000 shipments",
    },
    ExampleInfo {
        id: ExampleId::Ds15,
        slug: "airline-operations",
        name: "Airline operations",
        tier: "Extreme",
        audience: "Airline operations / analysts",
        description: "Ten million flights: carriers, airports, routes, delays, cancellations, weather and load factor.",
        playable: "200,000 flights",
        full: "10,000,000 flights",
    },
];

/// The catalog, in ladder order.
pub fn catalog() -> &'static [ExampleInfo] {
    &CATALOG
}

/// The metadata for one example.
pub fn info(id: ExampleId) -> &'static ExampleInfo {
    CATALOG
        .iter()
        .find(|info| info.id == id)
        .expect("every id is in the catalog")
}

/// How much of an example to generate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    /// A few hundred rows, for tests and quick previews.
    Test,
    /// The size the Start-screen gallery loads.
    Playable,
    /// The published release size.
    Full,
}

impl Scale {
    /// Chooses the row count for this scale.
    pub fn rows(self, test: usize, playable: usize, full: usize) -> usize {
        match self {
            Scale::Test => test.min(playable).min(full),
            Scale::Playable => playable.min(full),
            Scale::Full => full,
        }
    }
}

/// One generated example, ready to register and open.
#[derive(Debug, Clone, PartialEq)]
pub struct ExampleData {
    /// The example it is.
    pub id: ExampleId,
    /// One table per model.
    pub tables: Vec<ExampleTable>,
    /// The worksheets.
    pub worksheets: Vec<Worksheet>,
    /// The reports.
    pub reports: Vec<Report>,
    /// Parameters used by filters.
    pub parameters: Vec<Parameter>,
}

/// A table, its single-table model, and the rows to register.
#[derive(Debug, Clone, PartialEq)]
pub struct ExampleTable {
    /// The model with exactly one table.
    pub model: DataModel,
    /// The storage type of each column, in order.
    pub columns: Vec<(String, StorageType)>,
    /// The rows, one cell per column.
    pub rows: Vec<Vec<Cell>>,
}

/// The content a module builds; [`build`] adds the id.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExampleContent {
    /// The tables.
    pub tables: Vec<ExampleTable>,
    /// The worksheets.
    pub worksheets: Vec<Worksheet>,
    /// The reports.
    pub reports: Vec<Report>,
    /// Parameters used by filters.
    pub parameters: Vec<Parameter>,
}

impl ExampleContent {
    /// An empty example.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Builds one example at the requested scale.
pub fn build(id: ExampleId, scale: Scale) -> ExampleData {
    let content = match id {
        ExampleId::Ds01 => personal::ds01(scale),
        ExampleId::Ds02 => personal::ds02(scale),
        ExampleId::Ds03 => personal::ds03(scale),
        ExampleId::Ds04 => personal::ds04(scale),
        ExampleId::Ds05 => startup::ds05(scale),
        ExampleId::Ds06 => startup::ds06(scale),
        ExampleId::Ds07 => startup::ds07(scale),
        ExampleId::Ds08 => startup::ds08(scale),
        ExampleId::Ds09 => corporate::ds09(scale),
        ExampleId::Ds10 => corporate::ds10(scale),
        ExampleId::Ds11 => corporate::ds11(scale),
        ExampleId::Ds12 => extreme::ds12(scale),
        ExampleId::Ds13 => extreme::ds13(scale),
        ExampleId::Ds14 => extreme::ds14(scale),
        ExampleId::Ds15 => extreme::ds15(scale),
    };
    ExampleData {
        id,
        tables: content.tables,
        worksheets: content.worksheets,
        reports: content.reports,
        parameters: content.parameters,
    }
}

/// Builds a one-table model and its rows.
pub struct TableBuilder {
    model_id: String,
    model_name: String,
    table_name: String,
    columns: Vec<(String, StorageType)>,
    spec_columns: Vec<Column>,
    fields: Vec<Field>,
    rows: Vec<Vec<Cell>>,
}

impl TableBuilder {
    /// Starts a table with its own single-table model.
    pub fn new(model_id: &str, model_name: &str, table_name: &str) -> Self {
        TableBuilder {
            model_id: model_id.to_owned(),
            model_name: model_name.to_owned(),
            table_name: table_name.to_owned(),
            columns: Vec::new(),
            spec_columns: Vec::new(),
            fields: Vec::new(),
            rows: Vec::new(),
        }
    }

    /// Declares a column and returns the field id used by charts.
    pub fn column(
        &mut self,
        name: &str,
        title: &str,
        data_type: DataType,
        role: Role,
        storage: StorageType,
    ) -> String {
        let id = format!("{}_{name}", self.table_name);
        self.columns.push((name.to_owned(), storage));
        self.spec_columns.push(Column {
            id: slickbi_spec::ColumnId::new(&id),
            name: name.to_owned(),
            data_type,
            nullable: true,
        });
        self.fields.push(Field {
            id: FieldId::new(&id),
            name: title.to_owned(),
            table: TableId::new(&self.table_name),
            source: FieldSource::Column {
                column: slickbi_spec::ColumnId::new(&id),
            },
            role,
            data_type,
            format: None,
            hidden: false,
            folder: None,
            description: None,
        });
        id
    }

    /// Adds a description to a field.
    pub fn describe(&mut self, field: &str, text: &str) {
        if let Some(field) = self.fields.iter_mut().find(|f| f.id.as_str() == field) {
            field.description = Some(text.to_owned());
        }
    }

    /// Sets a field's display format.
    pub fn format(&mut self, field: &str, format: FieldFormat) {
        if let Some(field) = self.fields.iter_mut().find(|f| f.id.as_str() == field) {
            field.format = Some(format);
        }
    }

    /// Adds a row. The cells must be in column order.
    pub fn row(&mut self, cells: Vec<Cell>) {
        assert_eq!(
            cells.len(),
            self.columns.len(),
            "row has one cell per column"
        );
        self.rows.push(cells);
    }

    /// Finishes the table and model.
    pub fn finish(self) -> ExampleTable {
        ExampleTable {
            model: DataModel {
                id: DataModelId::new(&self.model_id),
                name: self.model_name,
                tables: vec![Table {
                    id: TableId::new(&self.table_name),
                    name: self.table_name,
                    columns: self.spec_columns,
                }],
                fields: self.fields,
                relationships: Vec::new(),
            },
            columns: self.columns,
            rows: self.rows,
        }
    }
}

/// A chart to put on a worksheet.
#[derive(Debug, Clone)]
pub struct Chart {
    /// The mark.
    pub mark: Mark,
    /// The x field, when there is one.
    pub x: Option<String>,
    /// The y field.
    pub y: String,
    /// The y aggregation.
    pub agg: Agg,
    /// The colour field.
    pub color: Option<String>,
    /// The colour aggregation.
    pub color_agg: Agg,
    /// Filters.
    pub filters: Vec<Filter>,
    /// Sort keys.
    pub sort: Vec<SortKey>,
    /// Row limit.
    pub limit: Option<u32>,
}

impl Chart {
    /// A new chart.
    pub fn new(mark: Mark, x: Option<&str>, y: &str, agg: Agg) -> Self {
        Chart {
            mark,
            x: x.map(str::to_owned),
            y: y.to_owned(),
            agg,
            color: None,
            color_agg: Agg::None,
            filters: Vec::new(),
            sort: Vec::new(),
            limit: None,
        }
    }

    /// A column chart.
    pub fn bar(x: &str, y: &str) -> Self {
        Self::new(Mark::Bar, Some(x), y, Agg::Sum)
    }

    /// A line chart.
    pub fn line(x: &str, y: &str) -> Self {
        Self::new(Mark::Line, Some(x), y, Agg::Sum)
    }

    /// An area chart.
    pub fn area(x: &str, y: &str) -> Self {
        Self::new(Mark::Area, Some(x), y, Agg::Sum)
    }

    /// A scatter plot.
    pub fn point(x: &str, y: &str) -> Self {
        Self::new(Mark::Point, Some(x), y, Agg::Sum)
    }

    /// A pie chart.
    pub fn pie(x: &str, y: &str) -> Self {
        Self::new(Mark::Arc, Some(x), y, Agg::Sum)
    }

    /// A heatmap.
    pub fn heatmap(x: &str, y: &str, color: &str) -> Self {
        let mut chart = Self::new(Mark::Rect, Some(x), y, Agg::None);
        chart.color = Some(color.to_owned());
        chart.color_agg = Agg::Sum;
        chart
    }

    /// A table.
    pub fn table(x: &str, y: &str) -> Self {
        Self::new(Mark::Table, Some(x), y, Agg::Sum)
    }

    /// A KPI tile.
    pub fn kpi(y: &str) -> Self {
        Self::new(Mark::Text, None, y, Agg::Sum)
    }

    /// Splits into series by a dimension.
    pub fn color(mut self, field: &str) -> Self {
        self.color = Some(field.to_owned());
        self.color_agg = Agg::None;
        self
    }

    /// Adds a filter.
    pub fn filter(mut self, filter: Filter) -> Self {
        self.filters.push(filter);
        self
    }

    /// Adds a sort key.
    pub fn sort(mut self, field: &str, agg: Agg, descending: bool) -> Self {
        self.sort.push(SortKey {
            field: FieldId::new(field),
            agg,
            descending,
        });
        self
    }

    /// Caps the rows.
    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }
}

/// Builds a worksheet from a chart.
pub fn worksheet(model: &str, id: &str, name: &str, chart: Chart) -> Worksheet {
    let x = chart.x.map(|field| Channel {
        field: FieldId::new(field),
        agg: Agg::None,
        title: None,
        scale: None,
    });
    let y = Some(Channel {
        field: FieldId::new(chart.y),
        agg: chart.agg,
        title: None,
        scale: None,
    });
    let color = chart.color.map(|field| Channel {
        field: FieldId::new(field),
        agg: chart.color_agg,
        title: None,
        scale: None,
    });
    Worksheet {
        id: WorksheetId::new(id),
        name: name.to_owned(),
        model: DataModelId::new(model),
        mark: chart.mark,
        encoding: Encoding {
            x,
            y,
            color,
            ..Encoding::default()
        },
        transforms: Vec::new(),
        filters: chart.filters,
        scales: Vec::new(),
        sort: chart.sort,
        limit: chart.limit,
        description: None,
    }
}

/// Builds a report from a set of worksheets and an optional introduction.
pub fn report(id: &str, name: &str, worksheets: &[Worksheet], intro: &str) -> Report {
    let rows = worksheets.len().div_ceil(2).max(1);
    let height = (90.0 + rows as f64 * 300.0).max(800.0);
    let canvas = Canvas {
        width: 1280.0,
        height,
    };
    let mut elements = Vec::new();
    if !intro.is_empty() {
        elements.push(Element {
            id: ElementId::new(format!("{id}-intro")),
            frame: Rect {
                x: 40.0,
                y: 20.0,
                width: 1200.0,
                height: 44.0,
            },
            kind: ElementKind::Text {
                text: TextElement {
                    markdown: intro.to_owned(),
                    align: TextAlign::Left,
                    style: None,
                },
            },
        });
    }
    for (index, worksheet) in worksheets.iter().enumerate() {
        let column = index % 2;
        let row = index / 2;
        elements.push(Element {
            id: ElementId::new(format!("{id}-chart-{index}")),
            frame: Rect {
                x: 40.0 + column as f64 * 620.0,
                y: 80.0 + row as f64 * 300.0,
                width: 580.0,
                height: 280.0,
            },
            kind: ElementKind::Chart {
                chart: ChartElement {
                    worksheet: worksheet.id.clone(),
                    title: None,
                    overrides: Overrides::default(),
                },
            },
        });
    }
    Report {
        id: ReportId::new(id),
        name: name.to_owned(),
        target: ReportTarget::Screen,
        theme: None,
        canvas,
        elements,
    }
}

/// A parameter usable in a filter.
pub fn parameter(id: &str, name: &str, data_type: DataType, value: Scalar) -> Parameter {
    Parameter {
        id: ParamId::new(id),
        name: name.to_owned(),
        data_type,
        value,
    }
}

/// A filter value helper.
pub fn text_filter(field: &str, value: &str) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::Equal,
        values: vec![Scalar::Text(value.to_owned())],
        parameter: None,
    }
}

/// A deterministic pseudo-random generator (SplitMix64).
pub struct Rng(u64);

impl Rng {
    /// Starts a stream from a seed.
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    /// The next 64-bit value.
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut value = self.0;
        value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        value ^ (value >> 31)
    }

    /// A value in `0..1`.
    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// An inclusive integer range.
    pub fn range(&mut self, low: i64, high: i64) -> i64 {
        if high <= low {
            return low;
        }
        low + (self.next_u64() % (high - low + 1) as u64) as i64
    }

    /// A value in an inclusive floating range.
    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + self.f64() * (high - low)
    }

    /// Picks one item from a non-empty slice.
    pub fn pick<'a, T>(&mut self, values: &'a [T]) -> &'a T {
        &values[(self.next_u64() % values.len() as u64) as usize]
    }

    /// True with the given probability.
    pub fn chance(&mut self, probability: f64) -> bool {
        self.f64() < probability
    }
}

/// Days since 1970-01-01 for a civil date.
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i32 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let day_of_year = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    (era * 146_097 + day_of_era - 719_468) as i32
}

/// The first day of a month.
pub fn first_of_month(year: i64, month: u32) -> i32 {
    days_from_civil(year, month, 1)
}

/// Rounds money to two decimal places.
pub fn money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// The role implied by a numeric or non-numeric type.
pub fn measure_or_dimension(data_type: DataType) -> Role {
    match data_type {
        DataType::Integer | DataType::Number => Role::Measure,
        _ => Role::Dimension,
    }
}
