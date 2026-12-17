use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, consolidacion, ctfluj01, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "month",
    "currency",
    "format",
    "basis",
    "company",
    "company_extended",
    "use_extended_company",
    "show_codes",
    "activity_code",
    "activity_name",
    "rubric_code",
    "rubric_name",
    "sign",
    "debit_total",
    "credit_total",
    "amount_status",
    "scope",
    "source",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub currency: &'a str,
    pub format: &'a str,
    pub basis: &'a str,
    pub company: &'a str,
    pub company_extended: &'a str,
    pub use_extended_company: &'a str,
    pub show_codes: &'a str,
}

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
            .ok_or("debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("credit total overflow")?;
        Ok(())
    }
}

struct Account {
    requires_area: bool,
    kind: String,
    balance_sheet_format: String,
    income_function_format: String,
}

#[derive(Clone, Copy, Default)]
struct SpecialAmounts {
    opening_cash: Amounts,
    inflation_result: Amounts,
}

pub fn emitir(
    states: &Path,
    journal: &Path,
    accounts: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    flow_path: &Path,
    activities_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let cutoff = month_end(selection.month)?;
    consolidacion::verificar_vouchers_hasta_fecha(
        states,
        journal,
        accounts,
        &cutoff,
        cost_centers,
        annexes,
        document_types,
    )?;

    let flow = ctfluj01::read_flow(&fs::read(flow_path)?)?;
    let activities = ctfluj01::read_activities(&fs::read(activities_path)?)?;
    let accounts = load_accounts(&fs::read(accounts)?)?;
    validate_flow(&flow, &activities)?;
    let journal = fs::read(journal)?;
    let amounts = accumulate(&journal, &flow, &accounts, selection)?;
    let special_amounts = accumulate_specials(&journal, &accounts, selection)?;
    write_report(
        out,
        &flow,
        &activities,
        &amounts,
        special_amounts,
        selection,
    )
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    month_end(selection.month)?;
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.format, "conasev" | "318") {
        return Err("format must be conasev or 318".into());
    }
    if !matches!(selection.basis, "acumulado" | "mes") {
        return Err("basis must be acumulado or mes".into());
    }
    if !matches!(selection.use_extended_company, "S" | "N")
        || !matches!(selection.show_codes, "S" | "N")
    {
        return Err("extended-company and rubric-code options must be S or N".into());
    }
    if selection.company.trim().is_empty() {
        return Err("company is required".into());
    }
    if selection.use_extended_company == "S" && selection.company_extended.trim().is_empty() {
        return Err("extended company name is required when selected".into());
    }
    Ok(())
}

