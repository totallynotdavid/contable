use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{comprobantes, periodos, subdiarios},
    vouchers::{column, deleted, journal_row_is_deleted},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const HEADERS: [&str; 19] = [
    "record_type",
    "book",
    "period",
    "currency",
    "glosa",
    "include_order_accounts",
    "date",
    "subjournal",
    "subjournal_name",
    "voucher",
    "line",
    "account",
    "account_name",
    "account_type",
    "memo",
    "debit",
    "credit",
    "chart_mode",
    "scope",
];

#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub currency: &'a str,
    pub glosa: &'a str,
    pub diario: &'a str,
    pub simplificado: &'a str,
    pub mayor: &'a str,
    pub include_order_accounts: &'a str,
    pub chart_diario: &'a str,
    pub chart_simplificado: &'a str,
}

#[derive(Clone, Copy)]
enum Glosa {
    Principal,
    Movement,
}

impl Glosa {
    fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "principal" => Ok(Self::Principal),
            "movimientos" => Ok(Self::Movement),
            _ => Err("glosa must be principal or movimientos".into()),
        }
    }
}

#[derive(Clone, Copy)]
enum ChartMode {
    All,
    Empty,
    None,
}

impl ChartMode {
    fn parse(value: &str, format: &str) -> Result<Self, Box<dyn Error>> {
        match value {
            "all" => Ok(Self::All),
            "empty" => Ok(Self::Empty),
            "none" => Ok(Self::None),
            _ => Err(format!("format {format} chart mode must be all, empty, or none").into()),
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Empty => "empty",
            Self::None => "none",
        }
    }
}

struct Account {
    name: String,
    kind: String,
}

struct Movement {
    source_row: usize,
    date: String,
    subjournal: String,
    voucher: String,
    account: String,
    memo: String,
    debit: i128,
    credit: i128,
}

pub fn emitir(
    journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    periods: &Path,
    states: Option<&Path>,
    selection: Selection<'_>,
    mut out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selection.currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let glosa = Glosa::parse(selection.glosa)?;
    let include_order = flag(selection.include_order_accounts, "include-order-accounts")?;
    let books = [
        ("5.1", flag(selection.diario, "diario")?),
        ("5.2", flag(selection.simplificado, "simplificado")?),
        ("6.1", flag(selection.mayor, "mayor")?),
    ];
    let chart_diario = ChartMode::parse(selection.chart_diario, "5.3")?;
    let chart_simplificado = ChartMode::parse(selection.chart_simplificado, "5.4")?;
    if books.iter().all(|(_, selected)| !*selected)
        && matches!(chart_diario, ChartMode::None)
        && matches!(chart_simplificado, ChartMode::None)
    {
        return Err("select a book format or a chart file".into());
    }
    let month = periodos::ultimo_procesado(periods)?;

    let account_map = load_accounts(&fs::read(accounts)?)?;
    let subjournal_data = fs::read(subjournals)?;
    let valid_subjournals = subdiarios::codigos_validos(&subjournal_data)?;
    let subjournal_names = load_subjournal_names(&subjournal_data)?;
    let descriptions = match glosa {
        Glosa::Principal => load_descriptions(&fs::read(
            states.ok_or("states CSV is required for the principal glosa")?,
        )?)?,
        Glosa::Movement => HashMap::new(),
    };
    let mut movements = select_movements(
        &fs::read(journal)?,
        &month,
        &selection,
        glosa,
        &descriptions,
        &account_map,
        &valid_subjournals,
        include_order,
    )?;
    movements.sort_by(|left, right| {
        (&left.subjournal, &left.voucher, left.source_row).cmp(&(
            &right.subjournal,
            &right.voucher,
            right.source_row,
        ))
    });

    let mut writer = csv::Writer::from_writer(Vec::new());
    writer.write_record(HEADERS)?;
    for (book, selected) in books {
        if !selected {
            continue;
        }
        write_criteria(&mut writer, book, &month, &selection, include_order)?;
        let mut line_numbers = HashMap::<(String, String), usize>::new();
        for movement in &movements {
            let key = (movement.subjournal.clone(), movement.voucher.clone());
            let line = line_numbers.entry(key).or_default();
            *line += 1;
            write_movement(
                &mut writer,
                book,
                &month,
                &selection,
                include_order,
                movement,
                &subjournal_names,
                &account_map,
                *line,
            )?;
        }
    }
    write_chart(
        &mut writer,
        "5.3",
        chart_diario,
        &month,
        selection.currency,
        selection.glosa,
        include_order,
        &account_map,
    )?;
    write_chart(
        &mut writer,
        "5.4",
        chart_simplificado,
        &month,
        selection.currency,
        selection.glosa,
        include_order,
        &account_map,
    )?;
    writer.flush()?;
    out.write_all(&writer.into_inner()?)?;
    Ok(())
}

