use crate::{
    contabilidad::comprobantes,
    contabilidad::importes::{cents, money},
    vouchers::column,
};
use csv::{ReaderBuilder, StringRecord, Writer};
use std::{collections::HashSet, error::Error, fs::File, io::Write, path::Path};

struct Catalogs {
    journal_document_type: Option<String>,
    igv_accounts: HashSet<String>,
}

struct VoucherHeader {
    currency: String,
    exchange_rate: String,
}

struct Amounts {
    net_mn: Option<i128>,
    net_us: Option<i128>,
    igv_mn: Option<i128>,
    igv_us: Option<i128>,
}

impl Amounts {
    fn required(value: Option<i128>, field: &str) -> Result<String, Box<dyn Error>> {
        value
            .map(money)
            .ok_or_else(|| format!("CTCOMD has no numeric values for {field}").into())
    }
}

struct CarteraColumns {
    annex: usize,
    account_code: usize,
    document_type: usize,
    document_number: usize,
}

impl CarteraColumns {
    fn new(headers: &StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            annex: column(headers, "CP_CVANEXO")?,
            account_code: column(headers, "CP_CCODIGO")?,
            document_type: column(headers, "CP_CTIPDOC")?,
            document_number: column(headers, "CP_CNUMDOC")?,
        })
    }
}

struct DetailColumns {
    subjournal: usize,
    voucher: usize,
    annex_code: usize,
    annex: usize,
    document_type: usize,
    document_number: usize,
    side: usize,
    account: usize,
    amount_mn: usize,
    amount_us: usize,
    document_date: usize,
    due_date: usize,
    description: usize,
}

impl DetailColumns {
    fn new(headers: &StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            subjournal: column(headers, "DSUBDIA")?,
            voucher: column(headers, "DCOMPRO")?,
            annex_code: column(headers, "DCODANE")?,
            annex: column(headers, "DVANEXO")?,
            document_type: column(headers, "DTIPDOC")?,
            document_number: column(headers, "DNUMDOC")?,
            side: column(headers, "DDH")?,
            account: column(headers, "DCUENTA")?,
            amount_mn: column(headers, "DMNIMPOR")?,
            amount_us: column(headers, "DUSIMPOR")?,
            document_date: column(headers, "DFECDOC2")?,
            due_date: column(headers, "DFECVEN2")?,
            description: column(headers, "DXGLOSA")?,
        })
    }
}

