//! The four extreme examples: DS12 to DS15.
//!
//! Each example is one denormalised table with a single-table model. The data is generated from a
//! fixed seed and spreads every row evenly across 2024-2026, so even the 120-row test scale covers
//! all twelve quarters and the planted trends stay visible.

use slickbi_engine::{Cell, StorageType};
use slickbi_spec::{
    Agg, DataType, FieldFormat, FieldId, Filter, FilterOp, Mark, ParamId, Role, Scalar,
};

use crate::{
    Chart, ExampleContent, Rng, Scale, TableBuilder, first_of_month, money, parameter, report,
    worksheet,
};

/// The number of days in 2024-2026 (2024 is a leap year).
const CALENDAR_DAYS: usize = 1_096;

/// Quarter labels for 2024-2026, three years of four quarters.
const WAVES: [&str; 12] = [
    "Q1 2024", "Q2 2024", "Q3 2024", "Q4 2024", "Q1 2025", "Q2 2025", "Q3 2025", "Q4 2025",
    "Q1 2026", "Q2 2026", "Q3 2026", "Q4 2026",
];

/// A three-year calendar, precomputed once per example.
struct Calendar {
    /// The date of every day, as days since 1970-01-01.
    dates: Vec<i32>,
    /// The first of every month.
    month_starts: Vec<i32>,
    /// The month position (0-35) of every day.
    month_index: Vec<u8>,
    /// The quarter within the year (0-3) of every day.
    quarter_index: Vec<u8>,
    /// The quarter label of every day.
    wave: Vec<&'static str>,
}

fn calendar() -> Calendar {
    let mut cal = Calendar {
        dates: Vec::with_capacity(CALENDAR_DAYS),
        month_starts: Vec::with_capacity(36),
        month_index: Vec::with_capacity(CALENDAR_DAYS),
        quarter_index: Vec::with_capacity(CALENDAR_DAYS),
        wave: Vec::with_capacity(CALENDAR_DAYS),
    };
    for year in 2024_i64..=2026 {
        for month in 1_u32..=12 {
            let start = first_of_month(year, month);
            let next = if month == 12 {
                first_of_month(year + 1, 1)
            } else {
                first_of_month(year, month + 1)
            };
            let month_pos = cal.month_starts.len() as u8;
            let quarter = ((month - 1) / 3) as usize;
            let label = WAVES[(year - 2024) as usize * 4 + quarter];
            cal.month_starts.push(start);
            for offset in 0..(next - start) {
                cal.dates.push(start + offset);
                cal.month_index.push(month_pos);
                cal.quarter_index.push(quarter as u8);
                cal.wave.push(label);
            }
        }
    }
    cal
}

/// The day index for a row. 977 and 1,096 are coprime, so consecutive rows walk every part of the
/// three years and every quarter gets its share even at the test scale.
fn day_for(row: usize) -> usize {
    row.wrapping_mul(977) % CALENDAR_DAYS
}

/// Picks an index from cumulative probabilities, the last of which is 1.0.
fn weighted(rng: &mut Rng, cumulative: &[f64]) -> usize {
    let value = rng.f64();
    cumulative
        .iter()
        .position(|bound| value < *bound)
        .unwrap_or(cumulative.len() - 1)
}

fn number_2(value: f64) -> Cell {
    Cell::Number(money(value))
}

fn number_1(value: f64) -> Cell {
    Cell::Number((value * 10.0).round() / 10.0)
}

// ---------------------------------------------------------------------------
// DS12: Fortune 100 consumer research
// ---------------------------------------------------------------------------

const MARKETS: [(&str, &str); 5] = [
    ("United States", "North America"),
    ("United Kingdom", "Europe"),
    ("Germany", "Europe"),
    ("Japan", "Asia Pacific"),
    ("Brazil", "Latin America"),
];
const MARKET_CUM: [f64; 5] = [0.42, 0.60, 0.76, 0.90, 1.0];
const MARKET_SPEND: [f64; 5] = [
    12_000_000.0,
    6_000_000.0,
    5_200_000.0,
    4_100_000.0,
    2_400_000.0,
];
const MARKET_SALES: [f64; 5] = [
    48_000_000.0,
    19_000_000.0,
    16_000_000.0,
    14_000_000.0,
    8_000_000.0,
];
const SEASON: [f64; 12] = [
    0.92, 0.90, 0.95, 0.98, 1.00, 1.02, 1.05, 1.04, 1.00, 0.98, 1.06, 1.10,
];
const BRANDS: [&str; 4] = ["Verdant", "Auria", "Lumen", "Kestrel"];
const CATEGORIES: [&str; 3] = ["Home Care", "Personal Care", "Beverages"];
const PRODUCTS: [[&str; 3]; 4] = [
    [
        "Verdant Fresh Wash",
        "Verdant Body Wash",
        "Verdant Sparkling Water",
    ],
    ["Auria Clean Plus", "Auria Soft Care", "Auria Mineral Water"],
    ["Lumen Wash", "Lumen Skin", "Lumen Fizz"],
    ["Kestrel Home", "Kestrel Care", "Kestrel Spring"],
];
const AGE_BANDS: [&str; 5] = ["18-24", "25-34", "35-44", "45-54", "55+"];
const INCOME_BANDS: [&str; 3] = ["Low", "Middle", "High"];
const GENDERS: [&str; 3] = ["Female", "Male", "Other"];
const SOURCES: [&str; 3] = ["Survey", "Review", "Social"];
const SOURCE_CUM: [f64; 3] = [0.50, 0.80, 1.0];
const CHANNELS: [&str; 6] = ["TV", "Social", "Search", "Display", "Retail", "None"];
const CHANNEL_RECALL: [f64; 6] = [0.32, 0.58, 0.76, 0.90, 0.98, 1.0];
const CHANNEL_NO_RECALL: [f64; 6] = [0.10, 0.20, 0.40, 0.55, 0.70, 1.0];
const CAMPAIGNS: [&str; 4] = ["Spring Refresh", "Summer Play", "Q3 Reach", "Holiday Boost"];
const AWARENESS_BASE: [f64; 4] = [0.74, 0.56, 0.36, 0.32];
const CONSIDERATION_BASE: [f64; 4] = [0.41, 0.27, 0.19, 0.15];
const PRICE_BASE: [f64; 3] = [8.4, 10.8, 4.2];
const BRAND_PRICE: [f64; 4] = [1.00, 0.92, 0.78, 0.82];
const NPS_BASE: [f64; 4] = [7.6, 7.0, 7.2, 6.9];
const COMPLAINTS: [&str; 5] = [
    "Bottle leaks in transit",
    "Arrived leaking, the box was soaked",
    "The cap leaks every time I use it",
    "Leaked over the rest of the groceries",
    "Bottle arrived half empty and sticky",
];
const REVIEWS_POSITIVE: [&str; 5] = [
    "Works well, would buy again",
    "Good value for the size",
    "Gentle and smells clean",
    "Lasts longer than the old one",
    "Simple packaging, no fuss",
];
const REVIEWS_MIXED: [&str; 5] = [
    "Fine, but the price went up",
    "Does the job, nothing special",
    "Wanted to like it more",
    "Smaller than it looks",
    "Formula changed and I noticed",
];
const SURVEY_QUOTES: [&str; 5] = [
    "Recognise the brand, not sure about the product",
    "I would consider it at the right price",
    "Seen the campaign, still comparing",
    "My usual brand is cheaper",
    "Good to see it on the shelf again",
];

