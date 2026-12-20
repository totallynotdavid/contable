use super::comprobantes::carga_csv::{self, Numbering, Outputs, Sources};
use crate::{contabilidad::comprobantes, contabilidad::importes::cents};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

pub struct SqlAnnexImport<'a> {
    pub can: &'a Path,
    pub types: &'a Path,
    pub output: Option<&'a Path>,
}

const HEADER_FIELDS: [&str; 15] = [
    "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL", "CTIPO",
    "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
];

const DETAIL_FIELDS: [&str; 41] = [
    "DSUBDIA", "DCOMPRO", "DSECUE", "DFECCOM", "DCUENTA", "DCODANE", "DCENCOS", "DCODMON", "DDH",
    "DIMPORT", "DTIPDOC", "DNUMDOC", "DFECDOC", "DFECVEN", "DAREA", "DFLAG", "DXGLOSA", "DUSIMPOR",
    "DMNIMPOR", "DCODARC", "DCODANE2", "DTIPCAM", "DMONCOM", "DCOLCOM", "DBASCOM", "DINACOM",
    "DIGVCOM", "DTPCONV", "DFLGCOM", "DANECOM", "DTIPACO", "DMEDPAG", "DTIDREF", "DNDOREF",
    "DFECREF", "DBIMREF", "DIGVREF", "DTIPDOR", "DNUMDOR", "DFECDO2", "DMAQREF",
];

const OPTIONAL_DETAIL_FIELDS: [&str; 4] = ["DTEIMPOR", "DFECCOM2", "DFECDOC2", "DFECVEN2"];

const PRESERVED_DETAIL_FIELDS: [&str; 15] = [
    "DCODARC", "DTIPCAM", "DMONCOM", "DCOLCOM", "DBASCOM", "DINACOM", "DIGVCOM", "DTPCONV",
    "DFLGCOM", "DANECOM", "DTIPACO", "DTIDREF", "DNDOREF", "DFECREF", "DMAQREF",
];

pub fn plantilla(
    kind: &str,
    exercise: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = Writer::from_writer(out);
    match (kind, exercise) {
        ("cc", None) => writer.write_record(HEADER_FIELDS)?,
        ("cd", None) => {
            writer.write_record(DETAIL_FIELDS.into_iter().chain(OPTIONAL_DETAIL_FIELDS))?
        }
        ("year-map", Some(exercise)) => {
            let exercise = parse_exercise(exercise)?;
            writer.write_record(["year_suffix", "year"])?;
            writer.write_record([format!("{:02}", exercise % 100), format!("{exercise:04}")])?;
        }
        ("cc" | "cd", Some(_)) => {
            return Err("CC and CD templates do not take an exercise".into());
        }
        ("year-map", None) => {
            return Err("year-map template needs a four-digit exercise".into());
        }
        _ => return Err("template must be cc, cd, or year-map".into()),
    }
    writer.flush()?;
    Ok(())
}

struct Voucher {
    subjournal: String,
    number: String,
    source_status: String,
    date: String,
    currency: String,
    description: String,
    source_conversion_type: String,
    source_conversion_rate: String,
    source_conversion_flag: String,
    source_conversion_date: String,
    source_total: String,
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

pub fn previsualizar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    year_map_path: &Path,
    subjournal: Option<&str>,
    te_currency: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(
        exercise,
        headers_path,
        details_path,
        year_map_path,
        subjournal,
        te_currency,
    )?;
    out.write_all(&prepared.input)?;
    Ok(())
}

pub fn validar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    year_map_path: &Path,
    sources: Sources<'_>,
    annex_import: Option<SqlAnnexImport<'_>>,
    subjournal: Option<&str>,
    te_currency: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(
        exercise,
        headers_path,
        details_path,
        year_map_path,
        subjournal,
        te_currency,
    )?;
    let annexes_override = preparar_anexos_sql(sources.annexes, annex_import.as_ref())?;
    let mut additional_inputs = vec![headers_path, details_path, year_map_path];
    if let Some(annex_import) = &annex_import {
        additional_inputs.extend([annex_import.can, annex_import.types]);
    }
    match annexes_override {
        Some(annexes) => carga_csv::validar_desde_entrada_con_anexos(
            sources,
            Numbering::Preserve,
            &prepared.input,
            &additional_inputs,
            &prepared.finalized_vouchers,
            &annexes,
            &mut out,
        ),
        None => carga_csv::validar_desde_entrada(
            sources,
            Numbering::Preserve,
            &prepared.input,
            &additional_inputs,
            &prepared.finalized_vouchers,
            &mut out,
        ),
    }
}

