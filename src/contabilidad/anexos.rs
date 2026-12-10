use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 7] = [
    "type",
    "code",
    "name",
    "reference",
    "ruc",
    "currency",
    "status",
];
const TYPE_HEADERS: [&str; 2] = ["code", "name"];
const PERSON_HEADERS: [&str; 6] = [
    "person_type",
    "paternal_surname",
    "maternal_surname",
    "given_names",
    "identity_document_type",
    "identity_document_number",
];
const CONTACT_HEADERS: [&str; 6] = [
    "phone",
    "address",
    "province",
    "department",
    "country",
    "postal_code",
];
const CAO_PERSON_FIELDS: [(&str, &str); 6] = [
    ("person_type", "ATIPTRA"),
    ("paternal_surname", "APATERNO"),
    ("maternal_surname", "AMATERNO"),
    ("given_names", "ANOMBRE"),
    ("identity_document_type", "ADOCIDE"),
    ("identity_document_number", "ANUMIDE"),
];
const CAO_CONTACT_FIELDS: [(&str, &str); 6] = [
    ("phone", "ATELEFO"),
    ("address", "ADIRECC"),
    ("province", "APROVIN"),
    ("department", "ADEPART"),
    ("country", "APAIS"),
    ("postal_code", "AZONPOS"),
];

#[derive(Clone)]
struct Annex {
    kind: String,
    code: String,
    name: String,
    reference: String,
    ruc: String,
    currency: String,
    status: String,
    legacy: Vec<String>,
}

struct AnnexTable {
    legacy_headers: Vec<String>,
    records: BTreeMap<(String, String), Annex>,
}

type Types = BTreeMap<String, String>;

fn optional(value: &str) -> String {
    if value == "-" || value.trim().is_empty() {
        String::new()
    } else {
        value.to_owned()
    }
}

fn validate_text(
    value: &str,
    label: &str,
    max: usize,
    required: bool,
) -> Result<(), Box<dyn Error>> {
    if (required && value.trim().is_empty())
        || value.chars().count() > max
        || value.contains(['\n', '\r'])
    {
        return Err(format!(
            "{label} must contain {} to {max} characters on one line",
            if required { 1 } else { 0 }
        )
        .into());
    }
    Ok(())
}

fn validate_type_code(code: &str, allow_empty: bool) -> Result<(), Box<dyn Error>> {
    if code.is_empty() && allow_empty {
        return Ok(());
    }
    if code.len() != 1 || !code.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err("annex type code must be one ASCII letter or digit".into());
    }
    Ok(())
}

fn validate_type_name(name: &str) -> Result<(), Box<dyn Error>> {
    validate_text(name, "annex type name", 60, true)
}

fn parse_types(data: &[u8]) -> Result<Types, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(TYPE_HEADERS) {
        return Err(format!("annex type columns must be {}", TYPE_HEADERS.join(",")).into());
    }
    let mut types = Types::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != TYPE_HEADERS.len() {
            return Err(format!("row {row_number}: expected two annex type fields").into());
        }
        let code = row.get(0).ok_or("missing annex type code")?.to_owned();
        let name = row.get(1).ok_or("missing annex type name")?.to_owned();
        validate_type_code(&code, true).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_type_name(&name).map_err(|error| format!("row {row_number}: {error}"))?;
        if types.insert(code.clone(), name).is_some() {
            return Err(format!("duplicate annex type {code}").into());
        }
    }
    Ok(types)
}

fn read_types(path: &Path) -> Result<Types, Box<dyn Error>> {
    parse_types(&fs::read(path)?)
}

pub(crate) fn contains_type(path: &Path, code: &str) -> Result<bool, Box<dyn Error>> {
    Ok(read_types(path)?.contains_key(code))
}

pub(crate) fn load_keys(data: &[u8]) -> Result<HashSet<(String, String)>, Box<dyn Error>> {
    Ok(parse(data)?.records.into_keys().collect())
}

