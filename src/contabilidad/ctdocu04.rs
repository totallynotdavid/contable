use crate::{
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{self, cents, column, money},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};
use time::{OffsetDateTime, format_description};

const HEADERS: [&str; 41] = [
    "record_type",
    "parity",
    "account_mode",
    "large_format",
    "glosa_mode",
    "print_datetime",
    "printed_at",
    "date_start",
    "date_end",
    "account_start",
    "account_end",
    "annex_start",
    "annex_end",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "date",
    "subjournal",
    "voucher",
    "sequence",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "reference_annex",
    "reference_2_type",
    "reference_2_number",
    "reference_2_date",
    "cost_center",
    "area",
    "currency",
    "principal_glosa",
    "movement_glosa",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub account_mode: &'a str,
    pub glosa_mode: &'a str,
    pub print_datetime: &'a str,
    pub large_format: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct GroupKey {
    account: String,
    annex_type: String,
    annex: String,
}

#[derive(Clone)]
struct Movement {
    source_row: usize,
    group: GroupKey,
    account: String,
    account_name: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    date: String,
    subjournal: String,
    voucher: String,
    sequence: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    reference_annex: String,
    reference_2_type: String,
    reference_2_number: String,
    reference_2_date: String,
    cost_center: String,
    area: String,
    currency: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

#[derive(Clone, Copy, Default)]
struct CurrencyTotals {
    debit: i128,
    credit: i128,
    balance: i128,
}

#[derive(Clone, Copy, Default)]
struct Totals {
    mn: CurrencyTotals,
    us: CurrencyTotals,
}

impl CurrencyTotals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("credit total overflow")?;
        self.balance = self
            .balance
            .checked_add(debit)
            .and_then(|balance| balance.checked_sub(credit))
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

impl Totals {
    fn add_movement(&mut self, movement: &Movement) -> Result<(), Box<dyn Error>> {
        match movement.currency.as_str() {
            "MN" => self.mn.add(movement.debit, movement.credit),
            "US" => self.us.add(movement.debit, movement.credit),
            _ => Err("currency must be MN or US".into()),
        }
    }

    fn add_totals(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.mn.add(other.mn.debit, other.mn.credit)?;
        self.us.add(other.us.debit, other.us.credit)
    }

    fn has_balance(self) -> bool {
        self.mn.balance != 0 || self.us.balance != 0
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: Option<&Path>,
    cost_centers: Option<&Path>,
    annexes_path: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes_path.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    comprobantes::validate_account_types_with_references(
        &account_data,
        &journal_data,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
    )?;
    let details = comprobantes::translate_journal(&journal_data)?;
    let chart = comprobantes::translate_accounts(&account_data)?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }

    let account_names = load_account_names(&account_data)?;
    if !account_names.contains_key(selection.account_start) {
        return Err(format!("unknown account {}", selection.account_start).into());
    }
    if !account_names.contains_key(selection.account_end) {
        return Err(format!("unknown account {}", selection.account_end).into());
    }
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let annex_identities = annex_data
        .as_deref()
        .map(anexos::load_report_identities)
        .transpose()?;
    let principal_descriptions = if matches!(selection.glosa_mode, "principal" | "ambas") {
        Some(load_principal_descriptions(&fs::read(
            states.ok_or("states CSV is required for principal glosa")?,
        )?)?)
    } else {
        None
    };
    let (openings, mut movements) = load_movements(
        &journal_data,
        &account_names,
        &settings,
        annex_identities.as_ref(),
        principal_descriptions.as_ref(),
        selection,
    )?;
    movements.sort_by(|left, right| {
        (
            &left.group,
            &left.date,
            &left.subjournal,
            &left.voucher,
            &left.sequence,
            left.source_row,
        )
            .cmp(&(
                &right.group,
                &right.date,
                &right.subjournal,
                &right.voucher,
                &right.sequence,
                right.source_row,
            ))
    });
    let printed_at = if selection.print_datetime == "S" {
        let format = format_description::parse_borrowed::<3>(
            "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
        )?;
        OffsetDateTime::now_utc().format(&format)?
    } else {
        String::new()
    };
    write_workpaper(
        &openings,
        &movements,
        &account_names,
        annex_identities.as_ref(),
        selection,
        &printed_at,
        out,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
        || selection.date_start > selection.date_end
    {
        return Err("date range must be ordered YYYY-MM-DD dates".into());
    }
    if selection.account_start.is_empty()
        || selection.account_end.is_empty()
        || selection.account_start > selection.account_end
    {
        return Err("account range must be non-empty and ordered".into());
    }
    if !matches!(selection.account_mode, "cuenta" | "cuenta-anexo") {
        return Err("account mode must be cuenta or cuenta-anexo".into());
    }
    if !matches!(selection.glosa_mode, "principal" | "movimientos" | "ambas") {
        return Err("glosa mode must be principal, movimientos, or ambas".into());
    }
    if !matches!(selection.print_datetime, "S" | "N") {
        return Err("print-datetime must be S or N".into());
    }
    if !matches!(selection.large_format, "S" | "N") {
        return Err("large-format must be S or N".into());
    }
    let start = normalize_bound(selection.annex_start);
    let end = normalize_bound(selection.annex_end);
    if let (Some(start), Some(end)) = (start, end)
        && start > end
    {
        return Err("annex range start must not be after end".into());
    }
    Ok(())
}

fn normalize_bound(value: &str) -> Option<&str> {
    if value == "-" { None } else { Some(value) }
}

fn load_account_names(data: &[u8]) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let account = row[code].trim();
        if account.is_empty() || row[name].trim().is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if accounts
            .insert(account.to_owned(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(accounts)
}

fn load_principal_descriptions(
    data: &[u8],
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let Some(description) = headers.iter().position(|header| header == "description") else {
        return Ok(HashMap::new());
    };
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        descriptions.insert(
            (
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn load_movements(
    journal: &[u8],
    account_names: &BTreeMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    annex_identities: Option<&BTreeMap<(String, String), anexos::ReportIdentity>>,
    principal_descriptions: Option<&HashMap<(String, String, String), String>>,
    selection: Selection<'_>,
) -> Result<(BTreeMap<GroupKey, Totals>, Vec<Movement>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let sequence = optional_column(&headers, "sequence");
    let annex = optional_column(&headers, "annex");
    let reference_annex = optional_column(&headers, "reference_annex");
    let document_type = optional_column(&headers, "document_type");
    let document_number = optional_column(&headers, "document_number");
    let document_date = optional_column(&headers, "document_date");
    let due_date = optional_column(&headers, "due_date");
    let reference_2_type = optional_column(&headers, "document_reference_2_type");
    let reference_2_number = optional_column(&headers, "document_reference_2_number");
    let reference_2_date = optional_column(&headers, "document_reference_2_date");
    let cost_center = optional_column(&headers, "cost_center");
    let area = optional_column(&headers, "area");
    let movement_glosa =
        optional_column(&headers, "memo").or_else(|| optional_column(&headers, "glosa"));
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let annex_start = normalize_bound(selection.annex_start);
    let annex_end = normalize_bound(selection.annex_end);
    let mut openings = BTreeMap::<GroupKey, Totals>::new();
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let source_row = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, source_row)? {
            continue;
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("row {source_row}: invalid voucher date").into());
        }
        let annex_code = value_at(&row, annex).trim().to_owned();
        if annex_start.is_some_and(|start| annex_code.as_str() < start)
            || annex_end.is_some_and(|end| annex_code.as_str() > end)
        {
            continue;
        }
        if posting_date > selection.date_end {
            continue;
        }
        let account_name = account_names
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: unknown account {account_code}"))?
            .clone();
        let account_settings = settings
            .get(account_code)
            .ok_or_else(|| format!("row {source_row}: missing settings for {account_code}"))?;
        let annex_type = account_settings.annex_type.clone();
        let annex_name = annex_identities
            .and_then(|identities| identities.get(&(annex_type.clone(), annex_code.clone())))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        let group = group_key(
            account_code,
            &annex_type,
            &annex_code,
            selection.account_mode,
        );
        let value = cents(&row[amount]).map_err(|error| format!("row {source_row}: {error}"))?;
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {source_row}: invalid debit/credit side").into()),
        };
        let currency_code = row[currency].trim();
        if !matches!(currency_code, "MN" | "US") {
            return Err(format!("row {source_row}: currency must be MN or US").into());
        }
        let subjournal_code = row[subjournal].trim().to_owned();
        let voucher_code = row[voucher].trim().to_owned();
        let principal_glosa = principal_descriptions
            .and_then(|descriptions| {
                descriptions.get(&(
                    posting_date.to_owned(),
                    subjournal_code.clone(),
                    voucher_code.clone(),
                ))
            })
            .cloned()
            .unwrap_or_default();
        let movement_glosa = value_at(&row, movement_glosa).trim().to_owned();

        if posting_date < selection.date_start {
            openings
                .entry(group)
                .or_default()
                .add_amount(currency_code, debit, credit)?;
            continue;
        }

        movements.push(Movement {
            source_row,
            group,
            account: account_code.to_owned(),
            account_name,
            annex_type,
            annex: annex_code,
            annex_name,
            date: posting_date.to_owned(),
            subjournal: subjournal_code,
            voucher: voucher_code,
            sequence: value_at(&row, sequence).trim().to_owned(),
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            reference_annex: value_at(&row, reference_annex).trim().to_owned(),
            reference_2_type: value_at(&row, reference_2_type).trim().to_owned(),
            reference_2_number: value_at(&row, reference_2_number).trim().to_owned(),
            reference_2_date: value_at(&row, reference_2_date).trim().to_owned(),
            cost_center: value_at(&row, cost_center).trim().to_owned(),
            area: value_at(&row, area).trim().to_owned(),
            currency: currency_code.to_owned(),
            principal_glosa,
            movement_glosa,
            debit,
            credit,
        });
    }
    Ok((openings, movements))
}

impl Totals {
    fn add_amount(
        &mut self,
        currency: &str,
        debit: i128,
        credit: i128,
    ) -> Result<(), Box<dyn Error>> {
        match currency {
            "MN" => self.mn.add(debit, credit),
            "US" => self.us.add(debit, credit),
            _ => Err("currency must be MN or US".into()),
        }
    }
}

fn group_key(account: &str, annex_type: &str, annex: &str, mode: &str) -> GroupKey {
    if mode == "cuenta-anexo" {
        GroupKey {
            account: account.to_owned(),
            annex_type: annex_type.to_owned(),
            annex: annex.to_owned(),
        }
    } else {
        GroupKey {
            account: account.to_owned(),
            annex_type: String::new(),
            annex: String::new(),
        }
    }
}

fn write_workpaper(
    openings: &BTreeMap<GroupKey, Totals>,
    movements: &[Movement],
    account_names: &BTreeMap<String, String>,
    annex_identities: Option<&BTreeMap<(String, String), anexos::ReportIdentity>>,
    selection: Selection<'_>,
    printed_at: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut groups = BTreeMap::<GroupKey, Vec<&Movement>>::new();
    for movement in movements {
        groups
            .entry(movement.group.clone())
            .or_default()
            .push(movement);
    }
    let keys: BTreeSet<_> = openings.keys().chain(groups.keys()).cloned().collect();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(criteria_row(selection, printed_at))?;

    let mut grand_period = Totals::default();
    let mut grand_closing = Totals::default();
    for key in keys {
        let opening = openings.get(&key).copied().unwrap_or_default();
        let entries = groups.get(&key).map(Vec::as_slice).unwrap_or_default();
        let first = entries.first().copied();
        let account_name = first
            .map(|movement| movement.account_name.as_str())
            .or_else(|| account_names.get(&key.account).map(String::as_str))
            .unwrap_or("");
        let (annex_type, annex, annex_name) = if selection.account_mode == "cuenta-anexo" {
            first
                .map(|movement| {
                    (
                        movement.annex_type.as_str(),
                        movement.annex.as_str(),
                        movement.annex_name.as_str(),
                    )
                })
                .unwrap_or_else(|| {
                    let annex_name = annex_identities
                        .and_then(|identities| {
                            identities.get(&(key.annex_type.clone(), key.annex.clone()))
                        })
                        .map(|identity| identity.name.as_str())
                        .unwrap_or("");
                    (&key.annex_type, &key.annex, annex_name)
                })
        } else {
            ("", "", "")
        };
        if opening.has_balance() {
            writer.write_record(summary_row(
                "opening",
                &key.account,
                account_name,
                annex_type,
                annex,
                annex_name,
                Totals::default(),
                opening,
            ))?;
        }
        let mut running = opening;
        let mut period = Totals::default();
        for movement in entries {
            running.add_movement(movement)?;
            period.add_movement(movement)?;
            writer.write_record(detail_row(movement, selection, running))?;
        }
        grand_period.add_totals(period)?;
        grand_closing.add_totals(running)?;
        writer.write_record(summary_row(
            "subtotal",
            &key.account,
            account_name,
            annex_type,
            annex,
            annex_name,
            period,
            running,
        ))?;
    }
    writer.write_record(summary_row(
        "grand_total",
        "",
        "TOTAL GENERAL",
        "",
        "",
        "",
        grand_period,
        grand_closing,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn criteria_row(selection: Selection<'_>, printed_at: &str) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.account_mode.to_owned();
    row[3] = selection.large_format.to_owned();
    row[4] = selection.glosa_mode.to_owned();
    row[5] = selection.print_datetime.to_owned();
    row[6] = printed_at.to_owned();
    row[7] = selection.date_start.to_owned();
    row[8] = selection.date_end.to_owned();
    row[9] = selection.account_start.to_owned();
    row[10] = selection.account_end.to_owned();
    row[11] = if selection.annex_start == "-" {
        ""
    } else {
        selection.annex_start
    }
    .to_owned();
    row[12] = if selection.annex_end == "-" {
        ""
    } else {
        selection.annex_end
    }
    .to_owned();
    row
}

fn detail_row(movement: &Movement, selection: Selection<'_>, running: Totals) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.account_mode.to_owned();
    row[3] = selection.large_format.to_owned();
    row[4] = selection.glosa_mode.to_owned();
    row[13] = movement.account.clone();
    row[14] = movement.account_name.clone();
    row[15] = movement.annex_type.clone();
    row[16] = movement.annex.clone();
    row[17] = movement.annex_name.clone();
    row[18] = movement.date.clone();
    row[19] = movement.subjournal.clone();
    row[20] = movement.voucher.clone();
    row[21] = movement.sequence.clone();
    row[22] = movement.document_type.clone();
    row[23] = movement.document_number.clone();
    row[24] = movement.document_date.clone();
    row[25] = movement.due_date.clone();
    row[26] = movement.reference_annex.clone();
    row[27] = movement.reference_2_type.clone();
    row[28] = movement.reference_2_number.clone();
    row[29] = movement.reference_2_date.clone();
    row[30] = movement.cost_center.clone();
    row[31] = movement.area.clone();
    row[32] = movement.currency.clone();
    if matches!(selection.glosa_mode, "principal" | "ambas") {
        row[33] = movement.principal_glosa.clone();
    }
    if matches!(selection.glosa_mode, "movimientos" | "ambas") {
        row[34] = movement.movement_glosa.clone();
    }
    row[35] = money(if movement.currency == "MN" {
        movement.debit
    } else {
        0
    });
    row[36] = money(if movement.currency == "MN" {
        movement.credit
    } else {
        0
    });
    row[37] = money(running.mn.balance);
    row[38] = money(if movement.currency == "US" {
        movement.debit
    } else {
        0
    });
    row[39] = money(if movement.currency == "US" {
        movement.credit
    } else {
        0
    });
    row[40] = money(running.us.balance);
    row
}

fn summary_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    annex_type: &str,
    annex: &str,
    annex_name: &str,
    period: Totals,
    closing: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[13] = account.to_owned();
    row[14] = account_name.to_owned();
    row[15] = annex_type.to_owned();
    row[16] = annex.to_owned();
    row[17] = annex_name.to_owned();
    row[35] = money(period.mn.debit);
    row[36] = money(period.mn.credit);
    row[37] = money(closing.mn.balance);
    row[38] = money(period.us.debit);
    row[39] = money(period.us.credit);
    row[40] = money(closing.us.balance);
    row
}

fn optional_column(headers: &csv::StringRecord, name: &str) -> Option<usize> {
    headers.iter().position(|header| header == name)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index
        .map(|index| row.get(index).unwrap_or(""))
        .unwrap_or("")
}
