use crate::{
    contabilidad::anexos::{self, ReportIdentity},
    contabilidad::importes::{cents, money},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 8] = [
    "project_type",
    "project",
    "year",
    "month",
    "partida_type",
    "partida",
    "amount_mn",
    "amount_us",
];

const REPORT_HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "view",
    "project_start",
    "project_end",
    "project_type",
    "project",
    "project_name",
    "year",
    "month",
    "partida_type",
    "partida",
    "partida_name",
    "amount_mn",
    "amount_us",
];

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Key {
    project_type: String,
    project: String,
    year: String,
    month: String,
    partida_type: String,
    partida: String,
}

#[derive(Clone, Copy, Default)]
struct Budget {
    mn: i128,
    us: i128,
}

pub(crate) struct ReportBudgetRow {
    pub project_type: String,
    pub project: String,
    pub year: String,
    pub month: String,
    pub partida_type: String,
    pub partida: String,
    pub amount_mn: i128,
    pub amount_us: i128,
}

pub struct Selection<'a> {
    pub project_type: &'a str,
    pub project_start: &'a str,
    pub project_end: &'a str,
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_budgets(&BTreeMap::new(), out)
}

pub fn exportar(path: &Path, annexes_path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    write_budgets(&load(&fs::read(path)?, &identities)?, out)
}

pub(crate) fn read_report_rows(
    data: &[u8],
    annexes: &[u8],
) -> Result<Vec<ReportBudgetRow>, Box<dyn Error>> {
    let identities = anexos::load_report_identities(annexes)?;
    Ok(load(data, &identities)?
        .into_iter()
        .map(|(key, amount)| ReportBudgetRow {
            project_type: key.project_type,
            project: key.project,
            year: key.year,
            month: key.month,
            partida_type: key.partida_type,
            partida: key.partida,
            amount_mn: amount.mn,
            amount_us: amount.us,
        })
        .collect())
}

pub fn listar(
    path: &Path,
    annexes_path: &Path,
    project: &str,
    year: &str,
    month: &str,
    partida: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let budgets = load(&fs::read(path)?, &identities)?;
    let filtered = budgets
        .into_iter()
        .filter(|(key, _)| {
            optional_match(project, &key.project)
                && optional_match(year, &key.year)
                && optional_match(month, &key.month)
                && optional_match(partida, &key.partida)
        })
        .collect();
    write_budgets(&filtered, out)
}

pub fn consultar(
    path: &Path,
    annexes_path: &Path,
    key: KeyInput<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let budgets = load(&fs::read(path)?, &identities)?;
    let key = parse_key(key)?;
    let budget = budgets.get(&key).ok_or("project budget row not found")?;
    let one = BTreeMap::from([(key, *budget)]);
    write_budgets(&one, out)
}

pub fn buscar(
    path: &Path,
    annexes_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let budgets = load(&fs::read(path)?, &identities)?;
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("search query must not be empty".into());
    }
    let filtered = budgets
        .into_iter()
        .filter(|(key, _)| {
            identities
                .get(&(key.project_type.clone(), key.project.clone()))
                .is_some_and(|identity| contains(&identity.name, &needle))
                || identities
                    .get(&(key.partida_type.clone(), key.partida.clone()))
                    .is_some_and(|identity| contains(&identity.name, &needle))
                || contains(&key.project, &needle)
                || contains(&key.partida, &needle)
        })
        .collect();
    write_budgets(&filtered, out)
}

pub fn agregar(
    path: &Path,
    annexes_path: &Path,
    key: KeyInput<'_>,
    amount_mn: &str,
    amount_us: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let mut budgets = load(&fs::read(path)?, &identities)?;
    let key = parse_key(key)?;
    validate_annex_pair(&key, &identities)?;
    if budgets.contains_key(&key) {
        return Err("project budget row already exists; use modificar".into());
    }
    budgets.insert(key, parse_amounts(amount_mn, amount_us)?);
    validate_totals(&budgets)?;
    write_budgets(&budgets, out)
}

pub fn modificar(
    path: &Path,
    annexes_path: &Path,
    key: KeyInput<'_>,
    amount_mn: &str,
    amount_us: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let mut budgets = load(&fs::read(path)?, &identities)?;
    let key = parse_key(key)?;
    validate_annex_pair(&key, &identities)?;
    if !budgets.contains_key(&key) {
        return Err("project budget row not found".into());
    }
    budgets.insert(key, parse_amounts(amount_mn, amount_us)?);
    validate_totals(&budgets)?;
    write_budgets(&budgets, out)
}