pub(crate) fn crear_registro(
    headers_path: &Path,
    details_path: &Path,
    general_tables_path: &Path,
    cartera_path: &Path,
    subjournal: &str,
    voucher: &str,
    sunat_document_type: &str,
    source_document_number: &str,
    user: &str,
    created_at: &str,
    output_path: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_inputs(
        subjournal,
        voucher,
        sunat_document_type,
        source_document_number,
        created_at,
    )?;
    let catalogs = read_catalogs(general_tables_path, sunat_document_type)?;
    let voucher_header = read_voucher_header(headers_path, subjournal, voucher)?;
    let (annex, payable, amounts) = read_details(
        details_path,
        &catalogs,
        subjournal,
        voucher,
        sunat_document_type,
        source_document_number,
    )?;
    let document_date =
        sql_date(&payable.document_date).ok_or("CTCOMD payable row has an invalid DFECDOC2")?;
    let due_date = sql_date(&payable.due_date).unwrap_or_default();
    let currency = voucher_header.currency.chars().take(2).collect::<String>();
    let net_mn = Amounts::required(amounts.net_mn, "credit non-IGV MN")?;
    let net_us = Amounts::required(amounts.net_us, "credit non-IGV US")?;
    let igv_mn = Amounts::required(amounts.igv_mn, "IGV MN")?;
    let igv_us = Amounts::required(amounts.igv_us, "IGV US")?;
    let row_values = [
        ("CP_CVANEXO", annex.as_str()),
        ("CP_CCODIGO", payable.annex_code.as_str()),
        ("CP_CTIPDOC", payable.document_type.as_str()),
        ("CP_CNUMDOC", payable.document_number.as_str()),
        ("CP_DFECDOC", document_date.as_str()),
        ("CP_DFECVEN", due_date.as_str()),
        ("CP_DFECCOM", document_date.as_str()),
        ("CP_CSUBDIA", subjournal),
        ("CP_CCOMPRO", voucher),
        ("CP_CDEBHAB", "H"),
        ("CP_CCODMON", currency.as_str()),
        ("CP_NTIPCAM", voucher_header.exchange_rate.as_str()),
        ("CP_NIMPOMN", net_mn.as_str()),
        ("CP_NIMPOUS", net_us.as_str()),
        ("CP_NIGVMN", igv_mn.as_str()),
        ("CP_NIGVUS", igv_us.as_str()),
        ("CP_NIMPORI", "0"),
        ("CP_NTCAMRE", "0"),
        ("CP_CCUENTA", payable.account.as_str()),
        ("CP_CDESCRI", payable.description.as_str()),
        ("CP_DFECCRE", created_at),
        ("CP_DFECMOD", ""),
        ("CP_CUSER", user),
    ];
    let (mut cartera_reader, cartera_headers, cartera_columns) = open_cartera(cartera_path)?;
    let mut new_row = vec![String::new(); cartera_headers.len()];
    for (name, value) in row_values {
        new_row[column(&cartera_headers, name)?] = value.to_owned();
    }
    let new_row = StringRecord::from(new_row);
    let identity_exists =
        cartera_reader
            .records()
            .enumerate()
            .try_fold(false, |found, (index, row)| {
                let row = row?;
                validate_row(&row, cartera_headers.len(), index + 2, "CPCARX")?;
                let matches = same(&row[cartera_columns.annex], &annex)
                    && same(&row[cartera_columns.account_code], &payable.annex_code)
                    && same(&row[cartera_columns.document_type], &payable.document_type)
                    && same(
                        &row[cartera_columns.document_number],
                        &payable.document_number,
                    )
                    && !row[cartera_columns.account_code].trim_end().is_empty();
                Ok::<_, Box<dyn Error>>(found || matches)
            })?;
    drop(cartera_reader);

    let inputs = [
        headers_path,
        details_path,
        general_tables_path,
        cartera_path,
    ];
    let mut write_output = |file: &mut File| {
        let mut reader = ReaderBuilder::new()
            .flexible(false)
            .from_path(cartera_path)?;
        let headers = reader.headers()?.clone();
        let mut writer = Writer::from_writer(file);
        writer.write_record(&headers)?;
        for (index, row) in reader.records().enumerate() {
            let row = row?;
            validate_row(&row, headers.len(), index + 2, "CPCARX")?;
            writer.write_record(row.iter())?;
        }
        if !identity_exists {
            writer.write_record(&new_row)?;
        }
        writer.flush()?;
        Ok::<_, Box<dyn Error>>(())
    };
    comprobantes::write_new_file_with(output_path, &inputs, &mut write_output)?;

    let mut writer = Writer::from_writer(&mut out);
    writer.write_record([
        "status",
        "subjournal",
        "voucher",
        "annex",
        "account_code",
        "document_type",
        "document_number",
        "output",
        "parity",
    ])?;
    writer.write_record([
        if identity_exists {
            "existing"
        } else {
            "created"
        },
        subjournal,
        voucher,
        &annex,
        &payable.annex_code,
        &payable.document_type,
        &payable.document_number,
        &output_path.display().to_string(),
        "partial",
    ])?;
    writer.flush()?;
    Ok(())
}

struct Payable {
    annex_code: String,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    account: String,
    description: String,
}

fn validate_inputs(
    subjournal: &str,
    voucher: &str,
    sunat_document_type: &str,
    source_document_number: &str,
    created_at: &str,
) -> Result<(), Box<dyn Error>> {
    if subjournal.trim().is_empty() || voucher.trim().is_empty() {
        return Err("subjournal and voucher are required".into());
    }
    if sunat_document_type.len() != 2
        || !sunat_document_type
            .bytes()
            .all(|byte| byte.is_ascii_digit())
    {
        return Err("SUNAT document type must be two digits".into());
    }
    if source_document_number.trim().is_empty() {
        return Err("source document number is required".into());
    }
    let format = time::format_description::parse_borrowed::<3>(
        "[year]-[month]-[day] [hour]:[minute]:[second]",
    )?;
    time::PrimitiveDateTime::parse(created_at, &format)?;
    Ok(())
}

