use crate::vouchers::{column, deleted};
use csv::StringRecord;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    ffi::OsString,
    fs,
    io::Write,
    path::Path,
};

const USAGE: &str =
    "contable cttri01 cttri06 YYYYMM CASILLA CTVENT.csv CTDOCF.csv|- CTCOMP.csv|- CTTABL.csv|-";
const OUTPUT_FIELDS: [&str; 10] = [
    "PERIODO",
    "CASILLA",
    "FILA",
    "VT_SUBDIA",
    "VT_COMPRO",
    "VT_FECCOM",
    "VT_TIPDOC",
    "VT_NUMDOC",
    "VT_FECDOC",
    "IMPORTE",
];

struct CsvTable {
    name: &'static str,
    headers: StringRecord,
    rows: Vec<StringRecord>,
    deleted: Option<usize>,
}

impl CsvTable {
    fn read(path: &Path, name: &'static str) -> Result<Self, Box<dyn Error>> {
        let bytes = fs::read(path)?;
        let mut reader = csv::Reader::from_reader(bytes.as_slice());
        let headers = reader.headers()?.clone();
        let mut seen = HashSet::new();
        if headers
            .iter()
            .any(|header| header.is_empty() || !seen.insert(header))
        {
            return Err(format!("{name} CSV has empty or duplicate columns").into());
        }
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        for (index, row) in rows.iter().enumerate() {
            if row.len() != headers.len() {
                return Err(
                    format!("{name} row {} has the wrong number of columns", index + 2).into(),
                );
            }
            if let Some(column) = deleted_column {
                deleted(&row[column])?;
            }
        }
        Ok(Self {
            name,
            headers,
            rows,
            deleted: deleted_column,
        })
    }

    fn field(&self, name: &str) -> Result<usize, Box<dyn Error>> {
        column(&self.headers, name)
    }

    fn is_active(&self, row: &StringRecord) -> Result<bool, Box<dyn Error>> {
        self.deleted.map_or(Ok(true), |index| {
            deleted(&row[index]).map(|deleted| !deleted)
        })
    }
}

