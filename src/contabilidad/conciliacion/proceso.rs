use crate::{
    contabilidad::{
        comprobantes,
        conciliacion::{carga_inicial, estados_cuenta, movimientos_contables},
        cuentas_bancos, tipos_documento,
    },
    vouchers::{cents, money},
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    fs,
    io::{self, Write},
    path::Path,
};

pub(super) const REPORT_HEADERS: [&str; 21] = [
    "bank",
    "statement",
    "row_type",
    "statement_item",
    "statement_date",
    "statement_side",
    "statement_document_type",
    "statement_document_number",
    "statement_amount",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
    "accounting_date",
    "accounting_side",
    "accounting_document_type",
    "accounting_document_number",
    "accounting_document_date",
    "accounting_amount",
    "status",
    "match_result",
    "statement_situation",
];

pub(super) const MANUAL_PAIR_HEADERS: [&str; 6] = [
    "bank",
    "statement",
    "statement_item",
    "accounting_subjournal",
    "accounting_voucher",
    "accounting_sequence",
];

pub(super) struct StatementMovement {
    pub(super) item: String,
    pub(super) date: String,
    pub(super) side: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) amount: i128,
    pub(super) situation: String,
}

pub(super) struct AccountingMovement {
    pub(super) subjournal: String,
    pub(super) voucher: String,
    pub(super) sequence: String,
    pub(super) date: String,
    pub(super) side: String,
    pub(super) document_type: String,
    pub(super) document_number: String,
    pub(super) document_date: String,
    pub(super) amount: i128,
}

struct AutomaticMatches {
    statement_matches: Vec<Option<usize>>,
    accounting_matched: Vec<bool>,
    statement_candidates: Vec<Vec<usize>>,
    accounting_candidates: Vec<Vec<usize>>,
}

#[derive(Hash, Eq, PartialEq)]
enum MatchKey {
    Cheque {
        side: String,
        digits: String,
        amount: i128,
    },
    OtherDocument {
        side: String,
        document_type: String,
        date: String,
        amount: i128,
    },
}

#[derive(Clone, Copy)]
enum DateMatchMode {
    Month,
    Exact,
}

impl DateMatchMode {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "1" => Ok(Self::Month),
            "2" => Ok(Self::Exact),
            _ => Err("date match mode must be 1 (month) or 2 (exact date)".into()),
        }
    }

    fn date_key(self, date: &str) -> Option<String> {
        match self {
            Self::Month => date.get(..7).map(str::to_owned),
            Self::Exact if !date.is_empty() => Some(date.to_owned()),
            Self::Exact => None,
        }
    }
}

impl StatementMovement {
    fn match_key(&self, date_mode: DateMatchMode) -> Option<MatchKey> {
        if self.document_type == "CH" {
            Some(MatchKey::Cheque {
                side: self.side.clone(),
                digits: last_four_digits(&self.document_number)?.to_owned(),
                amount: self.amount,
            })
        } else {
            Some(MatchKey::OtherDocument {
                side: self.side.clone(),
                document_type: self.document_type.clone(),
                date: date_mode.date_key(&self.date)?,
                amount: self.amount,
            })
        }
    }

    fn write(
        &self,
        bank: &str,
        statement: &str,
        account: Option<&AccountingMovement>,
        status: &str,
        result: &str,
        writer: &mut csv::Writer<impl Write>,
    ) -> Result<(), csv::Error> {
        let (
            subjournal,
            voucher,
            sequence,
            date,
            side,
            document_type,
            document_number,
            document_date,
            amount,
        ) = account.map_or(
            ("", "", "", "", "", "", "", "", String::new()),
            |movement| {
                (
                    movement.subjournal.as_str(),
                    movement.voucher.as_str(),
                    movement.sequence.as_str(),
                    movement.date.as_str(),
                    movement.side.as_str(),
                    movement.document_type.as_str(),
                    movement.document_number.as_str(),
                    movement.document_date.as_str(),
                    money(movement.amount),
                )
            },
        );
        writer.write_record([
            bank,
            statement,
            if account.is_some() {
                "CONCILIADO"
            } else {
                "ESTADO"
            },
            self.item.as_str(),
            self.date.as_str(),
            self.side.as_str(),
            self.document_type.as_str(),
            self.document_number.as_str(),
            &money(self.amount),
            subjournal,
            voucher,
            sequence,
            date,
            side,
            document_type,
            document_number,
            document_date,
            &amount,
            status,
            result,
            self.situation.as_str(),
        ])
    }
}

