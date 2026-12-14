use super::ventas::{Table, number};
use csv::StringRecord;
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const DETAIL_FIELDS: [&str; 5] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
];

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(DETAIL_FIELDS)?;
    writer.flush()?;
    Ok(())
}

pub fn guardar(
    period: &str,
    regime: &str,
    user: &str,
    timestamp: &str,
    control_path: &Path,
    detail_path: &Path,
    output_dir: &Path,
    stage_paths: &[&Path; 6],
    overrides_path: Option<&Path>,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    super::validate_timestamp(timestamp)?;
    let regime = regime.trim();
    if regime.is_empty() || regime.chars().count() > 2 {
        return Err("regime must contain one or two characters".into());
    }
    let user = user.trim();
    if user.is_empty() || user.chars().count() > 10 {
        return Err("user alias must contain one to ten characters".into());
    }
    if output_dir.exists() {
        return Err(format!("output directory already exists: {}", output_dir.display()).into());
    }

    let control = Table::read(control_path)?;
    let detail = Table::read(detail_path)?;
    let control_rows = update_control(&control, period, regime, user, timestamp)?;
    let casillas = merge_workpapers(period, stage_paths, overrides_path)?;
    let detail_rows = update_detail(&detail, period, &casillas)?;
    let control_csv = serialize(&control.headers, &control_rows)?;
    let detail_csv = serialize(&detail.headers, &detail_rows)?;
    publish_tables(output_dir, &control_csv, &detail_csv)?;
    Ok(())
}

fn update_control(
    table: &Table,
    target_period: &str,
    regime: &str,
    user: &str,
    timestamp: &str,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let columns = ControlColumns::new(table)?;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for row in &table.rows {
        let period = row[columns.period].trim().to_owned();
        if !period.is_empty() && !seen.insert(period.clone()) {
            return Err(format!("CTLQIC has duplicate period {period}").into());
        }
        if period != target_period {
            rows.push(row.iter().map(str::to_owned).collect());
        }
    }

    let mut replacement = vec![String::new(); table.headers.len()];
    replacement[columns.period] = target_period.to_owned();
    replacement[columns.regime] = regime.to_owned();
    replacement[columns.flag] = "N".to_owned();
    replacement[columns.created_at] = timestamp.to_owned();
    replacement[columns.created_by] = user.to_owned();
    replacement[columns.closed_at] = String::new();
    replacement[columns.closed_by] = String::new();
    replacement[columns.modified_at] = timestamp.to_owned();
    replacement[columns.modified_by] = user.to_owned();
    rows.push(replacement);
    Ok(rows)
}

fn merge_workpapers(
    period: &str,
    stage_paths: &[&Path; 6],
    overrides_path: Option<&Path>,
) -> Result<BTreeMap<u32, Casilla>, Box<dyn Error>> {
    let mut casillas = BTreeMap::new();
    for path in stage_paths {
        let table = Table::read(path)?;
        let columns = WorkpaperColumns::new(&table)?;
        for (index, row) in table.rows.iter().enumerate() {
            let row_period = row[columns.period].trim();
            if row_period != period {
                return Err(format!(
                    "{} row {} has period {row_period:?}; expected {period}",
                    path.display(),
                    index + 2
                )
                .into());
            }
            let raw_code = row[columns.code].trim();
            let code = raw_code.parse::<u32>().map_err(|error| {
                format!(
                    "{} row {} has an invalid casilla {raw_code:?}: {error}",
                    path.display(),
                    index + 2
                )
            })?;
            if code.to_string().len() > 6 {
                return Err(format!("casilla {code} exceeds the CTLQID key width").into());
            }
            let amount = number(
                row,
                columns.amount,
                &path.display().to_string(),
                index + 2,
                "LQ_DIMPMN",
                0.0,
            )?;
            let casilla = Casilla {
                code: code.to_string(),
                description: row[columns.description].trim_end().to_owned(),
                amount,
                observation: row[columns.observation].trim_end().to_owned(),
            };
            if casillas.insert(code, casilla).is_some() {
                return Err(format!("workpapers contain duplicate casilla {code}").into());
            }
        }
    }
    if casillas.is_empty() {
        return Err("workpapers contain no casillas".into());
    }
    if let Some(path) = overrides_path {
        apply_overrides(&mut casillas, path)?;
    }
    Ok(casillas)
}

fn apply_overrides(
    casillas: &mut BTreeMap<u32, Casilla>,
    path: &Path,
) -> Result<(), Box<dyn Error>> {
    let table = Table::read(path)?;
    let code_column = table.index("LQ_DCODRUB")?;
    let amount_column = table.index("LQ_DIMPMN")?;
    let mut seen = HashSet::new();
    for (index, row) in table.rows.iter().enumerate() {
        let raw_code = row[code_column].trim();
        let code = raw_code.parse::<u32>().map_err(|error| {
            format!(
                "{} row {} has an invalid casilla {raw_code:?}: {error}",
                path.display(),
                index + 2
            )
        })?;
        if !seen.insert(code) {
            return Err(format!(
                "{} has duplicate override for casilla {code}",
                path.display()
            )
            .into());
        }
        let casilla = casillas
            .get_mut(&code)
            .ok_or_else(|| format!("override casilla {code} is not in the generated workpapers"))?;
        let value = row[amount_column].trim();
        if value.is_empty() {
            return Err(format!(
                "{} row {} has no override amount",
                path.display(),
                index + 2
            )
            .into());
        }
        let amount = value.parse::<f64>().map_err(|error| {
            format!(
                "{} row {} has an invalid amount {value:?}: {error}",
                path.display(),
                index + 2
            )
        })?;
        if !amount.is_finite() {
            return Err(format!(
                "{} row {} has a non-finite override amount",
                path.display(),
                index + 2
            )
            .into());
        }
        casilla.amount = amount;
    }
    Ok(())
}

