use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        anexos, centros_costo, comprobantes, plan_de_cuentas, subdiarios, tipos_documento,
    },
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 34] = [
    "record_type",
    "parity",
    "period_start",
    "period_end",
    "account_start",
    "account_end",
    "glosa",
    "account",
    "account_name",
    "cost_center",
    "cost_center_name",
    "date",
    "subjournal",
    "subjournal_name",
    "voucher",
    "currency",
    "exchange_rate",
    "memo",
    "annex_type",
    "annex",
    "annex_name",
    "annex_ruc",
    "document_type",
    "document_type_name",
    "document_number",
    "document_date",
    "due_date",
    "mn_debit",
    "mn_credit",
    "mn_balance",
    "us_debit",
    "us_credit",
    "us_balance",
    "source_row",
];

#[derive(Clone, Copy)]
struct Period {
    year: u32,
    month: u32,
}

struct State {
    date: String,
    status: String,
    hash: String,
    description: String,
}

struct Catalogs<'a> {
    account_names: &'a HashMap<String, String>,
    centers: &'a BTreeMap<String, String>,
    subjournal_names: &'a BTreeMap<String, String>,
    annex_names: Option<&'a BTreeMap<(String, String), anexos::ReportIdentity>>,
    document_names: Option<&'a BTreeMap<String, String>>,
}

#[derive(Clone, Copy)]
struct Selection<'a> {
    start: Period,
    end: Period,
    account_start: &'a str,
    account_end: &'a str,
    glosa: &'a str,
}

struct Movement {
    source_row: usize,
    account: String,
    account_name: String,
    cost_center: String,
    cost_center_name: String,
    date: String,
    subjournal: String,
    subjournal_name: String,
    voucher: String,
    currency: String,
    exchange_rate: String,
    memo: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    annex_ruc: String,
    document_type: String,
    document_type_name: String,
    document_number: String,
    document_date: String,
    due_date: String,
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
            .and_then(|value| value.checked_sub(credit))
            .ok_or("running balance overflow")?;
        Ok(())
    }
}

impl Totals {
    fn add_movement(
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

    fn add_totals(&mut self, totals: Self) -> Result<(), Box<dyn Error>> {
        self.mn.add(totals.mn.debit, totals.mn.credit)?;
        self.us.add(totals.us.debit, totals.us.credit)
    }
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    states: &Path,
    cost_centers: &Path,
    subjournals: &Path,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    balance_accumulators: Option<&Path>,
    period_start: &str,
    period_end: &str,
    account_start: &str,
    account_end: &str,
    glosa: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let start = parse_period(period_start)?;
    let end = parse_period(period_end)?;
    if start.year != end.year || start.month > end.month {
        return Err("period range must be ordered within one accounting year".into());
    }
    if account_start.is_empty() || account_end.is_empty() || account_start > account_end {
        return Err("account range must be non-empty and ordered".into());
    }
    if !account_start.bytes().all(|byte| byte.is_ascii_digit())
        || !account_end.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("account range must be numeric".into());
    }
    if !matches!(glosa, "principal" | "movimientos") {
        return Err("glosa must be principal or movimientos".into());
    }
    if balance_accumulators.is_some() && start.month == 1 {
        return Err("CTBALH accumulators apply only when the range starts after January".into());
    }

    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let state_data = fs::read(states)?;
    let center_data = fs::read(cost_centers)?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let selection = Selection {
        start,
        end,
        account_start,
        account_end,
        glosa,
    };
    let opening_balances = balance_accumulators
        .map(fs::read)
        .transpose()?
        .map(|data| load_opening_balances(&data, selection, &account_names))
        .transpose()?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    for code in [account_start, account_end] {
        let account = account_settings
            .get(code)
            .ok_or_else(|| format!("unknown account {code}"))?;
        if account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X {
            return Err(format!("title account {code} cannot be selected").into());
        }
    }
    let centers = centros_costo::load_centers(&center_data)?;
    let subjournal_names = subdiarios::load_names(subjournals)?;
    let annex_names = annex_data
        .as_deref()
        .map(anexos::load_report_identities)
        .transpose()?;
    let document_names = document_types
        .map(|path| tipos_documento::load_names(path, "06"))
        .transpose()?;
    let states = load_states(&state_data)?;
    let catalogs = Catalogs {
        account_names: &account_names,
        centers: &centers,
        subjournal_names: &subjournal_names,
        annex_names: annex_names.as_ref(),
        document_names: document_names.as_ref(),
    };
    let mut movements = select_movements(
        &journal_data,
        &states,
        &catalogs,
        selection,
        opening_balances.is_some(),
    )?;
    movements.sort_by(|left, right| {
        (
            &left.account,
            &left.date,
            &left.subjournal,
            &left.voucher,
            left.source_row,
        )
            .cmp(&(
                &right.account,
                &right.date,
                &right.subjournal,
                &right.voucher,
                right.source_row,
            ))
    });
    write_workpaper(
        &movements,
        selection,
        opening_balances.as_ref(),
        &account_names,
        out,
    )
}

