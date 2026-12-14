use crate::vouchers::{column, deleted};
use csv::StringRecord;
use std::{error::Error, ffi::OsString, fs, io::Write, path::Path};

const USAGE: &str = "contable cttri01 cttri08 regimenes listar CTTABL.csv | regimenes guardar ID TASA CTTABL.csv | otros listar CTTABL.csv | otros guardar TCLAVE VALOR CTTABL.csv";
const REGIMES_FIELDS: [&str; 3] = ["ID", "REGIMEN", "TASA"];
const OTHER_FIELDS: [&str; 3] = ["ID", "DESCRI", "VALOR"];

struct GeneralTable {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    table: usize,
    key: usize,
    description: usize,
    deleted: Option<usize>,
}

impl GeneralTable {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let bytes = fs::read(path)?;
        let mut reader = csv::Reader::from_reader(bytes.as_slice());
        let headers = reader.headers()?.clone();
        let mut seen = std::collections::HashSet::new();
        if headers
            .iter()
            .any(|header| header.is_empty() || !seen.insert(header))
        {
            return Err("CTTABL CSV has empty or duplicate columns".into());
        }
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        let table = column(&headers, "TCOD")?;
        let key = column(&headers, "TCLAVE")?;
        let description = column(&headers, "TDESCRI")?;
        let deleted_column = headers.iter().position(|header| header == "_deleted");
        for (index, row) in rows.iter().enumerate() {
            if row.len() != headers.len() {
                return Err(format!("row {} has the wrong number of columns", index + 2).into());
            }
            if let Some(column) = deleted_column {
                deleted(&row[column])?;
            }
        }
        Ok(Self {
            headers,
            rows,
            table,
            key,
            description,
            deleted: deleted_column,
        })
    }

    fn row_is_deleted(&self, row: &StringRecord) -> Result<bool, Box<dyn Error>> {
        self.deleted
            .map_or(Ok(false), |column| deleted(&row[column]))
    }

    fn find_active_li(&self, key: &str) -> Result<usize, Box<dyn Error>> {
        let mut found = None;
        for (index, row) in self.rows.iter().enumerate() {
            if self.row_is_deleted(row)?
                || row[self.table].trim() != "LI"
                || row[self.key].trim_end() != key
            {
                continue;
            }
            if found.is_some() {
                return Err(format!("Table LI key {key} has multiple active rows").into());
            }
            found = Some(index);
        }
        found.ok_or_else(|| format!("Table LI key {key} was not found").into())
    }

    fn write(&self, out: impl Write) -> Result<(), Box<dyn Error>> {
        let mut writer = csv::Writer::from_writer(out);
        writer.write_record(&self.headers)?;
        for row in &self.rows {
            writer.write_record(row)?;
        }
        writer.flush()?;
        Ok(())
    }
}

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(3)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("regimenes")
            if args.get(4).is_some_and(|value| value == "listar") && args.len() == 6 =>
        {
            listar(Path::new(&args[5]), true, std::io::stdout().lock())
        }
        Some("regimenes")
            if args.get(4).is_some_and(|value| value == "guardar") && args.len() == 8 =>
        {
            guardar(
                &text(5),
                &text(6),
                Path::new(&args[7]),
                true,
                std::io::stdout().lock(),
            )
        }
        Some("otros") if args.get(4).is_some_and(|value| value == "listar") && args.len() == 6 => {
            listar(Path::new(&args[5]), false, std::io::stdout().lock())
        }
        Some("otros") if args.get(4).is_some_and(|value| value == "guardar") && args.len() == 8 => {
            guardar(
                &text(5),
                &text(6),
                Path::new(&args[7]),
                false,
                std::io::stdout().lock(),
            )
        }
        _ => Err(USAGE.into()),
    }
}

fn listar(path: &Path, regimes: bool, out: impl Write) -> Result<(), Box<dyn Error>> {
    let table = GeneralTable::read(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(if regimes {
        REGIMES_FIELDS.as_slice()
    } else {
        OTHER_FIELDS.as_slice()
    })?;
    for row in &table.rows {
        if table.row_is_deleted(row)? || row[table.table].trim() != "LI" {
            continue;
        }
        let key = &row[table.key];
        let is_regime = key.chars().next() == Some('R');
        if is_regime != regimes {
            continue;
        }
        let description = chars(&row[table.description], 0, 30);
        let value = chars(&row[table.description], 30, 6);
        let id = if regimes {
            chars(key, 1, 2)
        } else {
            key.to_owned()
        };
        writer.write_record([id, description, value])?;
    }
    writer.flush()?;
    Ok(())
}

fn guardar(
    id_or_key: &str,
    value: &str,
    path: &Path,
    regime: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let id_or_key = id_or_key.trim();
    if id_or_key.is_empty() || id_or_key.chars().any(char::is_control) {
        return Err("ID/key must be a non-empty single-line value".into());
    }
    let value = value.trim();
    if value.is_empty() || value.chars().any(char::is_control) {
        return Err("TASA/VALOR must be a non-empty single-line value".into());
    }
    if regime && id_or_key.chars().count() > 2 {
        return Err("regime ID must contain at most 2 characters".into());
    }
    if value.chars().count() > 30 {
        return Err("TASA/VALOR exceeds the 30 characters available after the description".into());
    }

    let mut table = GeneralTable::read(path)?;
    let key = if regime {
        format!("R{id_or_key}")
    } else {
        id_or_key.to_owned()
    };
    let row_index = table.find_active_li(&key)?;
    let old_description = chars(&table.rows[row_index][table.description], 0, 30);
    let description = old_description.trim();
    let mut updated_description = description.to_owned();
    updated_description.extend(std::iter::repeat_n(
        ' ',
        30usize.saturating_sub(description.chars().count()),
    ));
    updated_description.push_str(value);

    let mut fields = table.rows[row_index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    fields[table.description] = updated_description;
    table.rows[row_index] = StringRecord::from(fields);
    table.write(out)
}

fn chars(value: &str, start: usize, length: usize) -> String {
    value.chars().skip(start).take(length).collect()
}