fn update_detail(
    table: &Table,
    target_period: &str,
    casillas: &BTreeMap<u32, Casilla>,
) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let columns = DetailColumns::new(table)?;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for row in &table.rows {
        let period = row[columns.period].trim().to_owned();
        let code = row[columns.code].trim().to_owned();
        if !seen.insert((period.clone(), code.clone())) {
            return Err(format!("CTLQID has duplicate key {period}/{code}").into());
        }
        if period != target_period {
            rows.push(row.iter().map(str::to_owned).collect());
        }
    }

    for casilla in casillas.values() {
        let mut replacement = vec![String::new(); table.headers.len()];
        replacement[columns.period] = target_period.to_owned();
        replacement[columns.code] = casilla.code.clone();
        replacement[columns.description] = casilla.description.clone();
        replacement[columns.amount] = format!("{:.5}", casilla.amount);
        replacement[columns.observation] = casilla.observation.clone();
        rows.push(replacement);
    }
    Ok(rows)
}

fn serialize(headers: &StringRecord, rows: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut bytes = Vec::new();
    {
        let mut writer = csv::Writer::from_writer(&mut bytes);
        writer.write_record(headers.iter())?;
        for row in rows {
            writer.write_record(row)?;
        }
        writer.flush()?;
    }
    Ok(bytes)
}

fn publish_tables(output_dir: &Path, control: &[u8], detail: &[u8]) -> Result<(), Box<dyn Error>> {
    let parent = output_dir
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = output_dir
        .file_name()
        .ok_or("output directory must have a final path component")?
        .to_string_lossy();
    let temporary_dir = parent.join(format!(".{name}.tmp-{}", std::process::id()));
    if temporary_dir.exists() {
        return Err(format!(
            "temporary output directory already exists: {}",
            temporary_dir.display()
        )
        .into());
    }
    fs::create_dir(&temporary_dir)?;
    let write_result = (|| {
        fs::write(temporary_dir.join("CTLQIC.csv"), control)?;
        fs::write(temporary_dir.join("CTLQID.csv"), detail)?;
        Ok::<(), std::io::Error>(())
    })();
    if let Err(error) = write_result {
        let _ = fs::remove_dir_all(&temporary_dir);
        return Err(error.into());
    }
    if output_dir.exists() {
        let _ = fs::remove_dir_all(&temporary_dir);
        return Err(format!("output directory already exists: {}", output_dir.display()).into());
    }
    if let Err(error) = fs::rename(&temporary_dir, output_dir) {
        let _ = fs::remove_dir_all(&temporary_dir);
        return Err(error.into());
    }
    Ok(())
}

struct ControlColumns {
    period: usize,
    regime: usize,
    flag: usize,
    created_at: usize,
    created_by: usize,
    closed_at: usize,
    closed_by: usize,
    modified_at: usize,
    modified_by: usize,
}

impl ControlColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            period: table.index("LQ_CPERIODO")?,
            regime: table.index("LQ_CREGIMEN")?,
            flag: table.index("LQ_CFLAG")?,
            created_at: table.index("LQ_CFECCRE")?,
            created_by: table.index("LQ_CUSRCRE")?,
            closed_at: table.index("LQ_CFECCIE")?,
            closed_by: table.index("LQ_CUSRCIE")?,
            modified_at: table.index("LQ_CFECMOD")?,
            modified_by: table.index("LQ_CUSRMOD")?,
        })
    }
}

struct DetailColumns {
    period: usize,
    code: usize,
    description: usize,
    amount: usize,
    observation: usize,
}

impl DetailColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            period: table.index("LQ_DPERIODO")?,
            code: table.index("LQ_DCODRUB")?,
            description: table.index("LQ_DESCRIP")?,
            amount: table.index("LQ_DIMPMN")?,
            observation: table.index("LQ_DCOBSER")?,
        })
    }
}

struct WorkpaperColumns {
    period: usize,
    code: usize,
    description: usize,
    amount: usize,
    observation: usize,
}

impl WorkpaperColumns {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            period: table.index("LQ_DPERIODO")?,
            code: table.index("LQ_DCODRUB")?,
            description: table.index("LQ_DESCRIP")?,
            amount: table.index("LQ_DIMPMN")?,
            observation: table.index("LQ_DCOBSER")?,
        })
    }
}

struct Casilla {
    code: String,
    description: String,
    amount: f64,
    observation: String,
}