pub fn importar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    year_map_path: &Path,
    sources: Sources<'_>,
    outputs: Outputs<'_>,
    annex_import: Option<SqlAnnexImport<'_>>,
    subjournal: Option<&str>,
    te_currency: Option<&str>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let prepared = preparar(
        exercise,
        headers_path,
        details_path,
        year_map_path,
        subjournal,
        te_currency,
    )?;
    let annexes_override = preparar_anexos_sql(sources.annexes, annex_import.as_ref())?;
    let mut additional_inputs = vec![headers_path, details_path, year_map_path];
    if let Some(annex_import) = &annex_import {
        additional_inputs.extend([annex_import.can, annex_import.types]);
    }
    if let Some(annexes) = annexes_override {
        let annex_output = annex_import
            .as_ref()
            .and_then(|annex_import| annex_import.output)
            .ok_or("SQL annex import needs an annex output path")?;
        if annex_output == Path::new("-") {
            return Err("SQL annex output must be a file path, not -".into());
        }
        let additional_outputs = [(annex_output, annexes.as_slice())];
        carga_csv::importar_desde_entrada_con_salidas_y_anexos(
            sources,
            Numbering::Preserve,
            &prepared.input,
            &additional_inputs,
            &prepared.finalized_vouchers,
            outputs,
            &additional_outputs,
            &annexes,
            &mut out,
        )
    } else {
        carga_csv::importar_desde_entrada(
            sources,
            Numbering::Preserve,
            &prepared.input,
            &additional_inputs,
            &prepared.finalized_vouchers,
            outputs,
            &mut out,
        )
    }
}

fn preparar_anexos_sql(
    current_annexes: Option<&Path>,
    annex_import: Option<&SqlAnnexImport<'_>>,
) -> Result<Option<Vec<u8>>, Box<dyn Error>> {
    let Some(annex_import) = annex_import else {
        return Ok(None);
    };
    let current_annexes = current_annexes
        .ok_or("SQL annex import needs the current ANNEXES CSV in the CTMOVI40 arguments")?;
    let sql_can = std::fs::read(annex_import.can)?;
    let types = std::fs::read(annex_import.types)?;
    let source = super::anexos::importar_sql_can(&sql_can, &types)?;
    let current = std::fs::read(current_annexes)?;
    Ok(Some(
        super::ctanex07::merge_data_union(&source, &current)?.data,
    ))
}