pub(crate) fn load_names(
    data: &[u8],
    kind: &str,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    Ok(parse(data)?
        .records
        .into_values()
        .filter(|annex| annex.kind == kind)
        .map(|annex| (annex.code, annex.name))
        .collect())
}

pub(crate) struct ReportRow {
    pub(crate) kind: String,
    pub(crate) type_name: String,
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) ruc: String,
    pub(crate) currency: String,
    pub(crate) status: String,
}

pub(crate) fn report_rows(
    path: &Path,
    types_path: &Path,
    selected_type: &str,
    order: &str,
    page_by_type: bool,
) -> Result<Vec<ReportRow>, Box<dyn Error>> {
    if !matches!(order, "codigo" | "nombre") {
        return Err("annex report order must be codigo or nombre".into());
    }
    let types = read_types(types_path)?;
    let selected_type = if selected_type == "-" {
        None
    } else {
        validate_new_type(selected_type, &types)?;
        Some(selected_type)
    };
    let table = read(path)?;
    validate_types(&table, &types)?;
    let mut annexes: Vec<_> = table
        .records
        .into_values()
        .filter(|annex| selected_type.map_or(true, |kind| annex.kind == kind))
        .collect();
    annexes.sort_by(|left, right| {
        let type_order = if page_by_type {
            left.kind.cmp(&right.kind)
        } else {
            std::cmp::Ordering::Equal
        };
        type_order
            .then_with(|| match order {
                "codigo" => left.code.cmp(&right.code),
                "nombre" => left.name.to_lowercase().cmp(&right.name.to_lowercase()),
                _ => unreachable!("order was validated"),
            })
            .then_with(|| left.kind.cmp(&right.kind))
            .then_with(|| left.code.cmp(&right.code))
    });
    let mut rows = Vec::with_capacity(annexes.len());
    for annex in annexes {
        let type_name = types
            .get(&annex.kind)
            .cloned()
            .ok_or_else(|| format!("unknown annex type {}", annex.kind))?;
        rows.push(ReportRow {
            kind: annex.kind,
            type_name,
            code: annex.code,
            name: annex.name,
            reference: annex.reference,
            ruc: annex.ruc,
            currency: annex.currency,
            status: annex.status,
        });
    }
    Ok(rows)
}

pub(crate) struct ReportIdentity {
    pub(crate) name: String,
    pub(crate) ruc: String,
}

pub(crate) struct PdbIdentity {
    pub(crate) name: String,
    pub(crate) ruc: String,
    pub(crate) person_type: String,
    pub(crate) paternal_surname: String,
    pub(crate) maternal_surname: String,
    pub(crate) given_names: String,
    pub(crate) identity_document_type: String,
    pub(crate) identity_document_number: String,
}

pub(crate) fn load_pdb_identities(
    data: &[u8],
) -> Result<BTreeMap<(String, String), PdbIdentity>, Box<dyn Error>> {
    let table = parse(data)?;
    let legacy_headers = table.legacy_headers;
    let field = |annex: &Annex, name: &str, legacy_name: &str| {
        legacy_headers
            .iter()
            .position(|header| header == name)
            .or_else(|| {
                legacy_headers
                    .iter()
                    .position(|header| header == legacy_name)
            })
            .and_then(|index| annex.legacy.get(index))
            .cloned()
            .unwrap_or_default()
    };
    Ok(table
        .records
        .into_iter()
        .map(|(key, annex)| {
            let person_type = field(&annex, "person_type", "legacy_cao_atiptra");
            let paternal_surname = field(&annex, "paternal_surname", "legacy_cao_apaterno");
            let maternal_surname = field(&annex, "maternal_surname", "legacy_cao_amaterno");
            let given_names = field(&annex, "given_names", "legacy_cao_anombre");
            let identity_document_type =
                field(&annex, "identity_document_type", "legacy_cao_adocide");
            let identity_document_number =
                field(&annex, "identity_document_number", "legacy_cao_anumide");
            (
                key,
                PdbIdentity {
                    name: annex.name,
                    ruc: annex.ruc,
                    person_type,
                    paternal_surname,
                    maternal_surname,
                    given_names,
                    identity_document_type,
                    identity_document_number,
                },
            )
        })
        .collect())
}

