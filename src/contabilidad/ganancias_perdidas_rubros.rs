use crate::{
    contabilidad::ganancias_perdidas::{self, Totals, Workpaper},
    contabilidad::importes::money,
    vouchers::deleted,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 9] = [
    "scope",
    "month",
    "currency",
    "statement",
    "format_table",
    "format_code",
    "format_name",
    "amount",
    "parity",
];

#[derive(Clone, Copy, Default)]
struct Amounts {
    month: i128,
    accumulated: i128,
}

struct Rubric {
    name: String,
}

struct Catalog {
    rubrics: BTreeMap<String, Rubric>,
    formulas: BTreeMap<String, Vec<String>>,
}

#[derive(Clone, Copy)]
enum Columns {
    Month,
    Accumulated,
    Both,
}

impl Columns {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "mes" => Ok(Self::Month),
            "acumulado" => Ok(Self::Accumulated),
            "ambos" => Ok(Self::Both),
            _ => Err("columns must be mes, acumulado, or ambos".into()),
        }
    }

    fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Month => &["mes"],
            Self::Accumulated => &["acumulado"],
            Self::Both => &["mes", "acumulado"],
        }
    }
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    formats: &Path,
    month: &str,
    currency: &str,
    format_table: &str,
    columns: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let columns = Columns::parse(columns)?;
    let statement = match format_table {
        "11" | "21" => "funcion",
        "13" | "23" => "naturaleza",
        _ => return Err("format table must be 11, 13, 21, or 23".into()),
    };
    let workpaper = ganancias_perdidas::load_workpaper(
        periods,
        states,
        journal,
        accounts,
        rates,
        formats,
        month,
        currency,
        format_table,
        cost_centers,
        annexes,
        document_types,
    )?;
    let catalog = load_catalog(formats, format_table)?;
    let amounts = calculate(&workpaper, &catalog, format_table)?;
    write_workpaper(
        out,
        &catalog,
        &amounts,
        columns,
        month,
        currency,
        statement,
        format_table,
    )
}

pub(crate) fn calcular_resultado_ejercicio(
    accounts_data: &[u8],
    formats_data: &[u8],
    format_table: &str,
    totals: BTreeMap<String, Totals>,
) -> Result<i128, Box<dyn Error>> {
    if !matches!(format_table, "11" | "13") {
        return Err("exercise result format table must be 11 or 13".into());
    }
    let workpaper = Workpaper {
        accounts: ganancias_perdidas::load_accounts(accounts_data, format_table)?,
        format_names: HashMap::new(),
        totals,
    };
    let catalog = parse_catalog(formats_data, format_table)?;
    let amounts =
        calculate_with_account_filter(&workpaper, &catalog, format_table, |_, account, table| {
            match table {
                "11" => account.kind == "G" && !account.format_code.is_empty(),
                "13" => account.kind != "X" && !account.format_code.is_empty(),
                _ => false,
            }
        })?;

    let mut result = 0;
    for (code, rubric) in &catalog.rubrics {
        let middle = code.as_bytes().get(2..4);
        let result_row =
            middle == Some(b"99") || middle == Some(b"00") || code.as_bytes().get(4) != Some(&b'F');
        if !result_row {
            continue;
        }
        let amount = amounts
            .get(code)
            .ok_or_else(|| format!("missing Table {format_table} rubric amount {code}"))?;
        let sign = if rubric.name.trim_start().starts_with('-') {
            -1
        } else {
            1
        };
        result = amount
            .accumulated
            .checked_mul(sign)
            .ok_or("exercise result overflow")?;
    }
    Ok(result)
}

fn load_catalog(path: &Path, selected_table: &str) -> Result<Catalog, Box<dyn Error>> {
    let data = fs::read(path)?;
    parse_catalog(&data, selected_table)
}

