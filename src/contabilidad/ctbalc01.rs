use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{anexos, comprobantes, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 13] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "include_movements",
    "account",
    "account_name",
    "account_type",
    "level_marker",
    "opening_balance",
    "debit",
    "credit",
    "closing_balance",
];

const DETAIL_HEADERS: [&str; 26] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "account",
    "account_name",
    "subjournal",
    "voucher",
    "date",
    "annex_type",
    "annex",
    "annex_name",
    "cost_center",
    "cost_center_name",
    "debit",
    "credit",
    "document_type",
    "document_number",
    "document_date",
    "due_date",
    "area",
    "area_name",
    "glosa",
    "reference_annex_type",
    "reference_annex",
    "reference_annex_name",
];

const ANNEX_HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "include_movements",
    "account",
    "account_name",
    "balance_level",
    "annex_type",
    "annex",
    "annex_name",
    "opening_balance",
    "debit",
    "credit",
    "closing_balance",
];

#[derive(Clone, Copy, Default)]
struct Balance {
    opening: i128,
    debit: i128,
    credit: i128,
}

impl Balance {
    fn add(&mut self, other: Self) -> Result<(), Box<dyn Error>> {
        self.opening = self
            .opening
            .checked_add(other.opening)
            .ok_or("CTBALC01 opening balance overflow")?;
        self.debit = self
            .debit
            .checked_add(other.debit)
            .ok_or("CTBALC01 debit total overflow")?;
        self.credit = self
            .credit
            .checked_add(other.credit)
            .ok_or("CTBALC01 credit total overflow")?;
        Ok(())
    }

    fn closing(self) -> Result<i128, Box<dyn Error>> {
        self.opening
            .checked_add(self.debit)
            .and_then(|value| value.checked_sub(self.credit))
            .ok_or_else(|| "CTBALC01 closing balance overflow".into())
    }

    fn has_opening_or_closing(self) -> Result<bool, Box<dyn Error>> {
        Ok(self.opening != 0 || self.closing()? != 0)
    }

    fn has_any_amount(self) -> Result<bool, Box<dyn Error>> {
        Ok(self.has_opening_or_closing()? || self.debit != 0 || self.credit != 0)
    }
}

struct ReportRow {
    record_type: &'static str,
    account: String,
    name: String,
    kind: String,
    level_marker: String,
    balance: Balance,
}

struct AccountMovement {
    subjournal: String,
    voucher: String,
    date: String,
    annex_type: String,
    annex: String,
    annex_name: String,
    cost_center: String,
    cost_center_name: String,
    debit: i128,
    credit: i128,
    document_type: String,
    document_number: String,
    document_date: String,
    due_date: String,
    area: String,
    area_name: String,
    glosa: String,
    reference_annex_type: String,
    reference_annex: String,
    reference_annex_name: String,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    include_movements: bool,
    balances: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = plan_de_cuentas::load_active_account_names(&account_data)?;
    let (all_accounts, annex_accounts) = if let Some(balances) = balances {
        if !include_movements {
            return Err("CTBALH input requires --incluir-movimientos".into());
        }
        let balance_data = fs::read(balances)?;
        (
            accumulate_balance_export(&balance_data, month, currency, &account_settings)?,
            BTreeMap::new(),
        )
    } else {
        let journal_data = fs::read(journal)?;
        accumulate(&journal_data, month, currency, &account_settings)?
    };

    let mut account_source = BTreeMap::<String, Balance>::new();
    if include_movements {
        for (account, balance) in &all_accounts {
            if balance.has_any_amount()? {
                account_source.insert(account.clone(), *balance);
            }
        }
    } else {
        for ((account, _, _), balance) in annex_accounts {
            if balance.has_opening_or_closing()? {
                account_source.entry(account).or_default().add(balance)?;
            }
        }
    }

