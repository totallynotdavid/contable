use super::{
    balance_dimensions::BalanceLevel,
    moneda::MonedaAsiento,
    plan_de_cuentas::{self, AccountSettings},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 2] = ["source_account", "target_account"];
const LIST_HEADERS: [&str; 12] = [
    "source_account",
    "source_name",
    "source_type",
    "source_balance_level",
    "source_annex_type",
    "source_reference_currency",
    "target_account",
    "target_name",
    "target_type",
    "target_balance_level",
    "target_annex_type",
    "target_reference_currency",
];

#[derive(Clone)]
struct Equivalence {
    source: String,
    target: String,
}

struct Charts {
    source: HashMap<String, AccountSettings>,
    source_names: HashMap<String, String>,
    target: HashMap<String, AccountSettings>,
    target_names: HashMap<String, String>,
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(
    path: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    query: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let charts = read_charts(source_accounts, target_accounts)?;
    let mappings = read_and_validate(path, &charts)?
        .into_iter()
        .map(|record| (record.source, record.target))
        .collect::<HashMap<_, _>>();
    let mut source_codes: Vec<_> = charts.source_names.keys().collect();
    source_codes.sort_unstable();
    let records: Vec<_> = source_codes
        .into_iter()
        .map(|source| Equivalence {
            source: source.clone(),
            target: mappings.get(source).cloned().unwrap_or_default(),
        })
        .collect();
    let query = query.map(str::to_lowercase);
    write_listing(
        records.iter().filter(|record| {
            query.as_ref().is_none_or(|query| {
                [
                    record.source.as_str(),
                    record.target.as_str(),
                    charts
                        .source_names
                        .get(&record.source)
                        .map(String::as_str)
                        .unwrap_or(""),
                    charts
                        .target_names
                        .get(&record.target)
                        .map(String::as_str)
                        .unwrap_or(""),
                ]
                .iter()
                .any(|value| value.to_lowercase().contains(query))
            })
        }),
        &charts,
        out,
    )
}

pub fn consultar(
    path: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    source_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let charts = read_charts(source_accounts, target_accounts)?;
    let records = read_and_validate(path, &charts)?;
    if !charts.source_names.contains_key(source_code) {
        return Err(format!("source account {source_code} is not active in the chart").into());
    }
    let record = Equivalence {
        source: source_code.to_owned(),
        target: records
            .iter()
            .find(|record| record.source == source_code)
            .map(|record| record.target.clone())
            .unwrap_or_default(),
    };
    write_listing(std::iter::once(&record), &charts, out)
}

pub fn agregar(
    path: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    source_code: &str,
    target_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let charts = read_charts(source_accounts, target_accounts)?;
    let mut records = read_and_validate(path, &charts)?;
    if records.iter().any(|record| record.source == source_code) {
        return Err(format!("source account {source_code} already has an equivalence").into());
    }
    records.push(Equivalence {
        source: source_code.to_owned(),
        target: target_code.to_owned(),
    });
    validate_chart_records(&records, &charts)?;
    write_equivalences(&records, out)
}

pub fn modificar(
    path: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    source_code: &str,
    target_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let charts = read_charts(source_accounts, target_accounts)?;
    let mut records = read_and_validate(path, &charts)?;
    let record = records
        .iter()
        .position(|record| record.source == source_code)
        .ok_or_else(|| format!("account equivalence for source {source_code} was not found"))?;
    records[record].target = target_code.to_owned();
    validate_chart_records(&records, &charts)?;
    write_equivalences(&records, out)
}

pub fn eliminar(
    path: &Path,
    source_accounts: &Path,
    target_accounts: &Path,
    source_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let charts = read_charts(source_accounts, target_accounts)?;
    let mut records = read_and_validate(path, &charts)?;
    let original_len = records.len();
    records.retain(|record| record.source != source_code);
    if records.len() == original_len {
        return Err(format!("account equivalence for source {source_code} was not found").into());
    }
    validate_chart_records(&records, &charts)?;
    write_equivalences(&records, out)
}

pub(crate) fn load_equivalences(
    path: &Path,
    source: &HashMap<String, AccountSettings>,
    target: &HashMap<String, AccountSettings>,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let records = read_records(path)?;
    validate_records(&records, source, target)
}

fn read_charts(source_path: &Path, target_path: &Path) -> Result<Charts, Box<dyn Error>> {
    let source_data = fs::read(source_path)?;
    let target_data = fs::read(target_path)?;
    Ok(Charts {
        source: plan_de_cuentas::load_account_settings(&source_data)?,
        source_names: plan_de_cuentas::load_active_account_names(&source_data)?,
        target: plan_de_cuentas::load_account_settings(&target_data)?,
        target_names: plan_de_cuentas::load_active_account_names(&target_data)?,
    })
}

fn read_and_validate(path: &Path, charts: &Charts) -> Result<Vec<Equivalence>, Box<dyn Error>> {
    let records = read_records(path)?;
    validate_chart_records(&records, charts)?;
    Ok(records)
}

fn validate_chart_records(records: &[Equivalence], charts: &Charts) -> Result<(), Box<dyn Error>> {
    validate_records(records, &charts.source, &charts.target)?;
    for (index, record) in records.iter().enumerate() {
        let line = index + 2;
        if !charts.source_names.contains_key(&record.source) {
            return Err(format!(
                "row {line}: source account {} is not active in the chart",
                record.source
            )
            .into());
        }
        if !charts.target_names.contains_key(&record.target) {
            return Err(format!(
                "row {line}: target account {} is not active in the chart",
                record.target
            )
            .into());
        }
    }
    Ok(())
}

fn read_records(path: &Path) -> Result<Vec<Equivalence>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("account equivalence columns must be {}", HEADERS.join(",")).into());
    }
    let mut records = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != HEADERS.len() || row[0].is_empty() || row[1].is_empty() {
            return Err(format!("row {line}: both account codes are required").into());
        }
        records.push(Equivalence {
            source: row[0].to_owned(),
            target: row[1].to_owned(),
        });
    }
    Ok(records)
}

