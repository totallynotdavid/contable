use crate::{
    contabilidad::{anexos, comprobantes, ctcond01},
    vouchers::deleted,
};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Text(usize),
    Date,
    Number(usize),
}

pub(crate) struct Column {
    pub(crate) name: &'static str,
    pub(crate) kind: Kind,
}

pub(crate) const COLUMNS: [Column; 73] = [
    Column {
        name: "ND_CSUBDIA",
        kind: Kind::Text(6),
    },
    Column {
        name: "ND_CCOMPRO",
        kind: Kind::Text(6),
    },
    Column {
        name: "ND_TIPREG",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_FECCOM",
        kind: Kind::Date,
    },
    Column {
        name: "ND_CODMON",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_CCOSTO",
        kind: Kind::Text(6),
    },
    Column {
        name: "ND_AVANEXO",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_CCODANE",
        kind: Kind::Text(18),
    },
    Column {
        name: "ND_VANEREF",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_CODAREF",
        kind: Kind::Text(18),
    },
    Column {
        name: "ND_TIPDOC",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_NUMDOC",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_FECDOC",
        kind: Kind::Date,
    },
    Column {
        name: "ND_FECVTO",
        kind: Kind::Date,
    },
    Column {
        name: "ND_ORIMPOR",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMPOR",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMPOR",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_ORIMTRI",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMTRI",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMTRI",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_ORIMVAL",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMVAL",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMVAL",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_TIPRENT",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_ORLQENA",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNLQENA",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USLQENA",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_ORIMREN",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMREN",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMREN",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_CTASRET",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_TASRETE",
        kind: Kind::Number(6),
    },
    Column {
        name: "ND_ORIMRET",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMRET",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMRET",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_EXONERA",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_CESTADO",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_TASAIGV",
        kind: Kind::Number(6),
    },
    Column {
        name: "ND_ORIMIGV",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_MNIMIGV",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_USIMIGV",
        kind: Kind::Number(2),
    },
    Column {
        name: "ND_TIPCAM",
        kind: Kind::Number(6),
    },
    Column {
        name: "ND_TDOCADU",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_CODADU",
        kind: Kind::Text(3),
    },
    Column {
        name: "ND_NDOCADU",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_VANEBEN",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_CODABEN",
        kind: Kind::Text(18),
    },
    Column {
        name: "ND_DCBPIGV",
        kind: Kind::Text(4),
    },
    Column {
        name: "ND_NUMORDF",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_MODSERV",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_APLIMP",
        kind: Kind::Text(1),
    },
    Column {
        name: "ND_CMONREF",
        kind: Kind::Text(4),
    },
    Column {
        name: "ND_TCAMREF",
        kind: Kind::Number(6),
    },
    Column {
        name: "ND_CGLOSA",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_DGLOSA",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_USERCRE",
        kind: Kind::Text(10),
    },
    Column {
        name: "ND_DFECCRE",
        kind: Kind::Date,
    },
    Column {
        name: "ND_USERMOD",
        kind: Kind::Text(10),
    },
    Column {
        name: "ND_DFECMOD",
        kind: Kind::Date,
    },
    Column {
        name: "ND_CPERIOD",
        kind: Kind::Text(8),
    },
    Column {
        name: "ND_CPERIOP",
        kind: Kind::Text(8),
    },
    Column {
        name: "ND_CNUMUNI",
        kind: Kind::Text(40),
    },
    Column {
        name: "ND_CSECUEN",
        kind: Kind::Text(10),
    },
    Column {
        name: "ND_CNUMIDP",
        kind: Kind::Text(15),
    },
    Column {
        name: "ND_CRAZSOP",
        kind: Kind::Text(60),
    },
    Column {
        name: "ND_CDIRECP",
        kind: Kind::Text(60),
    },
    Column {
        name: "ND_CNACIOP",
        kind: Kind::Text(4),
    },
    Column {
        name: "ND_CVINCUP",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_CCONVEP",
        kind: Kind::Text(2),
    },
    Column {
        name: "ND_CNUMIDB",
        kind: Kind::Text(15),
    },
    Column {
        name: "ND_CRAZSOB",
        kind: Kind::Text(60),
    },
    Column {
        name: "ND_CNACIOB",
        kind: Kind::Text(4),
    },
    Column {
        name: "ND_CTIPORG",
        kind: Kind::Text(1),
    },
];