impl AccountingMovement {
    fn match_key(&self, date_mode: DateMatchMode) -> Option<MatchKey> {
        if self.document_type == "CH" {
            Some(MatchKey::Cheque {
                side: self.side.clone(),
                digits: last_four_digits(&self.document_number)?.to_owned(),
                amount: self.amount,
            })
        } else if self.document_date.is_empty() {
            None
        } else {
            Some(MatchKey::OtherDocument {
                side: self.side.clone(),
                document_type: self.document_type.clone(),
                date: date_mode.date_key(&self.document_date)?,
                amount: self.amount,
            })
        }
    }

    fn write_pending(
        &self,
        bank: &str,
        statement: &str,
        result: &str,
        writer: &mut csv::Writer<impl Write>,
    ) -> Result<(), csv::Error> {
        writer.write_record([
            bank,
            statement,
            "CONTABLE",
            "",
            "",
            "",
            "",
            "",
            "",
            self.subjournal.as_str(),
            self.voucher.as_str(),
            self.sequence.as_str(),
            self.date.as_str(),
            self.side.as_str(),
            self.document_type.as_str(),
            self.document_number.as_str(),
            self.document_date.as_str(),
            &money(self.amount),
            "PENDIENTE",
            result,
            "",
        ])
    }
}

fn automatic_matches(
    statement_movements: &[StatementMovement],
    accounting_movements: &[AccountingMovement],
    excluded_statements: &[bool],
    excluded_accounting: &[bool],
    date_mode: DateMatchMode,
) -> AutomaticMatches {
    let mut account_index: HashMap<MatchKey, Vec<usize>> = HashMap::new();
    for (index, movement) in accounting_movements.iter().enumerate() {
        if excluded_accounting[index] {
            continue;
        }
        if let Some(key) = movement.match_key(date_mode) {
            account_index.entry(key).or_default().push(index);
        }
    }

    let mut statement_candidates = vec![Vec::new(); statement_movements.len()];
    let mut accounting_candidates = vec![Vec::new(); accounting_movements.len()];
    for (statement_index, movement) in statement_movements.iter().enumerate() {
        if excluded_statements[statement_index] {
            continue;
        }
        if let Some(key) = movement.match_key(date_mode) {
            if let Some(candidates) = account_index.get(&key) {
                for accounting_index in candidates {
                    statement_candidates[statement_index].push(*accounting_index);
                    accounting_candidates[*accounting_index].push(statement_index);
                }
            }
        }
    }

    let mut statement_matches = vec![None; statement_movements.len()];
    let mut accounting_matched = vec![false; accounting_movements.len()];
    for (statement_index, candidates) in statement_candidates.iter().enumerate() {
        if let [accounting_index] = candidates.as_slice() {
            if accounting_candidates[*accounting_index].len() == 1 {
                statement_matches[statement_index] = Some(*accounting_index);
                accounting_matched[*accounting_index] = true;
            }
        }
    }

    AutomaticMatches {
        statement_matches,
        accounting_matched,
        statement_candidates,
        accounting_candidates,
    }
}

fn last_four_digits(value: &str) -> Option<&str> {
    if value.len() < 4 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(&value[value.len() - 4..])
}

fn load_statement_movements(
    path: &Path,
    bank: &str,
    statement: &str,
    document_sides: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<StatementMovement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let situation_index = if headers.iter().eq(estados_cuenta::MOVEMENT_HEADERS) {
        Some(8)
    } else if headers.iter().eq(estados_cuenta::LEGACY_MOVEMENT_HEADERS) {
        None
    } else {
        return Err("invalid bank statement movement columns".into());
    };
    let mut movements = Vec::new();
    for row in reader.records() {
        let row = row?;
        if &row[0] != bank || &row[1] != statement {
            continue;
        }
        let side = document_sides
            .get(&row[5])
            .ok_or_else(|| format!("missing Table 15 document type {}", &row[5]))?
            .clone();
        let amount =
            cents(&row[7]).map_err(|error| format!("invalid statement amount: {error}"))?;
        movements.push(StatementMovement {
            item: row[2].to_owned(),
            date: row[3].to_owned(),
            side,
            document_type: row[5].to_owned(),
            document_number: row[6].to_owned(),
            amount,
            situation: situation_index
                .map(|index| row[index].to_owned())
                .unwrap_or_else(|| "P".to_owned()),
        });
    }
    Ok(movements)
}

