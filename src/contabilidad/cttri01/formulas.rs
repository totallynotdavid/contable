use super::ventas::Table;
use csv::{StringRecord, Writer};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

const SETTINGS_FIELDS: [&str; 7] = [
    "period",
    "casilla",
    "parameter_type",
    "calculation_mode",
    "amount_mode",
    "detail_type",
    "detail",
];

pub fn plantilla(mut output: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(&mut output);
    writer.write_record(SETTINGS_FIELDS)?;
    writer.flush()?;
    Ok(())
}

pub fn preparar(
    period: &str,
    table_path: &Path,
    chart_path: &Path,
    current_header_path: &Path,
    current_detail_path: &Path,
    settings_path: &Path,
    output_dir: &Path,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    if output_dir.exists() {
        return Err(format!("output directory already exists: {}", output_dir.display()).into());
    }

    let catalogs = FormulaCatalogs::read(table_path, chart_path)?;
    let definitions = FormulaDefinitions::read(period, settings_path, &catalogs)?;
    let current_headers = Table::read(current_header_path)?;
    let current_details = Table::read(current_detail_path)?;
    let header_columns = FormulaHeaderColumns::new(&current_headers)?;
    let detail_columns = FormulaDetailColumns::new(&current_details)?;
    let (header_rows, detail_rows) = definitions.rows(period, &header_columns, &detail_columns);
    let header_csv = serialize(&current_headers.headers, &header_rows)?;
    let detail_csv = serialize(&current_details.headers, &detail_rows)?;

    super::declaracion::publish_tables(
        output_dir,
        &[
            ("CTLQFC-draft.csv", &header_csv),
            ("CTLQFD-draft.csv", &detail_csv),
        ],
    )?;
    Ok(())
}

struct FormulaCatalogs {
    subjournals: HashSet<String>,
    chart_accounts: HashSet<String>,
    selectable_accounts: HashSet<String>,
    vta_accounts: HashSet<String>,
}

impl FormulaCatalogs {
    fn read(table_path: &Path, chart_path: &Path) -> Result<Self, Box<dyn Error>> {
        let tables = Table::read(table_path)?;
        let table_code = tables.index("TCOD")?;
        let table_key = tables.index("TCLAVE")?;
        let table_description = tables.index("TDESCRI")?;
        let mut subjournals = HashSet::new();
        let mut vta_accounts = HashSet::new();
        for row in &tables.rows {
            if row[table_code].trim() != "56" {
                continue;
            }

            let key = row[table_key].trim();
            if key.starts_with("SUB") {
                let code = substring(&row[table_description], 0, 4);
                if !code.is_empty() {
                    subjournals.insert(code);
                }
            }
            if key.starts_with("VTA") {
                let account = substring(&row[table_description], 9, 12);
                if !account.is_empty() {
                    vta_accounts.insert(account);
                }
            }
        }

        let chart = Table::read(chart_path)?;
        let account_code = chart.index("PCUENTA")?;
        let account_type = chart.index("PVTIPCTA")?;
        let mut chart_accounts = HashSet::new();
        let mut selectable_accounts = HashSet::new();
        for row in &chart.rows {
            let account = row[account_code].trim().to_owned();
            if account.is_empty() {
                continue;
            }
            if row[account_type].trim() != "X" {
                selectable_accounts.insert(prefix_width(&account, 12));
            }
            chart_accounts.insert(account);
        }

        Ok(Self {
            subjournals,
            chart_accounts,
            selectable_accounts,
            vta_accounts,
        })
    }

    fn validate_detail(
        &self,
        casilla: &str,
        detail_type: &str,
        value: &str,
    ) -> Result<String, Box<dyn Error>> {
        match detail_type {
            "S" => {
                if value.chars().count() > 4 || !self.subjournals.contains(value) {
                    return Err(format!("subjournal {value:?} is not a Table 56 SUB code").into());
                }
                Ok(value.to_owned())
            }
            "C" => {
                let account = value.to_ascii_uppercase();
                if account.chars().count() > 12 {
                    return Err(
                        format!("account filter {value:?} exceeds the 12-character field").into(),
                    );
                }
                if let Some(prefix) = account.strip_suffix('X') {
                    if !prefix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || byte == b'X')
                    {
                        return Err(format!(
                            "account prefix {prefix:?} must contain digits and X characters"
                        )
                        .into());
                    }
                    if !self
                        .chart_accounts
                        .iter()
                        .any(|candidate| candidate.starts_with(prefix))
                    {
                        return Err(format!(
                            "account filter {account:?} matches no CTPLAN account"
                        )
                        .into());
                    }
                } else {
                    let options = if casilla == "301" {
                        &self.vta_accounts
                    } else {
                        &self.selectable_accounts
                    };
                    if !options.contains(&account) {
                        return Err(format!(
                            "account {account:?} is not selectable for casilla {casilla}"
                        )
                        .into());
                    }
                }
                Ok(account)
            }
            _ => Err(format!("detail_type must be S or C, got {detail_type:?}").into()),
        }
    }
}

struct FormulaDefinitions {
    formulas: BTreeMap<String, FormulaDefinition>,
}

