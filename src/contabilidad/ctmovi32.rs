use super::comprobantes::carga_csv::{self, Numbering, Outputs, Sources};
use crate::{contabilidad::comprobantes, contabilidad::importes::cents};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const HEADER_FIELDS: [&str; 15] = [
    "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL", "CTIPO",
    "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
];

const DETAIL_FIELDS: [&str; 17] = [
    "DSUBDIA", "DCOMPRO", "DSECUE", "DFECCOM", "DCUENTA", "DCODANE", "DCENCOS", "DCODMON", "DDH",
    "DIMPORT", "DTIPDOC", "DNUMDOC", "DFECDOC", "DFECVEN", "DAREA", "DFLAG", "DXGLOSA",
];

const MAPPED_DETAIL_FIELDS: [&str; 18] = [
    "DSUBDIA", "DCOMPRO", "DSECUE", "DFECCOM", "DCUENTA", "DCODANE", "DCENCOS", "DCODMON", "DDH",
    "DIMPORT", "DTIPDOC", "DNUMDOC", "DFECDOC", "DFECVEN", "DAREA", "DFLAG", "DXGLOSA", "DCTAORI",
];

struct Voucher {
    subjournal: String,
    number: String,
    source_status: String,
    date: String,
    currency: String,
    custom_rate: String,
    description: String,
    conversion_type: String,
    conversion_flag: String,
    conversion_date: String,
    legacy_metadata: [String; 4],
    line: usize,
}

struct Detail {
    sequence: u32,
    row: StringRecord,
    line: usize,
}

struct PreparedImport {
    input: Vec<u8>,
    finalized_vouchers: Vec<(String, String)>,
}

pub fn validar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(exercise, headers_path, details_path, rate_selection)?;
    carga_csv::validar_desde_entrada(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &[headers_path, details_path],
        &prepared.finalized_vouchers,
        &mut out,
    )
}

pub fn validar_dbf(
    exercise: &str,
    encoding: &str,
    headers_path: &Path,
    details_path: &Path,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let headers = dbf_as_csv(headers_path, encoding)?;
    let details = dbf_as_csv(details_path, encoding)?;
    let prepared = preparar_desde_csv(exercise, &headers, &details, rate_selection)?;
    carga_csv::validar_desde_entrada(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &[headers_path, details_path],
        &prepared.finalized_vouchers,
        &mut out,
    )
}

pub fn importar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(exercise, headers_path, details_path, rate_selection)?;
    carga_csv::importar_desde_entrada(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &[headers_path, details_path],
        &prepared.finalized_vouchers,
        outputs,
        &mut out,
    )
}

pub fn importar_dbf(
    exercise: &str,
    encoding: &str,
    headers_path: &Path,
    details_path: &Path,
    rate_selection: Option<&str>,
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let headers = dbf_as_csv(headers_path, encoding)?;
    let details = dbf_as_csv(details_path, encoding)?;
    let prepared = preparar_desde_csv(exercise, &headers, &details, rate_selection)?;
    carga_csv::importar_desde_entrada(
        sources,
        Numbering::Preserve,
        &prepared.input,
        &[headers_path, details_path],
        &prepared.finalized_vouchers,
        outputs,
        &mut out,
    )
}

fn preparar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    rate_selection: Option<&str>,
) -> Result<PreparedImport, Box<dyn Error>> {
    let headers = std::fs::read(headers_path)?;
    let details = std::fs::read(details_path)?;
    preparar_desde_csv(exercise, &headers, &details, rate_selection)
}