fn parse_period(value: &str) -> Result<Period, Box<dyn Error>> {
    if value.len() != 7
        || value.as_bytes()[4] != b'-'
        || !value
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
    {
        return Err("period must be YYYY-MM".into());
    }
    let year = value[..4].parse::<u32>()?;
    let month = value[5..].parse::<u32>()?;
    if year == 0 || !(1..=12).contains(&month) {
        return Err("period must be a valid YYYY-MM".into());
    }
    Ok(Period { year, month })
}

fn load_states(data: &[u8]) -> Result<BTreeMap<(String, String), State>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let date = column(&headers, "date")?;
    let status = column(&headers, "status")?;
    let hash = column(&headers, "finalized_hash")?;
    let description = headers.iter().position(|header| header == "description");
    let mut states = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len()
            || row[subjournal].is_empty()
            || row[voucher].is_empty()
            || !comprobantes::valid_date(&row[date])
            || !matches!(&row[status], "P" | "F")
            || (&row[status] == "P" && !row[hash].is_empty())
            || (&row[status] == "F" && row[hash].is_empty())
        {
            return Err(format!("states row {row_number} is invalid").into());
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        let state = State {
            date: row[date].to_owned(),
            status: row[status].to_owned(),
            hash: row[hash].to_owned(),
            description: description
                .map(|column| row[column].to_owned())
                .unwrap_or_default(),
        };
        if states.insert(key.clone(), state).is_some() {
            return Err(format!("duplicate voucher status {}/{}", key.0, key.1).into());
        }
    }
    Ok(states)
}