fn flag(value: &str, name: &str) -> Result<bool, Box<dyn Error>> {
    match value {
        "S" => Ok(true),
        "N" => Ok(false),
        _ => Err(format!("{name} must be S or N").into()),
    }
}

fn load_accounts(data: &[u8]) -> Result<BTreeMap<String, Account>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut accounts = BTreeMap::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if let Some(deleted_column) = deleted_column
            && deleted(row.get(deleted_column).unwrap_or_default())?
        {
            continue;
        }
        if row[code].is_empty() || row[name].is_empty() {
            return Err(format!("account row {row_number} has no code or name").into());
        }
        let kind_value = row[kind].to_owned();
        if !matches!(kind_value.as_str(), "A" | "P" | "G" | "V" | "O" | "M" | "X") {
            return Err(format!("account row {row_number} has an invalid type").into());
        }
        if accounts
            .insert(
                row[code].to_owned(),
                Account {
                    name: row[name].to_owned(),
                    kind: kind_value,
                },
            )
            .is_some()
        {
            return Err(format!("duplicate account {}", &row[code]).into());
        }
    }
    Ok(accounts)
}

fn load_subjournal_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let code = column(&headers, "code")?;
    let name = column(&headers, "name")?;
    let mut names = HashMap::new();
    for row in reader.records() {
        let row = row?;
        names.insert(row[code].to_owned(), row[name].to_owned());
    }
    Ok(names)
}

fn load_descriptions(
    data: &[u8],
) -> Result<HashMap<(String, String, String), String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let Some(description) = optional_column(&headers, "description")? else {
        return Ok(HashMap::new());
    };
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let mut descriptions = HashMap::new();
    for row in reader.records() {
        let row = row?;
        descriptions.insert(
            (
                row[date].to_owned(),
                row[subjournal].to_owned(),
                row[voucher].to_owned(),
            ),
            row[description].to_owned(),
        );
    }
    Ok(descriptions)
}

fn select_movements(
    data: &[u8],
    month: &str,
    selection: &Selection<'_>,
    glosa: Glosa,
    descriptions: &HashMap<(String, String, String), String>,
    accounts: &BTreeMap<String, Account>,
    valid_subjournals: &HashSet<String>,
    include_order: bool,
) -> Result<Vec<Movement>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let subjournal = column(&headers, "subjournal")?;
    let voucher = column(&headers, "voucher")?;
    let currency = column(&headers, "currency")?;
    let account = column(&headers, "account")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let memo = optional_column(&headers, "memo")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let month_prefix = format!("{month}-");
    let mut movements = Vec::new();

    for (index, row) in reader.records().enumerate() {
        let row = row?;
        if journal_row_is_deleted(&row, deleted_column, index + 2)? {
            continue;
        }
        if row.get(currency) != Some(selection.currency) || !row[date].starts_with(&month_prefix) {
            continue;
        }
        let row_number = index + 2;
        if !comprobantes::valid_date(&row[date]) {
            return Err(format!("row {row_number}: invalid voucher date").into());
        }
        let book = row[subjournal].trim();
        if book.is_empty()
            || (!valid_subjournals.contains(book) && !subdiarios::is_system_code(book))
        {
            return Err(format!("row {row_number}: unknown subjournal {book}").into());
        }
        if row[voucher].trim().is_empty() {
            return Err(format!("row {row_number}: missing voucher key").into());
        }
        let account_code = row[account].trim();
        let account_info = accounts
            .get(account_code)
            .ok_or_else(|| format!("row {row_number}: unknown account {account_code}"))?;
        if account_info.kind == "O" && !include_order {
            continue;
        }
        let amount = cents(&row[amount]).map_err(|error| format!("row {row_number}: {error}"))?;
        let (debit, credit) = match &row[side] {
            "D" | "+" => (amount, 0),
            "H" | "-" => (0, amount),
            _ => return Err(format!("row {row_number}: invalid debit/credit side").into()),
        };
        let memo_value = match glosa {
            Glosa::Principal => descriptions
                .get(&(
                    row[date].to_owned(),
                    book.to_owned(),
                    row[voucher].to_owned(),
                ))
                .cloned()
                .unwrap_or_default(),
            Glosa::Movement => value_at(&row, memo).to_owned(),
        };
        movements.push(Movement {
            source_row: row_number,
            date: row[date].to_owned(),
            subjournal: book.to_owned(),
            voucher: row[voucher].to_owned(),
            account: account_code.to_owned(),
            memo: memo_value,
            debit,
            credit,
        });
    }
    Ok(movements)
}