fn preparar_desde_csv(
    exercise: &str,
    headers: &[u8],
    details: &[u8],
    rate_selection: Option<&str>,
) -> Result<PreparedImport, Box<dyn Error>> {
    let year = parse_exercise(exercise)?;
    if let Some(selection) = rate_selection {
        if !matches!(selection, "buy" | "sell") {
            return Err("F conversion rate selection must be buy or sell".into());
        }
    }
    let (header_columns, source_headers) = read_csv(headers, &HEADER_FIELDS, "header")?;
    let (detail_columns, source_details) = read_csv(details, &DETAIL_FIELDS, "detail")?;
    reject_unmapped_values(&source_headers, &HEADER_FIELDS, &header_columns, "header")?;
    reject_unmapped_values(
        &source_details,
        &MAPPED_DETAIL_FIELDS,
        &detail_columns,
        "detail",
    )?;

    let mut vouchers = Vec::with_capacity(source_headers.len());
    let mut by_key = HashMap::<(String, String), usize>::new();
    for (index, row) in source_headers.iter().enumerate() {
        let line = index + 2;
        let subjournal = field(row, &header_columns, "CSUBDIA")?;
        let number = field(row, &header_columns, "CCOMPRO")?;
        let key = (subjournal.to_owned(), number.to_owned());
        if subjournal.is_empty() || number.is_empty() {
            return Err(format!("header row {line}: subjournal and voucher are required").into());
        }
        if by_key.insert(key, vouchers.len()).is_some() {
            return Err(format!("header row {line}: duplicate subjournal and voucher").into());
        }
        let date = legacy_date(field(row, &header_columns, "CFECCOM")?, year, line, false)?;
        let currency = field(row, &header_columns, "CCODMON")?;
        if !matches!(currency, "MN" | "US") {
            return Err(format!("header row {line}: currency must be MN or US").into());
        }
        let source_status = field(row, &header_columns, "CSITUA")?;
        if !matches!(source_status, "P" | "F") {
            return Err(format!("header row {line}: CSITUA must be P or F").into());
        }
        let extorno = field(row, &header_columns, "CEXTOR")?.to_owned();
        if !matches!(extorno.as_str(), "" | "N") {
            return Err(format!(
                "header row {line}: extorned vouchers are not supported by this import"
            )
            .into());
        }
        let total = cents(field(row, &header_columns, "CTOTAL")?)
            .map_err(|error| format!("header row {line}: invalid CTOTAL: {error}"))?;
        if total < 0 {
            return Err(format!("header row {line}: CTOTAL cannot be negative").into());
        }
        let conversion_flag = field(row, &header_columns, "CFLAG")?.to_owned();
        if !matches!(conversion_flag.as_str(), "S" | "N") {
            return Err(format!("header row {line}: CFLAG must be S or N").into());
        }
        let conversion_type = field(row, &header_columns, "CTIPO")?.to_owned();
        let conversion_type = if conversion_type.is_empty() && conversion_flag == "N" {
            "M".to_owned()
        } else {
            conversion_type
        };
        if !matches!(conversion_type.as_str(), "M" | "V" | "C" | "F") {
            return Err(format!("header row {line}: CTIPO must be M, V, C, or F").into());
        }
        let conversion_date = if conversion_type == "F" {
            legacy_date(
                field(row, &header_columns, "CFECCAM")?,
                year,
                line,
                conversion_flag == "N",
            )?
        } else {
            String::new()
        };
        if conversion_flag == "S" && conversion_type == "F" && rate_selection.is_none() {
            return Err(format!(
                "header row {line}: CTIPO=F needs an explicit buy or sell rate selection"
            )
            .into());
        }
        vouchers.push(Voucher {
            subjournal: subjournal.to_owned(),
            number: number.to_owned(),
            source_status: source_status.to_owned(),
            date,
            currency: currency.to_owned(),
            custom_rate: if conversion_type == "C" {
                field(row, &header_columns, "CTIPCAM")?.to_owned()
            } else {
                String::new()
            },
            description: field(row, &header_columns, "CGLOSA")?.to_owned(),
            conversion_type,
            conversion_flag,
            conversion_date,
            legacy_metadata: [
                field(row, &header_columns, "CORIG")?.to_owned(),
                field(row, &header_columns, "CFORM")?.to_owned(),
                field(row, &header_columns, "CTIPCOM")?.to_owned(),
                extorno,
            ],
            line,
        });
    }

    let mut grouped = (0..vouchers.len())
        .map(|_| Vec::<Detail>::new())
        .collect::<Vec<_>>();
    for (index, row) in source_details.into_iter().enumerate() {
        let line = index + 2;
        let subjournal = field(&row, &detail_columns, "DSUBDIA")?;
        let number = field(&row, &detail_columns, "DCOMPRO")?;
        let position = by_key
            .get(&(subjournal.to_owned(), number.to_owned()))
            .copied()
            .ok_or_else(|| format!("detail row {line}: no matching header voucher"))?;
        let sequence = field(&row, &detail_columns, "DSECUE")?
            .parse::<u32>()
            .map_err(|_| format!("detail row {line}: DSECUE must be a positive integer"))?;
        if sequence == 0 {
            return Err(format!("detail row {line}: DSECUE must be positive").into());
        }
        grouped[position].push(Detail {
            sequence,
            row,
            line,
        });
    }

    let mut writer = Writer::from_writer(Vec::new());
    let mut input_headers = carga_csv::INPUT_HEADERS.to_vec();
    input_headers.extend(carga_csv::CTMOVI32_METADATA_HEADERS);
    writer.write_record(input_headers)?;
    for (voucher, mut details) in vouchers.iter().zip(grouped) {
        if details.is_empty() {
            return Err(format!("header row {}: voucher has no detail rows", voucher.line).into());
        }
        details.sort_by_key(|detail| detail.sequence);
        for (index, detail) in details.iter().enumerate() {
            if detail.sequence != (index + 1) as u32 {
                return Err(format!(
                    "detail row {}: DSECUE must be contiguous from 0001 within each voucher",
                    detail.line
                )
                .into());
            }
        }
        for detail in details {
            write_import_row(
                &mut writer,
                voucher,
                &detail,
                year,
                rate_selection,
                &detail_columns,
            )?;
        }
    }
    let finalized_vouchers = vouchers
        .iter()
        .filter(|voucher| voucher.source_status == "F")
        .map(|voucher| (voucher.subjournal.clone(), voucher.number.clone()))
        .collect();
    Ok(PreparedImport {
        input: writer.into_inner()?,
        finalized_vouchers,
    })
}

