use crate::{
    contabilidad::{
        comprobantes,
        conciliacion::{estado, estados_cuenta, movimientos_contables},
        tipos_documento,
    },
    vouchers::{cents, money},
};
use std::{collections::HashMap, error::Error, io::Write, path::Path};

const HEADERS: [&str; 8] = [
    "bank",
    "document_date",
    "document",
    "voucher_date",
    "currency",
    "side",
    "amount",
    "situation",
];

type MovementKey = (String, String, String, String, String);
type StatementMovementKey = (String, String, String);

struct Movement {
    bank: String,
    document_date: String,
    document: String,
    voucher_date: String,
    currency: String,
    side: String,
    amount: i128,
    subjournal: String,
    voucher: String,
    sequence: String,
}

impl Movement {
    fn key(&self) -> MovementKey {
        (
            self.bank.clone(),
            self.voucher_date.clone(),
            self.subjournal.clone(),
            self.voucher.clone(),
            self.sequence.clone(),
        )
    }

    fn sort_key(&self) -> (&str, &str, &str, &str, &str) {
        (
            &self.bank,
            &self.voucher_date,
            &self.subjournal,
            &self.voucher,
            &self.sequence,
        )
    }

    fn write(
        &self,
        situation: &str,
        writer: &mut csv::Writer<impl Write>,
    ) -> Result<(), csv::Error> {
        writer.write_record([
            self.bank.as_str(),
            self.document_date.as_str(),
            self.document.as_str(),
            self.voucher_date.as_str(),
            self.currency.as_str(),
            self.side.as_str(),
            &money(self.amount),
            situation,
        ])
    }
}