fn validate_records(
    records: &[Equivalence],
    source: &HashMap<String, AccountSettings>,
    target: &HashMap<String, AccountSettings>,
) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut mappings = HashMap::new();
    let mut seen_sources = HashSet::new();
    for (index, record) in records.iter().enumerate() {
        let line = index + 2;
        let source_settings = source
            .get(&record.source)
            .ok_or_else(|| format!("row {line}: source account {} was not found", record.source))?;
        let target_settings = target
            .get(&record.target)
            .ok_or_else(|| format!("row {line}: target account {} was not found", record.target))?;
        if source_settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
            || target_settings.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        {
            return Err(format!("row {line}: title accounts cannot be assigned").into());
        }
        if source_settings.kind != target_settings.kind {
            return Err(format!("row {line}: account types must match").into());
        }
        let source_level = balance_level(source_settings.balance_level);
        let target_level = balance_level(target_settings.balance_level);
        if target_level < source_level {
            return Err(format!(
                "row {line}: target balance level must be at least the source level"
            )
            .into());
        }
        if source_settings.annex_type != target_settings.annex_type {
            return Err(format!("row {line}: annex types must match").into());
        }
        if source_settings.reference_currency != target_settings.reference_currency {
            return Err(format!("row {line}: reference currencies must match").into());
        }
        if !seen_sources.insert(&record.source) {
            return Err(format!("row {line}: duplicate source account {}", record.source).into());
        }
        mappings.insert(record.source.clone(), record.target.clone());
    }
    Ok(mappings)
}

fn balance_level(value: BalanceLevel) -> u8 {
    match value {
        BalanceLevel::Unspecified | BalanceLevel::Account => 1,
        BalanceLevel::Annex => 2,
        BalanceLevel::Document => 3,
    }
}

fn write_listing<'a>(
    records: impl Iterator<Item = &'a Equivalence>,
    charts: &Charts,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LIST_HEADERS)?;
    for record in records {
        let source = charts
            .source
            .get(&record.source)
            .ok_or_else(|| format!("source account {} was not found", record.source))?;
        let target = if record.target.is_empty() {
            None
        } else {
            Some(
                charts
                    .target
                    .get(&record.target)
                    .ok_or_else(|| format!("target account {} was not found", record.target))?,
            )
        };
        writer.write_record([
            record.source.as_str(),
            charts
                .source_names
                .get(&record.source)
                .map(String::as_str)
                .unwrap_or(""),
            source.kind.code(),
            source.balance_level.code(),
            source.annex_type.as_str(),
            source
                .reference_currency
                .map(MonedaAsiento::code)
                .unwrap_or(""),
            record.target.as_str(),
            if record.target.is_empty() {
                ""
            } else {
                charts
                    .target_names
                    .get(&record.target)
                    .map(String::as_str)
                    .unwrap_or("")
            },
            target.map(|settings| settings.kind.code()).unwrap_or(""),
            target
                .map(|settings| settings.balance_level.code())
                .unwrap_or(""),
            target
                .map(|settings| settings.annex_type.as_str())
                .unwrap_or(""),
            target
                .and_then(|settings| settings.reference_currency)
                .map(MonedaAsiento::code)
                .unwrap_or(""),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn write_equivalences(records: &[Equivalence], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for record in records {
        writer.write_record([record.source.as_str(), record.target.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}
