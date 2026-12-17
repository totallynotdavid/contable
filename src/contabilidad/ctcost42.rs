use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{areas, centros_costo, plan_de_cuentas},
    vouchers::{self, column},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 17] = [
    "record_type",
    "cost_center",
    "cost_center_name",
    "area",
    "area_name",
    "amount_us",
    "amount_mn",
    "scope",
    "filter_date_start",
    "filter_date_end",
    "filter_center_start",
    "filter_center_end",
    "filter_area_start",
    "filter_area_end",
    "filter_change_sign",
    "filter_page_break",
    "filter_spacing",
];

pub struct Selection<'a> {
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub center_start: &'a str,
    pub center_end: &'a str,
    pub area_start: &'a str,
    pub area_end: &'a str,
    pub change_sign: &'a str,
    pub page_break: &'a str,
    pub spacing: &'a str,
}

#[derive(Clone, Copy, Default)]
struct Amounts {
    us: i128,
    mn: i128,
}

impl Amounts {
    fn add(&mut self, currency: &str, value: i128) -> Result<(), Box<dyn Error>> {
        let total = match currency {
            "US" => &mut self.us,
            "MN" => &mut self.mn,
            _ => return Err(format!("unsupported currency {currency}").into()),
        };
        *total = total.checked_add(value).ok_or("cost area total overflow")?;
        Ok(())
    }
}

struct Account {
    requires_cost_center: bool,
    requires_area: bool,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    cost_centers: &Path,
    area_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(&selection)?;
    let centers = centros_costo::load_centers(&fs::read(cost_centers)?)?;
    let areas = areas::load(&fs::read(area_path)?)?;
    validate_endpoints(
        &centers,
        selection.center_start,
        selection.center_end,
        "cost center",
    )?;
    validate_endpoints(&areas, selection.area_start, selection.area_end, "area")?;
    let accounts = load_accounts(&fs::read(accounts)?)?;
    let totals = collect_totals(&fs::read(journal)?, &accounts, &centers, &areas, &selection)?;
    write_workpaper(&totals, &centers, &areas, &selection, out)
}

fn validate_selection(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !crate::contabilidad::comprobantes::valid_date(selection.date_start)
        || !crate::contabilidad::comprobantes::valid_date(selection.date_end)
    {
        return Err("date range must use valid YYYY-MM-DD dates".into());
    }
    if selection.date_start > selection.date_end {
        return Err("date start must not be greater than date end".into());
    }
    if selection.center_start > selection.center_end || selection.area_start > selection.area_end {
        return Err("range start must not be greater than range end".into());
    }
    if !matches!(selection.change_sign, "S" | "N") {
        return Err("change sign must be S or N".into());
    }
    if !matches!(selection.page_break, "S" | "N") {
        return Err("page break must be S or N".into());
    }
    let spacing = selection
        .spacing
        .parse::<u8>()
        .map_err(|_| "spacing must be an integer from 0 through 9")?;
    if spacing > 9 {
        return Err("spacing must be an integer from 0 through 9".into());
    }
    Ok(())
}

fn validate_endpoints(
    entries: &BTreeMap<String, String>,
    start: &str,
    end: &str,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    if !entries.contains_key(start) || !entries.contains_key(end) {
        return Err(format!("{label} range endpoints must exist in its CSV").into());
    }
    Ok(())
}