type Key = (String, String, String, String);
type Records = BTreeMap<Key, Vec<String>>;
const ACCOUNT_ROLE_COLUMN: &str = "ctgnd_account_role";

pub(crate) fn headers() -> impl Iterator<Item = &'static str> {
    COLUMNS.iter().map(|column| column.name)
}

pub(crate) fn field(name: &str) -> usize {
    COLUMNS
        .iter()
        .position(|column| column.name == name)
        .unwrap()
}

fn key(row: &[String]) -> Key {
    (
        row[field("ND_CSUBDIA")].clone(),
        row[field("ND_CCOMPRO")].clone(),
        row[field("ND_TIPREG")].clone(),
        row[field("ND_CTIPORG")].clone(),
    )
}

pub(crate) fn validate_row(row: &[String], line: usize) -> Result<(), Box<dyn Error>> {
    if row.len() != COLUMNS.len() {
        return Err(format!("row {line}: expected {} fields", COLUMNS.len()).into());
    }
    for (column, value) in COLUMNS.iter().zip(row) {
        if value.contains(['\r', '\n']) {
            return Err(format!("row {line}: {} contains a line break", column.name).into());
        }
        match column.kind {
            Kind::Text(width) if value.chars().count() > width => {
                return Err(
                    format!("row {line}: {} exceeds {width} characters", column.name).into(),
                );
            }
            Kind::Date if !value.is_empty() && !comprobantes::valid_date(value) => {
                return Err(format!("row {line}: {} must use YYYY-MM-DD", column.name).into());
            }
            Kind::Number(scale) if !value.is_empty() => {
                let unsigned = value.strip_prefix('-').unwrap_or(value);
                let (whole, decimals) = unsigned.split_once('.').unwrap_or((unsigned, ""));
                let valid_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
                let parsed = value.parse::<f64>().ok();
                if whole.is_empty()
                    || !valid_digits(whole)
                    || !valid_digits(decimals)
                    || (unsigned.contains('.') && decimals.is_empty())
                    || decimals.len() > scale
                    || parsed.is_none_or(|number| !number.is_finite())
                {
                    return Err(format!("row {line}: invalid precision for {}", column.name).into());
                }
            }
            _ => {}
        }
    }
    for name in [
        "ND_CSUBDIA",
        "ND_CCOMPRO",
        "ND_TIPREG",
        "ND_FECCOM",
        "ND_CODMON",
        "ND_CCODANE",
        "ND_TIPDOC",
        "ND_NUMDOC",
        "ND_FECDOC",
        "ND_CNUMIDP",
        "ND_CRAZSOP",
        "ND_CNACIOP",
        "ND_CTIPORG",
    ] {
        if row[field(name)].trim().is_empty() {
            return Err(format!("row {line}: {name} is required").into());
        }
    }
    if !matches!(row[field("ND_TIPREG")].as_str(), "S" | "B") {
        return Err(format!("row {line}: ND_TIPREG must be S (service) or B (goods)").into());
    }
    if row[field("ND_TIPCAM")]
        .parse::<f64>()
        .is_ok_and(|rate| rate <= 0.0)
        || row[field("ND_TCAMREF")]
            .parse::<f64>()
            .is_ok_and(|rate| rate <= 0.0)
    {
        return Err(format!("row {line}: populated exchange rates must be positive").into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Records, Box<dyn Error>> {
    Ok(read_rows(path)?
        .into_iter()
        .map(|row| (key(&row), row))
        .collect())
}

pub(crate) fn read_rows(path: &Path) -> Result<Vec<Vec<String>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(headers()) {
        return Err(format!(
            "CTGND columns must be {}",
            headers().collect::<Vec<_>>().join(",")
        )
        .into());
    }
    let mut records = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?.iter().map(str::to_owned).collect::<Vec<_>>();
        let line = index + 2;
        validate_row(&row, line)?;
        if !keys.insert(key(&row)) {
            return Err(format!("row {line}: duplicate CTGND key").into());
        }
        records.push(row);
    }
    Ok(records)
}

fn read_entry(path: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let records = read(path)?;
    if records.len() != 1 {
        return Err("entry CSV must contain exactly one CTGND record".into());
    }
    Ok(records
        .into_values()
        .next()
        .expect("one record was checked"))
}

fn write(records: &Records, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(headers())?;
    for row in records.values() {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn serialize_rows(rows: &[Vec<String>]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(headers())?;
    for row in rows {
        writer.write_record(row)?;
    }
    Ok(writer.into_inner()?)
}

pub fn inicializar(out: impl Write) -> Result<(), Box<dyn Error>> {
    write(&Records::new(), out)
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(headers())?;
    writer.write_record(std::iter::repeat_n("", COLUMNS.len()))?;
    writer.flush()?;
    Ok(())
}

pub fn plantilla_comprobante(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let columns = comprobantes::unique_columns(&headers, "voucher")?;
    if !columns.contains_key("account") {
        return Err("voucher template requires an account column".into());
    }
    if columns.contains_key(ACCOUNT_ROLE_COLUMN) {
        return Err(format!("voucher template already has {ACCOUNT_ROLE_COLUMN}").into());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(headers.iter().chain([ACCOUNT_ROLE_COLUMN]))?;
    for (index, record) in reader.records().enumerate() {
        let mut row = record?;
        if row.len() != headers.len() {
            return Err(format!("voucher row {} has the wrong number of fields", index + 2).into());
        }
        row.push_field("");
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let query = query.trim().to_lowercase();
    let selected = read(path)?
        .into_iter()
        .filter(|(_, row)| {
            query.is_empty()
                || row
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query))
        })
        .collect();
    write(&selected, out)
}

pub fn consultar(
    path: &Path,
    subjournal: &str,
    voucher: &str,
    register_type: &str,
    origin_type: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let records = read(path)?;
    let selected = records
        .into_iter()
        .filter(|(record_key, _)| {
            record_key
                == &(
                    subjournal.to_owned(),
                    voucher.to_owned(),
                    register_type.to_owned(),
                    origin_type.to_owned(),
                )
        })
        .collect::<Records>();
    if selected.is_empty() {
        return Err("non-domiciled purchase record not found".into());
    }
    write(&selected, out)
}

pub fn validar(
    path: &Path,
    documents_path: &Path,
    subjournals_path: &Path,
    currencies_path: &Path,
    igv_documents_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let documents = load_codes(documents_path, "document_type", &["document_type", "side"])?;
    let subjournals = load_codes(subjournals_path, "subjournal", &["subjournal"])?;
    let currencies = load_codes(
        currencies_path,
        "currency",
        &["currency", "description", "account"],
    )?;
    let igv_documents = igv_documents_path.map(read_igv_documents).transpose()?;
    let records = read(path)?;
    for (index, row) in records.values().enumerate() {
        let line = index + 2;
        if !documents.contains(&row[field("ND_TIPDOC")]) {
            return Err(format!(
                "row {line}: document type is not configured for non-domiciled purchases"
            )
            .into());
        }
        if !subjournals.contains(&row[field("ND_CSUBDIA")]) {
            return Err(format!(
                "row {line}: subjournal is not configured for non-domiciled purchases"
            )
            .into());
        }
        let reference_currency = &row[field("ND_CMONREF")];
        if !reference_currency.is_empty() && !currencies.contains(reference_currency) {
            return Err(format!("row {line}: reference currency is not configured").into());
        }
        validate_igv_document(row, igv_documents.as_ref())
            .map_err(|error| format!("row {line}: {error}"))?;
    }
    write(&records, out)
}

pub fn importar_documentos_igv(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("general-table CSV has empty or duplicate columns".into());
    }
    let index = |preferred: &str, legacy: &str| {
        headers
            .iter()
            .position(|header| header == preferred)
            .or_else(|| headers.iter().position(|header| header == legacy))
            .ok_or_else(|| {
                format!("general-table CSV requires {preferred} (or legacy column {legacy})")
            })
    };
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let table = index("table", "TCOD")?;
    let code = index("code", "TCLAVE")?;
    let description = index("name", "TDESCRI")?;
    let mut documents = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("row {line}: general-table row has the wrong number of columns").into(),
            );
        }
        if let Some(index) = is_deleted
            && deleted(&row[index])?
        {
            continue;
        }
        if row.get(table).is_none_or(|value| value.trim() != "06") {
            continue;
        }
        let name = row.get(description).unwrap_or_default();
        if name.chars().skip(58).take(2).collect::<String>() != "46" {
            continue;
        }
        let code = row.get(code).unwrap_or_default().trim_end();
        if code.is_empty() || code.chars().count() > 4 {
            return Err(format!(
                "row {line}: eligible IGV document code must contain 1 to 4 characters"
            )
            .into());
        }
        if documents
            .insert(code.to_owned(), name.trim_end().to_owned())
            .is_some()
        {
            return Err(format!("row {line}: duplicate eligible IGV document {code}").into());
        }
    }
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["document_type", "description"])?;
    for (code, description) in documents {
        writer.write_record([code, description])?;
    }
    writer.flush()?;
    Ok(())
}