fn parse_catalog(data: &[u8], selected_table: &str) -> Result<Catalog, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let table = headers
        .iter()
        .position(|header| matches!(header, "table" | "TCOD"))
        .ok_or("missing required column table or TCOD")?;
    let code = headers
        .iter()
        .position(|header| matches!(header, "code" | "TCLAVE"))
        .ok_or("missing required column code or TCLAVE")?;
    let name = headers
        .iter()
        .position(|header| matches!(header, "name" | "TDESCRI"))
        .ok_or("missing required column name or TDESCRI")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut rubrics = BTreeMap::new();
    let mut formulas = BTreeMap::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("format row {row_number} has the wrong number of columns").into());
        }
        if row[table].trim() != selected_table {
            continue;
        }
        if let Some(deleted_index) = deleted_column {
            if deleted(&row[deleted_index])? {
                continue;
            }
        }

        let rubric_code = row[code].trim().to_owned();
        if rubric_code.is_empty() || !rubric_code.is_ascii() {
            return Err(format!("format row {row_number} has no code").into());
        }
        let description = row[name].to_owned();
        let characters = description.chars().collect::<Vec<_>>();
        if let Some(target) = rubric_code.strip_suffix('F') {
            if target.is_empty() {
                return Err(format!("format row {row_number} has an invalid formula code").into());
            }
            let expression = characters
                .iter()
                .take(60)
                .collect::<String>()
                .trim()
                .to_owned();
            let references = expression
                .split(',')
                .map(str::trim)
                .map(str::to_owned)
                .collect::<Vec<_>>();
            if expression.is_empty() || references.iter().any(String::is_empty) {
                return Err(
                    format!("format row {row_number} has an invalid rubric formula").into(),
                );
            }
            if formulas.insert(target.to_owned(), references).is_some() {
                return Err(format!("duplicate formula for rubric {target}").into());
            }
        } else {
            let display_name = characters
                .iter()
                .take(35)
                .collect::<String>()
                .trim()
                .to_owned();
            if rubrics
                .insert(rubric_code.clone(), Rubric { name: display_name })
                .is_some()
            {
                return Err(
                    format!("duplicate Table {selected_table} rubric {rubric_code}").into(),
                );
            }
        }
    }

    for (target, references) in &formulas {
        if !rubrics.contains_key(target) {
            return Err(format!("formula {target} has no matching rubric row").into());
        }
        for reference in references {
            if !rubrics.contains_key(reference) || is_layout_row(reference) {
                return Err(
                    format!("formula {target} references unknown rubric {reference}").into(),
                );
            }
        }
    }

    Ok(Catalog { rubrics, formulas })
}

fn calculate(
    workpaper: &Workpaper,
    catalog: &Catalog,
    format_table: &str,
) -> Result<BTreeMap<String, Amounts>, Box<dyn Error>> {
    calculate_with_account_filter(workpaper, catalog, format_table, |code, account, table| {
        ganancias_perdidas::belongs_to_format(code, account, table)
    })
}

fn calculate_with_account_filter<F>(
    workpaper: &Workpaper,
    catalog: &Catalog,
    format_table: &str,
    include_account: F,
) -> Result<BTreeMap<String, Amounts>, Box<dyn Error>>
where
    F: Fn(&str, &ganancias_perdidas::Account, &str) -> bool,
{
    let mut amounts = catalog
        .rubrics
        .keys()
        .map(|code| (code.clone(), Amounts::default()))
        .collect::<BTreeMap<_, _>>();
    let formula_targets = catalog.formulas.keys().cloned().collect::<HashSet<_>>();

    for (account_code, account) in &workpaper.accounts {
        if !include_account(account_code, account, format_table) {
            continue;
        }
        let Some(activity) = workpaper.totals.get(account_code) else {
            continue;
        };
        if activity.month_debit == 0
            && activity.month_credit == 0
            && activity.accumulated_debit == 0
            && activity.accumulated_credit == 0
        {
            continue;
        }
        let rubric_code = account.format_code.trim();
        if formula_targets.contains(rubric_code)
            || is_subtotal(rubric_code)
            || is_layout_row(rubric_code)
        {
            return Err(format!(
                "account {account_code} is assigned to non-posting rubric {rubric_code}"
            )
            .into());
        }
        let Some(total) = amounts.get_mut(rubric_code) else {
            return Err(format!(
                "account {account_code} references unknown Table {format_table} rubric {rubric_code}"
            )
            .into());
        };
        total.month = total
            .month
            .checked_add(net(activity.month_debit, activity.month_credit)?)
            .ok_or("monthly rubric total overflow")?;
        total.accumulated = total
            .accumulated
            .checked_add(net(
                activity.accumulated_debit,
                activity.accumulated_credit,
            )?)
            .ok_or("accumulated rubric total overflow")?;
    }

    let mut resolved = catalog
        .rubrics
        .keys()
        .filter(|code| {
            !is_layout_row(code) && !is_subtotal(code) && !formula_targets.contains(*code)
        })
        .cloned()
        .collect::<HashSet<_>>();

    for _ in 0..=catalog.rubrics.len() {
        let mut progress = false;
        for code in catalog.rubrics.keys().filter(|code| is_subtotal(code)) {
            if resolved.contains(code) || catalog.formulas.contains_key(code.as_str()) {
                continue;
            }
            let prefix = &code[..code.len() - 2];
            let components = catalog
                .rubrics
                .keys()
                .filter(|candidate| {
                    candidate.starts_with(prefix)
                        && candidate.as_str() != code
                        && is_subtotal_component(candidate)
                })
                .collect::<Vec<_>>();
            if components
                .iter()
                .all(|component| resolved.contains(*component))
            {
                let subtotal = sum_components(&amounts, &components)?;
                amounts.insert(code.clone(), subtotal);
                resolved.insert(code.clone());
                progress = true;
            }
        }

        for (target, references) in &catalog.formulas {
            if resolved.contains(target) || !references.iter().all(|code| resolved.contains(code)) {
                continue;
            }
            let total = sum_references(&amounts, references)?;
            amounts.insert(target.clone(), total);
            resolved.insert(target.clone());
            progress = true;
        }

        if catalog
            .formulas
            .keys()
            .all(|target| resolved.contains(target))
            && catalog
                .rubrics
                .keys()
                .filter(|code| is_subtotal(code))
                .all(|code| resolved.contains(code))
        {
            break;
        }
        if !progress {
            let unresolved = catalog
                .formulas
                .keys()
                .filter(|target| !resolved.contains(*target))
                .cloned()
                .collect::<Vec<_>>();
            return Err(format!("unresolved rubric formulas: {}", unresolved.join(", ")).into());
        }
    }

    Ok(amounts)
}

