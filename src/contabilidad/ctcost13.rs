use crate::{
    contabilidad::{
        comprobantes,
        importes::{cents, money},
        lado_asiento::LadoAsiento,
    },
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "parity",
    "period",
    "center_account_start",
    "center_account_end",
    "breakdown",
    "page_break",
    "group_digits",
    "group",
    "center_account",
    "center_name",
    "cost_account",
    "cost_name",
    "debit_us",
    "credit_us",
    "net_us",
    "debit_mn",
    "credit_mn",
    "net_mn",
];

pub const USAGE: &str = "usage: contable ctcost13 JOURNAL ACCOUNTS YYYY-MM CENTER_ACCOUNT_START CENTER_ACCOUNT_END 2|3|both S|N";

#[derive(Clone, Copy, Default)]
struct Totals {
    debit_mn: i128,
    credit_mn: i128,
    debit_us: i128,
    credit_us: i128,
}

impl Totals {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit_mn = sum(self.debit_mn, other.debit_mn)?;
        self.credit_mn = sum(self.credit_mn, other.credit_mn)?;
        self.debit_us = sum(self.debit_us, other.debit_us)?;
        self.credit_us = sum(self.credit_us, other.credit_us)?;
        Ok(())
    }

    fn add_movement(
        &mut self,
        side: LadoAsiento,
        amount_mn: i128,
        amount_us: i128,
    ) -> Result<(), Box<dyn Error>> {
        if side.is_debit() {
            self.debit_mn = sum(self.debit_mn, amount_mn)?;
            self.debit_us = sum(self.debit_us, amount_us)?;
        } else {
            self.credit_mn = sum(self.credit_mn, amount_mn)?;
            self.credit_us = sum(self.credit_us, amount_us)?;
        }
        Ok(())
    }

    fn net_mn(self) -> Result<i128, Box<dyn Error>> {
        self.debit_mn
            .checked_sub(self.credit_mn)
            .ok_or_else(|| "CTCOST13 MN net overflow".into())
    }

    fn net_us(self) -> Result<i128, Box<dyn Error>> {
        self.debit_us
            .checked_sub(self.credit_us)
            .ok_or_else(|| "CTCOST13 US net overflow".into())
    }
}

#[derive(Clone, Copy)]
enum Breakdown {
    Two,
    Three,
    Both,
}

impl Breakdown {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "2" => Ok(Self::Two),
            "3" => Ok(Self::Three),
            "both" => Ok(Self::Both),
            _ => Err("breakdown must be 2, 3, or both".into()),
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Two => "2",
            Self::Three => "3",
            Self::Both => "both",
        }
    }

    fn widths(self) -> &'static [usize] {
        match self {
            Self::Two => &[2],
            Self::Three => &[3],
            Self::Both => &[2, 3],
        }
    }
}

#[derive(Clone, Copy)]
struct Selection<'a> {
    period: &'a str,
    center_start: &'a str,
    center_end: &'a str,
    breakdown: Breakdown,
    page_break: &'a str,
}

struct ReportRow<'a> {
    record_type: &'a str,
    digits: usize,
    group: &'a str,
    center_code: &'a str,
    center_name: &'a str,
    cost_code: &'a str,
    cost_name: &'a str,
    amounts: Totals,
}

struct AmountColumns {
    mn: Option<usize>,
    us: Option<usize>,
    currency: Option<usize>,
    amount: Option<usize>,
}