fn load_accounts(data: &[u8]) -> Result<HashMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let code = column(&headers, "code")?;
    let cost_center = column(&headers, "requires_cost_center")?;
    let area = headers.iter().position(|header| header == "requires_area");
    let mut accounts = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if let Some(deleted_column) = deleted_column
            && crate::vouchers::deleted(&row[deleted_column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
        {
            continue;
        }
        let account_code = row[code].to_owned();
        let requires_cost_center =
            plan_de_cuentas::cost_center_enabled(&row[cost_center], &account_code)?;
        let requires_area = match area.map(|index| row[index].trim()).unwrap_or_default() {
            "" | "N" => false,
            "S" => true,
            _ => {
                return Err(format!(
                    "row {}: invalid area setting for account {account_code}",
                    index + 2
                )
                .into());
            }
        };
        if accounts
            .insert(
                account_code.clone(),
                Account {
                    requires_cost_center,
                    requires_area,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {account_code}").into());
        }
    }
    Ok(accounts)
}

fn collect_totals(
    journal: &[u8],
    accounts: &HashMap<String, Account>,
    centers: &BTreeMap<String, String>,
    areas: &BTreeMap<String, String>,
    selection: &Selection<'_>,
) -> Result<BTreeMap<(String, String), Amounts>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let center = column(&headers, "cost_center")?;
    let area = column(&headers, "area")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals = BTreeMap::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if vouchers::journal_row_is_deleted(&row, deleted_column, row_number)? {
            continue;
        }
        let row_date = &row[date];
        if row_date < selection.date_start || row_date > selection.date_end {
            continue;
        }
        if !crate::contabilidad::comprobantes::valid_date(row_date) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let center_code = &row[center];
        if center_code < selection.center_start || center_code > selection.center_end {
            continue;
        }
        let Some(_) = centers.get(center_code) else {
            return Err(format!("row {row_number}: unknown cost center {center_code}").into());
        };
        let area_code = &row[area];
        if area_code < selection.area_start || area_code > selection.area_end {
            continue;
        }
        let Some(_) = areas.get(area_code) else {
            return Err(format!("row {row_number}: unknown area {area_code}").into());
        };
        let account_code = &row[account];
        let account = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if !account.requires_cost_center || !account.requires_area {
            continue;
        }

        let mut value =
            cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        value = match (&row[currency][..], &row[side][..]) {
            ("US" | "MN", "D" | "+") => value,
            ("US" | "MN", "H" | "-") => value.checked_neg().ok_or("cost area amount overflow")?,
            (currency, _) if currency != "US" && currency != "MN" => {
                return Err(format!("row {row_number}: unsupported currency {currency}").into());
            }
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        if selection.change_sign == "S" {
            value = value.checked_neg().ok_or("cost area amount overflow")?;
        }
        totals
            .entry((center_code.to_owned(), area_code.to_owned()))
            .or_insert_with(Amounts::default)
            .add(&row[currency], value)?;
    }
    Ok(totals)
}

fn write_workpaper(
    totals: &BTreeMap<(String, String), Amounts>,
    centers: &BTreeMap<String, String>,
    areas: &BTreeMap<String, String>,
    selection: &Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria",
        "",
        "",
        "",
        "",
        "",
        "",
        "partial",
        selection.date_start,
        selection.date_end,
        selection.center_start,
        selection.center_end,
        selection.area_start,
        selection.area_end,
        selection.change_sign,
        selection.page_break,
        selection.spacing,
    ])?;
    let mut center_totals = BTreeMap::<String, Amounts>::new();
    let mut grand_total = Amounts::default();
    for ((center, _area), amount) in totals {
        let center_total = center_totals.entry(center.clone()).or_default();
        center_total.add("US", amount.us)?;
        center_total.add("MN", amount.mn)?;
        grand_total.add("US", amount.us)?;
        grand_total.add("MN", amount.mn)?;
    }
    for center in center_totals.keys() {
        for ((row_center, area), amount) in totals {
            if row_center != center {
                continue;
            }
            write_record(
                &mut writer,
                "area_total",
                row_center,
                &centers[row_center],
                area,
                &areas[area],
                *amount,
                selection,
            )?;
        }
        write_record(
            &mut writer,
            "center_total",
            center,
            &centers[center],
            "",
            "",
            center_totals[center],
            selection,
        )?;
    }
    write_record(
        &mut writer,
        "grand_total",
        "",
        "",
        "",
        "",
        grand_total,
        selection,
    )?;
    writer.flush()?;
    Ok(())
}

fn write_record<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    center: &str,
    center_name: &str,
    area: &str,
    area_name: &str,
    amount: Amounts,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        record_type.to_owned(),
        center.to_owned(),
        center_name.to_owned(),
        area.to_owned(),
        area_name.to_owned(),
        money(amount.us),
        money(amount.mn),
        "partial".to_owned(),
        selection.date_start.to_owned(),
        selection.date_end.to_owned(),
        selection.center_start.to_owned(),
        selection.center_end.to_owned(),
        selection.area_start.to_owned(),
        selection.area_end.to_owned(),
        selection.change_sign.to_owned(),
        selection.page_break.to_owned(),
        selection.spacing.to_owned(),
    ])?;
    Ok(())
}
