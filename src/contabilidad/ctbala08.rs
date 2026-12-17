use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{balance_comprobacion, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    io::{BufRead, Write},
    path::Path,
};

const HEADERS: [&str; 17] = [
    "record_type",
    "parity",
    "month",
    "account_start",
    "account_end",
    "currency",
    "subtotal_option",
    "spacing",
    "account",
    "name",
    "account_type",
    "level",
    "debit",
    "credit",
    "debit_balance",
    "credit_balance",
    "extended_company_name",
];

const DRILLDOWN_HEADERS: [&str; 15] = [
    "record_type",
    "parity",
    "month",
    "currency",
    "root_account",
    "max_levels",
    "account",
    "parent_account",
    "name",
    "account_type",
    "level",
    "debit",
    "credit",
    "debit_balance",
    "credit_balance",
];

const CONSULTA_HEADERS: [&str; 13] = [
    "record_type",
    "parity",
    "view",
    "account",
    "parent_account",
    "name",
    "account_type",
    "level",
    "debit",
    "credit",
    "debit_balance",
    "credit_balance",
    "message",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub month: &'a str,
    pub account_start: &'a str,
    pub account_end: &'a str,
    pub currency: &'a str,
    pub subtotal: &'a str,
    pub spacing: &'a str,
    pub extended_company_name: &'a str,
}

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

impl Totals {
    fn add(&mut self, debit: i128, credit: i128) -> Result<(), Box<dyn Error>> {
        self.debit = self
            .debit
            .checked_add(debit)
            .ok_or("trial balance debit overflow")?;
        self.credit = self
            .credit
            .checked_add(credit)
            .ok_or("trial balance credit overflow")?;
        Ok(())
    }

    fn balances(&self) -> Result<(i128, i128), Box<dyn Error>> {
        let net = self
            .debit
            .checked_sub(self.credit)
            .ok_or("trial balance balance overflow")?;
        let debit_balance = net.max(0);
        let credit_balance = if net < 0 {
            net.checked_neg().ok_or("trial balance balance overflow")?
        } else {
            0
        };
        Ok((debit_balance, credit_balance))
    }
}

struct Detail {
    account: String,
    name: String,
    account_type: String,
    totals: Totals,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_selection(selection)?;
    let account_start = (selection.account_start != "-").then_some(selection.account_start);
    let account_end = (selection.account_end != "-").then_some(selection.account_end);
    let mut source = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        selection.month,
        balance_comprobacion::Filters {
            account_start,
            account_end,
            currency: Some(selection.currency),
        },
        cost_centers,
        annexes,
        document_types,
        &mut source,
    )?;
    let details = load_details(&source)?;
    let account_data = fs::read(accounts)?;
    let names = load_account_names(&account_data)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    write_report(&mut out, selection, &details, &names, &settings)
}

pub fn explorar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    month: &str,
    currency: &str,
    root_account: &str,
    max_levels: usize,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let nodes = load_drilldown(
        periods,
        states,
        journal,
        accounts,
        rates,
        cost_centers,
        annexes,
        document_types,
        month,
        currency,
        root_account,
        max_levels,
    )?;
    write_drilldown(&mut out, month, currency, root_account, max_levels, &nodes)
}

pub fn consultar(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    month: &str,
    currency: &str,
    mut input: impl BufRead,
    out: impl Write,
    mut prompt: impl Write,
) -> Result<(), Box<dyn Error>> {
    let nodes = load_drilldown(
        periods,
        states,
        journal,
        accounts,
        rates,
        cost_centers,
        annexes,
        document_types,
        month,
        currency,
        "-",
        6,
    )?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(CONSULTA_HEADERS)?;
    let mut current = String::new();
    let mut view = 0usize;
    loop {
        view = view.checked_add(1).ok_or("query view count overflow")?;
        write_consulta_view(&mut writer, &nodes, &current, view)?;
        writer.flush()?;
        writeln!(
            prompt,
            "Cuenta para abrir, .. para retroceder, q para salir (nivel {}/6):",
            if current.is_empty() {
                0
            } else {
                nodes
                    .iter()
                    .find(|node| node.account == current)
                    .map_or(0, |node| node.level)
            }
        )?;
        prompt.flush()?;
        let mut command = String::new();
        if input.read_line(&mut command)? == 0 {
            break;
        }
        let command = command.trim();
        if command.eq_ignore_ascii_case("q") || command.eq_ignore_ascii_case("salir") {
            break;
        }
        if command == ".." || command.eq_ignore_ascii_case("atras") {
            current = nodes
                .iter()
                .find(|node| node.account == current)
                .map_or_else(String::new, |node| node.parent.clone());
            continue;
        }
        if command.is_empty() {
            continue;
        }
        if nodes
            .iter()
            .any(|node| node.parent == current && node.account == command)
        {
            current = command.to_owned();
        } else {
            writeln!(
                prompt,
                "La cuenta {command} no aparece en este nivel; elija una cuenta de la lista."
            )?;
        }
    }
    Ok(())
}