fn read_igv_documents(path: &Path) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader
        .headers()?
        .iter()
        .ne(["document_type", "description"])
    {
        return Err("IGV payment document columns must be document_type,description".into());
    }
    let mut documents = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let line = index + 2;
        if record.len() != 2
            || record[0].trim().is_empty()
            || record[0].chars().count() > 4
            || record[1].trim().is_empty()
            || record[1].chars().skip(58).take(2).collect::<String>() != "46"
        {
            return Err(format!("row {line}: invalid IGV payment document").into());
        }
        if !documents.insert(record[0].to_owned()) {
            return Err(
                format!("row {line}: duplicate IGV payment document {}", &record[0]).into(),
            );
        }
    }
    Ok(documents)
}

fn validate_igv_document(
    row: &[String],
    documents: Option<&HashSet<String>>,
) -> Result<(), Box<dyn Error>> {
    let document = &row[field("ND_DCBPIGV")];
    if document.is_empty() {
        return Ok(());
    }
    let documents = documents
        .ok_or("ND_DCBPIGV is populated; provide the Table 06 IGV payment document catalog")?;
    if !documents.contains(document) {
        return Err(
            format!("ND_DCBPIGV {document} is not a configured IGV payment document").into(),
        );
    }
    Ok(())
}

fn load_codes(
    path: &Path,
    key: &str,
    expected_headers: &[&str],
) -> Result<HashSet<String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(expected_headers.iter().copied()) {
        return Err(format!(
            "{} columns must be {}",
            path.display(),
            expected_headers.join(",")
        )
        .into());
    }
    let column = headers
        .iter()
        .position(|name| name == key)
        .ok_or_else(|| format!("{key} column is required"))?;
    let mut values = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != headers.len() {
            return Err(format!(
                "{} row {} has {} fields; expected {}",
                path.display(),
                index + 2,
                row.len(),
                headers.len()
            )
            .into());
        }
        let value = row.get(column).unwrap_or_default();
        if value.is_empty() || !values.insert(value.to_owned()) {
            return Err(format!(
                "{} row {} has an empty or duplicate {key}",
                path.display(),
                index + 2
            )
            .into());
        }
    }
    Ok(values)
}