fn read_catalogs(path: &Path, sunat_type: &str) -> Result<Catalogs, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let kind = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut document_types = HashSet::new();
    let mut igv_accounts = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        validate_row(&row, headers.len(), index + 2, "CTTABL")?;
        // These offsets mirror the recovered Table 06 and Table 56 SUBSTRING queries.
        match row[kind].trim() {
            "06" if char_slice(&row[description], 58, 2).trim_end() == sunat_type => {
                let internal = row[key].trim_end().to_owned();
                if !internal.is_empty() {
                    document_types.insert(internal);
                }
            }
            "56" if row[key].trim() == "IGV" => {
                let account = char_slice(&row[description], 9, 12).trim_end().to_owned();
                if !account.is_empty() {
                    igv_accounts.insert(account);
                }
            }
            _ => {}
        }
    }
    let journal_document_type = if sunat_type == "07" {
        None
    } else {
        match document_types.len() {
            0 => return Err(format!("CTTABL Table 06 has no SUNAT type {sunat_type}").into()),
            1 => document_types.into_iter().next(),
            _ => {
                return Err(
                    format!("CTTABL Table 06 maps SUNAT type {sunat_type} ambiguously").into(),
                );
            }
        }
    };
    Ok(Catalogs {
        journal_document_type,
        igv_accounts,
    })
}

fn read_voucher_header(
    path: &Path,
    subjournal: &str,
    voucher: &str,
) -> Result<VoucherHeader, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let sub = column(&headers, "CSUBDIA")?;
    let number = column(&headers, "CCOMPRO")?;
    let currency = column(&headers, "CCODMON")?;
    let rate = column(&headers, "CTIPCAM")?;
    let mut selected: Option<VoucherHeader> = None;
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        validate_row(&row, headers.len(), index + 2, "CTCOMC")?;
        if !same(&row[sub], subjournal) || !same(&row[number], voucher) {
            continue;
        }
        let current = VoucherHeader {
            currency: row[currency].to_owned(),
            exchange_rate: row[rate].to_owned(),
        };
        if let Some(previous) = &selected {
            if previous.currency != current.currency
                || previous.exchange_rate != current.exchange_rate
            {
                return Err(
                    format!("CTCOMC has conflicting rows for {subjournal}/{voucher}").into(),
                );
            }
        } else {
            selected = Some(current);
        }
    }
    let header = selected.ok_or_else(|| format!("CTCOMC has no voucher {subjournal}/{voucher}"))?;
    if header.currency.trim().is_empty() || header.exchange_rate.trim().is_empty() {
        return Err(format!(
            "CTCOMC voucher {subjournal}/{voucher} has no currency or exchange rate"
        )
        .into());
    }
    Ok(header)
}