fn load_accounting_movements(
    path: &Path,
    bank: &str,
    month: &str,
    currency: &str,
    document_sides: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<AccountingMovement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(movimientos_contables::HEADERS) {
        return Err("invalid accounting bank movement columns".into());
    }
    let mut movements = Vec::new();
    let mut seen_keys = HashSet::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if &row[0] != bank || &row[1] != month {
            continue;
        }
        let row_number = index + 2;
        if !comprobantes::valid_date(&row[2]) || &row[2][..7] != month {
            return Err(format!("row {row_number}: invalid accounting voucher date").into());
        }
        if &row[7] != currency {
            return Err(format!(
                "row {row_number}: accounting bank movement currency {} differs from statement currency {currency}",
                &row[7]
            )
            .into());
        }
        if &row[8] != "D" && &row[8] != "H" {
            return Err(format!("row {row_number}: invalid accounting bank side").into());
        }
        let document_side = document_sides.get(&row[9]).ok_or_else(|| {
            format!(
                "row {row_number}: unknown Table 15 document type {}",
                &row[9]
            )
        })?;
        if document_side.as_str() != &row[8] {
            return Err(format!(
                "row {row_number}: accounting side differs from Table 15 side for {}",
                &row[9]
            )
            .into());
        }
        if row[10].is_empty() {
            return Err(format!("row {row_number}: accounting document number is required").into());
        }
        if !row[11].is_empty() && !comprobantes::valid_date(&row[11]) {
            return Err(format!("row {row_number}: invalid accounting document date").into());
        }
        let amount = cents(&row[12])
            .map_err(|error| format!("row {row_number}: invalid accounting amount: {error}"))?;
        if amount <= 0 {
            return Err(format!("row {row_number}: accounting amount must be positive").into());
        }
        if !tipos_documento::BANK_RECONCILIATION_DOCUMENTS.contains(&&row[9]) {
            return Err(format!(
                "row {row_number}: unsupported bank document type {}",
                &row[9]
            )
            .into());
        }
        let key = (
            row[2].to_owned(),
            row[3].to_owned(),
            row[4].to_owned(),
            row[5].to_owned(),
        );
        if !seen_keys.insert(key) {
            return Err(format!("row {row_number}: duplicate accounting movement key").into());
        }
        movements.push(AccountingMovement {
            date: row[2].to_owned(),
            subjournal: row[3].to_owned(),
            voucher: row[4].to_owned(),
            sequence: row[5].to_owned(),
            side: row[8].to_owned(),
            document_type: row[9].to_owned(),
            document_number: row[10].to_owned(),
            document_date: row[11].to_owned(),
            amount,
        });
    }
    Ok(movements)
}