pub fn existe_comprobante(
    path: &Path,
    subjournal: &str,
    voucher: &str,
) -> Result<bool, Box<dyn Error>> {
    Ok(read(path)?
        .keys()
        .any(|record_key| record_key.0 == subjournal && record_key.1 == voucher))
}

pub fn registrar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    voucher: &Path,
    accounts: &Path,
    journal_out: &Path,
    states_out: &Path,
    subjournals: &Path,
    non_domiciled_subjournals: &Path,
    cost_centers: Option<&Path>,
    annexes: &Path,
    document_types: Option<&Path>,
    records: &Path,
    entry: &Path,
    documents: &Path,
    currencies: &Path,
    other_taxes: &Path,
    expenses: &Path,
    settings: &Path,
    records_out: &Path,
    igv_documents: Option<&Path>,
    areas: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut existing = read(records)?;
    let row = read_entry(entry)?;
    let record_key = key(&row);
    if existing.contains_key(&record_key) {
        return Err("non-domiciled purchase record already exists".into());
    }
    let igv_document_codes = igv_documents.map(read_igv_documents).transpose()?;
    validate_catalog_row(
        &row,
        documents,
        non_domiciled_subjournals,
        currencies,
        igv_document_codes.as_ref(),
    )?;
    anexos::validar_perfil_proveedor(
        annexes,
        &row[field("ND_AVANEXO")],
        &row[field("ND_CCODANE")],
        &row[field("ND_CNUMIDP")],
        &row[field("ND_CNACIOP")],
    )?;
    validate_voucher_link(&row, voucher)?;
    let roles = ctcond01::AccountRoles::load(expenses, other_taxes, settings)?;
    let voucher_without_role = validate_and_strip_account_roles(&fs::read(voucher)?, &row, &roles)?;
    existing.insert(record_key, row);

    let final_paths = [journal_out, states_out, records_out];
    let mut input_paths = vec![
        periods,
        states,
        journal,
        voucher,
        accounts,
        subjournals,
        non_domiciled_subjournals,
        records,
        entry,
        documents,
        currencies,
        other_taxes,
        expenses,
        settings,
    ];
    input_paths.extend(cost_centers);
    input_paths.push(annexes);
    input_paths.extend(document_types);
    input_paths.extend(igv_documents);
    input_paths.extend(areas);
    for (index, path) in final_paths.iter().enumerate() {
        if path.exists() {
            return Err(format!("output already exists: {}", path.display()).into());
        }
        if input_paths.iter().any(|input| *input == *path)
            || final_paths
                .iter()
                .skip(index + 1)
                .any(|other| *other == *path)
        {
            return Err("output paths must be distinct from each other and from inputs".into());
        }
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
            && !parent.is_dir()
        {
            return Err(format!("output directory does not exist: {}", parent.display()).into());
        }
    }

    let staged = [
        temporary_sibling(journal_out),
        temporary_sibling(states_out),
        temporary_sibling(records_out),
    ];
    let voucher_without_role_path = temporary_sibling(voucher);
    let mut voucher_without_role_created = false;
    let mut published = Vec::new();
    let result = (|| -> Result<(), Box<dyn Error>> {
        let mut role_voucher = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&voucher_without_role_path)?;
        voucher_without_role_created = true;
        role_voucher.write_all(&voucher_without_role)?;
        role_voucher.flush()?;
        drop(role_voucher);

        let mut records_bytes = Vec::new();
        write(&existing, &mut records_bytes)?;
        fs::write(&staged[2], records_bytes)?;
        let mut sink = std::io::sink();
        comprobantes::registrar(
            periods,
            states,
            journal,
            &voucher_without_role_path,
            accounts,
            &staged[0],
            &staged[1],
            subjournals,
            cost_centers,
            Some(annexes),
            document_types,
            areas,
            None,
            &mut sink,
        )?;
        fs::remove_file(&voucher_without_role_path)?;
        voucher_without_role_created = false;
        for (index, destination) in final_paths.iter().enumerate() {
            publish_new_file(&staged[index], destination, &mut published)?;
        }
        Ok(())
    })();
    if result.is_err() {
        if voucher_without_role_created {
            let _ = fs::remove_file(&voucher_without_role_path);
        }
        for path in &staged {
            let _ = fs::remove_file(path);
        }
        for path in published {
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
        return result;
    }
    writeln!(out, "{}", journal_out.display())?;
    writeln!(out, "{}", states_out.display())?;
    writeln!(out, "{}", records_out.display())?;
    Ok(())
}

