use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{consolidacion, lado_asiento::LadoAsiento, periodos, plan_de_cuentas},
    vouchers::{column, deleted},
};
use std::{
    collections::{BTreeMap, HashMap},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

#[derive(Default)]
struct Totals {
    debit: i128,
    credit: i128,
}

#[derive(Default)]
struct AccountCurrencyTotals {
    name: String,
    kind: String,
    mn: Totals,
    us: Totals,
}

#[derive(Clone, Copy, Default)]
pub struct Filters<'a> {
    pub account_start: Option<&'a str>,
    pub account_end: Option<&'a str>,
    pub currency: Option<&'a str>,
}

#[derive(Default)]
struct GroupTotals {
    debit: i128,
    credit: i128,
}

pub fn emitir(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    filters: Filters<'_>,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    periodos::validar_consolidado(periods, month)?;
    let filters = normalize_filters(filters)?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = account_names(&account_data)?;
    consolidacion::verificar_meses_hasta(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        cost_centers,
        annexes,
        document_types,
    )?;
    let totals = acumular(&journal_data, month)?;
    escribir(totals, &account_names, &account_settings, filters, out)
}

pub fn emitir_monedas(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    account_start: Option<&str>,
    account_end: Option<&str>,
    include_exchange_rate: bool,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut detail = Vec::new();
    emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Filters {
            account_start,
            account_end,
            currency: None,
        },
        cost_centers,
        annexes,
        document_types,
        &mut detail,
    )?;

    emitir_monedas_detalle(&detail, include_exchange_rate, out)
}

pub(crate) fn emitir_monedas_diario(
    journal: &Path,
    accounts: &Path,
    month: &str,
    account_start: Option<&str>,
    account_end: Option<&str>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let filters = normalize_filters(Filters {
        account_start,
        account_end,
        currency: None,
    })?;
    let journal_data = fs::read(journal)?;
    let account_data = fs::read(accounts)?;
    let account_settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let account_names = account_names(&account_data)?;
    let totals = acumular(&journal_data, month)?;
    let mut detail = Vec::new();
    escribir(
        totals,
        &account_names,
        &account_settings,
        filters,
        &mut detail,
    )?;
    emitir_monedas_detalle(&detail, false, out)
}

fn emitir_monedas_detalle(
    detail: &[u8],
    include_exchange_rate: bool,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(detail);
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let name = column(&headers, "name")?;
    let kind = column(&headers, "type")?;
    let currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let mut totals = BTreeMap::<String, AccountCurrencyTotals>::new();
    for row in reader.records() {
        let row = row?;
        let account_totals =
            totals
                .entry(row[account].to_owned())
                .or_insert_with(|| AccountCurrencyTotals {
                    name: row[name].to_owned(),
                    kind: row[kind].to_owned(),
                    ..AccountCurrencyTotals::default()
                });
        if account_totals.name != row[name] || account_totals.kind != row[kind] {
            return Err(format!("inconsistent chart details for account {}", &row[account]).into());
        }
        let currency_totals = match &row[currency] {
            "MN" => &mut account_totals.mn,
            "US" => &mut account_totals.us,
            value => return Err(format!("unsupported balance currency {value}").into()),
        };
        currency_totals.debit = currency_totals
            .debit
            .checked_add(cents(&row[debit])?)
            .ok_or("balance total overflow")?;
        currency_totals.credit = currency_totals
            .credit
            .checked_add(cents(&row[credit])?)
            .ok_or("balance total overflow")?;
    }

    let mut writer = csv::Writer::from_writer(out);
    let mut output_headers = vec![
        "account",
        "name",
        "type",
        "mn_debit",
        "mn_credit",
        "mn_debit_balance",
        "mn_credit_balance",
        "us_debit",
        "us_credit",
        "us_debit_balance",
        "us_credit_balance",
    ];
    if include_exchange_rate {
        output_headers.push("exchange_rate");
    }
    writer.write_record(output_headers)?;
    for (account, totals) in totals {
        let mn_net = totals
            .mn
            .debit
            .checked_sub(totals.mn.credit)
            .ok_or("balance difference overflow")?;
        let mn_debit_balance = mn_net.max(0);
        let mn_credit_balance = if mn_net < 0 {
            mn_net.checked_neg().ok_or("balance difference overflow")?
        } else {
            0
        };
        let us_net = totals
            .us
            .debit
            .checked_sub(totals.us.credit)
            .ok_or("balance difference overflow")?;
        let us_debit_balance = us_net.max(0);
        let us_credit_balance = if us_net < 0 {
            us_net.checked_neg().ok_or("balance difference overflow")?
        } else {
            0
        };
        let mut output = vec![
            account,
            totals.name,
            totals.kind,
            money(totals.mn.debit),
            money(totals.mn.credit),
            money(mn_debit_balance),
            money(mn_credit_balance),
            money(totals.us.debit),
            money(totals.us.credit),
            money(us_debit_balance),
            money(us_credit_balance),
        ];
        if include_exchange_rate {
            output.push(exchange_rate_from_balances(mn_net, us_net)?);
        }
        writer.write_record(output)?;
    }
    writer.flush()?;
    Ok(())
}

