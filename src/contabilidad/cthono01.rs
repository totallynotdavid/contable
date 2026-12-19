use crate::contabilidad::importes::{cents, money};
use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

pub(crate) const OUTPUT_HEADERS: [&str; 28] = [
    "HO_SUBDIA",
    "HO_COMPRO",
    "HO_FECCOM",
    "HO_FECDOC",
    "HO_TIPDOC",
    "HO_SERDOC",
    "HO_NUMDOC",
    "HO_CODMON",
    "HO_TIPCAM",
    "HO_USIMPO",
    "HO_MNIMPO",
    "HO_USCUAR",
    "HO_MNCUAR",
    "HO_USSOLI",
    "HO_MNSOLI",
    "HO_USOTR",
    "HO_MNOTR",
    "HO_USNETO",
    "HO_MNNETO",
    "HO_PERIODO",
    "HO_RUCTRA",
    "HO_PATERNO",
    "HO_MATERNO",
    "HO_NOMBRE",
    "HO_PORCTA",
    "HO_VANEXO",
    "HO_CODANE",
    "HO_FORMSUS",
];

#[derive(Clone, Copy, Eq, PartialEq)]
enum Role {
    Principal,
    FourthCategory,
    Solidarity,
}

#[derive(Default)]
struct Table54 {
    subjournals: BTreeSet<String>,
    accounts: HashMap<String, Role>,
}

#[derive(Clone)]
struct VoucherHeader {
    date: String,
    subjournal: String,
    voucher: String,
}

#[derive(Default)]
struct ArchiveRow {
    document_date: String,
    document_type: String,
    document_series: String,
    document_number: String,
    currency: String,
    exchange_rate: String,
    amount_us: i128,
    amount_mn: i128,
    fourth_category_us: i128,
    fourth_category_mn: i128,
    solidarity_us: i128,
    solidarity_mn: i128,
    annex_type: String,
    annex_code: String,
    ruc: String,
    paternal_surname: String,
    maternal_surname: String,
    given_names: String,
    sunat_form: String,
    has_principal: bool,
}

struct Annex {
    ruc: String,
    name: String,
    paternal_surname: String,
    maternal_surname: String,
    given_names: String,
    sunat_form: String,
}

pub(crate) struct HonorariosEquivalenceUpdate {
    pub(crate) line: usize,
    pub(crate) record_key: String,
    pub(crate) field: String,
    pub(crate) source_account: String,
    pub(crate) target_account: String,
}

fn deleted_row(record: &csv::StringRecord, column: Option<usize>) -> Result<bool, Box<dyn Error>> {
    match column {
        Some(column) => deleted(&record[column]),
        None => Ok(false),
    }
}

fn field(record: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .and_then(|column| record.get(column))
        .unwrap_or_default()
        .trim_end()
        .to_owned()
}

fn merge_receipt_field(
    existing: &mut String,
    incoming: String,
    label: &str,
    subjournal: &str,
    voucher: &str,
    row_number: usize,
) -> Result<(), Box<dyn Error>> {
    if incoming.is_empty() {
        return Ok(());
    }
    if existing.is_empty() {
        *existing = incoming;
        return Ok(());
    }
    if *existing != incoming {
        return Err(format!(
            "journal row {row_number}: voucher {subjournal}/{voucher} has conflicting {label}"
        )
        .into());
    }
    Ok(())
}

fn load_account_codes(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(
                format!("account row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if deleted_row(&record, deleted_column)? {
            continue;
        }
        let account = record[code].trim();
        if account.is_empty() || !accounts.insert(account.to_owned()) {
            return Err(format!("account row {} has an empty or duplicate code", index + 2).into());
        }
    }
    Ok(accounts)
}

fn read_table54(path: &Path, accounts: &HashSet<String>) -> Result<Table54, Box<dyn Error>> {
    parse_table54(&fs::read(path)?, accounts)
}