fn select_movements(
    data: &[u8],
    states: &BTreeMap<(String, String), State>,
    catalogs: &Catalogs<'_>,
    selection: Selection<'_>,
    use_balance_accumulators: bool,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let memo = optional_column(&headers, "memo")?;
    let cost_center = optional_column(&headers, "cost_center")?;
    let exchange_rate = optional_column(&headers, "exchange_rate")?;
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let due_date = optional_column(&headers, "due_date")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut vouchers = BTreeMap::<(String, String), Vec<(usize, csv::StringRecord)>>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(column) = deleted_column
            && vouchers::deleted(&row[column])
                .map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let row_year = row[date][..4].parse::<u32>()?;
        if row_year != selection.start.year {
            return Err(
                "CTMAYO40 journal must contain one accounting year matching the selected period"
                    .into(),
            );
        }
        let key = (row[subjournal].to_owned(), row[voucher].to_owned());
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("journal row {row_number} has no voucher key").into());
        }
        vouchers.entry(key).or_default().push((row_number, row));
    }

    let mut movements = Vec::new();
    for (key, rows) in vouchers {
        if !rows.iter().any(|(_, row)| {
            selected_row(
                row,
                date,
                subjournal,
                account,
                selection,
                use_balance_accumulators,
            )
        }) {
            continue;
        }
        let state = states
            .get(&key)
            .ok_or_else(|| format!("missing status for voucher {}/{}", key.0, key.1))?;
        if rows.iter().any(|(_, row)| row[date] != state.date) {
            return Err(format!("voucher {}/{} date differs from its status", key.0, key.1).into());
        }
        if state.status != "F" {
            continue;
        }
        let detail_rows: Vec<_> = rows.iter().map(|(_, row)| row.clone()).collect();
        comprobantes::validar_comprobante_finalizado(&headers, &detail_rows, &state.hash)
            .map_err(|error| format!("voucher {}/{}: {error}", key.0, key.1))?;

        for (row_number, row) in rows {
            let code = row[account].trim();
            if code < selection.account_start || code > selection.account_end {
                continue;
            }
            let account_name = catalogs
                .account_names
                .get(code)
                .ok_or_else(|| format!("journal row {row_number}: unknown account {code}"))?;
            let center_code = cost_center.map(|column| row[column].trim()).unwrap_or("");
            let center_name = if center_code.is_empty() {
                ""
            } else {
                catalogs.centers.get(center_code).ok_or_else(|| {
                    format!("journal row {row_number}: unknown cost center {center_code}")
                })?
            };
            let unit = row[currency].trim();
            if !matches!(unit, "MN" | "US") {
                return Err(format!("journal row {row_number}: currency must be MN or US").into());
            }
            let value = cents(&row[amount])
                .map_err(|error| format!("journal row {row_number}: {error}"))?;
            let (debit, credit) = match &row[side] {
                "D" | "+" => (value, 0),
                "H" | "-" => (0, value),
                _ => return Err(format!("journal row {row_number}: invalid side").into()),
            };
            let annex_kind = value_at(&row, annex_type).trim();
            let annex_code = value_at(&row, annex).trim();
            let identity = catalogs
                .annex_names
                .and_then(|catalog| catalog.get(&(annex_kind.to_owned(), annex_code.to_owned())));
            let doc_code = value_at(&row, document_type).trim();
            let month = row[date][5..7].parse::<u32>()?;
            if !selected_month_or_opening(
                month,
                row[subjournal].trim(),
                selection,
                use_balance_accumulators,
            ) {
                continue;
            }
            let description = match selection.glosa {
                "principal" => state.description.clone(),
                "movimientos" => value_at(&row, memo).to_owned(),
                _ => unreachable!(),
            };
            movements.push(Movement {
                source_row: row_number,
                account: code.to_owned(),
                account_name: account_name.clone(),
                cost_center: center_code.to_owned(),
                cost_center_name: center_name.to_owned(),
                date: row[date].to_owned(),
                subjournal: row[subjournal].trim().to_owned(),
                subjournal_name: catalogs
                    .subjournal_names
                    .get(row[subjournal].trim())
                    .cloned()
                    .unwrap_or_default(),
                voucher: row[voucher].trim().to_owned(),
                currency: unit.to_owned(),
                exchange_rate: value_at(&row, exchange_rate).to_owned(),
                memo: description,
                annex_type: annex_kind.to_owned(),
                annex: annex_code.to_owned(),
                annex_name: identity.map(|value| value.name.clone()).unwrap_or_default(),
                annex_ruc: identity.map(|value| value.ruc.clone()).unwrap_or_default(),
                document_type: doc_code.to_owned(),
                document_type_name: catalogs
                    .document_names
                    .and_then(|catalog| catalog.get(doc_code))
                    .cloned()
                    .unwrap_or_default(),
                document_number: value_at(&row, document_number).to_owned(),
                document_date: value_at(&row, document_date).to_owned(),
                due_date: value_at(&row, due_date).to_owned(),
                debit,
                credit,
            });
        }
    }
    Ok(movements)
}

fn selected_row(
    row: &csv::StringRecord,
    date: usize,
    subjournal: usize,
    account: usize,
    selection: Selection<'_>,
    use_balance_accumulators: bool,
) -> bool {
    let account_code = row[account].trim();
    if account_code < selection.account_start || account_code > selection.account_end {
        return false;
    }
    let Ok(month) = row[date][5..7].parse::<u32>() else {
        return false;
    };
    selected_month_or_opening(
        month,
        row[subjournal].trim(),
        selection,
        use_balance_accumulators,
    )
}

fn selected_month_or_opening(
    month: u32,
    subjournal: &str,
    selection: Selection<'_>,
    use_balance_accumulators: bool,
) -> bool {
    let in_period = month >= selection.start.month && month <= selection.end.month;
    let is_opening = if use_balance_accumulators {
        selection.start.month > 1 && month == 1 && matches!(subjournal, "00" | "0000")
    } else {
        selection.start.month > 1 && month < selection.start.month
    };
    (in_period || is_opening) && !(in_period && selection.start.month > 1 && subjournal == "00")
}

