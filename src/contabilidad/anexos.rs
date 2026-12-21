use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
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
const CTANEX01_IMPORT_HEADERS: [&str; 15] = [
    "Tipo Anexo",
    "Código Anexo",
    "Razon Social o Descripción",
    "Direccion de Referencia",
    "Tipo de Persona",
    "Apellido Paterno",
    "Apellido Materno",
    "Nombres",
    "RUC",
    "Tipo Documento Identidad",
    "Número Documento Identidad",
    "Tipo",
    "Moneda",
    "Nacionalidad",
    "¿Domiciliado?",
];
const PERSON_HEADERS: [&str; 9] = [
    "person_type",
    "paternal_surname",
    "maternal_surname",
    "given_names",
    "identity_document_type",
    "identity_document_number",
    "nationality",
    "national_foreign_type_code",
    "tax_residency_status",
];
const CONTACT_HEADERS: [&str; 6] = [
    "phone",
    "address",
    "province",
    "department",
    "country",
    "postal_code",
];
const PROVIDER_PROFILE_HEADERS: [&str; 16] = [
    "provider_sex",
    "provider_birth_date",
    "nationality",
    "provider_email",
    "provider_essalud_vida",
    "provider_domicile_code",
    "provider_road_type",
    "provider_road_name",
    "provider_road_number",
    "provider_interior",
    "provider_zone_type",
    "provider_zone_name",
    "provider_reference",
    "provider_ubigeo",
    "provider_situation",
    "provider_double_tax_treaty",
];
const PENSION_PROFILE_HEADERS: [&str; 5] = [
    "provider_birth_date",
    "pension_system",
    "pension_institution",
    "commission_type",
    "cuspp",
];
const AFFILIATION_PROFILE_HEADERS: [&str; 4] = [
    "pension_system",
    "pension_institution",
    "commission_type",
    "cuspp",
];
const SQL_CAN_HEADERS: [&str; 22] = [
    "AVANEXO", "ACODANE", "ADESANE", "AREFANE", "ARUC", "ACODMON", "AESTADO", "ATIPTRA",
    "APATERNO", "AMATERNO", "ANOMBRE", "AFORMSUS", "ATELEFO", "APROVIN", "ADEPART", "APAIS",
    "AEMAIL", "AHOST", "ADOCIDE", "ANUMIDE", "AVRETE", "APORRE",
];
const AFP_SOURCE_FIELDS: [&str; 3] = ["ACODAFP", "ATCOMAFP", "ACUSPP"];
const LEGACY_CAO_PENSION_FIELDS: [(&str, &str); 4] = [
    ("provider_birth_date", "AFNACI"),
    ("pension_institution", "ACODAFP"),
    ("commission_type", "ATCOMAFP"),
    ("cuspp", "ACUSPP"),
];
const CAO_PERSON_FIELDS: [(&str, &str); 8] = [
    ("person_type", "ATIPTRA"),
    ("paternal_surname", "APATERNO"),
    ("maternal_surname", "AMATERNO"),
    ("given_names", "ANOMBRE"),
    ("identity_document_type", "ADOCIDE"),
    ("identity_document_number", "ANUMIDE"),
    ("nationality", "ANACIO"),
    ("national_foreign_type_code", "ATIPPRO"),
];
const CAO_CONTACT_FIELDS: [(&str, &str); 6] = [
    ("phone", "ATELEFO"),
    ("address", "ADIRECC"),
    ("province", "APROVIN"),
    ("department", "ADEPART"),
    ("country", "APAIS"),
    ("postal_code", "AZONPOS"),
];
const CAO_PROVIDER_FIELDS: [(&str, &str); 14] = [
    ("provider_sex", "ASEXO"),
    ("provider_email", "AEMAIL"),
    ("provider_essalud_vida", "AESSAL"),
    ("provider_domicile_code", "ADOMIC"),
    ("provider_road_type", "ATIPVIA"),
    ("provider_road_name", "ANVVIA"),
    ("provider_road_number", "ANUMER"),
    ("provider_interior", "AINTER"),
    ("provider_zone_type", "ATZONA"),
    ("provider_zone_name", "ANZONA"),
    ("provider_reference", "AREFER"),
    ("provider_ubigeo", "AUBIGU"),
    ("provider_situation", "ASITUA"),
    ("provider_double_tax_treaty", "ATICONV"),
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

pub(crate) struct PersonAnnexEntry {
    pub(crate) kind: String,
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) reference: String,
    pub(crate) ruc: String,
    pub(crate) person_type: String,
    pub(crate) paternal_surname: String,
    pub(crate) maternal_surname: String,
    pub(crate) given_names: String,
    pub(crate) identity_document_type: String,
    pub(crate) identity_document_number: String,
    pub(crate) national_foreign_type_code: String,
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

pub(crate) fn load_report_type_names(
    path: &Path,
) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    read_types(path)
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

pub(crate) fn validar_perfil_proveedor(
    path: &Path,
    kind: &str,
    code: &str,
    identity_number: &str,
    nationality: &str,
) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let annex = table
        .records
        .get(&(kind.to_owned(), code.to_owned()))
        .ok_or_else(|| format!("provider annex {kind}/{code} does not exist"))?;
    let annex_identity = profile_field(&table, annex, "identity_document_number").trim_end();
    let annex_nationality = profile_field(&table, annex, "nationality").trim_end();
    if profile_field(&table, annex, "tax_residency_status").trim() != "non_domiciled" {
        return Err(
            format!("provider annex {kind}/{code} must be classified as non_domiciled").into(),
        );
    }
    if annex_identity.is_empty() || annex_nationality.is_empty() {
        return Err(format!(
            "provider annex {kind}/{code} must have an identity number and nationality"
        )
        .into());
    }
    if identity_number.trim_end() != annex_identity {
        return Err(format!("provider identity number does not match annex {kind}/{code}").into());
    }
    if nationality.trim_end() != annex_nationality {
        return Err(format!("provider nationality does not match annex {kind}/{code}").into());
    }
    Ok(())
}

