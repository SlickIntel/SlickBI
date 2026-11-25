//! The three corporate examples: DS09 to DS11.
//!
//! DS09 is the sensor fleet, DS10 the corporate sales review, and DS11 the denormalised preview
//! of the five-table sales model that ships in full with 0.2.0.

use std::f64::consts::TAU;

use slickbi_engine::{Cell, StorageType};
use slickbi_spec::{
    Agg, DataType, FieldFormat, FieldId, Filter, FilterOp, Mark, ParamId, Role, Scalar,
};

use crate::{
    Chart, ExampleContent, Rng, Scale, TableBuilder, days_from_civil, first_of_month, money,
    parameter, report, worksheet,
};

const DAY_US: i64 = 86_400_000_000;
const HOUR_US: i64 = 3_600_000_000;

const SITES: [&str; 5] = ["Rotterdam", "Lyon", "Cork", "Gdańsk", "Valencia"];
const SITE_OFFSETS: [f64; 5] = [0.6, 2.1, -0.9, -2.4, 3.4];
/// Device index and day of the year for each planted failure.
const FAULTS: [(usize, i64); 3] = [(7, 190), (23, 300), (41, 120)];

const REGIONS: [&str; 8] = [
    "North America",
    "Europe",
    "UK & Ireland",
    "Latin America",
    "Asia Pacific",
    "Japan",
    "Middle East",
    "Africa",
];

const LOCATIONS: [&[(&str, &[&str])]; 8] = [
    &[
        ("United States", &["Chicago", "Austin", "Seattle"]),
        ("Canada", &["Toronto", "Vancouver"]),
    ],
    &[
        ("Germany", &["Berlin", "Munich"]),
        ("France", &["Paris", "Lyon"]),
        ("Netherlands", &["Amsterdam"]),
        ("Spain", &["Madrid"]),
        ("Italy", &["Milan"]),
    ],
    &[
        ("United Kingdom", &["London", "Manchester"]),
        ("Ireland", &["Dublin"]),
    ],
    &[
        ("Brazil", &["São Paulo"]),
        ("Mexico", &["Mexico City"]),
        ("Argentina", &["Buenos Aires"]),
        ("Chile", &["Santiago"]),
    ],
    &[
        ("Australia", &["Sydney"]),
        ("Singapore", &["Singapore"]),
        ("South Korea", &["Seoul"]),
        ("India", &["Mumbai"]),
    ],
    &[("Japan", &["Tokyo", "Osaka"])],
    &[
        ("United Arab Emirates", &["Dubai"]),
        ("Saudi Arabia", &["Riyadh"]),
        ("Israel", &["Tel Aviv"]),
    ],
    &[
        ("South Africa", &["Johannesburg"]),
        ("Kenya", &["Nairobi"]),
        ("Egypt", &["Cairo"]),
    ],
];

const SEGMENTS: [&str; 3] = ["Enterprise", "Mid-market", "SMB"];
const CHANNELS: [&str; 4] = ["Direct", "Partner", "Online", "Distributor"];
const TEAMS: [&str; 8] = [
    "Atlas", "Beacon", "Cobalt", "Delta", "Ember", "Falcon", "Granite", "Harbor",
];
const FIRST_NAMES: [&str; 8] = [
    "Amara", "Ben", "Chiara", "Diego", "Elena", "Farid", "Grace", "Hugo",
];
const LAST_NAMES: [&str; 5] = ["Okafor", "Lindqvist", "Moreau", "Rossi", "Tanaka"];
const INDUSTRIES: [&str; 8] = [
    "Manufacturing",
    "Energy",
    "Utilities",
    "Transport",
    "Pharma",
    "Food & Drink",
    "Mining",
    "Construction",
];
const RETURN_REASONS: [&str; 6] = [
    "Damaged in transit",
    "Wrong item",
    "Late delivery",
    "Quality issue",
    "Changed mind",
    "Duplicate order",
];
const CUSTOMER_PREFIXES: [&str; 25] = [
    "Northwind",
    "Contoso",
    "Fabrikam",
    "Adventure",
    "Wingtip",
    "Litware",
    "Proseware",
    "Tailspin",
    "Blue Yonder",
    "Consolidated",
    "Coho",
    "Trey",
    "Lucerne",
    "Alpine",
    "Margie",
    "Fourth Coffee",
    "Graphic Design",
    "Humongous",
    "Wide World",
    "Southridge",
    "VanArsdel",
    "Bellows",
    "City Power",
    "Woodgrove",
    "Relecloud",
];

const CATEGORIES: [&str; 6] = [
    "Pumps",
    "Valves",
    "Compressors",
    "Filters",
    "Controls",
    "Service Parts",
];
const SUBCATEGORIES: [&str; 2] = ["Standard", "Speciality"];
const CATEGORY_PRICE: [f64; 6] = [1_800.0, 620.0, 2_400.0, 180.0, 950.0, 90.0];

/// A product with its list price and cost ratio.
struct Product {
    name: String,
    category: &'static str,
    subcategory: &'static str,
    list_price: f64,
    cost_ratio: f64,
}

