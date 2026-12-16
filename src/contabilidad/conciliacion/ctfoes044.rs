use crate::contabilidad::tipos_documento;
use std::{error::Error, io::Write, path::Path};

const HEADERS: [&str; 13] = [
    "FD_CCODIGO",
    "FD_CBLOQUE",
    "FD_CSECUEN",
    "FD_CCORREL",
    "FD_CPALABR",
    "FD_CTIPDAT",
    "FD_CVALDAT",
    "FD_CNROCOL",
    "FD_CPOSINI",
    "FD_CPOSFIN",
    "FD_CCONSOL",
    "FD_CCOLVAL",
    "FD_CPALAB2",
];

pub(super) struct RuleFile {
    pub(super) headers: Vec<String>,
    pub(super) rows: Vec<Vec<String>>,
}

impl RuleFile {
    pub(super) fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = csv::Reader::from_path(path)?;
        let headers = reader
            .headers()?
            .iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        validate_headers(&headers)?;
        let mut rows = Vec::new();
        for (index, record) in reader.records().enumerate() {
            let record = record?;
            if record.len() != headers.len() {
                return Err(
                    format!("CTFESD row {} has the wrong number of columns", index + 2).into(),
                );
            }
            rows.push(record.iter().map(str::to_owned).collect());
        }
        Ok(Self { headers, rows })
    }

    pub(super) fn index(&self, name: &str) -> usize {
        self.headers
            .iter()
            .position(|header| header == name)
            .unwrap()
    }

    pub(super) fn matches(
        &self,
        row: &[String],
        format: &str,
        sequence: &str,
        keyword: &str,
    ) -> bool {
        row[self.index("FD_CCODIGO")].trim() == format
            && row[self.index("FD_CBLOQUE")].trim() == "D"
            && row[self.index("FD_CSECUEN")].trim() == sequence
            && row[self.index("FD_CPALABR")].trim() == keyword
    }

    fn next_correlation(&self, format: &str, sequence: &str) -> Result<String, Box<dyn Error>> {
        let code = self.index("FD_CCODIGO");
        let block = self.index("FD_CBLOQUE");
        let sequence_index = self.index("FD_CSECUEN");
        let correlation = self.index("FD_CCORREL");
        let mut maximum = 0u16;
        for (index, row) in self.rows.iter().enumerate() {
            if row[code].trim() != format
                || row[block].trim() != "D"
                || row[sequence_index].trim() != sequence
            {
                continue;
            }
            let value = row[correlation]
                .trim()
                .parse::<u16>()
                .map_err(|_| format!("CTFESD row {} has an invalid correlation", index + 2))?;
            maximum = maximum.max(value);
        }
        let next = maximum
            .checked_add(1)
            .filter(|value| *value <= 999)
            .ok_or("CTFESD correlation exceeds its three-digit field")?;
        Ok(format!("{next:03}"))
    }

    fn write(&self, mut out: impl Write) -> Result<(), Box<dyn Error>> {
        let mut writer = csv::Writer::from_writer(&mut out);
        writer.write_record(&self.headers)?;
        for row in &self.rows {
            writer.write_record(row)?;
        }
        writer.flush()?;
        Ok(())
    }
}

pub fn crear(out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    writer.flush()?;
    Ok(())
}

pub fn agregar(
    path: &Path,
    document_types_path: &Path,
    format: &str,
    keyword: &str,
    document_type: &str,
    number_column: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let format = validate_format(format)?;
    let keyword = validate_keyword(keyword)?;
    validate_document_type(document_types_path, document_type)?;
    let mut rules = RuleFile::read(path)?;
    if rules
        .rows
        .iter()
        .any(|row| rules.matches(row, format, "03", keyword))
    {
        return Err(
            format!("CTFOES044 reference {keyword} is already configured; use modificar").into(),
        );
    }
    if rules
        .rows
        .iter()
        .any(|row| rules.matches(row, format, "04", keyword))
    {
        return Err(
            format!("CTFOES044 reference {keyword} already has a document-number rule").into(),
        );
    }

    let type_correlation = rules.next_correlation(format, "03")?;
    rules.rows.push(rule_row(
        &rules.headers,
        format,
        "03",
        &type_correlation,
        keyword,
        "Dat",
        document_type,
        "",
    ));
    if let Some(number_column) = parse_number_column(number_column)? {
        let correlation = rules.next_correlation(format, "04")?;
        rules.rows.push(rule_row(
            &rules.headers,
            format,
            "04",
            &correlation,
            keyword,
            "Col",
            "",
            &number_column,
        ));
    }
    rules.write(out)
}

