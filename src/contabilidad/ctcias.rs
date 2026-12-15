use csv::{ReaderBuilder, Writer};
use std::{collections::HashSet, error::Error, fs, io::Write, path::Path};

const HEADERS: [&str; 12] = [
    "company_code",
    "display_name",
    "exercise",
    "report_name",
    "extended_report_name",
    "currency",
    "start_period",
    "ruc",
    "chart_plan_type",
    "chart_plan_mode",
    "chart_plan_source",
    "migrate_annexes",
];

pub(crate) type Row = Vec<String>;

pub(crate) const PARAMETER_DATASETS: [(&str, &str); 16] = [
    ("purchase-accounts", "purchase-accounts.csv"),
    ("purchase-documents", "purchase-documents.csv"),
    ("purchase-subjournals", "purchase-subjournals.csv"),
    ("purchase-settings", "purchase-settings.csv"),
    ("purchase-unaffected-accounts", "unaffected-accounts.csv"),
    ("purchase-other-tax-accounts", "other-tax-accounts.csv"),
    ("sales-receivable-accounts", "receivable-accounts.csv"),
    ("sales-documents", "sales-documents.csv"),
    ("sales-subjournals", "sales-subjournals.csv"),
    ("sales-settings", "sales-settings.csv"),
    ("sales-accounts", "sales-accounts.csv"),
    ("sales-unaffected-accounts", "unaffected-sales.csv"),
    ("sales-igv-rates", "igv-rates.csv"),
    ("sales-isc-rates", "isc-rates.csv"),
    ("honorarios-settings", "honorarios.csv"),
    ("honorarios-pension-rates", "pension-rates.csv"),
];

fn normalize_empty_fields(row: &mut Row) {
    for index in [4, 10] {
        if row.get(index).is_some_and(|field| field == "-") {
            row[index].clear();
        }
    }
}

fn validate(row: &[String], line: usize) -> Result<(), Box<dyn Error>> {
    if row.len() != HEADERS.len() {
        return Err(format!("row {line}: expected {} fields", HEADERS.len()).into());
    }
    if row[0].len() != 2 || !row[0].bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(format!("row {line}: company_code must contain two letters or digits").into());
    }
    for (index, label) in [(1, "display_name"), (3, "report_name")] {
        if row[index].trim().is_empty() || row[index].chars().any(char::is_control) {
            return Err(format!("row {line}: {label} must be a non-empty single line").into());
        }
    }
    if !valid_year(&row[2]) {
        return Err(format!("row {line}: exercise must be a four-digit year").into());
    }
    if !matches!(row[5].as_str(), "MN" | "US") {
        return Err(format!("row {line}: currency must be MN or US").into());
    }
    if !valid_period(&row[6]) {
        return Err(format!("row {line}: start_period must be YYYY-MM").into());
    }
    for (index, label) in [(7, "ruc"), (8, "chart_plan_type")] {
        if row[index].trim().is_empty() || row[index].chars().any(char::is_control) {
            return Err(format!("row {line}: {label} must be a non-empty single line").into());
        }
    }
    if row[4].chars().any(char::is_control) {
        return Err(format!("row {line}: extended_report_name must be a single line").into());
    }
    let source_required = matches!(row[9].as_str(), "shared" | "copy" | "pcge2020_model");
    if !matches!(
        row[9].as_str(),
        "shared" | "new" | "copy" | "pcge2011" | "pcge2020_csv" | "pcge2020_model"
    ) {
        return Err(format!(
            "row {line}: chart_plan_mode must be shared, new, copy, pcge2011, pcge2020_csv, or pcge2020_model"
        )
        .into());
    }
    if source_required {
        if row[10].len() != 2
            || !row[10].bytes().all(|byte| byte.is_ascii_alphanumeric())
            || row[10] == row[0]
        {
            return Err(format!(
                "row {line}: chart_plan_source must name another two-character company"
            )
            .into());
        }
    } else if !row[10].is_empty() {
        return Err(format!(
            "row {line}: chart_plan_source is only used by shared, copy, or pcge2020_model mode"
        )
        .into());
    }
    if !matches!(row[11].as_str(), "S" | "N") {
        return Err(format!("row {line}: migrate_annexes must be S or N").into());
    }
    if !matches!(row[9].as_str(), "copy" | "pcge2020_model") && row[11] != "N" {
        return Err(format!(
            "row {line}: migrate_annexes is only used by copy or pcge2020_model mode"
        )
        .into());
    }
    Ok(())
}

