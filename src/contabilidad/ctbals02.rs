use crate::contabilidad::importes::{cents, money};
use std::{
    collections::HashSet, error::Error, ffi::OsString, fs::OpenOptions, io::Write, path::Path,
};

pub(crate) const HEADERS: [&str; 16] = [
    "sunat_account",
    "sunat_name",
    "indicator",
    "currency",
    "opening_debit",
    "opening_credit",
    "movement_debit",
    "movement_credit",
    "transfer_debit",
    "transfer_credit",
    "rei_debit",
    "rei_credit",
    "additions",
    "deductions",
    "adjustment_debit",
    "adjustment_credit",
];

const LEGACY_HEADERS: [&str; 14] = [
    "sunat_account",
    "sunat_name",
    "indicator",
    "currency",
    "opening_debit",
    "opening_credit",
    "movement_debit",
    "movement_credit",
    "transfer_debit",
    "transfer_credit",
    "rei_debit",
    "rei_credit",
    "additions",
    "deductions",
];

const AMOUNT_FIELDS: [&str; 12] = [
    "opening_debit",
    "opening_credit",
    "movement_debit",
    "movement_credit",
    "transfer_debit",
    "transfer_credit",
    "rei_debit",
    "rei_credit",
    "additions",
    "deductions",
    "adjustment_debit",
    "adjustment_credit",
];

const USAGE: &str = "usage: contable ctbals02 listar FILE | consultar FILE ACCOUNT MN|US | buscar FILE TEXT | modificar FILE ACCOUNT MN|US FIELD AMOUNT | eliminar FILE ACCOUNT MN|US | pdt FILE MN PDT_CODE RUC YEAR OUTPUT_DIR";

#[derive(Clone)]
struct Entry {
    account: String,
    name: String,
    indicator: String,
    currency: String,
    amounts: [Option<i128>; 12],
}

pub fn run(args: &[OsString], out: impl Write) -> Result<(), Box<dyn Error>> {
    let command = args.first().ok_or(USAGE)?.to_str().ok_or(USAGE)?;
    match command {
        "listar" if args.len() == 2 => listar(Path::new(&args[1]), out),
        "consultar" if args.len() == 4 => consultar(
            Path::new(&args[1]),
            &args[2].to_string_lossy(),
            &args[3].to_string_lossy(),
            out,
        ),
        "buscar" if args.len() == 3 => buscar(Path::new(&args[1]), &args[2].to_string_lossy(), out),
        "modificar" if args.len() == 6 => modificar(
            Path::new(&args[1]),
            &args[2].to_string_lossy(),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            out,
        ),
        "eliminar" if args.len() == 4 => eliminar(
            Path::new(&args[1]),
            &args[2].to_string_lossy(),
            &args[3].to_string_lossy(),
            out,
        ),
        "pdt" if args.len() == 7 => exportar_pdt(
            Path::new(&args[1]),
            &args[2].to_string_lossy(),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            out,
        ),
        _ => Err(USAGE.into()),
    }
}

fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_entries(&read(path)?, out)
}

fn consultar(
    path: &Path,
    account: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let entries = read(path)?;
    let entry = entries
        .iter()
        .find(|entry| entry.account == account && entry.currency == currency)
        .ok_or_else(|| format!("SUNAT account {account} in {currency} was not found"))?;
    write_entries(std::slice::from_ref(entry), out)
}

fn buscar(path: &Path, query: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    if query.trim().is_empty() {
        return Err("search text cannot be empty".into());
    }
    let query = query.to_lowercase();
    let entries = read(path)?;
    let matches = entries
        .iter()
        .filter(|entry| {
            entry.account.to_lowercase().contains(&query)
                || entry.name.to_lowercase().contains(&query)
        })
        .cloned()
        .collect::<Vec<_>>();
    write_entries(&matches, out)
}

fn modificar(
    path: &Path,
    account: &str,
    currency: &str,
    field: &str,
    value: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let field_index = AMOUNT_FIELDS
        .iter()
        .position(|candidate| *candidate == field)
        .ok_or_else(|| format!("unknown amount field {field}"))?;
    let mut entries = read(path)?;
    let entry = entries
        .iter_mut()
        .find(|entry| entry.account == account && entry.currency == currency)
        .ok_or_else(|| format!("SUNAT account {account} in {currency} was not found"))?;
    if !field_allowed(&entry.indicator, field) {
        return Err(format!("{field} is not available for indicator {}", entry.indicator).into());
    }
    entry.amounts[field_index] = parse_amount(value)?;
    validate_entry(entry)?;
    write_entries(&entries, out)
}

