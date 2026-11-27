//! The four personal examples: DS01 to DS04.

use std::collections::HashMap;

use slickbi_engine::{Cell, StorageType};
use slickbi_spec::{Agg, DataType, FieldFormat, Filter, FilterOp, Role, Scalar};

use crate::{
    Chart, ExampleContent, Rng, Scale, TableBuilder, days_from_civil, first_of_month, money,
    parameter, report, worksheet,
};

const ACCOUNTS: [&str; 5] = ["Checking", "Savings", "Credit card", "Cash", "Investment"];
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

fn transaction_model() -> TableBuilder {
    TableBuilder::new("household", "Household", "transactions")
}

fn transaction_columns(table: &mut TableBuilder) -> TxFields {
    let _id = table.column(
        "id",
        "Transaction",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let _account = table.column(
        "account",
        "Account",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let posted = table.column(
        "posted_date",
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
    let merchant = table.column(
        "merchant",
        "Merchant",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let description = table.column(
        "description",
        "Description",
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
    let _kind = table.column(
        "type",
        "Type",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let amount = table.column(
        "amount",
        "Amount",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let spend = table.column(
        "spend",
        "Spend",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _income = table.column(
        "income",
        "Income",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _balance = table.column(
        "balance_after",
        "Balance after",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let _method = table.column(
        "payment_method",
        "Payment method",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let recurring = table.column(
        "recurring",
        "Recurring",
        DataType::Boolean,
        Role::Dimension,
        StorageType::Boolean,
    );
    table.format(
        &posted,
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
        &amount,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &spend,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &_income,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &_balance,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    let _ = (
        &posted,
        &_id,
        &_account,
        &_subcategory,
        &_kind,
        &_income,
        &_balance,
        &_method,
    );
    TxFields {
        month,
        merchant,
        description,
        category,
        amount,
        spend,
        recurring,
    }
}

struct TxFields {
    month: String,
    merchant: String,
    description: String,
    category: String,
    amount: String,
    spend: String,
    recurring: String,
}

fn balance_model() -> TableBuilder {
    TableBuilder::new("household_balances", "Household balances", "daily_balances")
}

struct BalanceFields {
    date: String,
    account: String,
    balance: String,
    net: String,
}

fn balance_columns(table: &mut TableBuilder) -> BalanceFields {
    let date = table.column(
        "date",
        "Date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let account = table.column(
        "account",
        "Account",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let balance = table.column(
        "balance",
        "Balance",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let inflow = table.column(
        "inflow",
        "Inflow",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let outflow = table.column(
        "outflow",
        "Outflow",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let net = table.column(
        "net",
        "Net",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let count = table.column(
        "transactions",
        "Transactions",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    table.format(
        &date,
        FieldFormat::Date {
            pattern: "MMM d, yyyy".into(),
        },
    );
    table.format(
        &balance,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &inflow,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &outflow,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &net,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    let _ = (&inflow, &outflow, &count);
    BalanceFields {
        date,
        account,
        balance,
        net,
    }
}

/// DS01: a two-year household ledger and daily balances.
pub fn ds01(scale: Scale) -> ExampleContent {
    let transaction_target = scale.rows(120, 5_000, 5_000);
    let balance_target = scale.rows(120, 3_650, 3_650);
    let start = days_from_civil(2024, 1, 1);
    let month_starts: Vec<i32> = (2024..=2025)
        .flat_map(|year| (1..=12).map(move |month| first_of_month(year, month)))
        .collect();

    let mut rng = Rng::new(0x01_51_cb_11);
    let mut transactions = transaction_model();
    let tx = transaction_columns(&mut transactions);
    let mut balances = balance_model();
    let bal = balance_columns(&mut balances);

    let mut account_balance = HashMap::from([
        ("Checking", 2_400.0),
        ("Savings", 8_000.0),
        ("Credit card", -320.0),
        ("Cash", 120.0),
        ("Investment", 15_000.0),
    ]);
    let mut monthly_income: HashMap<i32, f64> = HashMap::new();
    let mut monthly_spend: HashMap<i32, f64> = HashMap::new();
    let mut id = 0_i64;
    let mut tx_rows = 0_usize;
    let mut bal_rows = 0_usize;

    let merchants: [(&str, &str, &str, &str, f64, f64, &str); 9] = [
        (
            "Cedar & Salt",
            "Lunch",
            "Dining",
            "Restaurants",
            12.0,
            42.0,
            "Card",
        ),
        (
            "Green Market",
            "Weekly shop",
            "Groceries",
            "Food",
            38.0,
            128.0,
            "Card",
        ),
        (
            "City Transit",
            "Transit pass",
            "Transport",
            "Public",
            2.75,
            48.0,
            "Card",
        ),
        (
            "Northline",
            "Household goods",
            "Shopping",
            "Home",
            15.0,
            180.0,
            "Card",
        ),
        (
            "Wellness Pharmacy",
            "Prescription",
            "Health",
            "Pharmacy",
            8.0,
            64.0,
            "Card",
        ),
        (
            "Rialto Cinema",
            "Tickets",
            "Entertainment",
            "Events",
            12.0,
            72.0,
            "Card",
        ),
        (
            "Utility Co",
            "Electricity",
            "Bills",
            "Utilities",
            58.0,
            142.0,
            "Bank",
        ),
        (
            "Paper & Twine",
            "Gift",
            "Gifts",
            "Presents",
            20.0,
            95.0,
            "Card",
        ),
        (
            "Cedar & Salt",
            "Dinner",
            "Dining",
            "Restaurants",
            22.0,
            78.0,
            "Card",
        ),
    ];
    let subscriptions = [
        ("Streamline", "Streaming", "Subscriptions", 15.99, 12),
        ("Pulse Music", "Music", "Subscriptions", 10.99, 7),
        ("Field Notes", "Software", "Subscriptions", 14.99, 7),
        ("Motion Gym", "Gym", "Health", 39.0, 20),
    ];

    for day in 0..730 {
        let date = start + day;
        let month = *month_starts
            .iter()
            .rev()
            .find(|month| **month <= date)
            .expect("month starts cover 2024-2025");
        let day_of_month = date - month + 1;
        let month_number = (month_starts.iter().position(|m| *m == month).unwrap_or(0) % 12) + 1;
        let december = month_number == 12;
        let mut day_inflow: HashMap<&str, f64> = HashMap::new();
        let mut day_outflow: HashMap<&str, f64> = HashMap::new();
        let mut day_count: HashMap<&str, i64> = HashMap::new();

        let mut add = |account: &'static str,
                       category: &str,
                       subcategory: &str,
                       merchant: &str,
                       description: &str,
                       signed: f64,
                       recurring: bool,
                       method: &str| {
            if tx_rows >= transaction_target {
                return;
            }
            let balance = account_balance.get_mut(account).expect("known account");
            *balance = money(*balance + signed);
            let spend = if signed < 0.0 { -signed } else { 0.0 };
            let income = if signed > 0.0 { signed } else { 0.0 };
            if income > 0.0 {
                *day_inflow.entry(account).or_default() += income;
                *monthly_income.entry(month).or_default() += income;
            } else {
                *day_outflow.entry(account).or_default() += spend;
                *monthly_spend.entry(month).or_default() += spend;
            }
            *day_count.entry(account).or_default() += 1;
            transactions.row(vec![
                Cell::Integer(id),
                Cell::Text(account.to_owned()),
                Cell::Date(date),
                Cell::Date(month),
                Cell::Text(merchant.to_owned()),
                Cell::Text(description.to_owned()),
                Cell::Text(category.to_owned()),
                Cell::Text(subcategory.to_owned()),
                Cell::Text(if signed < 0.0 { "Expense" } else { "Income" }.to_owned()),
                Cell::Number(money(signed)),
                Cell::Number(money(spend)),
                Cell::Number(money(income)),
                Cell::Number(money(*balance)),
                Cell::Text(method.to_owned()),
                Cell::Boolean(recurring),
            ]);
            id += 1;
            tx_rows += 1;
        };

        {
            // Salary twice a month into checking.
            if day_of_month == 1 || day_of_month == 15 {
                add(
                    "Checking",
                    "Income",
                    "Salary",
                    "Lantern Studio",
                    "Salary",
                    3_100.0,
                    true,
                    "Transfer",
                );
            }
            if day_of_month == 1 {
                add(
                    "Checking",
                    "Housing",
                    "Rent",
                    "Juniper Apartments",
                    "Rent",
                    -1_850.0,
                    true,
                    "Bank",
                );
            }
            if day_of_month == 5 {
                let amount = rng.between(68.0, 138.0);
                add(
                    "Checking",
                    "Bills",
                    "Utilities",
                    "Utility Co",
                    "Electricity",
                    -amount,
                    true,
                    "Bank",
                );
            }
            for (merchant, description, category, rate, billing_day) in subscriptions {
                if day_of_month == billing_day {
                    // The software subscription rises in month 7.
                    let amount = if merchant == "Field Notes" && day >= 180 {
                        19.99
                    } else {
                        rate
                    };
                    add(
                        "Credit card",
                        category,
                        "Subscription",
                        merchant,
                        description,
                        -amount,
                        true,
                        "Card",
                    );
                }
            }
            if day == 100 {
                add(
                    "Checking",
                    "Health",
                    "Medical",
                    "City Clinic",
                    "Consultation",
                    -420.0,
                    false,
                    "Bank",
                );
            }
            // The everyday spending stream.
            let count = rng.range(5, 10);
            for _ in 0..count {
                let (merchant, description, category, subcategory, low, high, method) =
                    *rng.pick(&merchants);
                let mut amount = rng.between(low, high);
                if (category == "Dining" || category == "Gifts") && december {
                    amount *= 1.35;
                }
                let account = if category == "Bills" {
                    "Checking"
                } else {
                    *rng.pick(&ACCOUNTS)
                };
                add(
                    account,
                    category,
                    subcategory,
                    merchant,
                    description,
                    -money(amount),
                    false,
                    method,
                );
            }
        }

        // One balance row per account per day, until the target is met.
        for account in ACCOUNTS {
            if bal_rows >= balance_target {
                break;
            }
            let inflow = day_inflow.get(account).copied().unwrap_or(0.0);
            let outflow = day_outflow.get(account).copied().unwrap_or(0.0);
            let balance = account_balance.get(account).copied().unwrap_or(0.0);
            balances.row(vec![
                Cell::Date(date),
                Cell::Text(account.to_owned()),
                Cell::Number(money(balance)),
                Cell::Number(money(inflow)),
                Cell::Number(money(outflow)),
                Cell::Number(money(inflow - outflow)),
                Cell::Integer(day_count.get(account).copied().unwrap_or(0)),
            ]);
            bal_rows += 1;
        }
        if tx_rows >= transaction_target && bal_rows >= balance_target {
            break;
        }
    }

    // Keep the monthly maps alive for the generator's story; the fields carry the same values.
    let _ = (&monthly_income, &monthly_spend);

    let tx_table = transactions.finish();
    let balance_table = balances.finish();
    let transactions = [
        worksheet(
            "household",
            "d1-spend-category",
            "Spend by category",
            Chart::bar(&tx.category, &tx.spend)
                .sort(&tx.spend, Agg::Sum, true)
                .limit(8),
        ),
        worksheet(
            "household",
            "d1-top-merchants",
            "Top merchants",
            Chart::table(&tx.merchant, &tx.spend)
                .sort(&tx.spend, Agg::Sum, true)
                .limit(10),
        ),
        worksheet(
            "household",
            "d1-monthly-spend",
            "Spend by month",
            Chart::bar(&tx.month, &tx.spend),
        ),
        worksheet(
            "household",
            "d1-recurring",
            "Recurring charges",
            Chart::table(&tx.description, &tx.amount)
                .filter(Filter {
                    field: slickbi_spec::FieldId::new(&tx.recurring),
                    op: FilterOp::Equal,
                    values: vec![Scalar::Boolean(true)],
                    parameter: None,
                })
                .sort(&tx.amount, Agg::Min, false)
                .limit(12),
        ),
        worksheet(
            "household",
            "d1-net-kpi",
            "Net cash flow",
            Chart::kpi(&tx.amount),
        ),
        worksheet(
            "household_balances",
            "d1-balance-line",
            "Balance by account",
            Chart::line(&bal.date, &bal.balance).color(&bal.account),
        ),
        worksheet(
            "household_balances",
            "d1-monthly-net",
            "Monthly net change",
            Chart::bar(&bal.date, &bal.net),
        ),
        worksheet(
            "household_balances",
            "d1-highest-balance",
            "Highest balance",
            Chart::kpi(&bal.balance),
        ),
        worksheet(
            "household_balances",
            "d1-lowest-balance",
            "Lowest balance",
            Chart::kpi(&bal.balance),
        ),
    ];

    // A parameter the user can try: the recurring table is filtered to one category.
    let category_parameter = parameter(
        "category",
        "Category choice",
        DataType::Text,
        Scalar::Text("Subscriptions".into()),
    );
    let recurring_with_parameter = worksheet(
        "household",
        "d1-parameter-recurring",
        "Recurring by category",
        Chart::bar(&tx.category, &tx.amount).filter(Filter {
            field: slickbi_spec::FieldId::new(&tx.category),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(slickbi_spec::ParamId::new("category")),
        }),
    );

    let money_report = report(
        "d1-money",
        "Money this month",
        &transactions[..5],
        "**Where the money went.** December dining and gifts are about 35% higher than the rest of the year. The software subscription rises from $14.99 to $19.99 in month 7.",
    );
    let balance_report = report(
        "d1-balance",
        "Balance over time",
        &transactions[5..],
        "**Between paydays.** The checking balance dips before the 1st and the 15th, then recovers when salary lands. The line is one series per account.",
    );
    let parameter_report = report(
        "d1-parameter",
        "Try a parameter",
        std::slice::from_ref(&recurring_with_parameter),
        "Change **Category** in the parameter list to re-filter this chart without editing the worksheet.",
    );

    ExampleContent {
        tables: vec![tx_table, balance_table],
        worksheets: {
            let mut all = transactions.to_vec();
            all.push(recurring_with_parameter);
            all
        },
        reports: vec![money_report, balance_report, parameter_report],
        parameters: vec![category_parameter],
    }
}

/// DS02: the same household as an import check.
pub fn ds02(scale: Scale) -> ExampleContent {
    let target = scale.rows(80, 500, 500);
    let start = days_from_civil(2024, 1, 1);
    let mut rng = Rng::new(0x02b4_9c11);
    let mut table = TableBuilder::new("bank_export", "Bank export", "bank_transactions");
    let id = table.column(
        "id",
        "Row",
        DataType::Integer,
        Role::Dimension,
        StorageType::BigInt,
    );
    let date = table.column(
        "posted_date",
        "Posted date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let description = table.column(
        "description",
        "Description",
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
    let amount = table.column(
        "amount",
        "Amount",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let spend = table.column(
        "spend",
        "Spend",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let raw = table.column(
        "raw_amount",
        "Amount as exported",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _account = table.column(
        "account",
        "Account",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let balance = table.column(
        "balance",
        "Balance",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    table.describe(
        &raw,
        "The currency text exactly as it appeared in the export.",
    );
    table.format(
        &date,
        FieldFormat::Date {
            pattern: "MM/dd/yyyy".into(),
        },
    );
    table.format(
        &amount,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &spend,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );
    table.format(
        &balance,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );

    let merchants = [
        ("Green Market", "Groceries", 38.0, 128.0),
        ("Cedar & Salt", "Dining", 12.0, 78.0),
        ("City Transit", "Transport", 2.75, 48.0),
        ("Northline", "Shopping", 15.0, 180.0),
        ("Utility Co", "Bills", 58.0, 142.0),
        ("Rialto Cinema", "Entertainment", 12.0, 72.0),
        ("Wellness Pharmacy", "Health", 8.0, 64.0),
    ];
    let mut running = 3_400.0;
    for index in 0..target {
        let (merchant, category_name, low, high) = *rng.pick(&merchants);
        let is_income = index % 31 == 0;
        let value = if is_income {
            rng.between(120.0, 900.0)
        } else {
            -rng.between(low, high)
        };
        running = money(running + value);
        let raw_amount = if value < 0.0 {
            format!("(${:.2})", -value)
        } else {
            format!("${:.2}", value)
        };
        table.row(vec![
            Cell::Integer(index as i64 + 1),
            Cell::Date(start + index as i32 / 3),
            Cell::Text(merchant.to_owned()),
            Cell::Text(if is_income { "Income" } else { category_name }.to_owned()),
            Cell::Number(money(value)),
            Cell::Number(if value < 0.0 { money(-value) } else { 0.0 }),
            Cell::Text(raw_amount),
            Cell::Text(
                if index % 3 == 0 {
                    "Checking"
                } else {
                    "Credit card"
                }
                .to_owned(),
            ),
            Cell::Number(running),
        ]);
    }

    let table_sheet = worksheet(
        "bank_export",
        "d2-parsed-rows",
        "Parsed rows",
        Chart::table(&description, &amount).limit(100),
    );
    let category_sheet = worksheet(
        "bank_export",
        "d2-spend-category",
        "Spend by category",
        Chart::bar(&category, &spend)
            .sort(&spend, Agg::Sum, true)
            .limit(8),
    );
    let count_sheet = worksheet(
        "bank_export",
        "d2-row-count",
        "Rows imported",
        Chart::new(slickbi_spec::Mark::Text, None, &id, Agg::Count),
    );
    let category_choice = parameter(
        "category_choice",
        "Category choice",
        DataType::Text,
        Scalar::Text("Dining".into()),
    );
    let category_parameter_sheet = worksheet(
        "bank_export",
        "d2-parameter-category",
        "Rows in one category",
        Chart::bar(&description, &amount).filter(Filter {
            field: slickbi_spec::FieldId::new(&category),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(slickbi_spec::ParamId::new("category_choice")),
        }),
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            table_sheet.clone(),
            category_sheet.clone(),
            count_sheet.clone(),
            category_parameter_sheet.clone(),
        ],
        reports: vec![report(
            "d2-import",
            "Import check",
            &[
                count_sheet,
                category_sheet,
                table_sheet,
                category_parameter_sheet,
            ],
            "**One file, one table.** Dates become dates, `($12.00)` becomes a negative number, and the currency text is kept in `Amount as exported` for comparison. The same data ships as CSV, TSV, XLSX, ODS and Numbers, plus one deliberately broken CSV.",
        )],
        parameters: vec![category_choice],
    }
}

/// DS03: a coffee shop's three years of daily sales.
pub fn ds03(scale: Scale) -> ExampleContent {
    let target = scale.rows(90, 1_000, 1_000);
    let start = days_from_civil(2023, 1, 1);
    let mut rng = Rng::new(0x03c0_ffee);
    let mut table = TableBuilder::new("coffee", "Coffee shop", "daily_sales");
    let date = table.column(
        "date",
        "Date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let weekday = table.column(
        "weekday",
        "Weekday",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let weather = table.column(
        "weather",
        "Weather",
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
    let category = table.column(
        "category",
        "Category",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let _transactions = table.column(
        "transactions",
        "Transactions",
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
    let _staff = table.column(
        "staff_hours",
        "Staff hours",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let profit = table.column(
        "profit",
        "Profit",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    table.format(
        &date,
        FieldFormat::Date {
            pattern: "MMM d, yyyy".into(),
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
        &revenue,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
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
        &profit,
        FieldFormat::Number {
            decimals: 2,
            thousands: true,
            currency: Some("USD".into()),
        },
    );

    let categories = ["Coffee", "Cold drinks", "Food"];
    let base_price = [4.2, 4.8, 6.5];
    let rows = target.max(3);
    let days = rows.div_ceil(3);
    'outer: for day in 0..days {
        let date_value = start + day as i32;
        let weekday_name = WEEKDAYS[day % 7];
        let weekend = weekday_name == "Saturday" || weekday_name == "Sunday";
        let rain = rng.chance(if weekend { 0.18 } else { 0.24 });
        let weather_name = if rain {
            "Rain"
        } else if rng.chance(0.25) {
            "Cloudy"
        } else {
            "Sunny"
        };
        let seasonal = 14.0 + 9.0 * ((day as f64 / 365.0) * std::f64::consts::TAU).sin();
        let temp = seasonal + rng.between(-3.0, 3.0);
        let summer = (day % 365) > 150 && (day % 365) < 250;
        for (index, category_name) in categories.iter().enumerate() {
            if day * 3 + index >= target {
                break 'outer;
            }
            let mut count = if weekend { 118 } else { 84 } + rng.range(-18, 18);
            if rain {
                count = (count as f64 * 0.82) as i64;
            }
            let mut price = base_price[index];
            if day >= 731 {
                price *= 1.08;
            }
            let mix = if summer && *category_name == "Cold drinks" {
                1.45
            } else {
                1.0
            };
            let revenue_value = (count as f64 * price * mix + rng.between(-12.0, 12.0)).max(0.0);
            let cost_value = revenue_value * rng.between(0.30, 0.38);
            let staff_hours = if weekend { 13.0 } else { 10.0 } + rng.between(-1.0, 1.5);
            let profit_value = revenue_value - cost_value - staff_hours * 16.5;
            table.row(vec![
                Cell::Date(date_value),
                Cell::Text(weekday_name.to_owned()),
                Cell::Text(weather_name.to_owned()),
                Cell::Number((temp * 10.0).round() / 10.0),
                Cell::Text((*category_name).to_owned()),
                Cell::Integer(count),
                Cell::Number(money(revenue_value)),
                Cell::Number(money(cost_value)),
                Cell::Number((staff_hours * 10.0).round() / 10.0),
                Cell::Number(money(profit_value)),
            ]);
        }
    }

    let revenue_line = worksheet(
        "coffee",
        "d3-daily-revenue",
        "Daily revenue",
        Chart::line(&date, &revenue),
    );
    let weekday_bar = worksheet(
        "coffee",
        "d3-weekday",
        "Revenue by weekday",
        Chart::bar(&weekday, &revenue).sort(&revenue, Agg::Sum, true),
    );
    let weather_scatter = worksheet(
        "coffee",
        "d3-weather",
        "Temperature and revenue",
        Chart::point(&temperature, &revenue).color(&weather),
    );
    let category_table = worksheet(
        "coffee",
        "d3-category",
        "Category mix",
        Chart::table(&category, &revenue).sort(&revenue, Agg::Sum, true),
    );
    let profit_kpi = worksheet("coffee", "d3-profit", "Profit", Chart::kpi(&profit));
    let weather_choice = parameter(
        "weather_choice",
        "Weather choice",
        DataType::Text,
        Scalar::Text("Sunny".into()),
    );
    let weather_parameter_sheet = worksheet(
        "coffee",
        "d3-parameter-weather",
        "Revenue in one weather",
        Chart::bar(&weekday, &revenue)
            .filter(Filter {
                field: slickbi_spec::FieldId::new(&weather),
                op: FilterOp::Equal,
                values: Vec::new(),
                parameter: Some(slickbi_spec::ParamId::new("weather_choice")),
            })
            .sort(&revenue, Agg::Sum, true),
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            revenue_line.clone(),
            weekday_bar.clone(),
            weather_scatter.clone(),
            category_table.clone(),
            profit_kpi.clone(),
            weather_parameter_sheet.clone(),
        ],
        reports: vec![report(
            "d3-daily",
            "Daily sales",
            &[
                profit_kpi,
                revenue_line,
                weekday_bar,
                weather_scatter,
                category_table,
                weather_parameter_sheet,
            ],
            "**Sunday and Saturday mornings are the peak.** Rain takes about 18% off walk-in revenue, and the 2025 price rise lifts revenue without lifting the transaction count. Iced drinks take a larger share in summer.",
        )],
        parameters: vec![weather_choice],
    }
}

/// DS04: two years of sleep, heart rate, steps and workouts.
pub fn ds04(scale: Scale) -> ExampleContent {
    let target = scale.rows(120, 2_000, 2_000);
    let start = days_from_civil(2022, 1, 1);
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let mut rng = Rng::new(0x04e5_1ee9);
    let mut table = TableBuilder::new("fitness", "Fitness & sleep", "daily_health");
    let date = table.column(
        "date",
        "Date",
        DataType::Date,
        Role::Dimension,
        StorageType::Date,
    );
    let weekday = table.column(
        "weekday",
        "Weekday",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let month = table.column(
        "month",
        "Month",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let sleep = table.column(
        "sleep_hours",
        "Sleep hours",
        DataType::Number,
        Role::Measure,
        StorageType::Double,
    );
    let resting = table.column(
        "resting_hr",
        "Resting heart rate",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _steps = table.column(
        "steps",
        "Steps",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let workout = table.column(
        "workout_type",
        "Workout",
        DataType::Text,
        Role::Dimension,
        StorageType::VarChar,
    );
    let duration = table.column(
        "duration",
        "Minutes",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _calories = table.column(
        "calories",
        "Calories",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    let _mood = table.column(
        "mood",
        "Mood (1–5)",
        DataType::Integer,
        Role::Measure,
        StorageType::BigInt,
    );
    table.format(
        &date,
        FieldFormat::Date {
            pattern: "MMM d, yyyy".into(),
        },
    );
    table.format(
        &sleep,
        FieldFormat::Number {
            decimals: 1,
            thousands: false,
            currency: None,
        },
    );

    let workouts = ["Run", "Strength", "Cycle", "Yoga", "Walk", "Rest"];
    for day in 0..target {
        let date_value = start + day as i32;
        let weekday_name = WEEKDAYS[day % 7];
        let weekend = weekday_name == "Saturday" || weekday_name == "Sunday";
        let month_name = months[(day / 30) % 12];
        let stressful = (425..460).contains(&day);
        let holiday = (730..738).contains(&day);
        let sleep_hours =
            (7.25 + if weekend { 0.55 } else { 0.0 } + if holiday { 0.9 } else { 0.0 }
                - if stressful { 1.0 } else { 0.0 }
                + rng.between(-0.55, 0.55))
            .clamp(4.4, 9.6);
        let workout_name = if rng.chance(if weekend { 0.62 } else { 0.38 }) {
            *rng.pick(&workouts[..5])
        } else {
            "Rest"
        };
        let duration_value = if workout_name == "Rest" {
            0
        } else if weekend {
            rng.range(45, 95)
        } else {
            rng.range(25, 60)
        };
        let steps_value = (7_200.0
            + if weekend { 2_400.0 } else { 0.0 }
            + duration_value as f64 * 24.0
            + rng.between(-2_200.0, 2_600.0))
        .max(900.0);
        let resting_value = (62.0
            + (7.25 - sleep_hours) * 5.2
            + if duration_value > 0 { -1.4 } else { 0.0 }
            + rng.between(-1.6, 1.6))
        .round() as i64;
        let calories_value = (duration_value as f64 * rng.between(6.0, 9.0)).round() as i64;
        let mood_value = (3.6
            + (sleep_hours - 7.0) * 0.7
            + if weekend { 0.3 } else { 0.0 }
            + rng.between(-0.8, 0.8))
        .clamp(1.0, 5.0)
        .round() as i64;
        table.row(vec![
            Cell::Date(date_value),
            Cell::Text(weekday_name.to_owned()),
            Cell::Text(month_name.to_owned()),
            Cell::Number((sleep_hours * 10.0).round() / 10.0),
            Cell::Integer(resting_value),
            Cell::Integer(steps_value.round() as i64),
            Cell::Text(workout_name.to_owned()),
            Cell::Integer(duration_value),
            Cell::Integer(calories_value),
            Cell::Integer(mood_value),
        ]);
    }

    let sleep_line = worksheet(
        "fitness",
        "d4-sleep",
        "Sleep hours",
        Chart::line(&date, &sleep),
    );
    let heart_line = worksheet(
        "fitness",
        "d4-heart",
        "Resting heart rate",
        Chart::line(&date, &resting),
    );
    let heatmap = worksheet(
        "fitness",
        "d4-heatmap",
        "Sleep by weekday and month",
        Chart::heatmap(&weekday, &month, &sleep),
    );
    let workout_bar = worksheet(
        "fitness",
        "d4-workouts",
        "Workout mix",
        Chart::bar(&workout, &duration).sort(&duration, Agg::Sum, true),
    );
    let month_table = worksheet(
        "fitness",
        "d4-monthly",
        "Monthly average sleep",
        Chart::table(&month, &sleep).sort(&sleep, Agg::Average, true),
    );
    let sleep_kpi = worksheet(
        "fitness",
        "d4-kpi",
        "Average sleep",
        Chart::new(slickbi_spec::Mark::Text, None, &sleep, Agg::Average),
    );
    let workout_choice = parameter(
        "workout_choice",
        "Workout choice",
        DataType::Text,
        Scalar::Text("Run".into()),
    );
    let workout_parameter_sheet = worksheet(
        "fitness",
        "d4-parameter-workout",
        "Minutes in one workout",
        Chart::bar(&month, &duration).filter(Filter {
            field: slickbi_spec::FieldId::new(&workout),
            op: FilterOp::Equal,
            values: Vec::new(),
            parameter: Some(slickbi_spec::ParamId::new("workout_choice")),
        }),
    );

    ExampleContent {
        tables: vec![table.finish()],
        worksheets: vec![
            sleep_line.clone(),
            heart_line.clone(),
            heatmap.clone(),
            workout_bar.clone(),
            month_table.clone(),
            sleep_kpi.clone(),
            workout_parameter_sheet.clone(),
        ],
        reports: vec![report(
            "d4-health",
            "Sleep & recovery",
            &[
                sleep_kpi,
                sleep_line,
                heart_line,
                heatmap,
                workout_bar,
                month_table,
                workout_parameter_sheet,
            ],
            "**Sleep falls in the stressful month and resting heart rate follows.** Weekend workouts are longer; the holiday week breaks the pattern in the other direction. These are personal observations, not medical advice.",
        )],
        parameters: vec![workout_choice],
    }
}