    let total = sum_balances(account_source.values().copied())?;
    let mut rows = BTreeMap::<(String, &'static str), ReportRow>::new();
    for (account, balance) in &account_source {
        let visible = if include_movements {
            balance.has_any_amount()?
        } else {
            balance.has_opening_or_closing()?
        };
        if !visible {
            continue;
        }
        let settings = account_settings
            .get(account)
            .ok_or_else(|| format!("missing account settings for {account}"))?;
        rows.insert(
            (account.clone(), "account"),
            ReportRow {
                record_type: "account",
                account: account.clone(),
                name: account_names
                    .get(account)
                    .cloned()
                    .ok_or_else(|| format!("missing account name for {account}"))?,
                kind: settings.kind.code().to_owned(),
                level_marker: level_marker(settings.balance_level.code()),
                balance: *balance,
            },
        );
    }

    for (account, settings) in &account_settings {
        if settings.kind != crate::contabilidad::plan_de_cuentas::TipoCuenta::X
            || account.is_empty()
        {
            continue;
        }
        let mut balance = Balance::default();
        let mut has_detail = false;
        for (detail_account, detail_balance) in &account_source {
            let Some(detail_settings) = account_settings.get(detail_account) else {
                continue;
            };
            if matches!(
                detail_settings.kind,
                crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                    | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
            ) && detail_account.starts_with(account)
            {
                balance.add(*detail_balance)?;
                has_detail = true;
            }
        }
        if !has_detail {
            continue;
        }
        let visible = if include_movements {
            balance.has_any_amount()?
        } else {
            balance.has_opening_or_closing()?
        };
        if !visible {
            continue;
        }
        rows.insert(
            (account.clone(), "title"),
            ReportRow {
                record_type: "title",
                account: account.clone(),
                name: account_names
                    .get(account)
                    .cloned()
                    .ok_or_else(|| format!("missing account name for {account}"))?,
                kind: settings.kind.code().to_owned(),
                level_marker: level_marker(settings.balance_level.code()),
                balance,
            },
        );
    }

    let total_visible = if include_movements {
        total.has_any_amount()?
    } else {
        total.has_opening_or_closing()?
    };
    if total_visible {
        rows.insert(
            ("X".to_owned(), "total"),
            ReportRow {
                record_type: "total",
                account: "X".to_owned(),
                name: "TOTAL".to_owned(),
                kind: String::new(),
                level_marker: String::new(),
                balance: total,
            },
        );
    }

    write_workpaper(&mut out, month, currency, include_movements, rows)
}

pub fn emitir_detalle(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    account: &str,
    annexes: Option<&Path>,
    general_tables: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let account = account.trim();
    if account.is_empty() {
        return Err("account must not be empty".into());
    }

    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let settings = account_settings
        .get(account)
        .ok_or_else(|| format!("unknown account {account}"))?;
    if !matches!(
        settings.kind,
        crate::contabilidad::plan_de_cuentas::TipoCuenta::A
            | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
    ) {
        return Err(format!("account {account} is not a posting account").into());
    }
    if settings.balance_level.code() != "1" {
        return Err(format!(
            "account {account} has balance level {}; this detail command supports level 1",
            settings.balance_level.code()
        )
        .into());
    }
    let account_name = plan_de_cuentas::load_active_account_names(&account_data)?
        .remove(account)
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let table_names = general_tables
        .map(|path| load_general_table_names(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();

    let journal_data = fs::read(journal)?;
    let (movements, totals) = collect_account_movements(
        &journal_data,
        month,
        currency,
        account,
        &annex_names,
        &table_names,
    )?;
    write_detail_workpaper(
        &mut out,
        month,
        currency,
        account,
        &account_name,
        &movements,
        totals,
    )
}

pub fn emitir_anexos(
    journal: &Path,
    accounts: &Path,
    month: &str,
    currency: &str,
    account: &str,
    include_movements: bool,
    annexes: Option<&Path>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(month, currency)?;
    let account = account.trim();
    if account.is_empty() {
        return Err("account must not be empty".into());
    }
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let settings = account_settings
        .get(account)
        .ok_or_else(|| format!("unknown account {account}"))?;
    if !matches!(
        settings.kind,
        crate::contabilidad::plan_de_cuentas::TipoCuenta::A
            | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
    ) {
        return Err(format!("account {account} is not a posting account").into());
    }
    if !settings.balance_level.includes_annex() {
        return Err(format!(
            "account {account} has balance level {}; annex details require level 2 or 3",
            settings.balance_level.code()
        )
        .into());
    }
    let balance_level = settings.balance_level.code().to_owned();
    let account_name = plan_de_cuentas::load_active_account_names(&account_data)?
        .remove(account)
        .ok_or_else(|| format!("missing account name for {account}"))?;
    let annex_names = annexes
        .map(|path| anexos::load_report_identities(&fs::read(path)?))
        .transpose()?
        .unwrap_or_default();
    let journal_data = fs::read(journal)?;
    let balances = accumulate_annex_balances(&journal_data, month, currency, account)?;
    write_ctbalc01_annex_workpaper(
        &mut out,
        month,
        currency,
        account,
        &account_name,
        &balance_level,
        include_movements,
        &balances,
        &annex_names,
    )
}

fn accumulate_annex_balances(
    data: &[u8],
    month: &str,
    currency: &str,
    account: &str,
) -> Result<BTreeMap<(String, String), Balance>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let voucher = column(&headers, "voucher")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let source_currency = optional_column(&headers, "currency")?;
    let amount = optional_column(&headers, "amount")?;
    let mn_amount = optional_column(&headers, "mn_amount")?;
    let us_amount = optional_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let selected_month = &month[5..7];
    let mut balances = BTreeMap::<(String, String), Balance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if row[account_column].trim() != account {
            continue;
        }
        let voucher_month = row[voucher].chars().take(2).collect::<String>();
        if voucher_month.as_str() > selected_month {
            continue;
        }
        let is_opening = voucher_month.as_str() < selected_month;
        let value = amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        if value == 0 {
            continue;
        }
        let balance = match (row[side].trim(), is_opening) {
            ("D" | "+", true) => Balance {
                opening: value,
                ..Balance::default()
            },
            ("H" | "-", true) => Balance {
                opening: value
                    .checked_neg()
                    .ok_or("annex opening balance overflow")?,
                ..Balance::default()
            },
            ("D" | "+", false) => Balance {
                debit: value,
                ..Balance::default()
            },
            ("H" | "-", false) => Balance {
                credit: value,
                ..Balance::default()
            },
            _ => return Err(format!("journal row {row_number} has an invalid side").into()),
        };
        balances
            .entry((
                value_at(&row, annex_type).trim().to_owned(),
                value_at(&row, annex).trim().to_owned(),
            ))
            .or_default()
            .add(balance)?;
    }
    Ok(balances)
}

fn write_ctbalc01_annex_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    balance_level: &str,
    include_movements: bool,
    balances: &BTreeMap<(String, String), Balance>,
    annex_names: &BTreeMap<(String, String), anexos::ReportIdentity>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(ANNEX_HEADERS)?;
    writer.write_record([
        "criteria",
        "partial",
        month,
        currency,
        if include_movements { "true" } else { "false" },
        account,
        account_name,
        balance_level,
        "",
        "",
        "",
        "",
        "",
        "",
        "",
    ])?;
    for ((annex_type, annex), balance) in balances {
        let visible = if include_movements {
            balance.has_any_amount()?
        } else {
            balance.has_opening_or_closing()?
        };
        if !visible {
            continue;
        }
        let name = if balance_level == "2" && annex_type.is_empty() && annex.is_empty() {
            "Genérico".to_owned()
        } else {
            annex_names
                .get(&(annex_type.clone(), annex.clone()))
                .map(|identity| identity.name.clone())
                .unwrap_or_default()
        };
        writer.write_record([
            "annex".to_owned(),
            "partial".to_owned(),
            month.to_owned(),
            currency.to_owned(),
            include_movements.to_string(),
            account.to_owned(),
            account_name.to_owned(),
            balance_level.to_owned(),
            annex_type.clone(),
            annex.clone(),
            name,
            money(balance.opening),
            money(balance.debit),
            money(balance.credit),
            money(balance.closing()?),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn collect_account_movements(
    data: &[u8],
    month: &str,
    currency: &str,
    account: &str,
    annex_names: &BTreeMap<(String, String), anexos::ReportIdentity>,
    table_names: &HashMap<(String, String), String>,
) -> Result<(Vec<AccountMovement>, (i128, i128)), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = optional_column(&headers, "date")?;
    let dfeccom2 = optional_column(&headers, "dfeccom2")?;
    let period_date = dfeccom2.or(date).ok_or("journal needs dfeccom2 or date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account_column = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let source_currency = optional_column(&headers, "currency")?;
    let amount = optional_column(&headers, "amount")?;
    let mn_amount = optional_column(&headers, "mn_amount")?;
    let us_amount = optional_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let cost_center = optional_column(&headers, "cost_center")?;
    let document_type = optional_column(&headers, "document_type")?;
    let document_number = optional_column(&headers, "document_number")?;
    let document_date = optional_column(&headers, "document_date")?;
    let due_date = optional_column(&headers, "due_date")?;
    let area = optional_column(&headers, "area")?;
    let glosa = optional_column(&headers, "memo")?.or(optional_column(&headers, "glosa")?);
    let reference_annex_type = optional_column(&headers, "reference_annex_type")?;
    let reference_annex = optional_column(&headers, "reference_annex")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut movements = Vec::new();
    let mut debit_total = 0_i128;
    let mut credit_total = 0_i128;

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        let line_date = row[period_date].trim();
        if line_date.is_empty() && dfeccom2.is_some() {
            continue;
        }
        if !comprobantes::valid_date(line_date) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        if line_date.get(..7) != Some(month) || row[account_column].trim() != account {
            continue;
        }
        let value = amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        if value == 0 {
            continue;
        }
        let (debit, credit) = match row[side].trim() {
            "D" | "+" => (value, 0),
            "H" | "-" => (0, value),
            _ => return Err(format!("journal row {row_number} has an invalid side").into()),
        };
        debit_total = debit_total
            .checked_add(debit)
            .ok_or("CTBALC01 detail debit total overflow")?;
        credit_total = credit_total
            .checked_add(credit)
            .ok_or("CTBALC01 detail credit total overflow")?;

        let annex_type_value = value_at(&row, annex_type).trim();
        let annex_value = value_at(&row, annex).trim();
        let reference_type_value = value_at(&row, reference_annex_type).trim();
        let reference_value = value_at(&row, reference_annex).trim();
        let annex_name = annex_names
            .get(&(annex_type_value.to_owned(), annex_value.to_owned()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        let reference_annex_name = annex_names
            .get(&(reference_type_value.to_owned(), reference_value.to_owned()))
            .map(|identity| identity.name.clone())
            .unwrap_or_default();
        let cost_center_value = value_at(&row, cost_center).trim();
        let area_value = value_at(&row, area).trim();
        movements.push(AccountMovement {
            subjournal: row[subjournal].trim().to_owned(),
            voucher: row[voucher].trim().to_owned(),
            date: line_date.to_owned(),
            annex_type: annex_type_value.to_owned(),
            annex: annex_value.to_owned(),
            annex_name,
            cost_center: cost_center_value.to_owned(),
            cost_center_name: table_names
                .get(&("05".to_owned(), cost_center_value.to_owned()))
                .cloned()
                .unwrap_or_default(),
            debit,
            credit,
            document_type: value_at(&row, document_type).trim().to_owned(),
            document_number: value_at(&row, document_number).trim().to_owned(),
            document_date: value_at(&row, document_date).trim().to_owned(),
            due_date: value_at(&row, due_date).trim().to_owned(),
            area: area_value.to_owned(),
            area_name: table_names
                .get(&("26".to_owned(), area_value.to_owned()))
                .cloned()
                .unwrap_or_default(),
            glosa: value_at(&row, glosa).trim().to_owned(),
            reference_annex_type: reference_type_value.to_owned(),
            reference_annex: reference_value.to_owned(),
            reference_annex_name,
        });
    }
    movements.sort_by(|left, right| {
        (&left.subjournal, &left.voucher).cmp(&(&right.subjournal, &right.voucher))
    });
    Ok((movements, (debit_total, credit_total)))
}

fn load_general_table_names(
    data: &[u8],
) -> Result<HashMap<(String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    if reader.headers()?.iter().ne(["table", "code", "name"]) {
        return Err("general-table catalog columns must be table,code,name".into());
    }
    let mut names = HashMap::new();
    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != 3 {
            return Err(format!("general-table row {row_number} is invalid").into());
        }
        let table = row[0].trim();
        if !matches!(table, "05" | "26") {
            continue;
        }
        let code = row[1].trim_end();
        if code.is_empty() {
            continue;
        }
        if names
            .insert(
                (table.to_owned(), code.to_owned()),
                row[2].trim_end().to_owned(),
            )
            .is_some()
        {
            return Err(format!("duplicate Table {table} code {code}").into());
        }
    }
    Ok(names)
}

fn write_detail_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    movements: &[AccountMovement],
    totals: (i128, i128),
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DETAIL_HEADERS)?;
    write_detail_row(
        &mut writer,
        "criteria",
        month,
        currency,
        account,
        account_name,
        None,
        None,
    )?;
    for movement in movements {
        write_detail_row(
            &mut writer,
            "movement",
            month,
            currency,
            account,
            account_name,
            Some(movement),
            None,
        )?;
    }
    write_detail_row(
        &mut writer,
        "total",
        month,
        currency,
        account,
        account_name,
        None,
        Some(totals),
    )?;
    writer.flush()?;
    Ok(())
}

fn write_detail_row<W: Write>(
    writer: &mut csv::Writer<W>,
    record_type: &str,
    month: &str,
    currency: &str,
    account: &str,
    account_name: &str,
    movement: Option<&AccountMovement>,
    totals: Option<(i128, i128)>,
) -> Result<(), Box<dyn Error>> {
    let blank = "";
    let value =
        |field: fn(&AccountMovement) -> &str| movement.map(field).unwrap_or(blank).to_owned();
    let (debit, credit) = match (movement, totals) {
        (Some(row), _) => (money(row.debit), money(row.credit)),
        (None, Some((debit, credit))) => (money(debit), money(credit)),
        (None, None) => (String::new(), String::new()),
    };
    writer.write_record([
        record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        account.to_owned(),
        account_name.to_owned(),
        value(|row| &row.subjournal),
        value(|row| &row.voucher),
        value(|row| &row.date),
        value(|row| &row.annex_type),
        value(|row| &row.annex),
        value(|row| &row.annex_name),
        value(|row| &row.cost_center),
        value(|row| &row.cost_center_name),
        debit,
        credit,
        value(|row| &row.document_type),
        value(|row| &row.document_number),
        value(|row| &row.document_date),
        value(|row| &row.due_date),
        value(|row| &row.area),
        value(|row| &row.area_name),
        value(|row| &row.glosa),
        value(|row| &row.reference_annex_type),
        value(|row| &row.reference_annex),
        value(|row| &row.reference_annex_name),
    ])?;
    Ok(())
}

fn validate_selection(month: &str, currency: &str) -> Result<(), Box<dyn Error>> {
    if month.len() != 7
        || month.as_bytes().get(4) != Some(&b'-')
        || !comprobantes::valid_date(&format!("{month}-01"))
    {
        return Err("month must be a valid YYYY-MM value".into());
    }
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    Ok(())
}

fn accumulate(
    journal_data: &[u8],
    month: &str,
    currency: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<
    (
        BTreeMap<String, Balance>,
        BTreeMap<(String, String, String), Balance>,
    ),
    Box<dyn Error>,
> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let source_currency = optional_column(&headers, "currency")?;
    let amount = optional_column(&headers, "amount")?;
    let mn_amount = optional_column(&headers, "mn_amount")?;
    let us_amount = optional_column(&headers, "us_amount")?;
    if mn_amount.is_some() != us_amount.is_some() {
        return Err("journal must include both mn_amount and us_amount columns".into());
    }
    if mn_amount.is_none() && (source_currency.is_none() || amount.is_none()) {
        return Err("journal needs currency and amount or both mn_amount and us_amount".into());
    }
    let annex_type = optional_column(&headers, "annex_type")?;
    let annex = optional_column(&headers, "annex")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut all_accounts = BTreeMap::<String, Balance>::new();
    let mut annex_accounts = BTreeMap::<(String, String, String), Balance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("journal row {row_number} has the wrong number of columns").into());
        }
        if let Some(index) = deleted_column
            && deleted(&row[index]).map_err(|error| format!("journal row {row_number}: {error}"))?
        {
            continue;
        }
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("journal row {row_number} has an invalid date").into());
        }
        let line_period = &row[date][..7];
        if line_period.get(..4) != month.get(..4) || line_period > month {
            continue;
        }
        let account_code = row[account].trim();
        let Some(settings) = accounts.get(account_code) else {
            continue;
        };
        if !matches!(
            settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) {
            continue;
        }
        let value = amount_for_currency(
            &row,
            currency,
            source_currency,
            amount,
            mn_amount,
            us_amount,
        )
        .map_err(|error| format!("journal row {row_number}: {error}"))?;
        let balance = match row[side].trim() {
            "D" | "+" if line_period < month => Balance {
                opening: value,
                ..Balance::default()
            },
            "H" | "-" if line_period < month => Balance {
                opening: value.checked_neg().ok_or("opening balance overflow")?,
                ..Balance::default()
            },
            "D" | "+" => Balance {
                debit: value,
                ..Balance::default()
            },
            "H" | "-" => Balance {
                credit: value,
                ..Balance::default()
            },
            _ => return Err(format!("journal row {row_number} has an invalid side").into()),
        };
        all_accounts
            .entry(account_code.to_owned())
            .or_default()
            .add(balance)?;
        let annex_key = (
            account_code.to_owned(),
            value_at(&row, annex_type).trim().to_owned(),
            value_at(&row, annex).trim().to_owned(),
        );
        annex_accounts.entry(annex_key).or_default().add(balance)?;
    }

    Ok((all_accounts, annex_accounts))
}