struct FormulaSetting {
    casilla: String,
    parameter_type: String,
    calculation_mode: String,
    amount_mode: String,
    detail: Option<(String, String)>,
}

struct FormulaDefinition {
    parameter_type: String,
    calculation_mode: String,
    amount_mode: String,
    details: Vec<(String, String)>,
}

impl FormulaDefinitions {
    fn read(period: &str, path: &Path, catalogs: &FormulaCatalogs) -> Result<Self, Box<dyn Error>> {
        let settings = Table::read(path)?;
        let columns = SettingsColumns::new(&settings)?;
        let mut definitions = Self {
            formulas: BTreeMap::new(),
        };
        let mut details_seen = HashSet::new();

        for (index, row) in settings.rows.iter().enumerate() {
            let line = index + 2;
            let setting = FormulaSetting::parse(period, row, &columns, catalogs, path, line)?;
            definitions.add(setting, path, line, &mut details_seen)?;
        }

        if definitions.formulas.is_empty() {
            return Err(format!("{} contains no formula settings", path.display()).into());
        }
        for (casilla, formula) in &mut definitions.formulas {
            if formula.parameter_type == "P" && formula.details.is_empty() {
                return Err(
                    format!("parameter formula for casilla {casilla} has no details").into(),
                );
            }
            formula.details.sort_by(|left, right| {
                detail_order(&left.0)
                    .cmp(&detail_order(&right.0))
                    .then_with(|| left.1.cmp(&right.1))
            });
        }
        Ok(definitions)
    }

    fn add(
        &mut self,
        setting: FormulaSetting,
        path: &Path,
        line: usize,
        details_seen: &mut HashSet<(String, String, String)>,
    ) -> Result<(), Box<dyn Error>> {
        let casilla = setting.casilla;
        if setting.parameter_type == "I" {
            if self.formulas.contains_key(&casilla) {
                return Err(format!("duplicate formula for casilla {casilla}").into());
            }
            self.formulas.insert(
                casilla,
                FormulaDefinition {
                    parameter_type: setting.parameter_type,
                    calculation_mode: setting.calculation_mode,
                    amount_mode: setting.amount_mode,
                    details: Vec::new(),
                },
            );
            return Ok(());
        }

        let (detail_type, value) = setting.detail.ok_or("parameter detail is required")?;
        if !details_seen.insert((casilla.clone(), detail_type.clone(), value.clone())) {
            return Err(format!(
                "{} row {line} repeats a {detail_type} detail for casilla {casilla}",
                path.display()
            )
            .into());
        }
        let formula = self
            .formulas
            .entry(casilla.clone())
            .or_insert_with(|| FormulaDefinition {
                parameter_type: setting.parameter_type.clone(),
                calculation_mode: setting.calculation_mode.clone(),
                amount_mode: setting.amount_mode.clone(),
                details: Vec::new(),
            });
        if formula.parameter_type != setting.parameter_type
            || formula.calculation_mode != setting.calculation_mode
            || formula.amount_mode != setting.amount_mode
        {
            return Err(format!(
                "{} row {line} changes the settings for casilla {casilla}",
                path.display()
            )
            .into());
        }
        if formula.details.len() == 9999 {
            return Err(format!("casilla {casilla} exceeds the four-digit detail sequence").into());
        }
        formula.details.push((detail_type, value));
        Ok(())
    }

    fn rows(
        &self,
        period: &str,
        headers: &FormulaHeaderColumns,
        details: &FormulaDetailColumns,
    ) -> (Vec<Vec<String>>, Vec<Vec<String>>) {
        let mut header_rows = Vec::new();
        let mut detail_rows = Vec::new();
        for (casilla, formula) in &self.formulas {
            let mut header = vec![String::new(); headers.width];
            header[headers.period] = period.to_owned();
            header[headers.casilla] = casilla.clone();
            header[headers.parameter_type] = formula.parameter_type.clone();
            header[headers.calculation_mode] = formula.calculation_mode.clone();
            header[headers.amount_mode] = formula.amount_mode.clone();
            header_rows.push(header);

            for (index, (detail_type, value)) in formula.details.iter().enumerate() {
                let mut detail = vec![String::new(); details.width];
                detail[details.period] = period.to_owned();
                detail[details.casilla] = casilla.clone();
                detail[details.sequence] = format!("{:04}", index + 1);
                detail[details.detail_type] = detail_type.clone();
                detail[details.value] = value.clone();
                detail_rows.push(detail);
            }
        }
        (header_rows, detail_rows)
    }
}