type MovementKey = (usize, String, String, String);
type Movements = BTreeMap<MovementKey, Totals>;
type CenterTotals = BTreeMap<(usize, String, String), Totals>;
type GroupTotals = BTreeMap<(usize, String), Totals>;

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    period: &str,
    center_start: &str,
    center_end: &str,
    breakdown: &str,
    page_break: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let selection = Selection {
        period,
        center_start,
        center_end,
        breakdown: Breakdown::parse(breakdown)?,
        page_break,
    };
    validate_selection(selection)?;
    let accounts = load_accounts(&fs::read(accounts)?)?;
    if !accounts.contains_key(selection.center_start)
        || !accounts.contains_key(selection.center_end)
    {
        return Err("account range endpoints must exist in the chart of accounts".into());
    }
    let movements = collect_movements(&fs::read(journal)?, &accounts, selection)?;
    write_workpaper(out, selection, &accounts, &movements)
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.period.len() != 7 || !comprobantes::valid_date(&format!("{}-01", selection.period))
    {
        return Err("period must be YYYY-MM".into());
    }
    for code in [selection.center_start, selection.center_end] {
        if code.is_empty() || code.len() > 8 || !code.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err("account codes must contain 1 to 8 digits".into());
        }
    }
    if selection.center_start > selection.center_end {
        return Err("account start must not be greater than account end".into());
    }
    if !matches!(selection.page_break, "S" | "N") {
        return Err("page break must be S or N".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())
                .map_err(|error| format!("account row {row_number}: {error}"))?
        {
            continue;
        }
        let account_code = row[code].trim().to_owned();
        if account_code.is_empty()
            || account_code.len() > 8
            || !account_code.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Err(format!("account row {row_number}: invalid account code").into());
        }
        let account_name = row[name].trim().to_owned();
        if account_name.is_empty() {
            return Err(format!("account row {row_number}: account name is required").into());
        }
        if accounts
            .insert(account_code.clone(), account_name)
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn collect_movements(
    journal: &[u8],
    accounts: &HashMap<String, String>,
    selection: Selection<'_>,
) -> Result<Movements, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let center_account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let source_accounts = ["legacy_dctaori", "automatic_source_account", "DCTAORI"]
        .into_iter()
        .filter_map(|name| headers.iter().position(|header| header == name))
        .collect::<Vec<_>>();
    if source_accounts.is_empty() {
        return Err("journal has no DCTAORI source-account column".into());
    }
    let amount_columns = amount_columns(&headers)?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Movements::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let voucher_date = row[date].trim();
        if !comprobantes::valid_date(voucher_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if voucher_date.get(..7) != Some(selection.period) {
            continue;
        }
        let center_code = row[center_account].trim();
        if center_code < selection.center_start || center_code > selection.center_end {
            continue;
        }
        let Some(cost_code) = source_accounts
            .iter()
            .filter_map(|column| row.get(*column))
            .map(str::trim)
            .find(|value| !value.is_empty())
        else {
            continue;
        };
        if !accounts.contains_key(center_code) {
            return Err(format!(
                "journal row {row_number} has unknown center account {center_code}"
            )
            .into());
        }
        if !accounts.contains_key(cost_code) {
            return Err(
                format!("journal row {row_number} has unknown cost account {cost_code}").into(),
            );
        }
        let side = LadoAsiento::from_detail_code(row[side].trim())
            .ok_or_else(|| format!("journal row {row_number} has invalid debit/credit side"))?;
        let (amount_mn, amount_us) = read_amounts(&row, &amount_columns, row_number)?;
        for digits in selection.breakdown.widths() {
            let group = center_code.chars().take(*digits).collect::<String>();
            movements
                .entry((*digits, group, center_code.to_owned(), cost_code.to_owned()))
                .or_default()
                .add_movement(side, amount_mn, amount_us)?;
        }
    }
    Ok(movements)
}