#[derive(Clone, Copy, Default)]
struct MonthlyBalance {
    opening_adjustment: i128,
    debit: i128,
    credit: i128,
}

fn accumulate_balance_export(
    data: &[u8],
    month: &str,
    currency: &str,
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<BTreeMap<String, Balance>, Box<dyn Error>> {
    let selected_period = month.replace('-', "");
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "BCUENTA")?;
    let period = column(&headers, "BFECPRO2")?;
    let mn_opening = column(&headers, "BMNSALI")?;
    let mn_debit = column(&headers, "BMNDEBE")?;
    let mn_credit = column(&headers, "BMNHABER")?;
    let us_opening = column(&headers, "BUSSALI")?;
    let us_debit = column(&headers, "BUSDEBE")?;
    let us_credit = column(&headers, "BUSHABER")?;
    let (opening, debit, credit) = match currency {
        "MN" => (mn_opening, mn_debit, mn_credit),
        "US" => (us_opening, us_debit, us_credit),
        _ => unreachable!(),
    };
    let mut monthly = BTreeMap::<(String, String), MonthlyBalance>::new();

    for (index, record) in reader.records().enumerate() {
        let row = record?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CTBALH row {row_number} has the wrong number of columns").into());
        }
        let account_code = row[account].trim();
        if account_code.is_empty() {
            return Err(format!("CTBALH row {row_number} has an empty BCUENTA").into());
        }
        let period_value = row[period].trim();
        if period_value.len() != 6
            || !period_value.bytes().all(|byte| byte.is_ascii_digit())
            || !comprobantes::valid_date(&format!(
                "{}-{}-01",
                &period_value[..4],
                &period_value[4..]
            ))
        {
            return Err(format!("CTBALH row {row_number} has invalid BFECPRO2").into());
        }
        if period_value > selected_period.as_str() {
            continue;
        }
        let Some(settings) = accounts.get(account_code) else {
            continue;
        };
        if !matches!(
            settings.kind,
            crate::contabilidad::plan_de_cuentas::TipoCuenta::A
                | crate::contabilidad::plan_de_cuentas::TipoCuenta::P
        ) {
            continue;
        }
        let amount =
            |index| cents(&row[index]).map_err(|error| format!("CTBALH row {row_number}: {error}"));
        let key = (account_code.to_owned(), period_value.to_owned());
        if monthly.contains_key(&key) {
            return Err(format!(
                "CTBALH has duplicate account-period rows for {} {}",
                key.0, key.1
            )
            .into());
        }
        monthly.insert(
            key,
            MonthlyBalance {
                opening_adjustment: amount(opening)?,
                debit: amount(debit)?,
                credit: amount(credit)?,
            },
        );
    }

    let mut balances = BTreeMap::<String, Balance>::new();
    for ((account_code, period), monthly_balance) in monthly {
        let balance = balances.entry(account_code).or_default();
        if monthly_balance.opening_adjustment != 0 {
            balance.opening = monthly_balance.opening_adjustment;
        }
        if period == selected_period {
            balance.debit = monthly_balance.debit;
            balance.credit = monthly_balance.credit;
        } else {
            balance.opening = balance
                .opening
                .checked_add(monthly_balance.debit)
                .and_then(|value| value.checked_sub(monthly_balance.credit))
                .ok_or("CTBALC01 CTBALH opening balance overflow")?;
        }
    }
    Ok(balances)
}

