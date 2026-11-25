//! The four small startup examples: DS05 to DS08.

use slickbi_engine::{Cell, StorageType};
use slickbi_spec::{
    Agg, DataType, FieldFormat, FieldId, Filter, FilterOp, Mark, ParamId, Role, Scalar,
};

use crate::{
    Chart, ExampleContent, Rng, Scale, TableBuilder, days_from_civil, first_of_month, money,
    parameter, report, text_filter, worksheet,
};

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn weekday_name(date: i32) -> &'static str {
    WEEKDAYS[(date as i64 + 4).rem_euclid(7) as usize]
}

fn week_start(date: i32) -> i32 {
    date - ((date as i64 + 3).rem_euclid(7) as i32)
}

fn timestamp_micros(date: i32, hour: i64, minute: i64) -> i64 {
    (date as i64 * 86_400 + hour * 3_600 + minute * 60) * 1_000_000
}

fn date_format(pattern: &str) -> FieldFormat {
    FieldFormat::Date {
        pattern: pattern.to_owned(),
    }
}

fn money_format() -> FieldFormat {
    FieldFormat::Number {
        decimals: 2,
        thousands: true,
        currency: Some("USD".into()),
    }
}

fn number_format(decimals: u8) -> FieldFormat {
    FieldFormat::Number {
        decimals,
        thousands: false,
        currency: None,
    }
}

/// Picks a day from a precomputed cumulative weight table.
fn sample_day(rng: &mut Rng, cumulative: &[f64], total: f64) -> usize {
    let roll = rng.f64() * total;
    cumulative
        .partition_point(|value| *value < roll)
        .min(cumulative.len().saturating_sub(1))
}

fn parameter_filter(field: &str, id: &str) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::Equal,
        values: Vec::new(),
        parameter: Some(ParamId::new(id)),
    }
}

fn boolean_filter(field: &str, value: bool) -> Filter {
    Filter {
        field: FieldId::new(field),
        op: FilterOp::Equal,
        values: vec![Scalar::Boolean(value)],
        parameter: None,
    }
}

fn startup_plan(rng: &mut Rng) -> usize {
    let roll = rng.f64();
    if roll < 0.50 {
        0
    } else if roll < 0.80 {
        1
    } else if roll < 0.95 {
        2
    } else {
        3
    }
}

fn startup_seats(rng: &mut Rng, plan: usize) -> i64 {
    match plan {
        0 => rng.range(1, 3),
        1 => rng.range(3, 10),
        2 => rng.range(8, 25),
        _ => rng.range(20, 60),
    }
}

fn plan_price(plan: usize, day: i32, september_price: i32) -> f64 {
    let base = [39.0, 129.0, 349.0, 899.0][plan.min(3)];
    if day >= september_price {
        base * 1.15
    } else {
        base
    }
}

fn startup_channel(rng: &mut Rng, progress: f64, churning: bool) -> &'static str {
    // Paid search is a growing share of signups, and an outsized share of churn.
    let paid_share = if churning {
        0.50
    } else {
        0.14 + 0.30 * progress
    };
    if rng.chance(paid_share) {
        return "Paid search";
    }
    let roll = rng.f64();
    if roll < 0.34 {
        "Organic"
    } else if roll < 0.55 {
        "Referral"
    } else if roll < 0.76 {
        "Direct"
    } else {
        "Social"
    }
}

fn ticket_priority(rng: &mut Rng, urgent_share: f64) -> &'static str {
    let roll = rng.f64();
    if roll < urgent_share {
        "Urgent"
    } else if roll < urgent_share + 0.22 {
        "High"
    } else if roll < urgent_share + 0.72 {
        "Normal"
    } else {
        "Low"
    }
}