fn write_import_row(
    writer: &mut Writer<Vec<u8>>,
    voucher: &Voucher,
    detail: &Detail,
    year: u16,
    rate_selection: Option<&str>,
    columns: &HashMap<String, usize>,
) -> Result<(), Box<dyn Error>> {
    let row = &detail.row;
    let line = detail.line;
    let detail_date = legacy_date(field(row, columns, "DFECCOM")?, year, line, false)?;
    if detail_date != voucher.date {
        return Err(format!("detail row {line}: DFECCOM does not match its header CFECCOM").into());
    }
    let detail_flag = field(row, columns, "DFLAG")?;
    if detail_flag != voucher.conversion_flag {
        return Err(format!("detail row {line}: DFLAG does not match header CFLAG").into());
    }
    let detail_currency = field(row, columns, "DCODMON")?;
    if !matches!(detail_currency, "MN" | "US") {
        return Err(format!("detail row {line}: DCODMON must be MN or US").into());
    }
    if voucher.conversion_flag == "S" && detail_currency != voucher.currency {
        return Err(format!(
            "detail row {line}: converted detail currency must match header CCODMON"
        )
        .into());
    }
    let mut output = vec![
        String::new();
        carga_csv::INPUT_HEADERS.len()
            + carga_csv::CTMOVI32_METADATA_HEADERS.len()
    ];
    output[0] = voucher.subjournal.clone();
    output[1] = voucher.number.clone();
    output[2] = voucher.date.clone();
    output[3] = voucher.currency.clone();
    output[4] = voucher.description.clone();
    output[5] = voucher.custom_rate.clone();
    output[6] = voucher.conversion_type.clone();
    output[7] = voucher.conversion_flag.clone();
    output[8] = voucher.conversion_date.clone();
    output[9] = field(row, columns, "DCUENTA")?.to_owned();
    output[10] = field(row, columns, "DCODANE")?.to_owned();
    output[11] = field(row, columns, "DCENCOS")?.to_owned();
    output[12] = field(row, columns, "DDH")?.to_owned();
    output[13] = field(row, columns, "DIMPORT")?.to_owned();
    if voucher.conversion_flag == "N" {
        match detail_currency {
            "US" => output[14] = field(row, columns, "DIMPORT")?.to_owned(),
            "MN" => output[15] = field(row, columns, "DIMPORT")?.to_owned(),
            _ => unreachable!(),
        }
    }
    output[16] = field(row, columns, "DTIPDOC")?.to_owned();
    output[17] = field(row, columns, "DNUMDOC")?.to_owned();
    output[18] = legacy_date(field(row, columns, "DFECDOC")?, year, line, true)?;
    output[19] = legacy_date(field(row, columns, "DFECVEN")?, year, line, true)?;
    output[20] = field(row, columns, "DAREA")?.to_owned();
    output[21] = field(row, columns, "DXGLOSA")?.to_owned();
    if voucher.conversion_flag == "S" && voucher.conversion_type == "F" {
        output[37] = rate_selection.unwrap_or_default().to_owned();
    }
    for (index, value) in voucher.legacy_metadata.iter().enumerate() {
        output[carga_csv::INPUT_HEADERS.len() + index] = value.clone();
    }
    output[carga_csv::INPUT_HEADERS.len() + voucher.legacy_metadata.len()] = columns
        .get("DCTAORI")
        .and_then(|index| row.get(*index))
        .unwrap_or_default()
        .trim()
        .to_owned();
    writer.write_record(output)?;
    Ok(())
}

