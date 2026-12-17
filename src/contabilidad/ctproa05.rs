use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{
        anexos::{self, ReportIdentity},
        centros_costo, comprobantes, cpproa01, periodos, plan_de_cuentas,
    },
    vouchers::{column, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 18] = [
    "record_type",
    "parity",
    "project_type",
    "project",
    "project_name",
    "year_month",
    "cost_center_start",
    "cost_center_end",
    "currency",
    "partida_type",
    "partida",
    "partida_name",
    "annual_budget",
    "budget_month",
    "budget_to_date",
    "execution_month",
    "execution_to_date",
    "balance_to_date",
];

pub struct Selection<'a> {
    pub project_type: &'a str,
    pub project: &'a str,
    pub month: &'a str,
    pub cost_center_start: &'a str,
    pub cost_center_end: &'a str,
    pub currency: &'a str,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct PartidaKey {
    kind: String,
    code: String,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    annual_budget: i128,
    budget_month: i128,
    budget_to_date: i128,
    execution_month: i128,
    execution_to_date: i128,
}

impl Amounts {
    fn add_budget(
        &mut self,
        row: &cpproa01::ReportBudgetRow,
        selection: &Selection<'_>,
    ) -> Result<(), Box<dyn Error>> {
        let amount = if selection.currency == "MN" {
            row.amount_mn
        } else {
            row.amount_us
        };
        if row.year == "0000" {
            self.annual_budget = checked_add(self.annual_budget, amount, "annual budget")?;
        } else if row.year == selection.month[..4] && row.month.as_str() <= &selection.month[5..7] {
            self.budget_to_date = checked_add(self.budget_to_date, amount, "accumulated budget")?;
            if row.month == selection.month[5..7] {
                self.budget_month = checked_add(self.budget_month, amount, "monthly budget")?;
            }
        }
        Ok(())
    }

    fn add_execution(
        &mut self,
        date: &str,
        amount: i128,
        selection: &Selection<'_>,
    ) -> Result<(), Box<dyn Error>> {
        self.execution_to_date =
            checked_add(self.execution_to_date, amount, "accumulated execution")?;
        if date.get(..7) == Some(selection.month) {
            self.execution_month = checked_add(self.execution_month, amount, "monthly execution")?;
        }
        Ok(())
    }

    fn balance(&self) -> Result<i128, Box<dyn Error>> {
        self.budget_to_date
            .checked_sub(self.execution_to_date)
            .ok_or_else(|| "budget balance overflow".into())
    }

    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.annual_budget = checked_add(self.annual_budget, other.annual_budget, "annual budget")?;
        self.budget_month = checked_add(self.budget_month, other.budget_month, "monthly budget")?;
        self.budget_to_date = checked_add(
            self.budget_to_date,
            other.budget_to_date,
            "accumulated budget",
        )?;
        self.execution_month = checked_add(
            self.execution_month,
            other.execution_month,
            "monthly execution",
        )?;
        self.execution_to_date = checked_add(
            self.execution_to_date,
            other.execution_to_date,
            "accumulated execution",
        )?;
        Ok(())
    }
}

struct VoucherState {
    date: String,
    status: String,
}