/// DS05: eighteen months of product events for a twelve-person SaaS team.
pub fn ds05(scale: Scale) -> ExampleContent {
    const DAYS: usize = 547;
    const JUNE_LAUNCH: usize = 154;
    const SEPTEMBER_PRICE: i32 = 244;
    const FEATURES_BEFORE: [&str; 4] = ["Dashboard", "Reports", "Alerts", "Exports"];
    const FEATURES_AFTER: [&str; 5] = ["Dashboard", "Reports", "Alerts", "Exports", "Insights"];
    const PLANS: [(&str, f64); 4] = [
        ("Starter", 39.0),
        ("Team", 129.0),
        ("Business", 349.0),
        ("Scale", 899.0),
    ];
    const COUNTRIES: [&str; 5] = [
        "United States",
        "United Kingdom",
        "Germany",
        "Canada",
        "Australia",
    ];
    const DEVICES: [&str; 3] = ["Desktop", "Mobile", "Tablet"];

    let target = scale.rows(120, 250_000, 250_000);
    let start = days_from_civil(2024, 1, 1);
    let mut rng = Rng::new(0x05_57_a2_11);

    let mut table = TableBuilder::new("startup_pulse", "Startup pulse", "events");
    let id = table.column(
        "id",
        "Event ID",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let occurred = table.column(
        "occurred_at",
        "Occurred at",
        DataType::Timestamp,
        Role::Dimension,
        StorageType::Timestamp,
    );
    let week = table.column(
        "event_week",
        "Week",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let user = table.column(
        "user_id",
        "User",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let account = table.column(
        "account_id",
        "Account",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let age = table.column(
        "account_age_days",
        "Account age (days)",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let plan = table.column(
        "plan",
        "Plan",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let event = table.column(
        "event",
        "Event",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let feature = table.column(
        "feature",
        "Feature",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let channel = table.column(
        "channel",
        "Channel",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _country = table.column(
        "country",
        "Country",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _device = table.column(
        "device",
        "Device",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _seats = table.column(
        "seats",
        "Seats",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let mrr = table.column(
        "mrr",
        "MRR",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let response = table.column(
        "response_minutes",
        "First response (minutes)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let satisfaction = table.column(
        "satisfaction",
        "Satisfaction (1-5)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let priority = table.column(
        "ticket_priority",
        "Ticket priority",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    table.describe(
        &event,
        "signup, active, feature_use, churn, ticket or mrr_snapshot.",
    );
    table.describe(
        &mrr,
        "Monthly recurring revenue, populated only on mrr_snapshot rows; null elsewhere, so a sum is safe.",
    );
    table.describe(
        &response,
        "Minutes to first human response. Populated only on ticket rows.",
    );
    table.describe(
        &age,
        "Days since the account signed up. Churn rows are always at least 60 days old.",
    );
    table.format(&occurred, date_format("MMM d, yyyy HH:mm"));
    table.format(&week, date_format("MMM d, yyyy"));
    table.format(&mrr, money_format());
    table.format(&response, number_format(1));
    table.format(&satisfaction, number_format(0));

    let mut cumulative = Vec::with_capacity(DAYS);
    let mut total_weight = 0.0;
    for day in 0..DAYS {
        let mut weight = 1.0 + 0.50 * day as f64 / DAYS as f64;
        if (60..91).contains(&day) {
            weight += 0.10;
        }
        if day >= JUNE_LAUNCH {
            weight *= 1.12;
        }
        total_weight += weight;
        cumulative.push(total_weight);
    }

    let mut rows = 0_usize;
    let mut event_id = 0_i64;
    while rows < target {
        let day = sample_day(&mut rng, &cumulative, total_weight);
        let date = start + day as i32;
        let progress = day as f64 / DAYS as f64;
        let march = (60..91).contains(&day);
        let after_june = day >= JUNE_LAUNCH;
        let after_september = day as i32 >= SEPTEMBER_PRICE;

        let signup_weight = 0.10;
        let churn_weight = if after_september { 0.055 } else { 0.035 };
        let mrr_weight = 0.08;
        let ticket_weight = if march { 0.38 } else { 0.18 };
        let active_weight = if after_june { 0.40 } else { 0.30 };

        let plan_index = startup_plan(&mut rng);
        let seats_value = startup_seats(&mut rng, plan_index);
        let mut age_value = rng.range(1, 700);
        let channel_name;
        let mut feature_cell = Cell::Null;
        let mut mrr_cell = Cell::Null;
        let mut response_cell = Cell::Null;
        let mut satisfaction_cell = Cell::Null;
        let mut priority_cell = Cell::Null;
        let event_name;

        let roll = rng.f64();
        if roll < signup_weight {
            event_name = "signup";
            age_value = 0;
            channel_name = startup_channel(&mut rng, progress, false);
        } else if roll < signup_weight + churn_weight {
            event_name = "churn";
            age_value = rng.range(60, 900);
            channel_name = startup_channel(&mut rng, progress, true);
        } else if roll < signup_weight + churn_weight + mrr_weight {
            event_name = "mrr_snapshot";
            channel_name = startup_channel(&mut rng, progress, false);
            let price = plan_price(plan_index, day as i32, SEPTEMBER_PRICE)
                * (1.0 + seats_value as f64 * 0.03);
            mrr_cell = Cell::Number(money(price));
        } else if roll < signup_weight + churn_weight + mrr_weight + ticket_weight {
            event_name = "ticket";
            channel_name = startup_channel(&mut rng, progress, false);
            let priority_name = ticket_priority(&mut rng, if march { 0.12 } else { 0.08 });
            let base = match priority_name {
                "Urgent" => 6.0,
                "High" => 28.0,
                "Normal" => 95.0,
                _ => 240.0,
            };
            let mut minutes = base * rng.between(0.6, 1.5);
            if march {
                minutes *= 2.0;
            }
            let score =
                4.25 - match priority_name {
                    "Urgent" => 1.5,
                    "High" => 0.4,
                    _ => 0.0,
                } - if march { 0.5 } else { 0.0 }
                    - if minutes > 180.0 { 0.6 } else { 0.0 }
                    + rng.between(-0.6, 0.6);
            priority_cell = Cell::Text(priority_name.to_owned());
            response_cell = Cell::Number((minutes * 10.0).round() / 10.0);
            satisfaction_cell = Cell::Integer(score.clamp(1.0, 5.0).round() as i64);
        } else if roll < signup_weight + churn_weight + mrr_weight + ticket_weight + active_weight {
            event_name = "active";
            channel_name = startup_channel(&mut rng, progress, false);
        } else {
            event_name = "feature_use";
            channel_name = startup_channel(&mut rng, progress, false);
            let name = if after_june {
                *rng.pick(&FEATURES_AFTER)
            } else {
                *rng.pick(&FEATURES_BEFORE)
            };
            feature_cell = Cell::Text(name.to_owned());
        }

        table.row(vec![
            Cell::Integer(event_id),
            Cell::Timestamp(timestamp_micros(date, rng.range(0, 23), rng.range(0, 59))),
            Cell::Date(week_start(date)),
            Cell::Integer(rng.range(1, 2_500)),
            Cell::Integer(rng.range(1, 500)),
            Cell::Integer(age_value),
            Cell::Text(PLANS[plan_index].0.to_owned()),
            Cell::Text(event_name.to_owned()),
            feature_cell,
            Cell::Text(channel_name.to_owned()),
            Cell::Text((*rng.pick(&COUNTRIES)).to_owned()),
            Cell::Text((*rng.pick(&DEVICES)).to_owned()),
            Cell::Integer(seats_value),
            mrr_cell,
            response_cell,
            satisfaction_cell,
            priority_cell,
        ]);
        rows += 1;
        event_id += 1;
    }

    let table = table.finish();
    let wau = worksheet(
        "startup_pulse",
        "d5-wau",
        "Weekly active users",
        Chart::new(Mark::Line, Some(&week), &user, Agg::CountDistinct)
            .filter(text_filter(&event, "active")),
    );
    let signups_by_week = worksheet(
        "startup_pulse",
        "d5-signups-week",
        "Signups by week and channel",
        Chart::new(Mark::Line, Some(&week), &id, Agg::Count)
            .filter(text_filter(&event, "signup"))
            .color(&channel),
    );
    let signups_by_channel = worksheet(
        "startup_pulse",
        "d5-signups-channel",
        "Signups by channel",
        Chart::new(Mark::Bar, Some(&channel), &id, Agg::Count)
            .filter(text_filter(&event, "signup"))
            .sort(&id, Agg::Count, true),
    );
    let mrr_by_plan = worksheet(
        "startup_pulse",
        "d5-mrr-plan",
        "MRR by plan",
        Chart::bar(&plan, &mrr)
            .filter(text_filter(&event, "mrr_snapshot"))
            .sort(&mrr, Agg::Sum, true),
    );
    let mrr_by_week = worksheet(
        "startup_pulse",
        "d5-mrr-week",
        "MRR by week",
        Chart::line(&week, &mrr).filter(text_filter(&event, "mrr_snapshot")),
    );
    let feature_heatmap = {
        let mut chart = Chart::heatmap(&week, &feature, &id);
        chart.color_agg = Agg::Count;
        worksheet(
            "startup_pulse",
            "d5-feature-heatmap",
            "Feature use by week",
            chart.filter(text_filter(&event, "feature_use")),
        )
    };
    let churn_kpi = worksheet(
        "startup_pulse",
        "d5-churn-kpi",
        "Churn events",
        Chart::new(Mark::Text, None, &id, Agg::Count).filter(text_filter(&event, "churn")),
    );
    let churn_by_plan = worksheet(
        "startup_pulse",
        "d5-churn-plan",
        "Churn by plan",
        Chart::new(Mark::Bar, Some(&plan), &id, Agg::Count)
            .filter(text_filter(&event, "churn"))
            .sort(&id, Agg::Count, true),
    );
    let response_by_week = worksheet(
        "startup_pulse",
        "d5-response-week",
        "Response time by week",
        Chart::new(Mark::Line, Some(&week), &response, Agg::Average)
            .filter(text_filter(&event, "ticket")),
    );
    let tickets_by_priority = worksheet(
        "startup_pulse",
        "d5-priority",
        "Tickets by priority",
        Chart::new(Mark::Bar, Some(&priority), &id, Agg::Count)
            .filter(text_filter(&event, "ticket"))
            .sort(&id, Agg::Count, true),
    );
    let satisfaction_kpi = worksheet(
        "startup_pulse",
        "d5-satisfaction",
        "Satisfaction",
        Chart::new(Mark::Text, None, &satisfaction, Agg::Average)
            .filter(text_filter(&event, "ticket")),
    );
    let slowest_accounts = worksheet(
        "startup_pulse",
        "d5-at-risk",
        "Slowest accounts",
        Chart::new(Mark::Table, Some(&account), &response, Agg::Average)
            .filter(text_filter(&event, "ticket"))
            .sort(&response, Agg::Average, true)
            .limit(10),
    );
    let plan_parameter = parameter(
        "plan_focus",
        "Plan focus",
        DataType::Text,
        Scalar::Text("Team".into()),
    );
    let plan_parameter_sheet = worksheet(
        "startup_pulse",
        "d5-plan-parameter",
        "MRR for one plan",
        Chart::line(&week, &mrr)
            .filter(text_filter(&event, "mrr_snapshot"))
            .filter(parameter_filter(&plan, "plan_focus")),
    );

    let review = report(
        "d5-weekly-review",
        "Weekly business review",
        &[
            wau.clone(),
            signups_by_week.clone(),
            signups_by_channel.clone(),
            mrr_by_plan.clone(),
            feature_heatmap.clone(),
            churn_kpi.clone(),
        ],
        "**Growth, then churn.** Paid-search signups grow month after month, but paid-search accounts churn at roughly twice the organic rate once they are past 60 days old. The June feature launch lifts weekly active users, and the September price change raises both MRR and churn.",
    );
    let support = report(
        "d5-support-retention",
        "Support & retention",
        &[
            response_by_week.clone(),
            tickets_by_priority.clone(),
            satisfaction_kpi.clone(),
            churn_by_plan.clone(),
            mrr_by_week.clone(),
            slowest_accounts.clone(),
            plan_parameter_sheet.clone(),
        ],
        "**A March backlog, then a recovery.** First response peaks in March, and satisfaction dips with it. Lower-priority tickets wait longest, and the plan parameter re-filters the MRR chart without editing it.",
    );

    ExampleContent {
        tables: vec![table],
        worksheets: vec![
            wau,
            signups_by_week,
            signups_by_channel,
            mrr_by_plan,
            mrr_by_week,
            feature_heatmap,
            churn_kpi,
            churn_by_plan,
            response_by_week,
            tickets_by_priority,
            satisfaction_kpi,
            slowest_accounts,
            plan_parameter_sheet,
        ],
        reports: vec![review, support],
        parameters: vec![plan_parameter],
    }
}

struct Product {
    name: &'static str,
    category: &'static str,
    subcategory: &'static str,
    price: f64,
    cost: f64,
    weight: f64,
}

/// DS06: two years of order lines for a small online retailer.
pub fn ds06(scale: Scale) -> ExampleContent {
    const DAYS: usize = 730;
    const RETURNS: [&str; 5] = [
        "Wrong size",
        "Damaged",
        "Not as described",
        "Changed mind",
        "Late delivery",
    ];
    const PRODUCTS: [Product; 12] = [
        Product {
            name: "Trail Mug 350ml",
            category: "Outdoor",
            subcategory: "Drinkware",
            price: 24.0,
            cost: 8.0,
            weight: 26.0,
        },
        Product {
            name: "Summit Daypack",
            category: "Outdoor",
            subcategory: "Bags",
            price: 89.0,
            cost: 41.0,
            weight: 8.0,
        },
        Product {
            name: "Camp Lantern",
            category: "Outdoor",
            subcategory: "Lighting",
            price: 39.0,
            cost: 17.0,
            weight: 9.0,
        },
        Product {
            name: "Field Notebook",
            category: "Home",
            subcategory: "Stationery",
            price: 12.0,
            cost: 3.0,
            weight: 12.0,
        },
        Product {
            name: "Linen Throw",
            category: "Home",
            subcategory: "Textiles",
            price: 68.0,
            cost: 27.0,
            weight: 6.0,
        },
        Product {
            name: "Ceramic Carafe",
            category: "Home",
            subcategory: "Kitchen",
            price: 42.0,
            cost: 18.0,
            weight: 6.0,
        },
        Product {
            name: "Wireless Earbuds",
            category: "Electronics",
            subcategory: "Audio",
            price: 79.0,
            cost: 42.0,
            weight: 5.0,
        },
        Product {
            name: "Desk Charger",
            category: "Electronics",
            subcategory: "Power",
            price: 35.0,
            cost: 19.0,
            weight: 5.0,
        },
        Product {
            name: "Merino Socks",
            category: "Apparel",
            subcategory: "Accessories",
            price: 18.0,
            cost: 7.0,
            weight: 8.0,
        },
        Product {
            name: "Rain Shell",
            category: "Apparel",
            subcategory: "Outerwear",
            price: 129.0,
            cost: 58.0,
            weight: 3.0,
        },
        Product {
            name: "Everyday Tee",
            category: "Apparel",
            subcategory: "Tops",
            price: 28.0,
            cost: 10.0,
            weight: 9.0,
        },
        Product {
            name: "Trail Bar Box",
            category: "Outdoor",
            subcategory: "Food",
            price: 16.0,
            cost: 6.0,
            weight: 7.0,
        },
    ];

    let target = scale.rows(120, 150_000, 150_000);
    let start = days_from_civil(2024, 1, 1);
    let spain_start = days_from_civil(2025, 1, 1);
    let month_starts: Vec<i32> = (2024..=2025)
        .flat_map(|year| (1..=12u32).map(move |month| first_of_month(year, month)))
        .collect();
    let mut rng = Rng::new(0x06_e3_91_2b);

    let mut table = TableBuilder::new("ecommerce", "E-commerce orders", "order_lines");
    let _order_id = table.column(
        "order_id",
        "Order",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let line_id = table.column(
        "line_id",
        "Line",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let date = table.column(
        "date",
        "Date",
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
    let country = table.column(
        "country",
        "Country",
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
    let _segment = table.column(
        "segment",
        "Segment",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _customer = table.column(
        "customer_id",
        "Customer",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let _product_id = table.column(
        "product_id",
        "Product",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let product_name = table.column(
        "product_name",
        "Product name",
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
    let quantity = table.column(
        "quantity",
        "Quantity",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let price = table.column(
        "price",
        "Unit price",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let discount = table.column(
        "discount",
        "Discount",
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
    let returned = table.column(
        "returned",
        "Returned",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    let return_reason = table.column(
        "return_reason",
        "Return reason",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    table.describe(
        &returned,
        "True when the line came back. Outdoor returns roughly double in October to December.",
    );
    table.describe(
        &discount,
        "The discount rate applied to the line, as a fraction of list price.",
    );
    table.format(&date, date_format("MMM d, yyyy"));
    table.format(&month, date_format("MMM yyyy"));
    table.format(&price, money_format());
    table.format(&discount, number_format(2));
    table.format(&revenue, money_format());
    table.format(&cost, money_format());
    table.format(&margin, money_format());

    let total_product_weight: f64 = PRODUCTS.iter().map(|product| product.weight).sum();
    let mut cumulative = Vec::with_capacity(DAYS);
    let mut total_weight = 0.0;
    for day in 0..DAYS {
        let date_value = start + day as i32;
        let month_index = month_starts
            .iter()
            .rposition(|start| *start <= date_value)
            .unwrap_or(0);
        let month_number = (month_index % 12 + 1) as u32;
        let weekday = weekday_name(date_value);
        let weekend = weekday == "Saturday" || weekday == "Sunday";
        let mut weight = if weekend { 1.12 } else { 1.0 };
        weight *= 1.0 + 0.35 * day as f64 / DAYS as f64;
        if (10..=12).contains(&month_number) {
            weight *= 1.18;
        }
        // A deliberate discount push in November 2024.
        if month_index == 10 {
            weight *= 1.70;
        }
        total_weight += weight;
        cumulative.push(total_weight);
    }

    let mut rows = 0_usize;
    let mut order = 0_i64;
    let mut line = 0_i64;
    while rows < target {
        let day = sample_day(&mut rng, &cumulative, total_weight);
        let date_value = start + day as i32;
        let month_index = month_starts
            .iter()
            .rposition(|start| *start <= date_value)
            .unwrap_or(0);
        let month_value = month_starts.get(month_index).copied().unwrap_or(start);
        let month_number = (month_index % 12 + 1) as u32;
        let quarter_four = (10..=12).contains(&month_number);
        let november_push = month_index == 10;

        order += 1;
        let spain_share = if month_index >= 12 {
            let progress = ((date_value - spain_start) as f64 / 364.0).clamp(0.0, 1.0);
            0.04 + 0.14 * progress
        } else {
            0.0
        };
        let country_roll = rng.f64();
        let country_name = if country_roll < spain_share {
            "Spain"
        } else {
            let rest = (country_roll - spain_share) / (1.0 - spain_share);
            if rest < 0.40 {
                "United States"
            } else if rest < 0.58 {
                "United Kingdom"
            } else if rest < 0.72 {
                "Germany"
            } else if rest < 0.86 {
                "Canada"
            } else {
                "France"
            }
        };
        let channel_roll = rng.f64();
        let channel_name = if channel_roll < 0.55 {
            "Web"
        } else if channel_roll < 0.85 {
            "Marketplace"
        } else {
            "Wholesale"
        };
        let segment_roll = rng.f64();
        let segment_name = if segment_roll < 0.65 {
            "Consumer"
        } else if segment_roll < 0.87 {
            "Small business"
        } else {
            "Gift"
        };
        let customer_id = 1_000 + rng.range(0, 20_000);
        let lines = rng.range(1, 4) as usize;

        for _ in 0..lines {
            if rows >= target {
                break;
            }
            line += 1;
            let mut product_roll = rng.f64() * total_product_weight;
            let mut product_index = 0;
            for (index, product) in PRODUCTS.iter().enumerate() {
                if product_roll < product.weight {
                    product_index = index;
                    break;
                }
                product_roll -= product.weight;
            }
            let product = &PRODUCTS[product_index];
            let quantity_value = rng.range(1, 3);
            let channel_multiplier = match channel_name {
                "Web" => 1.0,
                "Marketplace" => 1.04,
                _ => 0.82,
            };
            let unit_price = product.price * channel_multiplier * rng.between(0.97, 1.03);
            let discount_value = if november_push {
                rng.between(0.22, 0.35)
            } else if channel_name == "Wholesale" {
                rng.between(0.10, 0.18)
            } else {
                rng.between(0.02, 0.10)
            };
            let revenue_value = money(unit_price * quantity_value as f64 * (1.0 - discount_value));
            let cost_value = money(product.cost * quantity_value as f64);
            let margin_value = money(revenue_value - cost_value);
            let return_rate = if product.category == "Outdoor" && quarter_four {
                0.12
            } else if product.category == "Outdoor" {
                0.06
            } else if product.category == "Apparel" {
                0.075
            } else {
                0.05
            };
            let returned_value = rng.chance(return_rate);
            let reason_cell = if returned_value {
                let reason = if product.category == "Outdoor" && rng.chance(0.55) {
                    *rng.pick(&["Damaged", "Not as described"])
                } else {
                    *rng.pick(&RETURNS)
                };
                Cell::Text(reason.to_owned())
            } else {
                Cell::Null
            };

            table.row(vec![
                Cell::Integer(order),
                Cell::Integer(line),
                Cell::Date(date_value),
                Cell::Date(month_value),
                Cell::Text(country_name.to_owned()),
                Cell::Text(channel_name.to_owned()),
                Cell::Text(segment_name.to_owned()),
                Cell::Integer(customer_id),
                Cell::Integer(product_index as i64 + 1),
                Cell::Text(product.name.to_owned()),
                Cell::Text(product.category.to_owned()),
                Cell::Text(product.subcategory.to_owned()),
                Cell::Integer(quantity_value),
                Cell::Number(money(unit_price)),
                Cell::Number(money(discount_value)),
                Cell::Number(revenue_value),
                Cell::Number(cost_value),
                Cell::Number(margin_value),
                Cell::Boolean(returned_value),
                reason_cell,
            ]);
            rows += 1;
        }
    }

    let table = table.finish();
    let revenue_line = worksheet(
        "ecommerce",
        "d6-revenue",
        "Monthly revenue",
        Chart::line(&month, &revenue),
    );
    let margin_line = worksheet(
        "ecommerce",
        "d6-margin",
        "Monthly margin",
        Chart::line(&month, &margin),
    );
    let category_bar = worksheet(
        "ecommerce",
        "d6-category",
        "Revenue by category",
        Chart::bar(&category, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(8),
    );
    let country_heatmap = worksheet(
        "ecommerce",
        "d6-country-heatmap",
        "Revenue by country and month",
        Chart::heatmap(&country, &month, &revenue),
    );
    let top_products = worksheet(
        "ecommerce",
        "d6-top-products",
        "Top products by revenue",
        Chart::table(&product_name, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(10),
    );
    let bestsellers = worksheet(
        "ecommerce",
        "d6-bestsellers",
        "Best sellers by quantity",
        Chart::table(&product_name, &quantity)
            .sort(&quantity, Agg::Sum, true)
            .limit(10),
    );
    let return_kpi = worksheet(
        "ecommerce",
        "d6-returns",
        "Returned lines",
        Chart::new(Mark::Text, None, &line_id, Agg::Count).filter(boolean_filter(&returned, true)),
    );
    let returns_by_category = worksheet(
        "ecommerce",
        "d6-returns-category",
        "Returned lines by category",
        Chart::new(Mark::Bar, Some(&category), &line_id, Agg::Count)
            .filter(boolean_filter(&returned, true))
            .sort(&line_id, Agg::Count, true),
    );
    let returns_by_reason = worksheet(
        "ecommerce",
        "d6-return-reasons",
        "Returns by reason",
        Chart::new(Mark::Bar, Some(&return_reason), &line_id, Agg::Count)
            .filter(boolean_filter(&returned, true))
            .sort(&line_id, Agg::Count, true),
    );
    let discount_kpi = worksheet(
        "ecommerce",
        "d6-discount",
        "Average discount",
        Chart::new(Mark::Text, None, &discount, Agg::Average),
    );
    let country_parameter = parameter(
        "country_focus",
        "Country focus",
        DataType::Text,
        Scalar::Text("United States".into()),
    );
    let country_parameter_sheet = worksheet(
        "ecommerce",
        "d6-country-parameter",
        "Revenue for one country",
        Chart::line(&month, &revenue).filter(parameter_filter(&country, "country_focus")),
    );

    let performance = report(
        "d6-revenue-margin",
        "Revenue & margin",
        &[
            discount_kpi.clone(),
            revenue_line.clone(),
            margin_line.clone(),
            category_bar.clone(),
            top_products.clone(),
            bestsellers.clone(),
        ],
        "**A discount November.** Revenue peaks in Q4 2024, but the November discount push lifts revenue while cutting margin: November margin is lower than October even though revenue is higher. The Trail Mug 350ml is the quiet bestseller in units, selling more than twice as many as the next product.",
    );
    let returns = report(
        "d6-returns-markets",
        "Returns & markets",
        &[
            return_kpi.clone(),
            returns_by_category.clone(),
            returns_by_reason.clone(),
            country_heatmap.clone(),
            country_parameter_sheet.clone(),
        ],
        "**Returns and a new market.** Outdoor returns roughly double in Q4, which lifts the Outdoor return lines above the other categories. Spain starts selling in 2025 and its share grows month by month.",
    );

    ExampleContent {
        tables: vec![table],
        worksheets: vec![
            revenue_line,
            margin_line,
            category_bar,
            country_heatmap,
            top_products,
            bestsellers,
            return_kpi,
            returns_by_category,
            returns_by_reason,
            discount_kpi,
            country_parameter_sheet,
        ],
        reports: vec![performance, returns],
        parameters: vec![country_parameter],
    }
}

struct Campaign {
    name: &'static str,
    channel: &'static str,
    weight: f64,
}

#[derive(Clone, Copy)]
struct ChannelProfile {
    impressions_low: i64,
    impressions_high: i64,
    ctr: f64,
    cpc: f64,
    cac: f64,
    roas: f64,
}

fn marketing_profile(channel: &str) -> ChannelProfile {
    match channel {
        "Paid search" => ChannelProfile {
            impressions_low: 900,
            impressions_high: 2_200,
            ctr: 0.052,
            cpc: 1.55,
            cac: 140.0,
            roas: 3.0,
        },
        "Social" => ChannelProfile {
            impressions_low: 3_000,
            impressions_high: 8_000,
            ctr: 0.022,
            cpc: 0.65,
            cac: 38.0,
            roas: 2.5,
        },
        "Display" => ChannelProfile {
            impressions_low: 4_000,
            impressions_high: 10_000,
            ctr: 0.009,
            cpc: 0.45,
            cac: 40.0,
            roas: 1.75,
        },
        "Email" => ChannelProfile {
            impressions_low: 20_000,
            impressions_high: 40_000,
            ctr: 0.030,
            cpc: 0.06,
            cac: 45.0,
            roas: 2.44,
        },
        "Brand" => ChannelProfile {
            impressions_low: 2_000,
            impressions_high: 5_000,
            ctr: 0.028,
            cpc: 1.00,
            cac: 70.0,
            roas: 2.14,
        },
        _ => ChannelProfile {
            impressions_low: 0,
            impressions_high: 0,
            ctr: 0.0,
            cpc: 0.0,
            cac: 0.0,
            roas: 0.0,
        },
    }
}

/// DS07: two years of daily channel and campaign performance.
pub fn ds07(scale: Scale) -> ExampleContent {
    const DAYS: usize = 730;
    const CAMPAIGNS: [Campaign; 12] = [
        Campaign {
            name: "Search - Brand",
            channel: "Paid search",
            weight: 0.12,
        },
        Campaign {
            name: "Search - Generic",
            channel: "Paid search",
            weight: 0.16,
        },
        Campaign {
            name: "Search - Competitor",
            channel: "Paid search",
            weight: 0.06,
        },
        Campaign {
            name: "Social - Prospecting",
            channel: "Social",
            weight: 0.10,
        },
        Campaign {
            name: "Social - Retargeting",
            channel: "Social",
            weight: 0.08,
        },
        Campaign {
            name: "Social - Creator",
            channel: "Social",
            weight: 0.05,
        },
        Campaign {
            name: "Display - Always on",
            channel: "Display",
            weight: 0.08,
        },
        Campaign {
            name: "Display - Seasonal",
            channel: "Display",
            weight: 0.05,
        },
        Campaign {
            name: "Email - Welcome",
            channel: "Email",
            weight: 0.05,
        },
        Campaign {
            name: "Email - Winback",
            channel: "Email",
            weight: 0.04,
        },
        Campaign {
            name: "Brand - Awareness",
            channel: "Brand",
            weight: 0.08,
        },
        Campaign {
            name: "Direct",
            channel: "Direct",
            weight: 0.13,
        },
    ];

    let target = scale.rows(120, 120_000, 500_000);
    let start = days_from_civil(2024, 1, 1);
    let brand_start = days_from_civil(2025, 4, 1);
    let brand_end = days_from_civil(2025, 7, 1);
    let month_starts: Vec<i32> = (2024..=2025)
        .flat_map(|year| (1..=12u32).map(move |month| first_of_month(year, month)))
        .collect();
    let mut rng = Rng::new(0x07_a4_31_9e);

    let mut table = TableBuilder::new("marketing", "Marketing attribution", "daily_performance");
    let date = table.column(
        "date",
        "Date",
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
    let channel = table.column(
        "channel",
        "Channel",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let campaign = table.column(
        "campaign",
        "Campaign",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _ad_group = table.column(
        "ad_group",
        "Ad set",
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
    let impressions = table.column(
        "impressions",
        "Impressions",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let clicks = table.column(
        "clicks",
        "Clicks",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let spend = table.column(
        "spend",
        "Spend",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _signups = table.column(
        "signups",
        "Signups",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let conversions = table.column(
        "conversions",
        "Conversions",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _new_customers = table.column(
        "new_customers",
        "New customers",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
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
    let ctr = table.column(
        "ctr",
        "CTR (%)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let cac = table.column(
        "cac",
        "CAC",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let roas = table.column(
        "roas",
        "ROAS",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let conversion_rate = table.column(
        "conversion_rate",
        "Conversion rate (%)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    table.describe(
        &roas,
        "Last-click revenue divided by spend. Direct traffic has no spend, so its ROAS is null.",
    );
    table.describe(
        &cac,
        "Spend divided by new customers. Null when a row acquired no new customers.",
    );
    table.format(&date, date_format("MMM d, yyyy"));
    table.format(&month, date_format("MMM yyyy"));
    table.format(&impressions, number_format(0));
    table.format(&clicks, number_format(0));
    table.format(&spend, money_format());
    table.format(&revenue, money_format());
    table.format(&cost, money_format());
    table.format(&ctr, number_format(2));
    table.format(&cac, money_format());
    table.format(&roas, number_format(2));
    table.format(&conversion_rate, number_format(2));

    let mut cumulative = Vec::with_capacity(DAYS);
    let mut total_weight = 0.0;
    for day in 0..DAYS {
        let date_value = start + day as i32;
        let month_index = month_starts
            .iter()
            .rposition(|start| *start <= date_value)
            .unwrap_or(0);
        let month_number = (month_index % 12 + 1) as u32;
        let weekday = weekday_name(date_value);
        let weekend = weekday == "Saturday" || weekday == "Sunday";
        let mut weight = if weekend { 0.85 } else { 1.0 };
        if (10..=12).contains(&month_number) {
            weight *= 1.30;
        }
        if (brand_start..brand_end).contains(&date_value) {
            weight *= 1.08;
        }
        total_weight += weight;
        cumulative.push(total_weight);
    }

    let mut rows = 0_usize;
    while rows < target {
        let day = sample_day(&mut rng, &cumulative, total_weight);
        let date_value = start + day as i32;
        let month_index = month_starts
            .iter()
            .rposition(|start| *start <= date_value)
            .unwrap_or(0);
        let month_value = month_starts.get(month_index).copied().unwrap_or(start);
        let month_number = (month_index % 12 + 1) as u32;
        let quarter_four = (10..=12).contains(&month_number);
        let brand_window = (brand_start..brand_end).contains(&date_value);

        let campaign_roll = rng.f64();
        let mut campaign_cursor = 0.0;
        let mut chosen = &CAMPAIGNS[0];
        for option in &CAMPAIGNS {
            campaign_cursor += option.weight;
            if campaign_roll < campaign_cursor {
                chosen = option;
                break;
            }
        }
        if chosen.channel == "Brand" && !brand_window {
            chosen = &CAMPAIGNS[0];
        }
        let creator = chosen.name == "Social - Creator";
        let profile = marketing_profile(chosen.channel);

        let region_roll = rng.f64();
        let region_name = if region_roll < 0.40 {
            "North America"
        } else if region_roll < 0.67 {
            "Europe"
        } else if region_roll < 0.85 {
            "United Kingdom"
        } else {
            "APAC"
        };
        let ad_group_name = format!("Ad set {:02}", rng.range(1, 16));

        let (
            impressions_value,
            clicks_value,
            spend_value,
            signups_value,
            conversions_value,
            new_value,
            revenue_value,
            cost_value,
            ctr_value,
            cac_value,
            roas_value,
            conversion_rate_value,
        ) = if chosen.channel == "Direct" {
            let base_signups = if brand_window { 9.0 } else { 5.0 };
            let signups_count = (base_signups * rng.between(0.6, 1.4)).round() as i64;
            let conversions_count = (signups_count as f64 * 0.65).round() as i64;
            let new_count = (conversions_count as f64 * 0.8).round() as i64;
            let revenue_amount = money(new_count as f64 * 180.0);
            (
                0,
                0,
                0.0,
                signups_count,
                conversions_count,
                new_count,
                revenue_amount,
                money(revenue_amount * 0.32),
                0.0,
                f64::NAN,
                f64::NAN,
                0.0,
            )
        } else {
            let impressions_count = rng.range(profile.impressions_low, profile.impressions_high);
            let mut ctr = profile.ctr * rng.between(0.85, 1.15);
            if creator {
                ctr = 0.115;
            }
            let clicks_count = (impressions_count as f64 * ctr).round() as i64;
            let cpc = profile.cpc * if quarter_four { 1.55 } else { 1.0 };
            let spend_amount = money(clicks_count as f64 * cpc);
            let new_count = if creator {
                0
            } else {
                (spend_amount / profile.cac * rng.between(0.8, 1.2)).round() as i64
            };
            let revenue_amount = if creator {
                0.0
            } else {
                money(spend_amount * profile.roas * rng.between(0.9, 1.1))
            };
            let conversions_count = if creator {
                0
            } else {
                ((new_count as f64 / 0.78).round() as i64).max(new_count)
            };
            let signups_count = if creator {
                (clicks_count as f64 * 0.06).round() as i64
            } else {
                ((conversions_count as f64 / 0.42).round() as i64).max(conversions_count)
            };
            let ctr_value = if impressions_count > 0 {
                clicks_count as f64 / impressions_count as f64 * 100.0
            } else {
                0.0
            };
            let cac_amount = if new_count > 0 {
                spend_amount / new_count as f64
            } else {
                f64::NAN
            };
            let roas_amount = if spend_amount > 0.0 {
                revenue_amount / spend_amount
            } else {
                f64::NAN
            };
            let conversion_value = if clicks_count > 0 {
                conversions_count as f64 / clicks_count as f64 * 100.0
            } else {
                0.0
            };
            (
                impressions_count,
                clicks_count,
                spend_amount,
                signups_count,
                conversions_count,
                new_count,
                revenue_amount,
                money(revenue_amount * 0.32),
                ctr_value,
                cac_amount,
                roas_amount,
                conversion_value,
            )
        };

        table.row(vec![
            Cell::Date(date_value),
            Cell::Date(month_value),
            Cell::Text(chosen.channel.to_owned()),
            Cell::Text(chosen.name.to_owned()),
            Cell::Text(ad_group_name),
            Cell::Text(region_name.to_owned()),
            Cell::Integer(impressions_value),
            Cell::Integer(clicks_value),
            Cell::Number(spend_value),
            Cell::Integer(signups_value),
            Cell::Integer(conversions_value),
            Cell::Integer(new_value),
            Cell::Number(revenue_value),
            Cell::Number(cost_value),
            Cell::Number(ctr_value),
            if cac_value.is_nan() {
                Cell::Null
            } else {
                Cell::Number(money(cac_value))
            },
            if roas_value.is_nan() {
                Cell::Null
            } else {
                Cell::Number((roas_value * 100.0).round() / 100.0)
            },
            Cell::Number((conversion_rate_value * 100.0).round() / 100.0),
        ]);
        rows += 1;
    }

    let table = table.finish();
    let spend_line = worksheet(
        "marketing",
        "d7-spend",
        "Monthly spend by channel",
        Chart::line(&month, &spend).color(&channel),
    );
    let revenue_line = worksheet(
        "marketing",
        "d7-revenue",
        "Monthly revenue by channel",
        Chart::line(&month, &revenue).color(&channel),
    );
    let roas_bar = worksheet(
        "marketing",
        "d7-roas",
        "Average ROAS by channel",
        Chart::new(Mark::Bar, Some(&channel), &roas, Agg::Average).sort(&roas, Agg::Average, true),
    );
    let campaign_heatmap = worksheet(
        "marketing",
        "d7-campaign-heatmap",
        "Conversions by campaign and month",
        Chart::heatmap(&month, &campaign, &conversions),
    );
    let cac_kpi = worksheet(
        "marketing",
        "d7-cac",
        "Average CAC",
        Chart::new(Mark::Text, None, &cac, Agg::Average),
    );
    let campaign_table = worksheet(
        "marketing",
        "d7-campaigns",
        "Campaign performance",
        Chart::table(&campaign, &revenue)
            .sort(&revenue, Agg::Sum, true)
            .limit(12),
    );
    let channel_conversions = worksheet(
        "marketing",
        "d7-conversions",
        "Conversions by channel",
        Chart::bar(&channel, &conversions).sort(&conversions, Agg::Sum, true),
    );
    let region_parameter = parameter(
        "region_focus",
        "Region focus",
        DataType::Text,
        Scalar::Text("North America".into()),
    );
    let region_parameter_sheet = worksheet(
        "marketing",
        "d7-region-parameter",
        "Revenue for one region",
        Chart::line(&month, &revenue).filter(parameter_filter(&region, "region_focus")),
    );

    let roas_report = report(
        "d7-channel-roas",
        "Channel ROAS",
        &[
            cac_kpi.clone(),
            roas_bar.clone(),
            spend_line.clone(),
            revenue_line.clone(),
            campaign_table.clone(),
        ],
        "**Paid search returns the most per dollar and costs the most per customer.** It has the best last-click ROAS of any paid channel and the highest CAC. Social - Creator draws heavy clicks and almost no conversions, and Q4 raises the cost per click. This is descriptive last-click attribution, not a significance test.",
    );
    let campaign_report = report(
        "d7-campaign-review",
        "Campaign heatmap",
        &[
            campaign_heatmap.clone(),
            channel_conversions.clone(),
            roas_bar.clone(),
            region_parameter_sheet.clone(),
            campaign_table.clone(),
        ],
        "**Where the conversions sit.** The campaign-by-month heatmap shows the steady paid-search and email campaigns, a Q2 2025 brand campaign whose spend runs alongside a rise in Direct signups, and the Creator campaign's clicks that never convert.",
    );

    ExampleContent {
        tables: vec![table],
        worksheets: vec![
            spend_line,
            revenue_line,
            roas_bar,
            campaign_heatmap,
            cac_kpi,
            campaign_table,
            channel_conversions,
            region_parameter_sheet,
        ],
        reports: vec![roas_report, campaign_report],
        parameters: vec![region_parameter],
    }
}

/// DS08: a year of support tickets.
pub fn ds08(scale: Scale) -> ExampleContent {
    const DAYS: usize = 365;
    let target = scale.rows(120, 120_000, 300_000);
    let start = days_from_civil(2025, 1, 1);
    let month_starts: Vec<i32> = (1..=12u32)
        .map(|month| first_of_month(2025, month))
        .collect();
    let mut rng = Rng::new(0x08_5d_77_c1);

    let mut table = TableBuilder::new("support", "Support desk", "tickets");
    let ticket_id = table.column(
        "ticket_id",
        "Ticket",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let created = table.column(
        "created_at",
        "Created at",
        DataType::Timestamp,
        Role::Dimension,
        StorageType::Timestamp,
    );
    let resolved = table.column(
        "resolved_at",
        "Resolved at",
        DataType::Timestamp,
        Role::Dimension,
        StorageType::Timestamp,
    );
    let week = table.column(
        "week",
        "Week",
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
    let _weekday = table.column(
        "weekday",
        "Weekday",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _hour = table.column(
        "hour",
        "Hour",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let priority = table.column(
        "priority",
        "Priority",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let team = table.column(
        "team",
        "Team",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let channel = table.column(
        "channel",
        "Channel",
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
    let _status = table.column(
        "status",
        "Status",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let first_response = table.column(
        "first_response_minutes",
        "First response (minutes)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let resolution_hours = table.column(
        "resolution_hours",
        "Resolution (hours)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let satisfaction = table.column(
        "satisfaction",
        "Satisfaction (1-5)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let satisfaction_band = table.column(
        "satisfaction_band",
        "Satisfaction band",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let survey = table.column(
        "survey",
        "Surveys",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let reopened = table.column(
        "reopened",
        "Reopened",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    table.describe(
        &reopened,
        "True when a resolved ticket was reopened. Billing reopens far more often than the other teams.",
    );
    table.describe(
        &satisfaction,
        "Survey score from 1 to 5. Null when the customer did not answer.",
    );
    table.format(&created, date_format("MMM d, yyyy HH:mm"));
    table.format(&resolved, date_format("MMM d, yyyy HH:mm"));
    table.format(&week, date_format("MMM d, yyyy"));
    table.format(&month, date_format("MMM yyyy"));
    table.format(&first_response, number_format(1));
    table.format(&resolution_hours, number_format(2));
    table.format(&satisfaction, number_format(0));

    let mut cumulative = Vec::with_capacity(DAYS);
    let mut total_weight = 0.0;
    for day in 0..DAYS {
        let date_value = start + day as i32;
        let weekday_value = weekday_name(date_value);
        let mut weight = match weekday_value {
            "Monday" => 1.15,
            "Tuesday" => 1.10,
            "Wednesday" => 1.05,
            "Thursday" => 1.0,
            "Friday" => 0.95,
            "Saturday" => 0.55,
            _ => 0.50,
        };
        // The March release produces a three-week spike.
        if (59..=79).contains(&day) {
            weight *= 2.2;
        }
        total_weight += weight;
        cumulative.push(total_weight);
    }

    let hour_weights: [f64; 24] = [
        0.30, 0.20, 0.15, 0.10, 0.10, 0.20, 0.50, 1.20, 3.00, 3.50, 3.20, 2.60, 1.80, 2.80, 3.00,
        2.80, 2.40, 1.80, 1.00, 0.70, 0.50, 0.40, 0.35, 0.30,
    ];
    let total_hour_weight: f64 = hour_weights.iter().sum();

    let mut rows = 0_usize;
    let mut ticket_number = 0_i64;
    while rows < target {
        let day = sample_day(&mut rng, &cumulative, total_weight);
        let date_value = start + day as i32;
        let month_index = month_starts
            .iter()
            .rposition(|start| *start <= date_value)
            .unwrap_or(0);
        let month_value = month_starts.get(month_index).copied().unwrap_or(start);
        let weekday_value = weekday_name(date_value);
        let march_spike = (59..=79).contains(&day);

        ticket_number += 1;
        let mut hour_roll = rng.f64() * total_hour_weight;
        let mut hour_value = 23_i64;
        for (candidate, weight) in hour_weights.iter().enumerate() {
            if hour_roll < *weight {
                hour_value = candidate as i64;
                break;
            }
            hour_roll -= *weight;
        }
        let minute_value = rng.range(0, 59);
        let created_micros = timestamp_micros(date_value, hour_value, minute_value);

        let priority_roll = rng.f64();
        let urgent_share = if march_spike { 0.12 } else { 0.08 };
        let priority_name = if priority_roll < urgent_share {
            "Urgent"
        } else if priority_roll < urgent_share + 0.22 {
            "High"
        } else if priority_roll < urgent_share + 0.72 {
            "Normal"
        } else {
            "Low"
        };
        let team_roll = rng.f64();
        let team_name = if team_roll < 0.40 {
            "Tier 1"
        } else if team_roll < 0.62 {
            "Technical"
        } else if team_roll < 0.78 {
            "Billing"
        } else if team_roll < 0.90 {
            "Onboarding"
        } else {
            "Returns"
        };
        let channel_roll = rng.f64();
        let channel_name = if channel_roll < 0.32 {
            "Chat"
        } else if channel_roll < 0.72 {
            "Email"
        } else if channel_roll < 0.90 {
            "Web form"
        } else {
            "Phone"
        };
        let product_roll = rng.f64();
        let product_name = if product_roll < 0.35 {
            "Core"
        } else if product_roll < 0.57 {
            "Analytics"
        } else if product_roll < 0.75 {
            "Billing"
        } else if product_roll < 0.90 {
            "Mobile"
        } else {
            "API"
        };

        let channel_base = match channel_name {
            "Chat" => 6.0,
            "Phone" => 10.0,
            "Web form" => 40.0,
            _ => 150.0,
        };
        let priority_factor = match priority_name {
            "Urgent" => 0.35,
            "High" => 0.65,
            "Normal" => 1.0,
            _ => 1.5,
        };
        let mut response_minutes = channel_base * priority_factor * rng.between(0.7, 1.4);
        if march_spike {
            response_minutes *= 1.7;
        }
        response_minutes = response_minutes.max(1.0);

        let resolved_ticket = rng.chance(0.965);
        let resolution = if resolved_ticket {
            let base = match priority_name {
                "Urgent" => 3.0,
                "High" => 10.0,
                "Normal" => 26.0,
                _ => 48.0,
            };
            let channel_factor = match channel_name {
                "Chat" => 0.7,
                "Phone" => 0.9,
                "Web form" => 1.0,
                _ => 1.2,
            };
            let mut hours = base * channel_factor * rng.between(0.6, 1.6);
            if march_spike {
                hours *= 1.4;
            }
            Some(hours)
        } else {
            None
        };
        let status_name = if resolved_ticket {
            "Resolved"
        } else if rng.chance(0.55) {
            "Open"
        } else {
            "Pending"
        };
        let reopened_value =
            resolved_ticket && rng.chance(if team_name == "Billing" { 0.30 } else { 0.06 });

        let satisfaction_value = if resolved_ticket && rng.chance(0.62) {
            let mut score = 4.25;
            score += match channel_name {
                "Chat" => 0.35,
                "Email" => -0.15,
                "Phone" => 0.10,
                _ => 0.0,
            };
            score -= match priority_name {
                "Urgent" => 1.5,
                "High" => 0.4,
                _ => 0.0,
            };
            if response_minutes > 180.0 {
                score -= 0.6;
            }
            if response_minutes > 480.0 {
                score -= 0.8;
            }
            if resolution.is_some_and(|hours| hours > 72.0) {
                score -= 0.4;
            }
            if march_spike {
                score -= 0.3;
            }
            if reopened_value {
                score -= 0.7;
            }
            score += rng.between(-0.7, 0.7);
            Some(score.clamp(1.0, 5.0).round() as i64)
        } else {
            None
        };

        table.row(vec![
            Cell::Integer(ticket_number),
            Cell::Timestamp(created_micros),
            resolution.map_or(Cell::Null, |hours| {
                Cell::Timestamp(created_micros + (hours * 3_600.0 * 1_000_000.0) as i64)
            }),
            Cell::Date(week_start(date_value)),
            Cell::Date(month_value),
            Cell::Text(weekday_value.to_owned()),
            Cell::Integer(hour_value),
            Cell::Text(priority_name.to_owned()),
            Cell::Text(team_name.to_owned()),
            Cell::Text(channel_name.to_owned()),
            Cell::Text(product_name.to_owned()),
            Cell::Text(status_name.to_owned()),
            Cell::Number((response_minutes * 10.0).round() / 10.0),
            resolution.map_or(Cell::Null, |hours| {
                Cell::Number((hours * 100.0).round() / 100.0)
            }),
            satisfaction_value.map_or(Cell::Null, Cell::Integer),
            Cell::Text(
                satisfaction_value
                    .map_or("No answer", |score| match score {
                        1 => "1",
                        2 => "2",
                        3 => "3",
                        4 => "4",
                        _ => "5",
                    })
                    .to_owned(),
            ),
            Cell::Number(if satisfaction_value.is_some() {
                1.0
            } else {
                0.0
            }),
            Cell::Boolean(reopened_value),
        ]);
        rows += 1;
    }

    let table = table.finish();
    let volume_line = worksheet(
        "support",
        "d8-volume",
        "Weekly ticket volume",
        Chart::new(Mark::Line, Some(&week), &ticket_id, Agg::Count),
    );
    let response_line = worksheet(
        "support",
        "d8-response",
        "First response by week",
        Chart::new(Mark::Line, Some(&week), &first_response, Agg::Average),
    );
    let priority_bar = worksheet(
        "support",
        "d8-priority",
        "Tickets by priority",
        Chart::new(Mark::Bar, Some(&priority), &ticket_id, Agg::Count).sort(
            &ticket_id,
            Agg::Count,
            true,
        ),
    );
    let team_heatmap = {
        let mut chart = Chart::heatmap(&week, &team, &ticket_id);
        chart.color_agg = Agg::Count;
        worksheet(
            "support",
            "d8-team-heatmap",
            "Tickets by team and week",
            chart,
        )
    };
    let satisfaction_bar = worksheet(
        "support",
        "d8-satisfaction",
        "Satisfaction distribution",
        Chart::bar(&satisfaction_band, &survey),
    );
    let reopen_table = worksheet(
        "support",
        "d8-reopens",
        "Reopens by team",
        Chart::new(Mark::Table, Some(&team), &ticket_id, Agg::Count)
            .filter(boolean_filter(&reopened, true))
            .sort(&ticket_id, Agg::Count, true)
            .limit(10),
    );
    let channel_bar = worksheet(
        "support",
        "d8-channel",
        "First response by channel",
        Chart::new(Mark::Bar, Some(&channel), &first_response, Agg::Average).sort(
            &first_response,
            Agg::Average,
            true,
        ),
    );
    let response_kpi = worksheet(
        "support",
        "d8-kpi",
        "Average first response",
        Chart::new(Mark::Text, None, &first_response, Agg::Average),
    );
    let team_parameter = parameter(
        "team_focus",
        "Team focus",
        DataType::Text,
        Scalar::Text("Billing".into()),
    );
    let team_parameter_sheet = worksheet(
        "support",
        "d8-team-parameter",
        "Volume for one team",
        Chart::new(Mark::Line, Some(&week), &ticket_id, Agg::Count)
            .filter(parameter_filter(&team, "team_focus")),
    );

    let volume_report = report(
        "d8-volume-sla",
        "Volume & SLA",
        &[
            response_kpi.clone(),
            volume_line.clone(),
            response_line.clone(),
            priority_bar.clone(),
            channel_bar.clone(),
            team_heatmap.clone(),
        ],
        "**A March release, then a slow response.** Ticket volume runs about double for three weeks in March, and first response slows with it. Chat answers in minutes while email takes hours, and urgent tickets jump the queue.",
    );
    let satisfaction_report = report(
        "d8-satisfaction-reopen",
        "Satisfaction & reopen",
        &[
            satisfaction_bar.clone(),
            reopen_table.clone(),
            team_heatmap.clone(),
            team_parameter_sheet.clone(),
            response_kpi.clone(),
        ],
        "**Fast is not the same as liked.** Urgent tickets get the fastest first response and the lowest satisfaction scores. Billing reopens far more often than any other team, and its customers rate the result lower. The team parameter re-filters the weekly volume chart.",
    );

    ExampleContent {
        tables: vec![table],
        worksheets: vec![
            volume_line,
            response_line,
            priority_bar,
            team_heatmap,
            satisfaction_bar,
            reopen_table,
            channel_bar,
            response_kpi,
            team_parameter_sheet,
        ],
        reports: vec![volume_report, satisfaction_report],
        parameters: vec![team_parameter],
    }
}
