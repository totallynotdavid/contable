use super::asientos_fasb52::CANDIDATE_HEADERS;
use crate::contabilidad::{
    comprobantes,
    importes::{cents, money},
};
use std::{collections::BTreeMap, error::Error, ffi::OsString, fs, io::Write, path::Path};

const REPORT_HEADERS: [&str; 20] = [
    "record_type",
    "month",
    "account_start",
    "account_end",
    "spacing",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "document_type",
    "document_number",
    "reference_currency",
    "us_balance",
    "mn_balance",
    "rate_type",
    "closing_rate",
    "us_adjusted_balance",
    "us_adjustment",
    "mn_adjusted_balance",
    "mn_adjustment",
];

pub const USAGE: &str = "usage: contable ctfasb03 preparar CANDIDATES.csv YYYY-MM ACCOUNT_START ACCOUNT_END SPACING_1_OR_2";

#[derive(Clone, Copy, Default)]
struct Amounts {
    us_balance: i128,
    mn_balance: i128,
    us_adjusted_balance: i128,
    us_adjustment: i128,
    mn_adjusted_balance: i128,
    mn_adjustment: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.us_balance = add(self.us_balance, other.us_balance, "USD balance")?;
        self.mn_balance = add(self.mn_balance, other.mn_balance, "MN balance")?;
        self.us_adjusted_balance = add(
            self.us_adjusted_balance,
            other.us_adjusted_balance,
            "adjusted USD balance",
        )?;
        self.us_adjustment = add(self.us_adjustment, other.us_adjustment, "USD adjustment")?;
        self.mn_adjusted_balance = add(
            self.mn_adjusted_balance,
            other.mn_adjusted_balance,
            "adjusted MN balance",
        )?;
        self.mn_adjustment = add(self.mn_adjustment, other.mn_adjustment, "MN adjustment")?;
        Ok(())
    }
}

struct Group {
    account_name: String,
    rows: Vec<csv::StringRecord>,
    amounts: Amounts,
}

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 8 || args.get(2).and_then(|value| value.to_str()) != Some("preparar") {
        return Err(USAGE.into());
    }
    preparar(
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        std::io::stdout().lock(),
    )
}

fn preparar(
    path: &Path,
    month: &str,
    account_start: &str,
    account_end: &str,
    spacing: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, account_start, account_end, spacing)?;
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    if headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!(
            "FASB52 candidate columns must be {}",
            CANDIDATE_HEADERS.join(",")
        )
        .into());
    }

    let account = index("account")?;
    let account_name = index("account_name")?;
    let annex_type = index("annex_type")?;
    let annex = index("annex")?;
    let currency = index("reference_currency")?;
    let reference_balance = index("reference_balance")?;
    let current_balance = index("current_balance")?;
    let target_balance = index("target_balance")?;
    let adjustment = index("adjustment")?;
    let mut accounts = std::collections::BTreeSet::new();
    let mut groups = BTreeMap::<(String, String, String), Group>::new();

    for (position, record) in reader.records().enumerate() {
        let row = record?;
        let line = position + 2;
        if row.len() != CANDIDATE_HEADERS.len() {
            return Err(format!("candidate row {line} has the wrong number of columns").into());
        }
        let account_code = row[account].as_ref();
        validate_account(account_code)?;
        accounts.insert(account_code.to_owned());
        let amounts = row_amounts(
            &row,
            currency,
            reference_balance,
            current_balance,
            target_balance,
            adjustment,
        )
        .map_err(|error| format!("candidate row {line}: {error}"))?;
        if account_code < account_start || account_code > account_end {
            continue;
        }
        let key = (
            account_code.to_owned(),
            row[annex_type].to_owned(),
            row[annex].to_owned(),
        );
        let group = groups.entry(key).or_insert_with(|| Group {
            account_name: row[account_name].to_owned(),
            rows: Vec::new(),
            amounts: Amounts::default(),
        });
        if group.account_name != row[account_name] {
            return Err(
                format!("candidate row {line}: account name conflicts for {account_code}").into(),
            );
        }
        group.amounts.add(amounts)?;
        group.rows.push(row);
    }

    if !accounts.contains(account_start) {
        return Err(format!("account start {account_start} not found in candidates").into());
    }
    if !accounts.contains(account_end) {
        return Err(format!("account end {account_end} not found in candidates").into());
    }

    let mut output = csv::Writer::from_writer(Vec::new());
    output.write_record(REPORT_HEADERS)?;
    output.write_record([
        "criteria",
        month,
        account_start,
        account_end,
        spacing,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;

    let mut grand_total = Amounts::default();
    for ((account_code, annex_type_code, annex_code), group) in groups {
        for row in &group.rows {
            let row_amounts = row_amounts(
                row,
                currency,
                reference_balance,
                current_balance,
                target_balance,
                adjustment,
            )?;
            write_detail(
                &mut output,
                month,
                account_start,
                account_end,
                spacing,
                row,
                &row_amounts,
            )?;
        }
        write_total(
            &mut output,
            "subtotal",
            month,
            account_start,
            account_end,
            spacing,
            &account_code,
            &group.account_name,
            &annex_type_code,
            &annex_code,
            group.amounts,
        )?;
        grand_total.add(group.amounts)?;
    }
    write_total(
        &mut output,
        "grand_total",
        month,
        account_start,
        account_end,
        spacing,
        "TOTAL",
        "",
        "",
        "",
        grand_total,
    )?;
    output.flush()?;
    out.write_all(&output.into_inner()?)?;
    Ok(())
}

fn validate_selection(
    month: &str,
    account_start: &str,
    account_end: &str,
    spacing: &str,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    validate_account(account_start)?;
    validate_account(account_end)?;
    if account_start > account_end {
        return Err("account start must not be greater than account end".into());
    }
    if !matches!(spacing, "1" | "2") {
        return Err("spacing must be 1 or 2".into());
    }
    Ok(())
}

fn validate_account(account: &str) -> Result<(), Box<dyn Error>> {
    if account.is_empty() || account.len() > 8 || !account.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("account must contain 1 to 8 digits".into());
    }
    Ok(())
}