fn parse_table54(data: &[u8], accounts: &HashSet<String>) -> Result<Table54, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut table54 = Table54::default();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "general-table row {} has the wrong number of columns",
                index + 2
            )
            .into());
        }
        if deleted_row(&record, deleted_column)? || record[table].trim() != "54" {
            continue;
        }
        let key = record[code].trim_end();
        let value = record[name].trim();
        if let Some(sequence) = key.strip_prefix("SUB") {
            if sequence.is_empty() || value.is_empty() {
                return Err(
                    format!("Table 54 row {} has an invalid SUB setting", index + 2).into(),
                );
            }
            table54.subjournals.insert(value.to_owned());
            continue;
        }

        let role = if let Some(sequence) = key.strip_prefix("CTP") {
            (!sequence.is_empty()).then_some(Role::Principal)
        } else if let Some(sequence) = key.strip_prefix("CTR") {
            (!sequence.is_empty()).then_some(Role::FourthCategory)
        } else if let Some(sequence) = key.strip_prefix("CTS") {
            (!sequence.is_empty()).then_some(Role::Solidarity)
        } else {
            None
        };
        let Some(role) = role else {
            continue;
        };
        if value.is_empty() || !accounts.contains(value) {
            return Err(format!(
                "Table 54 row {} references unknown account {value}",
                index + 2
            )
            .into());
        }
        if let Some(existing) = table54.accounts.get(value) {
            if *existing != role {
                return Err(
                    format!("Table 54 assigns account {value} to conflicting roles").into(),
                );
            }
        } else {
            table54.accounts.insert(value.to_owned(), role);
        }
    }

    if table54.subjournals.is_empty() || table54.accounts.is_empty() {
        return Err("Table 54 must define SUB and at least one CTP, CTR, or CTS setting".into());
    }
    if !table54
        .accounts
        .values()
        .any(|role| matches!(role, Role::Principal))
    {
        return Err("Table 54 must define at least one CTP account".into());
    }
    Ok(table54)
}

pub(crate) fn aplicar_equivalencias(
    table54_path: &Path,
    source_accounts_path: &Path,
    target_accounts_path: &Path,
    updates: &[HonorariosEquivalenceUpdate],
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let source_accounts = load_account_codes(source_accounts_path)?;
    let target_accounts = load_account_codes(target_accounts_path)?;
    let data = fs::read(table54_path)?;
    parse_table54(&data, &source_accounts)?;

    let mut updates_by_code = HashMap::new();
    for update in updates {
        if update.field != "name" {
            return Err(format!(
                "row {}: unsupported Table 54 field {}",
                update.line, update.field
            )
            .into());
        }
        if !["CTP", "CTR", "CTS"].iter().any(|prefix| {
            update
                .record_key
                .strip_prefix(prefix)
                .is_some_and(|sequence| !sequence.is_empty())
        }) {
            return Err(format!(
                "row {}: Table 54 key {} is not an account setting",
                update.line, update.record_key
            )
            .into());
        }
        if updates_by_code
            .insert(update.record_key.as_str(), update)
            .is_some()
        {
            return Err(format!(
                "row {}: duplicate Table 54 update key {}",
                update.line, update.record_key
            )
            .into());
        }
    }

    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let table_column = column(&headers, "table")?;
    let code_column = column(&headers, "code")?;
    let name_column = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(&headers)?;
    let mut applied = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(
                format!("general-table row {row_number} has the wrong number of columns").into(),
            );
        }
        let mut fields: Vec<_> = record.iter().map(str::to_owned).collect();
        if !deleted_row(&record, deleted_column)? && record[table_column].trim() == "54" {
            let key = record[code_column].trim_end();
            if let Some(update) = updates_by_code.get(key) {
                if !applied.insert(key.to_owned()) {
                    return Err(format!(
                        "row {}: duplicate active Table 54 key {key}",
                        update.line
                    )
                    .into());
                }
                if record[name_column].trim() != update.source_account {
                    return Err(format!(
                        "row {}: source_account does not match Table 54 key {key}",
                        update.line
                    )
                    .into());
                }
                fields[name_column] = update.target_account.clone();
            }
        }
        writer.write_record(fields)?;
    }
    for update in updates {
        if !applied.contains(&update.record_key) {
            return Err(format!(
                "row {}: unknown active Table 54 account setting {}",
                update.line, update.record_key
            )
            .into());
        }
    }
    let updated = writer.into_inner()?;
    parse_table54(&updated, &target_accounts)?;
    out.write_all(&updated)?;
    Ok(())
}