pub(crate) fn valid_year(value: &str) -> bool {
    value.len() == 4
        && value.bytes().all(|byte| byte.is_ascii_digit())
        && value
            .parse::<u16>()
            .is_ok_and(|year| (1900..=9999).contains(&year))
}

fn valid_period(value: &str) -> bool {
    let Some((year, month)) = value.split_once('-') else {
        return false;
    };
    valid_year(year)
        && month.len() == 2
        && month
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}

pub(crate) fn read(path: &Path) -> Result<Vec<Row>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().trim(csv::Trim::All).from_path(path)?;
    if reader.headers()?.iter().ne(HEADERS) {
        return Err(format!("company columns must be {}", HEADERS.join(",")).into());
    }
    let mut rows = Vec::new();
    let mut codes = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row: Row = record?.iter().map(str::to_owned).collect();
        let line = index + 2;
        validate(&row, line)?;
        if !codes.insert(row[0].clone()) {
            return Err(format!("row {line}: duplicate company code {}", row[0]).into());
        }
        rows.push(row);
    }
    validate_sources(&rows)?;
    Ok(rows)
}

fn validate_sources(rows: &[Row]) -> Result<(), Box<dyn Error>> {
    let codes: HashSet<_> = rows.iter().map(|row| row[0].as_str()).collect();
    for (index, row) in rows.iter().enumerate() {
        if !row[10].is_empty() && !codes.contains(row[10].as_str()) {
            return Err(format!(
                "row {}: chart-plan source company {} was not found",
                index + 2,
                row[10]
            )
            .into());
        }
        if row[9] == "shared" {
            let source = company_row(rows, &row[10])?;
            if row[2] != source[2] {
                return Err(format!(
                    "row {}: shared chart source company {} must use the same exercise as company {}",
                    index + 2,
                    row[10],
                    row[0]
                )
                .into());
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_account_csv(data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header))
    {
        return Err("account CSV has empty or duplicate columns".into());
    }
    for field in ["code", "name", "type"] {
        if !headers.iter().any(|header| header == field) {
            return Err(format!("account CSV is missing {field}").into());
        }
    }
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "account row {} has {} columns; expected {}",
                index + 2,
                row.len(),
                headers.len()
            )
            .into());
        }
    }
    crate::contabilidad::plan_de_cuentas::load_account_settings(data)?;
    Ok(())
}

pub(crate) fn validate_general_table(data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let deleted = crate::vouchers::column(&headers, "_deleted")?;
    crate::vouchers::column(&headers, "TCOD")?;
    crate::vouchers::column(&headers, "TCLAVE")?;
    crate::vouchers::column(&headers, "TDESCRI")?;
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != headers.len() {
            return Err(format!(
                "row {}: general-table row has the wrong number of columns",
                index + 2
            )
            .into());
        }
        crate::vouchers::deleted(&record[deleted])
            .map_err(|error| format!("row {}: {error}", index + 2))?;
    }
    Ok(())
}

pub(crate) fn company_row<'a>(rows: &'a [Row], code: &str) -> Result<&'a Row, Box<dyn Error>> {
    rows.iter()
        .find(|row| row[0] == code)
        .ok_or_else(|| format!("company {code} was not found").into())
}

fn shared_owner(rows: &[Row], code: &str) -> Result<String, Box<dyn Error>> {
    let mut current = code;
    let mut visited = HashSet::new();
    loop {
        if !visited.insert(current) {
            return Err(format!("company chart sharing contains a cycle at {current}").into());
        }
        let row = company_row(rows, current)?;
        if row[9] != "shared" {
            return Ok(row[0].clone());
        }
        current = &row[10];
    }
}

pub(crate) fn write(rows: &[Row], mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&[], out)
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.trim().to_lowercase();
    let rows = read(path)?;
    let rows: Vec<_> = rows
        .into_iter()
        .filter(|row| {
            query.is_empty()
                || row
                    .iter()
                    .any(|field| field.to_lowercase().contains(&query))
        })
        .collect();
    write(&rows, out)
}

pub fn consultar(path: &Path, code: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let row = company_row(&rows, code)?;
    write(std::slice::from_ref(row), out)
}

pub fn agregar(path: &Path, fields: &[String], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut fields = fields.to_vec();
    normalize_empty_fields(&mut fields);
    validate(&fields, 2)?;
    let mut rows = read(path)?;
    if rows.iter().any(|row| row[0] == fields[0]) {
        return Err(format!("company {} already exists", fields[0]).into());
    }
    rows.push(fields);
    validate_sources(&rows)?;
    write(&rows, out)
}

