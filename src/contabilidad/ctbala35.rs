use crate::{
    contabilidad::{anexos, comprobantes, consolidacion, periodos, plan_de_cuentas},
    vouchers::{cents, column, journal_row_is_deleted, money},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::OffsetDateTime;

const HEADERS: [&str; 26] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "annex_limit",
    "include_documents",
    "include_opening",
    "print_system_date",
    "company_name",
    "extended_company_name",
    "use_extended_company_name",
    "system_date",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_number",
    "document_date",
    "subjournal",
    "voucher",
    "date",
    "debit",
    "credit",
    "balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub annex_limit: &'a str,
    pub include_documents: &'a str,
    pub include_opening: &'a str,
    pub print_system_date: &'a str,
    pub company_name: &'a str,
    pub extended_company_name: &'a str,
    pub use_extended_company_name: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

impl Amounts {
    fn add(&mut self, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let target = match side {
            "D" | "+" => &mut self.debit,
            "H" | "-" => &mut self.credit,
            _ => return Err("journal side must be D or H".into()),
        };
        *target = target
            .checked_add(amount)
            .ok_or("balance amount overflow")?;
        Ok(())
    }

    fn balance(self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "balance amount overflow".into())
    }
}

#[derive(Clone)]
struct DocumentLine {
    order: usize,
    document_type: String,
    document_number: String,
    document_date: String,
    subjournal: String,
    voucher: String,
    date: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct AnnexBalance {
    name: String,
    amounts: Amounts,
    documents: Vec<DocumentLine>,
}

#[derive(Default)]
struct AccountBalance {
    name: String,
    amounts: Amounts,
    annexes: BTreeMap<(String, String), AnnexBalance>,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let annex_limit = validate_selection(selection)?;
    periodos::validar_consolidado(periods, selection.month)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.month,
        cost_centers,
        annexes_path,
        document_types,
    )?;

    let account_data = fs::read(accounts)?;
    let account_names = load_account_names(&account_data)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_names = load_annex_names(annexes_path, &account_settings)?;
    let report = collect_balances(
        journal,
        &account_names,
        &account_settings,
        &annex_names,
        selection,
    )?;
    write_report(&mut out, selection, annex_limit, &report)
}

