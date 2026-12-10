use crate::{
    contabilidad::{anexos, ctlibr11, cuentas_bancos, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 27] = [
    "record_type",
    "period",
    "bank_code",
    "bank_name",
    "financial_entity",
    "account_number",
    "ledger_account",
    "currency",
    "glosa",
    "extended_name",
    "print_date",
    "report_date",
    "date",
    "subjournal",
    "voucher",
    "payment_method",
    "bank_reference",
    "memo",
    "related_accounts",
    "counterparty_name",
    "counterparty_ruc",
    "debit",
    "credit",
    "opening_balance",
    "running_balance",
    "closing_balance",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub bank_code: &'a str,
    pub glosa: &'a str,
    pub extended_name: &'a str,
    pub print_date: &'a str,
    pub report_date: &'a str,
}

type VoucherKey = (String, String, String);

#[derive(Default)]
struct Enrichment {
    movements: VecDeque<MovementDetails>,
    related_accounts: BTreeSet<String>,
    counterparty_names: BTreeSet<String>,
    counterparty_rucs: BTreeSet<String>,
}

struct MovementDetails {
    payment_method: String,
    bank_reference: String,
}

struct Bank {
    code: String,
    name: String,
    financial_entity: String,
    account_number: String,
    ledger_account: String,
    currency: String,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    bank_accounts: &Path,
    annexes_path: Option<&Path>,
    document_types_path: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let bank = select_bank(bank_accounts, selection.bank_code)?;
    let mut base = Vec::new();
    ctlibr11::emitir_con_referencias(
        periods,
        states,
        journal,
        accounts,
        rates,
        annexes_path,
        document_types_path,
        ctlibr11::Selection {
            month: selection.month,
            account_start: &bank.ledger_account,
            account_end: &bank.ledger_account,
            currency: &bank.currency,
            glosa: selection.glosa,
            extended_name: selection.extended_name,
            print_date: selection.print_date,
            report_date: selection.report_date,
            contra_summary: "N",
        },
        &mut base,
    )?;

    let mut enrichment = load_enrichment(journal, accounts, annexes_path, &bank, selection.month)?;
    write_report(&base, &mut enrichment, &bank, selection, &mut out)
}

fn select_bank(path: &Path, code: &str) -> Result<Bank, Box<dyn Error>> {
    let accounts = cuentas_bancos::load_report_accounts(path)?;
    let mut matches = accounts.iter().filter(|account| account.code == code);
    let account = matches
        .next()
        .ok_or_else(|| format!("unknown bank account {code}"))?;
    if matches.next().is_some() {
        return Err(format!("duplicate bank account {code}").into());
    }
    if account.ledger_account.len() > 8
        || !account.ledger_account.starts_with("10")
        || !account
            .ledger_account
            .bytes()
            .all(|byte| byte.is_ascii_digit())
    {
        return Err(format!("bank account {code} must map to a class-10 ledger account").into());
    }
    if !matches!(account.currency.as_str(), "MN" | "US") {
        return Err(format!("bank account {code} has invalid currency").into());
    }
    if accounts.iter().any(|other| {
        other.code != code
            && other.ledger_account == account.ledger_account
            && other.currency == account.currency
    }) {
        return Err(format!(
            "bank account {code} shares ledger account {} and currency {}; journal rows cannot distinguish the bank accounts",
            account.ledger_account, account.currency
        )
        .into());
    }
    if account.bank_name.trim().is_empty()
        || account.account_number.trim().is_empty()
        || account.financial_entity.trim().is_empty()
    {
        return Err(format!("bank account {code} is missing report header data").into());
    }
    Ok(Bank {
        code: account.code.clone(),
        name: account.bank_name.clone(),
        financial_entity: account.financial_entity.clone(),
        account_number: account.account_number.clone(),
        ledger_account: account.ledger_account.clone(),
        currency: account.currency.clone(),
    })
}

fn load_enrichment(
    journal: &Path,
    accounts: &Path,
    annexes_path: Option<&Path>,
    bank: &Bank,
    month: &str,
) -> Result<HashMap<VoucherKey, Enrichment>, Box<dyn Error>> {
    let chart = plan_de_cuentas::load_account_settings(&fs::read(accounts)?)?;
    let account_names = load_account_names(accounts)?;
    let identities = annexes_path
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?;
    let mut reader = csv::Reader::from_path(journal)?;
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let payment_method = optional_column(&headers, "payment_method")?;
    let bank_reference = optional_column(&headers, "bank_reference")?;
    let annex = optional_column(&headers, "annex")?;
    let reference_annex = optional_column(&headers, "reference_annex")?;
    let payee_name = optional_column(&headers, "payee_name")?;
    let payee_ruc = optional_column(&headers, "payee_ruc")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut enrichment = HashMap::<VoucherKey, Enrichment>::new();

    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&record, deleted_column, row_number)? {
            continue;
        }
        let movement_date = record.get(date).unwrap_or_default();
        if movement_date.len() < 7 || &movement_date[..7] != month {
            continue;
        }
        if record.get(currency) != Some(bank.currency.as_str()) {
            continue;
        }
        let account_code = record.get(account).unwrap_or_default().trim();
        let key = (
            movement_date.to_owned(),
            record.get(subjournal).unwrap_or_default().trim().to_owned(),
            record.get(voucher).unwrap_or_default().trim().to_owned(),
        );
        if key.1.is_empty() || key.2.is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let value = enrichment.entry(key).or_default();
        if account_code == bank.ledger_account {
            value.movements.push_back(MovementDetails {
                payment_method: value_at(&record, payment_method).to_owned(),
                bank_reference: value_at(&record, bank_reference).to_owned(),
            });
            if let Some(name) = nonempty(value_at(&record, payee_name)) {
                value.counterparty_names.insert(name.to_owned());
            }
            if let Some(ruc) = nonempty(value_at(&record, payee_ruc)) {
                value.counterparty_rucs.insert(ruc.to_owned());
            }
        } else {
            let account_name = account_names
                .get(account_code)
                .map(String::as_str)
                .unwrap_or(account_code);
            value
                .related_accounts
                .insert(format!("{account_code} · {account_name}"));
            if let Some(identities) = &identities {
                if let Some(settings) = chart.get(account_code) {
                    add_identity(
                        value,
                        identities,
                        &settings.annex_type,
                        value_at(&record, annex),
                    );
                    add_identity(
                        value,
                        identities,
                        &settings.reference_annex_type,
                        value_at(&record, reference_annex),
                    );
                }
            }
            if let Some(name) = nonempty(value_at(&record, payee_name)) {
                value.counterparty_names.insert(name.to_owned());
            }
            if let Some(ruc) = nonempty(value_at(&record, payee_ruc)) {
                value.counterparty_rucs.insert(ruc.to_owned());
            }
        }
    }
    Ok(enrichment)
}

