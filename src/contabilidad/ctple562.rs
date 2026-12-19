use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    bank_accounts: &Path,
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: &Path,
    voucher_map: &Path,
    currency: &str,
    chart_code: &str,
    glosa: &str,
    include_order_accounts: &str,
    ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let include_order_accounts = match include_order_accounts {
        "S" => true,
        "N" => false,
        _ => return Err("include-order-accounts must be S or N".into()),
    };
    let month = super::periodos::ultimo_definitivo(periods)?;
    super::ctple::emitir_formato_caja_bancos(
        super::ctple::FormatoDiario::Formato61 {
            include_order_accounts,
        },
        bank_accounts,
        journal,
        accounts,
        periods,
        states,
        voucher_map,
        &month,
        currency,
        chart_code,
        glosa,
        ruc,
        output_dir,
        out,
    )
}
