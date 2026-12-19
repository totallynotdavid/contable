use std::{error::Error, io::Write, path::Path};

pub fn emitir(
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
    super::ctple::validar_mapa_ple_40(voucher_map)?;
    super::ctple52::emitir(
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
