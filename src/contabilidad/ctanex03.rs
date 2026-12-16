use crate::contabilidad::anexos::{self, PersonAnnexEntry};
use csv::{ReaderBuilder, StringRecord, Trim};
use std::{error::Error, io::Write, path::Path};

const ENTRY_HEADERS: [&str; 12] = [
    "type",
    "code",
    "name",
    "reference",
    "ruc",
    "person_type",
    "paternal_surname",
    "maternal_surname",
    "given_names",
    "identity_document_type",
    "identity_document_number",
    "national_foreign_type_code",
];

pub fn agregar(
    annexes_path: &Path,
    types_path: &Path,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let entry = read_entry(entry_path)?;
    anexos::agregar_persona(annexes_path, types_path, entry, out)
}

fn read_entry(path: &Path) -> Result<PersonAnnexEntry, Box<dyn Error>> {
    let mut reader = ReaderBuilder::new().trim(Trim::All).from_path(path)?;
    if reader.headers()?.iter().ne(ENTRY_HEADERS) {
        return Err(format!("CTANEX03 entry columns must be {}", ENTRY_HEADERS.join(",")).into());
    }
    let mut rows = reader.records();
    let entry = rows
        .next()
        .ok_or("CTANEX03 entry CSV must contain one row")??;
    if rows.next().transpose()?.is_some() {
        return Err("CTANEX03 entry CSV must contain exactly one row".into());
    }
    Ok(PersonAnnexEntry {
        kind: cell(&entry, 0)?.to_owned(),
        code: cell(&entry, 1)?.to_owned(),
        name: cell(&entry, 2)?.to_owned(),
        reference: cell(&entry, 3)?.to_owned(),
        ruc: cell(&entry, 4)?.to_owned(),
        person_type: cell(&entry, 5)?.to_owned(),
        paternal_surname: cell(&entry, 6)?.to_owned(),
        maternal_surname: cell(&entry, 7)?.to_owned(),
        given_names: cell(&entry, 8)?.to_owned(),
        identity_document_type: cell(&entry, 9)?.to_owned(),
        identity_document_number: cell(&entry, 10)?.to_owned(),
        national_foreign_type_code: cell(&entry, 11)?.to_owned(),
    })
}

fn cell(record: &StringRecord, index: usize) -> Result<&str, Box<dyn Error>> {
    record
        .get(index)
        .ok_or_else(|| format!("missing CTANEX03 entry field {}", ENTRY_HEADERS[index]).into())
}