fn preparar(
    exercise: &str,
    headers_path: &Path,
    details_path: &Path,
    year_map_path: &Path,
    subjournal_filter: Option<&str>,
    te_currency: Option<&str>,
) -> Result<PreparedImport, Box<dyn Error>> {
    let exercise = parse_exercise(exercise)?;
    let year_map = load_year_map(year_map_path)?;
    let (header_columns, source_headers) = read_csv(headers_path, &HEADER_FIELDS, &[], "header")?;
    let (detail_columns, source_details) = read_csv(
        details_path,
        &DETAIL_FIELDS,
        &OPTIONAL_DETAIL_FIELDS,
        "detail",
    )?;
    let has_terminal_amount = detail_columns.contains_key("DTEIMPOR");
    if let Some(currency) = te_currency {
        if currency.is_empty() {
            return Err("--te-currency code cannot be empty".into());
        }
        if matches!(currency, "MN" | "US") {
            return Err("--te-currency must name a third currency, not MN or US".into());
        }
        if !has_terminal_amount {
            return Err("--te-currency requires the optional DTEIMPOR detail column".into());
        }
    }
    let has_secondary_dates =
        detail_columns.contains_key("DFECDOC2") || detail_columns.contains_key("DFECVEN2");
    let detail_metadata_headers = match (
        te_currency.is_some(),
        has_terminal_amount,
        has_secondary_dates,
    ) {
        (true, true, true) => {
            &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY_AND_DOCUMENT_DATES[..]
        }
        (true, true, false) => &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_CURRENCY[..],
        (false, true, true) => {
            &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE_AND_DOCUMENT_DATES[..]
        }
        (false, false, true) => {
            &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS_WITH_DOCUMENT_DATES[..]
        }
        (false, true, false) => &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS_WITH_TE[..],
        (false, false, false) => &carga_csv::CTMOVI40_DETAIL_METADATA_HEADERS[..],
        (true, false, _) => unreachable!("CTMOVI40 TE currency requires DTEIMPOR"),
    };

    let mut selected_headers = Vec::with_capacity(source_headers.len());
    for (index, row) in source_headers.iter().enumerate() {
        let subjournal = field(row, &header_columns, "CSUBDIA")?;
        if subjournal_filter.is_none_or(|selected| selected == subjournal) {
            selected_headers.push((index, row));
        }
    }
    if let Some(selected) = subjournal_filter
        && selected_headers.is_empty()
    {
        return Err(format!("no SQL voucher headers match subjournal {selected}").into());
    }

    let mut vouchers = Vec::with_capacity(selected_headers.len());
    let mut by_key = HashMap::<(String, String), usize>::new();
    for (index, row) in selected_headers {
        let line = index + 2;
        let subjournal = field(row, &header_columns, "CSUBDIA")?.to_owned();
        let number = field(row, &header_columns, "CCOMPRO")?.to_owned();
        if subjournal.is_empty() || number.is_empty() {
            return Err(format!("header row {line}: subjournal and voucher are required").into());
        }
        if by_key
            .insert((subjournal.clone(), number.clone()), vouchers.len())
            .is_some()
        {
            return Err(format!("header row {line}: duplicate subjournal and voucher").into());
        }

        let date = legacy_date(
            field(row, &header_columns, "CFECCOM")?,
            &year_map,
            line,
            "CFECCOM",
            false,
        )?;
        if date.get(..4) != Some(format!("{exercise:04}").as_str()) {
            return Err(format!(
                "header row {line}: CFECCOM does not belong to exercise {exercise}"
            )
            .into());
        }
        let currency = field(row, &header_columns, "CCODMON")?.to_owned();
        if !matches!(currency.as_str(), "MN" | "US") {
            return Err(format!("header row {line}: CCODMON must be MN or US").into());
        }
        let source_status = field(row, &header_columns, "CSITUA")?.to_owned();
        if !matches!(source_status.as_str(), "P" | "F") {
            return Err(format!("header row {line}: CSITUA must be P or F").into());
        }

        let extorno = field(row, &header_columns, "CEXTOR")?.to_owned();
        if !matches!(extorno.as_str(), "" | "N") {
            return Err(format!("header row {line}: extorned vouchers are not supported").into());
        }
        let source_conversion_flag = field(row, &header_columns, "CFLAG")?.to_owned();
        if !matches!(source_conversion_flag.as_str(), "S" | "N") {
            return Err(format!("header row {line}: CFLAG must be S or N").into());
        }
        let source_conversion_type = field(row, &header_columns, "CTIPO")?.to_owned();
        if !source_conversion_type.is_empty()
            && !matches!(source_conversion_type.as_str(), "M" | "V" | "C" | "F")
        {
            return Err(format!("header row {line}: CTIPO must be M, V, C, or F").into());
        }
        if source_conversion_flag == "S" && source_conversion_type.is_empty() {
            return Err(format!("header row {line}: CTIPO is required when CFLAG is S").into());
        }
        let source_conversion_rate = field(row, &header_columns, "CTIPCAM")?.to_owned();
        let source_conversion_date = field(row, &header_columns, "CFECCAM")?.to_owned();
        if !source_conversion_date.is_empty() {
            legacy_date(&source_conversion_date, &year_map, line, "CFECCAM", true)?;
        }
        if source_conversion_flag == "S" && source_conversion_type == "F" {
            legacy_date(&source_conversion_date, &year_map, line, "CFECCAM", false)?;
        }
        if source_conversion_flag == "S"
            && source_conversion_type == "C"
            && source_conversion_rate.is_empty()
        {
            return Err(format!("header row {line}: CTIPCAM is required for C conversion").into());
        }

        let source_total = field(row, &header_columns, "CTOTAL")?.to_owned();
        nonnegative_amount(&source_total, line, "CTOTAL", false)?;
        vouchers.push(Voucher {
            subjournal,
            number,
            source_status,
            date,
            currency,
            description: field(row, &header_columns, "CGLOSA")?.to_owned(),
            source_conversion_type,
            source_conversion_rate,
            source_conversion_flag,
            source_conversion_date,
            source_total,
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
        if subjournal_filter.is_some_and(|selected| selected != subjournal) {
            continue;
        }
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
    let mut output_headers = carga_csv::INPUT_HEADERS.to_vec();
    output_headers.extend(carga_csv::CTMOVI32_METADATA_HEADERS);
    output_headers.extend(carga_csv::CTMOVI40_METADATA_HEADERS);
    output_headers.extend(detail_metadata_headers.iter().copied());
    writer.write_record(output_headers)?;

    for (voucher, mut details) in vouchers.iter().zip(grouped) {
        if details.is_empty() {
            return Err(format!("header row {}: voucher has no detail rows", voucher.line).into());
        }
        if voucher.source_status == "F" {
            let mut debit_total = 0_i128;
            for detail in &details {
                if field(&detail.row, &detail_columns, "DDH")? != "D" {
                    continue;
                }
                let amount = field(&detail.row, &detail_columns, "DIMPORT")?;
                nonnegative_amount(amount, detail.line, "DIMPORT", false)?;
                debit_total = debit_total
                    .checked_add(cents(amount)?)
                    .ok_or("finalized debit total overflow")?;
            }
            let source_total = cents(&voucher.source_total)
                .map_err(|error| format!("header row {}: invalid CTOTAL: {error}", voucher.line))?;
            if source_total != debit_total {
                return Err(format!(
                    "header row {}: CTOTAL {} does not equal finalized debit DIMPORT total {}",
                    voucher.line,
                    voucher.source_total,
                    crate::contabilidad::importes::money(debit_total)
                )
                .into());
            }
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
                &detail_columns,
                detail_metadata_headers,
                &year_map,
                te_currency,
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
    columns: &HashMap<String, usize>,
    detail_metadata_headers: &[&str],
    year_map: &HashMap<String, u16>,
    te_currency: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let row = &detail.row;
    let line = detail.line;
    let date = legacy_date(
        field(row, columns, "DFECCOM")?,
        year_map,
        line,
        "DFECCOM",
        false,
    )?;
    if date != voucher.date {
        return Err(format!("detail row {line}: DFECCOM does not match header CFECCOM").into());
    }
    let flag = field(row, columns, "DFLAG")?;
    if flag != voucher.source_conversion_flag {
        return Err(format!("detail row {line}: DFLAG does not match header CFLAG").into());
    }
    let detail_currency = field(row, columns, "DCODMON")?;
    if !matches!(detail_currency, "MN" | "US") {
        return Err(format!("detail row {line}: DCODMON must be MN or US").into());
    }
    if voucher.source_conversion_flag == "S" && detail_currency != voucher.currency {
        return Err(
            format!("detail row {line}: converted detail currency must match CCODMON").into(),
        );
    }

    let original_amount = field(row, columns, "DIMPORT")?;
    nonnegative_amount(original_amount, line, "DIMPORT", false)?;
    let us_amount = field(row, columns, "DUSIMPOR")?;
    nonnegative_amount(us_amount, line, "DUSIMPOR", true)?;
    let mn_amount = field(row, columns, "DMNIMPOR")?;
    nonnegative_amount(mn_amount, line, "DMNIMPOR", true)?;
    let te_amount = if columns.contains_key("DTEIMPOR") {
        let amount = field(row, columns, "DTEIMPOR")?;
        nonnegative_amount(amount, line, "DTEIMPOR", true)?;
        Some(amount.to_owned())
    } else {
        None
    };

    let document_date = legacy_date(
        field(row, columns, "DFECDOC")?,
        year_map,
        line,
        "DFECDOC",
        true,
    )?;
    let due_date = legacy_date(
        field(row, columns, "DFECVEN")?,
        year_map,
        line,
        "DFECVEN",
        true,
    )?;
    let reference_date = legacy_date(
        field(row, columns, "DFECDO2")?,
        year_map,
        line,
        "DFECDO2",
        true,
    )?;
    let document_commit_date = match columns.get("DFECCOM2") {
        Some(index) => legacy_date(
            row.get(*index).unwrap_or_default().trim(),
            year_map,
            line,
            "DFECCOM2",
            true,
        )?,
        None => String::new(),
    };

    let mut output = vec![
        String::new();
        carga_csv::INPUT_HEADERS.len()
            + carga_csv::CTMOVI32_METADATA_HEADERS.len()
            + carga_csv::CTMOVI40_METADATA_HEADERS.len()
            + detail_metadata_headers.len()
    ];
    output[0] = voucher.subjournal.clone();
    output[1] = voucher.number.clone();
    output[2] = voucher.date.clone();
    output[3] = voucher.currency.clone();
    output[4] = voucher.description.clone();
    output[5] = String::new();
    output[6] = "M".to_owned();
    output[7] = "N".to_owned();
    output[9] = field(row, columns, "DCUENTA")?.to_owned();
    output[10] = field(row, columns, "DCODANE")?.to_owned();
    output[11] = field(row, columns, "DCENCOS")?.to_owned();
    output[12] = field(row, columns, "DDH")?.to_owned();
    output[13] = original_amount.to_owned();
    output[14] = us_amount.to_owned();
    output[15] = mn_amount.to_owned();
    output[16] = field(row, columns, "DTIPDOC")?.to_owned();
    output[17] = field(row, columns, "DNUMDOC")?.to_owned();
    output[18] = document_date;
    output[19] = due_date;
    output[20] = field(row, columns, "DAREA")?.to_owned();
    output[21] = field(row, columns, "DXGLOSA")?.to_owned();
    output[22] = field(row, columns, "DCODANE2")?.to_owned();
    output[23] = field(row, columns, "DMEDPAG")?.to_owned();
    output[24] = field(row, columns, "DTIPDOR")?.to_owned();
    output[25] = field(row, columns, "DNUMDOR")?.to_owned();
    output[26] = reference_date;
    output[28] = field(row, columns, "DBIMREF")?.to_owned();
    output[29] = field(row, columns, "DIGVREF")?.to_owned();

    for (index, value) in voucher.legacy_metadata.iter().enumerate() {
        output[carga_csv::INPUT_HEADERS.len() + index] = value.clone();
    }
    let metadata_start =
        carga_csv::INPUT_HEADERS.len() + carga_csv::CTMOVI32_METADATA_HEADERS.len();
    output[metadata_start] = voucher.source_conversion_type.clone();
    output[metadata_start + 1] = voucher.source_conversion_rate.clone();
    output[metadata_start + 2] = voucher.source_conversion_flag.clone();
    output[metadata_start + 3] = voucher.source_conversion_date.clone();
    output[metadata_start + 4] = voucher.source_total.clone();
    let detail_metadata_start = metadata_start + carga_csv::CTMOVI40_METADATA_HEADERS.len();
    output[detail_metadata_start] = field(row, columns, "DCODMON")?.to_owned();
    for (index, name) in PRESERVED_DETAIL_FIELDS.iter().enumerate() {
        output[detail_metadata_start + index + 1] = field_value(row, columns, name)?.to_owned();
    }
    if let Some(index) = detail_metadata_headers
        .iter()
        .position(|header| *header == "te_amount")
    {
        output[detail_metadata_start + index] = te_amount.unwrap_or_default();
    }
    if let Some(index) = detail_metadata_headers
        .iter()
        .position(|header| *header == "te_currency")
    {
        output[detail_metadata_start + index] = te_currency.unwrap_or_default().to_owned();
    }
    if let Some(index) = detail_metadata_headers
        .iter()
        .position(|header| *header == "dfeccom2")
    {
        output[detail_metadata_start + index] = document_commit_date;
    }
    for (metadata_header, source_header) in [
        ("legacy_dfecdoc2", "DFECDOC2"),
        ("legacy_dfecven2", "DFECVEN2"),
    ] {
        if let Some(index) = detail_metadata_headers
            .iter()
            .position(|header| *header == metadata_header)
        {
            output[detail_metadata_start + index] = columns
                .get(source_header)
                .and_then(|column| row.get(*column))
                .unwrap_or_default()
                .trim()
                .to_owned();
        }
    }
    writer.write_record(output)?;
    Ok(())
}

fn load_year_map(path: &Path) -> Result<HashMap<String, u16>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().trim(csv::Trim::All).from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.len() != 2
        || headers.get(0).unwrap_or_default() != "year_suffix"
        || headers.get(1).unwrap_or_default() != "year"
    {
        return Err("year map columns must be year_suffix,year in that order".into());
    }
    let mut years = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        if record.len() != 2 {
            return Err(format!("year map row {}: expected two columns", index + 2).into());
        }
        let suffix = record.get(0).unwrap_or_default();
        let year_text = record.get(1).unwrap_or_default();
        if suffix.len() != 2 || !suffix.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("year map row {}: suffix must be two digits", index + 2).into());
        }
        if year_text.len() != 4 || !year_text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(format!("year map row {}: year must be four digits", index + 2).into());
        }
        let year = year_text.parse::<u16>()?;
        if year == 0 || year % 100 != suffix.parse::<u16>()? {
            return Err(format!(
                "year map row {}: suffix must match the final two year digits",
                index + 2
            )
            .into());
        }
        if years.insert(suffix.to_owned(), year).is_some() {
            return Err(format!("year map row {}: duplicate year suffix", index + 2).into());
        }
    }
    if years.is_empty() {
        return Err("year map has no year rows".into());
    }
    Ok(years)
}