pub fn eliminar(
    path: &Path,
    annexes_path: &Path,
    key: KeyInput<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let mut budgets = load(&fs::read(path)?, &identities)?;
    let key = parse_key(key)?;
    if budgets.remove(&key).is_none() {
        return Err("project budget row not found".into());
    }
    validate_totals(&budgets)?;
    write_budgets(&budgets, out)
}

pub fn importar(
    path: &Path,
    input_path: &Path,
    annexes_path: &Path,
    policy: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let identities = load_annexes(annexes_path)?;
    let policy = match policy {
        "overwrite" => ImportPolicy::Overwrite,
        "new-only" => ImportPolicy::NewOnly,
        _ => return Err("import policy must be overwrite or new-only".into()),
    };
    let mut budgets = load(&fs::read(path)?, &identities)?;
    let incoming = read_budgets(&fs::read(input_path)?, &identities)?;
    for (key, budget) in incoming {
        if matches!(policy, ImportPolicy::NewOnly) && budgets.contains_key(&key) {
            continue;
        }
        budgets.insert(key, budget);
    }
    validate_totals(&budgets)?;
    write_budgets(&budgets, out)
}

pub fn reporte(
    path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_range(&selection)?;
    let identities = load_annexes(annexes_path)?;
    let budgets = load(&fs::read(path)?, &identities)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    write_criteria(&mut writer, &selection)?;
    for (key, budget) in budgets.iter().filter(|(key, _)| {
        key.project_type == selection.project_type
            && in_range(&key.project, selection.project_start, selection.project_end)
    }) {
        let project = identity(&identities, &key.project_type, &key.project)?;
        let partida = identity(&identities, &key.partida_type, &key.partida)?;
        write_report_row(&mut writer, &key, project, partida, budget, &selection)?;
    }
    writer.flush()?;
    Ok(())
}

pub struct KeyInput<'a> {
    pub project_type: &'a str,
    pub project: &'a str,
    pub year: &'a str,
    pub month: &'a str,
    pub partida_type: &'a str,
    pub partida: &'a str,
}

#[derive(Clone, Copy)]
enum ImportPolicy {
    Overwrite,
    NewOnly,
}

fn load_annexes(path: &Path) -> Result<BTreeMap<(String, String), ReportIdentity>, Box<dyn Error>> {
    anexos::load_report_identities(&fs::read(path)?)
}

fn read_budgets(
    data: &[u8],
    identities: &BTreeMap<(String, String), ReportIdentity>,
) -> Result<BTreeMap<Key, Budget>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("project budget columns must be {}", HEADERS.join(",")).into());
    }
    let mut budgets = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != HEADERS.len() {
            return Err(format!("row {row_number}: wrong number of project budget columns").into());
        }
        let key = parse_key(KeyInput {
            project_type: &row[0],
            project: &row[1],
            year: &row[2],
            month: &row[3],
            partida_type: &row[4],
            partida: &row[5],
        })
        .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_annex_pair(&key, identities)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let budget = parse_amounts(&row[6], &row[7])
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if budgets.insert(key, budget).is_some() {
            return Err(format!("row {row_number}: duplicate project budget row").into());
        }
    }
    Ok(budgets)
}

fn load(
    data: &[u8],
    identities: &BTreeMap<(String, String), ReportIdentity>,
) -> Result<BTreeMap<Key, Budget>, Box<dyn Error>> {
    let budgets = read_budgets(data, identities)?;
    validate_totals(&budgets)?;
    Ok(budgets)
}

fn parse_key(input: KeyInput<'_>) -> Result<Key, Box<dyn Error>> {
    let year = input.year.trim();
    let month = input.month.trim();
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("year must contain four digits; use 0000 for the project total".into());
    }
    if (year == "0000" && month != "00")
        || (year != "0000"
            && (month.len() != 2
                || !month.bytes().all(|byte| byte.is_ascii_digit())
                || !("01"..="12").contains(&month)))
    {
        return Err("month must be 00 with year 0000, or 01 through 12 with a project year".into());
    }
    let key = Key {
        project_type: input.project_type.trim().to_owned(),
        project: input.project.trim().to_owned(),
        year: year.to_owned(),
        month: month.to_owned(),
        partida_type: input.partida_type.trim().to_owned(),
        partida: input.partida.trim().to_owned(),
    };
    if key.project_type.is_empty()
        || key.project.is_empty()
        || key.partida_type.is_empty()
        || key.partida.is_empty()
    {
        return Err("project and partida type/code values are required".into());
    }
    Ok(key)
}