fn row_amounts(
    row: &csv::StringRecord,
    currency: usize,
    reference_balance: usize,
    current_balance: usize,
    target_balance: usize,
    adjustment: usize,
) -> Result<Amounts, Box<dyn Error>> {
    let reference = cents(&row[reference_balance])?;
    let current = cents(&row[current_balance])?;
    let target = cents(&row[target_balance])?;
    let difference = cents(&row[adjustment])?;
    match row.get(currency) {
        Some("MN") => Ok(Amounts {
            us_balance: current,
            mn_balance: reference,
            us_adjusted_balance: target,
            us_adjustment: difference,
            ..Amounts::default()
        }),
        Some("US") => Ok(Amounts {
            us_balance: reference,
            mn_balance: current,
            mn_adjusted_balance: target,
            mn_adjustment: difference,
            ..Amounts::default()
        }),
        _ => Err("reference_currency must be MN or US".into()),
    }
}

fn write_detail(
    writer: &mut csv::Writer<Vec<u8>>,
    month: &str,
    account_start: &str,
    account_end: &str,
    spacing: &str,
    row: &csv::StringRecord,
    amounts: &Amounts,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        "detail",
        month,
        account_start,
        account_end,
        spacing,
        &row[index("account")?],
        &row[index("account_name")?],
        &row[index("annex_type")?],
        &row[index("annex")?],
        &row[index("document_type")?],
        &row[index("document_number")?],
        &row[index("reference_currency")?],
        &money(amounts.us_balance),
        &money(amounts.mn_balance),
        &row[index("rate_type")?],
        &row[index("closing_rate")?],
        &money(amounts.us_adjusted_balance),
        &money(amounts.us_adjustment),
        &money(amounts.mn_adjusted_balance),
        &money(amounts.mn_adjustment),
    ])?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn write_total(
    writer: &mut csv::Writer<Vec<u8>>,
    record_type: &str,
    month: &str,
    account_start: &str,
    account_end: &str,
    spacing: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    amounts: Amounts,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type,
        month,
        account_start,
        account_end,
        spacing,
        account,
        account_name,
        annex_type,
        annex,
        "",
        "",
        "",
        &money(amounts.us_balance),
        &money(amounts.mn_balance),
        "",
        "",
        &money(amounts.us_adjusted_balance),
        &money(amounts.us_adjustment),
        &money(amounts.mn_adjusted_balance),
        &money(amounts.mn_adjustment),
    ])?;
    Ok(())
}

fn add(left: i128, right: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| format!("{label} total overflow").into())
}

fn index(name: &str) -> Result<usize, Box<dyn Error>> {
    CANDIDATE_HEADERS
        .iter()
        .position(|header| *header == name)
        .ok_or_else(|| format!("missing FASB52 candidate column {name}").into())
}