fn load_manual_pairs(
    path: &Path,
    bank: &str,
    statement: &str,
    statement_movements: &[StatementMovement],
    accounting_movements: &[AccountingMovement],
    automatic_statement_matches: &[Option<usize>],
    automatic_accounting_matched: &[bool],
) -> Result<Vec<Option<usize>>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(MANUAL_PAIR_HEADERS) {
        return Err("invalid manual reconciliation pair columns".into());
    }
    let statement_index: HashMap<&str, usize> = statement_movements
        .iter()
        .enumerate()
        .map(|(index, movement)| (movement.item.as_str(), index))
        .collect();
    let mut accounting_index: HashMap<(&str, &str, &str), Vec<usize>> = HashMap::new();
    for (index, movement) in accounting_movements.iter().enumerate() {
        accounting_index
            .entry((
                movement.subjournal.as_str(),
                movement.voucher.as_str(),
                movement.sequence.as_str(),
            ))
            .or_default()
            .push(index);
    }
    let mut pairs = vec![None; statement_movements.len()];
    let mut accounting_paired = vec![false; accounting_movements.len()];
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if &row[0] != bank || &row[1] != statement {
            return Err(format!(
                "row {row_number}: manual pair statement {}/{} differs from selected statement {bank}/{statement}",
                &row[0], &row[1]
            )
            .into());
        }
        let statement_movement = *statement_index.get(&row[2]).ok_or_else(|| {
            format!(
                "row {row_number}: statement item {} is not in statement {bank}/{statement}",
                &row[2]
            )
        })?;
        let selector = format!("{}/{}/{}", &row[3], &row[4], &row[5]);
        let accounting_movement = match accounting_index
            .get(&(&row[3], &row[4], &row[5]))
            .map(Vec::as_slice)
        {
            Some([accounting_movement]) => *accounting_movement,
            Some([_, _, ..]) => {
                return Err(format!(
                    "row {row_number}: accounting movement {selector} matches more than one movement"
                )
                .into());
            }
            _ => {
                return Err(format!(
                    "row {row_number}: accounting movement {selector} is not a bank {bank} movement in the statement month"
                )
                .into());
            }
        };
        if pairs[statement_movement].is_some() {
            return Err(format!(
                "row {row_number}: statement item {} appears in more than one manual pair",
                &row[2]
            )
            .into());
        }
        if accounting_paired[accounting_movement] {
            return Err(format!(
                "row {row_number}: accounting movement {selector} appears in more than one manual pair"
            )
            .into());
        }
        if automatic_statement_matches[statement_movement].is_some()
            || automatic_accounting_matched[accounting_movement]
        {
            return Err(format!(
                "row {row_number}: manual pair selects a movement already matched automatically"
            )
            .into());
        }
        let statement_row = &statement_movements[statement_movement];
        let accounting_row = &accounting_movements[accounting_movement];
        if statement_row.side != accounting_row.side {
            return Err(format!(
                "row {row_number}: statement side {} differs from accounting side {}",
                statement_row.side, accounting_row.side
            )
            .into());
        }
        if statement_row.amount != accounting_row.amount {
            return Err(format!(
                "row {row_number}: statement amount {} differs from accounting amount {}",
                money(statement_row.amount),
                money(accounting_row.amount)
            )
            .into());
        }
        pairs[statement_movement] = Some(accounting_movement);
        accounting_paired[accounting_movement] = true;
    }
    Ok(pairs)
}

fn previous_month(month: &str) -> Result<String, Box<dyn Error>> {
    let year = month[..4].parse::<u32>()?;
    let month_number = month[5..].parse::<u32>()?;
    if month_number == 1 {
        let previous_year = year
            .checked_sub(1)
            .filter(|year| *year > 0)
            .ok_or("initial reconciliation date precedes the supported calendar")?;
        Ok(format!("{previous_year:04}-12"))
    } else {
        Ok(format!("{year:04}-{:02}", month_number - 1))
    }
}

fn initial_movements(
    bank_accounts_path: &Path,
    initial_entries_path: &Path,
    bank: &str,
    month: &str,
    currency: &str,
    document_sides: &std::collections::BTreeMap<String, String>,
) -> Result<Vec<AccountingMovement>, Box<dyn Error>> {
    let entries = carga_inicial::para_comparar(initial_entries_path, bank)?;
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let (ledger_account, bank_currency) = cuentas_bancos::ledger_account(bank_accounts_path, bank)?
        .ok_or_else(|| format!("unknown bank account {bank}"))?;
    if ledger_account.is_empty() {
        return Err(format!("bank account {bank} has no ledger account").into());
    }
    if bank_currency != currency {
        return Err(
            format!("bank account {bank} currency differs from the selected statement").into(),
        );
    }

    let expected_month = previous_month(month)?;
    let mut movements = Vec::with_capacity(entries.len());
    for movement in entries {
        if movement.date.get(..7) != Some(expected_month.as_str()) {
            return Err(format!(
                "initial reconciliation entries for bank {bank} must be dated in {expected_month}"
            )
            .into());
        }
        if movement.account != ledger_account || movement.currency != currency {
            return Err(format!(
                "initial reconciliation entry {}/{} does not match bank {bank} account and currency",
                movement.voucher, movement.sequence
            )
            .into());
        }
        let side = document_sides.get(&movement.document_type).ok_or_else(|| {
            format!(
                "initial reconciliation entry uses unknown Table 15 document type {}",
                movement.document_type
            )
        })?;
        if side != &movement.side
            || !tipos_documento::BANK_RECONCILIATION_DOCUMENTS
                .contains(&movement.document_type.as_str())
        {
            return Err(format!(
                "initial reconciliation entry has an invalid Table 15 type or side for {}",
                movement.document_type
            )
            .into());
        }
        movements.push(AccountingMovement {
            subjournal: "90".to_owned(),
            voucher: movement.voucher,
            sequence: movement.sequence,
            date: movement.date,
            side: movement.side,
            document_type: movement.document_type,
            document_number: movement.document_number,
            document_date: movement.document_date,
            amount: movement.amount,
        });
    }
    Ok(movements)
}