fn eliminar(
    path: &Path,
    account: &str,
    currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut entries = read(path)?;
    let index = entries
        .iter()
        .position(|entry| entry.account == account && entry.currency == currency)
        .ok_or_else(|| format!("SUNAT account {account} in {currency} was not found"))?;
    entries.remove(index);
    write_entries(&entries, out)
}

fn exportar_pdt(
    input: &Path,
    currency: &str,
    pdt_code: &str,
    ruc: &str,
    year: &str,
    output_dir: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if currency != "MN" {
        return Err("PDT output requires MN rows; currency conversion is not implemented".into());
    }
    validate_digits(pdt_code, 4, "PDT code")?;
    validate_digits(ruc, 11, "RUC")?;
    validate_digits(year, 4, "year")?;

    let entries = read(input)?;
    let text = pdt_text(&entries, currency)?;
    let name = format!("{pdt_code}{ruc}{year}.txt");
    let path = output_dir.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    file.write_all(text.as_bytes())?;
    writeln!(out, "{}", path.display())?;
    Ok(())
}

fn pdt_text(entries: &[Entry], currency: &str) -> Result<String, Box<dyn Error>> {
    let selected = entries
        .iter()
        .filter(|entry| entry.currency == currency)
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(format!("workpaper has no {currency} rows").into());
    }

    let mut output = String::new();
    for entry in selected {
        if entry.account == "89" {
            continue;
        }
        if nonzero(entry.amounts[10]) || nonzero(entry.amounts[11]) {
            return Err(format!(
                "account {} has NIIF adjustment amounts that the PDT import schema cannot represent",
                entry.account
            )
            .into());
        }

        let mut fields = vec![entry.account.clone()];
        match entry.indicator.as_str() {
            "1" => {
                fields.extend((0..6).map(|_| String::new()));
                fields.push(pdt_integer(entry, 6)?);
                fields.push(pdt_integer(entry, 7)?);
            }
            "2" => {
                fields.push(pdt_integer_sum(entry, 0, 2)?);
                fields.push(pdt_integer_sum(entry, 1, 3)?);
                fields.push(pdt_integer(entry, 4)?);
                fields.push(pdt_integer(entry, 5)?);
                fields.extend((0..4).map(|_| String::new()));
            }
            "3" => {
                fields.push(pdt_integer(entry, 2)?);
                fields.push(pdt_integer(entry, 3)?);
                fields.push(pdt_integer(entry, 4)?);
                fields.push(pdt_integer(entry, 5)?);
                fields.push(pdt_integer(entry, 8)?);
                fields.push(pdt_integer(entry, 9)?);
                fields.extend((0..2).map(|_| String::new()));
            }
            _ => return Err(format!("invalid indicator for account {}", entry.account).into()),
        }
        if fields.len() != 9 {
            return Err("PDT row does not contain nine fields".into());
        }
        if fields
            .iter()
            .skip(1)
            .all(|value| value.is_empty() || value == "0")
        {
            continue;
        }
        for field in fields {
            output.push_str(&field);
            output.push('|');
        }
        output.push('\n');
    }
    if output.is_empty() {
        return Err("workpaper has no exportable MN accounts".into());
    }
    Ok(output)
}

fn pdt_integer(entry: &Entry, index: usize) -> Result<String, Box<dyn Error>> {
    let cents = entry.amounts[index].unwrap_or_default();
    pdt_whole(cents, &entry.account)
}

fn pdt_integer_sum(entry: &Entry, left: usize, right: usize) -> Result<String, Box<dyn Error>> {
    let cents = entry.amounts[left]
        .unwrap_or_default()
        .checked_add(entry.amounts[right].unwrap_or_default())
        .ok_or_else(|| format!("PDT amount overflow for account {}", entry.account))?;
    pdt_whole(cents, &entry.account)
}

fn pdt_whole(cents: i128, account: &str) -> Result<String, Box<dyn Error>> {
    if cents % 100 != 0 {
        return Err(format!(
            "account {account} has centavos; PDT amounts are whole numbers and no rounding rule is verified"
        )
        .into());
    }
    let value = cents / 100;
    if value.to_string().len() > 12 {
        return Err(format!("PDT amount exceeds 12 digits for account {account}").into());
    }
    Ok(value.to_string())
}