fn amount_for_currency(
    row: &csv::StringRecord,
    currency: &str,
    source_currency: Option<usize>,
    amount: Option<usize>,
    mn_amount: Option<usize>,
    us_amount: Option<usize>,
) -> Result<i128, Box<dyn Error>> {
    if let (Some(mn), Some(us)) = (mn_amount, us_amount)
        && (!row[mn].is_empty() || !row[us].is_empty())
    {
        let value = match currency {
            "MN" => &row[mn],
            "US" => &row[us],
            _ => unreachable!(),
        };
        return parse_amount(value);
    }
    let (Some(source_currency), Some(amount)) = (source_currency, amount) else {
        return Ok(0);
    };
    match row[source_currency].trim() {
        "MN" | "US" => {
            if row[source_currency].trim() == currency {
                cents(&row[amount]).map_err(|error| error.into())
            } else {
                Ok(0)
            }
        }
        value => Err(format!("unsupported source currency {value}").into()),
    }
}

fn parse_amount(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        Ok(0)
    } else {
        cents(value).map_err(|error| error.into())
    }
}

fn sum_balances(values: impl Iterator<Item = Balance>) -> Result<Balance, Box<dyn Error>> {
    let mut total = Balance::default();
    for balance in values {
        total.add(balance)?;
    }
    Ok(total)
}