pub fn modificar(
    path: &Path,
    code: &str,
    fields: &[String],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if fields.len() != HEADERS.len() - 1 {
        return Err(format!("modificar expects {} fields", HEADERS.len() - 1).into());
    }
    let mut rows = read(path)?;
    let row = rows
        .iter_mut()
        .find(|row| row[0] == code)
        .ok_or_else(|| format!("company {code} was not found"))?;
    row.truncate(1);
    row.extend(fields.iter().cloned());
    normalize_empty_fields(row);
    validate(row, 2)?;
    validate_sources(&rows)?;
    write(&rows, out)
}

pub fn nuevo_ejercicio(
    path: &Path,
    code: &str,
    exercise: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read(path)?;
    set_exercise(&mut rows, code, exercise)?;
    write(&rows, out)
}

pub(crate) fn set_exercise(
    rows: &mut [Row],
    code: &str,
    exercise: &str,
) -> Result<(), Box<dyn Error>> {
    if !valid_year(exercise) {
        return Err("exercise must be a four-digit year".into());
    }
    let row = rows
        .iter_mut()
        .find(|row| row[0] == code)
        .ok_or_else(|| format!("company {code} was not found"))?;
    if exercise <= row[2].as_str() {
        return Err("new exercise must be later than the current exercise".into());
    }
    row[2] = exercise.to_owned();
    Ok(())
}

pub fn preparar_plan(
    path: &Path,
    code: &str,
    data_root: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let row = company_row(&rows, code)?;
    match row[9].as_str() {
        "new" => {
            if data_root.is_some() {
                return Err("new chart setup does not accept DATA_ROOT".into());
            }
            let mut writer = csv::Writer::from_writer(&mut out);
            writer.write_record(["code", "name", "type"])?;
            writer.flush()?;
        }
        "copy" => {
            let data_root = data_root.ok_or("copy chart setup requires DATA_ROOT")?;
            let (source_owner, source_path) =
                dataset_location(&rows, &row[10], "accounts", data_root)?;
            let (target_owner, _) = dataset_location(&rows, code, "accounts", data_root)?;
            if source_owner == target_owner {
                return Err("copy chart source resolves to the target dataset".into());
            }
            let data = fs::read(source_path)?;
            validate_account_csv(&data)?;
            out.write_all(&data)?;
        }
        "shared" => {
            return Err(format!(
                "company {code} uses a shared chart; resolve its owner with ctcias rutas"
            )
            .into());
        }
        "pcge2011" => {
            let data_root = data_root.ok_or("PCGE 2011 chart setup requires DATA_ROOT")?;
            let source = data_root.join("CPL01.csv");
            let mut accounts = Vec::new();
            crate::contabilidad::plan_de_cuentas::import_accounts(&source, &mut accounts)?;
            validate_account_csv(&accounts)?;
            out.write_all(&accounts)?;
        }
        "pcge2020_csv" | "pcge2020_model" => {
            let data_root = data_root.ok_or("PCGE 2020 CSV chart setup requires TEMPLATE_ROOT")?;
            let source = data_root.join("PCGE2020").join("accounts.csv");
            let data = fs::read(source)?;
            validate_account_csv(&data)?;
            if crate::contabilidad::plan_de_cuentas::load_active_account_names(&data)?.is_empty() {
                return Err("PCGE 2020 chart template contains no active accounts".into());
            }
            out.write_all(&data)?;
        }
        _ => return Err("company has an invalid chart-plan mode".into()),
    }
    Ok(())
}