fn read_csv(
    bytes: &[u8],
    required_fields: &[&str],
    label: &str,
) -> Result<(HashMap<String, usize>, Vec<StringRecord>), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().trim(csv::Trim::All).from_reader(bytes);
    let headers = reader.headers()?.clone();
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        let header = header.trim().to_ascii_uppercase();
        if header.is_empty() || columns.insert(header.clone(), index).is_some() {
            return Err(format!("{label} CSV has an empty or duplicate column name").into());
        }
    }
    for field in required_fields {
        if !columns.contains_key(*field) {
            return Err(format!("{label} CSV is missing required column {field}").into());
        }
    }
    let records = reader.records().collect::<Result<Vec<_>, _>>()?;
    Ok((columns, records))
}

fn dbf_as_csv(path: &Path, encoding: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut exported = Vec::new();
    crate::export::export(path, encoding, &mut exported)?;
    let mut reader = ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(exported.as_slice());
    let headers = reader.headers()?.clone();
    let deleted = headers
        .iter()
        .position(|header| header == "_deleted")
        .ok_or("DBF export is missing its deletion marker")?;
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record(
        headers
            .iter()
            .enumerate()
            .filter_map(|(index, header)| (index != deleted).then_some(header)),
    )?;
    for record in reader.records() {
        let record = record?;
        match record.get(deleted) {
            Some("false") => writer.write_record(
                record
                    .iter()
                    .enumerate()
                    .filter_map(|(index, value)| (index != deleted).then_some(value)),
            )?,
            Some("true") => {}
            _ => return Err("DBF export contains an invalid deletion marker".into()),
        }
    }
    Ok(writer.into_inner()?)
}

fn reject_unmapped_values(
    rows: &[StringRecord],
    required: &[&str],
    columns: &HashMap<String, usize>,
    label: &str,
) -> Result<(), Box<dyn Error>> {
    for (name, index) in columns {
        if required.contains(&name.as_str()) {
            continue;
        }
        if let Some((row, _)) = rows
            .iter()
            .enumerate()
            .find(|(_, record)| record.get(*index).unwrap_or_default().trim() != "")
        {
            return Err(format!(
                "{label} row {}: nonempty field {name} has no mapped Contable field",
                row + 2
            )
            .into());
        }
    }
    Ok(())
}

fn field<'a>(
    row: &'a StringRecord,
    columns: &HashMap<String, usize>,
    name: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let index = columns
        .get(name)
        .ok_or_else(|| format!("missing source field {name}"))?;
    Ok(row.get(*index).unwrap_or_default().trim())
}

fn parse_exercise(value: &str) -> Result<u16, Box<dyn Error>> {
    if value.len() != 4 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("exercise must be a four-digit year".into());
    }
    let year = value.parse::<u16>()?;
    if year == 0 {
        return Err("exercise must be greater than zero".into());
    }
    Ok(year)
}

fn legacy_date(
    value: &str,
    year: u16,
    row: usize,
    optional: bool,
) -> Result<String, Box<dyn Error>> {
    if value.is_empty() || value == "000000" {
        if optional {
            return Ok(String::new());
        }
        return Err(format!("row {row}: date is required").into());
    }
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row}: date must use legacy AAMMDD format").into());
    }
    if value[..2] != format!("{:02}", year % 100) {
        return Err(format!("row {row}: date does not belong to exercise {year}").into());
    }
    let date = format!("{year:04}-{}-{}", &value[2..4], &value[4..6]);
    if !comprobantes::valid_date(&date) {
        return Err(format!("row {row}: invalid date").into());
    }
    Ok(date)
}