pub(crate) fn valid_ruc_or_dni(value: &str) -> bool {
    let bytes = value.as_bytes();
    (bytes.len() == 11 && bytes.iter().all(u8::is_ascii_digit))
        || (bytes.len() == 11
            && bytes[..3] == [b' '; 3]
            && bytes[3..].iter().all(u8::is_ascii_digit))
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
    pub(crate) status: String,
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
                    status: annex.status,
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

pub(crate) fn load_honorario_pension_profile(
    data: &[u8],
    provider: &str,
) -> Result<Option<HonorarioPensionProfile>, Box<dyn Error>> {
    let table = parse(data)?;
    let Some(annex) = table.records.get(&("H".to_owned(), provider.to_owned())) else {
        return Ok(None);
    };
    let birth_date = profile_field(&table, annex, "provider_birth_date");
    let birth_date =
        if birth_date.len() == 8 && birth_date.bytes().all(|byte| byte.is_ascii_digit()) {
            normalize_dbf_date(birth_date)?
        } else {
            birth_date.to_owned()
        };
    let institution = profile_field(&table, annex, "pension_institution").to_owned();
    let mut commission_type = profile_field(&table, annex, "commission_type").to_owned();
    commission_type = match commission_type.as_str() {
        "01" => "MIXTA".to_owned(),
        "02" => "FLUJO".to_owned(),
        _ => commission_type,
    };
    let system = profile_field(&table, annex, "pension_system");
    let system = if !system.is_empty() {
        system.to_owned()
    } else if institution.is_empty() {
        String::new()
    } else if commission_type.is_empty() && profile_field(&table, annex, "cuspp").is_empty() {
        "01".to_owned()
    } else if commission_type.is_empty() {
        return Err(
            format!("provider {provider} has a CUSPP without an AFP commission type").into(),
        );
    } else {
        "02".to_owned()
    };
    let cuspp = profile_field(&table, annex, "cuspp");
    if !matches!(system.as_str(), "" | "01" | "02") {
        return Err(format!("provider {provider} has an invalid pension system").into());
    }
    if institution.is_empty()
        && (!commission_type.is_empty() || !system.is_empty() || !cuspp.is_empty())
    {
        return Err(
            format!("provider {provider} has pension details without an institution").into(),
        );
    }
    if system == "01" && (!commission_type.is_empty() || !cuspp.is_empty()) {
        return Err(format!("provider {provider} has AFP details on an ONP profile").into());
    }
    if system == "02" && !matches!(commission_type.as_str(), "MIXTA" | "FLUJO") {
        return Err(format!("provider {provider} has an invalid AFP commission type").into());
    }
    if !birth_date.is_empty() && !super::comprobantes::valid_date(&birth_date) {
        return Err(format!("provider {provider} has an invalid birth date").into());
    }
    Ok(Some(HonorarioPensionProfile {
        birth_date,
        system,
        institution,
        commission_type,
        cuspp: cuspp.to_owned(),
    }))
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

pub fn crear_tipos(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_types(Types::new(), out)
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
            && !PENSION_PROFILE_HEADERS.contains(&header.as_str())
            && !CAO_PROVIDER_FIELDS
                .iter()
                .any(|(field, _)| *field == header.as_str())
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

pub(crate) fn plantilla_importacion_csv(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn validar_importacion_csv(
    data: &[u8],
    types_data: &[u8],
) -> Result<usize, Box<dyn Error>> {
    let types = parse_types(types_data)?;
    let table = parse(data)?;
    validate_types(&table, &types)?;
    Ok(table.records.len())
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

pub(crate) fn sincronizar_bancos(
    annexes_data: &[u8],
    types_data: &[u8],
    bank_accounts: &[super::cuentas_bancos::BankAccountDetails],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = parse(annexes_data)?;
    let types = parse_types(types_data)?;
    if !types.contains_key("0") {
        return Err("annex type catalog must contain bank type 0".into());
    }
    validate_types(&table, &types)?;

    for bank in bank_accounts {
        if !matches!(bank.status.as_str(), "" | "V") {
            return Err(format!(
                "bank account {} has unsupported legacy status {}; only active accounts can be synchronized",
                bank.code, bank.status
            )
            .into());
        }
        let key = ("0".to_owned(), bank.code.clone());
        let legacy_count = table.legacy_headers.len();
        let annex = table.records.entry(key).or_insert_with(|| Annex {
            kind: "0".to_owned(),
            code: bank.code.clone(),
            name: String::new(),
            reference: String::new(),
            ruc: String::new(),
            currency: String::new(),
            status: "V".to_owned(),
            legacy: vec![String::new(); legacy_count],
        });
        annex.name = bank.description.clone();
        annex.currency = bank.currency.clone();
        annex.status = "V".to_owned();
        validate_entry(annex).map_err(|error| format!("bank account {}: {error}", bank.code))?;
    }

    write(table, out)
}

pub(crate) fn eliminar_anexo_banco(
    annexes_data: &[u8],
    types_data: &[u8],
    code: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut table = parse(annexes_data)?;
    let types = parse_types(types_data)?;
    if !types.contains_key("0") {
        return Err("annex type catalog must contain bank type 0".into());
    }
    validate_types(&table, &types)?;
    table.records.remove(&("0".to_owned(), code.to_owned()));
    write(table, out)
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

fn normalize_dbf_date(value: &str) -> Result<String, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(String::new());
    }
    let value = if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8])
    } else {
        value.to_owned()
    };
    if !super::comprobantes::valid_date(&value) {
        return Err("CAO.AFNACI must be a valid DBF date".into());
    }
    Ok(value)
}

struct ComplementaryTable {
    headers: Vec<String>,
    records: BTreeMap<(String, String), Vec<String>>,
    profile_data: BTreeMap<(String, String), Vec<String>>,
}

struct PensionProfileTable {
    legacy_headers: Vec<String>,
    records: BTreeMap<(String, String), PensionProfileRow>,
}

struct PensionProfileRow {
    profile: Vec<String>,
    legacy: Vec<String>,
}

pub(crate) struct HonorarioPensionProfile {
    pub(crate) birth_date: String,
    pub(crate) system: String,
    pub(crate) institution: String,
    pub(crate) commission_type: String,
    pub(crate) cuspp: String,
}

fn leer_complementaria(data: &[u8]) -> Result<ComplementaryTable, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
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
            .map(|(_, source)| {
                headers
                    .iter()
                    .position(|header| header == *source)
                    .and_then(|index| row.get(index))
                    .unwrap_or_default()
                    .trim_end()
                    .to_owned()
            })
            .chain(std::iter::once(String::new()))
            .chain(CAO_CONTACT_FIELDS.iter().map(|(_, source)| {
                headers
                    .iter()
                    .position(|header| header == *source)
                    .and_then(|index| row.get(index))
                    .unwrap_or_default()
                    .trim_end()
                    .to_owned()
            }))
            .chain(std::iter::once(
                headers
                    .iter()
                    .position(|header| header == "AFNACI")
                    .and_then(|index| row.get(index))
                    .map(normalize_dbf_date)
                    .transpose()?
                    .unwrap_or_default(),
            ))
            .chain(std::iter::repeat_n(
                String::new(),
                AFFILIATION_PROFILE_HEADERS.len(),
            ))
            .chain(CAO_PROVIDER_FIELDS.iter().map(|(_, source)| {
                headers
                    .iter()
                    .position(|header| header == *source)
                    .and_then(|index| row.get(index))
                    .unwrap_or_default()
                    .trim_end()
                    .to_owned()
            }))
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

fn leer_perfil_pension(data: &[u8]) -> Result<PensionProfileTable, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate pension profile column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let kind = column(&headers, "AVANEXO")?;
    let code = column(&headers, "ACODANE")?;
    let institution = column(&headers, AFP_SOURCE_FIELDS[0])?;
    let commission = column(&headers, AFP_SOURCE_FIELDS[1])?;
    let cuspp = column(&headers, AFP_SOURCE_FIELDS[2])?;
    let mapped = [is_deleted, kind, code];
    let legacy_headers = headers
        .iter()
        .enumerate()
        .filter(|(index, _)| !mapped.contains(index))
        .map(|(_, header)| format!("legacy_pension_{}", header.to_ascii_lowercase()))
        .collect();
    let mut records = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let row_number = index + 2;
        let institution = row[institution].trim_end().to_owned();
        let commission_code = row[commission].trim_end();
        let cuspp = row[cuspp].trim_end().to_owned();
        validate_text(&institution, "pension institution", 18, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(&cuspp, "CUSPP", 20, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let (system, commission_type) = if institution.is_empty() {
            if !commission_code.is_empty() || !cuspp.is_empty() {
                return Err(
                    format!("row {row_number}: pension details require an institution").into(),
                );
            }
            (String::new(), String::new())
        } else {
            match commission_code {
                "" if cuspp.is_empty() => ("01".to_owned(), String::new()),
                "" => {
                    return Err(
                        format!("row {row_number}: CUSPP requires an AFP commission type").into(),
                    );
                }
                "01" => ("02".to_owned(), "MIXTA".to_owned()),
                "02" => ("02".to_owned(), "FLUJO".to_owned()),
                _ => {
                    return Err(format!(
                        "row {row_number}: ATCOMAFP must be blank, 01 (MIXTA), or 02 (FLUJO)"
                    )
                    .into());
                }
            }
        };
        let key = (row[kind].to_owned(), row[code].to_owned());
        validate_type_code(&key.0, false).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(&key.1, "annex code", 18, true)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        let entry = PensionProfileRow {
            profile: vec![system, institution, commission_type, cuspp],
            legacy: legacy_values(&headers, &row, &mapped),
        };
        if records.insert(key.clone(), entry).is_some() {
            return Err(format!(
                "pension profile row {row_number}: duplicate annex {}/{}",
                key.0, key.1
            )
            .into());
        }
    }
    Ok(PensionProfileTable {
        legacy_headers,
        records,
    })
}

pub fn importar(
    path: &Path,
    types_path: &Path,
    complementary_path: Option<&Path>,
    pension_profile_path: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let data = fs::read(path)?;
    let types_data = fs::read(types_path)?;
    let complementary_data = complementary_path.map(fs::read).transpose()?;
    let pension_profile_data = pension_profile_path.map(fs::read).transpose()?;
    out.write_all(&importar_datos(
        &data,
        &types_data,
        complementary_data.as_deref(),
        pension_profile_data.as_deref(),
    )?)?;
    Ok(())
}

pub(crate) fn importar_datos(
    data: &[u8],
    types_data: &[u8],
    complementary_data: Option<&[u8]>,
    pension_profile_data: Option<&[u8]>,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let types = parse_types(types_data)?;
    let mut reader = csv::Reader::from_reader(data);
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
    let complementary = complementary_data.map(leer_complementaria).transpose()?;
    let pension_profiles = pension_profile_data.map(leer_perfil_pension).transpose()?;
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
    if let Some(pension_profiles) = &pension_profiles {
        if pension_profiles
            .legacy_headers
            .iter()
            .any(|header| legacy_headers.contains(header))
        {
            return Err("pension profile columns collide with preserved annex fields".into());
        }
        legacy_headers.extend(pension_profiles.legacy_headers.iter().cloned());
    }
    legacy_headers.extend(PERSON_HEADERS.iter().map(|header| (*header).to_owned()));
    legacy_headers.extend(CONTACT_HEADERS.iter().map(|header| (*header).to_owned()));
    let include_pension_profile = complementary.is_some() || pension_profiles.is_some();
    if include_pension_profile {
        legacy_headers.extend(
            PENSION_PROFILE_HEADERS
                .iter()
                .map(|header| (*header).to_owned()),
        );
    }
    legacy_headers.extend(
        CAO_PROVIDER_FIELDS
            .iter()
            .map(|(header, _)| (*header).to_owned()),
    );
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
        let key = (kind_value.clone(), code_value.clone());
        if let Some(complementary) = &complementary {
            legacy.extend(
                complementary
                    .records
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| vec![String::new(); complementary.headers.len()]),
            );
        }
        if let Some(pension_profiles) = &pension_profiles {
            legacy.extend(
                pension_profiles
                    .records
                    .get(&key)
                    .map(|profile| profile.legacy.clone())
                    .unwrap_or_else(|| vec![String::new(); pension_profiles.legacy_headers.len()]),
            );
        }
        let mut profile = if include_pension_profile {
            complementary
                .as_ref()
                .and_then(|complementary| complementary.profile_data.get(&key))
                .cloned()
                .unwrap_or_else(|| {
                    vec![
                        String::new();
                        PERSON_HEADERS.len()
                            + CONTACT_HEADERS.len()
                            + PENSION_PROFILE_HEADERS.len()
                            + CAO_PROVIDER_FIELDS.len()
                    ]
                })
        } else {
            vec![
                String::new();
                PERSON_HEADERS.len() + CONTACT_HEADERS.len() + CAO_PROVIDER_FIELDS.len()
            ]
        };
        if let Some(pension_profiles) = &pension_profiles
            && let Some(profile_row) = pension_profiles.records.get(&key)
        {
            let start = PERSON_HEADERS.len() + CONTACT_HEADERS.len() + 1;
            profile[start..start + AFFILIATION_PROFILE_HEADERS.len()]
                .clone_from_slice(&profile_row.profile);
        }
        legacy.extend(profile);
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
    if let Some(pension_profiles) = &pension_profiles
        && let Some((kind, code)) = pension_profiles
            .records
            .keys()
            .find(|key| !records.contains_key(*key))
    {
        return Err(format!("pension profile refers to missing annex {kind}/{code}").into());
    }
    let mut output = Vec::new();
    write(
        AnnexTable {
            legacy_headers,
            records,
        },
        &mut output,
    )?;
    Ok(output)
}