fn exchange_rate_from_balances(
    mn_balance: i128,
    us_balance: i128,
) -> Result<String, Box<dyn Error>> {
    if us_balance == 0 {
        return Ok(String::new());
    }
    let scaled_mn = mn_balance
        .checked_mul(10_000)
        .ok_or("exchange-rate calculation overflow")?;
    let rounded = round_ratio_to_even(scaled_mn, us_balance)?;
    let absolute = rounded
        .checked_abs()
        .ok_or("exchange-rate formatting overflow")?;
    let sign = if rounded < 0 { "-" } else { "" };
    Ok(format!(
        "{sign}{}.{:04}",
        absolute / 10_000,
        absolute % 10_000
    ))
}

fn round_ratio_to_even(numerator: i128, denominator: i128) -> Result<i128, Box<dyn Error>> {
    if denominator == 0 {
        return Err("exchange-rate denominator cannot be zero".into());
    }
    let negative = (numerator < 0) != (denominator < 0);
    let absolute_numerator = numerator
        .checked_abs()
        .ok_or("exchange-rate calculation overflow")?;
    let absolute_denominator = denominator
        .checked_abs()
        .ok_or("exchange-rate calculation overflow")?;
    let quotient = absolute_numerator / absolute_denominator;
    let remainder = absolute_numerator % absolute_denominator;
    let round_up = remainder > absolute_denominator - remainder
        || (remainder == absolute_denominator - remainder && quotient % 2 == 1);
    let rounded = if round_up {
        quotient
            .checked_add(1)
            .ok_or("exchange-rate calculation overflow")?
    } else {
        quotient
    };
    if negative {
        rounded
            .checked_neg()
            .ok_or_else(|| "exchange-rate calculation overflow".into())
    } else {
        Ok(rounded)
    }
}

