use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas, tipos_documento},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 24] = [
    "record_type",
    "parity",
    "as_of_date",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_type_name",
    "document_number",
    "document_date",
    "due_date",
    "first_voucher_date",
    "last_voucher_date",
    "source_voucher_count",
    "document_count",
    "source_line_count",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

type VoucherKey = (String, String);
type AccountKey = (String, String, String);
type DocumentKey = (String, String, String, String, String);

#[derive(Default)]
struct Totals {
    mn_debit: i128,
    mn_credit: i128,
    us_debit: i128,
    us_credit: i128,
}

impl Totals {
    fn add(&mut self, currency: &str, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
        let total = match (currency, side) {
            ("MN", "D" | "+") => &mut self.mn_debit,
            ("MN", "H" | "-") => &mut self.mn_credit,
            ("US", "D" | "+") => &mut self.us_debit,
            ("US", "H" | "-") => &mut self.us_credit,
            ("MN" | "US", _) => return Err("side must be D, H, +, or -".into()),
            _ => return Err("currency must be MN or US".into()),
        };
        *total = total
            .checked_add(amount)
            .ok_or("document balance overflow")?;
        Ok(())
    }

    fn add_totals(&mut self, other: &Self) -> Result<(), Box<dyn Error>> {
        self.mn_debit = self
            .mn_debit
            .checked_add(other.mn_debit)
            .ok_or("MN debit total overflow")?;
        self.mn_credit = self
            .mn_credit
            .checked_add(other.mn_credit)
            .ok_or("MN credit total overflow")?;
        self.us_debit = self
            .us_debit
            .checked_add(other.us_debit)
            .ok_or("US debit total overflow")?;
        self.us_credit = self
            .us_credit
            .checked_add(other.us_credit)
            .ok_or("US credit total overflow")?;
        Ok(())
    }

    fn balances(&self) -> Result<(i128, i128), Box<dyn Error>> {
        Ok((
            self.mn_debit
                .checked_sub(self.mn_credit)
                .ok_or("MN balance overflow")?,
            self.us_debit
                .checked_sub(self.us_credit)
                .ok_or("US balance overflow")?,
        ))
    }
}

#[derive(Default)]
struct DocumentBalance {
    account_name: String,
    annex_type: String,
    annex_name: String,
    document_type_name: String,
    document_date: String,
    document_date_posting: String,
    document_date_row: usize,
    due_date: String,
    due_date_posting: String,
    due_date_row: usize,
    first_voucher_date: String,
    last_voucher_date: String,
    vouchers: BTreeSet<VoucherKey>,
    source_line_count: usize,
    totals: Totals,
}

#[derive(Default)]
struct AccountBalance {
    account_name: String,
    annex_name: String,
    document_count: usize,
    source_line_count: usize,
    vouchers: BTreeSet<VoucherKey>,
    totals: Totals,
}

#[derive(Clone)]
struct VoucherState {
    date: String,
    status: String,
}

pub fn emitir(
    states_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    as_of_date: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(as_of_date) {
        return Err("as-of date must be YYYY-MM-DD".into());
    }

    comprobantes::relacion::validar_hasta(states_path, journal_path, as_of_date)?;

    let account_data = fs::read(accounts_path)?;
    let account_names = load_account_names(&account_data)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let document_names = tipos_documento::load_names(document_types_path, "06")?;
    let states = load_states(states_path)?;
    let (documents, account_totals, grand_total) = load_balances(
        journal_path,
        as_of_date,
        &states,
        &account_names,
        &account_settings,
        &annex_identities,
        &document_names,
    )?;
    write_snapshot(
        &mut out,
        as_of_date,
        &documents,
        &account_totals,
        &grand_total,
    )
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut names = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(index) = is_deleted {
            if deleted(&row[index])? {
                continue;
            }
        }
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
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

fn load_states(path: &Path) -> Result<HashMap<VoucherKey, VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let mut states = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let state = VoucherState {
            date: row[date].to_owned(),
            status: row[status].to_owned(),
        };
        if states.insert(key.clone(), state).is_some() {
            return Err(format!("duplicate voucher state {}/{}", key.0, key.1).into());
        }
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("state row {} has an empty voucher key", index + 2).into());
        }
    }
    Ok(states)
}