#[derive(Clone)]
struct Detail {
    subjournal: String,
    voucher: String,
    journal_date: String,
    document_type: String,
    document_number: String,
    document_date: String,
    amount: f64,
}

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("cttri06") if args.len() == 9 => emitir(
            &text(3),
            &text(4),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

pub fn emitir(
    period: &str,
    casilla: &str,
    sales_path: &Path,
    references_path: &Path,
    purchases_path: &Path,
    tables_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    if !matches!(
        casilla,
        "100"
            | "102"
            | "105"
            | "106"
            | "107"
            | "110"
            | "113"
            | "114"
            | "116"
            | "119"
            | "120"
            | "122"
    ) {
        return Err(format!("unsupported CTTRI06 casilla {casilla}").into());
    }

    let (details, total) = match casilla {
        "100" | "102" => sales_with_reference_dates(
            casilla,
            period,
            &CsvTable::read(sales_path, "CTVENT")?,
            optional_table(references_path, "CTDOCF")?.as_ref(),
        )?,
        "105" | "106" => {
            sales_non_affected_or_export(casilla, &CsvTable::read(sales_path, "CTVENT")?)?
        }
        "107" | "110" | "113" | "114" | "116" | "119" | "120" | "122" => {
            let purchases = CsvTable::read(purchases_path, "CTCOMP")?;
            let tables = CsvTable::read(tables_path, "CTTABL")?;
            purchases_by_subjournal(casilla, &purchases, &tables)?
        }
        _ => unreachable!(),
    };

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    for row in details {
        writer.write_record([
            period.to_owned(),
            casilla.to_owned(),
            "DETALLE".to_owned(),
            row.subjournal,
            row.voucher,
            row.journal_date,
            row.document_type,
            row.document_number,
            row.document_date,
            format!("{:.2}", row.amount),
        ])?;
    }
    writer.write_record([
        period.to_owned(),
        casilla.to_owned(),
        "TOTAL".to_owned(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        String::new(),
        format!("{:.0}", total.round_ties_even()),
    ])?;
    writer.flush()?;
    Ok(())
}

fn sales_with_reference_dates(
    casilla: &str,
    period: &str,
    sales: &CsvTable,
    references: Option<&CsvTable>,
) -> Result<(Vec<Detail>, f64), Box<dyn Error>> {
    let fields = SalesFields::new(sales)?;
    let target = period_number(period)?;
    let references = ReferenceDates::from_table(references)?;
    let mut details = Vec::new();
    let mut seen = HashSet::new();
    let mut base_sum = 0.0;
    let mut base_has_rows = false;
    let mut reference_sum = 0.0;
    let mut reference_has_rows = false;

    for (index, row) in sales.rows.iter().enumerate() {
        if !sales.is_active(row)? {
            continue;
        }
        let kind = row[fields.document_type].trim();
        let amount = amount(row, fields.affected, sales.name, index + 2, "VT_MNAFEC")?;
        let reference_dates = references.get(&row[fields.subjournal], &row[fields.voucher]);

        if casilla == "100" {
            if !matches!(kind, "NC" | "NA") && amount > 0.0 {
                base_sum += amount;
                base_has_rows = true;
                push_unique(&mut details, &mut seen, sales.detail(row, &fields, amount));
            }
            if matches!(kind, "NC" | "NA") && amount != 0.0 {
                for reference_date in reference_dates.iter().flatten() {
                    if *reference_date == target {
                        reference_sum += amount;
                        reference_has_rows = true;
                        push_unique(&mut details, &mut seen, sales.detail(row, &fields, amount));
                    }
                }
            }
        } else if matches!(kind, "NC" | "NA") && amount != 0.0 {
            for reference_date in reference_dates.iter().flatten() {
                if *reference_date < target {
                    details.push(sales.detail(row, &fields, amount));
                    reference_sum += amount;
                    reference_has_rows = true;
                }
            }
        }
    }

    let total = if casilla == "100" {
        union_sum([
            base_has_rows.then_some(base_sum),
            reference_has_rows.then_some(reference_sum),
        ])
    } else if reference_has_rows {
        reference_sum
    } else {
        0.0
    };
    Ok((details, total))
}

fn sales_non_affected_or_export(
    casilla: &str,
    sales: &CsvTable,
) -> Result<(Vec<Detail>, f64), Box<dyn Error>> {
    let fields = SalesFields::new(sales)?;
    let mut details = Vec::new();
    let mut total = 0.0;
    for (index, row) in sales.rows.iter().enumerate() {
        if !sales.is_active(row)? {
            continue;
        }
        let export_amount = amount(row, fields.export, sales.name, index + 2, "VT_MNEXPO")?;
        let non_affected = amount(row, fields.non_affected, sales.name, index + 2, "VT_MNINAF")?;
        let amount = if casilla == "106" {
            if export_amount == 0.0 {
                if row[fields.column_type].trim() == "E" {
                    non_affected
                } else {
                    0.0
                }
            } else {
                export_amount
            }
        } else if export_amount == 0.0 && row[fields.column_type].trim() == "E" {
            0.0
        } else {
            non_affected
        };
        if amount != 0.0 {
            details.push(sales.detail(row, &fields, amount));
            total += amount;
        }
    }
    Ok((details, total))
}

fn purchases_by_subjournal(
    casilla: &str,
    purchases: &CsvTable,
    tables: &CsvTable,
) -> Result<(Vec<Detail>, f64), Box<dyn Error>> {
    let fields = SalesFields::new(purchases)?;
    let selected_column = match casilla {
        "107" | "114" => Some("1"),
        "110" | "116" => Some("2"),
        "113" | "119" => Some("3"),
        _ => None,
    };
    let include_selected = matches!(casilla, "114" | "116" | "119" | "122");
    let amount_field = if matches!(casilla, "120" | "122") {
        fields.non_affected
    } else {
        fields.affected
    };
    let amount_name = if amount_field == fields.non_affected {
        "VT_MNINAF"
    } else {
        "VT_MNAFEC"
    };
    let eligible_subjournals = eligible_purchase_subjournals(tables)?;
    let mut details = Vec::new();
    let mut total = 0.0;
    for (index, row) in purchases.rows.iter().enumerate() {
        if !purchases.is_active(row)? {
            continue;
        }
        let subjournal = row[fields.subjournal].trim_end();
        if eligible_subjournals.contains(subjournal) != include_selected {
            continue;
        }
        if let Some(column) = selected_column
            && row[fields.column_type].trim() != column
        {
            continue;
        }
        if amount_field == fields.affected {
            let igv = amount(row, fields.igv, purchases.name, index + 2, "VT_MNIGV")?;
            if igv == 0.0 {
                continue;
            }
        }
        let value = amount(row, amount_field, purchases.name, index + 2, amount_name)?;
        if value == 0.0 {
            continue;
        }
        details.push(purchases.detail(row, &fields, value));
        total += value;
    }
    Ok((details, total))
}

fn eligible_purchase_subjournals(tables: &CsvTable) -> Result<HashSet<String>, Box<dyn Error>> {
    let table_code = tables.field("TCOD")?;
    let key = tables.field("TCLAVE")?;
    let description = tables.field("TDESCRI")?;
    let mut result = HashSet::new();
    for row in &tables.rows {
        if !tables.is_active(row)?
            || row[table_code].trim() != "53"
            || !row[key].starts_with("SUB")
            || chars(&row[description], 14, 1) != "E"
        {
            continue;
        }
        result.insert(chars(&row[description], 0, 4).trim_end().to_owned());
    }
    Ok(result)
}

fn optional_table(path: &Path, name: &'static str) -> Result<Option<CsvTable>, Box<dyn Error>> {
    if path == Path::new("-") {
        Ok(None)
    } else {
        CsvTable::read(path, name).map(Some)
    }
}

struct SalesFields {
    subjournal: usize,
    voucher: usize,
    journal_date: usize,
    document_type: usize,
    serial: usize,
    number: usize,
    document_date: usize,
    affected: usize,
    non_affected: usize,
    export: usize,
    column_type: usize,
    igv: usize,
}

impl SalesFields {
    fn new(table: &CsvTable) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            subjournal: table.field("VT_SUBDIA")?,
            voucher: table.field("VT_COMPRO")?,
            journal_date: table.field("VT_FECCOM")?,
            document_type: table.field("VT_TIPDOC")?,
            serial: table.field("VT_SERDOC")?,
            number: table.field("VT_NUMDOC")?,
            document_date: table.field("VT_FECDOC")?,
            affected: table.field("VT_MNAFEC")?,
            non_affected: table.field("VT_MNINAF")?,
            export: table.field("VT_MNEXPO")?,
            column_type: table.field("VT_COLUM")?,
            igv: table.field("VT_MNIGV")?,
        })
    }
}