fn month_end(month: &str) -> Result<String, Box<dyn Error>> {
    let bytes = month.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..].iter().all(u8::is_ascii_digit)
    {
        return Err("month must use YYYY-MM".into());
    }
    let year = month[..4].parse::<u32>()?;
    let number = month[5..].parse::<u8>()?;
    if year == 0 || !(1..=12).contains(&number) {
        return Err("month must use a nonzero year and month 01 through 12".into());
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let day = match number {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    Ok(format!("{month}-{day:02}"))
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let settings = plan_de_cuentas::load_account_settings(data)?;
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let balance_sheet_format = headers
        .iter()
        .position(|header| header == "balance_sheet_format");
    let income_function_format = headers
        .iter()
        .position(|header| header == "income_function_format");
    let mut accounts = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        let account_code = row[code].trim();
        let account_name = row[name].trim();
        if account_code.is_empty() || account_name.is_empty() {
            return Err(format!("row {row_number}: account code and name are required").into());
        }
        let account_settings = settings.get(account_code).ok_or_else(|| {
            format!("row {row_number}: missing settings for account {account_code}")
        })?;
        let account = Account {
            requires_area: account_settings.requires_area == "S",
            kind: account_settings.kind.code().to_owned(),
            balance_sheet_format: balance_sheet_format
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .trim()
                .to_owned(),
            income_function_format: income_function_format
                .and_then(|index| row.get(index))
                .unwrap_or_default()
                .trim()
                .to_owned(),
        };
        if accounts.insert(account_code.to_owned(), account).is_some() {
            return Err(format!("row {row_number}: duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn validate_flow(
    flow: &ctfluj01::Flow,
    activities: &BTreeMap<String, String>,
) -> Result<(), Box<dyn Error>> {
    for code in ["P", "V", "F"] {
        if !activities.contains_key(code) {
            return Err(format!("Table 27 cash-flow activity {code} is required").into());
        }
    }
    for rubric in flow.rubrics.values() {
        if !rubric.activity_code.is_empty() && !activities.contains_key(&rubric.activity_code) {
            return Err(format!(
                "rubric {} references unknown activity {}",
                rubric.code, rubric.activity_code
            )
            .into());
        }
        if rubric.code.ends_with("99") && rubric.code.len() <= 2 {
            return Err(format!(
                "total rubric {} needs a group prefix before 99",
                rubric.code
            )
            .into());
        }
    }
    for area in flow.areas.values() {
        if !flow.rubrics.contains_key(&area.rubric_code) {
            return Err(format!(
                "area {} references unknown rubric {}",
                area.area_code, area.rubric_code
            )
            .into());
        }
    }
    Ok(())
}

fn accumulate(
    journal: &[u8],
    flow: &ctfluj01::Flow,
    accounts: &HashMap<String, Account>,
    selection: Selection<'_>,
) -> Result<BTreeMap<String, Amounts>, Box<dyn Error>> {
    let selected_end = month_end(selection.month)?;
    let selected_start = if selection.basis == "mes" {
        format!("{}-01", selection.month)
    } else {
        format!("{}-01-01", &selection.month[..4])
    };
    let mut rubrics_by_area: HashMap<&str, Vec<&str>> = HashMap::new();
    for assignment in flow.areas.values() {
        rubrics_by_area
            .entry(&assignment.area_code)
            .or_default()
            .push(&assignment.rubric_code);
    }

    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let area = column(&headers, "area")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::<String, Amounts>::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column {
            if deleted(&row[deleted_column])? {
                continue;
            }
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid journal date").into());
        }
        if row_date < selected_start.as_str() || row_date > selected_end.as_str() {
            continue;
        }
        let row_currency = &row[currency];
        if !matches!(row_currency, "MN" | "US") {
            return Err(format!("row {row_number}: invalid currency {row_currency}").into());
        }
        if row_currency != selection.currency {
            continue;
        }
        let account_code = &row[account];
        let account_data = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !account_data.requires_area {
            continue;
        }
        let area_code = &row[area];
        let Some(rubric_codes) = rubrics_by_area.get(area_code) else {
            continue;
        };
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let amounts = match &row[side] {
            "D" | "+" => Amounts {
                debit: value,
                ..Amounts::default()
            },
            "H" | "-" => Amounts {
                credit: value,
                ..Amounts::default()
            },
            value => return Err(format!("row {row_number}: invalid side {value}").into()),
        };
        for code in rubric_codes {
            totals.entry((*code).to_owned()).or_default().add(amounts)?;
        }
    }
    Ok(totals)
}

fn accumulate_specials(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    selection: Selection<'_>,
) -> Result<SpecialAmounts, Box<dyn Error>> {
    let selected_end = month_end(selection.month)?;
    let selected_start = if selection.basis == "mes" {
        format!("{}-01", selection.month)
    } else {
        format!("{}-01-01", &selection.month[..4])
    };
    let opening_date = format!("{}-01-01", &selection.month[..4]);
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let account_column = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = SpecialAmounts::default();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        let row_date = &row[date];
        if !comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid journal date").into());
        }
        if row_date < opening_date.as_str()
            || row_date > selected_end.as_str()
            || &row[currency] != selection.currency
        {
            continue;
        }
        let account_code = &row[account_column];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        let value = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        if value < 0 {
            return Err(format!("row {row_number}: amount must not be negative").into());
        }
        let movement = match &row[side] {
            "D" | "+" => Amounts {
                debit: value,
                ..Amounts::default()
            },
            "H" | "-" => Amounts {
                credit: value,
                ..Amounts::default()
            },
            value => return Err(format!("row {row_number}: invalid side {value}").into()),
        };

        if row_date == opening_date
            && &row[subjournal] == "00"
            && account.balance_sheet_format == "1101"
        {
            totals.opening_cash.add(movement)?;
        }
        if row_date >= selected_start.as_str()
            && account.kind == "G"
            && account.income_function_format == "1625"
            && !(row_date == opening_date && &row[subjournal] == "00")
        {
            totals.inflation_result.add(movement)?;
        }
    }
    Ok(totals)
}

fn write_report(
    out: impl Write,
    flow: &ctfluj01::Flow,
    activities: &BTreeMap<String, String>,
    totals: &BTreeMap<String, Amounts>,
    special_amounts: SpecialAmounts,
    selection: Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record(criteria(selection))?;

    let mut activity_totals = BTreeMap::<String, Amounts>::new();
    for rubric in flow.rubrics.values() {
        if is_detail_rubric(&rubric.code) {
            activity_totals
                .entry(rubric.activity_code.clone())
                .or_default()
                .add(totals.get(&rubric.code).copied().unwrap_or_default())?;
        }
    }
    let mut activity_total = Amounts::default();
    for code in ["P", "V", "F"] {
        activity_total.add(activity_totals.get(code).copied().unwrap_or_default())?;
    }

    for rubric in flow.rubrics.values() {
        let activity_name = activities
            .get(&rubric.activity_code)
            .map(String::as_str)
            .unwrap_or("");
        let amount = totals.get(&rubric.code).copied().unwrap_or_default();
        let (record_type, amount, status, source) = if rubric.code == "2001" {
            (
                "special",
                activity_total,
                "gross_total",
                "gross debit and credit",
            )
        } else if rubric.code == "2101B" {
            (
                "special",
                special_amounts.opening_cash,
                "gross_movement",
                "opening subjournal 00; Table 10 format 1101",
            )
        } else if rubric.code == "2101G" {
            (
                "special",
                special_amounts.inflation_result,
                "gross_movement",
                "selected period; Table 11 function format 1625",
            )
        } else if rubric.code == "2201G" {
            (
                "special",
                Amounts::default(),
                "not_calculated",
                "recovered alias; mapping not verified",
            )
        } else if rubric.code.ends_with("00") {
            ("rubric", Amounts::default(), "title", "title")
        } else if rubric.code.ends_with("99") {
            let prefix = &rubric.code[..rubric.code.len() - 2];
            let mut total = Amounts::default();
            for (code, amounts) in totals {
                if code.starts_with(prefix) && is_detail_rubric(code) {
                    total.add(*amounts)?;
                }
            }
            (
                "group_total",
                total,
                "gross_total",
                "gross debit and credit",
            )
        } else {
            ("rubric", amount, "gross_movement", "gross debit and credit")
        };
        writer.write_record([
            record_type.to_owned(),
            selection.month.to_owned(),
            selection.currency.to_owned(),
            selection.format.to_owned(),
            selection.basis.to_owned(),
            selection.company.to_owned(),
            selection.company_extended.to_owned(),
            selection.use_extended_company.to_owned(),
            selection.show_codes.to_owned(),
            rubric.activity_code.clone(),
            activity_name.to_owned(),
            rubric.code.clone(),
            rubric.name.clone(),
            rubric.sign.clone(),
            if status == "not_calculated" || status == "title" {
                String::new()
            } else {
                money(amount.debit)
            },
            if status == "not_calculated" || status == "title" {
                String::new()
            } else {
                money(amount.credit)
            },
            status.to_owned(),
            "partial".to_owned(),
            source.to_owned(),
        ])?;
    }

    for (code, name) in activities {
        let amount = activity_totals.get(code).copied().unwrap_or_default();
        writer.write_record([
            "activity_total".to_owned(),
            selection.month.to_owned(),
            selection.currency.to_owned(),
            selection.format.to_owned(),
            selection.basis.to_owned(),
            selection.company.to_owned(),
            selection.company_extended.to_owned(),
            selection.use_extended_company.to_owned(),
            selection.show_codes.to_owned(),
            code.to_owned(),
            name.to_owned(),
            String::new(),
            String::new(),
            String::new(),
            money(amount.debit),
            money(amount.credit),
            "gross_total".to_owned(),
            "partial".to_owned(),
            "gross debit and credit".to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn is_detail_rubric(code: &str) -> bool {
    code != "2001"
        && !matches!(code, "2101B" | "2101G" | "2201G")
        && !code.ends_with("00")
        && !code.ends_with("99")
}

fn criteria(selection: Selection<'_>) -> [&str; 19] {
    [
        "criteria",
        selection.month,
        selection.currency,
        selection.format,
        selection.basis,
        selection.company,
        selection.company_extended,
        selection.use_extended_company,
        selection.show_codes,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
        "gross debit and credit",
    ]
}
