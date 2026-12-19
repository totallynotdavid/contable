use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, areas, comprobantes, consolidacion, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 32] = [
    "record_type",
    "scope",
    "filter_date_start",
    "filter_date_end",
    "filter_currency",
    "filter_area_start",
    "filter_area_end",
    "filter_subtotal",
    "filter_glosa",
    "area",
    "area_name",
    "account",
    "account_name",
    "annex_type",
    "annex",
    "annex_name",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "date",
    "subjournal",
    "voucher",
    "principal_glosa",
    "movement_glosa",
    "debit",
    "credit",
    "open_balance",
    "filter_annex_type",
    "filter_account_start",
    "filter_account_end",
    "filter_exercise",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub currency: &'a str,
    pub area_start: &'a str,
    pub area_end: &'a str,
    pub subtotal: &'a str,
    pub glosa: &'a str,
    pub annex_type: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub exercise: &'a str,
}

#[derive(Clone, Copy)]
enum Subtotal {
    AreaAccountAnnex,
    AreaAccount,
    AreaAnnex,
}

impl Subtotal {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "area-cuenta-anexo" => Ok(Self::AreaAccountAnnex),
            "area-cuenta" => Ok(Self::AreaAccount),
            "area-anexo" => Ok(Self::AreaAnnex),
            _ => Err("subtotal must be area-cuenta-anexo, area-cuenta, or area-anexo".into()),
        }
    }
}

#[derive(Clone, Copy)]
enum Glosa {
    Principal,
    Movement,
    Both,
}

impl Glosa {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            "ambas" => Ok(Self::Both),
            _ => Err("glosa must be principal, movimientos, or ambas".into()),
        }
    }

    fn principal(self) -> bool {
        matches!(self, Self::Principal | Self::Both)
    }

    fn movement(self) -> bool {
        matches!(self, Self::Movement | Self::Both)
    }
}

#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
struct DocumentKey {
    area: String,
    account: String,
    annex_type: String,
    annex: String,
    reference_annex: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    reference_2_type: String,
    reference_2_number: String,
    reference_2_date: String,
    currency: String,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("CTAREA07 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("CTAREA07 credit total overflow")?;
        Ok(())
    }

    fn balance(&self) -> Result<i128, Box<dyn Error>> {
        self.debit
            .checked_sub(self.credit)
            .ok_or_else(|| "CTAREA07 document balance overflow".into())
    }
}

struct Movement {
    source_row: usize,
    date: String,
    subjournal: String,
    voucher: String,
    principal_glosa: String,
    movement_glosa: String,
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct DocumentLedger {
    balance: Totals,
    opening: Totals,
    movements: Vec<Movement>,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    area_path: &Path,
    annexes_path: &Path,
    document_types: &Path,
    cost_centers: Option<&Path>,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let subtotal = Subtotal::parse(selection.subtotal)?;
    let glosa = Glosa::parse(selection.glosa)?;
    let area_names = areas::load(&fs::read(area_path)?)?;
    validate_area_range(&area_names, selection.area_start, selection.area_end)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = load_account_names(&account_data)?;
    let descriptions = if glosa.principal() {
        load_descriptions(states)?
    } else {
        HashMap::new()
    };
    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts,
        selection.date_end,
        cost_centers,
        Some(annexes_path),
        Some(document_types),
    )?;