fn write_criteria(
    writer: &mut csv::Writer<Vec<u8>>,
    book: &str,
    month: &str,
    selection: &Selection<'_>,
    include_order: bool,
) -> Result<(), Box<dyn Error>> {
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "criteria".to_owned();
    row[1] = book.to_owned();
    row[2] = month.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.glosa.to_owned();
    row[5] = yes_no(include_order).to_owned();
    row[18] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_movement(
    writer: &mut csv::Writer<Vec<u8>>,
    book: &str,
    month: &str,
    selection: &Selection<'_>,
    include_order: bool,
    movement: &Movement,
    subjournal_names: &HashMap<String, String>,
    accounts: &BTreeMap<String, Account>,
    line: usize,
) -> Result<(), Box<dyn Error>> {
    let account = accounts
        .get(&movement.account)
        .ok_or_else(|| format!("unknown account {}", movement.account))?;
    let mut row = vec![String::new(); HEADERS.len()];
    row[0] = "movement".to_owned();
    row[1] = book.to_owned();
    row[2] = month.to_owned();
    row[3] = selection.currency.to_owned();
    row[4] = selection.glosa.to_owned();
    row[5] = yes_no(include_order).to_owned();
    row[6] = movement.date.clone();
    row[7] = movement.subjournal.clone();
    row[8] = subjournal_names
        .get(&movement.subjournal)
        .cloned()
        .unwrap_or_default();
    row[9] = movement.voucher.clone();
    row[10] = line.to_string();
    row[11] = movement.account.clone();
    row[12] = account.name.clone();
    row[13] = account.kind.clone();
    row[14] = movement.memo.clone();
    row[15] = money(movement.debit);
    row[16] = money(movement.credit);
    row[18] = "partial".to_owned();
    writer.write_record(row)?;
    Ok(())
}

fn write_chart(
    writer: &mut csv::Writer<Vec<u8>>,
    book: &str,
    mode: ChartMode,
    month: &str,
    currency: &str,
    glosa: &str,
    include_order: bool,
    accounts: &BTreeMap<String, Account>,
) -> Result<(), Box<dyn Error>> {
    let mut criteria = vec![String::new(); HEADERS.len()];
    criteria[0] = "chart_option".to_owned();
    criteria[1] = book.to_owned();
    criteria[2] = month.to_owned();
    criteria[3] = currency.to_owned();
    criteria[4] = glosa.to_owned();
    criteria[5] = yes_no(include_order).to_owned();
    criteria[17] = mode.as_str().to_owned();
    criteria[18] = "partial".to_owned();
    writer.write_record(criteria)?;
    if !matches!(mode, ChartMode::All) {
        return Ok(());
    }
    for (code, account) in accounts {
        if account.kind == "O" && !include_order {
            continue;
        }
        let mut row = vec![String::new(); HEADERS.len()];
        row[0] = "chart_account".to_owned();
        row[1] = book.to_owned();
        row[2] = month.to_owned();
        row[5] = yes_no(include_order).to_owned();
        row[11] = code.clone();
        row[12] = account.name.clone();
        row[13] = account.kind.clone();
        row[17] = mode.as_str().to_owned();
        row[18] = "partial".to_owned();
        writer.write_record(row)?;
    }
    Ok(())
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
    let column = matches.next();
    if matches.next().is_some() {
        return Err(format!("CSV has more than one {name} column").into());
    }
    Ok(column)
}

fn value_at(row: &csv::StringRecord, index: Option<usize>) -> &str {
    index.map(|index| &row[index]).unwrap_or("")
}

fn yes_no(value: bool) -> &'static str {
    if value { "S" } else { "N" }
}