fn load_balances(
    journal_path: &Path,
    as_of_date: &str,
    states: &HashMap<VoucherKey, VoucherState>,
    account_names: &BTreeMap<String, String>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    document_names: &BTreeMap<String, String>,
) -> Result<
    (
        BTreeMap<DocumentKey, DocumentBalance>,
        BTreeMap<AccountKey, AccountBalance>,
        Totals,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_path(journal_path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = headers.iter().position(|header| header == "annex");
    let document_type = column(&headers, "document_type")?;
    let document_number = column(&headers, "document_number")?;
    let document_date = headers.iter().position(|header| header == "document_date");
    let due_date = headers.iter().position(|header| header == "due_date");
    let mut documents = BTreeMap::<DocumentKey, DocumentBalance>::new();

    for (index, row) in reader.records().enumerate() {
        let source_row = index + 2;
        let row = row?;
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {source_row}: invalid voucher date").into());
        }
        if posting_date > as_of_date {
            continue;
        }
        let voucher_key = (
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        let state = states.get(&voucher_key).ok_or_else(|| {
            format!(
                "row {source_row}: missing voucher state {}/{}",
                voucher_key.0, voucher_key.1
            )
        })?;
        if state.date != posting_date {
            return Err(format!("row {source_row}: voucher date does not match state").into());
        }
        if state.status != "F" {
            continue;
        }

        let raw_document_type = row[document_type].trim();
        let raw_document_number = row[document_number].trim();
        if raw_document_type.is_empty() && raw_document_number.is_empty() {
            continue;
        }
        if raw_document_type.is_empty() || raw_document_number.is_empty() {
            return Err(format!(
                "row {source_row}: document type and number must be supplied together"
            )
            .into());
        }
        let document_type_name = document_names
            .get(raw_document_type)
            .ok_or_else(|| {
                format!("row {source_row}: unknown Table 06 document type {raw_document_type}")
            })?
            .clone();
        let account_code = row[account].trim();
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: unknown account {account_code}"))?
            .clone();
        let settings = account_settings.get(account_code).ok_or_else(|| {
            format!("row {source_row}: missing settings for account {account_code}")
        })?;
        if settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!(
                "row {source_row}: title account {account_code} cannot carry a document balance"
            )
            .into());
        }
        let annex_code = annex.map(|column| row[column].trim()).unwrap_or("");
        let annex_type = settings.annex_type.trim();
        if !annex_code.is_empty() && annex_type.is_empty() {
            return Err(format!(
                "row {source_row}: account {account_code} has an annex but no annex type"
            )
            .into());
        }
        let annex_name = if annex_code.is_empty() {
            String::new()
        } else {
            annex_identities
                .get(&(annex_type.to_owned(), annex_code.to_owned()))
                .ok_or_else(|| {
                    format!("row {source_row}: unknown annex {annex_type}/{annex_code}")
                })?
                .name
                .clone()
        };
        let doc_date = optional_value(&row, document_date);
        let due = optional_value(&row, due_date);
        for (label, value) in [("document date", doc_date), ("due date", due)] {
            if !value.is_empty() && !comprobantes::valid_date(value) {
                return Err(format!("row {source_row}: invalid {label}").into());
            }
        }
        let amount =
            cents(row[amount].trim()).map_err(|error| format!("row {source_row}: {error}"))?;
        let currency_code = row[currency].trim();
        let side_code = row[side].trim();
        let key = (
            account_code.to_owned(),
            annex_type.to_owned(),
            annex_code.to_owned(),
            raw_document_type.to_owned(),
            raw_document_number.to_owned(),
        );
        let balance = documents.entry(key).or_default();
        if balance.account_name.is_empty() {
            balance.account_name = account_name;
            balance.annex_type = annex_type.to_owned();
            balance.annex_name = annex_name;
            balance.document_type_name = document_type_name;
        }
        balance.totals.add(currency_code, side_code, amount)?;
        balance.vouchers.insert(voucher_key);
        balance.source_line_count = balance
            .source_line_count
            .checked_add(1)
            .ok_or("document source line count overflow")?;
        if balance.first_voucher_date.is_empty()
            || posting_date < balance.first_voucher_date.as_str()
        {
            balance.first_voucher_date = posting_date.to_owned();
        }
        if posting_date > balance.last_voucher_date.as_str() {
            balance.last_voucher_date = posting_date.to_owned();
        }
        if !doc_date.is_empty()
            && (posting_date > balance.document_date_posting.as_str()
                || (posting_date == balance.document_date_posting
                    && source_row >= balance.document_date_row))
        {
            balance.document_date = doc_date.to_owned();
            balance.document_date_posting = posting_date.to_owned();
            balance.document_date_row = source_row;
        }
        if !due.is_empty()
            && (posting_date > balance.due_date_posting.as_str()
                || (posting_date == balance.due_date_posting && source_row >= balance.due_date_row))
        {
            balance.due_date = due.to_owned();
            balance.due_date_posting = posting_date.to_owned();
            balance.due_date_row = source_row;
        }
    }

    let mut account_totals = BTreeMap::<AccountKey, AccountBalance>::new();
    let mut grand_total = Totals::default();
    for (document_key, document) in &documents {
        let account_key = (
            document_key.0.clone(),
            document_key.1.clone(),
            document_key.2.clone(),
        );
        let total = account_totals.entry(account_key).or_default();
        if total.account_name.is_empty() {
            total.account_name = document.account_name.clone();
            total.annex_name = document.annex_name.clone();
        }
        total.document_count = total
            .document_count
            .checked_add(1)
            .ok_or("document count overflow")?;
        total.source_line_count = total
            .source_line_count
            .checked_add(document.source_line_count)
            .ok_or("account source line count overflow")?;
        total.vouchers.extend(document.vouchers.iter().cloned());
        total.totals.add_totals(&document.totals)?;
        grand_total.add_totals(&document.totals)?;
    }
    Ok((documents, account_totals, grand_total))
}