pub fn preparar_pcge2020(
    path: &Path,
    code: &str,
    template_root: &Path,
    data_root: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let company = company_row(&rows, code)?;
    if company[9] != "pcge2020_csv" {
        return Err("PCGE 2020 bundle setup requires pcge2020_csv mode".into());
    }

    let template_dir = template_root.join("PCGE2020");
    let mut files = Vec::new();
    for filename in [
        "accounts.csv",
        "annexes.csv",
        "closing.csv",
        "CTG.csv",
        "transferencias.csv",
    ] {
        files.push((filename, fs::read(template_dir.join(filename))?));
    }
    let accounts = &files[0].1;
    validate_account_csv(accounts)?;
    if crate::contabilidad::plan_de_cuentas::load_active_account_names(accounts)?.is_empty() {
        return Err("PCGE 2020 chart template contains no active accounts".into());
    }
    crate::contabilidad::anexos::load_keys(&files[1].1)?;
    crate::contabilidad::ctcier01::validate_template(&files[2].1, accounts)?;
    validate_general_table(&files[3].1)?;
    crate::contabilidad::transferencias::validate_template(&files[4].1)?;

    fs::create_dir_all(data_root)?;
    let destination = data_root.join(code);
    if destination.exists() {
        return Err(format!(
            "PCGE 2020 destination {} already exists",
            destination.display()
        )
        .into());
    }
    fs::create_dir(&destination)?;
    let write_result: Result<(), Box<dyn Error>> = (|| {
        for (filename, data) in &files {
            fs::write(destination.join(filename), data)?;
        }
        Ok(())
    })();
    if let Err(error) = write_result {
        if fs::remove_dir_all(&destination).is_err() {
            return Err(format!(
                "failed to write PCGE 2020 dataset ({error}); incomplete directory could not be removed"
            )
            .into());
        }
        return Err(error);
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["file", "bytes"])?;
    for (filename, data) in files {
        let bytes = data.len().to_string();
        writer.write_record([filename, bytes.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn migrar_anexos(
    path: &Path,
    code: &str,
    data_root: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let row = company_row(&rows, code)?;
    if row[9] != "copy" || row[11] != "S" {
        return Err("annex migration requires copy mode with migrate_annexes=S".into());
    }
    let (source_owner, source_path) = dataset_location(&rows, &row[10], "annexes", data_root)?;
    let (target_owner, _) = dataset_location(&rows, code, "annexes", data_root)?;
    if source_owner == target_owner {
        return Err("annex source resolves to the target dataset".into());
    }
    let data = fs::read(source_path)?;
    crate::contabilidad::anexos::load_keys(&data)?;
    out.write_all(&data)?;
    Ok(())
}

pub fn migrar_tabla_general(
    path: &Path,
    code: &str,
    data_root: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let row = company_row(&rows, code)?;
    if row[9] != "copy" {
        return Err("general-table migration requires copy mode".into());
    }
    let (source_owner, source_path) =
        dataset_location(&rows, &row[10], "general-tables", data_root)?;
    let (target_owner, _) = dataset_location(&rows, code, "general-tables", data_root)?;
    if source_owner == target_owner {
        return Err("general-table source resolves to the target dataset".into());
    }
    let data = fs::read(source_path)?;
    validate_general_table(&data)?;
    out.write_all(&data)?;
    Ok(())
}

pub(crate) fn dataset_location(
    rows: &[Row],
    code: &str,
    dataset: &str,
    data_root: &Path,
) -> Result<(String, std::path::PathBuf), Box<dyn Error>> {
    if data_root.as_os_str().is_empty() {
        return Err("data root is required".into());
    }
    let filename = match dataset {
        "accounts" => "accounts.csv",
        "annexes" => "annexes.csv",
        "general-tables" => "CTG.csv",
        "closing-rules" => "closing.csv",
        "cost-center-transfers" => "transferencias.csv",
        "bank-accounts" => "bank-accounts.csv",
        "cashflow" => "cashflow.csv",
        "equity-items" => "equity-items.csv",
        _ => PARAMETER_DATASETS
            .iter()
            .find_map(|(name, filename)| (*name == dataset).then_some(*filename))
            .ok_or_else(|| format!("unsupported company dataset {dataset}"))?,
    };
    let company = company_row(rows, code)?;
    let shared_chart_dataset =
        company[9] == "shared" && matches!(dataset, "accounts" | "general-tables");
    let owner = if shared_chart_dataset {
        shared_owner(rows, code)?
    } else {
        code.to_owned()
    };
    let owner_company = company_row(rows, &owner)?;
    if dataset != "annexes" {
        let exercise_file = data_root
            .join(&owner)
            .join(&owner_company[2])
            .join(filename);
        if exercise_file.is_file() {
            return Ok((owner, exercise_file));
        }
    }
    let path = data_root.join(&owner).join(filename);
    Ok((owner, path))
}

pub fn rutas(
    path: &Path,
    code: &str,
    data_root: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let rows = read(path)?;
    let mut routes = Vec::new();
    let datasets = [
        "accounts",
        "annexes",
        "general-tables",
        "closing-rules",
        "cost-center-transfers",
        "bank-accounts",
        "cashflow",
        "equity-items",
    ];
    for dataset in datasets
        .into_iter()
        .chain(PARAMETER_DATASETS.iter().map(|(dataset, _)| *dataset))
    {
        let (owner, path) = dataset_location(&rows, code, dataset, data_root)?;
        let path = path
            .into_os_string()
            .into_string()
            .map_err(|_| "workspace paths must be valid UTF-8")?;
        routes.push((dataset, owner, path));
    }
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["dataset", "owner_company", "path"])?;
    for (dataset, owner, path) in routes {
        writer.write_record([dataset, owner.as_str(), path.as_str()])?;
    }
    writer.flush()?;
    Ok(())
}
