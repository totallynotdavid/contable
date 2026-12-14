use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use csv::{ReaderBuilder, StringRecord, Writer};

use crate::vouchers::column;

struct SeleccionColumns {
    seleccion: usize,
    subdiario: usize,
    comprobante: usize,
    codigo: usize,
    tipo_documento: usize,
    numero_documento: usize,
    xml_flag: usize,
    pdf_flag: usize,
    xml_hex: usize,
    pdf_hex: usize,
}

struct Archivo {
    subdiario: String,
    comprobante: String,
    tipo_documento: String,
    numero_documento: String,
    tipo_adjunto: &'static str,
    nombre: String,
    bytes: Vec<u8>,
}

pub(super) fn exportar(
    tipo: &str,
    seleccion: &Path,
    tablas: &Path,
    salida: &Path,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let (tipo, flag_column) = match tipo {
        "XML" => ("XML", "CP_FLGXML"),
        "PDF" => ("PDF", "CP_FLGPDF"),
        _ => return Err("attachment type must be XML or PDF".into()),
    };
    let series = leer_series_documentos(tablas)?;
    let mut reader = ReaderBuilder::new().from_path(seleccion)?;
    let headers = reader.headers()?.clone();
    let columns = SeleccionColumns::new(&headers)?;
    let (flag, hex) = if tipo == "XML" {
        (columns.xml_flag, columns.xml_hex)
    } else {
        (columns.pdf_flag, columns.pdf_hex)
    };
    let mut archivos = Vec::new();
    let mut nombres = BTreeSet::new();

    for (index, record) in reader.records().enumerate() {
        let row_number = index + 2;
        let record = record?;
        if record[columns.xml_flag].trim() != "XML" {
            return Err(
                format!("row {row_number}: CTMOVI03 rows must have an XML attachment").into(),
            );
        }
        let selected = parse_selected(&record[columns.seleccion], row_number)?;
        if !selected {
            continue;
        }
        let row_flag = record[flag].trim();
        if row_flag.is_empty() {
            continue;
        }
        if row_flag != tipo {
            return Err(
                format!("row {row_number}: invalid {flag_column} value {row_flag:?}").into(),
            );
        }

        let subdiario = required(&record, columns.subdiario, "CSUBDIA", row_number)?;
        let comprobante = required(&record, columns.comprobante, "CCOMPRO", row_number)?;
        let codigo = required(&record, columns.codigo, "CP_CCODIGO", row_number)?;
        let tipo_documento = required(&record, columns.tipo_documento, "CP_CTIPDOC", row_number)?;
        let numero_documento =
            required(&record, columns.numero_documento, "CP_CNUMDOC", row_number)?;
        let document_key = tipo_documento.trim_end_matches(' ');
        let tsunat = series.get(document_key).ok_or_else(|| {
            format!(
                "row {row_number}: Table 06 has no document type {:?}",
                tipo_documento.trim()
            )
        })?;
        let base_name = format!(
            "{}-{}-{}",
            codigo.trim_end_matches(' '),
            tsunat,
            numero_documento.trim_end_matches(' ')
        );
        let base_name = base_name.trim();
        validate_filename(base_name, row_number)?;
        let filename = format!("{base_name}.{tipo}");
        if !nombres.insert(filename.to_lowercase()) {
            return Err(
                format!("row {row_number}: duplicate attachment filename {filename:?}").into(),
            );
        }

        let encoded = record[hex].trim();
        let bytes = decode_hex(encoded).map_err(|error| format!("row {row_number}: {error}"))?;
        if bytes.is_empty() {
            return Err(format!("row {row_number}: selected {tipo} attachment has no data").into());
        }
        archivos.push(Archivo {
            subdiario: subdiario.to_owned(),
            comprobante: comprobante.to_owned(),
            tipo_documento: tipo_documento.trim().to_owned(),
            numero_documento: numero_documento.trim().to_owned(),
            tipo_adjunto: tipo,
            nombre: filename,
            bytes,
        });
    }

    let manifiesto = manifest(&archivos)?;
    write_output_directory(salida, &archivos, &manifiesto)?;
    out.write_all(&manifiesto)?;
    Ok(())
}

impl SeleccionColumns {
    fn new(headers: &StringRecord) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            seleccion: column(headers, "Seleccion")?,
            subdiario: column(headers, "CSUBDIA")?,
            comprobante: column(headers, "CCOMPRO")?,
            codigo: column(headers, "CP_CCODIGO")?,
            tipo_documento: column(headers, "CP_CTIPDOC")?,
            numero_documento: column(headers, "CP_CNUMDOC")?,
            xml_flag: column(headers, "CP_FLGXML")?,
            pdf_flag: column(headers, "CP_FLGPDF")?,
            xml_hex: column(headers, "CP_BXML_HEX")?,
            pdf_hex: column(headers, "CP_BPDF_HEX")?,
        })
    }
}