pub(crate) fn importar_sql_can(data: &[u8], types_data: &[u8]) -> Result<Vec<u8>, Box<dyn Error>> {
    let types = parse_types(types_data)?;
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        let normalized = header.trim().to_ascii_uppercase();
        if normalized.is_empty() || columns.insert(normalized, index).is_some() {
            return Err("SQL CAN has empty or duplicate columns".into());
        }
    }
    if columns.len() != SQL_CAN_HEADERS.len()
        || SQL_CAN_HEADERS
            .iter()
            .any(|header| !columns.contains_key(*header))
    {
        return Err(format!(
            "SQL CAN columns must contain exactly {}",
            SQL_CAN_HEADERS.join(",")
        )
        .into());
    }

    let mapped = [
        "AVANEXO", "ACODANE", "ADESANE", "AREFANE", "ARUC", "ACODMON", "AESTADO",
    ];
    let mut legacy_headers = headers
        .iter()
        .map(|header| header.trim().to_ascii_uppercase())
        .filter(|header| !mapped.contains(&header.as_str()))
        .map(|header| format!("legacy_{}", header.to_ascii_lowercase()))
        .collect::<Vec<_>>();
    legacy_headers.extend(PERSON_HEADERS.iter().map(|header| (*header).to_owned()));
    legacy_headers.extend(CONTACT_HEADERS.iter().map(|header| (*header).to_owned()));
    legacy_headers.extend(
        CAO_PROVIDER_FIELDS
            .iter()
            .map(|(header, _)| (*header).to_owned()),
    );

    let mut records = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!(
                "SQL CAN row {row_number}: expected {} fields, found {}",
                headers.len(),
                row.len()
            )
            .into());
        }
        let get = |name: &str| -> Result<String, Box<dyn Error>> {
            let index = columns.get(name).copied().ok_or("missing SQL CAN column")?;
            let value = row.get(index).ok_or("missing SQL CAN value")?;
            Ok(if value == r"\N" {
                String::new()
            } else {
                value.to_owned()
            })
        };
        let mut legacy = Vec::new();
        for (index, header) in headers.iter().enumerate() {
            if mapped.contains(&header.trim().to_ascii_uppercase().as_str()) {
                continue;
            }
            let value = row.get(index).ok_or("missing SQL CAN value")?;
            legacy.push(if value == r"\N" {
                String::new()
            } else {
                value.to_owned()
            });
        }
        let mut profile =
            vec![
                String::new();
                PERSON_HEADERS.len() + CONTACT_HEADERS.len() + CAO_PROVIDER_FIELDS.len()
            ];
        for (native_field, source_field) in CAO_PERSON_FIELDS {
            if columns.contains_key(source_field)
                && let Some(index) = PERSON_HEADERS
                    .iter()
                    .position(|field| *field == native_field)
            {
                profile[index] = get(source_field)?;
            }
        }
        for (native_field, source_field) in CAO_CONTACT_FIELDS {
            if columns.contains_key(source_field)
                && let Some(index) = CONTACT_HEADERS
                    .iter()
                    .position(|field| *field == native_field)
            {
                profile[PERSON_HEADERS.len() + index] = get(source_field)?;
            }
        }
        for (native_field, source_field) in CAO_PROVIDER_FIELDS {
            if columns.contains_key(source_field)
                && let Some(index) = CAO_PROVIDER_FIELDS
                    .iter()
                    .position(|(field, _)| *field == native_field)
            {
                profile[PERSON_HEADERS.len() + CONTACT_HEADERS.len() + index] = get(source_field)?;
            }
        }
        legacy.extend(profile);
        let annex = Annex {
            kind: get("AVANEXO")?,
            code: get("ACODANE")?,
            name: get("ADESANE")?,
            reference: get("AREFANE")?,
            ruc: get("ARUC")?,
            currency: get("ACODMON")?,
            status: get("AESTADO")?,
            legacy,
        };
        validate_shape(&annex).map_err(|error| format!("SQL CAN row {row_number}: {error}"))?;
        if !types.contains_key(&annex.kind) {
            return Err(format!(
                "SQL CAN row {row_number}: unknown annex type {}",
                annex.kind
            )
            .into());
        }
        let key = (annex.kind.clone(), annex.code.clone());
        if records.insert(key.clone(), annex).is_some() {
            return Err(format!(
                "SQL CAN row {row_number}: duplicate annex {}/{}",
                key.0, key.1
            )
            .into());
        }
    }
    let mut output = Vec::new();
    write(
        AnnexTable {
            legacy_headers,
            records,
        },
        &mut output,
    )?;
    Ok(output)
}