/// DS12: a consumer brand tracker over three years of signals.
pub fn ds12(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 15_000_000);
    let cal = calendar();
    let mut rng = Rng::new(0x0012_c0ff_ee12);
    let mut table = TableBuilder::new("consumer_research", "Consumer research", "consumer_signals");

    let _signal_id = table.column(
        "signal_id",
        "Signal",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let signal_date = table.column(
        "signal_date",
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
    let wave = table.column(
        "wave",
        "Wave",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let source = table.column(
        "source",
        "Source",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let market = table.column(
        "market",
        "Market",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _region = table.column(
        "region",
        "Region",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let consumer_id = table.column(
        "consumer_id",
        "Consumer",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let segment = table.column(
        "segment",
        "Segment",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let age_band = table.column(
        "age_band",
        "Age band",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let income_band = table.column(
        "income_band",
        "Income band",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _gender = table.column(
        "gender",
        "Gender",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _tenure = table.column(
        "tenure_months",
        "Tenure (months)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let brand = table.column(
        "brand",
        "Brand",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let competitor = table.column(
        "competitor_flag",
        "Competitor",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    let _category = table.column(
        "category",
        "Category",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let product = table.column(
        "product",
        "Product",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let price_paid = table.column(
        "price_paid",
        "Price paid",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let awareness = table.column(
        "awareness",
        "Awareness",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let consideration = table.column(
        "consideration",
        "Consideration",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let purchase_intent = table.column(
        "purchase_intent",
        "Purchase intent",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let nps = table.column(
        "nps",
        "NPS",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let ad_recall = table.column(
        "ad_recall",
        "Ad recall",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let media_channel = table.column(
        "media_channel",
        "Media channel",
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
    let sentiment = table.column(
        "sentiment",
        "Sentiment",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let review_rating = table.column(
        "review_rating",
        "Review rating",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let verbatim = table.column(
        "verbatim",
        "Verbatim",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _helpful_votes = table.column(
        "helpful_votes",
        "Helpful votes",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let survey_weight = table.column(
        "survey_weight",
        "Survey weight",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let media_spend = table.column(
        "media_spend",
        "Media spend",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let category_sales = table.column(
        "category_sales",
        "Category sales",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );

    table.format(
        &signal_date,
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
    table.format(
        &price_paid,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &purchase_intent,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &sentiment,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &review_rating,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &survey_weight,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &media_spend,
        FieldFormat::Number {
            decimals: 0,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &category_sales,
        FieldFormat::Number {
            decimals: 0,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.describe(
        &competitor,
        "True when the signal is about a competing brand rather than the flagship.",
    );
    table.describe(
        &awareness,
        "1 when the consumer is aware of the brand, 0 when not.",
    );
    table.describe(
        &nps,
        "Likely-to-recommend score, 0 to 10. The report uses the mean, not a promoter share.",
    );
    table.describe(
        &survey_weight,
        "Design weight for the signal. The MVP shows the mean; weighted means are a worksheet calculation.",
    );

    for row in 0..target {
        let day = day_for(row);
        let date = cal.dates[day];
        let month_pos = cal.month_index[day] as usize;
        let month_date = cal.month_starts[month_pos];
        let month_num = month_pos % 12 + 1;
        let year = 2024 + (month_pos / 12) as i64;
        let q3 = cal.quarter_index[day] == 2;

        let market_idx = weighted(&mut rng, &MARKET_CUM);
        let (market_name, region_name) = MARKETS[market_idx];

        let age_value = rng.f64();
        let (age, under_35) = if age_value < 0.17 {
            (AGE_BANDS[0], true)
        } else if age_value < 0.44 {
            (AGE_BANDS[1], true)
        } else if age_value < 0.69 {
            (AGE_BANDS[2], false)
        } else if age_value < 0.87 {
            (AGE_BANDS[3], false)
        } else {
            (AGE_BANDS[4], false)
        };

        let income_value = rng.f64();
        let income_idx = if income_value < 0.32 {
            0
        } else if income_value < 0.76 {
            1
        } else {
            2
        };
        let income = INCOME_BANDS[income_idx];
        let value_segment = income_idx == 0;

        let gender_value = rng.f64();
        let gender_name = if gender_value < 0.51 {
            GENDERS[0]
        } else if gender_value < 0.98 {
            GENDERS[1]
        } else {
            GENDERS[2]
        };

        // The new-customer share steps up after the September 2025 promotion.
        let new_share = if month_pos >= 20 { 0.40 } else { 0.28 };
        let segment_value = rng.f64();
        let segment_name = if segment_value < new_share {
            "New"
        } else if segment_value < new_share + 0.26 {
            "Returning"
        } else if segment_value < new_share + 0.40 {
            "Loyal"
        } else {
            "At risk"
        };

        // Lumen gains among under-35s in the United Kingdom, a little more each year.
        let mut lumen_share = 0.14;
        if market_idx == 1 && under_35 {
            lumen_share += 0.08 + 0.05 * (year - 2024) as f64;
        }
        let brand_value = rng.f64();
        let brand_idx = if brand_value < 0.48 {
            0
        } else if brand_value < 0.68 {
            1
        } else if brand_value < 0.68 + lumen_share {
            2
        } else {
            3
        };
        let brand_name = BRANDS[brand_idx];
        let is_competitor = brand_idx != 0;

        let category_value = rng.f64();
        let category_idx = if category_value < 0.45 {
            0
        } else if category_value < 0.85 {
            1
        } else {
            2
        };
        let category_name = CATEGORIES[category_idx];
        let product_name = PRODUCTS[brand_idx][category_idx];

        let tenure_months = if segment_name == "New" {
            rng.range(0, 6)
        } else {
            rng.range(7, 84)
        };

        // A 12% price rise for the flagship's value shoppers from January 2025.
        let value_price_rise = brand_idx == 0 && value_segment && month_pos >= 12;
        let mut price = PRICE_BASE[category_idx] * BRAND_PRICE[brand_idx] + rng.between(-0.6, 0.8);
        if value_price_rise {
            price *= 1.12;
        }
        let price = money(price.max(0.8));

        let mut awareness_p = AWARENESS_BASE[brand_idx] + tenure_months as f64 * 0.0007;
        if q3 && brand_idx == 0 {
            awareness_p += 0.10;
        }
        if market_idx == 1 && brand_idx == 2 && under_35 {
            awareness_p += 0.05;
        }
        let is_aware = if rng.chance(awareness_p.clamp(0.02, 0.98)) {
            1
        } else {
            0
        };

        // Consideration gets no Q3 lift: the campaign buys awareness, not intent.
        let mut consideration_p = CONSIDERATION_BASE[brand_idx];
        if market_idx == 1 && brand_idx == 2 && under_35 {
            consideration_p += 0.12;
        }
        let considers = if rng.chance(consideration_p.clamp(0.02, 0.98)) {
            1
        } else {
            0
        };

        let mut recall_p = 0.32;
        if q3 {
            recall_p += 0.10;
        }
        if q3 && brand_idx == 0 {
            recall_p += 0.10;
        }
        let recalls = if rng.chance(recall_p) { 1 } else { 0 };

        let source_idx = weighted(&mut rng, &SOURCE_CUM);
        let source_name = SOURCES[source_idx];

        let complaint_product = brand_idx == 0 && category_idx == 0;
        let mut sentiment_value = match source_idx {
            0 => rng.between(-0.1, 0.55),
            1 => rng.between(-0.7, 0.8),
            _ => rng.between(-0.9, 0.6),
        };
        if complaint_product && source_idx != 0 {
            sentiment_value = rng.between(-0.95, -0.35);
        }
        let sentiment_value = (sentiment_value * 100.0).round() / 100.0;

        let rating = if source_idx == 0 {
            Cell::Null
        } else {
            number_1((3.7 + sentiment_value * 1.3 + rng.between(-0.4, 0.4)).clamp(1.0, 5.0))
        };

        let helpful = if source_idx == 0 {
            0
        } else {
            rng.range(0, 60) + if complaint_product { 40 } else { 0 }
        };

        let mut nps_value = NPS_BASE[brand_idx] + sentiment_value * 1.6;
        nps_value += if considers == 1 { 0.5 } else { -0.3 };
        if value_price_rise {
            nps_value -= 1.4;
        }
        let nps_value = (nps_value + rng.between(-1.2, 1.2))
            .clamp(0.0, 10.0)
            .round() as i64;

        let intent =
            (1.6 + considers as f64 * 1.7 + sentiment_value * 0.5 + rng.between(-0.7, 0.7))
                .clamp(1.0, 5.0);

        let channel_idx = weighted(
            &mut rng,
            if recalls == 1 {
                &CHANNEL_RECALL
            } else {
                &CHANNEL_NO_RECALL
            },
        );
        let channel = CHANNELS[channel_idx];

        let quote = if source_idx == 0 {
            *rng.pick(&SURVEY_QUOTES)
        } else if complaint_product && rng.chance(0.7) {
            *rng.pick(&COMPLAINTS)
        } else if sentiment_value < 0.0 {
            *rng.pick(&REVIEWS_MIXED)
        } else {
            *rng.pick(&REVIEWS_POSITIVE)
        };

        let weight = (rng.between(0.4, 2.6) * 100.0).round() / 100.0;
        let spend = money(
            MARKET_SPEND[market_idx]
                * if q3 { 1.45 } else { 0.90 }
                * (1.0 + 0.08 * (year - 2024) as f64),
        );
        let sales = money(
            MARKET_SALES[market_idx] * SEASON[month_num - 1] * (1.0 + 0.07 * (year - 2024) as f64),
        );

        table.row(vec![
            Cell::Integer(row as i64 + 1),
            Cell::Date(date),
            Cell::Date(month_date),
            Cell::Text(cal.wave[day].to_owned()),
            Cell::Text(source_name.to_owned()),
            Cell::Text(market_name.to_owned()),
            Cell::Text(region_name.to_owned()),
            Cell::Integer(rng.range(10_000, 999_999)),
            Cell::Text(segment_name.to_owned()),
            Cell::Text(age.to_owned()),
            Cell::Text(income.to_owned()),
            Cell::Text(gender_name.to_owned()),
            Cell::Integer(tenure_months),
            Cell::Text(brand_name.to_owned()),
            Cell::Boolean(is_competitor),
            Cell::Text(category_name.to_owned()),
            Cell::Text(product_name.to_owned()),
            number_2(price),
            Cell::Integer(is_aware),
            Cell::Integer(considers),
            number_1(intent),
            Cell::Integer(nps_value),
            Cell::Integer(recalls),
            Cell::Text(channel.to_owned()),
            Cell::Text(CAMPAIGNS[cal.quarter_index[day] as usize].to_owned()),
            number_2(sentiment_value),
            rating,
            Cell::Text(quote.to_owned()),
            Cell::Integer(helpful),
            Cell::Number(weight),
            Cell::Number(spend),
            Cell::Number(sales),
        ]);
    }

    let table = table.finish();

    let awareness_wave = worksheet(
        "consumer_research",
        "d12-awareness-wave",
        "Awareness by wave and brand",
        Chart::new(Mark::Bar, Some(&wave), &awareness, Agg::Average).color(&brand),
    );
    let consideration_wave = worksheet(
        "consumer_research",
        "d12-consideration-wave",
        "Consideration by wave and brand",
        Chart::new(Mark::Bar, Some(&wave), &consideration, Agg::Average).color(&brand),
    );
    let nps_trend = worksheet(
        "consumer_research",
        "d12-nps-trend",
        "NPS by month",
        Chart::new(Mark::Line, Some(&month), &nps, Agg::Average).color(&brand),
    );
    let mut heat = Chart::heatmap(&market, &month, &awareness);
    heat.color_agg = Agg::Average;
    let market_heatmap = worksheet(
        "consumer_research",
        "d12-market-heatmap",
        "Awareness by market and month",
        heat,
    );
    let segment_table = worksheet(
        "consumer_research",
        "d12-segment-table",
        "Segment comparison",
        Chart::new(Mark::Table, Some(&segment), &nps, Agg::Average).sort(&nps, Agg::Average, true),
    );
    let verbatim_table = worksheet(
        "consumer_research",
        "d12-verbatim-table",
        "Verbatims",
        Chart::new(Mark::Table, Some(&product), &verbatim, Agg::None)
            .filter(Filter {
                field: FieldId::new(&source),
                op: FilterOp::Equal,
                values: vec![Scalar::Text("Review".to_owned())],
                parameter: None,
            })
            .limit(20),
    );
    let recall_spend = worksheet(
        "consumer_research",
        "d12-recall-spend",
        "Ad recall and media spend",
        Chart::new(Mark::Point, Some(&media_spend), &ad_recall, Agg::Average).color(&campaign),
    );
    let segment_mix = worksheet(
        "consumer_research",
        "d12-segment-mix",
        "Signals by segment and brand",
        Chart::new(Mark::Bar, Some(&segment), &consumer_id, Agg::Count).color(&brand),
    );
    let competitor_share = worksheet(
        "consumer_research",
        "d12-competitor-share",
        "Share of signals by brand",
        Chart::new(Mark::Bar, Some(&brand), &consumer_id, Agg::Count).sort(
            &consumer_id,
            Agg::Count,
            true,
        ),
    );
    let campaign_recall = worksheet(
        "consumer_research",
        "d12-campaign-recall",
        "Ad recall by campaign",
        Chart::new(Mark::Bar, Some(&campaign), &ad_recall, Agg::Average),
    );
    let value_price = worksheet(
        "consumer_research",
        "d12-value-price",
        "Value price paid by month",
        Chart::new(Mark::Line, Some(&month), &price_paid, Agg::Average)
            .color(&brand)
            .filter(Filter {
                field: FieldId::new(&income_band),
                op: FilterOp::Equal,
                values: vec![Scalar::Text("Low".to_owned())],
                parameter: None,
            }),
    );
    let value_nps = worksheet(
        "consumer_research",
        "d12-value-nps",
        "Value-segment NPS by month",
        Chart::new(Mark::Line, Some(&month), &nps, Agg::Average)
            .color(&brand)
            .filter(Filter {
                field: FieldId::new(&income_band),
                op: FilterOp::Equal,
                values: vec![Scalar::Text("Low".to_owned())],
                parameter: None,
            }),
    );
    let uk_under35 = worksheet(
        "consumer_research",
        "d12-uk-under35",
        "Consideration among UK under-35s",
        Chart::new(Mark::Bar, Some(&wave), &consideration, Agg::Average)
            .color(&brand)
            .filter(Filter {
                field: FieldId::new(&market),
                op: FilterOp::Equal,
                values: vec![Scalar::Text("United Kingdom".to_owned())],
                parameter: None,
            })
            .filter(Filter {
                field: FieldId::new(&age_band),
                op: FilterOp::In,
                values: vec![
                    Scalar::Text("18-24".to_owned()),
                    Scalar::Text("25-34".to_owned()),
                ],
                parameter: None,
            }),
    );
    let uk_under35_share = worksheet(
        "consumer_research",
        "d12-uk-under35-share",
        "Signal share among UK under-35s",
        Chart::new(Mark::Bar, Some(&wave), &consumer_id, Agg::Count)
            .color(&brand)
            .filter(Filter {
                field: FieldId::new(&market),
                op: FilterOp::Equal,
                values: vec![Scalar::Text("United Kingdom".to_owned())],
                parameter: None,
            })
            .filter(Filter {
                field: FieldId::new(&age_band),
                op: FilterOp::In,
                values: vec![
                    Scalar::Text("18-24".to_owned()),
                    Scalar::Text("25-34".to_owned()),
                ],
                parameter: None,
            }),
    );
    let new_customers = worksheet(
        "consumer_research",
        "d12-new-customers",
        "New-customer signals by month",
        Chart::new(Mark::Line, Some(&month), &consumer_id, Agg::Count).filter(Filter {
            field: FieldId::new(&segment),
            op: FilterOp::Equal,
            values: vec![Scalar::Text("New".to_owned())],
            parameter: None,
        }),
    );
    let channel_recall = worksheet(
        "consumer_research",
        "d12-channel-recall",
        "Ad recall by media channel",
        Chart::new(Mark::Bar, Some(&media_channel), &ad_recall, Agg::Average).sort(
            &ad_recall,
            Agg::Average,
            true,
        ),
    );
    let market_parameter = worksheet(
        "consumer_research",
        "d12-market-parameter",
        "Awareness in the focus market",
        Chart::new(Mark::Bar, Some(&wave), &awareness, Agg::Average)
            .color(&brand)
            .filter(Filter {
                field: FieldId::new(&market),
                op: FilterOp::Equal,
                values: Vec::new(),
                parameter: Some(ParamId::new("focus_market")),
            }),
    );

    let sheets = vec![
        awareness_wave,
        consideration_wave,
        nps_trend,
        market_heatmap,
        segment_table,
        verbatim_table,
        recall_spend,
        segment_mix,
        competitor_share,
        campaign_recall,
        value_price,
        value_nps,
        uk_under35,
        uk_under35_share,
        new_customers,
        channel_recall,
        market_parameter,
    ];

    let reports = vec![
        report(
            "d12-brand-tracker",
            "Brand tracker",
            &sheets[0..6],
            "**The Q3 campaign lifts awareness but not consideration.** Verdant awareness rises in every third quarter while consideration and purchase intent stay flat. The verbatim table shows the leak complaint clustering on Verdant Fresh Wash.",
        ),
        report(
            "d12-campaign",
            "Campaign & segment deep dive",
            &sheets[6..16],
            "**Recall follows spend; intent does not follow recall.** Lumen gains among under-35s in the United Kingdom, new-customer signals step up after the September 2025 promotion, and the 12% price rise for value shoppers from January 2025 pulls their NPS down.",
        ),
        report(
            "d12-board",
            "Board pack",
            &[
                &sheets[0],
                &sheets[2],
                &sheets[3],
                &sheets[7],
                &sheets[8],
                &sheets[16],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**One flagship, one challenger, one price problem.** Awareness tracks the Q3 campaign, Lumen grows among younger buyers in the United Kingdom, and value-segment NPS falls after the price rise. No statistical-significance or forecasting claims are made.",
        ),
    ];

    ExampleContent {
        tables: vec![table],
        worksheets: sheets,
        reports,
        parameters: vec![parameter(
            "focus_market",
            "Focus market",
            DataType::Text,
            Scalar::Text("United Kingdom".into()),
        )],
    }
}

// ---------------------------------------------------------------------------
// DS13: hospital operations
// ---------------------------------------------------------------------------

const SITES: [(&str, &str, i64); 4] = [
    ("Central Hospital", "Metro", 420),
    ("Northside Hospital", "North", 310),
    ("Riverside Hospital", "West", 280),
    ("Harbour Hospital", "South", 220),
];
const SITE_CUM: [f64; 4] = [0.36, 0.62, 0.83, 1.0];
const DEPTS: [(&str, &str, &str, i64, i64); 8] = [
    (
        "Emergency",
        "Emergency Medicine",
        "Respiratory infection",
        48,
        2,
    ),
    ("Cardiology", "Cardiovascular", "Cardiac event", 34, 3),
    (
        "Orthopaedics",
        "Musculoskeletal",
        "Orthopaedic injury",
        26,
        4,
    ),
    ("Oncology", "Cancer Care", "Cancer treatment", 30, 4),
    ("Maternity", "Women's Health", "Delivery", 22, 2),
    ("General Surgery", "Surgical", "Digestive condition", 30, 3),
    ("Respiratory", "Medicine", "Respiratory infection", 24, 3),
    ("Paediatrics", "Children's", "Paediatric illness", 18, 2),
];
const DEPT_SUMMER: [f64; 8] = [0.14, 0.27, 0.39, 0.50, 0.59, 0.73, 0.86, 1.0];
const DEPT_WINTER: [f64; 8] = [0.18, 0.29, 0.39, 0.49, 0.57, 0.69, 0.88, 1.0];
const SEVERITIES: [&str; 4] = ["Minor", "Moderate", "Major", "Severe"];
const SEVERITY_CUM: [f64; 4] = [0.34, 0.72, 0.92, 1.0];
const ICU_RATE: [f64; 4] = [0.005, 0.03, 0.22, 0.55];
const AGES: [&str; 6] = ["0-17", "18-34", "35-49", "50-64", "65-79", "80+"];
const AGE_CUM: [f64; 6] = [0.08, 0.30, 0.52, 0.72, 0.90, 1.0];
const PAYERS: [&str; 4] = ["Medicare", "Medicaid", "Private", "Self-pay"];
const PAYER_CUM: [f64; 4] = [0.42, 0.68, 0.93, 1.0];
const SHIFTS: [&str; 3] = ["Day", "Evening", "Night"];
const SHIFT_CUM: [f64; 3] = [0.45, 0.80, 1.0];
const TEAMS: [&str; 3] = ["Team A", "Team B", "Team C"];
const PROCEDURES: [[&str; 2]; 8] = [
    ["Assessment and observation", "Wound care"],
    ["Angioplasty", "Pacemaker insertion"],
    ["Joint replacement", "Fracture repair"],
    ["Chemotherapy", "Radiotherapy planning"],
    ["Delivery", "Antenatal assessment"],
    ["Laparoscopic repair", "Appendectomy"],
    ["Bronchoscopy", "Oxygen therapy"],
    ["Paediatric assessment", "Observation"],
];

/// DS13: three years of synthetic hospital encounters.
pub fn ds13(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 10_000_000);
    let cal = calendar();
    let mut rng = Rng::new(0x13_40_5b_1a_13);
    let mut table = TableBuilder::new("hospital_operations", "Hospital operations", "encounters");

    let encounter_id = table.column(
        "encounter_id",
        "Encounter",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let _patient_id = table.column(
        "patient_id",
        "Patient",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let admit_date = table.column(
        "admit_date",
        "Admit date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let discharge_date = table.column(
        "discharge_date",
        "Discharge date",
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
    let quarter = table.column(
        "quarter",
        "Quarter",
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
    let _region = table.column(
        "region",
        "Region",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let department = table.column(
        "department",
        "Department",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _service_line = table.column(
        "service_line",
        "Service line",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _diagnosis_group = table.column(
        "diagnosis_group",
        "Diagnosis group",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let severity = table.column(
        "severity",
        "Severity",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _age_band = table.column(
        "age_band",
        "Age band",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _sex = table.column(
        "sex",
        "Sex",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let payer = table.column(
        "payer",
        "Payer",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let length_of_stay = table.column(
        "length_of_stay",
        "Length of stay (days)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _icu = table.column(
        "icu",
        "ICU",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let readmitted = table.column(
        "readmitted_30d",
        "Readmitted within 30 days",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let cost = table.column(
        "cost",
        "Cost",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let charged = table.column(
        "charged",
        "Charged",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let staffed_beds = table.column(
        "staffed_beds",
        "Staffed beds",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let occupancy = table.column(
        "occupancy",
        "Occupancy",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let wait_minutes = table.column(
        "wait_minutes",
        "Wait (minutes)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let satisfaction = table.column(
        "satisfaction",
        "Satisfaction (1-5)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let disposition = table.column(
        "discharge_disposition",
        "Discharge disposition",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _procedure = table.column(
        "primary_procedure",
        "Primary procedure",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _attending_team = table.column(
        "attending_team",
        "Attending team",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _shift = table.column(
        "shift",
        "Shift",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let weekend_discharge = table.column(
        "weekend_discharge",
        "Discharge day",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );

    for field in [&admit_date, &discharge_date] {
        table.format(
            field,
            FieldFormat::Date {
                pattern: "MMM d, yyyy".into(),
            },
        );
    }
    table.format(
        &month,
        FieldFormat::Date {
            pattern: "MMM yyyy".into(),
        },
    );
    table.format(
        &cost,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &charged,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &occupancy,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &satisfaction,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.describe(
        &readmitted,
        "1 when the synthetic patient returns within 30 days, 0 when not.",
    );
    table.describe(
        &occupancy,
        "Staffed-bed occupancy for the site in that month, in percent.",
    );

    for row in 0..target {
        let day = day_for(row);
        let date = cal.dates[day];
        let month_pos = cal.month_index[day] as usize;
        let month_date = cal.month_starts[month_pos];
        let month_num = month_pos % 12 + 1;
        let winter = matches!(month_num, 12 | 1 | 2);

        let site_idx = weighted(&mut rng, &SITE_CUM);
        let (site_name, region_name, base_beds) = SITES[site_idx];

        let dept_idx = weighted(&mut rng, if winter { &DEPT_WINTER } else { &DEPT_SUMMER });
        let (dept_name, service, diagnosis, base_wait, base_los) = DEPTS[dept_idx];

        let severity_idx = weighted(&mut rng, &SEVERITY_CUM);
        let severity_idx = if winter && matches!(dept_idx, 0 | 6) {
            (severity_idx + 1).min(3)
        } else {
            severity_idx
        };
        let severity_name = SEVERITIES[severity_idx];

        let age_idx = if dept_idx == 4 {
            if rng.chance(0.55) { 1 } else { 2 }
        } else {
            weighted(&mut rng, &AGE_CUM)
        };
        let age = AGES[age_idx];
        let sex_name = if dept_idx == 4 || rng.chance(0.51) {
            "Female"
        } else {
            "Male"
        };

        let payer_idx = weighted(&mut rng, &PAYER_CUM);
        let payer_name = PAYERS[payer_idx];

        let los = (base_los
            + severity_idx as i64
            + if winter && matches!(dept_idx, 0 | 6) {
                1
            } else {
                0
            }
            + rng.range(-1, 2))
        .clamp(1, 21) as i32;

        let mut discharge = date + los;
        let mut weekend = (day + los as usize) % 7 >= 5;
        if weekend && los > 2 && rng.chance(0.30) {
            discharge -= 1;
            weekend = (day + los as usize - 1) % 7 >= 5;
        }

        let icu_value = if rng.chance(ICU_RATE[severity_idx]) {
            1
        } else {
            0
        };

        // The readmission programme starts in Q3 2024.
        let programme = month_pos >= 6;
        let readmit_p = ([0.09_f64, 0.13, 0.19, 0.24][severity_idx]
            - if programme { 0.045 } else { 0.0 }
            + if winter { 0.008 } else { 0.0 })
        .max(0.01);
        let readmitted_value = if rng.chance(readmit_p) { 1 } else { 0 };

        let cost_value = money(
            (950.0
                + los as f64 * 720.0
                + severity_idx as f64 * 1_450.0
                + rng.between(-250.0, 350.0))
            .max(400.0),
        );
        let charged_value = money(cost_value * rng.between(1.65, 2.35));

        let beds = (base_beds - if winter { 12 } else { 0 } + rng.range(-6, 6)).max(60);
        let seasonal = if winter {
            9.5
        } else if matches!(month_num, 3..=5) {
            1.0
        } else {
            0.0
        };
        let occupancy_value =
            (74.0 + seasonal + site_idx as f64 * 1.4 + rng.between(-2.0, 2.0)).clamp(45.0, 99.0);

        let mut wait = base_wait + rng.range(-10, 12);
        if winter {
            wait += 14;
        }
        if winter && dept_idx == 6 {
            wait += 8;
        }
        // The Emergency staffing gap runs through 2025 Q2.
        if dept_idx == 0 && (15..=17).contains(&month_pos) {
            wait += 65;
        }
        let wait = wait.max(0);

        let satisfaction_value = (4.35 - wait as f64 / 160.0 - severity_idx as f64 * 0.15
            + if weekend { -0.05 } else { 0.0 }
            + rng.between(-0.25, 0.25))
        .clamp(1.0, 5.0);

        // Weekend discharges differ: more transfers and home-with-support, fewer plain home.
        let home = if weekend { 0.58 } else { 0.74 };
        let support = if weekend { 0.72 } else { 0.84 };
        let transfer = if weekend { 0.90 } else { 0.93 };
        let rehab = if weekend { 0.97 } else { 0.985 };
        let pick = rng.f64();
        let disposition_name = if pick < home {
            "Home"
        } else if pick < support {
            "Home with support"
        } else if pick < transfer {
            "Transfer"
        } else if pick < rehab {
            "Rehab"
        } else {
            "Left against advice"
        };

        let shift_idx = weighted(&mut rng, &SHIFT_CUM);
        let procedure_name = PROCEDURES[dept_idx][usize::from(rng.chance(0.4))];

        table.row(vec![
            Cell::Integer(row as i64 + 1),
            Cell::Integer(rng.range(100_000, 1_999_999)),
            Cell::Date(date),
            Cell::Date(discharge),
            Cell::Date(month_date),
            Cell::Text(cal.wave[day].to_owned()),
            Cell::Text(site_name.to_owned()),
            Cell::Text(region_name.to_owned()),
            Cell::Text(dept_name.to_owned()),
            Cell::Text(service.to_owned()),
            Cell::Text(diagnosis.to_owned()),
            Cell::Text(severity_name.to_owned()),
            Cell::Text(age.to_owned()),
            Cell::Text(sex_name.to_owned()),
            Cell::Text(payer_name.to_owned()),
            Cell::Integer(los as i64),
            Cell::Integer(icu_value),
            Cell::Integer(readmitted_value),
            number_2(cost_value),
            number_2(charged_value),
            Cell::Integer(beds),
            number_1(occupancy_value),
            Cell::Integer(wait),
            number_1(satisfaction_value),
            Cell::Text(disposition_name.to_owned()),
            Cell::Text(procedure_name.to_owned()),
            Cell::Text(TEAMS[(dept_idx + shift_idx) % 3].to_owned()),
            Cell::Text(SHIFTS[shift_idx].to_owned()),
            Cell::Text(if weekend { "Weekend" } else { "Weekday" }.to_owned()),
        ]);
    }

    let table = table.finish();

    let admissions = worksheet(
        "hospital_operations",
        "d13-admissions-trend",
        "Admissions by month and site",
        Chart::new(Mark::Line, Some(&month), &encounter_id, Agg::Count).color(&site),
    );
    let occupancy_line = worksheet(
        "hospital_operations",
        "d13-occupancy",
        "Occupancy by month",
        Chart::new(Mark::Line, Some(&month), &occupancy, Agg::Average),
    );
    let mut wait_heat = Chart::heatmap(&department, &month, &wait_minutes);
    wait_heat.color_agg = Agg::Average;
    let wait_heatmap = worksheet(
        "hospital_operations",
        "d13-wait-heatmap",
        "Wait by department and month",
        wait_heat,
    );
    let mut staffing = worksheet(
        "hospital_operations",
        "d13-staffing",
        "Staffed beds and wait",
        Chart::point(&staffed_beds, &wait_minutes).color(&department),
    );
    if let Some(channel) = staffing.encoding.x.as_mut() {
        channel.agg = Agg::Average;
    }
    let wait_kpi = worksheet(
        "hospital_operations",
        "d13-wait-kpi",
        "Average wait",
        Chart::new(Mark::Text, None, &wait_minutes, Agg::Average),
    );
    let readmissions = worksheet(
        "hospital_operations",
        "d13-readmission-rate",
        "Readmissions by quarter and department",
        Chart::new(Mark::Bar, Some(&quarter), &readmitted, Agg::Average).color(&department),
    );
    let cost_los = worksheet(
        "hospital_operations",
        "d13-cost-los",
        "Cost and length of stay",
        Chart::point(&length_of_stay, &cost).color(&severity),
    );
    let payer_mix = worksheet(
        "hospital_operations",
        "d13-payer-mix",
        "Charged by payer",
        Chart::pie(&payer, &charged),
    );
    let satisfaction_bar = worksheet(
        "hospital_operations",
        "d13-satisfaction",
        "Satisfaction by department",
        Chart::new(Mark::Bar, Some(&department), &satisfaction, Agg::Average).sort(
            &satisfaction,
            Agg::Average,
            true,
        ),
    );
    let department_parameter = worksheet(
        "hospital_operations",
        "d13-department-parameter",
        "Wait in the focus department",
        Chart::new(Mark::Line, Some(&month), &wait_minutes, Agg::Average).filter(Filter {
            field: FieldId::new(&department),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(ParamId::new("focus_department")),
        }),
    );
    let weekend_table = worksheet(
        "hospital_operations",
        "d13-weekend-discharge",
        "Discharges by disposition and weekend",
        Chart::new(Mark::Bar, Some(&disposition), &length_of_stay, Agg::Average)
            .color(&weekend_discharge),
    );

    let sheets = vec![
        admissions,
        occupancy_line,
        wait_heatmap,
        staffing,
        wait_kpi,
        readmissions,
        cost_los,
        payer_mix,
        satisfaction_bar,
        department_parameter,
        weekend_table,
    ];

    let reports = vec![
        report(
            "d13-admissions",
            "Admissions & capacity",
            &sheets[0..5],
            "**Winter fills the beds.** Occupancy and waits rise in every December-to-February, and Emergency waits jump in 2025 Q2 after the staffing gap. Admissions themselves are spread evenly across the three years.",
        ),
        report(
            "d13-readmissions",
            "Readmissions & cost",
            &[&sheets[5], &sheets[6], &sheets[7], &sheets[9], &sheets[10]]
                .iter()
                .map(|sheet| (*sheet).clone())
                .collect::<Vec<_>>(),
            "**The readmission programme works from Q3 2024.** Readmissions fall from the third quarter of 2024 and cost rises steadily with length of stay. Weekend discharges shift towards transfers and home with support.",
        ),
        report(
            "d13-board",
            "Board pack",
            &[
                &sheets[0], &sheets[1], &sheets[2], &sheets[5], &sheets[6], &sheets[8],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**Capacity, readmissions, cost and experience.** The surge is seasonal, the Emergency wait spike is local to 2025 Q2, readmissions improve from Q3 2024, and cost follows length of stay. This is synthetic data with no clinical claims.",
        ),
    ];

    ExampleContent {
        tables: vec![table],
        worksheets: sheets,
        reports,
        parameters: vec![parameter(
            "focus_department",
            "Focus department",
            DataType::Text,
            Scalar::Text("Emergency".into()),
        )],
    }
}

// ---------------------------------------------------------------------------
// DS14: global supply chain
// ---------------------------------------------------------------------------

const MODES: [&str; 4] = ["Sea", "Air", "Road", "Rail"];
// origin country, destination country, port, lane label, sea days, base mode index
const LANES: [(&str, &str, &str, &str, i64, u8); 10] = [
    (
        "China",
        "Netherlands",
        "Rotterdam",
        "Shanghai → Rotterdam",
        30,
        0,
    ),
    (
        "China",
        "United States",
        "Los Angeles",
        "Shanghai → Los Angeles",
        18,
        0,
    ),
    ("China", "Germany", "Hamburg", "Ningbo → Hamburg", 32, 0),
    (
        "Singapore",
        "United Arab Emirates",
        "Jebel Ali",
        "Singapore → Dubai",
        14,
        0,
    ),
    (
        "Netherlands",
        "United States",
        "Rotterdam",
        "Rotterdam → New York",
        16,
        0,
    ),
    (
        "United States",
        "United States",
        "Los Angeles",
        "Los Angeles → Memphis",
        4,
        2,
    ),
    ("Germany", "Poland", "Hamburg", "Hamburg → Warsaw", 3, 2),
    (
        "Brazil",
        "Netherlands",
        "Santos",
        "Santos → Rotterdam",
        20,
        0,
    ),
    (
        "China",
        "Singapore",
        "Shanghai",
        "Shanghai → Singapore",
        7,
        0,
    ),
    ("India", "Germany", "Nhava Sheva", "Mumbai → Hamburg", 26, 0),
];
const LANE_CUM: [f64; 10] = [0.16, 0.31, 0.43, 0.52, 0.63, 0.73, 0.80, 0.87, 0.94, 1.0];
const SEA_CARRIERS: [&str; 3] = ["Maersk", "MSC", "Kuehne+Nagel"];
const SEA_CARRIER_CUM: [f64; 3] = [0.40, 0.72, 1.0];
const AIR_CARRIERS: [&str; 3] = ["DHL", "FedEx", "Kuehne+Nagel"];
const AIR_CARRIER_CUM: [f64; 3] = [0.45, 0.80, 1.0];
const ROAD_CARRIERS: [&str; 3] = ["DHL", "FedEx", "DB Schenker"];
const ROAD_CARRIER_CUM: [f64; 3] = [0.40, 0.75, 1.0];
const SKUS: [(&str, &str); 10] = [
    ("SKU-1041", "Home Care"),
    ("SKU-2087", "Personal Care"),
    ("SKU-3312", "Beverages"),
    ("SKU-4056", "Home Care"),
    ("SKU-5120", "Personal Care"),
    ("SKU-6673", "Beverages"),
    ("SKU-7088", "Home Care"),
    ("SKU-8144", "Personal Care"),
    ("SKU-9021", "Beverages"),
    ("SKU-9930", "Home Care"),
];
const CUSTOMER_SEGMENTS: [&str; 4] = ["Retail", "Wholesale", "E-commerce", "Industrial"];
const CUSTOMER_CUM: [f64; 4] = [0.34, 0.62, 0.86, 1.0];

/// DS14: three years of global shipment events.
pub fn ds14(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 8_000_000);
    let cal = calendar();
    let mut rng = Rng::new(0x14_5e_11_ab_14);
    let mut table = TableBuilder::new("supply_chain", "Supply chain", "shipments");

    let shipment_id = table.column(
        "shipment_id",
        "Shipment",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let ship_date = table.column(
        "ship_date",
        "Ship date",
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
    let _origin_country = table.column(
        "origin_country",
        "Origin country",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _destination_country = table.column(
        "destination_country",
        "Destination country",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let port = table.column(
        "port",
        "Port",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let lane = table.column(
        "lane",
        "Lane",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let carrier = table.column(
        "carrier",
        "Carrier",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let mode = table.column(
        "mode",
        "Mode",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let weight = table.column(
        "weight_kg",
        "Weight (kg)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let volume = table.column(
        "volume_m3",
        "Volume (m3)",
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
    let cost_per_kg = table.column(
        "cost_per_kg",
        "Cost per kg",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _promised_days = table.column(
        "promised_days",
        "Promised days",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _actual_days = table.column(
        "actual_days",
        "Actual days",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let delay_days = table.column(
        "delay_days",
        "Delay (days)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let on_time = table.column(
        "on_time",
        "On time",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let damaged = table.column(
        "damaged",
        "Damaged",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let exception_reason = table.column(
        "exception_reason",
        "Exception",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _sku = table.column(
        "sku",
        "SKU",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _category = table.column(
        "category",
        "Category",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let customer_segment = table.column(
        "customer_segment",
        "Customer segment",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let warehouse = table.column(
        "warehouse",
        "Warehouse",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );

    table.format(
        &ship_date,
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
    table.format(
        &weight,
        FieldFormat::Number {
            decimals: 1,
            thousands: true,
            currency: None,
        },
    );
    table.format(
        &volume,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &cost,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &cost_per_kg,
        FieldFormat::Number {
            decimals: 2,
            thousands: false,
            currency: Some("USD".into()),
        },
    );
    table.describe(
        &on_time,
        "1 when the shipment arrived on or before the promised day, 0 when late.",
    );
    table.describe(
        &delay_days,
        "Actual days minus promised days. Negative means the shipment arrived early.",
    );

    for row in 0..target {
        let day = day_for(row);
        let date = cal.dates[day];
        let month_pos = cal.month_index[day] as usize;
        let month_date = cal.month_starts[month_pos];

        let lane_idx = weighted(&mut rng, &LANE_CUM);
        let (origin, destination, port_name, lane_name, lane_days, base_mode) = LANES[lane_idx];

        let mut mode_idx = base_mode as usize;
        let mut promised = lane_days;
        let mut air_recovery = false;
        if mode_idx == 0 && rng.chance(0.015) {
            mode_idx = 1;
            promised = 6;
            air_recovery = true;
        }

        let (carrier_name, _) = match mode_idx {
            1 => {
                let index = weighted(&mut rng, &AIR_CARRIER_CUM);
                (AIR_CARRIERS[index], index)
            }
            2 | 3 => {
                let index = weighted(&mut rng, &ROAD_CARRIER_CUM);
                (ROAD_CARRIERS[index], index)
            }
            _ => {
                let index = weighted(&mut rng, &SEA_CARRIER_CUM);
                (SEA_CARRIERS[index], index)
            }
        };

        let weight_kg = match mode_idx {
            1 => rng.between(120.0, 2_500.0),
            2 => rng.between(100.0, 6_000.0),
            3 => rng.between(2_000.0, 15_000.0),
            _ => rng.between(4_000.0, 24_000.0),
        };
        let density = match mode_idx {
            1 => 160.0,
            2 => 220.0,
            3 => 210.0,
            _ => 200.0,
        };
        let volume_value = weight_kg / density * rng.between(0.85, 1.15);

        let mut delay = rng.range(-2, 3) as f64;
        if carrier_name == "DHL" {
            delay += if (12..=14).contains(&month_pos) {
                1.0
            } else if (15..=17).contains(&month_pos) {
                2.6
            } else if (18..=20).contains(&month_pos) {
                1.8
            } else if (21..=23).contains(&month_pos) {
                1.1
            } else {
                0.0
            };
        }
        // Rotterdam congestion adds six days through 2025 Q4.
        let congestion = port_name == "Rotterdam" && (21..=23).contains(&month_pos);
        if congestion {
            delay += 6.0;
        }

        let actual = if air_recovery {
            rng.range(4, 7)
        } else {
            ((promised as f64 + delay).max(1.0)).round() as i64
        };
        let late_days = actual - promised;
        let on_time_value = if late_days <= 0 { 1 } else { 0 };

        let warehouse_name = match destination {
            "United States" => {
                if lane_idx == 1 || lane_idx == 5 {
                    "Los Angeles DC"
                } else {
                    "Memphis DC"
                }
            }
            "Netherlands" | "Germany" | "Poland" => "Rotterdam DC",
            _ => "Singapore DC",
        };
        let damaged_value = if warehouse_name == "Memphis DC" {
            if rng.chance(0.032) { 1 } else { 0 }
        } else if rng.chance(0.005) {
            1
        } else {
            0
        };

        let rate = match mode_idx {
            1 => 11.5,
            2 => 1.9,
            3 => 1.7,
            _ => 2.6,
        };
        // Shanghai to Los Angeles costs 35% more per kg from July 2025.
        let lane_multiplier = if lane_idx == 1 && month_pos >= 18 {
            1.35
        } else {
            1.0
        };
        let cost_value = weight_kg * rate * lane_multiplier + 180.0;
        let cost_per_kg_value = cost_value / weight_kg;

        let exception = if damaged_value == 1 {
            "Damaged"
        } else if congestion {
            "Port congestion"
        } else if air_recovery {
            "Air recovery"
        } else if carrier_name == "DHL" && (15..=20).contains(&month_pos) {
            "Carrier delay"
        } else if rng.chance(0.03) {
            "Customs hold"
        } else {
            "None"
        };

        let sku_idx = rng.range(0, 9) as usize;
        let (sku_name, category_name) = SKUS[sku_idx];
        let segment_idx = weighted(&mut rng, &CUSTOMER_CUM);

        table.row(vec![
            Cell::Integer(row as i64 + 1),
            Cell::Date(date),
            Cell::Date(month_date),
            Cell::Text(cal.wave[day].to_owned()),
            Cell::Text(origin.to_owned()),
            Cell::Text(destination.to_owned()),
            Cell::Text(port_name.to_owned()),
            Cell::Text(lane_name.to_owned()),
            Cell::Text(carrier_name.to_owned()),
            Cell::Text(MODES[mode_idx].to_owned()),
            number_1(weight_kg),
            number_2(volume_value),
            number_2(cost_value),
            number_2(cost_per_kg_value),
            Cell::Integer(promised),
            Cell::Integer(actual),
            Cell::Integer(late_days),
            Cell::Integer(on_time_value),
            Cell::Integer(damaged_value),
            Cell::Text(exception.to_owned()),
            Cell::Text(sku_name.to_owned()),
            Cell::Text(category_name.to_owned()),
            Cell::Text(CUSTOMER_SEGMENTS[segment_idx].to_owned()),
            Cell::Text(warehouse_name.to_owned()),
        ]);
    }

    let table = table.finish();

    let on_time_trend = worksheet(
        "supply_chain",
        "d14-on-time-trend",
        "On-time rate by month",
        Chart::new(Mark::Line, Some(&month), &on_time, Agg::Average),
    );
    let mut delay_heat = Chart::heatmap(&lane, &month, &delay_days);
    delay_heat.color_agg = Agg::Average;
    let delay_heatmap = worksheet(
        "supply_chain",
        "d14-delay-heatmap",
        "Delay by lane and month",
        delay_heat,
    );
    let carrier_bars = worksheet(
        "supply_chain",
        "d14-carrier-bars",
        "Delay by carrier",
        Chart::new(Mark::Bar, Some(&carrier), &delay_days, Agg::Average).sort(
            &delay_days,
            Agg::Average,
            true,
        ),
    );
    let cost_delay = worksheet(
        "supply_chain",
        "d14-cost-delay",
        "Cost and delay",
        Chart::point(&delay_days, &cost).color(&mode),
    );
    let exception_table = worksheet(
        "supply_chain",
        "d14-exception-table",
        "Late exceptions",
        Chart::table(&lane, &delay_days)
            .filter(Filter {
                field: FieldId::new(&delay_days),
                op: FilterOp::GreaterOrEqual,
                values: vec![Scalar::Integer(4)],
                parameter: None,
            })
            .sort(&delay_days, Agg::Sum, true)
            .limit(25),
    );
    let lane_parameter = worksheet(
        "supply_chain",
        "d14-lane-parameter",
        "Delay on the focus lane",
        Chart::new(Mark::Line, Some(&month), &delay_days, Agg::Average).filter(Filter {
            field: FieldId::new(&lane),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(ParamId::new("focus_lane")),
        }),
    );
    let port_bars = worksheet(
        "supply_chain",
        "d14-port-bars",
        "Delay by port",
        Chart::new(Mark::Bar, Some(&port), &delay_days, Agg::Average).sort(
            &delay_days,
            Agg::Average,
            true,
        ),
    );
    let damage_bars = worksheet(
        "supply_chain",
        "d14-damage-bars",
        "Damage by warehouse",
        Chart::new(Mark::Bar, Some(&warehouse), &damaged, Agg::Average).sort(
            &damaged,
            Agg::Average,
            true,
        ),
    );
    let mode_cost = worksheet(
        "supply_chain",
        "d14-mode-cost",
        "Cost per kg by mode",
        Chart::new(Mark::Bar, Some(&mode), &cost_per_kg, Agg::Average).sort(
            &cost_per_kg,
            Agg::Average,
            true,
        ),
    );
    let carrier_table = worksheet(
        "supply_chain",
        "d14-carrier-table",
        "Carrier scorecard",
        Chart::new(Mark::Table, Some(&carrier), &on_time, Agg::Average).sort(
            &on_time,
            Agg::Average,
            false,
        ),
    );
    let exception_bars = worksheet(
        "supply_chain",
        "d14-exception-bars",
        "Shipments by exception",
        Chart::new(Mark::Bar, Some(&exception_reason), &shipment_id, Agg::Count).sort(
            &shipment_id,
            Agg::Count,
            true,
        ),
    );
    let segment_delay = worksheet(
        "supply_chain",
        "d14-segment-delay",
        "Delay by customer segment",
        Chart::new(
            Mark::Bar,
            Some(&customer_segment),
            &delay_days,
            Agg::Average,
        )
        .sort(&delay_days, Agg::Average, true),
    );
    let carrier_trend = worksheet(
        "supply_chain",
        "d14-carrier-trend",
        "On-time rate by carrier and month",
        Chart::new(Mark::Line, Some(&month), &on_time, Agg::Average).color(&carrier),
    );

    let sheets = vec![
        on_time_trend,
        delay_heatmap,
        carrier_bars,
        cost_delay,
        exception_table,
        lane_parameter,
        port_bars,
        damage_bars,
        mode_cost,
        carrier_table,
        exception_bars,
        segment_delay,
        carrier_trend,
    ];

    let reports = vec![
        report(
            "d14-on-time",
            "On-time performance",
            &[
                &sheets[0],
                &sheets[2],
                &sheets[4],
                &sheets[6],
                &sheets[9],
                &sheets[12],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**Rotterdam congestion adds six days through 2025 Q4, and DHL's on-time rate falls across the first two quarters of 2025.** The exception table lists shipments four or more days late; the carrier scorecard reads the same decline.",
        ),
        report(
            "d14-lane",
            "Lane deep dive",
            &[&sheets[1], &sheets[5], &sheets[3], &sheets[8], &sheets[7]]
                .iter()
                .map(|sheet| (*sheet).clone())
                .collect::<Vec<_>>(),
            "**One lane's cost per kg rises, air is the costly recovery, and damage clusters in Memphis.** Shanghai to Los Angeles costs 35% more per kg from July 2025; air shipments arrive quickly at a much higher cost per kg; the Memphis DC carries the damage.",
        ),
        report(
            "d14-exceptions",
            "Exception review",
            &[&sheets[4], &sheets[6], &sheets[7], &sheets[10], &sheets[11]]
                .iter()
                .map(|sheet| (*sheet).clone())
                .collect::<Vec<_>>(),
            "**A weekly exception review.** Late shipments, port delays and warehouse damage in one place: the port bars show the Rotterdam spike and the damage bars show the Memphis cluster.",
        ),
    ];

    ExampleContent {
        tables: vec![table],
        worksheets: sheets,
        reports,
        parameters: vec![parameter(
            "focus_lane",
            "Focus lane",
            DataType::Text,
            Scalar::Text("Shanghai → Rotterdam".into()),
        )],
    }
}

// ---------------------------------------------------------------------------
// DS15: airline operations
// ---------------------------------------------------------------------------

const ROUTES: [(&str, &str, &str, i64, bool); 12] = [
    ("LHR", "JFK", "LHR → JFK", 5_540, true),
    ("JFK", "LAX", "JFK → LAX", 3_980, false),
    ("ORD", "LHR", "ORD → LHR", 6_360, true),
    ("ORD", "LAX", "ORD → LAX", 2_800, false),
    ("LAX", "SYD", "LAX → SYD", 12_060, true),
    ("AMS", "DXB", "AMS → DXB", 5_150, true),
    ("FRA", "SIN", "FRA → SIN", 10_280, true),
    ("DXB", "SIN", "DXB → SIN", 5_850, true),
    ("ATL", "ORD", "ATL → ORD", 975, false),
    ("LHR", "FRA", "LHR → FRA", 650, false),
    ("SIN", "SYD", "SIN → SYD", 6_300, true),
    ("LAX", "ORD", "LAX → ORD", 2_800, false),
];
const CARRIERS: [&str; 5] = [
    "Northstar Air",
    "Atlas Airways",
    "Meridian",
    "Polaris",
    "Cobalt",
];
const CARRIER_CUM: [f64; 5] = [0.28, 0.50, 0.70, 0.86, 1.0];
const TEMPERATURES: [f64; 12] = [
    4.0, 5.5, 9.0, 13.0, 17.5, 21.5, 24.0, 23.5, 19.0, 13.5, 8.0, 4.5,
];

/// DS15: three years of flights for a fictional airline group.
pub fn ds15(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 200_000, 10_000_000);
    let cal = calendar();
    let mut rng = Rng::new(0x15_a1_9f_15);
    let mut table = TableBuilder::new("airline_operations", "Airline operations", "flights");

    let flight_id = table.column(
        "flight_id",
        "Flight",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let flight_date = table.column(
        "flight_date",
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
    let _quarter = table.column(
        "quarter",
        "Quarter",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let carrier = table.column(
        "carrier",
        "Carrier",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let origin = table.column(
        "origin",
        "Origin",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _destination = table.column(
        "destination",
        "Destination",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let route = table.column(
        "route",
        "Route",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let aircraft_type = table.column(
        "aircraft_type",
        "Aircraft",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _seats = table.column(
        "seats",
        "Seats",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let passengers = table.column(
        "passengers",
        "Passengers",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let departure_delay = table.column(
        "departure_delay",
        "Departure delay (min)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let arrival_delay = table.column(
        "arrival_delay",
        "Arrival delay (min)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let recovered = table.column(
        "delay_recovered",
        "Delay recovered (min)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let cancelled = table.column(
        "cancelled",
        "Cancelled",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let weather_code = table.column(
        "weather_code",
        "Weather",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let temperature = table.column(
        "temperature_c",
        "Temperature (C)",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _wind = table.column(
        "wind_kph",
        "Wind (kph)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let distance = table.column(
        "distance_km",
        "Distance (km)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let fuel = table.column(
        "fuel_kg",
        "Fuel (kg)",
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
    let cost_per_seat = table.column(
        "cost_per_seat",
        "Cost per seat",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let load_factor = table.column(
        "load_factor",
        "Load factor",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let delay_reason = table.column(
        "delay_reason",
        "Delay reason",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let departure_hour = table.column(
        "departure_hour",
        "Departure hour",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );

    table.format(
        &flight_date,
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
    table.format(
        &temperature,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );
    table.format(
        &fuel,
        FieldFormat::Number {
            decimals: 0,
            thousands: true,
            currency: None,
        },
    );
    for field in [&revenue, &cost, &cost_per_seat] {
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
        &load_factor,
        FieldFormat::Number {
            decimals: 3,
            thousands: false,
            currency: None,
        },
    );
    table.describe(
        &cancelled,
        "1 when the flight was cancelled, 0 when it operated. Delay fields are null for cancelled flights.",
    );
    table.describe(
        &load_factor,
        "Passengers divided by seats. Null for cancelled flights.",
    );
    table.describe(
        &recovered,
        "Departure delay minus arrival delay. Positive values mean the flight made time up.",
    );

    for row in 0..target {
        let day = day_for(row);
        let date = cal.dates[day];
        let month_pos = cal.month_index[day] as usize;
        let month_date = cal.month_starts[month_pos];
        let month_num = month_pos % 12 + 1;
        let day_of_month = date - month_date + 1;

        let route_idx = rng.range(0, 11) as usize;
        let (from, to, route_name, distance_km, long_haul) = ROUTES[route_idx];

        let carrier_idx = weighted(&mut rng, &CARRIER_CUM);
        let carrier_name = CARRIERS[carrier_idx];

        // The January 2025 storm week shuts down the Chicago hub.
        let storm_week = month_pos == 12 && (13..=19).contains(&day_of_month);
        let storm_hub = storm_week && (from == "ORD" || to == "ORD");

        let (aircraft, seats_value) = if distance_km < 1_500 {
            if rng.chance(0.5) {
                ("A320neo", 180_i64)
            } else {
                ("737-800", 189)
            }
        } else if distance_km < 4_000 {
            if rng.chance(0.5) {
                ("A321neo", 220)
            } else {
                ("737 MAX 8", 210)
            }
        } else if rng.chance(0.5) {
            ("787-9", 296)
        } else if rng.chance(0.5) {
            ("A350-900", 325)
        } else {
            ("777-300ER", 368)
        };

        let weather = if storm_week {
            if storm_hub { "Snow" } else { "Storm" }
        } else if month_num <= 2 && rng.chance(0.30) {
            "Snow"
        } else if rng.chance(0.18) {
            "Rain"
        } else if rng.chance(0.12) {
            "Fog"
        } else if rng.chance(0.35) {
            "Cloud"
        } else {
            "Clear"
        };

        let temperature_value = if storm_hub {
            rng.between(-12.0, -4.0)
        } else {
            TEMPERATURES[month_num - 1] + rng.between(-4.0, 4.0)
        };
        let wind_value = if storm_week {
            rng.range(40, 75)
        } else {
            rng.range(6, 38)
        };

        let cancel_p = if storm_hub {
            0.62
        } else if weather == "Storm" {
            0.10
        } else {
            0.012
        };
        let cancelled_value = if rng.chance(cancel_p) { 1 } else { 0 };

        let mut departure = rng.range(-6, 8) as f64;
        departure += match weather {
            "Snow" => 22.0,
            "Storm" => 45.0,
            "Fog" => 18.0,
            "Rain" => 6.0,
            _ => 0.0,
        };
        if rng.chance(0.12) {
            departure += rng.between(15.0, 75.0);
        }
        // Northstar's turnaround problem runs from March to September 2025.
        if carrier_name == "Northstar Air" && (14..=20).contains(&month_pos) {
            departure += 16.0;
        }
        if storm_hub {
            departure += 55.0;
        }
        let departure = departure.round() as i64;

        // Long-haul flights make up more of a departure delay in the air.
        let recovery_rate = if long_haul { 0.42 } else { 0.15 };
        let arrival = if departure > 0 {
            departure as f64 * (1.0 - recovery_rate) + rng.between(-8.0, 12.0)
        } else {
            departure as f64 + rng.between(-6.0, 8.0)
        };
        let arrival = arrival.round() as i64;

        let mut load = 0.84 + if long_haul { 0.02 } else { 0.0 } + rng.between(-0.10, 0.08);
        // One route's load factor falls from 2025.
        if route_idx == 1 && month_pos >= 12 {
            load -= 0.16;
        }
        let load = load.clamp(0.45, 0.99);
        let passenger_count = (seats_value as f64 * load).round() as i64;
        let load_value = passenger_count as f64 / seats_value as f64;

        let fuel_value = distance_km as f64
            * if long_haul {
                rng.between(8.5, 11.0)
            } else {
                rng.between(4.0, 6.2)
            };
        // Fuel price steps up 18% from July 2025.
        let fuel_factor = if month_pos >= 18 { 1.18 } else { 1.0 };
        let cost_value = fuel_value * 0.82 * fuel_factor
            + seats_value as f64 * 38.0
            + distance_km as f64 * 1.2
            + 400.0;
        let fare = 35.0 + distance_km as f64 * 0.085 * rng.between(0.85, 1.15);
        let revenue_value = passenger_count as f64 * fare;
        let cost_per_seat_value = cost_value / seats_value as f64;

        let reason = if cancelled_value == 1 {
            "Weather"
        } else if carrier_name == "Northstar Air"
            && (14..=20).contains(&month_pos)
            && departure > 20
        {
            "Turnaround"
        } else if matches!(weather, "Snow" | "Storm" | "Fog") {
            "Weather"
        } else if rng.chance(0.20) {
            "ATC"
        } else {
            "None"
        };

        let (
            departure_cell,
            arrival_cell,
            recovered_cell,
            load_cell,
            revenue_cell,
            cost_cell,
            per_seat_cell,
        ) = if cancelled_value == 1 {
            (
                Cell::Null,
                Cell::Null,
                Cell::Null,
                Cell::Null,
                Cell::Number(0.0),
                Cell::Number(0.0),
                Cell::Null,
            )
        } else {
            (
                Cell::Integer(departure),
                Cell::Integer(arrival),
                Cell::Integer(departure - arrival),
                Cell::Number((load_value * 1000.0).round() / 1000.0),
                number_2(revenue_value),
                number_2(cost_value),
                number_2(cost_per_seat_value),
            )
        };

        table.row(vec![
            Cell::Integer(row as i64 + 1),
            Cell::Date(date),
            Cell::Date(month_date),
            Cell::Text(cal.wave[day].to_owned()),
            Cell::Text(carrier_name.to_owned()),
            Cell::Text(from.to_owned()),
            Cell::Text(to.to_owned()),
            Cell::Text(route_name.to_owned()),
            Cell::Text(aircraft.to_owned()),
            Cell::Integer(seats_value),
            Cell::Integer(if cancelled_value == 1 {
                0
            } else {
                passenger_count
            }),
            departure_cell,
            arrival_cell,
            recovered_cell,
            Cell::Integer(cancelled_value),
            Cell::Text(weather.to_owned()),
            number_1(temperature_value),
            Cell::Integer(wind_value),
            Cell::Integer(distance_km),
            Cell::Number(if cancelled_value == 1 {
                0.0
            } else {
                fuel_value.round()
            }),
            revenue_cell,
            cost_cell,
            per_seat_cell,
            load_cell,
            Cell::Text(reason.to_owned()),
            Cell::Text(format!("{:02}:00", rng.range(5, 22))),
        ]);
    }

    let table = table.finish();

    let delay_trend = worksheet(
        "airline_operations",
        "d15-delay-trend",
        "Departure delay by month",
        Chart::new(Mark::Line, Some(&month), &departure_delay, Agg::Average),
    );
    let cancel_trend = worksheet(
        "airline_operations",
        "d15-cancel-trend",
        "Cancellations by month",
        Chart::new(Mark::Line, Some(&month), &cancelled, Agg::Average),
    );
    let mut airport_heat = Chart::heatmap(&origin, &month, &departure_delay);
    airport_heat.color_agg = Agg::Average;
    let airport_heatmap = worksheet(
        "airline_operations",
        "d15-airport-heatmap",
        "Departure delay by airport and month",
        airport_heat,
    );
    let carrier_bars = worksheet(
        "airline_operations",
        "d15-carrier-bars",
        "Departure delay by carrier",
        Chart::new(Mark::Bar, Some(&carrier), &departure_delay, Agg::Average).sort(
            &departure_delay,
            Agg::Average,
            true,
        ),
    );
    let delay_distance = worksheet(
        "airline_operations",
        "d15-delay-distance",
        "Distance and arrival delay",
        Chart::point(&distance, &arrival_delay).color(&route),
    );
    let route_table = worksheet(
        "airline_operations",
        "d15-route-table",
        "Load factor by route",
        Chart::new(Mark::Table, Some(&route), &load_factor, Agg::Average).sort(
            &load_factor,
            Agg::Average,
            false,
        ),
    );
    let carrier_parameter = worksheet(
        "airline_operations",
        "d15-carrier-parameter",
        "Delay for the focus carrier",
        Chart::new(Mark::Line, Some(&month), &departure_delay, Agg::Average).filter(Filter {
            field: FieldId::new(&carrier),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(ParamId::new("focus_carrier")),
        }),
    );
    let fuel_cost = worksheet(
        "airline_operations",
        "d15-fuel-cost",
        "Cost per seat by month",
        Chart::new(Mark::Line, Some(&month), &cost_per_seat, Agg::Average),
    );
    let weather_cancel = worksheet(
        "airline_operations",
        "d15-weather-cancel",
        "Cancellations by weather",
        Chart::new(Mark::Bar, Some(&weather_code), &cancelled, Agg::Average).sort(
            &cancelled,
            Agg::Average,
            true,
        ),
    );
    let load_trend = worksheet(
        "airline_operations",
        "d15-load-trend",
        "Load factor by month",
        Chart::new(Mark::Line, Some(&month), &load_factor, Agg::Average),
    );
    let fleet_table = worksheet(
        "airline_operations",
        "d15-fleet-table",
        "Passengers by aircraft",
        Chart::new(Mark::Table, Some(&aircraft_type), &passengers, Agg::Sum).sort(
            &passengers,
            Agg::Sum,
            true,
        ),
    );
    let cancel_kpi = worksheet(
        "airline_operations",
        "d15-cancel-kpi",
        "Cancellation rate",
        Chart::new(Mark::Text, None, &cancelled, Agg::Average),
    );
    let delay_reason_bars = worksheet(
        "airline_operations",
        "d15-delay-reason",
        "Flights by delay reason",
        Chart::new(Mark::Bar, Some(&delay_reason), &flight_id, Agg::Count).sort(
            &flight_id,
            Agg::Count,
            true,
        ),
    );
    let hour_delay = worksheet(
        "airline_operations",
        "d15-hour-delay",
        "Departure delay by hour",
        Chart::new(
            Mark::Bar,
            Some(&departure_hour),
            &departure_delay,
            Agg::Average,
        ),
    );
    let recovery = worksheet(
        "airline_operations",
        "d15-recovery",
        "Delay recovered by route",
        Chart::new(Mark::Bar, Some(&route), &recovered, Agg::Average).sort(
            &recovered,
            Agg::Average,
            true,
        ),
    );
    let jfk_load = worksheet(
        "airline_operations",
        "d15-jfk-load",
        "JFK to LAX load factor",
        Chart::new(Mark::Line, Some(&month), &load_factor, Agg::Average).filter(Filter {
            field: FieldId::new(&route),
            op: FilterOp::Equal,
            values: vec![Scalar::Text("JFK → LAX".to_owned())],
            parameter: None,
        }),
    );

    let sheets = vec![
        delay_trend,
        cancel_trend,
        airport_heatmap,
        carrier_bars,
        delay_distance,
        route_table,
        carrier_parameter,
        fuel_cost,
        weather_cancel,
        load_trend,
        fleet_table,
        cancel_kpi,
        delay_reason_bars,
        hour_delay,
        recovery,
        jfk_load,
    ];

    let reports = vec![
        report(
            "d15-delay",
            "Delay performance",
            &[
                &sheets[0],
                &sheets[1],
                &sheets[2],
                &sheets[3],
                &sheets[12],
                &sheets[14],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**One winter storm week cancels most Chicago flights.** Northstar Air's turnaround problem lifts departure delays from March to September 2025, and long-haul flights recover more of a departure delay by arrival than short-haul flights.",
        ),
        report(
            "d15-carrier",
            "Carrier & airport deep dive",
            &[
                &sheets[6],
                &sheets[7],
                &sheets[9],
                &sheets[13],
                &sheets[15],
                &sheets[10],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**Fuel and one route move cost and demand apart.** Cost per seat steps up when the fuel price rises in July 2025, while the JFK to LAX load factor falls from 2025. The table is one row per route.",
        ),
        report(
            "d15-board",
            "Board pack",
            &[
                &sheets[0],
                &sheets[1],
                &sheets[2],
                &sheets[3],
                &sheets[7],
                &sheets[12],
            ]
            .iter()
            .map(|sheet| (*sheet).clone())
            .collect::<Vec<_>>(),
            "**Delays, cancellations, fuel and demand.** The storm week is visible in January 2025, Northstar's delays run higher from March to September 2025, fuel lifts cost per seat from July 2025, and one route loses load factor. No forecasting claims are made.",
        ),
    ];

    ExampleContent {
        tables: vec![table],
        worksheets: sheets,
        reports,
        parameters: vec![parameter(
            "focus_carrier",
            "Focus carrier",
            DataType::Text,
            Scalar::Text("Northstar Air".into()),
        )],
    }
}

#[cfg(test)]
mod checks {
    use std::collections::HashSet;

    use super::*;

    fn check(content: &ExampleContent, rows: usize, worksheets: usize, reports: usize) {
        assert_eq!(content.tables.len(), 1, "one table per example");
        assert_eq!(content.tables[0].rows.len(), rows, "row count");
        assert!(
            (22..=32).contains(&content.tables[0].columns.len()),
            "the table has 22 to 32 useful columns, found {}",
            content.tables[0].columns.len()
        );
        assert_eq!(content.worksheets.len(), worksheets, "worksheet count");
        assert_eq!(content.reports.len(), reports, "report count");

        for row in &content.tables[0].rows {
            for (cell, (_, storage)) in row.iter().zip(content.tables[0].columns.iter()) {
                let matches = match storage {
                    StorageType::BigInt => matches!(cell, Cell::Integer(_) | Cell::Null),
                    StorageType::Double => matches!(cell, Cell::Number(_) | Cell::Null),
                    StorageType::Boolean => matches!(cell, Cell::Boolean(_)),
                    StorageType::VarChar => matches!(cell, Cell::Text(_)),
                    StorageType::Date => matches!(cell, Cell::Date(_)),
                    StorageType::Timestamp => matches!(cell, Cell::Timestamp(_)),
                };
                assert!(matches, "cell type does not match its column");
            }
        }

        let model = &content.tables[0].model;
        assert_eq!(model.tables.len(), 1, "one table in the model");
        let fields: HashSet<&str> = model.fields.iter().map(|f| f.id.as_str()).collect();
        let names: HashSet<&str> = model.fields.iter().map(|f| f.name.as_str()).collect();
        let mut used_parameters = HashSet::new();

        for sheet in &content.worksheets {
            for channel in sheet.encoding.channels() {
                assert!(
                    fields.contains(channel.field.as_str()),
                    "worksheet {} uses unknown field {}",
                    sheet.id.as_str(),
                    channel.field.as_str()
                );
            }
            for filter in &sheet.filters {
                assert!(
                    fields.contains(filter.field.as_str()),
                    "worksheet {} filters an unknown field {}",
                    sheet.id.as_str(),
                    filter.field.as_str()
                );
                if let Some(parameter) = &filter.parameter {
                    used_parameters.insert(parameter.as_str());
                }
            }
        }

        assert_eq!(
            used_parameters.len(),
            content.parameters.len(),
            "every parameter is used by at least one filter"
        );
        for parameter in &content.parameters {
            assert!(used_parameters.contains(parameter.id.as_str()));
            assert!(
                !names.contains(parameter.name.as_str()),
                "parameter {} collides with a field name",
                parameter.name
            );
        }

        let report_ids: HashSet<&str> = content
            .reports
            .iter()
            .map(|report| report.id.as_str())
            .collect();
        assert_eq!(report_ids.len(), content.reports.len(), "unique report ids");
        let sheet_ids: HashSet<&str> = content
            .worksheets
            .iter()
            .map(|sheet| sheet.id.as_str())
            .collect();
        assert_eq!(
            sheet_ids.len(),
            content.worksheets.len(),
            "unique worksheet ids"
        );
    }

    #[test]
    fn extreme_examples_build_at_test_scale() {
        check(&ds12(Scale::Test), 120, 17, 3);
        check(&ds13(Scale::Test), 120, 11, 3);
        check(&ds14(Scale::Test), 120, 13, 3);
        check(&ds15(Scale::Test), 120, 16, 3);
    }
}

#[cfg(test)]
mod trend_checks {
    use super::*;

    fn index(content: &ExampleContent, name: &str) -> usize {
        content.tables[0]
            .columns
            .iter()
            .position(|(column, _)| column == name)
            .unwrap_or_else(|| panic!("column {name}"))
    }

    fn number(cell: &Cell) -> f64 {
        match cell {
            Cell::Number(value) => *value,
            Cell::Integer(value) => *value as f64,
            Cell::Date(value) => *value as f64,
            _ => 0.0,
        }
    }

    fn text(cell: &Cell) -> &str {
        match cell {
            Cell::Text(value) => value,
            _ => "",
        }
    }

    fn mean(content: &ExampleContent, filter: impl Fn(&[Cell]) -> bool, field: &str) -> f64 {
        let index = index(content, field);
        let rows: Vec<&Vec<Cell>> = content.tables[0]
            .rows
            .iter()
            .filter(|row| filter(row))
            .collect();
        if rows.is_empty() {
            return 0.0;
        }
        rows.iter().map(|row| number(&row[index])).sum::<f64>() / rows.len() as f64
    }

    #[test]
    fn planted_trends_show() {
        {
            let ds12 = ds12(Scale::Playable);
            let brand = index(&ds12, "brand");
            let wave = index(&ds12, "wave");
            let awareness = mean(
                &ds12,
                |row| text(&row[brand]) == "Verdant" && text(&row[wave]).starts_with("Q3"),
                "awareness",
            );
            let awareness_other = mean(
                &ds12,
                |row| text(&row[brand]) == "Verdant" && !text(&row[wave]).starts_with("Q3"),
                "awareness",
            );
            let consideration = mean(
                &ds12,
                |row| text(&row[brand]) == "Verdant" && text(&row[wave]).starts_with("Q3"),
                "consideration",
            );
            let consideration_other = mean(
                &ds12,
                |row| text(&row[brand]) == "Verdant" && !text(&row[wave]).starts_with("Q3"),
                "consideration",
            );
            println!(
                "ds12 awareness q3 {awareness:.3} other {awareness_other:.3}; consideration q3 {consideration:.3} other {consideration_other:.3}"
            );
            assert!(awareness > awareness_other + 0.03);
            assert!((consideration - consideration_other).abs() < 0.03);
        }

        {
            let ds13 = ds13(Scale::Playable);
            let quarter = index(&ds13, "quarter");
            let readmit_before = mean(
                &ds13,
                |row| matches!(text(&row[quarter]), "Q1 2024" | "Q2 2024"),
                "readmitted_30d",
            );
            let readmit_after = mean(
                &ds13,
                |row| !matches!(text(&row[quarter]), "Q1 2024" | "Q2 2024"),
                "readmitted_30d",
            );
            let dept = index(&ds13, "department");
            let month = index(&ds13, "month");
            let wait_gap = mean(
                &ds13,
                |row| text(&row[dept]) == "Emergency" && text(&row[quarter]) == "Q2 2025",
                "wait_minutes",
            );
            let wait_neighbours = mean(
                &ds13,
                |row| {
                    text(&row[dept]) == "Emergency"
                        && matches!(text(&row[quarter]), "Q1 2025" | "Q3 2025")
                },
                "wait_minutes",
            );
            println!(
                "ds13 readmit before {readmit_before:.3} after {readmit_after:.3}; emergency wait gap {wait_gap:.1} neighbours {wait_neighbours:.1}"
            );
            assert!(readmit_after < readmit_before);
            assert!(wait_gap > wait_neighbours + 20.0);
            let _ = month;
        }

        {
            let ds14 = ds14(Scale::Playable);
            let carrier = index(&ds14, "carrier");
            let delay = mean(
                &ds14,
                |row| {
                    text(&row[carrier]) == "DHL"
                        && matches!(text(&row[index(&ds14, "quarter")]), "Q1 2025" | "Q2 2025")
                },
                "delay_days",
            );
            let delay_base = mean(
                &ds14,
                |row| {
                    text(&row[carrier]) == "DHL"
                        && matches!(text(&row[index(&ds14, "quarter")]), "Q1 2024" | "Q2 2024")
                },
                "delay_days",
            );
            let port = index(&ds14, "port");
            let congestion = mean(
                &ds14,
                |row| {
                    text(&row[port]) == "Rotterdam"
                        && text(&row[index(&ds14, "quarter")]) == "Q4 2025"
                },
                "delay_days",
            );
            let congestion_base = mean(
                &ds14,
                |row| {
                    text(&row[port]) == "Rotterdam"
                        && text(&row[index(&ds14, "quarter")]) == "Q3 2025"
                },
                "delay_days",
            );
            let warehouse = index(&ds14, "warehouse");
            let damage_memphis = mean(
                &ds14,
                |row| text(&row[warehouse]) == "Memphis DC",
                "damaged",
            );
            let damage_other = mean(
                &ds14,
                |row| text(&row[warehouse]) != "Memphis DC",
                "damaged",
            );
            println!(
                "ds14 dhl q1q2 2025 {delay:.2} vs 2024 {delay_base:.2}; rotterdam q4 {congestion:.2} vs q3 {congestion_base:.2}; damage memphis {damage_memphis:.4} other {damage_other:.4}"
            );
            assert!(delay > delay_base + 1.0);
            assert!(congestion > congestion_base + 3.0);
            assert!(damage_memphis > damage_other * 3.0);
        }

        {
            let ds15 = ds15(Scale::Playable);
            let carrier = index(&ds15, "carrier");
            let origin = index(&ds15, "origin");
            let date = index(&ds15, "flight_date");
            let cancelled = mean(
                &ds15,
                |row| text(&row[origin]) == "ORD" && storm_date(number(&row[date]) as i32),
                "cancelled",
            );
            let cancelled_base = mean(
                &ds15,
                |row| text(&row[origin]) == "ORD" && !storm_date(number(&row[date]) as i32),
                "cancelled",
            );
            let northstar = mean(
                &ds15,
                |row| {
                    text(&row[carrier]) == "Northstar Air"
                        && matches!(text(&row[index(&ds15, "quarter")]), "Q2 2025" | "Q3 2025")
                },
                "departure_delay",
            );
            let northstar_base = mean(
                &ds15,
                |row| {
                    text(&row[carrier]) == "Northstar Air"
                        && matches!(text(&row[index(&ds15, "quarter")]), "Q2 2024" | "Q3 2024")
                },
                "departure_delay",
            );
            let distance = index(&ds15, "distance_km");
            let departure = index(&ds15, "departure_delay");
            let arrival = index(&ds15, "arrival_delay");
            let mut long_gap = 0.0;
            let mut long_count = 0.0;
            let mut short_gap = 0.0;
            let mut short_count = 0.0;
            for row in &ds15.tables[0].rows {
                if row[departure] == Cell::Null || row[arrival] == Cell::Null {
                    continue;
                }
                let gap = number(&row[departure]) - number(&row[arrival]);
                if number(&row[distance]) >= 4_000.0 {
                    long_gap += gap;
                    long_count += 1.0;
                } else {
                    short_gap += gap;
                    short_count += 1.0;
                }
            }
            let route = index(&ds15, "route");
            let load_now = mean(
                &ds15,
                |row| {
                    text(&row[route]) == "JFK → LAX"
                        && text(&row[index(&ds15, "quarter")]).contains("2025")
                },
                "load_factor",
            );
            let load_before = mean(
                &ds15,
                |row| {
                    text(&row[route]) == "JFK → LAX"
                        && text(&row[index(&ds15, "quarter")]).contains("2024")
                },
                "load_factor",
            );
            println!(
                "ds15 ord storm cancel {cancelled:.3} base {cancelled_base:.3}; northstar q2q3 2025 {northstar:.1} vs 2024 {northstar_base:.1}; recovery long {:.1} short {:.1}; jfk-lax load 2025 {load_now:.3} 2024 {load_before:.3}",
                long_gap / long_count,
                short_gap / short_count
            );
            assert!(cancelled > cancelled_base + 0.4);
            assert!(northstar > northstar_base + 8.0);
            assert!(long_gap / long_count > short_gap / short_count + 3.0);
            assert!(load_now < load_before - 0.10);
        }
    }

    fn storm_date(day: i32) -> bool {
        // 2025-01-13 through 2025-01-19, as days since the epoch.
        let start = first_of_month(2025, 1) + 12;
        (start..=start + 6).contains(&day)
    }
}
