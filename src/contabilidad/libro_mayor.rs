use crate::{
    contabilidad::comprobantes,
    contabilidad::importes::{cents, money},
    vouchers::{self, column},
};
use std::{collections::HashMap, error::Error, fs, io::Write, path::Path};

pub fn render(
    journal: &Path,
    accounts: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let journal = fs::read(journal)?;
    let accounts = fs::read(accounts)?;
    let cost_center_data = cost_centers.map(fs::read).transpose()?;
    let annex_data = annexes.map(fs::read).transpose()?;
    let document_type_data = document_types.map(fs::read).transpose()?;
    let details = comprobantes::translate_journal(&journal)?;
    let chart = comprobantes::translate_accounts(&accounts)?;
    comprobantes::validate_account_types_with_references(
        &accounts,
        &journal,
        cost_center_data.as_deref(),
        annex_data.as_deref(),
        document_type_data.as_deref(),
    )?;
    if !vouchers::check_bytes(&details, &chart, std::io::sink())? {
        return Err("unbalanced voucher; run journal-check for details".into());
    }
    let mut account_reader = csv::Reader::from_reader(accounts.as_slice());
    let ah = account_reader.headers()?.clone();
    let code = column(&ah, "code")?;
    let name = column(&ah, "name")?;
    let account_deleted = ah.iter().position(|header| header == "_deleted");
    let mut names = HashMap::new();
    for (index, row) in account_reader.records().enumerate() {
        let row = row?;
        if let Some(column) = account_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("account row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        names.insert(row[code].to_owned(), row[name].to_owned());
    }
    let mut reader = csv::Reader::from_reader(journal.as_slice());
    let headers = reader.headers()?.clone();
    let cols: Vec<usize> = [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
    ]
    .iter()
    .map(|name| column(&headers, name))
    .collect::<Result<_, _>>()?;
    let journal_deleted = headers.iter().position(|header| header == "_deleted");
    let mut rows = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(column) = journal_deleted {
            if vouchers::deleted(&row[column])
                .map_err(|error| format!("journal row {}: {error}", index + 2))?
            {
                continue;
            }
        }
        rows.push(row);
    }
    rows.sort_by(|a, b| {
        (&a[cols[4]], &a[cols[3]], &a[cols[0]]).cmp(&(&b[cols[4]], &b[cols[3]], &b[cols[0]]))
    });
    let mut balances: HashMap<(String, String), i128> = HashMap::new();
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record([
        "account",
        "name",
        "currency",
        "date",
        "subjournal",
        "voucher",
        "debit",
        "credit",
        "running_movement",
    ])?;
    for row in rows {
        let account = &row[cols[4]];
        let currency = &row[cols[3]];
        let value = cents(&row[cols[6]])?;
        let (debit, credit) = match &row[cols[5]] {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err("invalid debit/credit side".into()),
        };
        let balance = balances
            .entry((account.to_owned(), currency.to_owned()))
            .or_default();
        *balance = balance
            .checked_add(debit)
            .and_then(|n| n.checked_sub(credit))
            .ok_or("running movement overflow")?;
        writer.write_record([
            account,
            &names[account],
            currency,
            &row[cols[0]],
            &row[cols[1]],
            &row[cols[2]],
            &money(debit),
            &money(credit),
            &money(*balance),
        ])?;
    }
    let bytes = writer.into_inner()?;
    let mut out = out;
    out.write_all(&bytes)?;
    Ok(())
}
