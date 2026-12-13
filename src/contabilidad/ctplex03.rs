use crate::{
    contabilidad::{
        comprobantes,
        ctplex01::{self, Accounts},
    },
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 11] = [
    "record_type",
    "parity",
    "external_code",
    "external_description",
    "external_type",
    "account_code",
    "account_description",
    "account_type",
    "start",
    "end",
    "mode",
];

struct CompanyAccount {
    code: String,
    description: String,
    account_type: String,
}

pub fn listar(
    external_path: &Path,
    start: &str,
    end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir(external_path, None, start, end, "listado", out)
}

pub fn agrupar(
    external_path: &Path,
    company_accounts_path: &Path,
    start: &str,
    end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    emitir(
        external_path,
        Some(company_accounts_path),
        start,
        end,
        "agrupado",
        out,
    )
}

fn emitir(
    external_path: &Path,
    company_accounts_path: Option<&Path>,
    start: &str,
    end: &str,
    mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let external = ctplex01::load_file(external_path)?;
    let (start_bound, end_bound) = validate_range(&external, start, end)?;
    let company_accounts = company_accounts_path
        .map(load_company_accounts)
        .transpose()?
        .unwrap_or_default();

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.write_record([
        "criteria", "partial", "", "", "", "", "", "", start, end, mode,
    ])?;

    for (code, account) in &external {
        if start_bound.is_some_and(|start| code.as_str() < start)
            || end_bound.is_some_and(|end| code.as_str() > end)
        {
            continue;
        }
        writer.write_record([
            "external",
            "partial",
            code.as_str(),
            account.description.as_str(),
            account.account_type.as_str(),
            "",
            "",
            "",
            "",
            "",
            "",
        ])?;

        if let Some(mapped_accounts) = company_accounts.get(code) {
            for mapped in mapped_accounts {
                writer.write_record([
                    "company_account",
                    "partial",
                    code.as_str(),
                    "",
                    "",
                    mapped.code.as_str(),
                    mapped.description.as_str(),
                    mapped.account_type.as_str(),
                    "",
                    "",
                    "",
                ])?;
            }
        }
    }

    writer.flush()?;
    Ok(())
}

fn validate_range<'a>(
    accounts: &'a Accounts,
    start: &'a str,
    end: &'a str,
) -> Result<(Option<&'a str>, Option<&'a str>), Box<dyn Error>> {
    let start = (start != "-").then_some(start);
    let end = (end != "-").then_some(end);

    if let Some(start) = start
        && !accounts.contains_key(start)
    {
        return Err(format!("unknown external account {start} in starting range").into());
    }
    if let Some(end) = end
        && !accounts.contains_key(end)
    {
        return Err(format!("unknown external account {end} in ending range").into());
    }
    if start.zip(end).is_some_and(|(start, end)| start > end) {
        return Err("starting external account exceeds ending external account".into());
    }
    Ok((start, end))
}

fn load_company_accounts(
    path: &Path,
) -> Result<BTreeMap<String, Vec<CompanyAccount>>, Box<dyn Error>> {
    let data = fs::read(path)?;
    let mut reader = csv::Reader::from_reader(data.as_slice());
    let headers = reader.headers()?.clone();
    comprobantes::unique_columns(&headers, "company accounts")?;
    let code_column = column(&headers, "code")?;
    let description_column = column(&headers, "name")?;
    let type_column = column(&headers, "type")?;
    let external_column = column(&headers, "legacy_PCTAEXT")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");

    let mut seen = BTreeSet::new();
    let mut mapped = BTreeMap::<String, Vec<CompanyAccount>>::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(
                format!("company account row {row_number}: wrong number of columns").into(),
            );
        }
        if let Some(deleted_column) = deleted_column
            && deleted(&row[deleted_column])?
        {
            continue;
        }

        let code = row[code_column].trim();
        if code.is_empty() {
            return Err(format!("company account row {row_number}: account code is empty").into());
        }
        if !seen.insert(code.to_owned()) {
            return Err(
                format!("company account row {row_number}: duplicate account {code}").into(),
            );
        }
        let account_type = row[type_column].trim();
        if account_type == "X" {
            continue;
        }
        let external_code = row[external_column].trim();
        if external_code.is_empty() {
            continue;
        }
        mapped
            .entry(external_code.to_owned())
            .or_default()
            .push(CompanyAccount {
                code: code.to_owned(),
                description: row[description_column].trim().to_owned(),
                account_type: account_type.to_owned(),
            });
    }

    Ok(mapped)
}