    let annex_identities = anexos::load_report_identities(&fs::read(annexes_path)?)?;
    let documents = load_documents(
        &fs::read(journal)?,
        &account_settings,
        &account_names,
        &area_names,
        &descriptions,
        &selection,
        glosa,
    )?;
    write_report(
        out,
        &selection,
        subtotal,
        &area_names,
        &account_names,
        &annex_identities,
        documents,
    )
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !comprobantes::valid_date(selection.date_start)
        || !comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be after date end".into());
    }
    if selection.exercise != "-"
        && (selection.exercise.len() != 4
            || !selection.exercise.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("exercise must be - or a four-digit year".into());
    }
    if selection.exercise != "-"
        && (!selection.date_start.starts_with(selection.exercise)
            || !selection.date_end.starts_with(selection.exercise))
    {
        return Err("date range must fall within the selected exercise".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if selection.area_start > selection.area_end {
        return Err("area start must not be after area end".into());
    }
    if selection.annex_type.is_empty() {
        return Err("annex type must be - or a type code".into());
    }
    if (selection.account_start == "-") != (selection.account_end == "-") {
        return Err("account range must provide both bounds or use - for both".into());
    }
    if selection.account_start.is_empty() || selection.account_end.is_empty() {
        return Err("account range bounds must not be empty".into());
    }
    if selection.account_start != "-" && selection.account_start > selection.account_end {
        return Err("account start must not be after account end".into());
    }
    Ok(())
}

fn validate_area_range(
    areas: &BTreeMap<String, String>,
    start: &str,
    end: &str,
) -> Result<(), Box<dyn Error>> {
    for code in [start, end] {
        if !areas.contains_key(code) {
            return Err(format!("unknown area {code}").into());
        }
    }
    Ok(())
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    plan_de_cuentas::load_active_account_names(data)
}

fn load_descriptions(
    path: &Path,
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let Some(description) = optional_column(&headers, "description")? else {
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

fn load_documents(
    journal: &[u8],
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account_names: &HashMap<String, String>,
    area_names: &BTreeMap<String, String>,
    descriptions: &HashMap<(String, String, String), String>,
    selection: &Selection<'_>,
    glosa: Glosa,
) -> Result<BTreeMap<DocumentKey, DocumentLedger>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let area = column(&headers, "area")?;
    let amounts = comprobantes::JournalAmounts::from_headers(&headers)?;
    let (currency, amount) = if amounts.has_bimonetary_columns() {
        (
            headers.iter().position(|header| header == "currency"),
            headers.iter().position(|header| header == "amount"),
        )
    } else {
        (
            Some(column(&headers, "currency")?),
            Some(column(&headers, "amount")?),
        )
    };
    let side = column(&headers, "side")?;
    let annex = optional_column(&headers, "annex")?;
    let reference_annex = optional_column(&headers, "reference_annex")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let due_date = optional_column(&headers, "due_date")?;
    let reference_2_type = optional_column(&headers, "document_reference_2_type")?;
    let reference_2_number = optional_column(&headers, "document_reference_2_number")?;
    let reference_2_date = optional_column(&headers, "document_reference_2_date")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut documents = BTreeMap::<DocumentKey, DocumentLedger>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        if row_date > selection.date_end {
            continue;
        }
        let bimonetary = amounts.uses_bimonetary_amounts(&row);
        if bimonetary {
            if !amounts.has_amount_for_currency(&row, selection.currency) {
                continue;
            }
        } else if let Some(currency) = currency {
            if &row[currency] != selection.currency {
                continue;
            }
        } else {
            return Err(
                format!("journal row {row_number}: journal detail has no currency amount").into(),
            );
        }
        let row_currency = if bimonetary {
            selection.currency
        } else {
            &row[currency.ok_or("journal has no currency column")?]
        };
        let area_code = &row[area];
        if area_code < selection.area_start || area_code > selection.area_end {
            continue;
        }
        if !area_names.contains_key(area_code) {
            return Err(format!("row {row_number}: unknown area {area_code}").into());
        }
        let account_code = &row[account];
        if selection.account_start != "-"
            && (account_code < selection.account_start || account_code > selection.account_end)
        {
            continue;
        }
        let settings = account_settings
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if selection.annex_type != "-" && settings.annex_type != selection.annex_type {
            continue;
        }
        if !settings.balance_level.includes_document() {
            continue;
        }
        if !account_names.contains_key(account_code) {
            return Err(format!("row {row_number}: unknown account {account_code}").into());
        }
        let annex_code = value(&row, annex);
        let key = DocumentKey {
            area: area_code.to_owned(),
            account: account_code.to_owned(),
            annex_type: settings.annex_type.clone(),
            annex: annex_code,
            reference_annex: value(&row, reference_annex),
            document_type: value(&row, document_type),
            document_number: value(&row, document_number),
            document_date: value(&row, document_date),
            due_date: value(&row, due_date),
            reference_2_type: value(&row, reference_2_type),
            reference_2_number: value(&row, reference_2_number),
            reference_2_date: value(&row, reference_2_date),
            currency: row_currency.to_owned(),
        };
        let value = if bimonetary {
            amounts
                .amount_for_currency_if_present(&row, selection.currency, row_number)?
                .ok_or_else(|| format!("row {row_number}: selected currency amount is missing"))?
        } else {
            let amount = amount.ok_or("journal has no amount column")?;
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?
        };
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let (debit, credit) = match &row[side] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let ledger = documents.entry(key).or_default();
        ledger.balance.add(debit, credit)?;
        if row_date < selection.date_start {
            ledger.opening.add(debit, credit)?;
        } else {
            let voucher_key = (
                row_date.to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            );
            ledger.movements.push(Movement {
                source_row: row_number,
                date: row_date.to_owned(),
                subjournal: row[subjournal].to_owned(),
                voucher: row[voucher].to_owned(),
                principal_glosa: if glosa.principal() {
                    descriptions.get(&voucher_key).cloned().unwrap_or_default()
                } else {
                    String::new()
                },
                movement_glosa: if glosa.movement() {
                    memo.map_or("", |index| &row[index]).to_owned()
                } else {
                    String::new()
                },
                debit,
                credit,
            });
        }
    }
    Ok(documents)
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut positions = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let found = positions.next();
    if positions.next().is_some() {
        return Err(format!("duplicate column {name}").into());
    }
    Ok(found)
}

fn value(row: &csv::StringRecord, column: Option<usize>) -> String {
    column
        .map(|index| row[index].to_owned())
        .unwrap_or_default()
}

fn write_report(
    out: impl Write,
    selection: &Selection<'_>,
    subtotal: Subtotal,
    area_names: &BTreeMap<String, String>,
    account_names: &HashMap<String, String>,
    annex_identities: &BTreeMap<(String, String), anexos::ReportIdentity>,
    documents: BTreeMap<DocumentKey, DocumentLedger>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(empty_record("criteria", selection))?;

    let mut subtotals = BTreeMap::<(String, String, String, String), Totals>::new();
    let mut grand = Totals::default();
    for (key, mut ledger) in documents {
        let ending_balance = ledger.balance.balance()?;
        if ending_balance == 0 {
            continue;
        }
        let area_name = area_names
            .get(&key.area)
            .ok_or_else(|| format!("unknown area {}", key.area))?;
        let account_name = account_names
            .get(&key.account)
            .ok_or_else(|| format!("unknown account {}", key.account))?;
        let annex_name = annex_identities
            .get(&(key.annex_type.clone(), key.annex.clone()))
            .map(|identity| identity.name.as_str())
            .unwrap_or("");
        let mut balance = ledger.opening.balance()?;
        if balance != 0 {
            let (debit, credit) = signed_amounts(balance)?;
            write_detail(
                &mut writer,
                "opening_balance",
                selection,
                &key,
                area_name,
                account_name,
                annex_name,
                "",
                "",
                "",
                "",
                "",
                debit,
                credit,
                balance,
            )?;
            add_subtotal(&mut subtotals, subtotal, &key, debit, credit)?;
            grand.add(debit, credit)?;
        }
        ledger.movements.sort_by(|left, right| {
            (&left.date, &left.subjournal, &left.voucher, left.source_row).cmp(&(
                &right.date,
                &right.subjournal,
                &right.voucher,
                right.source_row,
            ))
        });
        for movement in ledger.movements {
            balance = balance
                .checked_add(movement.debit)
                .and_then(|value| value.checked_sub(movement.credit))
                .ok_or("CTAREA07 running balance overflow")?;
            write_detail(
                &mut writer,
                "movement",
                selection,
                &key,
                area_name,
                account_name,
                annex_name,
                &movement.date,
                &movement.subjournal,
                &movement.voucher,
                &movement.principal_glosa,
                &movement.movement_glosa,
                movement.debit,
                movement.credit,
                balance,
            )?;
            add_subtotal(
                &mut subtotals,
                subtotal,
                &key,
                movement.debit,
                movement.credit,
            )?;
            grand.add(movement.debit, movement.credit)?;
        }
        if balance != ending_balance {
            return Err("CTAREA07 running balance does not match the cutoff balance".into());
        }
    }
    for ((area, account, annex_type, annex), totals) in &subtotals {
        let mut row = empty_record("subtotal", selection);
        row[9] = area.clone();
        row[10] = area_names.get(area).cloned().unwrap_or_default();
        row[11] = account.clone();
        row[12] = account_names.get(account).cloned().unwrap_or_default();
        if !annex.is_empty() {
            row[13] = annex_type.clone();
            row[14] = annex.clone();
            row[15] = annex_identities
                .get(&(annex_type.clone(), annex.clone()))
                .map(|identity| identity.name.clone())
                .unwrap_or_default();
        }
        row[25] = money(totals.debit);
        row[26] = money(totals.credit);
        writer.write_record(row)?;
    }
    let mut grand_row = empty_record("grand_total", selection);
    grand_row[25] = money(grand.debit);
    grand_row[26] = money(grand.credit);
    writer.write_record(grand_row)?;
    writer.flush()?;
    Ok(())
}

fn empty_record(record_type: &str, selection: &Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.date_start.to_owned();
    row[3] = selection.date_end.to_owned();
    row[4] = selection.currency.to_owned();
    row[5] = selection.area_start.to_owned();
    row[6] = selection.area_end.to_owned();
    row[7] = selection.subtotal.to_owned();
    row[8] = selection.glosa.to_owned();
    row[28] = selection.annex_type.to_owned();
    row[29] = selection.account_start.to_owned();
    row[30] = selection.account_end.to_owned();
    row[31] = selection.exercise.to_owned();
    row
}

fn write_detail(
    writer: &mut csv::Writer<impl Write>,
    record_type: &str,
    selection: &Selection<'_>,
    key: &DocumentKey,
    area_name: &str,
    account_name: &str,
    annex_name: &str,
    date: &str,
    subjournal: &str,
    voucher: &str,
    principal_glosa: &str,
    movement_glosa: &str,
    debit: i128,
    credit: i128,
    open_balance: i128,
) -> Result<(), Box<dyn Error>> {
    let mut row = empty_record(record_type, selection);
    row[9] = key.area.clone();
    row[10] = area_name.to_owned();
    row[11] = key.account.clone();
    row[12] = account_name.to_owned();
    row[13] = key.annex_type.clone();
    row[14] = key.annex.clone();
    row[15] = annex_name.to_owned();
    row[16] = key.document_type.clone();
    row[17] = key.document_number.clone();
    row[18] = key.document_date.clone();
    row[19] = key.due_date.clone();
    row[20] = date.to_owned();
    row[21] = subjournal.to_owned();
    row[22] = voucher.to_owned();
    row[23] = principal_glosa.to_owned();
    row[24] = movement_glosa.to_owned();
    row[25] = money(debit);
    row[26] = money(credit);
    row[27] = money(open_balance);
    writer.write_record(row)?;
    Ok(())
}

fn signed_amounts(balance: i128) -> Result<(i128, i128), Box<dyn Error>> {
    if balance >= 0 {
        Ok((balance, 0))
    } else {
        Ok((
            0,
            balance
                .checked_neg()
                .ok_or("CTAREA07 opening balance overflow")?,
        ))
    }
}

fn add_subtotal(
    subtotals: &mut BTreeMap<(String, String, String, String), Totals>,
    subtotal: Subtotal,
    key: &DocumentKey,
    debit: i128,
    credit: i128,
) -> Result<(), Box<dyn Error>> {
    let (account, annex_type, annex) = match subtotal {
        Subtotal::AreaAccountAnnex => (
            key.account.clone(),
            key.annex_type.clone(),
            key.annex.clone(),
        ),
        Subtotal::AreaAccount => (key.account.clone(), String::new(), String::new()),
        Subtotal::AreaAnnex => (String::new(), key.annex_type.clone(), key.annex.clone()),
    };
    let group = subtotals
        .entry((key.area.clone(), account, annex_type, annex))
        .or_default();
    group.debit = group
        .debit
        .checked_add(debit)
        .ok_or("CTAREA07 subtotal debit overflow")?;
    group.credit = group
        .credit
        .checked_add(credit)
        .ok_or("CTAREA07 subtotal credit overflow")?;
    Ok(())
}