fn parse_amounts(amount_mn: &str, amount_us: &str) -> Result<Budget, Box<dyn Error>> {
    let mn = cents(amount_mn)?;
    let us = cents(amount_us)?;
    if mn < 0 || us < 0 {
        return Err("project budget amounts must be nonnegative".into());
    }
    if mn == 0 && us == 0 {
        return Err("project budget must be entered in at least one currency".into());
    }
    Ok(Budget { mn, us })
}

fn validate_annex_pair(
    key: &Key,
    identities: &BTreeMap<(String, String), ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    identity(identities, &key.project_type, &key.project)?;
    identity(identities, &key.partida_type, &key.partida)?;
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

fn validate_totals(budgets: &BTreeMap<Key, Budget>) -> Result<(), Box<dyn Error>> {
    let mut monthly = BTreeMap::<(String, String, String, String), Budget>::new();
    for (key, budget) in budgets {
        if key.year == "0000" {
            continue;
        }
        let total = monthly
            .entry((
                key.project_type.clone(),
                key.project.clone(),
                key.partida_type.clone(),
                key.partida.clone(),
            ))
            .or_default();
        total.mn = total
            .mn
            .checked_add(budget.mn)
            .ok_or("MN budget overflow")?;
        total.us = total
            .us
            .checked_add(budget.us)
            .ok_or("US budget overflow")?;
    }
    for ((project_type, project, partida_type, partida), total) in monthly {
        let annual_key = Key {
            project_type: project_type.clone(),
            project: project.clone(),
            year: "0000".to_owned(),
            month: "00".to_owned(),
            partida_type,
            partida,
        };
        let annual = budgets.get(&annual_key).ok_or_else(|| {
            format!("monthly budget for {project_type}/{project} requires a 0000/00 total")
        })?;
        if total.mn > annual.mn || total.us > annual.us {
            return Err(format!(
                "monthly allocations for {project_type}/{project} exceed the 0000/00 project budget"
            )
            .into());
        }
    }
    Ok(())
}

fn write_budgets<W: Write>(budgets: &BTreeMap<Key, Budget>, out: W) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (key, budget) in budgets {
        writer.write_record([
            key.project_type.as_str(),
            key.project.as_str(),
            key.year.as_str(),
            key.month.as_str(),
            key.partida_type.as_str(),
            key.partida.as_str(),
            &money(budget.mn),
            &money(budget.us),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn validate_range(selection: &Selection<'_>) -> Result<(), Box<dyn Error>> {
    if selection.project_type.is_empty() {
        return Err("project annex type must not be empty".into());
    }
    for bound in [selection.project_start, selection.project_end] {
        if bound != "-" && bound.is_empty() {
            return Err("project range bounds must be - or non-empty annex codes".into());
        }
    }
    if selection.project_start != "-"
        && selection.project_end != "-"
        && selection.project_start > selection.project_end
    {
        return Err("project start must not be after project end".into());
    }
    Ok(())
}

fn in_range(code: &str, start: &str, end: &str) -> bool {
    (start == "-" || code >= start) && (end == "-" || code <= end)
}

fn write_criteria<W: Write>(
    writer: &mut csv::Writer<W>,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); REPORT_HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = "partial".to_owned();
    row[2] = "project-budget".to_owned();
    row[3] = selection.project_start.to_owned();
    row[4] = selection.project_end.to_owned();
    row[5] = selection.project_type.to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_report_row<W: Write>(
    writer: &mut csv::Writer<W>,
    key: &Key,
    project: &ReportIdentity,
    partida: &ReportIdentity,
    budget: &Budget,
    selection: &Selection<'_>,
) -> Result<(), Box<dyn Error>> {
    let record_type = if key.year == "0000" {
        "project_total"
    } else {
        "monthly_budget"
    };
    let mut row = vec![String::new(); REPORT_HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = "project-budget".to_owned();
    row[3] = selection.project_start.to_owned();
    row[4] = selection.project_end.to_owned();
    row[5] = key.project_type.clone();
    row[6] = key.project.clone();
    row[7] = project.name.clone();
    row[8] = key.year.clone();
    row[9] = key.month.clone();
    row[10] = key.partida_type.clone();
    row[11] = key.partida.clone();
    row[12] = partida.name.clone();
    row[13] = money(budget.mn);
    row[14] = money(budget.us);
    writer.write_record(row)?;
    Ok(())
}

fn optional_match(filter: &str, value: &str) -> bool {
    filter == "-" || filter.is_empty() || filter == value
}

fn contains(value: &str, needle: &str) -> bool {
    value.to_lowercase().contains(needle)
}