fn append_prior_movements(
    bank_accounts_path: &Path,
    history_path: &Path,
    initial_entries_path: Option<&Path>,
    bank: &str,
    month: &str,
    currency: &str,
    document_sides: &std::collections::BTreeMap<String, String>,
    statement_movements: &mut Vec<StatementMovement>,
    accounting_movements: &mut Vec<AccountingMovement>,
) -> Result<(), Box<dyn Error>> {
    let prior = super::estado::pendientes(history_path, bank, month)?;
    let carried_statements = prior.statements;
    let mut carried_accounting = prior.accounting;
    if !prior.has_definitive_run {
        if let Some(path) = initial_entries_path {
            carried_accounting.extend(initial_movements(
                bank_accounts_path,
                path,
                bank,
                month,
                currency,
                document_sides,
            )?);
        }
    }
    for movement in &carried_statements {
        let side = document_sides.get(&movement.document_type).ok_or_else(|| {
            format!(
                "carried statement uses unknown Table 15 document type {}",
                movement.document_type
            )
        })?;
        if side != &movement.side
            || !tipos_documento::BANK_RECONCILIATION_DOCUMENTS
                .contains(&movement.document_type.as_str())
        {
            return Err(format!(
                "carried statement has an invalid Table 15 type or side for {}",
                movement.document_type
            )
            .into());
        }
    }
    for movement in &carried_accounting {
        let side = document_sides.get(&movement.document_type).ok_or_else(|| {
            format!(
                "carried accounting movement uses unknown Table 15 document type {}",
                movement.document_type
            )
        })?;
        if side != &movement.side
            || !tipos_documento::BANK_RECONCILIATION_DOCUMENTS
                .contains(&movement.document_type.as_str())
        {
            return Err(format!(
                "carried accounting movement has an invalid Table 15 type or side for {}",
                movement.document_type
            )
            .into());
        }
    }
    if statement_movements
        .iter()
        .any(|movement| movement.item.starts_with("CF:"))
    {
        return Err(
            "statement item identifiers beginning CF: are reserved for carried items".into(),
        );
    }
    let mut statement_items = HashSet::new();
    if statement_movements
        .iter()
        .chain(&carried_statements)
        .any(|movement| !statement_items.insert(movement.item.as_str()))
    {
        return Err(
            "statement item identifiers must be unique across current and carried movements".into(),
        );
    }
    statement_movements.extend(carried_statements);
    accounting_movements.extend(carried_accounting);
    Ok(())
}