pub fn emitir_por_nivel(
    periods: &Path,
    states: &Path,
    journal: &Path,
    accounts: &Path,
    rates: &Path,
    month: &str,
    level: &str,
    currency: &str,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let digits = match level {
        "2" => 2,
        "3" => 3,
        "4" => 4,
        _ => return Err("balance level must be 2, 3, or 4 digits".into()),
    };
    if !matches!(currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }

    let mut detail = Vec::new();
    emitir(
        periods,
        states,
        journal,
        accounts,
        rates,
        month,
        Filters {
            currency: Some(currency),
            ..Filters::default()
        },
        cost_centers,
        annexes,
        document_types,
        &mut detail,
    )?;

    let account_data = fs::read(accounts)?;
    let names = account_names(&account_data)?;
    let settings = plan_de_cuentas::load_account_settings(&account_data)?;
    let mut reader = csv::Reader::from_reader(detail.as_slice());
    let headers = reader.headers()?.clone();
    let account = column(&headers, "account")?;
    let row_currency = column(&headers, "currency")?;
    let debit = column(&headers, "debit")?;
    let credit = column(&headers, "credit")?;
    let mut groups: BTreeMap<String, GroupTotals> = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let code = &row[account];
        let title = code.get(..digits).ok_or_else(|| {
            format!("account {code} is shorter than the {digits}-digit balance level")
        })?;
        let group = groups.entry(title.to_owned()).or_default();
        group.debit = group
            .debit
            .checked_add(cents(&row[debit])?)
            .ok_or("balance total overflow")?;
        group.credit = group
            .credit
            .checked_add(cents(&row[credit])?)
            .ok_or("balance total overflow")?;
        if &row[row_currency] != currency {
            return Err("balance currency filter returned an unexpected currency".into());
        }
    }

    let level = level.to_owned();
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "level",
        "currency",
        "debit",
        "credit",
        "debit_balance",
        "credit_balance",
    ])?;
    for (code, totals) in groups {
        if !settings.get(&code).is_some_and(|account| {
            account.kind == crate::contabilidad::plan_de_cuentas::TipoCuenta::X
        }) {
            return Err(format!("balance level requires title account {code}").into());
        }
        let name = names
            .get(&code)
            .ok_or_else(|| format!("balance level requires title account {code}"))?;
        let net = totals
            .debit
            .checked_sub(totals.credit)
            .ok_or("balance difference overflow")?;
        let debit_balance = net.max(0);
        let credit_balance = if net < 0 {
            net.checked_neg().ok_or("balance difference overflow")?
        } else {
            0
        };
        writer.write_record([
            code.as_str(),
            name,
            level.as_str(),
            currency,
            &money(totals.debit),
            &money(totals.credit),
            &money(debit_balance),
            &money(credit_balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn acumular(
    journal_data: &[u8],
    month: &str,
) -> Result<BTreeMap<(String, String), Totals>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_reader(journal_data);
    let headers = reader.headers()?.clone();
    let date = column(&headers, "date")?;
    let account = column(&headers, "account")?;
    let currency = column(&headers, "currency")?;
    let side = column(&headers, "side")?;
    let amount = column(&headers, "amount")?;
    let deleted_column = headers.iter().position(|header| header == "_deleted");
    let mut totals: BTreeMap<(String, String), Totals> = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        if let Some(index) = deleted_column {
            if deleted(&row[index])? {
                continue;
            }
        }
        if &row[date][..7] > month {
            continue;
        }
        let account_code = row[account].to_owned();
        let currency_code = row[currency].to_owned();
        if currency_code.is_empty() {
            return Err("currency is required".into());
        }
        let amount = cents(&row[amount])?;
        let totals = totals.entry((account_code, currency_code)).or_default();
        let side = LadoAsiento::from_detail_code(&row[side]).ok_or("invalid debit/credit side")?;
        let total = if side.is_debit() {
            &mut totals.debit
        } else {
            &mut totals.credit
        };
        *total = total.checked_add(amount).ok_or("balance total overflow")?;
    }
    Ok(totals)
}

fn escribir(
    totals: BTreeMap<(String, String), Totals>,
    account_names: &HashMap<String, String>,
    account_settings: &HashMap<String, plan_de_cuentas::AccountSettings>,
    filters: Filters<'_>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record([
        "account",
        "name",
        "type",
        "currency",
        "debit",
        "credit",
        "debit_balance",
        "credit_balance",
    ])?;
    for ((account, currency), total) in totals {
        if filters
            .account_start
            .is_some_and(|start| account.as_str() < start)
            || filters
                .account_end
                .is_some_and(|end| account.as_str() > end)
            || filters
                .currency
                .is_some_and(|selected| currency != selected)
        {
            continue;
        }
        let net = total
            .debit
            .checked_sub(total.credit)
            .ok_or("balance difference overflow")?;
        let debit_balance = net.max(0);
        let credit_balance = if net < 0 {
            net.checked_neg().ok_or("balance difference overflow")?
        } else {
            0
        };
        let name = account_names
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?;
        let kind = account_settings
            .get(&account)
            .ok_or_else(|| format!("unknown account {account}"))?
            .kind;
        let kind = kind.code();
        writer.write_record([
            &account,
            name,
            kind,
            &currency,
            &money(total.debit),
            &money(total.credit),
            &money(debit_balance),
            &money(credit_balance),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn normalize_filters<'a>(filters: Filters<'a>) -> Result<Filters<'a>, Box<dyn Error>> {
    let account_start = normalize_account_bound(filters.account_start)?;
    let account_end = normalize_account_bound(filters.account_end)?;
    if let (Some(start), Some(end)) = (account_start, account_end)
        && start > end
    {
        return Err("account range start must not be after end".into());
    }
    let currency = match filters.currency {
        None | Some("-") => None,
        Some(value) if !value.is_empty() => Some(value),
        Some(_) => return Err("currency filter cannot be empty".into()),
    };
    Ok(Filters {
        account_start,
        account_end,
        currency,
    })
}

fn normalize_account_bound<'a>(value: Option<&'a str>) -> Result<Option<&'a str>, Box<dyn Error>> {
    match value {
        None | Some("-") => Ok(None),
        Some(code)
            if !code.is_empty()
                && code.len() <= 8
                && code.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            Ok(Some(code))
        }
        Some(_) => Err("account bound must be - or one to eight digits".into()),
    }
}

fn account_names(data: &[u8]) -> Result<HashMap<String, String>, Box<dyn Error>> {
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