pub fn movimiento_contable_banco(
    movements_path: &Path,
    history_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let history = estado::filas_historial(history_path)?;
    let situations = latest_situations(&history);
    let mut movements = load_movements(movements_path)?;
    movements.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));

    let query = query.trim().to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for movement in movements {
        let situation = if situations
            .get(&movement.key())
            .is_some_and(|status| status == "CANCELADO")
        {
            "C"
        } else {
            "P"
        };
        let row = [
            movement.bank.as_str(),
            movement.document_date.as_str(),
            movement.document.as_str(),
            movement.voucher_date.as_str(),
            movement.currency.as_str(),
            movement.side.as_str(),
            &money(movement.amount),
            situation,
        ];
        if !query.is_empty() && !row.join(" ").to_lowercase().contains(query.as_str()) {
            continue;
        }
        movement.write(situation, &mut writer)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn movimientos_estado_banco(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    movements_path: &Path,
    history_path: &Path,
    query: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let history = estado::filas_historial(history_path)?;
    let situations = latest_statement_situations(&history);
    let movements = estados_cuenta::movements_for_query(
        bank_accounts_path,
        document_types_path,
        statements_path,
        movements_path,
    )?;
    let query = query.trim().to_lowercase();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "bank",
        "statement",
        "item",
        "date",
        "document",
        "situation",
        "side",
        "amount",
    ])?;
    for movement in movements {
        let key = (
            movement.bank.clone(),
            movement.statement.clone(),
            canonical_item(&movement.item)
                .ok_or("validated statement movement has an invalid item")?,
        );
        let situation = if situations
            .get(&key)
            .is_some_and(|status| status == "CANCELADO")
        {
            "C"
        } else {
            "P"
        };
        let row = [
            movement.bank.as_str(),
            movement.statement.as_str(),
            movement.item.as_str(),
            movement.date.as_str(),
            movement.document.as_str(),
            situation,
            movement.side.as_str(),
            &money(movement.amount),
        ];
        if !query.is_empty() && !row.join(" ").to_lowercase().contains(query.as_str()) {
            continue;
        }
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

fn latest_situations(history: &[Vec<String>]) -> HashMap<MovementKey, String> {
    let mut situations: HashMap<MovementKey, ((String, String), String)> = HashMap::new();
    for row in history.iter().filter(|row| row[0] == "ROW") {
        if row[5] != "CONTABLE" && row[5] != "CONCILIADO" {
            continue;
        }
        let key = (
            row[1].clone(),
            row[15].clone(),
            row[12].clone(),
            row[13].clone(),
            row[14].clone(),
        );
        let run = (row[2].clone(), row[3].clone());
        situations
            .entry(key)
            .and_modify(|latest| {
                if run > latest.0 {
                    *latest = (run.clone(), row[21].clone());
                }
            })
            .or_insert((run, row[21].clone()));
    }
    situations
        .into_iter()
        .map(|(key, (_, status))| (key, status))
        .collect()
}

fn latest_statement_situations(history: &[Vec<String>]) -> HashMap<StatementMovementKey, String> {
    let mut situations: HashMap<StatementMovementKey, ((String, String), String)> = HashMap::new();
    for row in history
        .iter()
        .filter(|row| row[0] == "ROW" && matches!(row[5].as_str(), "ESTADO" | "CONCILIADO"))
    {
        let Some(key) = statement_movement_key(row) else {
            continue;
        };
        let run = (row[2].clone(), row[3].clone());
        situations
            .entry(key)
            .and_modify(|latest| {
                if run > latest.0 {
                    *latest = (run.clone(), row[21].clone());
                }
            })
            .or_insert((run, row[21].clone()));
    }
    situations
        .into_iter()
        .map(|(key, (_, status))| (key, status))
        .collect()
}

fn statement_movement_key(row: &[String]) -> Option<StatementMovementKey> {
    let item = row[6].strip_prefix("CF:");
    let (statement, item) = if let Some(carried) = item {
        let mut fields = carried.splitn(3, ':');
        let _month = fields.next()?;
        (fields.next()?, fields.next()?)
    } else {
        (row[4].as_str(), row[6].as_str())
    };
    Some((row[1].clone(), statement.to_owned(), canonical_item(item)?))
}

fn canonical_item(item: &str) -> Option<String> {
    item.parse::<u32>()
        .ok()
        .filter(|number| *number > 0)
        .map(|number| number.to_string())
}

fn load_movements(path: &Path) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(movimientos_contables::HEADERS) {
        return Err("invalid accounting bank movement columns".into());
    }

    let mut movements = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != movimientos_contables::HEADERS.len() {
            return Err(format!("row {row_number}: invalid accounting bank movement width").into());
        }
        if row[0].is_empty()
            || row[3].is_empty()
            || row[4].is_empty()
            || row[5].is_empty()
            || row[6].is_empty()
            || row[10].is_empty()
        {
            return Err(
                format!("row {row_number}: accounting bank movement key is incomplete").into(),
            );
        }
        let month = row.get(1).expect("validated movement width");
        let voucher_date = row.get(2).expect("validated movement width");
        let document_type = row.get(9).expect("validated movement width");
        if !valid_month(month)
            || !comprobantes::valid_date(voucher_date)
            || voucher_date.get(..7) != Some(month)
        {
            return Err(format!("row {row_number}: invalid accounting bank movement date").into());
        }
        if !row[11].is_empty() && !comprobantes::valid_date(&row[11]) {
            return Err(format!("row {row_number}: invalid document date").into());
        }
        if !matches!(row.get(7), Some("MN" | "US")) {
            return Err(format!("row {row_number}: invalid currency").into());
        }
        if !matches!(row.get(8), Some("D" | "H")) {
            return Err(format!("row {row_number}: invalid accounting side").into());
        }
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&document_type) {
            return Err(format!("row {row_number}: invalid bank document type").into());
        }
        let amount = cents(&row[12])
            .map_err(|error| format!("row {row_number}: invalid amount: {error}"))?;
        if amount <= 0 {
            return Err(format!("row {row_number}: amount must be greater than zero").into());
        }

        movements.push(Movement {
            bank: row[0].to_owned(),
            document_date: row[11].to_owned(),
            document: format!("{}-{}", &row[9], &row[10]),
            voucher_date: row[2].to_owned(),
            currency: row[7].to_owned(),
            side: row[8].to_owned(),
            amount,
            subjournal: row[3].to_owned(),
            voucher: row[4].to_owned(),
            sequence: row[5].to_owned(),
        });
    }
    Ok(movements)
}

fn valid_month(month: &str) -> bool {
    month.len() == 7
        && month.as_bytes().get(4) == Some(&b'-')
        && comprobantes::valid_date(&format!("{month}-01"))
}