fn load_drilldown(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    month: &str,
    currency: &str,
    root_account: &str,
    max_levels: usize,
) -> Result<Vec<DrilldownNode>, Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !(1..=6).contains(&max_levels) {
        return Err("max levels must be from 1 to 6".into());
    }
    if root_account != "-"
        && (root_account.is_empty()
            || root_account.len() > 8
            || !root_account.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return Err("root account must be - or one to eight digits".into());
    }

    let mut source = Vec::new();
    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        &mut source,
    )?;
    let details = load_details(&source)?;
    let account_data = fs::read(accounts)?;
    let names = load_account_names(&account_data)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    build_drilldown_nodes(&details, &names, &settings, root_account, max_levels)
}

pub fn movimientos(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    month: &str,
    currency: &str,
    account_filter: &str,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if account_filter.is_empty()
        || account_filter.len() > 8
        || !account_filter.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("account filter must be one to eight digits".into());
    }

    balance_comprobacion::emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        balance_comprobacion::Filters {
            currency: Some(currency),
            ..balance_comprobacion::Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        std::io::sink(),
    )?;

    let account_data = fs::read(accounts)?;
    let names = load_account_names(&account_data)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_setting = settings
        .get(account_filter)
        .ok_or_else(|| format!("unknown account {account_filter}"))?;
    if !names.contains_key(account_filter) {
        return Err(format!("unknown account {account_filter}").into());
    }
    let title_account = account_setting.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X;
    let journal_data = fs::read(journal)?;
    let mut selected_vouchers = BTreeSet::new();
    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for record in reader.records() {
        let row = record?;
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        if row[date].get(..7).is_none_or(|row_month| row_month > month)
            || row[row_currency].trim() != currency
            || !account_matches(&row[account], account_filter, title_account)
        {
            continue;
        }
        selected_vouchers.insert((
            row[date].to_owned(),
            row[subjournal].to_owned(),
            row[voucher].to_owned(),
        ));
    }

    let mut output_headers = vec![
        "query_record_type".to_owned(),
        "query_parity".to_owned(),
        "query_account_filter".to_owned(),
        "query_selected_line".to_owned(),
    ];
    output_headers.extend(
        headers
            .iter()
            .enumerate()
            .filter(|(index, _)| Some(*index) != deleted_column)
            .map(|(_, header)| header.to_owned()),
    );
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(output_headers)?;

    let mut reader = csv::Reader::from_reader(journal_data.as_slice());
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    for record in reader.records() {
        let row = record?;
        if let Some(column) = deleted_column
            && deleted(&row[column])?
        {
            continue;
        }
        if row[date].get(..7).is_none_or(|row_month| row_month > month)
            || !selected_vouchers.contains(&(
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ))
        {
            continue;
        }
        let selected_line = row[row_currency].trim() == currency
            && account_matches(&row[account], account_filter, title_account);
        let mut output = vec![
            "voucher_line".to_owned(),
            "partial".to_owned(),
            account_filter.to_owned(),
            selected_line.to_string(),
        ];
        output.extend(
            row.iter()
                .enumerate()
                .filter(|(column, _)| Some(*column) != deleted_column)
                .map(|(_, value)| value.to_owned()),
        );
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

fn account_matches(account: &str, filter: &str, title_account: bool) -> bool {
    if title_account {
        account.starts_with(filter)
    } else {
        account == filter
    }
}

fn build_drilldown_nodes(
    details: &[Detail],
    names: &HashMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    root_account: &str,
    max_levels: usize,
) -> Result<Vec<DrilldownNode>, Box<dyn Error>> {
    if root_account != "-" && !names.contains_key(root_account) {
        return Err(format!("unknown root account {root_account}").into());
    }
    let mut nodes = BTreeMap::<String, DrilldownNode>::new();
    for detail in details {
        let mut path: Vec<String> = names
            .keys()
            .filter(|code| {
                code.as_str() != detail.account
                    && detail.account.starts_with(code.as_str())
                    && settings.get(*code).is_some_and(|account| {
                        account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
                    })
            })
            .cloned()
            .collect();
        path.sort_by_key(String::len);
        path.push(detail.account.clone());

        let start = if root_account == "-" {
            0
        } else if let Some(index) = path.iter().position(|account| account == root_account) {
            index
        } else {
            continue;
        };
        for (index, account) in path.iter().skip(start).take(max_levels).enumerate() {
            let setting = settings
                .get(account)
                .ok_or_else(|| format!("missing settings for account {account}"))?;
            let name = names
                .get(account)
                .ok_or_else(|| format!("missing name for account {account}"))?;
            let level = index + 1;
            let parent = if index == 0 {
                String::new()
            } else {
                path[start + index - 1].clone()
            };
            let node = nodes
                .entry(account.clone())
                .or_insert_with(|| DrilldownNode {
                    account: account.clone(),
                    parent: parent.clone(),
                    name: name.clone(),
                    account_type: setting.kind.code().to_owned(),
                    level,
                    totals: Totals::default(),
                });
            if node.parent != parent || node.level != level {
                return Err(format!("account {account} has conflicting chart parents").into());
            }
            node.totals.add(detail.totals.debit, detail.totals.credit)?;
        }
    }
    let mut nodes: Vec<_> = nodes.into_values().collect();
    nodes.sort_by(|left, right| {
        left.level
            .cmp(&right.level)
            .then_with(|| left.account.cmp(&right.account))
    });
    Ok(nodes)
}

fn write_drilldown(
    out: &mut impl Write,
    month: &str,
    currency: &str,
    root_account: &str,
    max_levels: usize,
    nodes: &[DrilldownNode],
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(DRILLDOWN_HEADERS)?;
    for node in nodes {
        let (debit_balance, credit_balance) = node.totals.balances()?;
        writer.write_record([
            "account",
            "partial",
            month,
            currency,
            root_account,
            &max_levels.to_string(),
            &node.account,
            &node.parent,
            &node.name,
            &node.account_type,
            &node.level.to_string(),
            &money(node.totals.debit),
            &money(node.totals.credit),
            &money(debit_balance),
            &money(credit_balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

struct DrilldownNode {
    account: String,
    parent: String,
    name: String,
    account_type: String,
    level: usize,
    totals: Totals,
}

fn write_consulta_view(
    writer: &mut csv::Writer<impl Write>,
    nodes: &[DrilldownNode],
    current: &str,
    view: usize,
) -> Result<(), Box<dyn Error>> {
    if !current.is_empty() {
        let selected = nodes
            .iter()
            .find(|node| node.account == current)
            .ok_or_else(|| format!("account {current} is missing from the drill-down tree"))?;
        write_consulta_node(writer, "selected", view, selected, "")?;
    }
    let children = nodes
        .iter()
        .filter(|node| node.parent == current)
        .collect::<Vec<_>>();
    if children.is_empty() {
        let message = if current.is_empty() {
            "No hay cuentas con saldo para el periodo y moneda seleccionados."
        } else if nodes
            .iter()
            .find(|node| node.account == current)
            .is_some_and(|node| node.level >= 6)
        {
            "Se alcanzo el limite de seis niveles. Use ctbala08 movimientos para ver comprobantes."
        } else {
            "La cuenta no tiene subcuentas con saldo. Use ctbala08 movimientos para ver comprobantes."
        };
        writer.write_record([
            "notice",
            "partial",
            &view.to_string(),
            current,
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            "",
            message,
        ])?;
    } else {
        for child in children {
            write_consulta_node(writer, "account", view, child, "")?;
        }
    }
    Ok(())
}

fn write_consulta_node(
    writer: &mut csv::Writer<impl Write>,
    record_type: &str,
    view: usize,
    node: &DrilldownNode,
    message: &str,
) -> Result<(), Box<dyn Error>> {
    let (debit_balance, credit_balance) = node.totals.balances()?;
    writer.write_record([
        record_type,
        "partial",
        &view.to_string(),
        &node.account,
        &node.parent,
        &node.name,
        &node.account_type,
        &node.level.to_string(),
        &money(node.totals.debit),
        &money(node.totals.credit),
        &money(debit_balance),
        &money(credit_balance),
        message,
    ])?;
    Ok(())
}

fn validate_selection(selection: Selection<'_>) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    if !matches!(selection.subtotal, "none" | "2" | "3" | "2+3" | "4") {
        return Err("subtotal option must be none, 2, 3, 2+3, or 4".into());
    }
    if !matches!(selection.spacing, "1" | "2") {
        return Err("spacing must be 1 or 2 lines".into());
    }
    if selection.extended_company_name != "-" && selection.extended_company_name.trim().is_empty() {
        return Err("extended company name cannot be empty".into());
    }
    for (label, value) in [
        ("account start", selection.account_start),
        ("account end", selection.account_end),
    ] {
        if value != "-"
            && (value.is_empty()
                || value.len() > 8
                || !value.bytes().all(|byte| byte.is_ascii_digit()))
        {
            return Err(format!("{label} must be - or one to eight digits").into());
        }
    }
    if selection.account_start != "-"
        && selection.account_end != "-"
        && selection.account_start > selection.account_end
    {
        return Err("account range start must not be after end".into());
    }
    Ok(())
}

fn load_details(data: &[u8]) -> Result<Vec<Detail>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let account_type = column(&headers, "type")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let mut details = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let mut totals = Totals::default();
        totals.add(
            cents(row[debit].trim()).map_err(|error| format!("row {}: {error}", index + 2))?,
            cents(row[credit].trim()).map_err(|error| format!("row {}: {error}", index + 2))?,
        )?;
        details.push(Detail {
            account: row[account].trim().to_owned(),
            name: row[name].trim().to_owned(),
            account_type: row[account_type].trim().to_owned(),
            totals,
        });
    }
    Ok(details)
}

fn load_account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let is_deleted = headers.iter().position(|header| header == "_deleted");
    let mut names = HashMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if let Some(deleted_index) = is_deleted
            && deleted(&row[deleted_index])?
        {
            continue;
        }
        let account = row[code].trim();
        let account_name = row[name].trim();
        if account.is_empty() || account_name.is_empty() {
            return Err(format!("account row {} has no code or name", index + 2).into());
        }
        if names
            .insert(account.to_owned(), account_name.to_owned())
            .is_some()
        {
            return Err(format!("duplicate account {account}").into());
        }
    }
    Ok(names)
}

fn write_report(
    out: &mut impl Write,
    selection: Selection<'_>,
    details: &[Detail],
    names: &HashMap<String, String>,
    settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    writer.write_record(record(
        "criteria",
        selection,
        "",
        "",
        "",
        "",
        &Totals::default(),
    )?)?;

    let mut grand_total = Totals::default();
    for detail in details {
        grand_total.add(detail.totals.debit, detail.totals.credit)?;
    }
    if selection.subtotal == "none" {
        for detail in details {
            writer.write_record(record(
                "detail",
                selection,
                &detail.account,
                &detail.name,
                &detail.account_type,
                "detail",
                &detail.totals,
            )?)?;
        }
    } else {
        let levels: &[usize] = match selection.subtotal {
            "2" => &[2],
            "3" => &[3],
            "2+3" => &[2, 3],
            "4" => &[4],
            _ => unreachable!("subtotal option is validated"),
        };
        for digits in levels {
            let mut groups = BTreeMap::<String, Totals>::new();
            for detail in details {
                let prefix = detail.account.get(..*digits).ok_or_else(|| {
                    format!(
                        "account {} is shorter than the {digits}-digit subtotal level",
                        detail.account
                    )
                })?;
                let totals = groups.entry(prefix.to_owned()).or_default();
                totals.add(detail.totals.debit, detail.totals.credit)?;
            }
            for (account, totals) in groups {
                if !settings.get(&account).is_some_and(|setting| {
                    setting.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
                }) {
                    return Err(format!("subtotal requires title account {account}").into());
                }
                let name = names
                    .get(&account)
                    .ok_or_else(|| format!("subtotal requires title account {account}"))?;
                writer.write_record(record(
                    "subtotal",
                    selection,
                    &account,
                    name,
                    "X",
                    &digits.to_string(),
                    &totals,
                )?)?;
            }
        }
    }
    writer.write_record(record(
        "grand_total",
        selection,
        "",
        "TOTAL GENERAL",
        "",
        "",
        &grand_total,
    )?)?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn record(
    record_type: &str,
    selection: Selection<'_>,
    account: &str,
    name: &str,
    account_type: &str,
    level: &str,
    totals: &Totals,
) -> Result<Vec<String>, Box<dyn Error>> {
    let (debit_balance, credit_balance) = totals.balances()?;
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = record_type.to_owned();
    row[1] = "partial".to_owned();
    row[2] = selection.month.to_owned();
    row[3] = selection.account_start.to_owned();
    row[4] = selection.account_end.to_owned();
    row[5] = selection.currency.to_owned();
    row[6] = selection.subtotal.to_owned();
    row[7] = selection.spacing.to_owned();
    row[8] = account.to_owned();
    row[9] = name.to_owned();
    row[10] = account_type.to_owned();
    row[11] = level.to_owned();
    row[12] = money(totals.debit);
    row[13] = money(totals.credit);
    row[14] = money(debit_balance);
    row[15] = money(credit_balance);
    row[16] = selection.extended_company_name.to_owned();
    Ok(row)
}
