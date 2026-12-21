use crate::vouchers::{column, deleted};
use std::{
    collections::{BTreeMap, HashSet},
    error::Error,
    io::Write,
    path::Path,
};

pub mod carga_inicial;
pub mod consultas;
pub mod ctbcp10;
pub mod ctcibk10;
pub mod ctconc01;
pub mod ctconc02;
pub mod ctconc10;
pub mod ctcone01;
pub mod ctcone02;
pub mod ctcone03;
pub mod ctcone04;
pub mod ctcone05;
pub mod ctcone12;
pub mod ctcone13;
pub mod ctconm01;
pub mod ctconp01;
pub mod ctconp02;
pub mod ctconp03;
pub mod ctconp04;
pub mod ctconp05;
pub mod ctconp06;
pub mod ctconp07;
pub mod ctconp08;
pub mod ctconp09;
pub mod ctconp10;
pub mod ctconr01;
pub mod ctconr02;
pub mod ctconr03;
pub mod ctconr04;
pub mod ctconr05;
pub mod ctfoes01;
pub mod ctfoes02;
pub mod ctfoes03;
pub mod ctfoes04;
pub mod ctfoes041;
pub mod ctfoes042;
pub mod ctfoes043;
pub mod ctfoes044;
pub mod ctfoes045;
pub mod estado;
pub mod estados_cuenta;
pub mod movimiento_contable_bancario;
pub mod movimientos_contables;
pub mod pendientes_comparativo;
pub mod proceso;
pub mod reporte_documentos;
pub mod reportes;
pub mod resumen_conciliacion;

const HEADERS: [&str; 2] = ["code", "name"];

pub fn importar_rubros(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let mut seen_headers = HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen_headers.insert(header))
    {
        return Err("empty or duplicate legacy column".into());
    }
    let is_deleted = column(&headers, "_deleted")?;
    let table = column(&headers, "TCOD")?;
    let code = column(&headers, "TCLAVE")?;
    let name = column(&headers, "TDESCRI")?;
    let mut rubros = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if deleted(&row[is_deleted])? || row.get(table) != Some("16") {
            continue;
        }
        let row_number = index + 2;
        let code = row[code].trim().to_owned();
        let name = row[name].trim().to_owned();
        if code.is_empty() || name.is_empty() {
            return Err(format!("row {row_number}: invalid reconciliation category").into());
        }
        if rubros.insert(code.clone(), name).is_some() {
            return Err(format!("duplicate reconciliation category {code}").into());
        }
    }
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (code, name) in rubros {
        writer.write_record([code, name])?;
    }
    writer.flush()?;
    Ok(())
}