pub(crate) fn load_report_identities(
    data: &[u8],
) -> Result<BTreeMap<(String, String), ReportIdentity>, Box<dyn Error>> {
    Ok(parse(data)?
        .records
        .into_values()
        .map(|annex| {
            (
                (annex.kind, annex.code),
                ReportIdentity {
                    name: annex.name,
                    ruc: annex.ruc,
                },
            )
        })
        .collect())
}

fn write_types(types: Types, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(TYPE_HEADERS)?;
    for (code, name) in types {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn importar_tipos(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let mut types = Types::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || row.get(table) != Some("07") {
            continue;
        }
        let row_number = index + 2;
        let code = row[code].to_owned();
        let name = row[name].to_owned();
        validate_type_code(&code, true).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_type_name(&name).map_err(|error| format!("row {row_number}: {error}"))?;
        if types.insert(code.clone(), name).is_some() {
            return Err(format!("duplicate annex type {code}").into());
        }
    }
    write_types(types, out)
}

pub fn agregar_tipo(
    path: &Path,
    code: &str,
    name: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_type_code(code, false)?;
    validate_type_name(name)?;
    let mut types = read_types(path)?;
    if types.contains_key(code) {
        return Err(format!("duplicate annex type {code}").into());
    }
    types.insert(code.to_owned(), name.to_owned());
    write_types(types, out)
}

pub fn listar_tipos(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let types = read_types(path)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(TYPE_HEADERS)?;
    for (code, name) in types {
        if query.is_empty()
            || code.to_lowercase().contains(&query)
            || name.to_lowercase().contains(&query)
        {
            writer.write_record([code, name])?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn validate_shape(annex: &Annex) -> Result<(), Box<dyn Error>> {
    validate_type_code(&annex.kind, false)?;
    validate_text(&annex.code, "annex code", 18, true)?;
    validate_text(&annex.name, "annex name", 40, true)?;
    validate_text(&annex.reference, "annex reference", 50, false)?;
    validate_text(&annex.ruc, "RUC", 18, false)?;
    Ok(())
}

fn validate_entry(annex: &Annex) -> Result<(), Box<dyn Error>> {
    validate_shape(annex)?;
    if matches!(annex.kind.as_str(), "C" | "P")
        && annex.ruc.trim().is_empty()
        && !matches!(
            (annex.kind.as_str(), annex.code.as_str()),
            ("C", "0000" | "0001") | ("P", "0000")
        )
    {
        return Err("RUC is required for client and supplier annexes".into());
    }
    if !matches!(annex.currency.as_str(), "" | "MN" | "US") {
        return Err("annex currency must be MN, US, or empty".into());
    }
    if !matches!(annex.status.as_str(), "V" | "A") {
        return Err("annex status must be V or A".into());
    }
    Ok(())
}

fn parse(data: &[u8]) -> Result<AnnexTable, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    if headers.len() < HEADERS.len() || headers.iter().take(HEADERS.len()).ne(HEADERS) {
        return Err(format!("annex CSV columns must begin with {}", HEADERS.join(",")).into());
    }
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate annex column".into());
    }
    let legacy_headers: Vec<_> = headers
        .iter()
        .skip(HEADERS.len())
        .map(str::to_owned)
        .collect();
    if legacy_headers.iter().any(|header| {
        !header.starts_with("legacy_")
            && !PERSON_HEADERS.contains(&header.as_str())
            && !CONTACT_HEADERS.contains(&header.as_str())
    }) {
        return Err("extra annex columns must use legacy_ or a recognized profile field".into());
    }
    let mut records = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "row {row_number}: expected {} columns, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        let annex = Annex {
            kind: row.get(0).ok_or("missing annex type")?.to_owned(),
            code: row.get(1).ok_or("missing annex code")?.to_owned(),
            name: row.get(2).ok_or("missing annex name")?.to_owned(),
            reference: row.get(3).ok_or("missing annex reference")?.to_owned(),
            ruc: row.get(4).ok_or("missing RUC")?.to_owned(),
            currency: row.get(5).ok_or("missing currency")?.to_owned(),
            status: row.get(6).ok_or("missing status")?.to_owned(),
            legacy: row.iter().skip(HEADERS.len()).map(str::to_owned).collect(),
        };
        validate_shape(&annex).map_err(|error| format!("row {row_number}: {error}"))?;
        let key = (annex.kind.clone(), annex.code.clone());
        if records.insert(key.clone(), annex).is_some() {
            return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    Ok(AnnexTable {
        legacy_headers,
        records,
    })
}

fn read(path: &Path) -> Result<AnnexTable, Box<dyn Error>> {
    parse(&fs::read(path)?)
}

fn validate_types(table: &AnnexTable, types: &Types) -> Result<(), Box<dyn Error>> {
    for annex in table.records.values() {
        if !types.contains_key(&annex.kind) {
            return Err(format!("unknown annex type {}", annex.kind).into());
        }
    }
    Ok(())
}

fn write(table: AnnexTable, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    let headers: Vec<_> = HEADERS
        .iter()
        .map(|header| (*header).to_owned())
        .chain(table.legacy_headers.iter().cloned())
        .collect();
    writer.write_record(headers)?;
    for annex in table.records.into_values() {
        let mut row = vec![
            annex.kind,
            annex.code,
            annex.name,
            annex.reference,
            annex.ruc,
            annex.currency,
            annex.status,
        ];
        row.extend(annex.legacy);
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn legacy_values(
    headers: &csv::StringRecord,
    row: &csv::StringRecord,
    mapped: &[usize],
) -> Vec<String> {
    headers
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .map(|(index, _)| row.get(index).unwrap_or_default().to_owned())
        .collect()
}

struct ComplementaryTable {
    headers: Vec<String>,
    records: BTreeMap<(String, String), Vec<String>>,
    profile_data: BTreeMap<(String, String), Vec<String>>,
}

fn leer_complementaria(path: &Path) -> Result<ComplementaryTable, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate complementary annex column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let kind = column(&headers, "AVANEXO")?;
    let code = column(&headers, "ACODANE")?;
    let mapped = [is_deleted, kind, code];
    let legacy_headers = headers
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .map(|(_, header)| format!("legacy_cao_{}", header.to_ascii_lowercase()))
        .collect::<Vec<_>>();
    let mut records = BTreeMap::new();
    let mut profile_data = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let row_number = index + 2;
        let key = (row[kind].to_owned(), row[code].to_owned());
        let values = legacy_values(&headers, &row, &mapped);
        let profile_values = CAO_PERSON_FIELDS
            .iter()
            .chain(CAO_CONTACT_FIELDS.iter())
            .map(|(_, source)| {
                headers
                    .iter()
                    .position(|header| header == *source)
                    .and_then(|index| row.get(index))
                    .unwrap_or_default()
                    .trim_end()
                    .to_owned()
            })
            .collect();
        if records.insert(key.clone(), values).is_some() {
            return Err(format!(
                "complementary annex row {row_number}: duplicate annex {}/{}",
                key.0, key.1
            )
            .into());
        }
        profile_data.insert(key, profile_values);
    }
    Ok(ComplementaryTable {
        headers: legacy_headers,
        records,
        profile_data,
    })
}

pub fn importar(
    path: &Path,
    types_path: &Path,
    complementary_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let kind = column(&headers, "AVANEXO")?;
    let code = column(&headers, "ACODANE")?;
    let name = column(&headers, "ADESANE")?;
    let reference = column(&headers, "AREFANE")?;
    let ruc = column(&headers, "ARUC")?;
    let currency = column(&headers, "ACODMON")?;
    let status = column(&headers, "AESTADO")?;
    let mapped = [
        is_deleted, kind, code, name, reference, ruc, currency, status,
    ];
    let mut legacy_headers: Vec<_> = headers
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .map(|(_, header)| format!("legacy_{}", header.to_ascii_lowercase()))
        .collect();
    let complementary = complementary_path.map(leer_complementaria).transpose()?;
    if let Some(complementary) = &complementary {
        if complementary
            .headers
            .iter()
            .any(|header| legacy_headers.contains(header))
        {
            return Err("complementary annex columns collide with preserved CAN fields".into());
        }
        legacy_headers.extend(complementary.headers.iter().cloned());
    }
    legacy_headers.extend(PERSON_HEADERS.iter().map(|header| (*header).to_owned()));
    legacy_headers.extend(CONTACT_HEADERS.iter().map(|header| (*header).to_owned()));
    let mut records = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let row_number = index + 2;
        let kind_value = row[kind].to_owned();
        let code_value = row[code].to_owned();
        let mut legacy = legacy_values(&headers, &row, &mapped);
        if let Some(complementary) = &complementary {
            legacy.extend(
                complementary
                    .records
                    .get(&(kind_value.clone(), code_value.clone()))
                    .cloned()
                    .unwrap_or_else(|| vec![String::new(); complementary.headers.len()]),
            );
            legacy.extend(
                complementary
                    .profile_data
                    .get(&(kind_value.clone(), code_value.clone()))
                    .cloned()
                    .unwrap_or_else(|| {
                        vec![String::new(); PERSON_HEADERS.len() + CONTACT_HEADERS.len()]
                    }),
            );
        } else {
            legacy.extend(vec![
                String::new();
                PERSON_HEADERS.len() + CONTACT_HEADERS.len()
            ]);
        }
        let annex = Annex {
            kind: kind_value,
            code: code_value,
            name: row[name].to_owned(),
            reference: row[reference].to_owned(),
            ruc: row[ruc].to_owned(),
            currency: row[currency].to_owned(),
            status: row[status].to_owned(),
            legacy,
        };
        validate_shape(&annex).map_err(|error| format!("row {row_number}: {error}"))?;
        if !types.contains_key(&annex.kind) {
            return Err(format!("row {row_number}: unknown annex type {}", annex.kind).into());
        }
        let key = (annex.kind.clone(), annex.code.clone());
        if records.insert(key.clone(), annex).is_some() {
            return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
        }
    }
    write(
        AnnexTable {
            legacy_headers,
            records,
        },
        out,
    )
}

fn row_key(table: &AnnexTable, row: &str) -> Result<(String, String), Box<dyn Error>> {
    let index = row
        .parse::<usize>()
        .map_err(|_| "annex row must be a positive integer")?;
    if index == 0 {
        return Err("annex row must be a positive integer".into());
    }
    table
        .records
        .keys()
        .nth(index - 1)
        .cloned()
        .ok_or_else(|| "annex row not found".into())
}

fn validate_new_type(kind: &str, types: &Types) -> Result<(), Box<dyn Error>> {
    validate_type_code(kind, false)?;
    if !types.contains_key(kind) {
        return Err(format!("unknown annex type {kind}").into());
    }
    Ok(())
}

fn new_annex(
    kind: &str,
    code: &str,
    name: &str,
    reference: &str,
    ruc: &str,
    currency: &str,
    status: &str,
    legacy_count: usize,
) -> Result<Annex, Box<dyn Error>> {
    let annex = Annex {
        kind: kind.to_owned(),
        code: code.to_owned(),
        name: name.to_owned(),
        reference: optional(reference),
        ruc: optional(ruc),
        currency: optional(currency),
        status: status.to_owned(),
        legacy: vec![String::new(); legacy_count],
    };
    validate_entry(&annex)?;
    Ok(annex)
}

pub fn listar(
    path: &Path,
    types_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    let table = read(path)?;
    validate_types(&table, &types)?;
    let query = query.to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    let mut headers: Vec<_> = HEADERS.iter().map(|header| (*header).to_owned()).collect();
    headers.extend(table.legacy_headers.iter().cloned());
    headers.push("row".to_owned());
    writer.write_record(headers)?;
    for (index, annex) in table.records.values().enumerate() {
        let fields = [
            &annex.kind,
            &annex.code,
            &annex.name,
            &annex.reference,
            &annex.ruc,
            &annex.currency,
            &annex.status,
        ];
        if query.is_empty()
            || fields
                .iter()
                .any(|field| field.to_lowercase().contains(&query))
        {
            let mut row: Vec<_> = fields.iter().map(|field| (*field).clone()).collect();
            row.extend(annex.legacy.iter().cloned());
            row.push((index + 1).to_string());
            writer.write_record(row)?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    types_path: &Path,
    kind: &str,
    code: &str,
    name: &str,
    reference: &str,
    ruc: &str,
    currency: &str,
    status: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    validate_new_type(kind, &types)?;
    let mut table = read(path)?;
    validate_types(&table, &types)?;
    let annex = new_annex(
        kind,
        code,
        name,
        reference,
        ruc,
        currency,
        status,
        table.legacy_headers.len(),
    )?;
    let key = (annex.kind.clone(), annex.code.clone());
    if table.records.contains_key(&key) {
        return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
    }
    table.records.insert(key, annex);
    write(table, out)
}

pub fn modificar(
    path: &Path,
    types_path: &Path,
    row: &str,
    kind: &str,
    code: &str,
    name: &str,
    reference: &str,
    ruc: &str,
    currency: &str,
    status: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    validate_new_type(kind, &types)?;
    let mut table = read(path)?;
    validate_types(&table, &types)?;
    let old_key = row_key(&table, row)?;
    let mut annex = new_annex(
        kind,
        code,
        name,
        reference,
        ruc,
        currency,
        status,
        table.legacy_headers.len(),
    )?;
    let previous = table
        .records
        .remove(&old_key)
        .ok_or("annex row not found")?;
    annex.legacy = previous.legacy;
    let new_key = (annex.kind.clone(), annex.code.clone());
    if new_key != old_key && table.records.contains_key(&new_key) {
        return Err(format!("duplicate annex {}/{}", new_key.0, new_key.1).into());
    }
    table.records.insert(new_key, annex);
    write(table, out)
}

pub fn eliminar(
    path: &Path,
    types_path: &Path,
    row: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    let mut table = read(path)?;
    validate_types(&table, &types)?;
    let key = row_key(&table, row)?;
    table.records.remove(&key);
    write(table, out)
}

fn profile_field<'a>(table: &'a AnnexTable, annex: &'a Annex, field: &str) -> &'a str {
    let direct = table
        .legacy_headers
        .iter()
        .position(|header| header == field);
    let legacy = CAO_PERSON_FIELDS
        .iter()
        .chain(CAO_CONTACT_FIELDS.iter())
        .find(|(native, _)| *native == field)
        .map(|(_, source)| format!("legacy_cao_{}", source.to_ascii_lowercase()))
        .and_then(|name| {
            table
                .legacy_headers
                .iter()
                .position(|header| *header == name)
        });
    direct
        .or(legacy)
        .and_then(|index| annex.legacy.get(index))
        .map(String::as_str)
        .unwrap_or_default()
}

fn ensure_profile_columns(table: &mut AnnexTable, fields: &[(&str, &str)]) {
    for (native, source) in fields {
        if table.legacy_headers.iter().any(|header| header == native) {
            continue;
        }
        let legacy_name = format!("legacy_cao_{}", source.to_ascii_lowercase());
        let legacy_index = table
            .legacy_headers
            .iter()
            .position(|header| header == &legacy_name);
        table.legacy_headers.push((*native).to_owned());
        for annex in table.records.values_mut() {
            let value = legacy_index
                .and_then(|index| annex.legacy.get(index))
                .cloned()
                .unwrap_or_default();
            annex.legacy.push(value);
        }
    }
}

pub fn listar_personas(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "type",
        "code",
        PERSON_HEADERS[0],
        PERSON_HEADERS[1],
        PERSON_HEADERS[2],
        PERSON_HEADERS[3],
        PERSON_HEADERS[4],
        PERSON_HEADERS[5],
    ])?;
    for annex in table.records.values() {
        let mut row = vec![annex.kind.clone(), annex.code.clone()];
        row.extend(
            PERSON_HEADERS
                .iter()
                .map(|header| profile_field(&table, annex, header).to_owned()),
        );
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn modificar_persona(
    path: &Path,
    kind: &str,
    code: &str,
    person_type: &str,
    paternal_surname: &str,
    maternal_surname: &str,
    given_names: &str,
    identity_document_type: &str,
    identity_document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let values = [
        optional(person_type),
        optional(paternal_surname),
        optional(maternal_surname),
        optional(given_names),
        optional(identity_document_type),
        optional(identity_document_number),
    ];
    for (index, (field, _, max)) in [
        ("person type", "person_type", 1),
        ("paternal surname", "paternal_surname", 20),
        ("maternal surname", "maternal_surname", 20),
        ("given names", "given_names", 20),
        ("identity document type", "identity_document_type", 2),
        ("identity document number", "identity_document_number", 15),
    ]
    .iter()
    .enumerate()
    {
        validate_text(&values[index], field, *max, false)?;
    }
    if matches!(kind, "C" | "P" | "H")
        && values[0] == "N"
        && [values[1].as_str(), values[2].as_str(), values[3].as_str()]
            .iter()
            .any(|value| value.trim().is_empty())
    {
        return Err("natural client, supplier, and honorarios annexes require both surnames and given names".into());
    }

    let mut table = read(path)?;
    let key = (kind.to_owned(), code.to_owned());
    if !table.records.contains_key(&key) {
        return Err(format!("unknown annex {kind}/{code}").into());
    }
    ensure_profile_columns(&mut table, &CAO_PERSON_FIELDS);
    let positions: Vec<_> = PERSON_HEADERS
        .iter()
        .map(|header| {
            table
                .legacy_headers
                .iter()
                .position(|candidate| candidate == header)
                .ok_or_else(|| format!("missing native person field {header}"))
        })
        .collect::<Result<_, _>>()?;
    let annex = table.records.get_mut(&key).ok_or("annex not found")?;
    for (position, value) in positions.into_iter().zip(values) {
        annex.legacy[position] = value;
    }
    write(table, out)
}

pub fn listar_contacto(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["type", "code"].into_iter().chain(CONTACT_HEADERS))?;
    for annex in table.records.values() {
        let row = [annex.kind.as_str(), annex.code.as_str()]
            .into_iter()
            .chain(
                CONTACT_HEADERS
                    .iter()
                    .map(|header| profile_field(&table, annex, header)),
            );
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn modificar_contacto(
    path: &Path,
    kind: &str,
    code: &str,
    phone: &str,
    address: &str,
    province: &str,
    department: &str,
    country: &str,
    postal_code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let values = [
        optional(phone),
        optional(address),
        optional(province),
        optional(department),
        optional(country),
        optional(postal_code),
    ];
    for (value, (field, _, max)) in values.iter().zip([
        ("phone", "phone", 30),
        ("address", "address", 50),
        ("province", "province", 30),
        ("department", "department", 30),
        ("country", "country", 30),
        ("postal code", "postal_code", 10),
    ]) {
        validate_text(value, field, max, false)?;
    }

    let mut table = read(path)?;
    let key = (kind.to_owned(), code.to_owned());
    if !table.records.contains_key(&key) {
        return Err(format!("unknown annex {kind}/{code}").into());
    }
    ensure_profile_columns(&mut table, &CAO_CONTACT_FIELDS);
    let positions: Vec<_> = CONTACT_HEADERS
        .iter()
        .map(|header| {
            table
                .legacy_headers
                .iter()
                .position(|candidate| candidate == header)
                .ok_or_else(|| format!("missing native contact field {header}"))
        })
        .collect::<Result<_, _>>()?;
    let annex = table.records.get_mut(&key).ok_or("annex not found")?;
    for (position, value) in positions.into_iter().zip(values) {
        annex.legacy[position] = value;
    }
    write(table, out)
}
