use calamine::{Data, Reader, open_workbook_auto};
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(super) struct Worksheet {
    rows: Vec<csv::StringRecord>,
    first_row: usize,
    first_column: usize,
    width: usize,
    csv_source: bool,
}

impl Worksheet {
    pub(super) fn open(path: &Path, selected_sheet: Option<&str>) -> Result<Self> {
        if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
        {
            if selected_sheet.is_some() {
                return Err("--sheet applies only to spreadsheet workbooks".into());
            }
            let mut reader = csv::ReaderBuilder::new()
                .has_headers(false)
                .flexible(true)
                .from_path(path)?;
            let rows = reader
                .records()
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let width = rows.iter().map(csv::StringRecord::len).max().unwrap_or(0);
            return Ok(Self {
                rows,
                first_row: 1,
                first_column: 0,
                width,
                csv_source: true,
            });
        }

        let mut workbook = open_workbook_auto(path)?;
        let names = workbook.sheet_names();
        let sheet_name = match selected_sheet {
            Some(name) if names.iter().any(|candidate| candidate == name) => name,
            Some(name) => {
                return Err(format!(
                    "workbook has no sheet {name:?}; available sheets: {}",
                    names.join(", ")
                )
                .into());
            }
            None => names.first().ok_or("workbook has no worksheets")?,
        };
        let range = workbook.worksheet_range(sheet_name)?;
        let (first_row, first_column) = range
            .start()
            .ok_or_else(|| format!("workbook sheet {sheet_name:?} has no cells"))?;
        let rows = range
            .rows()
            .map(|row| csv::StringRecord::from(row.iter().map(cell_text).collect::<Vec<_>>()))
            .collect::<Vec<_>>();
        let width =
            first_column as usize + rows.iter().map(csv::StringRecord::len).max().unwrap_or(0);
        Ok(Self {
            rows,
            first_row: first_row as usize + 1,
            first_column: first_column as usize,
            width,
            csv_source: false,
        })
    }

    pub(super) fn width(&self) -> usize {
        self.width
    }

    pub(super) fn is_csv(&self) -> bool {
        self.csv_source
    }

    pub(super) fn last_row(&self) -> usize {
        if self.rows.is_empty() {
            0
        } else {
            self.first_row + self.rows.len() - 1
        }
    }

    pub(super) fn cell(&self, excel_row: usize, excel_column: usize) -> Option<&str> {
        let row = excel_row.checked_sub(self.first_row)?;
        let column = excel_column.checked_sub(self.first_column)?;
        self.rows.get(row)?.get(column)
    }

    pub(super) fn header_row(&self) -> csv::StringRecord {
        if self.first_row != 1 || self.rows.is_empty() {
            return csv::StringRecord::new();
        }
        if self.first_column == 0 {
            return self.rows[0].clone();
        }
        let mut values = vec![String::new(); self.first_column];
        values.extend(self.rows[0].iter().map(str::to_owned));
        csv::StringRecord::from(values)
    }
}

fn cell_text(value: &Data) -> String {
    match value {
        Data::DateTime(datetime) if datetime.is_datetime() => {
            let (year, month, day, hour, minute, second, millisecond) = datetime.to_ymd_hms_milli();
            if hour == 0 && minute == 0 && second == 0 && millisecond == 0 {
                format!("{year:04}-{month:02}-{day:02}")
            } else if millisecond == 0 {
                format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
            } else {
                format!(
                    "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{millisecond:03}"
                )
            }
        }
        Data::DateTimeIso(value) => value.replace('T', " "),
        value => value.to_string(),
    }
}