fn load_annexes(path: &Path) -> Result<HashMap<(String, String), Annex>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let annex_type = column(&headers, "type")?;
    let annex_code = column(&headers, "code")?;
    let ruc = column(&headers, "ruc")?;
    let name = column(&headers, "name")?;
    let paternal_surname = headers
        .iter()
        .position(|header| header == "paternal_surname");
    let maternal_surname = headers
        .iter()
        .position(|header| header == "maternal_surname");
    let given_names = headers.iter().position(|header| header == "given_names");
    let sunat_form = headers
        .iter()
        .position(|header| header == "sunat_form")
        .or_else(|| {
            headers
                .iter()
                .position(|header| header == "legacy_cao_aformsus")
        });
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut annexes = HashMap::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!("annex row {} has the wrong number of columns", index + 2).into());
        }
        if deleted_row(&record, deleted_column)? {
            continue;
        }
        let key = (
            record[annex_type].trim().to_owned(),
            record[annex_code].trim_end().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            continue;
        }
        let annex = Annex {
            ruc: field(&record, Some(ruc)),
            name: field(&record, Some(name)),
            paternal_surname: field(&record, paternal_surname),
            maternal_surname: field(&record, maternal_surname),
            given_names: field(&record, given_names),
            sunat_form: field(&record, sunat_form),
        };
        if annexes.insert(key.clone(), annex).is_some() {
            return Err(format!("annex row {} duplicates {}/{}", index + 2, key.0, key.1).into());
        }
    }
    Ok(annexes)
}

fn period_of(date: &str) -> Option<String> {
    let date = date.trim();
    if date.len() == 8 && date.bytes().all(|byte| byte.is_ascii_digit()) {
        return Some(date[..6].to_owned());
    }
    if date.len() == 10 && date.as_bytes()[4] == b'-' && date.as_bytes()[7] == b'-' {
        let year = &date[..4];
        let month = &date[5..7];
        let day = &date[8..10];
        if year.bytes().all(|byte| byte.is_ascii_digit())
            && month.bytes().all(|byte| byte.is_ascii_digit())
            && day.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Some(format!("{year}{month}"));
        }
    }
    None
}

fn amount(record: &csv::StringRecord, column: Option<usize>) -> Result<i128, Box<dyn Error>> {
    let value = field(record, column);
    if value.is_empty() {
        return Ok(0);
    }
    Ok(cents(&value)?)
}

fn add(target: &mut i128, value: i128, label: &str) -> Result<(), Box<dyn Error>> {
    *target = target
        .checked_add(value)
        .ok_or_else(|| format!("{label} amount overflow"))?;
    Ok(())
}

fn amounts(
    record: &csv::StringRecord,
    headers: &csv::StringRecord,
) -> Result<(i128, i128), Box<dyn Error>> {
    let us = headers
        .iter()
        .position(|header| header == "us_amount")
        .or_else(|| headers.iter().position(|header| header == "DUSIMPOR"));
    let mn = headers
        .iter()
        .position(|header| header == "mn_amount")
        .or_else(|| headers.iter().position(|header| header == "DMNIMPOR"));
    match (us, mn) {
        (Some(us), Some(mn)) => Ok((amount(record, Some(us))?, amount(record, Some(mn))?)),
        (Some(_), None) | (None, Some(_)) => {
            Err("journal must provide both US and MN amounts".into())
        }
        (None, None) => {
            let currency = column(headers, "currency")?;
            let value = amount(record, Some(column(headers, "amount")?))?;
            match record[currency].trim() {
                "US" => Ok((value, 0)),
                "MN" => Ok((0, value)),
                _ => Err("journal currency must be MN or US".into()),
            }
        }
    }
}

