use std::{error::Error, io::Write, path::Path};

pub fn emitir(
    bank_accounts: &Path,
    journal: &Path,
    accounts: &Path,
    periods: &Path,
    states: &Path,
    voucher_map: &Path,
    month: &str,
    currency: &str,
    chart_code: &str,
    glosa: &str,
    ruc: &str,
    output_dir: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::ctple::emitir_formato_caja_bancos(
        super::ctple::FormatoDiario::Formato51,
        bank_accounts,
        journal,
        accounts,
        periods,
        states,
        voucher_map,
        month,
        currency,
        chart_code,
        glosa,
        ruc,
        output_dir,
        out,
    )
}
