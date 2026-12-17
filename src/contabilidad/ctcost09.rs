use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, centros_costo},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Clone, Copy, Default)]
struct Amounts {
    debit: i128,
    credit: i128,
}

impl Amounts {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("cost debit overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("cost credit overflow")?;
        Ok(())
    }
}

struct Account {
    cost_format: String,
    requires_cost_center: bool,
}

pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub mode: &'a str,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    cost_centers: &Path,
    selection: Selection<'_>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_month(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.mode, "mensual" | "acumulado") {
        return Err("mode must be mensual or acumulado".into());
    }
    if selection.center_start > selection.center_end {
        return Err("cost center start must not be greater than end".into());
    }

    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    if !centers.contains_key(selection.center_start) || !centers.contains_key(selection.center_end)
    {
        return Err("cost center range endpoints must exist in the cost-center CSV".into());
    }
    let account_data = fs::read(accounts)?;
    let account_map = load_accounts(&account_data)?;
    let rubric_names = load_rubric_names(formats)?;

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.month,
        balance_comprobacion::Filters {
            currency: Some(selection.currency),
            ..balance_comprobacion::Filters::default()
        },
        Some(cost_centers),
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let selected_centers: BTreeMap<_, _> = centers
        .range(selection.center_start.to_owned()..=selection.center_end.to_owned())
        .map(|(code, name)| (code.clone(), name.clone()))
        .collect();
    let totals = accumulate(
        journal,
        selection.month,
        selection.currency,
        selection.mode,
        &selected_centers,
        &account_map,
    )?;
    write_workpaper(
        &mut out,
        selection,
        &selected_centers,
        &rubric_names,
        totals,
    )
}

fn validate_month(month: &str) -> Result<(), Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
        || !(1..=12).contains(&month[5..].parse::<u8>()?)
    {
        return Err("month must use YYYY-MM with month 01 through 12".into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let cost_format = column(&headers, "cost_format")?;
    let requires_cost_center = column(&headers, "requires_cost_center")?;
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let account = Account {
            cost_format: row[cost_format].trim().to_owned(),
            requires_cost_center: super::plan_de_cuentas::cost_center_enabled(
                &row[requires_cost_center],
                &account_code,
            )?,
        };
        if accounts.insert(account_code.clone(), account).is_some() {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn load_rubric_names(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let table = column(&headers, "table")?;
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if row[table].trim() != "12" {
            continue;
        }
        let rubric = row[code].trim().to_owned();
        if rubric.is_empty() {
            return Err("Table 12 cost-format code is required".into());
        }
        if names
            .insert(rubric.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(format!("duplicate Table 12 cost format {rubric}").into());
        }
    }
    Ok(names)
}

fn accumulate(
    journal: &Path,
    month: &str,
    currency: &str,
    mode: &str,
    centers: &BTreeMap<String, String>,
    accounts: &HashMap<String, Account>,
) -> Result<BTreeMap<(String, String), Amounts>, Box<dyn Error>> {
    let year_start = format!("{}-01", &month[..4]);
    let data = fs::read(journal)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let source_currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let center = column(&headers, "cost_center")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<(String, String), Amounts>::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_month = row[date]
            .get(..7)
            .ok_or_else(|| format!("journal row {row_number} has an invalid date"))?;
        if row_month < year_start.as_str()
            || row_month > month
            || (mode == "mensual" && row_month != month)
            || row.get(source_currency) != Some(currency)
        {
            continue;
        }
        let center_code = &row[center];
        if center_code.is_empty() || !centers.contains_key(center_code) {
            continue;
        }
        let account_code = &row[account];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("journal row {}: unknown account {account_code}", index + 2))?;
        if !account.requires_cost_center || account.cost_format.is_empty() {
            continue;
        }
        let total = totals
            .entry((center_code.to_owned(), account.cost_format.clone()))
            .or_default();
        let value =
            cents(&row[amount]).map_err(|error| format!("journal row {}: {error}", index + 2))?;
        let side_total = match &row[side] {
            "D" | "+" => &mut total.debit,
            "H" | "-" => &mut total.credit,
            _ => {
                return Err(format!("journal row {}: invalid debit/credit side", index + 2).into());
            }
        };
        *side_total = side_total.checked_add(value).ok_or("cost total overflow")?;
    }
    Ok(totals)
}

fn write_workpaper(
    out: &mut impl Write,
    selection: Selection<'_>,
    centers: &BTreeMap<String, String>,
    rubric_names: &BTreeMap<String, String>,
    totals: BTreeMap<(String, String), Amounts>,
) -> Result<(), Box<dyn Error>> {
    let mut rubrics = BTreeMap::new();
    for (_, rubric) in totals.keys() {
        if rubrics.contains_key(rubric) {
            continue;
        }
        let name = rubric_names
            .get(rubric)
            .filter(|name| !name.is_empty())
            .ok_or_else(|| format!("cost format {rubric} has no Table 12 name"))?;
        rubrics.insert(rubric.clone(), name.clone());
    }
    let mut headers = vec![
        "record_type".to_owned(),
        "month".to_owned(),
        "currency".to_owned(),
        "mode".to_owned(),
        "center_start".to_owned(),
        "center_end".to_owned(),
        "cost_center".to_owned(),
        "cost_center_name".to_owned(),
        "scope".to_owned(),
    ];
    for (code, name) in &rubrics {
        headers.push(format!("{code} {name} Debe"));
        headers.push(format!("{code} {name} Haber"));
    }
    let mut totals_by_center = BTreeMap::<String, BTreeMap<String, Amounts>>::new();
    let mut grand_total = BTreeMap::<String, Amounts>::new();
    for ((center, rubric), amounts) in totals {
        totals_by_center
            .entry(center)
            .or_default()
            .insert(rubric.clone(), amounts);
        grand_total.entry(rubric).or_default().add(amounts)?;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = selection.month.to_owned();
    criteria[2] = selection.currency.to_owned();
    criteria[3] = selection.mode.to_owned();
    criteria[4] = selection.center_start.to_owned();
    criteria[5] = selection.center_end.to_owned();
    criteria[8] = "partial".to_owned();
    writer.write_record(criteria)?;
    for (center, rubric_totals) in &totals_by_center {
        let mut row = vec![
            "center".to_owned(),
            selection.month.to_owned(),
            selection.currency.to_owned(),
            selection.mode.to_owned(),
            selection.center_start.to_owned(),
            selection.center_end.to_owned(),
            center.clone(),
            centers.get(center).cloned().unwrap_or_default(),
            "partial".to_owned(),
        ];
        append_amounts(&mut row, &rubrics, rubric_totals);
        writer.write_record(row)?;
    }
    let mut total_row = vec![
        "grand_total".to_owned(),
        selection.month.to_owned(),
        selection.currency.to_owned(),
        selection.mode.to_owned(),
        selection.center_start.to_owned(),
        selection.center_end.to_owned(),
        String::new(),
        "TOTAL GENERAL".to_owned(),
        "partial".to_owned(),
    ];
    append_amounts(&mut total_row, &rubrics, &grand_total);
    writer.write_record(total_row)?;
    writer.flush()?;
    Ok(())
}

fn append_amounts(
    row: &mut Vec<String>,
    rubrics: &BTreeMap<String, String>,
    totals: &BTreeMap<String, Amounts>,
) {
    for code in rubrics.keys() {
        let amounts = totals.get(code).copied().unwrap_or_default();
        row.push(money(amounts.debit));
        row.push(money(amounts.credit));
    }
}