fn read_csv(
    path: &Path,
    expected_fields: &[&str],
    optional_fields: &[&str],
    label: &str,
) -> Result<(HashMap<String, usize>, Vec<StringRecord>), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().trim(csv::Trim::All).from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.len() < expected_fields.len()
        || headers.len() > expected_fields.len() + optional_fields.len()
    {
        return Err(format!(
            "{label} CSV must contain {} required columns and at most {} optional columns",
            expected_fields.len(),
            optional_fields.len()
        )
        .into());
    }
    let supported = expected_fields
        .iter()
        .chain(optional_fields)
        .map(|field| field.to_ascii_uppercase())
        .collect::<Vec<_>>();
    let mut columns = HashMap::new();
    for (index, header) in headers.iter().enumerate() {
        let header = header.trim().to_ascii_uppercase();
        if header.is_empty() || columns.insert(header.clone(), index).is_some() {
            return Err(format!("{label} CSV has an empty or duplicate column name").into());
        }
        if !supported.contains(&header) {
            return Err(format!("{label} CSV has unsupported column {header}").into());
        }
    }
    for field in expected_fields {
        if !columns.contains_key(*field) {
            return Err(format!("{label} CSV is missing required column {field}").into());
        }
    }
    let records = reader
        .records()
        .enumerate()
        .map(|(index, result)| {
            let record = result?;
            if record.len() != headers.len() {
                return Err(
                    format!("{label} row {} has the wrong number of columns", index + 2).into(),
                );
            }
            Ok(record)
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    Ok((columns, records))
}

fn field<'a>(
    row: &'a StringRecord,
    columns: &HashMap<String, usize>,
    name: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let value = field_value(row, columns, name)?;
    if is_null(value) { Ok("") } else { Ok(value) }
}

