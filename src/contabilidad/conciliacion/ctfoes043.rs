use crate::contabilidad::{comprobantes::valid_date, tipos_documento};
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 3] = ["source_row", "sequence", "detail"];

pub fn validar(
    document_types_path: &Path,
    source_row: &str,
    sequence: &str,
    date: &str,
    document_type: &str,
    document_number: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let document_types = tipos_documento::load_names(document_types_path, "15")?;
    let document_type = document_type.trim();
    let document_number = document_number.trim();
    let mut details = Vec::new();

    if !valid_date(date) {
        details.push(format!(
            "La fecha a cargar ('{date}') no corresponde a formato de fecha"
        ));
    }
    if document_type.is_empty() {
        details.push("El tipo de documento es OBLIGATORIO".to_owned());
    }
    if !document_types.contains_key(document_type) {
        details.push(format!(
            "El tipo de documento a cargar ('{document_type}') no se encuentra registrado en la tabla general 15 del CONCAR"
        ));
    }
    if document_type == "CH" && document_number.is_empty() {
        details.push("El número de documento es OBLIGATORIO para el tipo de documento CH".into());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (index, detail) in details.iter().enumerate() {
        writer.write_record([source_row, sequence, &format!("{}. {detail}", index + 1)])?;
    }
    writer.flush()?;
    Ok(())
}