impl CsvTable {
    fn detail(&self, row: &StringRecord, fields: &SalesFields, amount: f64) -> Detail {
        Detail {
            subjournal: row[fields.subjournal].to_owned(),
            voucher: row[fields.voucher].to_owned(),
            journal_date: row[fields.journal_date].to_owned(),
            document_type: row[fields.document_type].to_owned(),
            document_number: format!("{}-{}", &row[fields.serial], &row[fields.number]),
            document_date: row[fields.document_date].to_owned(),
            amount,
        }
    }
}

struct ReferenceDates {
    by_voucher: HashMap<(String, String), Vec<Option<u16>>>,
}

impl ReferenceDates {
    fn from_table(table: Option<&CsvTable>) -> Result<Self, Box<dyn Error>> {
        let Some(table) = table else {
            return Ok(Self {
                by_voucher: HashMap::new(),
            });
        };
        let subjournal = table.field("DF_CSUBDIA")?;
        let voucher = table.field("DF_CCOMPRO")?;
        let date = table.field("DF_DFECDOC")?;
        let mut by_voucher = HashMap::<(String, String), Vec<Option<u16>>>::new();
        for (index, row) in table.rows.iter().enumerate() {
            if !table.is_active(row)? {
                continue;
            }
            let date_value = row[date].trim();
            let period = if date_value.is_empty() {
                None
            } else {
                Some(date_period(date_value).ok_or_else(|| {
                    format!(
                        "CTDOCF row {} field DF_DFECDOC is not a valid date",
                        index + 2
                    )
                })?)
            };
            by_voucher
                .entry((
                    row[subjournal].trim().to_owned(),
                    row[voucher].trim().to_owned(),
                ))
                .or_default()
                .push(period);
        }
        Ok(Self { by_voucher })
    }

    fn get(&self, subjournal: &str, voucher: &str) -> &[Option<u16>] {
        self.by_voucher
            .get(&(subjournal.trim().to_owned(), voucher.trim().to_owned()))
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

fn push_unique(details: &mut Vec<Detail>, seen: &mut HashSet<String>, row: Detail) {
    let key = format!(
        "{}\0{}\0{}\0{}\0{}\0{}\0{:016x}",
        row.subjournal,
        row.voucher,
        row.journal_date,
        row.document_type,
        row.document_number,
        row.document_date,
        row.amount.to_bits()
    );
    if seen.insert(key) {
        details.push(row);
    }
}

fn union_sum(values: [Option<f64>; 2]) -> f64 {
    let mut unique: Vec<Option<f64>> = Vec::new();
    for value in values {
        if unique.iter().any(|existing| match (existing, value) {
            (None, None) => true,
            (Some(left), Some(right)) => left == &right,
            _ => false,
        }) {
            continue;
        }
        unique.push(value);
    }
    unique.into_iter().flatten().sum()
}

fn amount(
    row: &StringRecord,
    column: usize,
    table: &str,
    row_number: usize,
    field: &str,
) -> Result<f64, Box<dyn Error>> {
    let value = row[column].trim();
    if value.is_empty() {
        return Ok(0.0);
    }
    let amount = value.parse::<f64>().map_err(|error| {
        format!("{table} row {row_number} field {field} is not numeric: {error}")
    })?;
    if !amount.is_finite() {
        return Err(format!("{table} row {row_number} field {field} is not finite").into());
    }
    Ok(amount)
}

fn period_number(period: &str) -> Result<u16, Box<dyn Error>> {
    let year = period[..4].parse::<u16>()?;
    let month = period[4..].parse::<u16>()?;
    Ok((year % 100) * 100 + month)
}

fn date_period(value: &str) -> Option<u16> {
    let bytes = value.as_bytes();
    let (year, month) = if bytes.len() >= 10
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        (
            value.get(..4)?.parse::<u16>().ok()?,
            value.get(5..7)?.parse::<u16>().ok()?,
        )
    } else if bytes.len() >= 6 && bytes[..6].iter().all(u8::is_ascii_digit) {
        (
            value.get(..4)?.parse::<u16>().ok()?,
            value.get(4..6)?.parse::<u16>().ok()?,
        )
    } else {
        return None;
    };
    (year > 0 && (1..=12).contains(&month)).then_some((year % 100) * 100 + month)
}

fn chars(value: &str, start: usize, length: usize) -> String {
    value.chars().skip(start).take(length).collect()
}