fn validate_and_strip_account_roles(
    voucher: &[u8],
    entry: &[String],
    roles: &ctcond01::AccountRoles,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(voucher);
    let headers = reader.headers()?.clone();
    let columns = comprobantes::unique_columns(&headers, "voucher")?;
    let account = *columns
        .get("account")
        .ok_or("voucher template requires an account column")?;
    let role = *columns
        .get(ACCOUNT_ROLE_COLUMN)
        .ok_or("voucher template requires a ctgnd_account_role column")?;
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(
        headers
            .iter()
            .enumerate()
            .filter_map(|(index, header)| (index != role).then_some(header)),
    )?;
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let line = index + 2;
        if row.len() != headers.len() {
            return Err(format!("voucher row {line} has the wrong number of fields").into());
        }
        roles
            .validate_role(&row[role], &row[account], &entry[field("ND_TIPREG")])
            .map_err(|error| format!("voucher row {line}: {error}"))?;
        writer.write_record(
            row.iter()
                .enumerate()
                .filter_map(|(index, value)| (index != role).then_some(value)),
        )?;
    }
    Ok(writer.into_inner()?)
}

pub fn eliminar_comprobante(
    periods: &Path,
    states: &Path,
    journal: &Path,
    records: &Path,
    subjournal: &str,
    voucher: &str,
    journal_out: &Path,
    states_out: &Path,
    records_out: &Path,
) -> Result<(), Box<dyn Error>> {
    if subjournal.is_empty() || voucher.is_empty() {
        return Err("subjournal and voucher are required".into());
    }

    let mut rows = read_rows(records)?;
    let initial_len = rows.len();
    let record_subjournal = field("ND_CSUBDIA");
    let record_voucher = field("ND_CCOMPRO");
    rows.retain(|row| row[record_subjournal] != subjournal || row[record_voucher] != voucher);
    if rows.len() == initial_len {
        return Err("non-domiciled purchase record not found for voucher".into());
    }

    let (journal_bytes, states_bytes) =
        comprobantes::preparar_eliminacion(periods, states, journal, subjournal, voucher)?;
    let records_bytes = serialize_rows(&rows)?;
    comprobantes::write_new_files(
        &[
            (journal_out, &journal_bytes),
            (states_out, &states_bytes),
            (records_out, &records_bytes),
        ],
        &[periods, states, journal, records],
    )
}