fn validate_selection(selection: Selection<'_>) -> Result<usize, Box<dyn Error>> {
    validate_month(selection.month)?;
    if &selection.month[..4] > "2010" {
        return Err("CTBALA35 is the legacy inventory and balance format through 2010".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let annex_limit = selection.annex_limit.parse::<usize>()?;
    if annex_limit > 99 {
        return Err("annex detail limit must be from 0 to 99".into());
    }
    for (name, value) in [
        ("include documents", selection.include_documents),
        ("include opening", selection.include_opening),
        ("print system date", selection.print_system_date),
        (
            "use extended company name",
            selection.use_extended_company_name,
        ),
    ] {
        if !matches!(value, "S" | "N") {
            return Err(format!("{name} must be S or N").into());
        }
    }
    if selection.company_name.trim().is_empty() || selection.company_name.chars().count() > 100 {
        return Err("company name must contain 1 to 100 characters".into());
    }
    if selection.use_extended_company_name == "S"
        && (selection.extended_company_name.trim().is_empty()
            || selection.extended_company_name == "-"
            || selection.extended_company_name.chars().count() > 150)
    {
        return Err("extended company name must contain 1 to 150 characters".into());
    }
    Ok(annex_limit)
}

fn validate_month(value: &str) -> Result<(), Box<dyn Error>> {
    let bytes = value.as_bytes();
    if bytes.len() != 7
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'-'
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || &bytes[..4] == b"0000"
        || !(1..=12).contains(&value[5..].parse::<u8>()?)
    {
        return Err(format!("invalid month {value}; expected YYYY-MM").into());
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} needs a code and name", index + 2).into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

fn load_annex_names(
    path: Option<&Path>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let Some(path) = path else {
        return Ok(HashMap::new());
    };
    let data = fs::read(path)?;
    let kinds: BTreeSet<_> = settings
        .values()
        .map(|setting| setting.annex_type.as_str())
        .filter(|kind| !kind.is_empty())
        .collect();
    let mut names = HashMap::new();
    for kind in kinds {
        for (code, name) in anexos::load_names(&data, kind)? {
            names.insert((kind.to_owned(), code), name);
        }
    }
    Ok(names)
}

fn collect_balances(
    journal: &Path,
    account_names: &HashMap<String, String>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annex_names: &HashMap<(String, String), String>,
    selection: Selection<'_>,
) -> Result<BTreeMap<String, AccountBalance>, Box<dyn Error>> {
    let data = fs::read(journal)?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex_type = headers.iter().position(|header| header == "annex_type");
    let annex = headers.iter().position(|header| header == "annex");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let document_date = headers.iter().position(|header| header == "document_date");
    let deleted_column = headers.iter().position(|name| name == "_deleted");
    let selected_year = &selection.month[..4];
    let mut balances = BTreeMap::<String, AccountBalance>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        let row_date = row[date].trim();
        if !comprobantes::valid_date(row_date) {
            return Err(format!("journal row {} has an invalid date", index + 2).into());
        }
        let row_month = &row_date[..7];
        if row_month > selection.month || row[currency] != *selection.currency {
            continue;
        }
        let opening_subjournal = matches!(row[subjournal].as_ref(), "00" | "92");
        let prior_year = &row_date[..4] < selected_year;
        if selection.include_opening == "N" && (prior_year || opening_subjournal) {
            continue;
        }
        let account_code = row[account].trim();
        let account_name = account_names.get(account_code).ok_or_else(|| {
            format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
        })?;
        let settings = account_settings.get(account_code).ok_or_else(|| {
            format!(
                "journal row {} uses unknown account {account_code}",
                index + 2
            )
        })?;
        if settings.kind == "X" {
            return Err(format!(
                "journal row {} posts to title account {account_code}",
                index + 2
            )
            .into());
        }
        let amount =
            cents(&row[amount]).map_err(|error| format!("journal row {}: {error}", index + 2))?;
        if amount <= 0 {
            return Err(format!("journal row {} amount must be positive", index + 2).into());
        }
        let side_value = row[side].trim();
        let annex_code = annex
            .and_then(|column| row.get(column))
            .unwrap_or("")
            .to_owned();
        let mut annex_kind = annex_type
            .and_then(|column| row.get(column))
            .unwrap_or("")
            .to_owned();
        if !annex_code.is_empty() && annex_kind.is_empty() {
            annex_kind = settings.annex_type.clone();
        }
        if annex_code.is_empty() {
            annex_kind.clear();
        }
        let annex_name = annex_names
            .get(&(annex_kind.clone(), annex_code.clone()))
            .cloned()
            .unwrap_or_default();
        let account_balance = balances.entry(account_code.to_owned()).or_default();
        account_balance.name = account_name.clone();
        account_balance.amounts.add(side_value, amount)?;
        let annex_balance = account_balance
            .annexes
            .entry((annex_kind.clone(), annex_code.clone()))
            .or_default();
        annex_balance.name = annex_name;
        annex_balance.amounts.add(side_value, amount)?;

        if selection.include_documents == "S" {
            let doc_type = document_type
                .and_then(|column| row.get(column))
                .unwrap_or("")
                .to_owned();
            let doc_number = document_number
                .and_then(|column| row.get(column))
                .unwrap_or("")
                .to_owned();
            let doc_date = document_date
                .and_then(|column| row.get(column))
                .unwrap_or("")
                .to_owned();
            if !doc_date.is_empty() && !comprobantes::valid_date(&doc_date) {
                return Err(
                    format!("journal row {} has an invalid document date", index + 2).into(),
                );
            }
            if !doc_type.is_empty() || !doc_number.is_empty() || !doc_date.is_empty() {
                let (debit, credit) = if matches!(side_value, "D" | "+") {
                    (amount, 0)
                } else if matches!(side_value, "H" | "-") {
                    (0, amount)
                } else {
                    return Err("journal side must be D or H".into());
                };
                annex_balance.documents.push(DocumentLine {
                    order: index,
                    document_type: doc_type,
                    document_number: doc_number,
                    document_date: doc_date,
                    subjournal: row[subjournal].to_owned(),
                    voucher: row[voucher].to_owned(),
                    date: row_date.to_owned(),
                    debit,
                    credit,
                });
            }
        }
    }
    Ok(balances)
}

fn write_report(
    out: &mut impl Write,
    selection: Selection<'_>,
    annex_limit: usize,
    accounts: &BTreeMap<String, AccountBalance>,
) -> Result<(), Box<dyn Error>> {
    let system_date = if selection.print_system_date == "S" {
        OffsetDateTime::now_utc().date().to_string()
    } else {
        String::new()
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    let mut criteria = empty_row();
    set_selection(&mut criteria, selection, &system_date);
    criteria[0] = "criteria".to_owned();
    writer.write_record(criteria)?;

    for (account, account_balance) in accounts {
        let mut row = empty_row();
        set_selection(&mut row, selection, &system_date);
        row[0] = "account".to_owned();
        row[12] = account.clone();
        row[13] = account_balance.name.clone();
        set_amounts(&mut row, account_balance.amounts)?;
        writer.write_record(row)?;

        let mut annex_rows: Vec<_> = account_balance
            .annexes
            .iter()
            .filter(|((_, code), _)| !code.is_empty())
            .map(|(key, balance)| Ok((balance.amounts.balance()?.unsigned_abs(), key, balance)))
            .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
        annex_rows.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(right.1)));
        annex_rows.truncate(annex_limit);
        for (_, (kind, code), annex_balance) in annex_rows {
            let mut row = empty_row();
            set_selection(&mut row, selection, &system_date);
            row[0] = "annex".to_owned();
            row[12] = account.clone();
            row[13] = account_balance.name.clone();
            row[14] = kind.clone();
            row[15] = code.clone();
            row[16] = annex_balance.name.clone();
            set_amounts(&mut row, annex_balance.amounts)?;
            writer.write_record(row)?;

            let mut documents = annex_balance.documents.clone();
            documents.sort_by_key(|line| line.order);
            for document in documents {
                let mut row = empty_row();
                set_selection(&mut row, selection, &system_date);
                row[0] = "document".to_owned();
                row[12] = account.clone();
                row[13] = account_balance.name.clone();
                row[14] = kind.clone();
                row[15] = code.clone();
                row[16] = annex_balance.name.clone();
                row[17] = document.document_type;
                row[18] = document.document_number;
                row[19] = document.document_date;
                row[20] = document.subjournal;
                row[21] = document.voucher;
                row[22] = document.date;
                row[23] = money(document.debit);
                row[24] = money(document.credit);
                row[25] = money(
                    document
                        .debit
                        .checked_sub(document.credit)
                        .ok_or("document balance overflow")?,
                );
                writer.write_record(row)?;
            }
        }
    }
    writer.flush()?;
    Ok(())
}

fn empty_row() -> Vec<String> {
    vec![String::new(); HEADERS.len()]
}

fn set_selection(row: &mut [String], selection: Selection<'_>, system_date: &str) {
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.annex_limit.to_owned();
    row[5] = selection.include_documents.to_owned();
    row[6] = selection.include_opening.to_owned();
    row[7] = selection.print_system_date.to_owned();
    row[8] = selection.company_name.to_owned();
    row[9] = selection.extended_company_name.to_owned();
    row[10] = selection.use_extended_company_name.to_owned();
    row[11] = system_date.to_owned();
}

fn set_amounts(row: &mut [String], amounts: Amounts) -> Result<(), Box<dyn Error>> {
    row[23] = money(amounts.debit);
    row[24] = money(amounts.credit);
    row[25] = money(amounts.balance()?);
    Ok(())
}