fn field_value<'a>(
    row: &'a StringRecord,
    columns: &HashMap<String, usize>,
    name: &str,
) -> Result<&'a str, Box<dyn Error>> {
    let index = columns
        .get(name)
        .ok_or_else(|| format!("missing source field {name}"))?;
    Ok(row.get(*index).unwrap_or_default().trim())
}

fn is_null(value: &str) -> bool {
    value.is_empty() || value == "\\N"
}

fn nonnegative_amount(
    value: &str,
    row: usize,
    name: &str,
    optional: bool,
) -> Result<(), Box<dyn Error>> {
    if is_null(value) {
        if optional {
            return Ok(());
        }
        return Err(format!("row {row}: {name} is required").into());
    }
    let amount = cents(value).map_err(|error| format!("row {row}: invalid {name}: {error}"))?;
    if amount < 0 {
        return Err(format!("row {row}: {name} cannot be negative").into());
    }
    Ok(())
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
    year_map: &HashMap<String, u16>,
    row: usize,
    field_name: &str,
    optional: bool,
) -> Result<String, Box<dyn Error>> {
    if is_null(value) || value == "000000" {
        if optional {
            return Ok(String::new());
        }
        return Err(format!("row {row}: {field_name} is required").into());
    }
    if value.len() != 6 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("row {row}: {field_name} must use DDMMYY format").into());
    }
    let suffix = &value[4..6];
    let year = year_map
        .get(suffix)
        .ok_or_else(|| format!("row {row}: year suffix {suffix} is missing from the year map"))?;
    let month = &value[2..4];
    let day = &value[0..2];
    let date = format!("{year:04}-{month}-{day}");
    if !comprobantes::valid_date(&date) {
        return Err(format!("row {row}: invalid {field_name} date").into());
    }
    Ok(date)
}