pub fn emitir(
    periods_path: &Path,
    states_path: &Path,
    budget_path: &Path,
    journal_path: &Path,
    accounts_path: &Path,
    centers_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    periodos::validar_consolidado_mes(
        periods_path,
        periodos::MesContable::parse(selection.month)?,
    )?;

    let budget_rows =
        cpproa01::read_report_rows(&fs::read(budget_path)?, &fs::read(annexes_path)?)?;
    let account_data = fs::read(accounts_path)?;
    let center_data = fs::read(centers_path)?;
    let annex_data = fs::read(annexes_path)?;
    let journal_data = fs::read(journal_path)?;
    let identities = anexos::load_report_identities(&annex_data)?;
    let centers = centros_costo::load_centers(&center_data)?;
    let project = identity(&identities, selection.project_type, selection.project)?;
    validate_center_range(&centers, &selection)?;
    comprobantes::validate_account_types_with_references(
        &account_data,
        &journal_data,
        Some(&center_data),
        Some(&annex_data),
        None,
    )?;
    let accounts = plan_de_cuentas::load_account_settings(&account_data)?;
    let statuses = load_states(&fs::read(states_path)?)?;
    let cutoff = month_end(selection.month)?;
    comprobantes::relacion::validar_hasta(states_path, journal_path, &cutoff)?;

    let mut amounts = BTreeMap::<PartidaKey, Amounts>::new();
    for row in &budget_rows {
        if row.project_type == selection.project_type && row.project == selection.project {
            amounts
                .entry(PartidaKey {
                    kind: row.partida_type.clone(),
                    code: row.partida.clone(),
                })
                .or_default()
                .add_budget(row, &selection)?;
        }
    }
    add_execution(
        &journal_data,
        &accounts,
        &statuses,
        &identities,
        &centers,
        &selection,
        &mut amounts,
    )?;

    write_report(&mut out, project, &identities, &amounts, &selection)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.project_type.len() != 1
        || !selection
            .project_type
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric())
        || selection.project.trim().is_empty()
    {
        return Err("project type and code are required".into());
    }
    if !valid_month(selection.month) {
        return Err("report month must use YYYY-MM with month 01 through 12".into());
    }
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    for bound in [selection.cost_center_start, selection.cost_center_end] {
        if bound != "-" && bound.trim().is_empty() {
            return Err("cost-center bounds must be - or non-empty codes".into());
        }
    }
    if selection.cost_center_start != "-"
        && selection.cost_center_end != "-"
        && selection.cost_center_start > selection.cost_center_end
    {
        return Err("cost-center start must not be after its end".into());
    }
    Ok(())
}

fn validate_center_range(
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    for endpoint in [selection.cost_center_start, selection.cost_center_end] {
        if endpoint != "-" && !centers.contains_key(endpoint) {
            return Err(format!("unknown cost center {endpoint}").into());
        }
    }
    Ok(())
}

fn add_execution(
    journal: &[u8],
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    statuses: &HashMap<(String, String), VoucherState>,
    identities: &BTreeMap<(String, String), ReportIdentity>,
    centers: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    amounts: &mut BTreeMap<PartidaKey, Amounts>,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let annex = column(&headers, "annex")?;
    let reference_annex = column(&headers, "reference_annex")?;
    let center = column(&headers, "cost_center")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let posting_date = row[date].trim();
        if !comprobantes::valid_date(posting_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if posting_date.get(..4) != Some(&selection.month[..4])
            || posting_date
                .get(..7)
                .is_none_or(|period| period > selection.month)
            || row[currency].trim() != selection.currency
        {
            continue;
        }
        let account_code = row[account].trim();
        let settings = accounts.get(account_code).ok_or_else(|| {
            format!("journal row {row_number} uses unknown account {account_code}")
        })?;
        if settings.annex_type != selection.project_type
            || settings.reference_annex_type.is_empty()
            || row[annex].trim() != selection.project
        {
            continue;
        }
        let center_code = row[center].trim();
        if !in_range(
            center_code,
            selection.cost_center_start,
            selection.cost_center_end,
        ) {
            continue;
        }
        if !center_code.is_empty() && !centers.contains_key(center_code) {
            return Err(
                format!("journal row {row_number} uses unknown cost center {center_code}").into(),
            );
        }
        let state = statuses
            .get(&(
                row[subjournal].trim().to_owned(),
                row[voucher].trim().to_owned(),
            ))
            .ok_or_else(|| format!("journal row {row_number} has no voucher status"))?;
        if state.date != posting_date {
            return Err(
                format!("journal row {row_number} date differs from voucher status").into(),
            );
        }
        if state.status != "F" {
            continue;
        }
        let partida = row[reference_annex].trim();
        if partida.is_empty() {
            return Err(format!("journal row {row_number} has no project partida").into());
        }
        identity(identities, &settings.reference_annex_type, partida)
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
        let value = cents(row[amount].trim())
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("journal row {row_number} amount must not be negative").into());
        }
        let signed = match row[side].trim() {
            "D" | "+" => value,
            "H" | "-" => value.checked_neg().ok_or("execution amount overflow")?,
            _ => return Err(format!("journal row {row_number} side must be D or H").into()),
        };
        amounts
            .entry(PartidaKey {
                kind: settings.reference_annex_type.clone(),
                code: partida.to_owned(),
            })
            .or_default()
            .add_execution(posting_date, signed, selection)?;
    }
    Ok(())
}

