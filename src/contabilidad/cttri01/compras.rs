use super::ventas::{Table, formula_value, number, round0};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const OUTPUT_FIELDS: [&str; 5] = [
    "LQ_DPERIODO",
    "LQ_DCODRUB",
    "LQ_DESCRIP",
    "LQ_DIMPMN",
    "LQ_DCOBSER",
];

pub fn calcular(
    period: &str,
    purchases_path: &Path,
    general_tables_path: &Path,
    formula_headers_path: &Path,
    formula_details_path: &Path,
    journal_details_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    super::validate_period(period)?;
    let purchases = Table::read(purchases_path)?;
    let general_tables = Table::read(general_tables_path)?;
    let formula_headers = Table::read(formula_headers_path)?;
    let formula_details = Table::read(formula_details_path)?;
    let journal_details = Table::read(journal_details_path)?;

    let casillas = calcular_bases(
        &purchases,
        &general_tables,
        period,
        &formula_headers,
        &formula_details,
        &journal_details,
    )?;

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(OUTPUT_FIELDS)?;
    for (code, label, amount) in casillas {
        let observation = label.get(..7).unwrap_or(label);
        let description = label.get(8..).unwrap_or("");
        let amount = if amount == 0.0 { 0.0 } else { amount };
        writer.write_record([
            period.to_owned(),
            format!("{code:03}"),
            description.to_owned(),
            format!("{amount:.5}"),
            observation.to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn calcular_bases(
    purchases: &Table,
    general_tables: &Table,
    period: &str,
    formula_headers: &Table,
    formula_details: &Table,
    journal_details: &Table,
) -> Result<Vec<(u16, &'static str, f64)>, Box<dyn Error>> {
    let fields = PurchaseFields::new(purchases)?;
    let column_code = general_tables.index("TCOD")?;
    let table_key = general_tables.index("TCLAVE")?;
    let description = general_tables.index("TDESCRI")?;
    let mut subjournal_classes = HashMap::<String, Vec<bool>>::new();
    for row in &general_tables.rows {
        if row[column_code].trim() != "53" || !row[table_key].trim_end().starts_with("SUB") {
            continue;
        }
        let subjournal = row[table_key]
            .chars()
            .take(4)
            .collect::<String>()
            .trim_end()
            .to_owned();
        let is_exempt = row[description].chars().nth(14) == Some('E');
        subjournal_classes
            .entry(subjournal)
            .or_default()
            .push(is_exempt);
    }

    let mut amounts = PurchaseAmounts::default();
    let mut ordered_rows = purchases.rows.iter().enumerate().collect::<Vec<_>>();
    ordered_rows.sort_by(|(_, left), (_, right)| {
        left[fields.document_type]
            .trim_end()
            .cmp(right[fields.document_type].trim_end())
            .then_with(|| {
                left[fields.serial]
                    .trim_end()
                    .cmp(right[fields.serial].trim_end())
            })
            .then_with(|| {
                left[fields.document_number]
                    .trim_end()
                    .cmp(right[fields.document_number].trim_end())
            })
    });

    for (index, row) in ordered_rows {
        let row_number = index + 2;
        let column_type = row[fields.column_type].trim();
        let igv_rate = number(row, fields.igv_rate, "CTCOMP", row_number, "VT_IGVPOR", 1.0)?;
        let igv = number(row, fields.igv, "CTCOMP", row_number, "VT_MNIGV", 0.0)?;
        let affected = number(row, fields.affected, "CTCOMP", row_number, "VT_MNAFEC", 0.0)?;
        let non_affected = number(
            row,
            fields.non_affected,
            "CTCOMP",
            row_number,
            "VT_MNINAF",
            0.0,
        )?;
        let subjournal = row[fields.subjournal].trim_end();
        let classes = subjournal_classes
            .get(subjournal)
            .map(Vec::as_slice)
            .unwrap_or(&[false]);

        for &is_exempt in classes {
            if igv_rate == 19.0 {
                if is_exempt {
                    if igv != 0.0 {
                        match column_type {
                            "1" => amounts.imported_exclusive_19 += affected,
                            "2" => amounts.imported_mixed_19 += affected,
                            _ => {}
                        }
                        if non_affected > 0.0 {
                            amounts.imported_non_taxed += non_affected;
                        }
                    } else {
                        amounts.imported_non_taxed += non_affected;
                    }
                } else if igv != 0.0 {
                    match column_type {
                        "1" => {
                            amounts.domestic_exclusive_19 += affected;
                        }
                        "2" => {
                            amounts.domestic_mixed_19 += affected;
                        }
                        _ => amounts.domestic_for_non_taxable_19 += affected,
                    }
                    if non_affected > 0.0 {
                        amounts.domestic_non_taxed += non_affected;
                    }
                } else {
                    amounts.domestic_non_taxed += non_affected;
                }
            } else if is_exempt {
                if igv != 0.0 {
                    match column_type {
                        "1" => amounts.imported_exclusive += affected,
                        "2" => amounts.imported_mixed += affected,
                        _ => amounts.imported_for_non_taxable += affected,
                    }
                    if non_affected > 0.0 {
                        amounts.imported_non_taxed += non_affected;
                    }
                } else {
                    amounts.imported_non_taxed += non_affected;
                }
            } else if igv != 0.0 {
                match column_type {
                    "1" => {
                        amounts.domestic_exclusive += affected;
                    }
                    "2" => {
                        amounts.domestic_mixed += affected;
                    }
                    _ => amounts.domestic_for_non_taxable += affected,
                }
                if non_affected > 0.0 {
                    amounts.domestic_non_taxed += non_affected;
                }
            } else {
                amounts.domestic_non_taxed += non_affected;
            }
        }
    }

    let mut casillas = vec![
        (400, "", round0(amounts.domestic_exclusive)),
        (402, "", round0(amounts.domestic_exclusive_19)),
        (152, "", 0.0),
        (153, "", 0.0),
        (410, "", round0(amounts.domestic_mixed)),
        (412, "", round0(amounts.domestic_mixed_19)),
        (174, "", 0.0),
        (175, "", 0.0),
        (
            113,
            "015 C 1 Nacionales - Destinadas a ventas no gravadas exclusivamente, Compras Netas",
            round0(amounts.domestic_for_non_taxable + amounts.domestic_for_non_taxable_19),
        ),
        (420, "", round0(amounts.imported_exclusive)),
        (422, "", round0(amounts.imported_exclusive_19)),
        (430, "", round0(amounts.imported_mixed)),
        (432, "", round0(amounts.imported_mixed_19)),
        (
            119,
            "018 C 1 Importaciones - Destinadas a ventas no gravadas exclusivamente, Compras Netas",
            round0(amounts.imported_for_non_taxable),
        ),
        (
            120,
            "019 C 1 No Gravadas - Internas, Compras Netas",
            round0(amounts.domestic_non_taxed),
        ),
        (
            122,
            "020 C 1 No Gravadas - Importadas, Compras Netas",
            round0(amounts.imported_non_taxed),
        ),
    ];

    for (code, label) in [
        (172, "022 C 1 CREDITO FISCAL ESPECIAL"),
        (169, "023 C 1 OTROS CREDITOS"),
        (182, "024 C 1 OTROS CREDITOS IVAP"),
    ] {
        let value = formula_value(
            period,
            code,
            formula_headers,
            formula_details,
            journal_details,
        )?;
        casillas.push((code, label, value));
    }
    Ok(casillas)
}

#[derive(Default)]
struct PurchaseAmounts {
    domestic_exclusive: f64,
    domestic_exclusive_19: f64,
    domestic_mixed: f64,
    domestic_mixed_19: f64,
    domestic_for_non_taxable: f64,
    domestic_for_non_taxable_19: f64,
    domestic_non_taxed: f64,
    imported_exclusive: f64,
    imported_exclusive_19: f64,
    imported_mixed: f64,
    imported_mixed_19: f64,
    imported_for_non_taxable: f64,
    imported_non_taxed: f64,
}

struct PurchaseFields {
    document_type: usize,
    serial: usize,
    document_number: usize,
    column_type: usize,
    igv_rate: usize,
    igv: usize,
    affected: usize,
    non_affected: usize,
    subjournal: usize,
}

impl PurchaseFields {
    fn new(table: &Table) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            document_type: table.index("VT_TIPDOC")?,
            serial: table.index("VT_SERDOC")?,
            document_number: table.index("VT_NUMDOC")?,
            column_type: table.index("VT_COLUM")?,
            igv_rate: table.index("VT_IGVPOR")?,
            igv: table.index("VT_MNIGV")?,
            affected: table.index("VT_MNAFEC")?,
            non_affected: table.index("VT_MNINAF")?,
            subjournal: table.index("VT_SUBDIA")?,
        })
    }
}
