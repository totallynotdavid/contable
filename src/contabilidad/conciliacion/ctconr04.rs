use crate::contabilidad::{
    conciliacion::estado,
    cuentas_bancos,
    importes::{cents, money},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const REPORT_HEADERS: [&str; 22] = [
    "record_type",
    "parity",
    "bank",
    "month",
    "run",
    "currency",
    "rubro",
    "rubro_name",
    "source",
    "movement_date",
    "statement",
    "document_type",
    "document_number",
    "side",
    "debit",
    "credit",
    "amount",
    "item_count",
    "match_result",
    "notes",
    "document_date",
    "statement_situation",
];

#[derive(Clone)]
struct PendingItem {
    bank: String,
    month: String,
    run: String,
    currency: String,
    rubric: &'static Rubric,
    source: &'static str,
    movement_date: String,
    document_date: String,
    statement: String,
    document_type: String,
    document_number: String,
    side: String,
    amount: i128,
    match_result: String,
    statement_situation: String,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
    count: usize,
}

struct Rubric {
    code: &'static str,
    name: &'static str,
}

const CHEQUES_PENDIENTES: Rubric = Rubric {
    code: "014",
    name: "Cheques girados pendientes de cobro",
};
const CHEQUES_NO_CONTABILIZADOS: Rubric = Rubric {
    code: "016",
    name: "Cheques cobrados no contabilizados en libros",
};
const CARGOS_NO_REGISTRADOS_BANCO: Rubric = Rubric {
    code: "024",
    name: "Notas de débito no registradas por el banco",
};
const CARGOS_NO_CONTABILIZADOS: Rubric = Rubric {
    code: "026",
    name: "Notas de débito no contabilizadas en libros",
};
const ABONOS_NO_REGISTRADOS_BANCO: Rubric = Rubric {
    code: "034",
    name: "Notas de abono o entregas no registradas por el banco",
};
const ABONOS_NO_CONTABILIZADOS: Rubric = Rubric {
    code: "036",
    name: "Notas de abono o entregas no contabilizadas en libros",
};
const CARGOS_CANCELADOS: Rubric = Rubric {
    code: "022",
    name: "Notas de débito o cargo canceladas",
};
const ABONOS_CANCELADOS: Rubric = Rubric {
    code: "032",
    name: "Notas de abono o entregas canceladas",
};

pub fn emitir(
    history_path: &Path,
    bank_accounts_path: &Path,
    currency: &str,
    bank_start: &str,
    bank_end: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_filters(currency, bank_start, bank_end)?;
    let history = estado::filas_historial(history_path)?;
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let mut latest_runs = BTreeMap::<String, (String, String)>::new();

    for row in history.iter().filter(|row| row[0] == "RUN") {
        latest_runs
            .entry(row[1].clone())
            .and_modify(|latest| {
                if (row[2].as_str(), row[3].as_str()) > (latest.0.as_str(), latest.1.as_str()) {
                    *latest = (row[2].clone(), row[3].clone());
                }
            })
            .or_insert_with(|| (row[2].clone(), row[3].clone()));
    }

    let mut items = BTreeMap::<(String, &'static str), Vec<PendingItem>>::new();
    for (bank, (month, run)) in latest_runs {
        if bank.as_str() < bank_start || bank.as_str() > bank_end {
            continue;
        }
        let bank_currency = currencies
            .get(&bank)
            .ok_or_else(|| format!("bank account {bank} is missing from the bank registry"))?;
        if !matches!(bank_currency.as_str(), "MN" | "US") {
            return Err(
                format!("bank account {bank} has invalid currency {bank_currency:?}").into(),
            );
        }
        if bank_currency != currency {
            continue;
        }

        for row in history.iter().filter(|row| {
            row[0] == "ROW"
                && row[1] == bank
                && row[2] == month
                && row[3] == run
                && row[21] == "PENDIENTE"
        }) {
            let (
                source,
                document_type,
                document_number,
                movement_date,
                document_date,
                side,
                amount,
                statement_situation,
            ) = match row[5].as_str() {
                "CONTABLE" => (
                    "contable",
                    row[17].as_str(),
                    row[18].clone(),
                    row[15].clone(),
                    row[19].clone(),
                    row[16].as_str(),
                    row[20].as_str(),
                    String::new(),
                ),
                "ESTADO" => (
                    "estado",
                    row[9].as_str(),
                    row[10].clone(),
                    row[7].clone(),
                    String::new(),
                    row[8].as_str(),
                    row[11].as_str(),
                    row[23].clone(),
                ),
                _ => return Err("pending history row has an unsupported source".into()),
            };
            let rubric = rubric(source, document_type)?;
            let item = PendingItem {
                bank: bank.clone(),
                month: month.clone(),
                run: run.clone(),
                currency: currency.to_owned(),
                rubric,
                source,
                movement_date,
                document_date,
                statement: row[4].clone(),
                document_type: document_type.to_owned(),
                document_number,
                side: side.to_owned(),
                amount: cents(amount)?,
                match_result: row[22].clone(),
                statement_situation,
            };
            items
                .entry((bank.clone(), rubric.code))
                .or_default()
                .push(item);
        }
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    let mut criteria = blank_row();
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[5] = currency.to_owned();
    criteria[19] = format!(
        "bank_range={bank_start}..{bank_end}; latest definitive run per bank; common categories use Table 16 and source/document type; history omits descriptions and rubric assignments and cannot distinguish canceled cheques (012) or manual regularizations (092)."
    );
    writer.write_record(criteria)?;

    let mut bank_totals = BTreeMap::<String, Totals>::new();
    for ((bank, _), rows) in items.iter_mut() {
        rows.sort_by(|left, right| {
            (
                left.movement_date.as_str(),
                left.document_type.as_str(),
                left.document_number.as_str(),
            )
                .cmp(&(
                    right.movement_date.as_str(),
                    right.document_type.as_str(),
                    right.document_number.as_str(),
                ))
        });
        let first = rows
            .first()
            .expect("group contains at least one row")
            .clone();
        let mut totals = Totals::default();
        for item in rows.iter() {
            add_total(&mut totals, &item.side, item.amount)?;
            add_total(
                bank_totals.entry(bank.to_owned()).or_default(),
                &item.side,
                item.amount,
            )?;
            writer.write_record(detail_row(item))?;
        }
        writer.write_record(total_row("subtotal", &first, &totals))?;
    }

    for (bank, totals) in bank_totals {
        let mut total = blank_row();
        total[0] = "bank_total".to_owned();
        total[1] = "partial".to_owned();
        total[2] = bank.clone();
        total[5] = currency.to_owned();
        total[7] = "Total banco".to_owned();
        total[14] = money(totals.debit);
        total[15] = money(totals.credit);
        total[17] = totals.count.to_string();
        writer.write_record(total)?;
    }
    writer.flush()?;
    Ok(())
}

fn rubric(source: &str, document_type: &str) -> Result<&'static Rubric, Box<dyn Error>> {
    let rubric = match (source, document_type) {
        ("contable", "CH") => &CHEQUES_PENDIENTES,
        ("estado", "CH") => &CHEQUES_NO_CONTABILIZADOS,
        ("contable", "ND") => &CARGOS_NO_REGISTRADOS_BANCO,
        ("estado", "ND") => &CARGOS_NO_CONTABILIZADOS,
        ("contable", "NA" | "EN") => &ABONOS_NO_REGISTRADOS_BANCO,
        ("estado", "NA" | "EN") => &ABONOS_NO_CONTABILIZADOS,
        (_, "XC") => &CARGOS_CANCELADOS,
        (_, "XA") => &ABONOS_CANCELADOS,
        _ => {
            return Err(format!(
                "no recovered Table 16 category for pending {source} document type {document_type:?}"
            )
            .into());
        }
    };
    Ok(rubric)
}

fn validate_filters(
    currency: &str,
    bank_start: &str,
    bank_end: &str,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if bank_start.is_empty() || bank_end.is_empty() || bank_start > bank_end {
        return Err("bank range must be nonempty and ordered".into());
    }
    Ok(())
}

fn add_total(totals: &mut Totals, side: &str, amount: i128) -> Result<(), Box<dyn Error>> {
    let target = match side {
        "D" => &mut totals.debit,
        "H" => &mut totals.credit,
        _ => return Err(format!("unsupported pending movement side {side:?}").into()),
    };
    *target = target
        .checked_add(amount)
        .ok_or("CTCONR04 amount total overflow")?;
    totals.count += 1;
    Ok(())
}

fn blank_row() -> Vec<String> {
    vec![String::new(); REPORT_HEADERS.len()]
}

fn detail_row(item: &PendingItem) -> Vec<String> {
    let mut row = blank_row();
    row[0] = "detail".to_owned();
    row[1] = "partial".to_owned();
    row[2] = item.bank.clone();
    row[3] = item.month.clone();
    row[4] = item.run.clone();
    row[5] = item.currency.clone();
    row[6] = item.rubric.code.to_owned();
    row[7] = item.rubric.name.to_owned();
    row[8] = item.source.to_owned();
    row[9] = item.movement_date.clone();
    row[10] = item.statement.clone();
    row[11] = item.document_type.clone();
    row[12] = item.document_number.clone();
    row[13] = item.side.clone();
    row[14] = if item.side == "D" {
        money(item.amount)
    } else {
        money(0)
    };
    row[15] = if item.side == "H" {
        money(item.amount)
    } else {
        money(0)
    };
    row[16] = money(item.amount);
    row[18] = item.match_result.clone();
    row[20] = item.document_date.clone();
    row[21] = item.statement_situation.clone();
    row
}

fn total_row(record_type: &str, item: &PendingItem, totals: &Totals) -> Vec<String> {
    let mut row = blank_row();
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = item.bank.clone();
    row[3] = item.month.clone();
    row[4] = item.run.clone();
    row[5] = item.currency.clone();
    row[6] = item.rubric.code.to_owned();
    row[7] = format!("Total {}", item.rubric.name);
    row[14] = money(totals.debit);
    row[15] = money(totals.credit);
    row[17] = totals.count.to_string();
    row
}