fn validate_catalog_row(
    row: &[String],
    documents: &Path,
    subjournals: &Path,
    currencies: &Path,
    igv_documents: Option<&HashSet<String>>,
) -> Result<(), Box<dyn Error>> {
    let documents = load_codes(documents, "document_type", &["document_type", "side"])?;
    let subjournals = load_codes(subjournals, "subjournal", &["subjournal"])?;
    let currencies = load_codes(
        currencies,
        "currency",
        &["currency", "description", "account"],
    )?;
    if !documents.contains(&row[field("ND_TIPDOC")]) {
        return Err("document type is not configured for non-domiciled purchases".into());
    }
    if !subjournals.contains(&row[field("ND_CSUBDIA")]) {
        return Err("subjournal is not configured for non-domiciled purchases".into());
    }
    let reference_currency = &row[field("ND_CMONREF")];
    if !reference_currency.is_empty() && !currencies.contains(reference_currency) {
        return Err("reference currency is not configured".into());
    }
    validate_igv_document(row, igv_documents)?;
    Ok(())
}

fn validate_voucher_link(row: &[String], voucher: &Path) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(voucher)?;
    let headers = reader.headers()?.clone();
    let date = headers
        .iter()
        .position(|name| name == "date")
        .ok_or("voucher date column is required")?;
    let subjournal = headers
        .iter()
        .position(|name| name == "subjournal")
        .ok_or("voucher subjournal column is required")?;
    let number = headers
        .iter()
        .position(|name| name == "voucher")
        .ok_or("voucher number column is required")?;
    let mut found = false;
    for record in reader.records() {
        let voucher_row = record?;
        if voucher_row.get(subjournal) == Some(&row[field("ND_CSUBDIA")])
            && voucher_row.get(number) == Some(&row[field("ND_CCOMPRO")])
        {
            if voucher_row.get(date) != Some(&row[field("ND_FECCOM")]) {
                return Err("CTGND voucher date must match the journal template".into());
            }
            found = true;
        }
    }
    if !found {
        return Err("CTGND key must match the voucher template".into());
    }
    Ok(())
}

fn temporary_sibling(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(
        ".ctrgnd01-{}-{timestamp}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    path.parent().unwrap_or_else(|| Path::new(".")).join(name)
}

fn publish_new_file<'a>(
    staged: &Path,
    destination: &'a Path,
    published: &mut Vec<&'a Path>,
) -> Result<(), Box<dyn Error>> {
    let mut source = fs::File::open(staged)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)?;
    published.push(destination);
    std::io::copy(&mut source, &mut output)?;
    output.flush()?;
    output.sync_all()?;
    fs::remove_file(staged)?;
    Ok(())
}