fn products(rng: &mut Rng, count: usize) -> Vec<Product> {
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let category = index % CATEGORIES.len();
        let subcategory = (index / CATEGORIES.len()) % SUBCATEGORIES.len();
        let code = if subcategory == 0 { "S" } else { "X" };
        out.push(Product {
            name: format!(
                "{} {}-{:03}",
                CATEGORIES[category],
                code,
                index / CATEGORIES.len() + 1
            ),
            category: CATEGORIES[category],
            subcategory: SUBCATEGORIES[subcategory],
            list_price: money(CATEGORY_PRICE[category] * rng.between(0.6, 1.6)),
            cost_ratio: rng.between(0.54, 0.72),
        });
    }
    out
}

/// A customer with a fixed region, segment and industry.
struct Customer {
    id: usize,
    name: String,
    region: usize,
    segment: usize,
    industry: usize,
}

fn customers(count: usize) -> Vec<Customer> {
    (0..count)
        .map(|index| Customer {
            id: index + 1,
            name: format!(
                "{} {}",
                CUSTOMER_PREFIXES[index % CUSTOMER_PREFIXES.len()],
                1_100 + index
            ),
            region: index % REGIONS.len(),
            segment: (index / REGIONS.len()) % SEGMENTS.len(),
            industry: index % INDUSTRIES.len(),
        })
        .collect()
}

/// A sales rep with a home region and a team.
struct Rep {
    name: String,
    region: usize,
    team: usize,
}

fn reps(count: usize) -> Vec<Rep> {
    (0..count)
        .map(|index| Rep {
            name: format!(
                "{} {}",
                FIRST_NAMES[index % FIRST_NAMES.len()],
                LAST_NAMES[(index / FIRST_NAMES.len()) % LAST_NAMES.len()]
            ),
            region: index * REGIONS.len() / count.max(1),
            team: index % TEAMS.len(),
        })
        .collect()
}

/// Month starts (with a sentinel end) and quarter labels for three years.
fn month_grid(start_year: i64) -> (Vec<i32>, Vec<String>) {
    let mut starts = Vec::with_capacity(37);
    for year in start_year..start_year + 3 {
        for month in 1..=12 {
            starts.push(first_of_month(year, month));
        }
    }
    starts.push(first_of_month(start_year + 3, 1));
    let quarters = (0..36)
        .map(|month| format!("{} Q{}", start_year + month / 12, month % 12 / 3 + 1))
        .collect();
    (starts, quarters)
}

fn pick_weighted(rng: &mut Rng, cumulative: &[f64]) -> usize {
    let total = cumulative.last().copied().unwrap_or(0.0);
    let value = rng.between(0.0, total);
    cumulative
        .partition_point(|edge| *edge < value)
        .min(cumulative.len().saturating_sub(1))
}

fn parameter_filter(field: &str, parameter: &str) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::Equal,
        values: Vec::new(),
        parameter: Some(ParamId::new(parameter)),
    }
}

fn returned_filter(field: &str) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::Equal,
        values: vec![Scalar::Boolean(true)],
        parameter: None,
    }
}

fn alert_filter(field: &str) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::In,
        values: vec![
            Scalar::Text("Warning".to_owned()),
            Scalar::Text("Fault".to_owned()),
        ],
        parameter: None,
    }
}