fn net(debit: i128, credit: i128) -> Result<i128, Box<dyn Error>> {
    debit
        .checked_sub(credit)
        .ok_or_else(|| "net rubric amount overflow".into())
}

fn sum_components(
    amounts: &BTreeMap<String, Amounts>,
    components: &[&String],
) -> Result<Amounts, Box<dyn Error>> {
    components
        .iter()
        .try_fold(Amounts::default(), |mut total, code| {
            let amount = amounts
                .get(*code)
                .ok_or_else(|| format!("missing rubric amount {code}"))?;
            total.month = total
                .month
                .checked_add(amount.month)
                .ok_or("monthly subtotal overflow")?;
            total.accumulated = total
                .accumulated
                .checked_add(amount.accumulated)
                .ok_or("accumulated subtotal overflow")?;
            Ok(total)
        })
}

fn sum_references(
    amounts: &BTreeMap<String, Amounts>,
    references: &[String],
) -> Result<Amounts, Box<dyn Error>> {
    references
        .iter()
        .try_fold(Amounts::default(), |mut total, code| {
            let amount = amounts
                .get(code)
                .ok_or_else(|| format!("missing formula reference {code}"))?;
            total.month = total
                .month
                .checked_add(amount.month)
                .ok_or("monthly formula overflow")?;
            total.accumulated = total
                .accumulated
                .checked_add(amount.accumulated)
                .ok_or("accumulated formula overflow")?;
            Ok(total)
        })
}

fn write_workpaper(
    out: impl Write,
    catalog: &Catalog,
    amounts: &BTreeMap<String, Amounts>,
    columns: Columns,
    month: &str,
    currency: &str,
    statement: &str,
    format_table: &str,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for scope in columns.scopes() {
        for (code, rubric) in &catalog.rubrics {
            if is_layout_row(code) {
                continue;
            }
            let value = amounts
                .get(code)
                .ok_or_else(|| format!("missing rubric amount {code}"))?;
            let raw = match *scope {
                "mes" => value.month,
                "acumulado" => value.accumulated,
                _ => unreachable!(),
            };
            writer.write_record([
                *scope,
                month,
                currency,
                statement,
                format_table,
                code,
                &rubric.name,
                &money(raw),
                "partial",
            ])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn is_subtotal(code: &str) -> bool {
    code.ends_with("99")
}

fn is_subtotal_component(code: &str) -> bool {
    !is_layout_row(code) && !is_subtotal(code) && !code.ends_with("00")
}

fn is_layout_row(code: &str) -> bool {
    code.ends_with("00") || code.ends_with('L') || code.ends_with("RL")
}
