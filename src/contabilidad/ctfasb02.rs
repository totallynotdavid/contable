use super::asientos_fasb52::CANDIDATE_HEADERS;
use std::{error::Error, ffi::OsString, fs, io::Write, path::Path};

const GRID_HEADERS: [&str; 9] = [
    "row",
    "account",
    "document_type",
    "document_number",
    "reference_currency",
    "us_balance",
    "mn_balance",
    "adjusted_balance",
    "difference",
];

pub const USAGE: &str = "usage: contable ctfasb02 listar CANDIDATES.csv | consultar CANDIDATES.csv ROW | eliminar CANDIDATES.csv ROW";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let command = args.get(2).and_then(|value| value.to_str()).ok_or(USAGE)?;
    match command {
        "listar" if args.len() == 4 => listar(Path::new(&args[3]), std::io::stdout().lock()),
        "consultar" if args.len() == 5 => consultar(
            Path::new(&args[3]),
            parse_row_number(&args[4])?,
            std::io::stdout().lock(),
        ),
        "eliminar" if args.len() == 5 => eliminar(
            Path::new(&args[3]),
            parse_row_number(&args[4])?,
            std::io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_candidates(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(GRID_HEADERS)?;
    let currency = index("reference_currency")?;
    let reference_balance = index("reference_balance")?;
    let current_balance = index("current_balance")?;
    let adjusted_balance = index("target_balance")?;
    let difference = index("adjustment")?;
    let account = index("account")?;
    let document_type = index("document_type")?;
    let document_number = index("document_number")?;

    for (position, row) in rows.iter().enumerate() {
        let (us_balance, mn_balance) = match row.get(currency) {
            Some("MN") => (&row[current_balance], &row[reference_balance]),
            Some("US") => (&row[reference_balance], &row[current_balance]),
            _ => {
                return Err(format!(
                    "candidate row {} has invalid reference_currency",
                    position + 2
                )
                .into());
            }
        };
        let row_number = (position + 1).to_string();
        writer.write_record([
            row_number.as_str(),
            &row[account],
            &row[document_type],
            &row[document_number],
            &row[currency],
            us_balance,
            mn_balance,
            &row[adjusted_balance],
            &row[difference],
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn consultar(path: &Path, row_number: usize, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_candidates(path)?;
    let row = rows
        .get(row_number - 1)
        .ok_or_else(|| format!("candidate row {row_number} not found"))?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CANDIDATE_HEADERS)?;
    writer.write_record(row)?;
    writer.flush()?;
    Ok(())
}

fn eliminar(path: &Path, row_number: usize, out: impl Write) -> Result<(), Box<dyn Error>> {
    let rows = read_candidates(path)?;
    if row_number > rows.len() {
        return Err(format!("candidate row {row_number} not found").into());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CANDIDATE_HEADERS)?;
    for (position, row) in rows.iter().enumerate() {
        if position + 1 != row_number {
            writer.write_record(row)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn read_candidates(path: &Path) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    if reader.headers()?.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!(
            "FASB52 candidate columns must be {}",
            CANDIDATE_HEADERS.join(",")
        )
        .into());
    }
    let currency = index("reference_currency")?;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        validate_row(&record, index + 2)?;
        if !matches!(record.get(currency), Some("MN" | "US")) {
            return Err(
                format!("candidate row {} has invalid reference_currency", index + 2).into(),
            );
        }
        rows.push(record);
    }
    Ok(rows)
}

fn validate_row(row: &csv::StringRecord, line: usize) -> Result<(), Box<dyn Error>> {
    if row.len() != CANDIDATE_HEADERS.len() {
        return Err(format!("candidate row {line} has the wrong number of columns").into());
    }
    Ok(())
}

fn index(name: &str) -> Result<usize, Box<dyn Error>> {
    CANDIDATE_HEADERS
        .iter()
        .position(|header| *header == name)
        .ok_or_else(|| format!("missing FASB52 candidate column {name}").into())
}

fn parse_row_number(value: &OsString) -> Result<usize, Box<dyn Error>> {
    let row = value
        .to_str()
        .ok_or("candidate row must be a positive integer")?
        .parse::<usize>()?;
    if row == 0 {
        return Err("candidate row must be a positive integer".into());
    }
    Ok(row)
}