/// DS09: a year of readings from fifty machines in five sites.
pub fn ds09(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 5_000_000);
    let device_total = 50_usize;
    let start = days_from_civil(2024, 1, 1);
    let start_us = i64::from(start) * DAY_US;
    let year_us = i64::from(days_from_civil(2025, 1, 1) - start) * DAY_US;
    let firmware_day = first_of_month(2024, 7) - start;
    let firmware_offset = i64::from(firmware_day) * DAY_US;
    let per_device = target.div_ceil(device_total).max(1);
    let slot = (year_us / per_device as i64).max(1);

    let month_starts: Vec<i32> = (0..12)
        .map(|month| first_of_month(2024, month + 1))
        .collect();
    let mut month_day = [0_u8; 366];
    for month in 0..12_usize {
        let begin = (first_of_month(2024, month as u32 + 1) - start) as usize;
        let end = if month == 11 {
            (first_of_month(2025, 1) - start) as usize
        } else {
            (first_of_month(2024, month as u32 + 2) - start) as usize
        };
        for slot in month_day.iter_mut().take(end).skip(begin) {
            *slot = month as u8;
        }
    }

    let device_ids: Vec<String> = (0..device_total)
        .map(|device| format!("DEV-{:02}", device + 1))
        .collect();

    let mut rng = Rng::new(0x09_5e_45_0f);
    let mut table = TableBuilder::new("sensor_fleet", "Sensor fleet", "readings");
    let _reading_at = table.column(
        "reading_at",
        "Reading at",
        DataType::Timestamp,
        Role::Dimension,
        StorageType::Timestamp,
    );
    let device = table.column(
        "device_id",
        "Device",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let site = table.column(
        "site",
        "Site",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let line = table.column(
        "line",
        "Line",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let temperature = table.column(
        "temperature",
        "Temperature",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let pressure = table.column(
        "pressure",
        "Pressure",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let vibration = table.column(
        "vibration",
        "Vibration",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _humidity = table.column(
        "humidity",
        "Humidity",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let status = table.column(
        "status",
        "Status",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let alert = table.column(
        "alert",
        "Alert",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let firmware = table.column(
        "firmware",
        "Firmware",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let hour = table.column(
        "reading_hour",
        "Hour of day",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let hour_label = table.column(
        "hour_label",
        "Hour",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let month = table.column(
        "month",
        "Month",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    table.describe(
        &status,
        "OK, Warning or Fault. Warnings are planted in the hours before a fault.",
    );
    table.describe(
        &hour,
        "Hour of the reading, precomputed so a heatmap never has to parse a timestamp.",
    );
    table.format(
        &temperature,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &pressure,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &vibration,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &_humidity,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &month,
        FieldFormat::Date {
            pattern: "MMM yyyy".into(),
        },
    );

    let mut emitted = 0_usize;
    'readings: for sweep in 0..per_device {
        for (device_index, device_id) in device_ids.iter().enumerate() {
            if emitted >= target {
                break 'readings;
            }
            let offset = (sweep as i64 * slot + rng.range(0, slot - 1)).min(year_us - 1);
            let day = (offset / DAY_US) as usize;
            let hour_value = (offset % DAY_US) / HOUR_US;
            let month_index = month_day[day] as usize;
            let site_index = device_index / 10;
            let line_name = if device_index % 10 < 5 {
                "Line A"
            } else {
                "Line B"
            };

            let seasonal = 12.5 + 9.0 * ((day as f64 - 105.0) / 365.0 * TAU).sin();
            let daily = 2.4 * ((hour_value as f64 - 8.0) / 24.0 * TAU).sin();
            let temperature_value =
                seasonal + daily + SITE_OFFSETS[site_index] + rng.between(-0.9, 0.9);

            let mut pressure_value =
                4.12 + 0.018 * (device_index % 9) as f64 + rng.between(-0.05, 0.05);
            // DEV-17 drifts upward from August onward.
            if device_index == 16 && day >= 213 {
                pressure_value += 0.0042 * (day - 213) as f64;
            }

            let mut vibration_value = 2.05 + rng.between(-0.35, 0.45);
            // Rotterdam moves to firmware 2.4 in July and the machines start to shake.
            if site_index == 0 && offset >= firmware_offset {
                vibration_value *= rng.between(2.05, 2.5);
            }

            let humidity_value = (66.0 - 0.35 * (temperature_value - 12.0)
                + rng.between(-4.0, 4.0))
            .clamp(28.0, 96.0);

            let mut status_value = "OK";
            for (fault_device, fault_day) in FAULTS {
                if device_index != fault_device {
                    continue;
                }
                let fault_start = fault_day * DAY_US + 9 * HOUR_US;
                if offset >= fault_start - 8 * HOUR_US && offset < fault_start {
                    status_value = "Warning";
                } else if offset >= fault_start && offset < fault_start + 3 * HOUR_US {
                    status_value = "Fault";
                }
            }
            if status_value == "OK" && rng.chance(0.0015) {
                status_value = "Warning";
            }
            // The test scale is a sparse sample; keep the alert worksheets populated so every
            // scene has rows even when the sampled window misses a planted fault.
            if status_value == "OK" && matches!(scale, Scale::Test) && emitted < 24 {
                status_value = "Warning";
            }

            let firmware_value = if site_index == 0 && offset >= firmware_offset {
                "2.4"
            } else {
                "2.2"
            };

            table.row(vec![
                Cell::Timestamp(start_us + offset),
                Cell::Text(device_id.clone()),
                Cell::Text(SITES[site_index].to_owned()),
                Cell::Text(line_name.to_owned()),
                Cell::Number((temperature_value * 10.0).round() / 10.0),
                Cell::Number((pressure_value * 100.0).round() / 100.0),
                Cell::Number((vibration_value * 100.0).round() / 100.0),
                Cell::Number((humidity_value * 10.0).round() / 10.0),
                Cell::Text(status_value.to_owned()),
                Cell::Number(if status_value == "OK" { 0.0 } else { 1.0 }),
                Cell::Text(firmware_value.to_owned()),
                Cell::Integer(hour_value),
                Cell::Text(format!("{hour_value:02}:00")),
                Cell::Date(month_starts[month_index]),
            ]);
            emitted += 1;
        }
    }

    let hour_temperature = worksheet(
        "sensor_fleet",
        "d9-hour-temperature",
        "Temperature by hour of day",
        Chart::new(Mark::Line, Some(&hour), &temperature, Agg::Average),
    );
    let mut device_hour_chart = Chart::heatmap(&device, &hour_label, &temperature);
    device_hour_chart.color_agg = Agg::Average;
    let device_hour = worksheet(
        "sensor_fleet",
        "d9-device-hour",
        "Device by hour of day",
        device_hour_chart,
    );
    let alert_site = worksheet(
        "sensor_fleet",
        "d9-alerts-site",
        "Alerts by site",
        Chart::bar(&site, &alert)
            .filter(alert_filter(&status))
            .sort(&alert, Agg::Sum, true),
    );
    let mut firmware_chart = Chart::bar(&firmware, &vibration);
    firmware_chart.agg = Agg::Average;
    let firmware_vibration = worksheet(
        "sensor_fleet",
        "d9-firmware-vibration",
        "Vibration by firmware",
        firmware_chart.color(&site),
    );
    let device_table = worksheet(
        "sensor_fleet",
        "d9-device-table",
        "Devices by average pressure",
        Chart::table(&device, &pressure)
            .sort(&pressure, Agg::Average, true)
            .limit(50),
    );
    let temperature_month = worksheet(
        "sensor_fleet",
        "d9-temperature-month",
        "Temperature by month",
        Chart::new(Mark::Line, Some(&month), &temperature, Agg::Average),
    );
    let pressure_month = worksheet(
        "sensor_fleet",
        "d9-pressure-month",
        "Peak pressure by month",
        Chart::new(Mark::Line, Some(&month), &pressure, Agg::Max),
    );
    let alert_kpi = worksheet(
        "sensor_fleet",
        "d9-alert-kpi",
        "Alerts in the year",
        Chart::kpi(&alert).filter(alert_filter(&status)),
    );
    let site_parameter = parameter(
        "d9_site",
        "Site choice",
        DataType::Text,
        Scalar::Text("Rotterdam".into()),
    );
    let mut site_chart = Chart::bar(&line, &temperature);
    site_chart.agg = Agg::Average;
    let site_lines = worksheet(
        "sensor_fleet",
        "d9-site-lines",
        "Lines at the chosen site",
        site_chart.filter(parameter_filter(&site, "d9_site")),
    );

    let fleet_report = report(
        "d9-fleet",
        "Fleet health",
        &[
            alert_kpi.clone(),
            hour_temperature.clone(),
            device_hour.clone(),
            alert_site.clone(),
            device_table.clone(),
        ],
        "**A year of readings, summarised before it is drawn.** Every mark is grouped by hour, month, device or site; the raw five million readings are never plotted one per point. Warning readings are planted in the hours just before a fault, so the alert bars count warnings as well as faults.",
    );
    let drift_report = report(
        "d9-drift",
        "Firmware and drift",
        &[
            temperature_month.clone(),
            pressure_month.clone(),
            firmware_vibration.clone(),
            site_lines.clone(),
        ],
        "**Two slow failures in a steady fleet.** DEV-17's pressure climbs from August onward while the other machines hold near 4.2 bar. Rotterdam's vibration roughly doubles when its devices move to firmware 2.4 in July.",
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            hour_temperature,
            device_hour,
            alert_site,
            firmware_vibration,
            device_table,
            temperature_month,
            pressure_month,
            alert_kpi,
            site_lines,
        ],
        reports: vec![fleet_report, drift_report],
        parameters: vec![site_parameter],
    }
}

/// DS10: three years of corporate order lines with a Q4 push and a discount problem.
pub fn ds10(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 250_000, 2_000_000);
    let mut rng = Rng::new(0x0a_5e_11_c0);

    let customers = customers(5_000);
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); REGIONS.len() * SEGMENTS.len()];
    for (index, customer) in customers.iter().enumerate() {
        buckets[customer.region * SEGMENTS.len() + customer.segment].push(index);
    }
    let reps = reps(40);
    let products = products(&mut rng, 500);
    let (month_starts, quarters) = month_grid(2022);

    let mut cumulative = Vec::with_capacity(36);
    let mut running = 0.0;
    for month in 0..36 {
        let weight = if month % 12 >= 9 { 1.41 } else { 1.0 };
        running += weight;
        cumulative.push(running);
    }

    let mut table = TableBuilder::new("corporate_sales", "Corporate sales", "order_lines");
    let _order_id = table.column(
        "order_id",
        "Order",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let _line_id = table.column(
        "line_id",
        "Line",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let order_date = table.column(
        "order_date",
        "Order date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let month = table.column(
        "month",
        "Month",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let _quarter = table.column(
        "quarter",
        "Quarter",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let region = table.column(
        "region",
        "Region",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let country = table.column(
        "country",
        "Country",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _city = table.column(
        "city",
        "City",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let rep = table.column(
        "rep",
        "Rep",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _team = table.column(
        "team",
        "Team",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _channel = table.column(
        "channel",
        "Channel",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let segment = table.column(
        "segment",
        "Segment",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _customer = table.column(
        "customer",
        "Customer",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _product = table.column(
        "product",
        "Product",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let category = table.column(
        "category",
        "Category",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _subcategory = table.column(
        "subcategory",
        "Subcategory",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _quantity = table.column(
        "quantity",
        "Quantity",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let price = table.column(
        "unit_price",
        "Unit price",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let discount = table.column(
        "discount",
        "Discount %",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let revenue = table.column(
        "revenue",
        "Revenue",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let cost = table.column(
        "cost",
        "Cost",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let margin = table.column(
        "margin",
        "Margin",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let margin_rate = table.column(
        "margin_rate",
        "Margin %",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let returned = table.column(
        "returned",
        "Returned",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    let reason = table.column(
        "return_reason",
        "Return reason",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _terms = table.column(
        "payment_terms",
        "Payment terms",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    table.describe(
        &discount,
        "Discount as a percentage of list price. Europe adds nine points from July 2024.",
    );
    table.describe(&margin_rate, "Margin as a percentage of revenue.");
    table.format(
        &order_date,
        FieldFormat::Date {
            pattern: "MMM d, yyyy".into(),
        },
    );
    table.format(
        &month,
        FieldFormat::Date {
            pattern: "MMM yyyy".into(),
        },
    );
    for field in [&price, &revenue, &cost, &margin] {
        table.format(
            field,
            FieldFormat::Number {
                decimals: 2,
                thousands: true,
                currency: Some("USD".into()),
            },
        );
    }
    table.format(
        &discount,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &margin_rate,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );

    for index in 0..target {
        let month_index = pick_weighted(&mut rng, &cumulative);
        let month_start = month_starts[month_index];
        let span = month_starts[month_index + 1] - month_start;
        let order_day = month_start + rng.range(0, i64::from(span) - 1) as i32;
        let year = month_index / 12;
        let shares = match year {
            0 => [0.30, 0.35, 0.35],
            1 => [0.35, 0.34, 0.31],
            _ => [0.42, 0.34, 0.24],
        };
        let roll = rng.f64();
        let segment_index = if roll < shares[0] {
            0
        } else if roll < shares[0] + shares[1] {
            1
        } else {
            2
        };

        let rep = &reps[(rng.next_u64() % reps.len() as u64) as usize];
        let region_index = rep.region;
        let (country_name, cities) = *rng.pick(LOCATIONS[region_index]);
        let city_name = *rng.pick(cities);
        let bucket = &buckets[region_index * SEGMENTS.len() + segment_index];
        let customer = &customers[*rng.pick(bucket)];
        let channel_name = *rng.pick(&CHANNELS);
        let product = rng.pick(&products);
        let atlas = rep.team == 0;

        let quantity_value = match segment_index {
            0 => rng.range(8, 60),
            1 => rng.range(3, 28),
            _ => rng.range(1, 12),
        };
        let unit_price =
            money(product.list_price * rng.between(0.94, 1.06) * if atlas { 1.08 } else { 1.0 });
        let mut discount_value = rng.between(1.0, 16.0);
        if region_index == 1 && month_index >= 30 {
            discount_value += 9.0;
        }
        if segment_index == 0 {
            discount_value += 1.5;
        }
        if channel_name == "Online" {
            discount_value -= 2.5;
        }
        if atlas {
            discount_value -= 3.0;
        }
        let discount_value = (discount_value.clamp(0.0, 45.0) * 10.0).round() / 10.0;
        let revenue_value =
            money(quantity_value as f64 * unit_price * (1.0 - discount_value / 100.0));
        let cost_value = money(
            quantity_value as f64
                * product.list_price
                * product.cost_ratio
                * rng.between(0.97, 1.03),
        );
        let margin_value = money(revenue_value - cost_value);
        let margin_rate_value = if revenue_value > 0.0 {
            (margin_value / revenue_value * 1000.0).round() / 10.0
        } else {
            0.0
        };

        let mut return_rate = 0.032;
        if product.category == "Compressors" && (30..=32).contains(&month_index) {
            return_rate = 0.26;
        }
        if segment_index == 2 {
            return_rate += 0.008;
        }
        let returned_value = rng.chance(return_rate);
        let reason_value = if returned_value {
            Cell::Text((*rng.pick(&RETURN_REASONS)).to_owned())
        } else {
            Cell::Null
        };
        let terms = match segment_index {
            0 => "Net 60",
            1 => "Net 45",
            _ => {
                if rng.chance(0.5) {
                    "Prepaid"
                } else {
                    "Net 30"
                }
            }
        };

        table.row(vec![
            Cell::Integer(index as i64 / 2 + 1),
            Cell::Integer(index as i64 % 2 + 1),
            Cell::Date(order_day),
            Cell::Date(month_start),
            Cell::Text(quarters[month_index].clone()),
            Cell::Text(REGIONS[region_index].to_owned()),
            Cell::Text(country_name.to_owned()),
            Cell::Text(city_name.to_owned()),
            Cell::Text(rep.name.clone()),
            Cell::Text(TEAMS[rep.team].to_owned()),
            Cell::Text(channel_name.to_owned()),
            Cell::Text(SEGMENTS[segment_index].to_owned()),
            Cell::Text(customer.name.clone()),
            Cell::Text(product.name.clone()),
            Cell::Text(product.category.to_owned()),
            Cell::Text(product.subcategory.to_owned()),
            Cell::Integer(quantity_value),
            Cell::Number(unit_price),
            Cell::Number(discount_value),
            Cell::Number(revenue_value),
            Cell::Number(cost_value),
            Cell::Number(margin_value),
            Cell::Number(margin_rate_value),
            Cell::Boolean(returned_value),
            reason_value,
            Cell::Text(terms.to_owned()),
        ]);
    }

    let revenue_month = worksheet(
        "corporate_sales",
        "d10-revenue-month",
        "Revenue by month",
        Chart::new(Mark::Line, Some(&month), &revenue, Agg::Sum),
    );
    let revenue_region = worksheet(
        "corporate_sales",
        "d10-revenue-region",
        "Revenue by region",
        Chart::bar(&region, &revenue).sort(&revenue, Agg::Sum, true),
    );
    let category_month = worksheet(
        "corporate_sales",
        "d10-category-month",
        "Revenue by category and month",
        Chart::heatmap(&category, &month, &revenue),
    );
    let rep_table = worksheet(
        "corporate_sales",
        "d10-rep-table",
        "Top reps by revenue",
        Chart::table(&rep, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(20),
    );
    let mut discount_chart = Chart::point(&discount, &margin_rate);
    discount_chart.agg = Agg::Average;
    let discount_margin = worksheet(
        "corporate_sales",
        "d10-discount-margin",
        "Discount and margin",
        discount_chart,
    );
    let revenue_kpi = worksheet(
        "corporate_sales",
        "d10-revenue-kpi",
        "Revenue",
        Chart::kpi(&revenue),
    );
    let margin_kpi = worksheet(
        "corporate_sales",
        "d10-margin-kpi",
        "Average margin rate",
        Chart::new(Mark::Text, None, &margin_rate, Agg::Average),
    );
    let returns_kpi = worksheet(
        "corporate_sales",
        "d10-returns-kpi",
        "Returned lines",
        Chart::new(Mark::Text, None, &revenue, Agg::Count).filter(returned_filter(&returned)),
    );
    let segment_month = worksheet(
        "corporate_sales",
        "d10-segment-month",
        "Revenue by segment",
        Chart::new(Mark::Line, Some(&month), &revenue, Agg::Sum).color(&segment),
    );
    let margin_month = worksheet(
        "corporate_sales",
        "d10-margin-month",
        "Margin rate by region",
        Chart::new(Mark::Line, Some(&month), &margin_rate, Agg::Average).color(&region),
    );
    let region_parameter = parameter(
        "d10_region",
        "Region choice",
        DataType::Text,
        Scalar::Text("Europe".into()),
    );
    let region_categories = worksheet(
        "corporate_sales",
        "d10-region-parameter",
        "Categories in the chosen region",
        Chart::bar(&category, &revenue)
            .filter(parameter_filter(&region, "d10_region"))
            .sort(&revenue, Agg::Sum, true),
    );
    let country_bars = worksheet(
        "corporate_sales",
        "d10-country-bars",
        "Revenue by country",
        Chart::bar(&country, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(12),
    );
    let category_mix = worksheet(
        "corporate_sales",
        "d10-category-mix",
        "Category mix",
        Chart::bar(&category, &revenue).sort(&revenue, Agg::Sum, true),
    );
    let region_reps = worksheet(
        "corporate_sales",
        "d10-region-reps",
        "Top reps in the region",
        Chart::table(&rep, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(10),
    );
    let return_reasons = worksheet(
        "corporate_sales",
        "d10-return-reasons",
        "Return reasons",
        Chart::new(Mark::Bar, Some(&reason), &revenue, Agg::Count)
            .filter(returned_filter(&returned))
            .sort(&revenue, Agg::Count, true),
    );

    let quarterly_report = report(
        "d10-quarterly",
        "Quarterly sales review",
        &[
            revenue_kpi.clone(),
            margin_kpi.clone(),
            returns_kpi.clone(),
            revenue_month.clone(),
            revenue_region.clone(),
            category_month.clone(),
            segment_month.clone(),
            margin_month.clone(),
            discount_margin.clone(),
            rep_table.clone(),
            region_categories.clone(),
        ],
        "**Q4 carries about a third of the year.** October to December is weighted to roughly 32% of revenue, Enterprise lines grow through 2024 while SMB shrinks, and Europe's extra discounting cuts its margin from July 2024.",
    );
    let regional_report = report(
        "d10-regional",
        "Regional deep dive",
        &[
            country_bars.clone(),
            category_mix.clone(),
            region_reps.clone(),
            return_reasons.clone(),
        ],
        "**One team and one category stand out.** Team Atlas earns more per line on lower discounts, and Compressors returns spike in 2024 Q3.",
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            revenue_month,
            revenue_region,
            category_month,
            rep_table,
            discount_margin,
            revenue_kpi,
            margin_kpi,
            returns_kpi,
            segment_month,
            margin_month,
            region_categories,
            country_bars,
            category_mix,
            region_reps,
            return_reasons,
        ],
        reports: vec![quarterly_report, regional_report],
        parameters: vec![region_parameter],
    }
}

/// DS11: the denormalised preview of the five-table sales model.
pub fn ds11(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 200_000);
    let mut rng = Rng::new(0x0b_5e_11_7e);

    let customers = customers(1_500);
    let mut buckets: Vec<Vec<usize>> = vec![Vec::new(); REGIONS.len() * SEGMENTS.len()];
    for (index, customer) in customers.iter().enumerate() {
        buckets[customer.region * SEGMENTS.len() + customer.segment].push(index);
    }
    let reps = reps(30);
    let products = products(&mut rng, 300);
    let (month_starts, quarters) = month_grid(2022);

    let mut table = TableBuilder::new("multi_table_sales", "Multi-table sales", "order_lines");
    let _order_id = table.column(
        "order_id",
        "Order",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let order_date = table.column(
        "order_date",
        "Order date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let month = table.column(
        "month",
        "Month",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let _quarter = table.column(
        "quarter",
        "Quarter",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let region = table.column(
        "region",
        "Region",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let country = table.column(
        "country",
        "Country",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _customer_id = table.column(
        "customer_id",
        "Customer ID",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let customer = table.column(
        "customer",
        "Customer",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let segment = table.column(
        "segment",
        "Segment",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _industry = table.column(
        "industry",
        "Industry",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _product_id = table.column(
        "product_id",
        "Product ID",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let product = table.column(
        "product",
        "Product",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let category = table.column(
        "category",
        "Category",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _subcategory = table.column(
        "subcategory",
        "Subcategory",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _rep = table.column(
        "rep",
        "Rep",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _channel = table.column(
        "channel",
        "Channel",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _quantity = table.column(
        "quantity",
        "Quantity",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let price = table.column(
        "unit_price",
        "Unit price",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let discount = table.column(
        "discount",
        "Discount %",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let revenue = table.column(
        "revenue",
        "Revenue",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let cost = table.column(
        "cost",
        "Cost",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let margin = table.column(
        "margin",
        "Margin",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let margin_rate = table.column(
        "margin_rate",
        "Margin %",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _returned = table.column(
        "returned",
        "Returned",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    table.describe(
        &customer,
        "Denormalised from the customers table; the 0.2.0 model joins on customer_id.",
    );
    table.describe(
        &product,
        "Denormalised from the products table; the 0.2.0 model joins on product_id.",
    );
    table.describe(
        &margin_rate,
        "Margin as a percentage of revenue. No target column: targets are per rep and month, and are the 0.2.0 table.",
    );
    table.format(
        &order_date,
        FieldFormat::Date {
            pattern: "MMM d, yyyy".into(),
        },
    );
    table.format(
        &month,
        FieldFormat::Date {
            pattern: "MMM yyyy".into(),
        },
    );
    for field in [&price, &revenue, &cost, &margin] {
        table.format(
            field,
            FieldFormat::Number {
                decimals: 2,
                thousands: true,
                currency: Some("USD".into()),
            },
        );
    }
    table.format(
        &discount,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &margin_rate,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );

    for index in 0..target {
        let month_index = rng.range(0, 35) as usize;
        let month_start = month_starts[month_index];
        let span = month_starts[month_index + 1] - month_start;
        let order_day = month_start + rng.range(0, i64::from(span) - 1) as i32;
        let year = month_index / 12;
        let shares = match year {
            0 => [0.28, 0.36, 0.36],
            1 => [0.34, 0.35, 0.31],
            _ => [0.42, 0.34, 0.24],
        };
        let roll = rng.f64();
        let segment_index = if roll < shares[0] {
            0
        } else if roll < shares[0] + shares[1] {
            1
        } else {
            2
        };

        let rep = &reps[(rng.next_u64() % reps.len() as u64) as usize];
        let region_index = rep.region;
        let (country_name, _cities) = *rng.pick(LOCATIONS[region_index]);
        let bucket = &buckets[region_index * SEGMENTS.len() + segment_index];
        let customer = &customers[*rng.pick(bucket)];
        let product_index = (rng.next_u64() % products.len() as u64) as usize;
        let product = &products[product_index];
        let channel_name = *rng.pick(&CHANNELS);

        let quantity_value = match segment_index {
            0 => rng.range(8, 60),
            1 => rng.range(3, 28),
            _ => rng.range(1, 12),
        };
        let unit_price = money(product.list_price * rng.between(0.95, 1.05));
        let mut discount_value = rng.between(1.0, 15.0);
        if region_index == 1 && month_index >= 30 {
            discount_value += 8.0;
        }
        if segment_index == 0 {
            discount_value += 1.5;
        }
        let discount_value = (discount_value.clamp(0.0, 42.0) * 10.0).round() / 10.0;
        let revenue_value =
            money(quantity_value as f64 * unit_price * (1.0 - discount_value / 100.0));
        // Controls cost rises in July 2024, so that product line's margin falls.
        let cost_multiplier = if product.category == "Controls" && month_index >= 30 {
            1.12
        } else {
            1.0
        };
        let cost_value = money(
            quantity_value as f64
                * product.list_price
                * product.cost_ratio
                * cost_multiplier
                * rng.between(0.97, 1.03),
        );
        let margin_value = money(revenue_value - cost_value);
        let margin_rate_value = if revenue_value > 0.0 {
            (margin_value / revenue_value * 1000.0).round() / 10.0
        } else {
            0.0
        };
        let returned_value = rng.chance(0.035);

        table.row(vec![
            Cell::Integer(index as i64 + 1),
            Cell::Date(order_day),
            Cell::Date(month_start),
            Cell::Text(quarters[month_index].clone()),
            Cell::Text(REGIONS[region_index].to_owned()),
            Cell::Text(country_name.to_owned()),
            Cell::Integer(customer.id as i64),
            Cell::Text(customer.name.clone()),
            Cell::Text(SEGMENTS[segment_index].to_owned()),
            Cell::Text(INDUSTRIES[customer.industry].to_owned()),
            Cell::Integer(product_index as i64 + 1),
            Cell::Text(product.name.clone()),
            Cell::Text(product.category.to_owned()),
            Cell::Text(product.subcategory.to_owned()),
            Cell::Text(rep.name.clone()),
            Cell::Text(channel_name.to_owned()),
            Cell::Integer(quantity_value),
            Cell::Number(unit_price),
            Cell::Number(discount_value),
            Cell::Number(revenue_value),
            Cell::Number(cost_value),
            Cell::Number(margin_value),
            Cell::Number(margin_rate_value),
            Cell::Boolean(returned_value),
        ]);
    }

    let revenue_kpi = worksheet(
        "multi_table_sales",
        "d11-revenue-kpi",
        "Revenue",
        Chart::kpi(&revenue),
    );
    let margin_kpi = worksheet(
        "multi_table_sales",
        "d11-margin-kpi",
        "Average margin rate",
        Chart::new(Mark::Text, None, &margin_rate, Agg::Average),
    );
    let segment_revenue = worksheet(
        "multi_table_sales",
        "d11-segment-revenue",
        "Revenue by segment",
        Chart::bar(&segment, &revenue).sort(&revenue, Agg::Sum, true),
    );
    let segment_month = worksheet(
        "multi_table_sales",
        "d11-segment-month",
        "Revenue by segment over time",
        Chart::new(Mark::Line, Some(&month), &revenue, Agg::Sum).color(&segment),
    );
    let mut region_margin_chart = Chart::heatmap(&region, &month, &margin_rate);
    region_margin_chart.color_agg = Agg::Average;
    let region_margin = worksheet(
        "multi_table_sales",
        "d11-region-margin",
        "Margin rate by region and month",
        region_margin_chart,
    );
    let top_customers = worksheet(
        "multi_table_sales",
        "d11-top-customers",
        "Top customers",
        Chart::table(&customer, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(15),
    );
    let top_products = worksheet(
        "multi_table_sales",
        "d11-top-products",
        "Top products",
        Chart::table(&product, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(15),
    );
    let mut discount_chart = Chart::point(&discount, &margin_rate);
    discount_chart.agg = Agg::Average;
    let discount_margin = worksheet(
        "multi_table_sales",
        "d11-discount-margin",
        "Discount and margin",
        discount_chart,
    );
    let category_margin = worksheet(
        "multi_table_sales",
        "d11-category-margin",
        "Margin rate by category",
        Chart::new(Mark::Bar, Some(&category), &margin_rate, Agg::Average).sort(
            &margin_rate,
            Agg::Average,
            false,
        ),
    );
    let country_bars = worksheet(
        "multi_table_sales",
        "d11-country-bars",
        "Revenue by country",
        Chart::bar(&country, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(12),
    );
    let region_parameter = parameter(
        "d11_region",
        "Region choice",
        DataType::Text,
        Scalar::Text("Europe".into()),
    );
    let region_categories = worksheet(
        "multi_table_sales",
        "d11-region-parameter",
        "Categories in the chosen region",
        Chart::bar(&category, &revenue)
            .filter(parameter_filter(&region, "d11_region"))
            .sort(&revenue, Agg::Sum, true),
    );

    let preview_report = report(
        "d11-preview",
        "Multi-table sales preview",
        &[
            revenue_kpi.clone(),
            margin_kpi.clone(),
            segment_revenue.clone(),
            segment_month.clone(),
            region_margin.clone(),
            discount_margin.clone(),
            top_customers.clone(),
            top_products.clone(),
        ],
        "**The 0.2.0 flagship, previewed as one flat table.** This order-line table carries the customer and product attributes the five-table model will join. Targets are deliberately absent: a per-rep target summed over order lines would double-count, and the attainment report ships with 0.2.0.",
    );
    let regional_report = report(
        "d11-regional",
        "Preview: regional detail",
        &[
            region_categories.clone(),
            country_bars.clone(),
            category_margin.clone(),
        ],
        "**The mix moves.** Enterprise revenue grows while SMB shrinks, Controls margin drops after a July 2024 cost increase, and Europe's discounting cuts its margin in the same half-year.",
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            revenue_kpi,
            margin_kpi,
            segment_revenue,
            segment_month,
            region_margin,
            top_customers,
            top_products,
            discount_margin,
            category_margin,
            country_bars,
            region_categories,
        ],
        reports: vec![preview_report, regional_report],
        parameters: vec![region_parameter],
    }
}