fn read_journal(
    path: &Path,
    period: &str,
    table54: &Table54,
    annexes: &HashMap<(String, String), Annex>,
) -> Result<BTreeMap<(String, String), (VoucherHeader, ArchiveRow)>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = headers.iter().position(|header| header == "currency");
    let document_date = headers.iter().position(|header| header == "document_date");
    let document_type = headers.iter().position(|header| header == "document_type");
    let document_series = headers
        .iter()
        .position(|header| header == "document_series");
    let document_number = headers
        .iter()
        .position(|header| header == "document_number");
    let exchange_rate = headers.iter().position(|header| header == "exchange_rate");
    let annex_type = headers.iter().position(|header| header == "annex_type");
    let annex_code = headers.iter().position(|header| header == "annex");
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut archived = BTreeMap::<(String, String), (VoucherHeader, ArchiveRow)>::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(
                format!("journal row {} has the wrong number of columns", index + 2).into(),
            );
        }
        if deleted_row(&record, deleted_column)? {
            continue;
        }
        let date_value = record[date].trim();
        if period_of(date_value).as_deref() != Some(period) {
            continue;
        }
        let subjournal_value = record[subjournal].trim_end().to_owned();
        if !table54.subjournals.contains(&subjournal_value) {
            continue;
        }
        let account_value = record[account].trim_end();
        let Some(role) = table54.accounts.get(account_value) else {
            continue;
        };
        let voucher_value = record[voucher].trim_end().to_owned();
        if subjournal_value.is_empty() || voucher_value.is_empty() {
            return Err(format!("journal row {} has an empty voucher key", index + 2).into());
        }
        let key = (subjournal_value.clone(), voucher_value.clone());
        let header = VoucherHeader {
            date: date_value.to_owned(),
            subjournal: subjournal_value,
            voucher: voucher_value,
        };
        let (us, mn) = amounts(&record, &headers)?;
        let (entry_header, archive) = archived
            .entry(key.clone())
            .or_insert_with(|| (header.clone(), ArchiveRow::default()));
        if entry_header.date != header.date {
            return Err(format!("voucher {}/{} has conflicting dates", key.0, key.1).into());
        }

        add(&mut archive.amount_us, us, "honorarios archive US")?;
        add(&mut archive.amount_mn, mn, "honorarios archive MN")?;

        match role {
            Role::Principal => {
                for (existing, incoming, label) in [
                    (
                        &mut archive.document_date,
                        field(&record, document_date),
                        "document date",
                    ),
                    (
                        &mut archive.document_type,
                        field(&record, document_type),
                        "document type",
                    ),
                    (
                        &mut archive.document_series,
                        field(&record, document_series),
                        "document series",
                    ),
                    (
                        &mut archive.document_number,
                        field(&record, document_number),
                        "document number",
                    ),
                    (&mut archive.currency, field(&record, currency), "currency"),
                    (
                        &mut archive.exchange_rate,
                        field(&record, exchange_rate),
                        "exchange rate",
                    ),
                    (
                        &mut archive.annex_type,
                        field(&record, annex_type),
                        "annex type",
                    ),
                    (
                        &mut archive.annex_code,
                        field(&record, annex_code),
                        "provider annex",
                    ),
                ] {
                    merge_receipt_field(existing, incoming, label, &key.0, &key.1, index + 2)?;
                }
                archive.has_principal = true;
                if !archive.annex_type.is_empty() && !archive.annex_code.is_empty() {
                    let annex = annexes
                        .get(&(archive.annex_type.clone(), archive.annex_code.clone()))
                        .ok_or_else(|| {
                            format!(
                                "voucher {}/{} references unknown annex {}/{}",
                                key.0, key.1, archive.annex_type, archive.annex_code
                            )
                        })?;
                    archive.ruc = annex.ruc.clone();
                    archive.paternal_surname = annex.paternal_surname.clone();
                    archive.maternal_surname = annex.maternal_surname.clone();
                    archive.given_names = if annex.given_names.is_empty() {
                        annex.name.clone()
                    } else {
                        annex.given_names.clone()
                    };
                    archive.sunat_form = annex.sunat_form.clone();
                }
            }
            Role::FourthCategory => {
                archive.fourth_category_us = us;
                archive.fourth_category_mn = mn;
            }
            Role::Solidarity => {
                archive.solidarity_us = us;
                archive.solidarity_mn = mn;
            }
        }
    }

    archived.retain(|_, (_, row)| row.has_principal);
    Ok(archived)
}

fn write_archive(
    period: &str,
    vouchers: &BTreeMap<(String, String), (VoucherHeader, ArchiveRow)>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_HEADERS)?;
    for (_, (header, row)) in vouchers {
        writer.write_record([
            header.subjournal.as_str(),
            header.voucher.as_str(),
            header.date.as_str(),
            row.document_date.as_str(),
            row.document_type.as_str(),
            row.document_series.as_str(),
            row.document_number.as_str(),
            row.currency.as_str(),
            row.exchange_rate.as_str(),
            &money(row.amount_us),
            &money(row.amount_mn),
            &money(row.fourth_category_us),
            &money(row.fourth_category_mn),
            &money(row.solidarity_us),
            &money(row.solidarity_mn),
            "",
            "",
            "",
            "",
            period,
            row.ruc.as_str(),
            row.paternal_surname.as_str(),
            row.maternal_surname.as_str(),
            row.given_names.as_str(),
            "",
            row.annex_type.as_str(),
            row.annex_code.as_str(),
            row.sunat_form.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn generar(
    period: &str,
    table_general_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    journal_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if period.len() != 6
        || !period.bytes().all(|byte| byte.is_ascii_digit())
        || !(1..=12).contains(&period[4..6].parse::<u8>()?)
    {
        return Err("period must be YYYYMM with a month from 01 through 12".into());
    }

    let accounts = load_account_codes(accounts_path)?;
    let table54 = read_table54(table_general_path, &accounts)?;
    let annexes = load_annexes(annexes_path)?;
    let vouchers = read_journal(journal_path, period, &table54, &annexes)?;
    write_archive(period, &vouchers, out)
}