impl FormulaSetting {
    fn parse(
        period: &str,
        row: &StringRecord,
        columns: &SettingsColumns,
        catalogs: &FormulaCatalogs,
        path: &Path,
        line: usize,
    ) -> Result<Self, Box<dyn Error>> {
        let row_period = row[columns.period].trim();
        if row_period != period {
            return Err(format!(
                "{} row {line} has period {row_period:?}; expected {period}",
                path.display()
            )
            .into());
        }
        let casilla = canonical_casilla(row[columns.casilla].trim()).map_err(|error| {
            format!(
                "{} row {line} has an invalid casilla: {error}",
                path.display()
            )
        })?;
        let parameter_type = row[columns.parameter_type].trim().to_ascii_uppercase();
        let calculation_mode = row[columns.calculation_mode].trim().to_ascii_uppercase();
        let amount_mode = row[columns.amount_mode].trim().to_ascii_uppercase();
        let detail_type = row[columns.detail_type].trim().to_ascii_uppercase();
        let raw_detail = row[columns.detail].trim();

        if parameter_type == "I" {
            if !calculation_mode.is_empty()
                || !amount_mode.is_empty()
                || !detail_type.is_empty()
                || !raw_detail.is_empty()
            {
                return Err(format!(
                    "{} row {line} must leave formula and detail fields blank for parameter_type I",
                    path.display()
                )
                .into());
            }
            return Ok(Self {
                casilla,
                parameter_type,
                calculation_mode,
                amount_mode,
                detail: None,
            });
        }
        if parameter_type != "P" {
            return Err(format!(
                "{} row {line} parameter_type must be I or P",
                path.display()
            )
            .into());
        }
        if !matches!(calculation_mode.as_str(), "M" | "S") {
            return Err(format!(
                "{} row {line} calculation_mode must be M or S",
                path.display()
            )
            .into());
        }
        if !matches!(amount_mode.as_str(), "A" | "D" | "H") {
            return Err(format!(
                "{} row {line} amount_mode must be A, D, or H",
                path.display()
            )
            .into());
        }
        if raw_detail.is_empty() {
            return Err(format!("{} row {line} detail is required", path.display()).into());
        }
        let value = catalogs
            .validate_detail(&casilla, &detail_type, raw_detail)
            .map_err(|error| format!("{} row {line}: {error}", path.display()))?;
        Ok(Self {
            casilla,
            parameter_type,
            calculation_mode,
            amount_mode,
            detail: Some((detail_type, value)),
        })
    }
}

struct SettingsColumns {
    period: usize,
    casilla: usize,
    parameter_type: usize,
    calculation_mode: usize,
    amount_mode: usize,
    detail_type: usize,
    detail: usize,
}

impl SettingsColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            period: table.index("period")?,
            casilla: table.index("casilla")?,
            parameter_type: table.index("parameter_type")?,
            calculation_mode: table.index("calculation_mode")?,
            amount_mode: table.index("amount_mode")?,
            detail_type: table.index("detail_type")?,
            detail: table.index("detail")?,
        })
    }
}

struct FormulaHeaderColumns {
    width: usize,
    period: usize,
    casilla: usize,
    parameter_type: usize,
    calculation_mode: usize,
    amount_mode: usize,
}

impl FormulaHeaderColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        for field in ["LF_CCUSRCRE", "LF_CDFECCRE", "LF_CCUSRMOD", "LF_CDFECMOD"] {
            table.index(field)?;
        }
        Ok(Self {
            width: table.headers.len(),
            period: table.index("LF_CPERIODO")?,
            casilla: table.index("LF_CCODRUB")?,
            parameter_type: table.index("LF_CCTIPPAR")?,
            calculation_mode: table.index("LF_CCTIPCAL")?,
            amount_mode: table.index("LF_CCAMBCAL")?,
        })
    }
}

struct FormulaDetailColumns {
    width: usize,
    period: usize,
    casilla: usize,
    sequence: usize,
    detail_type: usize,
    value: usize,
}

impl FormulaDetailColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        for field in ["LF_DCUSRCRE", "LF_DDFECCRE", "LF_DCUSRMOD", "LF_DDFECMOD"] {
            table.index(field)?;
        }
        Ok(Self {
            width: table.headers.len(),
            period: table.index("LF_DPERIODO")?,
            casilla: table.index("LF_DCODRUB")?,
            sequence: table.index("LF_DCSECUE")?,
            detail_type: table.index("LF_DCTIPAR")?,
            value: table.index("LF_DCDETA")?,
        })
    }
}

fn serialize(headers: &StringRecord, rows: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    {
        let mut writer = Writer::from_writer(&mut bytes);
        writer.write_record(headers.iter())?;
        for row in rows {
            writer.write_record(row)?;
        }
        writer.flush()?;
    }
    Ok(bytes)
}

fn canonical_casilla(value: &str) -> Result<String, Box<dyn Error>> {
    let casilla = value.parse::<u32>()?;
    if casilla == 0 || casilla > 999_999 {
        return Err("casilla must be between 1 and 999999".into());
    }
    Ok(casilla.to_string())
}

fn detail_order(detail_type: &str) -> u8 {
    match detail_type {
        "S" => 0,
        "C" => 1,
        _ => 2,
    }
}

fn prefix_width(value: &str, width: usize) -> String {
    value
        .chars()
        .take(width)
        .collect::<String>()
        .trim()
        .to_owned()
}

fn substring(value: &str, start: usize, length: usize) -> String {
    value
        .chars()
        .skip(start)
        .take(length)
        .collect::<String>()
        .trim()
        .to_owned()
}