pub(crate) fn plantilla_ctanex01_carga(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(CTANEX01_IMPORT_HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub(crate) fn importar_ctanex01_carga(
    source_path: &Path,
    annexes_path: &Path,
    types_path: &Path,
    general_tables_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    let mut table = read(annexes_path)?;
    validate_types(&table, &types)?;
    let (nationality_codes, peruano_code) = load_ctanex01_nationalities(general_tables_path)?;
    let source_data = fs::read(source_path)?;
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(source_data.as_slice());
    if reader.headers()?.iter().ne(CTANEX01_IMPORT_HEADERS) {
        return Err(format!(
            "CTANEX01 source columns must be {}",
            CTANEX01_IMPORT_HEADERS.join(",")
        )
        .into());
    }

    ensure_profile_columns(&mut table, &CAO_PERSON_FIELDS)?;
    ensure_profile_columns(&mut table, &LEGACY_CAO_PENSION_FIELDS)?;
    ensure_native_profile_columns(&mut table, &["tax_residency_status"]);
    ensure_native_profile_columns(
        &mut table,
        &[
            "pension_system",
            "pension_institution",
            "commission_type",
            "cuspp",
        ],
    );

    let mut source_keys = HashSet::new();
    let mut imported = 0usize;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.iter().all(|field| field.trim().is_empty()) {
            continue;
        }
        if row.len() != CTANEX01_IMPORT_HEADERS.len() {
            return Err(format!(
                "row {row_number}: expected {} CTANEX01 fields",
                CTANEX01_IMPORT_HEADERS.len()
            )
            .into());
        }
        imported += 1;
        if imported > 2_000 {
            return Err("CTANEX01 accepts at most 2000 annexes per import".into());
        }

        let kind = row[0].trim();
        let code = row[1].trim();
        let mut name = row[2].trim().to_owned();
        let reference = row[3].trim();
        let person_type = row[4].trim();
        let paternal_surname = row[5].trim();
        let maternal_surname = row[6].trim();
        let given_names = row[7].trim();
        let supplied_ruc = row[8].trim();
        let document_type = row[9].trim();
        let document_number = row[10].trim();
        let national_foreign_type = row[11].trim();
        let currency = row[12].trim();
        let supplied_nationality = row[13].trim();
        let domicile = row[14].trim();

        validate_new_type(kind, &types).map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(code, "annex code", 18, true)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if kind == "0" && code.chars().count() > 8 {
            return Err(format!("row {row_number}: type 0 annex code exceeds 8 characters").into());
        }
        if !source_keys.insert((kind.to_owned(), code.to_owned())) {
            return Err(format!("row {row_number}: duplicate source annex {kind}/{code}").into());
        }
        if !matches!(person_type, "N" | "J" | "D") {
            return Err(format!("row {row_number}: person type must be N, J, or D").into());
        }
        if !matches!(
            document_type,
            "0" | "1" | "4" | "6" | "7" | "A" | "B" | "C" | "D" | "E" | "F"
        ) {
            return Err(format!(
                "row {row_number}: unsupported identity document type {document_type}"
            )
            .into());
        }
        validate_ctanex01_document_number(document_type, document_number)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        if document_type == "6" {
            if supplied_ruc.len() != 11 || !supplied_ruc.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(format!(
                    "row {row_number}: RUC must contain 11 digits for document type 6"
                )
                .into());
            }
        } else if !supplied_ruc.is_empty() {
            return Err(
                format!("row {row_number}: RUC must be empty unless document type is 6").into(),
            );
        }
        if !matches!(national_foreign_type, "N" | "E") {
            return Err(format!("row {row_number}: Tipo must be N or E").into());
        }
        if !matches!(currency, "" | "MN" | "US") {
            return Err(format!("row {row_number}: currency must be empty, MN, or US").into());
        }
        if !matches!(domicile, "SI" | "NO") {
            return Err(format!("row {row_number}: ¿Domiciliado? must be SI or NO").into());
        }
        if domicile == "SI" {
            if person_type == "D" {
                return Err(format!(
                    "row {row_number}: a non-domiciled person cannot be marked SI"
                )
                .into());
            }
            if !supplied_nationality.is_empty() {
                return Err(format!(
                    "row {row_number}: nationality must be empty for a domiciled person"
                )
                .into());
            }
        } else if supplied_nationality.is_empty()
            || !nationality_codes.contains_key(supplied_nationality)
        {
            return Err(format!("row {row_number}: nationality must be a code in Table R2 for a non-domiciled person").into());
        }

        if document_type == "1" || (document_type == "6" && person_type == "N") {
            for (field, label) in [
                (paternal_surname, "paternal surname"),
                (maternal_surname, "maternal surname"),
                (given_names, "given names"),
            ] {
                validate_text(field, label, 30, true)
                    .map_err(|error| format!("row {row_number}: {error}"))?;
            }
        } else if person_type != "D"
            && matches!(document_type, "0" | "4" | "7" | "A" | "C" | "D" | "E" | "F")
            && [paternal_surname, maternal_surname, given_names]
                .iter()
                .all(|field| field.is_empty())
        {
            return Err(format!(
                "row {row_number}: at least one surname or given name is required"
            )
            .into());
        }
        if person_type == "D"
            && (!paternal_surname.is_empty()
                || !maternal_surname.is_empty()
                || !given_names.is_empty())
        {
            return Err(format!(
                "row {row_number}: non-domiciled person must not include surnames or given names"
            )
            .into());
        }
        validate_text(paternal_surname, "paternal surname", 20, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(maternal_surname, "maternal surname", 20, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(given_names, "given names", 30, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_text(reference, "annex reference", 40, false)
            .map_err(|error| format!("row {row_number}: {error}"))?;

        if name.is_empty() && person_type == "N" && !paternal_surname.is_empty() {
            name = [paternal_surname, maternal_surname, given_names]
                .into_iter()
                .filter(|field| !field.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
        }
        validate_text(&name, "annex name", 40, true)
            .map_err(|error| format!("row {row_number}: {error}"))?;

        let key = (kind.to_owned(), code.to_owned());
        let nationality = if domicile == "SI" {
            peruano_code
                .as_deref()
                .ok_or_else(|| "general tables are missing the Table R2 PERUANO code".to_owned())?
        } else {
            supplied_nationality
        };
        let profile = [
            ("person_type", person_type),
            (
                "paternal_surname",
                if person_type == "N" {
                    paternal_surname
                } else {
                    ""
                },
            ),
            (
                "maternal_surname",
                if person_type == "N" {
                    maternal_surname
                } else {
                    ""
                },
            ),
            (
                "given_names",
                if person_type == "N" { given_names } else { "" },
            ),
            ("identity_document_type", document_type),
            ("identity_document_number", document_number),
            ("nationality", nationality),
            ("national_foreign_type_code", national_foreign_type),
            (
                "tax_residency_status",
                if domicile == "SI" {
                    "domiciled"
                } else {
                    "non_domiciled"
                },
            ),
        ];
        if let Some(existing) = table.records.get_mut(&key) {
            if ctanex01_person_profile_missing(&table.legacy_headers, existing) {
                apply_ctanex01_person_profile(&table.legacy_headers, existing, &profile)
                    .map_err(|error| format!("row {row_number}: {error}"))?;
            }
            continue;
        }
        let ruc = if document_type == "6" {
            supplied_ruc
        } else {
            document_number
        };
        let mut annex = new_annex(
            kind,
            code,
            &name,
            reference,
            ruc,
            currency,
            "V",
            table.legacy_headers.len(),
        )
        .map_err(|error| format!("row {row_number}: {error}"))?;
        apply_ctanex01_person_profile(&table.legacy_headers, &mut annex, &profile)
            .map_err(|error| format!("row {row_number}: {error}"))?;
        validate_entry(&annex).map_err(|error| format!("row {row_number}: {error}"))?;
        table.records.insert(key, annex);
    }
    write(table, out)
}

fn ctanex01_person_profile_missing(headers: &[String], annex: &Annex) -> bool {
    CAO_PERSON_FIELDS.iter().all(|(field, _)| {
        headers
            .iter()
            .position(|header| header == field)
            .and_then(|index| annex.legacy.get(index))
            .is_none_or(String::is_empty)
    })
}

fn apply_ctanex01_person_profile(
    headers: &[String],
    annex: &mut Annex,
    profile: &[(&str, &str)],
) -> Result<(), Box<dyn Error>> {
    for (field, value) in profile {
        let position = headers
            .iter()
            .position(|header| header == field)
            .ok_or_else(|| format!("missing native annex field {field}"))?;
        annex.legacy[position] = (*value).to_owned();
    }
    Ok(())
}

fn load_ctanex01_nationalities(
    path: &Path,
) -> Result<(BTreeMap<String, String>, Option<String>), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("CTANEX01 general table columns must be table,code,name".into());
    }
    let mut nationalities = BTreeMap::new();
    let mut peruano_code = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if row.len() != 3 {
            return Err(format!("row {}: invalid general-table row", index + 2).into());
        }
        if row[0].trim() != "R2" {
            continue;
        }
        let code = row[1].trim().to_owned();
        let name = row[2].trim().to_owned();
        if code.is_empty() || code.chars().count() > 8 {
            return Err(format!("row {}: invalid Table R2 nationality code", index + 2).into());
        }
        if name == "PERUANO" {
            peruano_code = Some(code.clone());
        }
        if nationalities.insert(code.clone(), name).is_some() {
            return Err(format!("row {}: duplicate Table R2 code {code}", index + 2).into());
        }
    }
    Ok((nationalities, peruano_code))
}

fn validate_ctanex01_document_number(
    document_type: &str,
    document_number: &str,
) -> Result<(), Box<dyn Error>> {
    if document_number.is_empty() {
        return Err("identity document number is required".into());
    }
    let numeric = document_number.bytes().all(|byte| byte.is_ascii_digit());
    let valid = match document_type {
        "0" => document_number.chars().count() <= 15,
        "1" => numeric && document_number.len() == 8,
        "4" | "7" => document_number.chars().count() <= 12,
        "6" => numeric && document_number.len() == 11,
        "A" => numeric && document_number.len() == 15,
        "B" | "C" | "D" | "E" | "F" => document_number.chars().count() == 15,
        _ => false,
    };
    if !valid {
        return Err(format!("invalid identity document number for type {document_type}").into());
    }
    Ok(())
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

pub(crate) fn agregar_persona(
    path: &Path,
    types_path: &Path,
    entry: PersonAnnexEntry,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let types = read_types(types_path)?;
    validate_new_type(&entry.kind, &types)?;
    let mut table = read(path)?;
    validate_types(&table, &types)?;
    let key = (entry.kind.clone(), entry.code.clone());
    if table.records.contains_key(&key) {
        return Err(format!("duplicate annex {}/{}", key.0, key.1).into());
    }
    if entry.ruc.trim().is_empty() {
        return Err("CTANEX03 requires an RUC".into());
    }
    if !matches!(entry.person_type.as_str(), "N" | "J" | "D") {
        return Err("CTANEX03 person type must be N, J, or D".into());
    }
    if !matches!(
        entry.identity_document_type.as_str(),
        "0" | "1" | "2" | "3" | "4" | "6" | "7" | "A"
    ) {
        return Err("CTANEX03 identity document type is not supported".into());
    }
    if entry.identity_document_number.trim().is_empty() {
        return Err("CTANEX03 identity document number is required".into());
    }
    if !matches!(entry.national_foreign_type_code.as_str(), "N" | "E") {
        return Err("CTANEX03 national/foreign type must be N or E".into());
    }
    for (field, label, max, required) in [
        (&entry.paternal_surname, "paternal surname", 20, false),
        (&entry.maternal_surname, "maternal surname", 20, false),
        (&entry.given_names, "given names", 20, false),
        (
            &entry.identity_document_type,
            "identity document type",
            2,
            true,
        ),
        (
            &entry.identity_document_number,
            "identity document number",
            15,
            true,
        ),
    ] {
        validate_text(field, label, max, required)?;
    }
    if matches!(entry.kind.as_str(), "C" | "P" | "H")
        && entry.person_type == "N"
        && [
            entry.paternal_surname.as_str(),
            entry.maternal_surname.as_str(),
            entry.given_names.as_str(),
        ]
        .iter()
        .any(|value| value.trim().is_empty())
    {
        return Err("natural client, supplier, and honorarios annexes require both surnames and given names".into());
    }

    ensure_profile_columns(&mut table, &CAO_PERSON_FIELDS)?;
    ensure_native_profile_columns(&mut table, &["tax_residency_status"]);
    let mut annex = new_annex(
        &entry.kind,
        &entry.code,
        &entry.name,
        &entry.reference,
        &entry.ruc,
        "",
        "V",
        table.legacy_headers.len(),
    )?;
    let tax_residency_status = if entry.person_type == "D" {
        "non_domiciled"
    } else {
        ""
    };
    let values = [
        ("person_type", entry.person_type),
        ("paternal_surname", entry.paternal_surname),
        ("maternal_surname", entry.maternal_surname),
        ("given_names", entry.given_names),
        ("identity_document_type", entry.identity_document_type),
        ("identity_document_number", entry.identity_document_number),
        ("nationality", String::new()),
        (
            "national_foreign_type_code",
            entry.national_foreign_type_code,
        ),
        ("tax_residency_status", tax_residency_status.to_owned()),
    ];
    for (field, value) in values {
        let position = table
            .legacy_headers
            .iter()
            .position(|header| header == field)
            .ok_or_else(|| format!("missing native person field {field}"))?;
        annex.legacy[position] = value;
    }
    validate_entry(&annex)?;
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
        .chain(CAO_PROVIDER_FIELDS.iter())
        .chain(LEGACY_CAO_PENSION_FIELDS.iter())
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

fn ensure_profile_columns(
    table: &mut AnnexTable,
    fields: &[(&str, &str)],
) -> Result<(), Box<dyn Error>> {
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
            annex.legacy.push(if *native == "provider_birth_date" {
                normalize_dbf_date(&value)?
            } else {
                value
            });
        }
    }
    Ok(())
}

fn ensure_native_profile_columns(table: &mut AnnexTable, fields: &[&str]) {
    for field in fields {
        if table.legacy_headers.iter().any(|header| header == field) {
            continue;
        }
        table.legacy_headers.push((*field).to_owned());
        for annex in table.records.values_mut() {
            annex.legacy.push(String::new());
        }
    }
}

pub fn listar_personas(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["type", "code"].into_iter().chain(PERSON_HEADERS))?;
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
    nationality: &str,
    national_foreign_type_code: &str,
    tax_residency_status: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let values = [
        optional(person_type),
        optional(paternal_surname),
        optional(maternal_surname),
        optional(given_names),
        optional(identity_document_type),
        optional(identity_document_number),
        optional(nationality),
        optional(national_foreign_type_code),
        optional(tax_residency_status),
    ];
    for (index, (field, _, max)) in [
        ("person type", "person_type", 1),
        ("paternal surname", "paternal_surname", 20),
        ("maternal surname", "maternal_surname", 20),
        ("given names", "given_names", 20),
        ("identity document type", "identity_document_type", 2),
        ("identity document number", "identity_document_number", 15),
        ("nationality", "nationality", 4),
        (
            "national/foreign type code",
            "national_foreign_type_code",
            1,
        ),
    ]
    .iter()
    .enumerate()
    {
        validate_text(&values[index], field, *max, false)?;
    }
    if !matches!(values[8].as_str(), "" | "domiciled" | "non_domiciled") {
        return Err("tax residency status must be domiciled, non_domiciled, or empty".into());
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
    ensure_profile_columns(&mut table, &CAO_PERSON_FIELDS)?;
    ensure_native_profile_columns(&mut table, &["tax_residency_status"]);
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

pub fn listar_prestadores(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["type", "code"].into_iter().chain(PROVIDER_PROFILE_HEADERS))?;
    for annex in table.records.values() {
        let birth_date = normalize_dbf_date(profile_field(&table, annex, "provider_birth_date"))?;
        let row = [annex.kind.as_str(), annex.code.as_str()]
            .into_iter()
            .chain(PROVIDER_PROFILE_HEADERS.iter().map(|header| {
                if *header == "provider_birth_date" {
                    birth_date.as_str()
                } else {
                    profile_field(&table, annex, header)
                }
            }));
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn modificar_prestador(
    path: &Path,
    kind: &str,
    code: &str,
    fields: &[String; 16],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let values: [String; 16] = std::array::from_fn(|index| optional(&fields[index]));
    let limits = [6, 10, 4, 60, 2, 2, 2, 20, 4, 4, 2, 20, 40, 6, 2, 2];
    for (index, (header, value)) in PROVIDER_PROFILE_HEADERS.iter().zip(&values).enumerate() {
        if index == 1 {
            if !value.is_empty() && !super::comprobantes::valid_date(value) {
                return Err("provider birth date must be a valid YYYY-MM-DD date".into());
            }
        } else {
            validate_text(value, header, limits[index], false)?;
        }
    }
    if kind == "H"
        && [0, 1, 2, 4, 14]
            .iter()
            .any(|index| values[*index].trim().is_empty())
    {
        return Err(
            "service providers require sex, birth date, nationality, EsSalud Vida, and situation"
                .into(),
        );
    }

    let mut table = read(path)?;
    let key = (kind.to_owned(), code.to_owned());
    let annex = table
        .records
        .get(&key)
        .ok_or_else(|| format!("unknown annex {kind}/{code}"))?;
    let non_domiciled = profile_field(&table, annex, "person_type").trim() == "D"
        || profile_field(&table, annex, "tax_residency_status").trim() == "non_domiciled";
    if kind == "H" && non_domiciled {
        for index in 6..=12 {
            if values[index].trim().is_empty() {
                return Err(format!(
                    "non-domiciled service providers require {}",
                    PROVIDER_PROFILE_HEADERS[index]
                )
                .into());
            }
        }
    }
    ensure_profile_columns(&mut table, &CAO_PERSON_FIELDS)?;
    ensure_profile_columns(&mut table, &LEGACY_CAO_PENSION_FIELDS)?;
    ensure_profile_columns(&mut table, &CAO_PROVIDER_FIELDS)?;
    let positions: Vec<_> = PROVIDER_PROFILE_HEADERS
        .iter()
        .map(|header| {
            table
                .legacy_headers
                .iter()
                .position(|candidate| candidate == header)
                .ok_or_else(|| format!("missing provider field {header}"))
        })
        .collect::<Result<_, _>>()?;
    let annex = table.records.get_mut(&key).ok_or("annex not found")?;
    for (position, value) in positions.into_iter().zip(values) {
        annex.legacy[position] = value;
    }
    write(table, out)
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
    ensure_profile_columns(&mut table, &CAO_CONTACT_FIELDS)?;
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

pub fn listar_pensiones(path: &Path, mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = read(path)?;
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(["type", "code"].into_iter().chain(PENSION_PROFILE_HEADERS))?;
    for annex in table.records.values() {
        let birth_date = normalize_dbf_date(profile_field(&table, annex, "provider_birth_date"))?;
        let institution = profile_field(&table, annex, "pension_institution");
        let raw_commission = profile_field(&table, annex, "commission_type");
        let commission_type = match raw_commission {
            "01" => "MIXTA",
            "02" => "FLUJO",
            value => value,
        };
        let cuspp = profile_field(&table, annex, "cuspp");
        let stored_system = profile_field(&table, annex, "pension_system");
        let system = if !stored_system.is_empty() {
            stored_system
        } else if institution.is_empty() {
            ""
        } else if commission_type.is_empty() && cuspp.is_empty() {
            "01"
        } else if commission_type.is_empty() {
            return Err(format!(
                "annex {}/{} has CUSPP without AFP commission type",
                annex.kind, annex.code
            )
            .into());
        } else {
            "02"
        };
        writer.write_record([
            annex.kind.as_str(),
            annex.code.as_str(),
            birth_date.as_str(),
            system,
            institution,
            commission_type,
            cuspp,
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn modificar_pension(
    path: &Path,
    kind: &str,
    code: &str,
    birth_date: &str,
    system: &str,
    institution: &str,
    commission_type: &str,
    cuspp: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let birth_date = optional(birth_date);
    let system = optional(system);
    let institution = optional(institution);
    let commission_type = optional(commission_type);
    let cuspp = optional(cuspp);
    if !birth_date.is_empty() && !super::comprobantes::valid_date(&birth_date) {
        return Err("provider birth date must be a valid YYYY-MM-DD date".into());
    }
    if !matches!(system.as_str(), "" | "01" | "02") {
        return Err("pension system must be empty, 01 (ONP), or 02 (AFP)".into());
    }
    validate_text(&institution, "pension institution", 18, false)?;
    validate_text(&cuspp, "CUSPP", 20, false)?;
    match system.as_str() {
        "" if !institution.is_empty() || !commission_type.is_empty() || !cuspp.is_empty() => {
            return Err("pension details require a pension system".into());
        }
        "01" if institution.is_empty() || !commission_type.is_empty() || !cuspp.is_empty() => {
            return Err("ONP requires an institution and no AFP commission or CUSPP".into());
        }
        "02" if institution.is_empty()
            || !matches!(commission_type.as_str(), "MIXTA" | "FLUJO") =>
        {
            return Err("AFP requires an institution and MIXTA or FLUJO commission type".into());
        }
        _ => {}
    }

    let mut table = read(path)?;
    let key = (kind.to_owned(), code.to_owned());
    if !table.records.contains_key(&key) {
        return Err(format!("unknown annex {kind}/{code}").into());
    }
    ensure_profile_columns(&mut table, &LEGACY_CAO_PENSION_FIELDS)?;
    if !table
        .legacy_headers
        .iter()
        .any(|header| header == "pension_system")
    {
        table.legacy_headers.push("pension_system".to_owned());
        for annex in table.records.values_mut() {
            annex.legacy.push(String::new());
        }
    }
    let positions: Vec<_> = PENSION_PROFILE_HEADERS
        .iter()
        .map(|header| {
            table
                .legacy_headers
                .iter()
                .position(|candidate| candidate == header)
                .ok_or_else(|| format!("missing pension profile field {header}"))
        })
        .collect::<Result<_, _>>()?;
    let values = [birth_date, system, institution, commission_type, cuspp];
    let annex = table.records.get_mut(&key).ok_or("annex not found")?;
    for (position, value) in positions.into_iter().zip(values) {
        annex.legacy[position] = value;
    }
    write(table, out)
}
