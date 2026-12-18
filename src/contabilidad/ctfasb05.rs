use super::asientos_fasb52::CANDIDATE_HEADERS;
use crate::contabilidad::{
    comprobantes,
    importes::{cents, money},
};
use std::{error::Error, ffi::OsString, fs, io::Write, path::Path};

const DETAIL_HEADERS: [&str; 23] = [
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "reference_annex",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "reference_currency",
    "us_balance",
    "mn_balance",
    "rate_type",
    "closing_rate",
    "adjusted_currency",
    "adjusted_balance",
    "adjustment",
    "adjustment_voucher",
    "gain_account",
    "loss_account",
    "legacy_glosa",
    "legacy_parity",
];

pub const USAGE: &str = "usage: contable ctfasb05 consultar CANDIDATES.csv ROW YYYY-MM";

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() != 6 || args.get(2).and_then(|value| value.to_str()) != Some("consultar") {
        return Err(USAGE.into());
    }
    let row_number = args[4]
        .to_str()
        .ok_or("candidate row must be a positive integer")?
        .parse::<usize>()?;
    if row_number == 0 {
        return Err("candidate row must be a positive integer".into());
    }
    consultar(
        Path::new(&args[3]),
        row_number,
        &args[5].to_string_lossy(),
        std::io::stdout().lock(),
    )
}

fn consultar(
    path: &Path,
    row_number: usize,
    month: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if month.len() != 7 || !comprobantes::valid_date(&format!("{month}-01")) {
        return Err("month must be YYYY-MM".into());
    }
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    if headers.iter().ne(CANDIDATE_HEADERS) {
        return Err(format!(
            "FASB52 candidate columns must be {}",
            CANDIDATE_HEADERS.join(",")
        )
        .into());
    }
    let mut selected = None;
    for (position, record) in reader.records().enumerate() {
        let row = record?;
        if row.len() != CANDIDATE_HEADERS.len() {
            return Err(format!(
                "candidate row {} has the wrong number of columns",
                position + 2
            )
            .into());
        }
        if position + 1 == row_number {
            selected = Some(row);
            break;
        }
    }
    let row = selected.ok_or_else(|| format!("candidate row {row_number} not found"))?;
    let reference_currency = row[index("reference_currency")?].as_ref();
    let (adjusted_currency, voucher_suffix, us_balance, mn_balance) = match reference_currency {
        "MN" => (
            "US",
            "0001",
            cents(&row[index("current_balance")?])?,
            cents(&row[index("reference_balance")?])?,
        ),
        "US" => (
            "MN",
            "0002",
            cents(&row[index("reference_balance")?])?,
            cents(&row[index("current_balance")?])?,
        ),
        _ => return Err("candidate reference_currency must be MN or US".into()),
    };
    let voucher = format!("{}{}", &month[5..7], voucher_suffix);
    let detail = [
        &row[index("account")?],
        &row[index("account_name")?],
        &row[index("balance_level")?],
        &row[index("annex_type")?],
        &row[index("annex")?],
        &row[index("reference_annex")?],
        &row[index("document_type")?],
        &row[index("document_number")?],
        &row[index("document_date")?],
        &row[index("due_date")?],
        reference_currency,
        &money(us_balance),
        &money(mn_balance),
        &row[index("rate_type")?],
        &row[index("closing_rate")?],
        adjusted_currency,
        &row[index("target_balance")?],
        &row[index("adjustment")?],
        &voucher,
        &row[index("gain_account")?],
        &row[index("loss_account")?],
        "",
        "partial",
    ];
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DETAIL_HEADERS)?;
    writer.write_record(detail)?;
    writer.flush()?;
    Ok(())
}

fn index(name: &str) -> Result<usize, Box<dyn Error>> {
    CANDIDATE_HEADERS
        .iter()
        .position(|header| *header == name)
        .ok_or_else(|| format!("missing FASB52 candidate column {name}").into())
}