fn load_states(data: &[u8]) -> Result<HashMap<(String, String), VoucherState>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let status = column(&headers, "status")?;
    let mut states = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len()
            || !comprobantes::valid_date(&row[date])
            || !matches!(row[status].as_ref(), "P" | "F")
        {
            return Err(format!("state row {row_number} is invalid").into());
        }
        let key = (
            row[subjournal].trim().to_owned(),
            row[voucher].trim().to_owned(),
        );
        if key.0.is_empty() || key.1.is_empty() {
            return Err(format!("state row {row_number} has no voucher key").into());
        }
        if states
            .insert(
                key.clone(),
                VoucherState {
                    date: row[date].to_owned(),
                    status: row[status].to_owned(),
                },
            )
            .is_some()
        {
            return Err(format!("duplicate voucher status {}/{}", key.0, key.1).into());
        }
    }
    Ok(states)
}

fn write_report<W: Write>(
    out: W,
    project: &ReportIdentity,
    identities: &BTreeMap<(String, String), ReportIdentity>,
    amounts: &BTreeMap<PartidaKey, Amounts>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    write_row(
        &mut writer,
        "criteria",
        None,
        "",
        project,
        &Amounts::default(),
        selection,
    )?;
    let mut total = Amounts::default();
    for (key, value) in amounts {
        total.add(*value)?;
        let partida = identity(identities, &key.kind, &key.code)?;
        write_row(
            &mut writer,
            "partida",
            Some(key),
            &partida.name,
            project,
            value,
            selection,
        )?;
    }
    if !amounts.is_empty() {
        write_row(
            &mut writer,
            "project_total",
            None,
            "",
            project,
            &total,
            selection,
        )?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    key: Option<&PartidaKey>,
    partida_name: &str,
    project: &ReportIdentity,
    amounts: &Amounts,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.project_type.to_owned();
    row[3] = selection.project.to_owned();
    row[4] = project.name.clone();
    row[5] = selection.month.to_owned();
    row[6] = selection.cost_center_start.to_owned();
    row[7] = selection.cost_center_end.to_owned();
    row[8] = selection.currency.to_owned();
    if let Some(key) = key {
        row[9] = key.kind.clone();
        row[10] = key.code.clone();
        row[11] = partida_name.to_owned();
    }
    if record_type != "criteria" {
        for (index, amount) in [
            amounts.annual_budget,
            amounts.budget_month,
            amounts.budget_to_date,
            amounts.execution_month,
            amounts.execution_to_date,
            amounts.balance()?,
        ]
        .into_iter()
        .enumerate()
        {
            row[12 + index] = money(amount);
        }
    }
    writer.write_record(row)?;
    Ok(())
}

fn identity<'a>(
    identities: &'a BTreeMap<(String, String), ReportIdentity>,
    kind: &str,
    code: &str,
) -> Result<&'a ReportIdentity, Box<dyn Error>> {
    identities
        .get(&(kind.to_owned(), code.to_owned()))
        .ok_or_else(|| format!("unknown annex {kind}/{code}").into())
}

fn in_range(code: &str, start: &str, end: &str) -> bool {
    (start == "-" || code >= start) && (end == "-" || code <= end)
}

fn checked_add(left: i128, right: i128, label: &str) -> Result<i128, Box<dyn Error>> {
    left.checked_add(right)
        .ok_or_else(|| format!("{label} overflow").into())
}

fn valid_month(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        && &bytes[..4] != b"0000"
        && &value[5..] >= "01"
        && &value[5..] <= "12"
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    if !valid_month(month) {
        return Err("month must use YYYY-MM".into());
    }
    let year = month[..4].parse::<u16>()?;
    let month_number = month[5..].parse::<u8>()?;
    let days = match month_number {
        2 if year % 400 == 0 || (year % 4 == 0 && year % 100 != 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Ok(format!("{month}-{days:02}"))
}