fn add_identity(
    enrichment: &mut Enrichment,
    identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    annex_type: &str,
    code: &str,
) {
    if annex_type.is_empty() || code.is_empty() {
        return;
    }
    if let Some(identity) = identities.get(&(annex_type.to_owned(), code.to_owned())) {
        if !identity.name.is_empty() {
            enrichment.counterparty_names.insert(identity.name.clone());
        }
        if !identity.ruc.is_empty() {
            enrichment.counterparty_rucs.insert(identity.ruc.clone());
        }
    }
}

fn write_report(
    base: &[u8],
    enrichment: &mut HashMap<VoucherKey, Enrichment>,
    bank: &Bank,
    selection: Selection<'_>,
    out: &mut impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(base);
    let base_headers = reader.headers()?.clone();
    let index = |name: &str| -> Result<usize, Box<dyn Error>> {
        base_headers
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| format!("CTLIBR11 output is missing {name}").into())
    };
    let field = |record: &csv::StringRecord, name: &str| -> Result<String, Box<dyn Error>> {
        Ok(record.get(index(name)?).unwrap_or_default().to_owned())
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for record in reader.records() {
        let record = record?;
        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = field(&record, "record_type")?;
        row[1] = field(&record, "period")?;
        row[2] = bank.code.clone();
        row[3] = bank.name.clone();
        row[4] = bank.financial_entity.clone();
        row[5] = bank.account_number.clone();
        row[6] = bank.ledger_account.clone();
        row[7] = bank.currency.clone();
        row[8] = selection.glosa.to_owned();
        row[9] = selection.extended_name.to_owned();
        row[10] = selection.print_date.to_owned();
        row[11] = if selection.print_date == "S" {
            selection.report_date.to_owned()
        } else {
            String::new()
        };
        for (target, source) in [
            (12, "date"),
            (13, "subjournal"),
            (14, "voucher"),
            (17, "memo"),
            (21, "debit"),
            (22, "credit"),
            (23, "opening_balance"),
            (24, "running_balance"),
            (25, "closing_balance"),
            (26, "scope"),
        ] {
            row[target] = field(&record, source)?;
        }
        if row[0] == "movement" {
            let key = (row[12].clone(), row[13].clone(), row[14].clone());
            let value = enrichment.get_mut(&key).ok_or_else(|| {
                format!("missing journal details for {}/{}/{}", key.0, key.1, key.2)
            })?;
            let movement = value.movements.pop_front().ok_or_else(|| {
                format!("missing bank movement for {}/{}/{}", key.0, key.1, key.2)
            })?;
            row[15] = movement.payment_method.clone();
            row[16] = movement.bank_reference.clone();
            row[18] = value
                .related_accounts
                .iter()
                .cloned()
                .collect::<Vec<_>>()
                .join("; ");
            row[19] = collapsed(&value.counterparty_names);
            row[20] = collapsed(&value.counterparty_rucs);
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn load_account_names(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = BTreeMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let account = record.get(code).unwrap_or_default().to_owned();
        let account_name = record.get(name).unwrap_or_default().to_owned();
        if names.insert(account.clone(), account_name).is_some() {
            return Err(format!("duplicate account {account} at row {}", index + 2).into());
        }
    }
    Ok(names)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let column = matches.next();
    if matches.next().is_some() {
        return Err(format!("duplicate CSV column {name}").into());
    }
    Ok(column)
}

fn value_at(record: &csv::StringRecord, column: Option<usize>) -> &str {
    column
        .and_then(|index| record.get(index))
        .unwrap_or_default()
}

fn nonempty(value: &str) -> Option<&str> {
    (!value.trim().is_empty() && value != "-").then_some(value)
}

fn collapsed(values: &BTreeSet<String>) -> String {
    match values.len() {
        0 => String::new(),
        1 => values.first().cloned().unwrap_or_default(),
        _ => "varios".to_owned(),
    }
}