fn read_details(
    path: &Path,
    catalogs: &Catalogs,
    subjournal: &str,
    voucher: &str,
    sunat_type: &str,
    source_document_number: &str,
) -> Result<(String, Payable, Amounts), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let columns = DetailColumns::new(&headers)?;
    let mut source_document_found = false;
    let mut annex: Option<String> = None;
    let mut eligible_detail: Option<(String, String, String)> = None;
    let mut payable: Option<Payable> = None;
    let mut net_mn = None;
    let mut net_us = None;
    let mut igv_mn = None;
    let mut igv_us = None;

    for (index, row) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = row?;
        validate_row(&row, headers.len(), row_number, "CTCOMD")?;
        if !same(&row[columns.subjournal], subjournal) || !same(&row[columns.voucher], voucher) {
            continue;
        }
        if same(&row[columns.document_number], source_document_number)
            && (sunat_type == "07"
                || catalogs
                    .journal_document_type
                    .as_deref()
                    .is_some_and(|kind| same(&row[columns.document_type], kind)))
        {
            source_document_found = true;
        }
        if !row[columns.annex].trim().is_empty()
            && !row[columns.annex_code].trim().is_empty()
            && !row[columns.document_type].trim().is_empty()
            && !row[columns.document_number].trim().is_empty()
        {
            // SQL inserts annex from this query but document identity from the 42 line.
            let current_annex = row[columns.annex].to_owned();
            let current_eligible = (
                row[columns.account].to_owned(),
                row[columns.description].to_owned(),
                current_annex.clone(),
            );
            if let Some(previous) = &eligible_detail {
                if !same(&previous.0, &current_eligible.0)
                    || previous.1.trim_end() != current_eligible.1.trim_end()
                    || !same(&previous.2, &current_eligible.2)
                {
                    return Err(format!(
                        "CTCOMD has ambiguous document details for {subjournal}/{voucher}"
                    )
                    .into());
                }
            } else {
                eligible_detail = Some(current_eligible);
            }
            if let Some(previous_annex) = &annex {
                if !same(previous_annex, &current_annex) {
                    return Err(
                        format!("CTCOMD has ambiguous annexes for {subjournal}/{voucher}").into(),
                    );
                }
            } else {
                annex = Some(current_annex);
            }
        }

        let side = &row[columns.side];
        let account = row[columns.account].trim_end();
        if catalogs.igv_accounts.contains(account) {
            add_amount(&mut igv_mn, &row[columns.amount_mn], row_number)?;
            add_amount(&mut igv_us, &row[columns.amount_us], row_number)?;
        } else if side == "H" {
            add_amount(&mut net_mn, &row[columns.amount_mn], row_number)?;
            add_amount(&mut net_us, &row[columns.amount_us], row_number)?;
        }

        if side == "H" && row[columns.account].starts_with("42") {
            if payable.is_some() {
                return Err(format!(
                    "CTCOMD has multiple credit account-42 rows for {subjournal}/{voucher}"
                )
                .into());
            }
            if row[columns.annex_code].trim().is_empty()
                || row[columns.document_type].trim().is_empty()
                || row[columns.document_number].trim().is_empty()
            {
                return Err(format!(
                    "CTCOMD account-42 row for {subjournal}/{voucher} has incomplete document fields"
                )
                .into());
            }
            payable = Some(Payable {
                annex_code: row[columns.annex_code].to_owned(),
                document_type: row[columns.document_type].to_owned(),
                document_number: row[columns.document_number].to_owned(),
                document_date: row[columns.document_date].to_owned(),
                due_date: row[columns.due_date].to_owned(),
                account: String::new(),
                description: String::new(),
            });
        }
    }
    if !source_document_found {
        return Err(format!(
            "source document {sunat_type}/{source_document_number} does not match voucher {subjournal}/{voucher}"
        )
        .into());
    }
    let annex = annex.ok_or_else(|| {
        format!("CTCOMD has no complete document reference for {subjournal}/{voucher}")
    })?;
    let (account, description, _) =
        eligible_detail.ok_or("CTCOMD has no complete document detail")?;
    let mut payable = payable
        .ok_or_else(|| format!("CTCOMD has no credit account-42 row for {subjournal}/{voucher}"))?;
    payable.account = account;
    payable.description = description.trim().chars().take(20).collect();
    let amounts = Amounts {
        net_mn,
        net_us,
        igv_mn,
        igv_us,
    };
    Ok((annex, payable, amounts))
}

fn open_cartera(
    path: &Path,
) -> Result<(csv::Reader<File>, StringRecord, CarteraColumns), Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().flexible(false).from_path(path)?;
    let headers = reader.headers()?.clone();
    let columns = CarteraColumns::new(&headers)?;
    Ok((reader, headers, columns))
}

fn char_slice(value: &str, start: usize, count: usize) -> String {
    value.chars().skip(start).take(count).collect()
}

fn add_amount(field: &mut Option<i128>, value: &str, row: usize) -> Result<(), Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(());
    }
    let amount = cents(value.trim()).map_err(|error| format!("CTCOMD row {row}: {error}"))?;
    let current = field.get_or_insert(0);
    *current = current
        .checked_add(amount)
        .ok_or("CPCARX amount total overflow")?;
    Ok(())
}

fn same(left: &str, right: &str) -> bool {
    left.trim_end() == right.trim_end()
}

fn validate_row(
    row: &StringRecord,
    expected: usize,
    row_number: usize,
    table: &str,
) -> Result<(), Box<dyn Error>> {
    if row.len() != expected {
        return Err(format!("{table} row {row_number} has the wrong number of fields").into());
    }
    Ok(())
}

fn sql_date(value: &str) -> Option<String> {
    let value = value.trim();
    let date_value = value.get(..10).unwrap_or(value);
    let iso = time::format_description::parse_borrowed::<3>("[year]-[month]-[day]").ok()?;
    let dmy = time::format_description::parse_borrowed::<3>("[day]/[month]/[year]").ok()?;
    let date = time::Date::parse(date_value, &iso)
        .or_else(|_| time::Date::parse(date_value, &dmy))
        .ok()?;
    let format = time::format_description::parse_borrowed::<3>("[year]-[month]-[day]").ok()?;
    date.format(&format).ok()
}