pub(super) fn comparar(
    bank_accounts_path: &Path,
    document_types_path: &Path,
    statements_path: &Path,
    statement_movements_path: &Path,
    accounting_movements_path: &Path,
    bank: &str,
    statement_number: &str,
    manual_pairs_path: Option<&Path>,
    history_path: Option<&Path>,
    initial_entries_path: Option<&Path>,
    date_mode: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let date_mode = DateMatchMode::parse(date_mode)?;
    if !estados_cuenta::verificar(
        bank_accounts_path,
        document_types_path,
        statements_path,
        statement_movements_path,
        io::sink(),
    )? {
        return Err("bank statement totals do not match their movements".into());
    }
    let (month, currency) =
        periodo_statement(bank_accounts_path, statements_path, bank, statement_number)?;
    if statement_number.parse::<u32>()? < 100 {
        return Err("initial statements do not have monthly reconciliation movements".into());
    }
    let document_sides = tipos_documento::load_bank_sides(document_types_path)?;
    let mut statement_movements = load_statement_movements(
        statement_movements_path,
        bank,
        statement_number,
        &document_sides,
    )?;
    let mut accounting_movements = load_accounting_movements(
        accounting_movements_path,
        bank,
        &month,
        &currency,
        &document_sides,
    )?;
    if initial_entries_path.is_some() && history_path.is_none() {
        return Err("initial reconciliation entries require a history CSV".into());
    }
    if let Some(path) = history_path {
        append_prior_movements(
            bank_accounts_path,
            path,
            initial_entries_path,
            bank,
            &month,
            &currency,
            &document_sides,
            &mut statement_movements,
            &mut accounting_movements,
        )?;
    }

    let manual_required_statements: Vec<bool> = statement_movements
        .iter()
        .map(|movement| movement.situation == "R")
        .collect();
    let no_excluded_accounting = vec![false; accounting_movements.len()];
    let automatic_before_manual = automatic_matches(
        &statement_movements,
        &accounting_movements,
        &manual_required_statements,
        &no_excluded_accounting,
        date_mode,
    );
    let manual_pairs = match manual_pairs_path {
        Some(path) => load_manual_pairs(
            path,
            bank,
            statement_number,
            &statement_movements,
            &accounting_movements,
            &automatic_before_manual.statement_matches,
            &automatic_before_manual.accounting_matched,
        )?,
        None => vec![None; statement_movements.len()],
    };
    let manual_statement_matches: Vec<bool> = manual_pairs.iter().map(Option::is_some).collect();
    let automatic_exclusions: Vec<bool> = manual_statement_matches
        .iter()
        .zip(&manual_required_statements)
        .map(|(paired, manual_required)| *paired || *manual_required)
        .collect();
    let mut accounting_matched = vec![false; accounting_movements.len()];
    for accounting_index in manual_pairs.iter().flatten() {
        accounting_matched[*accounting_index] = true;
    }
    let automatic_after_manual = automatic_matches(
        &statement_movements,
        &accounting_movements,
        &automatic_exclusions,
        &accounting_matched,
        date_mode,
    );
    for (index, matched) in automatic_after_manual.accounting_matched.iter().enumerate() {
        accounting_matched[index] |= matched;
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(REPORT_HEADERS)?;
    for (index, movement) in statement_movements.iter().enumerate() {
        if let Some(accounting_index) = manual_pairs[index] {
            movement.write(
                bank,
                statement_number,
                Some(&accounting_movements[accounting_index]),
                "CANCELADO",
                "MANUAL",
                &mut writer,
            )?;
        } else if let Some(accounting_index) = automatic_after_manual.statement_matches[index] {
            movement.write(
                bank,
                statement_number,
                Some(&accounting_movements[accounting_index]),
                "CANCELADO",
                "COINCIDE",
                &mut writer,
            )?;
        } else {
            let result = if movement.situation == "R" {
                "REQUIERE_MANUAL"
            } else if automatic_after_manual.statement_candidates[index].is_empty() {
                "SIN_COINCIDENCIA"
            } else {
                "AMBIGUO"
            };
            movement.write(
                bank,
                statement_number,
                None,
                "PENDIENTE",
                result,
                &mut writer,
            )?;
        }
    }
    for (index, movement) in accounting_movements.iter().enumerate() {
        if accounting_matched[index] {
            continue;
        }
        let result = if automatic_after_manual.accounting_candidates[index].is_empty() {
            "SIN_COINCIDENCIA"
        } else {
            "AMBIGUO"
        };
        movement.write_pending(bank, statement_number, result, &mut writer)?;
    }
    writer.flush()?;
    Ok(())
}

pub(super) fn periodo_statement(
    bank_accounts_path: &Path,
    statements_path: &Path,
    bank: &str,
    statement_number: &str,
) -> Result<(String, String), Box<dyn Error>> {
    let currencies = cuentas_bancos::load_currencies(bank_accounts_path)?;
    let statements = estados_cuenta::parse_statements(&fs::read(statements_path)?, &currencies)?;
    let key = (bank.to_owned(), statement_number.to_owned());
    let selected = statements
        .get(&key)
        .ok_or_else(|| format!("unknown bank statement {bank}/{statement_number}"))?;
    Ok((
        selected.start_date[..7].to_owned(),
        selected.currency.clone(),
    ))
}