pub fn modificar(
    path: &Path,
    document_types_path: &Path,
    format: &str,
    keyword: &str,
    document_type: &str,
    number_column: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let format = validate_format(format)?;
    let keyword = validate_keyword(keyword)?;
    validate_document_type(document_types_path, document_type)?;
    let number_column = parse_number_column(number_column)?;
    let mut rules = RuleFile::read(path)?;
    let type_rows = matching_rows(&rules, format, "03", keyword);
    let [type_row] = type_rows.as_slice() else {
        return Err(format!(
            "CTFOES044 requires exactly one sequence 03 rule for {format}/{keyword}"
        )
        .into());
    };
    let value = rules.index("FD_CVALDAT");
    rules.rows[*type_row][value] = document_type.trim().to_owned();

    if let Some(number_column) = number_column {
        match matching_rows(&rules, format, "04", keyword).as_slice() {
            [number_row] => {
                let column = rules.index("FD_CNROCOL");
                rules.rows[*number_row][column] = number_column;
            }
            [] => {
                let correlation = rules.next_correlation(format, "04")?;
                rules.rows.push(rule_row(
                    &rules.headers,
                    format,
                    "04",
                    &correlation,
                    keyword,
                    "Col",
                    "",
                    &number_column,
                ));
            }
            _ => {
                return Err(format!(
                    "CTFOES044 has multiple sequence 04 rules for {format}/{keyword}"
                )
                .into());
            }
        }
    }
    rules.write(out)
}

fn matching_rows(rules: &RuleFile, format: &str, sequence: &str, keyword: &str) -> Vec<usize> {
    rules
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            rules
                .matches(row, format, sequence, keyword)
                .then_some(index)
        })
        .collect()
}

fn rule_row(
    headers: &[String],
    format: &str,
    sequence: &str,
    correlation: &str,
    keyword: &str,
    value_type: &str,
    value: &str,
    number_column: &str,
) -> Vec<String> {
    let mut row = vec![String::new(); headers.len()];
    for (name, value) in [
        ("FD_CCODIGO", format),
        ("FD_CBLOQUE", "D"),
        ("FD_CSECUEN", sequence),
        ("FD_CCORREL", correlation),
        ("FD_CPALABR", keyword),
        ("FD_CTIPDAT", value_type),
        ("FD_CVALDAT", value),
        ("FD_CNROCOL", number_column),
    ] {
        let index = headers.iter().position(|header| header == name).unwrap();
        row[index] = value.to_owned();
    }
    row
}

fn validate_headers(headers: &[String]) -> Result<(), Box<dyn Error>> {
    let mut seen = std::collections::HashSet::new();
    if headers
        .iter()
        .any(|header| header.is_empty() || !seen.insert(header.as_str()))
    {
        return Err("CTFESD has empty or duplicate column names".into());
    }
    for required in HEADERS {
        if !headers.iter().any(|header| header == required) {
            return Err(format!("CTFESD is missing column {required}").into());
        }
    }
    Ok(())
}

fn validate_format(format: &str) -> Result<&str, Box<dyn Error>> {
    let format = format.trim();
    if format.is_empty() || format.chars().count() > 3 || format.chars().any(char::is_control) {
        return Err("format must contain 1 to 3 characters without control characters".into());
    }
    Ok(format)
}

fn validate_keyword(keyword: &str) -> Result<&str, Box<dyn Error>> {
    let keyword = keyword.trim();
    if keyword.is_empty() || keyword.chars().count() > 40 || keyword.chars().any(char::is_control) {
        return Err(
            "reference keyword must contain 1 to 40 characters without control characters".into(),
        );
    }
    Ok(keyword)
}

fn validate_document_type(path: &Path, code: &str) -> Result<(), Box<dyn Error>> {
    let code = code.trim();
    if code.is_empty()
        || code.chars().count() > 20
        || !tipos_documento::load_names(path, "15")?.contains_key(code)
    {
        return Err(format!("document type {code:?} is not registered in Table 15").into());
    }
    Ok(())
}

fn parse_number_column(value: &str) -> Result<Option<String>, Box<dyn Error>> {
    let value = value.trim();
    if value.is_empty() || value == "-" || value.eq_ignore_ascii_case("NINGUNO") {
        return Ok(None);
    }
    if !value
        .chars()
        .all(|character| character.is_ascii_alphabetic())
    {
        return Err("document-number column must be an Excel column name or -".into());
    }
    let value = value.to_ascii_uppercase();
    let mut column = 0usize;
    for character in value.bytes() {
        column = column
            .checked_mul(26)
            .and_then(|column| column.checked_add(usize::from(character - b'A' + 1)))
            .ok_or("document-number column is out of range")?;
    }
    if column > 16_384 {
        return Err("document-number column exceeds Excel column XFD".into());
    }
    Ok(Some(value))
}