fn optional_value(row: &csv::StringRecord, column: Option<usize>) -> &str {
    column.and_then(|index| row.get(index)).unwrap_or("").trim()
}

fn write_snapshot(
    out: &mut impl Write,
    as_of_date: &str,
    documents: &BTreeMap<DocumentKey, DocumentBalance>,
    account_totals: &BTreeMap<AccountKey, AccountBalance>,
    grand_total: &Totals,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(row(
        "criteria",
        as_of_date,
        &[],
        0,
        0,
        0,
        &Totals::default(),
    )?)?;
    for (key, balance) in documents {
        let details = [
            key.0.as_str(),
            balance.account_name.as_str(),
            key.1.as_str(),
            key.2.as_str(),
            balance.annex_name.as_str(),
            key.3.as_str(),
            balance.document_type_name.as_str(),
            key.4.as_str(),
            balance.document_date.as_str(),
            balance.due_date.as_str(),
            balance.first_voucher_date.as_str(),
            balance.last_voucher_date.as_str(),
        ];
        writer.write_record(row(
            "document",
            as_of_date,
            &details,
            balance.vouchers.len(),
            1,
            balance.source_line_count,
            &balance.totals,
        )?)?;
    }
    for (key, balance) in account_totals {
        let details = [
            key.0.as_str(),
            balance.account_name.as_str(),
            key.1.as_str(),
            key.2.as_str(),
            balance.annex_name.as_str(),
        ];
        writer.write_record(row(
            "account_annex_total",
            as_of_date,
            &details,
            balance.vouchers.len(),
            balance.document_count,
            balance.source_line_count,
            &balance.totals,
        )?)?;
    }
    let grand_vouchers: BTreeSet<_> = documents
        .values()
        .flat_map(|balance| balance.vouchers.iter().cloned())
        .collect();
    let grand_lines = documents.values().try_fold(0usize, |count, balance| {
        count
            .checked_add(balance.source_line_count)
            .ok_or("grand source line count overflow")
    })?;
    writer.write_record(row(
        "grand_total",
        as_of_date,
        &[],
        grand_vouchers.len(),
        documents.len(),
        grand_lines,
        grand_total,
    )?)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn row(
    record_type: &str,
    as_of_date: &str,
    details: &[&str],
    voucher_count: usize,
    document_count: usize,
    line_count: usize,
    totals: &Totals,
) -> Result<Vec<String>, Box<dyn Error>> {
    let (mn_balance, us_balance) = totals.balances()?;
    let mut record = vec![String::new(); HEADERS.len()];
    record[0] = record_type.to_owned();
    record[1] = "partial".to_owned();
    record[2] = as_of_date.to_owned();
    for (offset, value) in details.iter().enumerate() {
        record[3 + offset] = (*value).to_owned();
    }
    record[15] = voucher_count.to_string();
    record[16] = document_count.to_string();
    record[17] = line_count.to_string();
    record[18] = money(totals.mn_debit);
    record[19] = money(totals.mn_credit);
    record[20] = money(mn_balance);
    record[21] = money(totals.us_debit);
    record[22] = money(totals.us_credit);
    record[23] = money(us_balance);
    Ok(record)
}
