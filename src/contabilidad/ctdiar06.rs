use crate::{
    contabilidad::{comprobantes, subdiarios},
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 16] = [
    "record_type",
    "range_type",
    "range_start",
    "range_end",
    "level",
    "subjournal",
    "subjournal_name",
    "account",
    "account_name",
    "annex",
    "cost_center",
    "debit_us",
    "credit_us",
    "debit_mn",
    "credit_mn",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub subjournal: &'a str,
    pub range_type: &'a str,
    pub range_start: &'a str,
    pub range_end: &'a str,
    pub level: &'a str,
}

#[derive(Clone, Copy)]
enum RangeType {
    Voucher,
    Date,
}

impl RangeType {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "comprobante" => Ok(Self::Voucher),
            "fecha" => Ok(Self::Date),
            _ => Err("range type must be comprobante or fecha".into()),
        }
    }
}

#[derive(Clone, Copy)]
enum Level {
    Account,
    AccountAnnex,
    AccountAnnexCenter,
}

impl Level {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "cuenta" => Ok(Self::Account),
            "cuenta-anexo" => Ok(Self::AccountAnnex),
            "cuenta-anexo-centro" => Ok(Self::AccountAnnexCenter),
            _ => Err("level must be cuenta, cuenta-anexo, or cuenta-anexo-centro".into()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Account => "cuenta",
            Self::AccountAnnex => "cuenta-anexo",
            Self::AccountAnnexCenter => "cuenta-anexo-centro",
        }
    }
}

#[derive(Default)]
struct Totals {
    debit_us: i128,
    credit_us: i128,
    debit_mn: i128,
    credit_mn: i128,
}

impl Totals {
    fn add(&mut self, currency: &str, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match (currency, side) {
            ("US", "D" | "+") => &mut self.debit_us,
            ("US", "H" | "-") => &mut self.credit_us,
            ("MN", "D" | "+") => &mut self.debit_mn,
            ("MN", "H" | "-") => &mut self.credit_mn,
            ("MN" | "US", _) => return Err("journal line has an invalid debit/credit side".into()),
            _ => return Err("journal line currency must be MN or US".into()),
        };
        *total = total.checked_add(amount).ok_or("currency total overflow")?;
        Ok(())
    }
}

type GroupKey = (String, String, String);

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let range_type = RangeType::parse(selection.range_type)?;
    let level = Level::parse(selection.level)?;
    validate_subjournal_code(selection.subjournal)?;
    if selection.range_start.is_empty() || selection.range_end.is_empty() {
        return Err("range start and end must not be empty".into());
    }
    match range_type {
        RangeType::Voucher if selection.range_start > selection.range_end => {
            return Err("voucher start must not be greater than end".into());
        }
        RangeType::Date => {
            if !comprobantes::valid_date(selection.range_start)
                || !comprobantes::valid_date(selection.range_end)
            {
                return Err("date range must use valid YYYY-MM-DD dates".into());
            }
            if selection.range_start > selection.range_end {
                return Err("date start must not be greater than end".into());
            }
        }
        _ => {}
    }

    let subjournal_data = fs::read(subjournals)?;
    let valid_codes = subdiarios::codigos_validos(&subjournal_data)?;
    if !valid_codes.contains(selection.subjournal) {
        return Err(format!("unknown subjournal {}", selection.subjournal).into());
    }
    let subjournal_name = load_subjournal_names(&subjournal_data)?
        .remove(selection.subjournal)
        .unwrap_or_default();
    let account_names = load_account_names(&fs::read(accounts)?)?;
    let groups = group_movements(
        &fs::read(journal)?,
        &selection,
        range_type,
        level,
        &account_names,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        selection.range_type,
        selection.range_start,
        selection.range_end,
        level.name(),
        selection.subjournal,
        &subjournal_name,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
    ])?;
    for ((account, annex, cost_center), totals) in groups {
        let account_name = account_names
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        writer.write_record([
            "summary",
            selection.range_type,
            selection.range_start,
            selection.range_end,
            level.name(),
            selection.subjournal,
            &subjournal_name,
            &account,
            account_name,
            &annex,
            &cost_center,
            &money(totals.debit_us),
            &money(totals.credit_us),
            &money(totals.debit_mn),
            &money(totals.credit_mn),
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_subjournal_code(code: &str) -> Result<(), Box<dyn Error>> {
    if code.is_empty() || code.len() > 2 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("subjournal code must contain one or two letters or digits".into());
    }
    Ok(())
}

fn load_subjournal_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut names = HashMap::new();
    for row in csv::Reader::from_reader(data).records() {
        let row = row?;
        names.insert(row[0].to_owned(), row[1].to_owned());
    }
    Ok(names)
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(row[code].to_owned(), row[name].to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(names)
}

fn group_movements(
    journal: &[u8],
    selection: &Selection<'_>,
    range_type: RangeType,
    level: Level,
    account_names: &HashMap<String, String>,
) -> Result<BTreeMap<GroupKey, Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let annex = match level {
        Level::Account => None,
        Level::AccountAnnex | Level::AccountAnnexCenter => Some(column(&headers, "annex")?),
    };
    let cost_center = match level {
        Level::AccountAnnexCenter => Some(column(&headers, "cost_center")?),
        Level::Account | Level::AccountAnnex => None,
    };
    let mut groups = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        if row[subjournal].trim() != selection.subjournal {
            continue;
        }
        let within_range = match range_type {
            RangeType::Voucher => {
                let value = row[voucher].trim();
                if value.is_empty() {
                    return Err(format!("row {row_number}: missing voucher number").into());
                }
                value >= selection.range_start && value <= selection.range_end
            }
            RangeType::Date => {
                if !comprobantes::valid_date(&row[date]) {
                    return Err(format!("row {row_number}: invalid voucher date").into());
                }
                row[date] >= *selection.range_start && row[date] <= *selection.range_end
            }
        };
        if !within_range {
            continue;
        }

        let account_code = row[account].trim();
        if account_code.is_empty() || !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let annex_code = annex.map(|index| row[index].trim()).unwrap_or("");
        let center_code = cost_center.map(|index| row[index].trim()).unwrap_or("");
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        groups
            .entry((
                account_code.to_owned(),
                annex_code.to_owned(),
                center_code.to_owned(),
            ))
            .or_insert_with(Totals::default)
            .add(&row[currency], &row[side], value)
            .map_err(|error| format!("row {row_number}: {error}"))?;
    }
    Ok(groups)
}