fn leer_series_documentos(path: &Path) -> Result<BTreeMap<String, String>, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().from_path(path)?;
    let headers = reader.headers()?.clone();
    let code = column(&headers, "TCOD")?;
    let key = column(&headers, "TCLAVE")?;
    let description = column(&headers, "TDESCRI")?;
    let mut series = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row_number = index + 2;
        let row = row?;
        if row[code].trim() != "06" {
            continue;
        }
        let key = row[key].trim_end_matches(' ').to_owned();
        if key.is_empty() {
            return Err(format!("CTTABL row {row_number}: empty Table 06 key").into());
        }
        let code_units = row[description]
            .encode_utf16()
            .skip(58)
            .take(2)
            .collect::<Vec<_>>();
        let tsunat = String::from_utf16(&code_units)
            .map_err(|_| format!("CTTABL row {row_number}: invalid Table 06 description"))?
            .trim_end_matches(' ')
            .to_owned();
        if series.insert(key.clone(), tsunat).is_some() {
            return Err(format!("CTTABL row {row_number}: duplicate Table 06 key {key:?}").into());
        }
    }
    Ok(series)
}

fn parse_selected(value: &str, row_number: usize) -> Result<bool, Box<dyn Error>> {
    match value.trim() {
        "True" | "true" => Ok(true),
        "False" | "false" => Ok(false),
        _ => Err(format!("row {row_number}: Seleccion must be True or False").into()),
    }
}

fn required<'a>(
    row: &'a StringRecord,
    column: usize,
    name: &str,
    row_number: usize,
) -> Result<&'a str, Box<dyn Error>> {
    let value = &row[column];
    if value.trim().is_empty() {
        Err(format!("row {row_number}: {name} is required for an exported attachment").into())
    } else {
        Ok(value)
    }
}

fn decode_hex(value: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let encoded = value.strip_prefix("0x").unwrap_or(value);
    if encoded.len() % 2 != 0 {
        return Err("attachment hex data has an odd number of digits".into());
    }
    let mut bytes = Vec::with_capacity(encoded.len() / 2);
    for pair in encoded.as_bytes().chunks_exact(2) {
        let high = hex_digit(pair[0]).ok_or("attachment data is not hexadecimal")?;
        let low = hex_digit(pair[1]).ok_or("attachment data is not hexadecimal")?;
        bytes.push((high << 4) | low);
    }
    Ok(bytes)
}

fn hex_digit(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn validate_filename(name: &str, row_number: usize) -> Result<(), Box<dyn Error>> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.chars().any(|ch| {
            ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        || name.ends_with('.')
    {
        return Err(format!("row {row_number}: unsafe attachment filename {name:?}").into());
    }
    Ok(())
}

fn manifest(archivos: &[Archivo]) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut writer = Writer::from_writer(Vec::new());
    writer.write_record([
        "subjournal",
        "voucher",
        "document_type",
        "document_number",
        "attachment",
        "filename",
        "bytes",
        "parity",
    ])?;
    for archivo in archivos {
        writer.write_record([
            archivo.subdiario.as_str(),
            archivo.comprobante.as_str(),
            archivo.tipo_documento.as_str(),
            archivo.numero_documento.as_str(),
            archivo.tipo_adjunto,
            archivo.nombre.as_str(),
            &archivo.bytes.len().to_string(),
            "partial",
        ])?;
    }
    writer.flush()?;
    Ok(writer.into_inner()?)
}

fn write_output_directory(
    output: &Path,
    archivos: &[Archivo],
    manifest: &[u8],
) -> Result<(), Box<dyn Error>> {
    if path_exists(output)? {
        return Err(format!("output directory already exists: {}", output.display()).into());
    }
    let parent = parent_directory(output);
    if !parent.is_dir() {
        return Err(format!("output parent is not a directory: {}", parent.display()).into());
    }
    let name = output
        .file_name()
        .ok_or("output directory must have a final path component")?
        .to_string_lossy();
    let staging = parent.join(format!(".{name}.ctmovi03-{}.tmp", std::process::id()));
    fs::create_dir(&staging)?;
    let result = (|| {
        for archivo in archivos {
            fs::write(staging.join(&archivo.nombre), &archivo.bytes)?;
        }
        fs::write(staging.join("manifest.csv"), manifest)?;
        if path_exists(output)? {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("output directory already exists: {}", output.display()),
            ));
        }
        fs::rename(&staging, output)
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error.into());
    }
    Ok(())
}

fn path_exists(path: &Path) -> std::io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn parent_directory(path: &Path) -> PathBuf {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_owned()
}
