use crate::contabilidad::importes::{cents, money};
use crate::contabilidad::{ctanac03, plan_de_cuentas};
use std::{error::Error, fs, io::Write, path::Path};

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub annex_type: &'a str,
    pub annex_start: &'a str,
    pub annex_end: &'a str,
    pub date_start: &'a str,
    pub date_end: &'a str,
    pub glosa_mode: &'a str,
}

pub fn emitir(
    states_path: &Path,
    journal: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    selection: Selection<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let account_data = fs::read(accounts_path)?;
    let automatic_accounts =
        plan_de_cuentas::fixed_destinations_for_annex_type(&account_data, selection.annex_type)?;
    let mut movements = Vec::new();
    ctanac03::emitir_con_cuentas(
        states_path,
        journal,
        accounts_path,
        annexes_path,
        ctanac03::Selection {
            currency: None,
            annex_type: selection.annex_type,
            annex_start: selection.annex_start,
            annex_end: selection.annex_end,
            date_start: selection.date_start,
            date_end: selection.date_end,
            glosa_mode: selection.glosa_mode,
        },
        Some(&automatic_accounts),
        &mut movements,
    )?;
    write_running_balances(&movements, out)
}

#[derive(Clone, Copy, Default)]
struct Balances {
    mn: i128,
    us: i128,
}

impl Balances {
    fn add(
        &mut self,
        mn_debit: i128,
        mn_credit: i128,
        us_debit: i128,
        us_credit: i128,
    ) -> Result<(), Box<dyn Error>> {
        self.mn = self
            .mn
            .checked_add(mn_debit)
            .and_then(|balance| balance.checked_sub(mn_credit))
            .ok_or("MN running balance overflow")?;
        self.us = self
            .us
            .checked_add(us_debit)
            .and_then(|balance| balance.checked_sub(us_credit))
            .ok_or("US running balance overflow")?;
        Ok(())
    }
}

fn write_running_balances(movement_csv: &[u8], mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(movement_csv);
    let headers = reader.headers()?.clone();
    let record_type = required_column(&headers, "record_type")?;
    let mn_debit = required_column(&headers, "mn_debit")?;
    let mn_credit = required_column(&headers, "mn_credit")?;
    let us_debit = required_column(&headers, "us_debit")?;
    let us_credit = required_column(&headers, "us_credit")?;
    let mut output_headers: Vec<String> = headers.iter().map(str::to_owned).collect();
    output_headers.extend(["mn_balance".to_owned(), "us_balance".to_owned()]);

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(output_headers)?;
    let mut account = Balances::default();
    let mut annex = Balances::default();
    for row in reader.records() {
        let row = row?;
        let mut output_row: Vec<String> = row.iter().map(str::to_owned).collect();
        let (mn, us) = match row.get(record_type).unwrap_or_default() {
            "criteria" => (String::new(), String::new()),
            "detail" => {
                let amounts = (
                    amount(&row, mn_debit)?,
                    amount(&row, mn_credit)?,
                    amount(&row, us_debit)?,
                    amount(&row, us_credit)?,
                );
                account.add(amounts.0, amounts.1, amounts.2, amounts.3)?;
                annex.add(amounts.0, amounts.1, amounts.2, amounts.3)?;
                (money(account.mn), money(account.us))
            }
            "account_total" => {
                let balance = (money(account.mn), money(account.us));
                account = Balances::default();
                balance
            }
            "annex_total" => {
                let balance = (money(annex.mn), money(annex.us));
                annex = Balances::default();
                balance
            }
            record => return Err(format!("unexpected CTANAC03 record type {record}").into()),
        };
        output_row.extend([mn, us]);
        writer.write_record(output_row)?;
    }
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn required_column(headers: &csv::StringRecord, name: &str) -> Result<usize, Box<dyn Error>> {
    headers
        .iter()
        .position(|header| header == name)
        .ok_or_else(|| format!("movement CSV is missing {name}").into())
}

fn amount(row: &csv::StringRecord, index: usize) -> Result<i128, Box<dyn Error>> {
    let value = row.get(index).unwrap_or_default();
    if value.is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(Into::into)
    }
}