fn write_workpaper(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    include_movements: bool,
    rows: BTreeMap<(String, &'static str), ReportRow>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    write_row(
        &mut writer,
        &ReportRow {
            record_type: "criteria",
            account: String::new(),
            name: String::new(),
            kind: String::new(),
            level_marker: String::new(),
            balance: Balance::default(),
        },
        month,
        currency,
        include_movements,
    )?;
    for (_, row) in rows {
        write_row(&mut writer, &row, month, currency, include_movements)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_row<W: Write>(
    writer: &mut csv::Writer<W>,
    row: &ReportRow,
    month: &str,
    currency: &str,
    include_movements: bool,
) -> Result<(), Box<dyn Error>> {
    writer.write_record([
        row.record_type.to_owned(),
        "partial".to_owned(),
        month.to_owned(),
        currency.to_owned(),
        include_movements.to_string(),
        row.account.clone(),
        row.name.clone(),
        row.kind.clone(),
        row.level_marker.clone(),
        money(row.balance.opening),
        money(row.balance.debit),
        money(row.balance.credit),
        money(row.balance.closing()?),
    ])?;
    Ok(())
}

fn level_marker(level: &str) -> String {
    if matches!(level, "2" | "3") {
        "+".to_owned()
    } else {
        String::new()
    }
}

fn optional_column(
    headers: &csv::StringRecord,
    name: &str,
) -> Result<Option<usize>, Box<dyn Error>> {
    let mut matches = headers
        .iter()
        .enumerate()
        .filter(|(_, header)| *header == name)
        .map(|(index, _)| index);
    let result = matches.next();
    if matches.next().is_some() {
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(result)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}