fn load_opening_balances(
    data: &[u8],
    selection: Selection<'_>,
    account_names: &HashMap<String, String>,
) -> Result<BTreeMap<String, Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "BCUENTA")?;
    let period = column(&headers, "BFECPRO2")?;
    let mn_debit = column(&headers, "BMNDEBE")?;
    let mn_credit = column(&headers, "BMNHABER")?;
    let us_debit = column(&headers, "BUSDEBE")?;
    let us_credit = column(&headers, "BUSHABER")?;
    let cutoff = format!(
        "{:04}{:02}",
        selection.start.year,
        selection.start.month - 1
    );
    let mut totals = BTreeMap::<String, Totals>::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTBALH row {row_number} has the wrong number of fields").into());
        }
        let account_code = row[account].trim();
        if account_code < selection.account_start || account_code > selection.account_end {
            continue;
        }
        let period_value = row[period].trim();
        if period_value.len() != 6 || !period_value.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("CTBALH row {row_number} has invalid BFECPRO2").into());
        }
        let month = period_value[4..6]
            .parse::<u32>()
            .map_err(|_| format!("CTBALH row {row_number} has invalid BFECPRO2"))?;
        if !(1..=12).contains(&month) {
            return Err(format!("CTBALH row {row_number} has invalid BFECPRO2").into());
        }
        if period_value > cutoff.as_str() {
            continue;
        }
        let mn_debit =
            cents(&row[mn_debit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let mn_credit =
            cents(&row[mn_credit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let us_debit =
            cents(&row[us_debit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        let us_credit =
            cents(&row[us_credit]).map_err(|error| format!("CTBALH row {row_number}: {error}"))?;
        if !account_names.contains_key(account_code) {
            continue;
        }
        let account_totals = totals.entry(account_code.to_owned()).or_default();
        account_totals.mn.add(mn_debit, mn_credit)?;
        account_totals.us.add(us_debit, us_credit)?;
    }
    Ok(totals)
}

fn write_workpaper(
    movements: &[Movement],
    selection: Selection<'_>,
    opening_balances: Option<&BTreeMap<String, Totals>>,
    account_names: &HashMap<String, String>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = format!("{:04}-{:02}", selection.start.year, selection.start.month);
    criteria[3] = format!("{:04}-{:02}", selection.end.year, selection.end.month);
    criteria[4] = selection.account_start.to_owned();
    criteria[5] = selection.account_end.to_owned();
    criteria[6] = selection.glosa.to_owned();
    writer.write_record(criteria)?;

    let start_key = format!("{:04}-{:02}", selection.start.year, selection.start.month);
    let mut grouped = BTreeMap::<String, Vec<&Movement>>::new();
    for movement in movements {
        if opening_balances.is_some() && &movement.date[..7] < start_key.as_str() {
            continue;
        }
        grouped
            .entry(movement.account.clone())
            .or_default()
            .push(movement);
    }
    let mut opening_vouchers = BTreeMap::<String, Totals>::new();
    if opening_balances.is_some() {
        for movement in movements
            .iter()
            .filter(|movement| &movement.date[..7] < start_key.as_str())
        {
            let totals = opening_vouchers
                .entry(movement.account.clone())
                .or_default();
            totals.add_movement(&movement.currency, movement.debit, movement.credit)?;
        }
        if let Some(opening_balances) = opening_balances {
            for account in opening_balances.keys() {
                grouped.entry(account.clone()).or_default();
            }
        }
    }
    let mut general = Totals::default();
    for (account, account_movements) in grouped {
        let account_name = account_movements
            .first()
            .map(|movement| movement.account_name.clone())
            .or_else(|| account_names.get(&account).cloned())
            .ok_or_else(|| format!("unknown account {account}"))?;
        if account_movements
            .iter()
            .any(|movement| movement.account_name != account_name)
        {
            return Err(format!("account {account} has conflicting names").into());
        }
        let mut opening = opening_balances
            .and_then(|balances| balances.get(&account).copied())
            .unwrap_or_default();
        let mut has_opening =
            opening_balances.is_some_and(|balances| balances.contains_key(&account));
        if has_opening {
            if let Some(initial) = opening_vouchers.get(&account) {
                opening.add_totals(*initial)?;
            }
        } else if opening_balances.is_none() {
            for movement in account_movements
                .iter()
                .filter(|movement| &movement.date[..7] < start_key.as_str())
            {
                opening.add_movement(&movement.currency, movement.debit, movement.credit)?;
                has_opening = true;
            }
        }
        let mut totals = opening;
        let mut balances = BTreeMap::from([
            ("MN".to_owned(), opening.mn.balance),
            ("US".to_owned(), opening.us.balance),
        ]);
        if has_opening {
            let memo = if opening_balances.is_some() {
                "Saldo inicial de CTBALH y subdiario 00"
            } else {
                "Saldo inicial derivado de movimientos finalizados del ejercicio"
            };
            let mut row = summary_row(
                "opening_balance",
                &account,
                &account_name,
                memo,
                selection,
                opening,
            );
            if opening_balances.is_some() {
                row[11] = format!(
                    "{:04}-{:02}-01",
                    selection.start.year, selection.start.month
                );
                row[33] = "CTBALH+CTCOMD".to_owned();
            }
            writer.write_record(row)?;
        }
        for movement in account_movements
            .iter()
            .filter(|movement| &movement.date[..7] >= start_key.as_str())
        {
            let balance = balances.entry(movement.currency.clone()).or_default();
            *balance = balance
                .checked_add(movement.debit)
                .and_then(|value| value.checked_sub(movement.credit))
                .ok_or("running balance overflow")?;
            totals.add_movement(&movement.currency, movement.debit, movement.credit)?;
            let mut row = movement_row(movement, selection);
            row[27] = if movement.currency == "MN" {
                money(movement.debit)
            } else {
                money(0)
            };
            row[28] = if movement.currency == "MN" {
                money(movement.credit)
            } else {
                money(0)
            };
            row[29] = money(balances.get("MN").copied().unwrap_or_default());
            row[30] = if movement.currency == "US" {
                money(movement.debit)
            } else {
                money(0)
            };
            row[31] = if movement.currency == "US" {
                money(movement.credit)
            } else {
                money(0)
            };
            row[32] = money(balances.get("US").copied().unwrap_or_default());
            writer.write_record(row)?;
        }
        general.add_totals(totals)?;
        writer.write_record(summary_row(
            "account_total",
            &account,
            &account_name,
            "",
            selection,
            totals,
        ))?;
    }
    writer.write_record(summary_row(
        "general_total",
        "",
        "TOTAL GENERAL",
        "",
        selection,
        general,
    ))?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn summary_row(
    record_type: &str,
    account: &str,
    account_name: &str,
    memo: &str,
    selection: Selection<'_>,
    totals: Totals,
) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = format!("{:04}-{:02}", selection.start.year, selection.start.month);
    row[3] = format!("{:04}-{:02}", selection.end.year, selection.end.month);
    row[4] = selection.account_start.to_owned();
    row[5] = selection.account_end.to_owned();
    row[6] = selection.glosa.to_owned();
    row[7] = account.to_owned();
    row[8] = account_name.to_owned();
    row[17] = memo.to_owned();
    row[27] = money(totals.mn.debit);
    row[28] = money(totals.mn.credit);
    row[29] = money(totals.mn.balance);
    row[30] = money(totals.us.debit);
    row[31] = money(totals.us.credit);
    row[32] = money(totals.us.balance);
    row
}

fn movement_row(movement: &Movement, selection: Selection<'_>) -> Vec<String> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "movement".to_owned();
    row[1] = "partial".to_owned();
    row[2] = format!("{:04}-{:02}", selection.start.year, selection.start.month);
    row[3] = format!("{:04}-{:02}", selection.end.year, selection.end.month);
    row[4] = selection.account_start.to_owned();
    row[5] = selection.account_end.to_owned();
    row[6] = selection.glosa.to_owned();
    row[7] = movement.account.clone();
    row[8] = movement.account_name.clone();
    row[9] = movement.cost_center.clone();
    row[10] = movement.cost_center_name.clone();
    row[11] = movement.date.clone();
    row[12] = movement.subjournal.clone();
    row[13] = movement.subjournal_name.clone();
    row[14] = movement.voucher.clone();
    row[15] = movement.currency.clone();
    row[16] = movement.exchange_rate.clone();
    row[17] = movement.memo.clone();
    row[18] = movement.annex_type.clone();
    row[19] = movement.annex.clone();
    row[20] = movement.annex_name.clone();
    row[21] = movement.annex_ruc.clone();
    row[22] = movement.document_type.clone();
    row[23] = movement.document_type_name.clone();
    row[24] = movement.document_number.clone();
    row[25] = movement.document_date.clone();
    row[26] = movement.due_date.clone();
    row[33] = movement.source_row.to_string();
    row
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
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(column)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