fn amount_columns(headers: &csv::StringRecord) -> Result<AmountColumns, Box<dyn Error>> {
    let mn = headers.iter().position(|header| header == "mn_amount");
    let us = headers.iter().position(|header| header == "us_amount");
    if mn.is_some() != us.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    let currency = headers.iter().position(|header| header == "currency");
    let amount = headers.iter().position(|header| header == "amount");
    if mn.is_none() && (currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    Ok(AmountColumns {
        mn,
        us,
        currency,
        amount,
    })
}

fn read_amounts(
    row: &csv::StringRecord,
    columns: &AmountColumns,
    row_number: usize,
) -> Result<(i128, i128), Box<dyn Error>> {
    if let (Some(mn), Some(us)) = (columns.mn, columns.us) {
        return Ok((
            optional_cents(row.get(mn).unwrap_or_default(), row_number, "mn_amount")?,
            optional_cents(row.get(us).unwrap_or_default(), row_number, "us_amount")?,
        ));
    }
    let currency_column = columns
        .currency
        .ok_or("journal currency column is missing")?;
    let amount_column = columns.amount.ok_or("journal amount column is missing")?;
    let currency = row.get(currency_column).unwrap_or_default().trim();
    let amount = cents(row.get(amount_column).unwrap_or_default().trim())
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
    match currency {
        "MN" => Ok((amount, 0)),
        "US" => Ok((0, amount)),
        _ => Err(format!("journal row {row_number} has unsupported currency {currency}").into()),
    }
}

fn optional_cents(value: &str, row_number: usize, field: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value.trim()).map_err(|error| format!("journal row {row_number} {field}: {error}").into())
}

fn write_workpaper(
    out: impl Write,
    selection: Selection<'_>,
    accounts: &HashMap<String, String>,
    movements: &Movements,
) -> Result<(), Box<dyn Error>> {
    if movements.is_empty() {
        return Err("no CTCOST13 account-pair movements match the selection".into());
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        selection.period,
        selection.center_start,
        selection.center_end,
        selection.breakdown.code(),
        selection.page_break,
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

    let mut center_totals = CenterTotals::new();
    let mut group_totals = GroupTotals::new();
    let mut view_totals = BTreeMap::<usize, Totals>::new();
    for ((digits, group, center_code, cost_code), amounts) in movements {
        center_totals
            .entry((*digits, group.clone(), center_code.clone()))
            .or_default()
            .add(*amounts)?;
        group_totals
            .entry((*digits, group.clone()))
            .or_default()
            .add(*amounts)?;
        view_totals.entry(*digits).or_default().add(*amounts)?;
        write_row(
            &mut writer,
            selection,
            ReportRow {
                record_type: "detail",
                digits: *digits,
                group,
                center_code,
                center_name: &accounts[center_code],
                cost_code,
                cost_name: &accounts[cost_code],
                amounts: *amounts,
            },
        )?;
    }
    for ((digits, group, center_code), amounts) in center_totals {
        write_row(
            &mut writer,
            selection,
            ReportRow {
                record_type: "center_total",
                digits,
                group: &group,
                center_code: &center_code,
                center_name: &accounts[&center_code],
                cost_code: "",
                cost_name: "",
                amounts,
            },
        )?;
    }
    for ((digits, group), amounts) in group_totals {
        write_row(
            &mut writer,
            selection,
            ReportRow {
                record_type: "group_total",
                digits,
                group: &group,
                center_code: "",
                center_name: "",
                cost_code: "",
                cost_name: "",
                amounts,
            },
        )?;
    }
    for (digits, amounts) in view_totals {
        write_row(
            &mut writer,
            selection,
            ReportRow {
                record_type: "view_total",
                digits,
                group: "",
                center_code: "",
                center_name: "",
                cost_code: "",
                cost_name: "",
                amounts,
            },
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row(
    writer: &mut csv::Writer<impl Write>,
    selection: Selection<'_>,
    row: ReportRow<'_>,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        row.record_type.to_owned(),
        "partial".to_owned(),
        selection.period.to_owned(),
        selection.center_start.to_owned(),
        selection.center_end.to_owned(),
        selection.breakdown.code().to_owned(),
        selection.page_break.to_owned(),
        row.digits.to_string(),
        row.group.to_owned(),
        row.center_code.to_owned(),
        row.center_name.to_owned(),
        row.cost_code.to_owned(),
        row.cost_name.to_owned(),
        money(row.amounts.debit_us),
        money(row.amounts.credit_us),
        money(row.amounts.net_us()?),
        money(row.amounts.debit_mn),
        money(row.amounts.credit_mn),
        money(row.amounts.net_mn()?),
    ])?;
    Ok(())
}

fn sum(left: i128, right: i128) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| "CTCOST13 amount total overflow".into())
}