fn nonzero(value: Option<i128>) -> bool {
    value.is_some_and(|amount| amount != 0)
}

fn validate_digits(value: &str, length: usize, name: &str) -> Result<(), Box<dyn Error>> {
    if value.len() != length || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("{name} must contain {length} digits").into());
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_path(path)?;
    let headers = reader.headers()?.clone();
    let amount_count = if headers.iter().eq(HEADERS) {
        AMOUNT_FIELDS.len()
    } else if headers.iter().eq(LEGACY_HEADERS) {
        LEGACY_HEADERS.len() - 4
    } else {
        return Err(format!("workpaper columns must be {}", HEADERS.join(",")).into());
    };

    let mut entries = Vec::new();
    let mut keys = HashSet::new();
    for (index, record) in reader.records().enumerate() {
        let record = record?;
        let row_number = index + 2;
        if record.len() != headers.len() {
            return Err(format!("row {row_number}: wrong number of fields").into());
        }
        let mut amounts = [None; 12];
        for amount_index in 0..amount_count {
            amounts[amount_index] = parse_amount(&record[4 + amount_index])
                .map_err(|error| format!("row {row_number}: {}", error))?;
        }
        let entry = Entry {
            account: record[0].to_owned(),
            name: record[1].to_owned(),
            indicator: record[2].to_owned(),
            currency: record[3].to_owned(),
            amounts,
        };
        validate_entry(&entry).map_err(|error| format!("row {row_number}: {error}"))?;
        if !keys.insert((entry.account.clone(), entry.currency.clone())) {
            return Err(format!(
                "row {row_number}: duplicate account {} in {}",
                entry.account, entry.currency
            )
            .into());
        }
        entries.push(entry);
    }
    Ok(entries)
}

fn parse_amount(value: &str) -> Result<Option<i128>, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(None);
    }
    let parsed = cents(value).map_err(|error| format!("invalid amount {value}: {error}"))?;
    if parsed < 0 {
        return Err("amounts cannot be negative".into());
    }
    Ok(Some(parsed))
}

fn validate_entry(entry: &Entry) -> Result<(), Box<dyn Error>> {
    if !(2..=4).contains(&entry.account.len())
        || !entry.account.bytes().all(|byte| byte.is_ascii_digit())
        || entry.name.trim().is_empty()
    {
        return Err("SUNAT account code must contain two to four digits and have a name".into());
    }
    if !matches!(entry.indicator.as_str(), "1" | "2" | "3") {
        return Err(format!("invalid indicator for account {}", entry.account).into());
    }
    if !matches!(entry.currency.as_str(), "MN" | "US") {
        return Err(format!("invalid currency for account {}", entry.account).into());
    }
    for (index, value) in entry.amounts.iter().enumerate() {
        if value.is_some_and(|amount| amount < 0) {
            return Err(format!("{} cannot be negative", AMOUNT_FIELDS[index]).into());
        }
        if value.is_some_and(|amount| amount != 0)
            && !field_allowed(&entry.indicator, AMOUNT_FIELDS[index])
        {
            return Err(format!(
                "{} is not available for indicator {}",
                AMOUNT_FIELDS[index], entry.indicator
            )
            .into());
        }
    }
    Ok(())
}

fn field_allowed(indicator: &str, field: &str) -> bool {
    if matches!(field, "adjustment_debit" | "adjustment_credit") {
        return true;
    }
    match indicator {
        "1" => matches!(field, "rei_debit" | "rei_credit"),
        "2" => matches!(
            field,
            "opening_debit"
                | "opening_credit"
                | "movement_debit"
                | "movement_credit"
                | "transfer_debit"
                | "transfer_credit"
        ),
        "3" => matches!(
            field,
            "movement_debit"
                | "movement_credit"
                | "transfer_debit"
                | "transfer_credit"
                | "additions"
                | "deductions"
        ),
        _ => false,
    }
}

fn write_entries(entries: &[Entry], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for entry in entries {
        let mut record = vec![
            entry.account.clone(),
            entry.name.clone(),
            entry.indicator.clone(),
            entry.currency.clone(),
        ];
        record.extend(
            entry
                .amounts
                .iter()
                .map(|amount| (*amount).map(money).unwrap_or_default()),
        );
        writer.write_record(record)?;
    }
    writer.flush()?;
    Ok(())
}
