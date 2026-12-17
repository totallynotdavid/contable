use crate::{
    contabilidad::{
        importes::{cents, money},
        lado_asiento::LadoAsiento,
        saldos::TotalesDebeHaber,
    },
    vouchers::{self, column, deleted},
};
use std::{collections::BTreeMap, error::Error, fs, io::Write, path::Path};

pub fn summarize(details: &Path, accounts: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let details = fs::read(details)?;
    let accounts = fs::read(accounts)?;
    summarize_bytes(&details, &accounts, out)
}

pub fn summarize_bytes(
    details: &[u8],
    accounts: &[u8],
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !vouchers::check_bytes(&details, &accounts, std::io::sink())? {
        return Err("unbalanced voucher; run check-vouchers for details".into());
    }
    let mut reader = csv::Reader::from_reader(details);
    let h = reader.headers()?.clone();
    let account = column(&h, "DCUENTA")?;
    let currency = column(&h, "DCODMON")?;
    let side = column(&h, "DDH")?;
    let amount = column(&h, "DIMPORT")?;
    let is_deleted = column(&h, "_deleted")?;
    let mut totals: BTreeMap<(String, String), TotalesDebeHaber> = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if deleted(&row[is_deleted])? {
            continue;
        }
        let entry = totals
            .entry((row[account].to_owned(), row[currency].to_owned()))
            .or_default();
        let side = LadoAsiento::from_detail_code(&row[side]).ok_or("invalid debit/credit side")?;
        entry
            .add(side, cents(&row[amount])?)
            .ok_or("amount total overflow")?;
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["cuenta", "moneda", "debe", "haber", "movimiento_neto"])?;
    for ((account, currency), total) in totals {
        let net = total.net().ok_or("amount difference overflow")?;
        writer.write_record([
            account,
            currency,
            money(total.debit),
            money(total.credit),
            money(net),
        ])?;
    }
    writer.flush()?;
    Ok(())
}
