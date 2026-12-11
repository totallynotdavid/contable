use super::{
    anexos, comprobantes, honorarios, plan_de_cuentas, subdiarios, tipo_cambio, tipos_documento,
};
use crate::vouchers::{cents, column, deleted};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::Write,
    path::Path,
};

const LEGACY_PROFILE_FIELDS: [&str; 4] = [
    "provider_birth_date",
    "pension_system",
    "pension_institution",
    "commission_type",
];
const PENSION_FIELDS: [&str; 8] = [
    "conversion_type",
    "rate_date",
    "rate_selection",
    "custom_rate",
    "calculate_pension",
    "pension_contribution",
    "pension_commission",
    "pension_insurance",
];
const PENSION_RATE_HEADERS: [&str; 6] = [
    "system",
    "institution",
    "contribution_rate",
    "mixed_commission_rate",
    "flow_commission_rate",
    "insurance_rate",
];
const LEGACY_PENSION_RATE_HEADERS: [&str; 10] = [
    "_deleted",
    "SP_CCODIGO",
    "SP_CTPSIST",
    "SP_CDESCRI",
    "SP_NAPORTA",
    "SP_NMIXTAS",
    "SP_NFLUTAS",
    "SP_NPRITAS",
    "SP_DFECVIG",
    "SP_CEDITAR",
];
const DECIMAL_SCALE: i128 = 10_000_000;
const PENSION_RATE_SCALE: i128 = 10_000;
const PERCENT_DENOMINATOR: i128 = PENSION_RATE_SCALE * 100;

#[derive(Clone, Copy)]
struct Rates {
    contribution: i128,
    mixed_commission: i128,
    flow_commission: i128,
    insurance: i128,
}

#[derive(Clone, Copy)]
struct Deductions {
    rent: i128,
    contribution: i128,
    commission: i128,
    insurance: i128,
}

impl Deductions {
    fn pension_total(self) -> Result<i128, Box<dyn Error>> {
        self.contribution
            .checked_add(self.commission)
            .and_then(|value| value.checked_add(self.insurance))
            .ok_or_else(|| "pension amount overflow".into())
    }

    fn total(self) -> Result<i128, Box<dyn Error>> {
        self.rent
            .checked_add(self.pension_total()?)
            .ok_or_else(|| "honorarios deductions overflow".into())
    }
}

pub fn inicializar_tarifas(out: impl Write) -> Result<(), Box<dyn Error>> {
    write_rate_rows(&[], out)
}

fn parse_rate(value: &str) -> Result<i128, Box<dyn Error>> {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 4
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
        || (value.ends_with('.') && fraction.is_empty())
    {
        return Err("pension rates must be decimals with at most four fractional digits".into());
    }
    let whole = whole.parse::<i128>()?;
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction
            .parse::<i128>()?
            .checked_mul(10_i128.pow((4 - fraction.len()) as u32))
            .ok_or("pension rate overflow")?
    };
    let rate = whole
        .checked_mul(PENSION_RATE_SCALE)
        .and_then(|whole| whole.checked_add(fraction))
        .ok_or("pension rate overflow")?;
    if !(0..=100 * PENSION_RATE_SCALE).contains(&rate) {
        return Err("pension rates must be between 0 and 100 percent".into());
    }
    Ok(rate)
}

fn read_rate_rows(path: &Path) -> Result<Vec<csv::StringRecord>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(PENSION_RATE_HEADERS) {
        return Err(format!(
            "pension rate columns must be {}",
            PENSION_RATE_HEADERS.join(",")
        )
        .into());
    }

    let mut rows = Vec::new();
    for row in reader.records() {
        rows.push(row?);
    }
    parse_rates(&rows)?;
    Ok(rows)
}

fn parse_rates(
    rows: &[csv::StringRecord],
) -> Result<BTreeMap<(String, String), Rates>, Box<dyn Error>> {
    let mut rates = BTreeMap::new();
    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 2;
        if row.len() != PENSION_RATE_HEADERS.len() {
            return Err(format!(
                "pension rate row {row_number} must contain {} fields",
                PENSION_RATE_HEADERS.len()
            )
            .into());
        }
        let system = row[0].to_owned();
        let institution = row[1].to_owned();
        if !matches!(system.as_str(), "01" | "02")
            || institution.is_empty()
            || institution.len() > 18
            || !institution.bytes().all(|byte| byte.is_ascii_alphanumeric())
        {
            return Err(format!("pension rate row {row_number} has an invalid key").into());
        }
        let contribution = parse_rate(&row[2])?;
        let value = if system == "01" {
            for unused_rate in [&row[3], &row[4], &row[5]] {
                if !unused_rate.is_empty() && parse_rate(unused_rate)? != 0 {
                    return Err(format!(
                        "ONP rate row {row_number} may only set contribution_rate"
                    )
                    .into());
                }
            }
            Rates {
                contribution,
                mixed_commission: 0,
                flow_commission: 0,
                insurance: 0,
            }
        } else {
            Rates {
                contribution,
                mixed_commission: parse_rate(&row[3])?,
                flow_commission: parse_rate(&row[4])?,
                insurance: parse_rate(&row[5])?,
            }
        };
        if rates
            .insert((system.clone(), institution.clone()), value)
            .is_some()
        {
            return Err(format!(
                "duplicate pension rate for system {system} and institution {institution}"
            )
            .into());
        }
    }
    Ok(rates)
}

fn load_rates(path: &Path) -> Result<BTreeMap<(String, String), Rates>, Box<dyn Error>> {
    parse_rates(&read_rate_rows(path)?)
}

fn read_rate_entry(path: &Path) -> Result<csv::StringRecord, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    if reader.headers()?.iter().ne(PENSION_RATE_HEADERS) {
        return Err(format!(
            "pension rate columns must be {}",
            PENSION_RATE_HEADERS.join(",")
        )
        .into());
    }
    let row = reader
        .records()
        .next()
        .ok_or("pension rate entry is empty")??;
    if reader.records().next().is_some() {
        return Err("pension rate entry must contain one row".into());
    }
    parse_rates(std::slice::from_ref(&row))?;
    Ok(row)
}

fn pension_rate_key(system: &str, institution: &str) -> Result<(String, String), Box<dyn Error>> {
    if !matches!(system, "01" | "02")
        || institution.is_empty()
        || institution.len() > 18
        || !institution.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("invalid pension rate key".into());
    }
    Ok((system.to_owned(), institution.to_owned()))
}

fn write_rate_rows(rows: &[csv::StringRecord], out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(PENSION_RATE_HEADERS)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar_tarifas(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    write_rate_rows(&read_rate_rows(path)?, out)
}

pub fn consultar_tarifa(
    path: &Path,
    system: &str,
    institution: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = pension_rate_key(system, institution)?;
    let rows = read_rate_rows(path)?;
    let matches: Vec<_> = rows
        .iter()
        .filter(|row| row[0] == key.0 && row[1] == key.1)
        .cloned()
        .collect();
    if matches.is_empty() {
        return Err("pension rate not found".into());
    }
    write_rate_rows(&matches, out)
}

fn validate_tariff_institution(
    settings_path: &Path,
    annexes_path: &Path,
    institution: &str,
) -> Result<(), Box<dyn Error>> {
    let settings = honorarios::parse(&fs::read(settings_path)?)?;
    let annex_type = required_setting(&settings, "anexo-pension")?;
    let annex_keys = anexos::load_keys(&fs::read(annexes_path)?)?;
    if !annex_keys.contains(&(annex_type.to_owned(), institution.to_owned())) {
        return Err(format!(
            "pension institution {institution} must exist in annex type {annex_type}"
        )
        .into());
    }
    Ok(())
}

pub fn importar_tarifas(
    settings_path: &Path,
    annexes_path: &Path,
    legacy_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(legacy_path)?;
    let headers = reader.headers()?.clone();
    if headers.iter().ne(LEGACY_PENSION_RATE_HEADERS) {
        return Err(format!(
            "legacy pension rate columns must be {}",
            LEGACY_PENSION_RATE_HEADERS.join(",")
        )
        .into());
    }
    let deleted_column = column(&headers, "_deleted")?;
    let code_column = column(&headers, "SP_CCODIGO")?;
    let system_column = column(&headers, "SP_CTPSIST")?;
    let contribution_column = column(&headers, "SP_NAPORTA")?;
    let mixed_column = column(&headers, "SP_NMIXTAS")?;
    let flow_column = column(&headers, "SP_NFLUTAS")?;
    let insurance_column = column(&headers, "SP_NPRITAS")?;

    let mut rows = Vec::new();
    for (index, row) in reader.records().enumerate() {
        let row = row?;
        let row_number = index + 2;
        if row.len() != headers.len() {
            return Err(format!("CSISPEN row {row_number} has the wrong field count").into());
        }
        if deleted(&row[deleted_column])
            .map_err(|error| format!("CSISPEN row {row_number}: {error}"))?
        {
            continue;
        }

        let system = row[system_column].trim();
        let institution = row[code_column].trim();
        validate_tariff_institution(settings_path, annexes_path, institution)
            .map_err(|error| format!("CSISPEN row {row_number}: {error}"))?;
        rows.push(csv::StringRecord::from(vec![
            system.to_owned(),
            institution.to_owned(),
            row[contribution_column].trim().to_owned(),
            row[mixed_column].trim().to_owned(),
            row[flow_column].trim().to_owned(),
            row[insurance_column].trim().to_owned(),
        ]));
    }
    parse_rates(&rows)?;
    write_rate_rows(&rows, out)
}

pub fn agregar_tarifa(
    settings_path: &Path,
    annexes_path: &Path,
    rates_path: &Path,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut rows = read_rate_rows(rates_path)?;
    let entry = read_rate_entry(entry_path)?;
    validate_tariff_institution(settings_path, annexes_path, &entry[1])?;
    rows.push(entry);
    parse_rates(&rows)?;
    write_rate_rows(&rows, out)
}

pub fn modificar_tarifa(
    settings_path: &Path,
    annexes_path: &Path,
    rates_path: &Path,
    system: &str,
    institution: &str,
    entry_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = pension_rate_key(system, institution)?;
    let mut rows = read_rate_rows(rates_path)?;
    let replacement = read_rate_entry(entry_path)?;
    if replacement[0] != key.0 || replacement[1] != key.1 {
        return Err(
            "replacement pension rate identity must match the selected system and institution"
                .into(),
        );
    }
    validate_tariff_institution(settings_path, annexes_path, institution)?;
    let index = rows
        .iter()
        .position(|row| row[0] == key.0 && row[1] == key.1)
        .ok_or("pension rate not found")?;
    rows[index] = replacement;
    parse_rates(&rows)?;
    write_rate_rows(&rows, out)
}

pub fn eliminar_tarifa(
    path: &Path,
    system: &str,
    institution: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let key = pension_rate_key(system, institution)?;
    let mut rows = read_rate_rows(path)?;
    let index = rows
        .iter()
        .position(|row| row[0] == key.0 && row[1] == key.1)
        .ok_or("pension rate not found")?;
    rows.remove(index);
    write_rate_rows(&rows, out)
}

fn receipt_headers(include_description: bool, legacy_profile: bool) -> Vec<&'static str> {
    let mut headers = honorarios::RECEIPT_HEADERS.to_vec();
    if include_description {
        headers.push(honorarios::VOUCHER_DESCRIPTION);
    }
    if legacy_profile {
        headers.extend(LEGACY_PROFILE_FIELDS);
    }
    headers.extend(PENSION_FIELDS);
    headers
}

fn load_receipt(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let headers_expected = receipt_headers(false, false);
    let headers_with_description = receipt_headers(true, false);
    let legacy_headers_expected = receipt_headers(false, true);
    let legacy_headers_with_description = receipt_headers(true, true);
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let legacy_profile = headers.iter().eq(legacy_headers_expected.iter().copied())
        || headers
            .iter()
            .eq(legacy_headers_with_description.iter().copied());
    let valid_headers = headers.iter().eq(headers_expected.iter().copied())
        || headers.iter().eq(headers_with_description.iter().copied())
        || legacy_profile;
    if !valid_headers {
        return Err(format!(
            "pension receipt columns must be {} or {} (or the legacy profile form)",
            headers_expected.join(","),
            headers_with_description.join(",")
        )
        .into());
    }
    let record = reader
        .records()
        .next()
        .ok_or("pension receipt has no rows")??;
    if record.len() != headers.len() || reader.records().next().is_some() {
        return Err("pension receipt must contain exactly one row".into());
    }
    let mut receipt: HashMap<String, String> = headers
        .iter()
        .zip(record.iter())
        .map(|(header, value)| {
            (
                header.to_owned(),
                if value == "-" {
                    String::new()
                } else {
                    value.to_owned()
                },
            )
        })
        .collect();
    receipt
        .entry(honorarios::VOUCHER_DESCRIPTION.to_owned())
        .or_default();
    receipt.insert(
        "__legacy_provider_profile".to_owned(),
        legacy_profile.to_string(),
    );
    for field in LEGACY_PROFILE_FIELDS {
        receipt.entry(field.to_owned()).or_default();
    }
    Ok(receipt)
}

fn apply_provider_profile(
    receipt: &mut HashMap<String, String>,
    profile: Option<anexos::HonorarioPensionProfile>,
) -> Result<(), Box<dyn Error>> {
    let legacy_input = receipt["__legacy_provider_profile"] == "true";
    let profile_values = profile
        .map(|profile| {
            let _cuspp = profile.cuspp;
            [
                profile.birth_date,
                profile.system,
                profile.institution,
                profile.commission_type,
            ]
        })
        .unwrap_or_default();
    for (field, configured) in LEGACY_PROFILE_FIELDS.into_iter().zip(profile_values) {
        let supplied = receipt.get(field).cloned().unwrap_or_default();
        if legacy_input && !supplied.is_empty() && !configured.is_empty() && supplied != configured
        {
            return Err(
                format!("receipt {field} does not match the selected provider profile").into(),
            );
        }
        receipt.insert(
            field.to_owned(),
            if configured.is_empty() {
                supplied
            } else {
                configured
            },
        );
    }
    Ok(())
}

fn required_setting<'a>(
    settings: &'a honorarios::Settings,
    code: &str,
) -> Result<&'a str, Box<dyn Error>> {
    honorarios::setting(settings, "parametros", code)
        .ok_or_else(|| format!("honorarios parameter {code} is required").into())
}

fn required_account<'a>(
    settings: &'a honorarios::Settings,
    code: &str,
) -> Result<&'a str, Box<dyn Error>> {
    honorarios::setting(settings, "cuenta-pension", code)
        .ok_or_else(|| format!("honorarios pension account {code} is required").into())
}

fn rate_for(
    receipt: &HashMap<String, String>,
    exchange_rates: &Path,
) -> Result<i128, Box<dyn Error>> {
    if receipt["currency"] == "MN" {
        return Ok(DECIMAL_SCALE);
    }

    let date = &receipt["date"];
    let value = match receipt["conversion_type"].as_str() {
        "M" | "V" => {
            let selection = if receipt["conversion_type"] == "M" {
                "buy"
            } else {
                "sell"
            };
            tipo_cambio::resolver_tasa(exchange_rates, date, "US", selection)?
        }
        "F" => {
            if !comprobantes::valid_date(&receipt["rate_date"]) {
                return Err("rate_date is required for fixed-date conversion".into());
            }
            let selection = match receipt["rate_selection"].as_str() {
                "M" => "buy",
                "V" => "sell",
                _ => return Err("rate_selection must be M or V".into()),
            };
            tipo_cambio::resolver_tasa(exchange_rates, &receipt["rate_date"], "US", selection)?
        }
        "C" => receipt["custom_rate"].clone(),
        _ => return Err("USD receipt needs conversion_type M, V, F, or C".into()),
    };
    let scaled = decimal_scaled(&value)?;
    if scaled <= 0 {
        return Err("exchange rate must be positive".into());
    }
    Ok(scaled)
}

fn decimal_scaled(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() || value.starts_with('-') || value.starts_with('+') {
        return Err("exchange rate must be a positive decimal".into());
    }
    let mut parts = value.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || whole.is_empty()
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || fraction.len() > 7
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err("exchange rate must have at most seven decimal places".into());
    }
    let whole = whole.parse::<i128>()?;
    let mut fractional = fraction.to_owned();
    fractional.extend(std::iter::repeat_n('0', 7 - fractional.len()));
    let fractional = if fractional.is_empty() {
        0
    } else {
        fractional.parse::<i128>()?
    };
    whole
        .checked_mul(DECIMAL_SCALE)
        .and_then(|value| value.checked_add(fractional))
        .ok_or_else(|| "exchange rate overflow".into())
}

fn convert_to_local(amount: i128, rate: i128) -> Result<i128, Box<dyn Error>> {
    amount
        .checked_mul(rate)
        .and_then(|value| value.checked_add(DECIMAL_SCALE / 2))
        .map(|value| value / DECIMAL_SCALE)
        .ok_or_else(|| "currency conversion overflow".into())
}

fn convert_from_local(amount: i128, rate: i128) -> Result<i128, Box<dyn Error>> {
    amount
        .checked_mul(DECIMAL_SCALE)
        .and_then(|value| value.checked_add(rate / 2))
        .map(|value| value / rate)
        .ok_or_else(|| "currency conversion overflow".into())
}

fn percent(amount: i128, rate: i128) -> Result<i128, Box<dyn Error>> {
    amount
        .checked_mul(rate)
        .and_then(|value| value.checked_add(PERCENT_DENOMINATOR / 2))
        .map(|value| value / PERCENT_DENOMINATOR)
        .ok_or_else(|| "honorarios percentage calculation overflow".into())
}

fn override_or_calculate(value: &str, calculated: i128) -> Result<i128, Box<dyn Error>> {
    let amount = if value.is_empty() {
        calculated
    } else {
        cents(value)?
    };
    if amount < 0 {
        return Err("honorarios deduction cannot be negative".into());
    }
    Ok(amount)
}

fn calculate_deductions(
    settings: &honorarios::Settings,
    rates: &BTreeMap<(String, String), Rates>,
    receipt: &HashMap<String, String>,
    exchange_rates: &Path,
    annex_keys: &HashSet<(String, String)>,
) -> Result<Deductions, Box<dyn Error>> {
    let gross = cents(&receipt["gross"])?;
    let currency_rate = rate_for(receipt, exchange_rates)?;
    let local_gross = if receipt["currency"] == "MN" {
        gross
    } else {
        convert_to_local(gross, currency_rate)?
    };
    let withholding = if receipt["withholding"].is_empty() {
        let limit = cents(required_setting(settings, "limite-retencion-renta")?)?;
        if local_gross > limit {
            percent(
                gross,
                cents(required_setting(settings, "tasa-retencion-renta")?)?,
            )?
        } else {
            0
        }
    } else {
        cents(&receipt["withholding"])?
    };
    if withholding < 0 {
        return Err("rent withholding cannot be negative".into());
    }

    let birth_date = &receipt["provider_birth_date"];
    if !comprobantes::valid_date(birth_date) {
        return Err("provider_birth_date must be a valid YYYY-MM-DD date".into());
    }
    let system = &receipt["pension_system"];
    if !matches!(system.as_str(), "" | "01" | "02") {
        return Err("pension_system must be 01 (ONP), 02 (AFP), or empty".into());
    }
    let calculate_pension = match receipt["calculate_pension"].as_str() {
        "" | "AUTO" => None,
        "S" => Some(true),
        "N" => Some(false),
        _ => return Err("calculate_pension must be AUTO, S, or N".into()),
    };
    let birth_cutoff = required_setting(settings, "fecha-limite-afiliacion")?;
    let institution = &receipt["pension_institution"];
    let commission_type = &receipt["commission_type"];
    if birth_date.as_str() >= birth_cutoff && system.is_empty() {
        return Err(
            "provider born on or after the affiliation cutoff needs a pension system".into(),
        );
    }
    if system.is_empty() {
        if calculate_pension == Some(true) {
            return Err("pension calculation needs an affiliated provider".into());
        }
        if !institution.is_empty() || !commission_type.is_empty() {
            return Err(
                "pension institution and commission type need an affiliated provider".into(),
            );
        }
        for field in [
            "pension_contribution",
            "pension_commission",
            "pension_insurance",
        ] {
            if !receipt[field].is_empty() && cents(&receipt[field])? != 0 {
                return Err("pension deductions need an affiliated provider".into());
            }
        }
        return Ok(Deductions {
            rent: withholding,
            contribution: 0,
            commission: 0,
            insurance: 0,
        });
    }

    let annex_type = required_setting(settings, "anexo-pension")?;
    if institution.is_empty() || !annex_keys.contains(&(annex_type.to_owned(), institution.clone()))
    {
        return Err(format!("pension institution must exist in annex type {annex_type}").into());
    }
    if system.as_str() == "01" && !commission_type.is_empty() {
        return Err("ONP providers do not have a commission type".into());
    }
    if system.as_str() == "02" && !matches!(commission_type.as_str(), "MIXTA" | "FLUJO") {
        return Err("AFP commission_type must be MIXTA or FLUJO".into());
    }

    let effective_date = required_setting(settings, "fecha-regimen-pension")?;
    let minimum_wage = cents(required_setting(settings, "rmv")?)?;
    let calculate = match calculate_pension {
        None => receipt["date"].as_str() >= effective_date && local_gross > minimum_wage,
        Some(true) if receipt["date"].as_str() >= effective_date => true,
        Some(true) => {
            return Err("pension calculation cannot be enabled before the regime date".into());
        }
        Some(false) => false,
    };
    let (contribution, commission, insurance) = if calculate {
        let pension_rates = rates
            .get(&(system.clone(), institution.clone()))
            .ok_or_else(|| format!("missing pension rates for {system}/{institution}"))?;
        let contribution = override_or_calculate(
            &receipt["pension_contribution"],
            percent(gross, pension_rates.contribution)?,
        )?;
        let commission_rate = if system.as_str() == "02" {
            match commission_type.as_str() {
                "MIXTA" => pension_rates.mixed_commission,
                "FLUJO" => pension_rates.flow_commission,
                _ => 0,
            }
        } else {
            0
        };
        let commission = override_or_calculate(
            &receipt["pension_commission"],
            percent(gross, commission_rate)?,
        )?;
        let insurance_base =
            if local_gross > cents(required_setting(settings, "tope-prima-seguro")?)? {
                if receipt["currency"] == "MN" {
                    cents(required_setting(settings, "tope-prima-seguro")?)?
                } else {
                    convert_from_local(
                        cents(required_setting(settings, "tope-prima-seguro")?)?,
                        currency_rate,
                    )?
                }
            } else {
                gross
            };
        let insurance = override_or_calculate(
            &receipt["pension_insurance"],
            percent(insurance_base, pension_rates.insurance)?,
        )?;
        (contribution, commission, insurance)
    } else {
        for field in [
            "pension_contribution",
            "pension_commission",
            "pension_insurance",
        ] {
            if !receipt[field].is_empty() && cents(&receipt[field])? != 0 {
                return Err("pension amount overrides require calculate_pension S".into());
            }
        }
        (0, 0, 0)
    };

    if system.as_str() == "01" && (commission != 0 || insurance != 0) {
        return Err("ONP supports only the pension contribution deduction".into());
    }
    Ok(Deductions {
        rent: withholding,
        contribution,
        commission,
        insurance,
    })
}

fn validate_posting_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
    kind: &str,
) -> Result<(), Box<dyn Error>> {
    let settings = accounts
        .get(account)
        .ok_or_else(|| format!("unknown honorarios account {account}"))?;
    if settings.kind != kind {
        return Err(format!("honorarios account {account} must have type {kind}").into());
    }
    Ok(())
}

fn validate_pension_account(
    accounts: &HashMap<String, plan_de_cuentas::AccountSettings>,
    account: &str,
    annex_type: &str,
) -> Result<(), Box<dyn Error>> {
    validate_posting_account(accounts, account, "P")?;
    let settings = &accounts[account];
    if settings.requires_document_reference != "S"
        || (settings.annex_type != annex_type && settings.reference_annex_type != annex_type)
    {
        return Err(format!(
            "pension account {account} must use annex type {annex_type} and require a document reference"
        )
        .into());
    }
    Ok(())
}

pub fn generar(
    settings_path: &Path,
    accounts_path: &Path,
    annexes_path: &Path,
    document_types_path: &Path,
    subjournals_path: &Path,
    journal_path: &Path,
    pension_rates_path: &Path,
    exchange_rates_path: &Path,
    receipt_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let settings = honorarios::parse(&fs::read(settings_path)?)?;
    let accounts_data = fs::read(accounts_path)?;
    let accounts = plan_de_cuentas::load_account_settings(&accounts_data)?;
    let annex_data = fs::read(annexes_path)?;
    let annex_keys = anexos::load_keys(&annex_data)?;
    let provider_names = anexos::load_names(&annex_data, "H")?;
    let document_types = tipos_documento::load_names(document_types_path, "06")?;
    let subjournals = subdiarios::load_names(subjournals_path)?;
    let rates = load_rates(pension_rates_path)?;
    let mut receipt = load_receipt(receipt_path)?;

    let date = receipt["date"].clone();
    let voucher = receipt["voucher"].clone();
    let currency = receipt["currency"].clone();
    let provider = receipt["provider"].clone();
    let payable_account = receipt["payable_account"].clone();
    let expense_account = receipt["expense_account"].clone();
    let gross = cents(&receipt["gross"])?;
    if !comprobantes::valid_date(&date)
        || voucher.is_empty()
        || !matches!(currency.as_str(), "MN" | "US")
        || gross <= 0
    {
        return Err("invalid honorarios date, voucher, currency, or gross".into());
    }
    if receipt["document_number"].is_empty() || !comprobantes::valid_date(&receipt["document_date"])
    {
        return Err("receipt needs a valid document number and issue date".into());
    }
    if !annex_keys.contains(&("H".to_owned(), provider.clone())) {
        return Err("provider must exist in the H annex type".into());
    }
    let pension_profile = anexos::load_honorario_pension_profile(&annex_data, &provider)?;
    apply_provider_profile(&mut receipt, pension_profile)?;
    honorarios::resolve_memos(&mut receipt, &provider_names)?;

    let subjournal = settings
        .iter()
        .find(|((section, _), _)| section == "subdiario")
        .map(|((_, code), _)| code.as_str())
        .ok_or("honorarios subjournal setting is required")?;
    if !subjournals.contains_key(subjournal) {
        return Err(format!("unknown honorarios subjournal {subjournal}").into());
    }
    if !settings.contains_key(&("tipo-documento".to_owned(), "RH".to_owned()))
        || !document_types.contains_key("RH")
    {
        return Err("configure document type RH from Table 06 before generating a receipt".into());
    }

    let payable_currency = honorarios::setting(&settings, "cuenta-honorario", &payable_account)
        .ok_or_else(|| format!("honorario account {payable_account} is not configured"))?;
    if payable_currency != currency.as_str() {
        return Err(
            format!("receipt currency must match payable account {payable_account}").into(),
        );
    }
    if !settings.contains_key(&("cuenta-gasto".to_owned(), expense_account.clone())) {
        return Err(format!("expense account {expense_account} is not configured").into());
    }
    validate_posting_account(&accounts, &payable_account, "P")?;
    validate_posting_account(&accounts, &expense_account, "G")?;
    let payable_settings = &accounts[&payable_account];
    if payable_settings.annex_type != "H" && payable_settings.reference_annex_type != "H" {
        return Err(
            "payable account must store the provider as an H annex or reference annex".into(),
        );
    }

    let deductions = calculate_deductions(
        &settings,
        &rates,
        &receipt,
        exchange_rates_path,
        &annex_keys,
    )?;
    let total_deductions = deductions.total()?;
    if total_deductions > gross {
        return Err("withholding and pension deductions exceed the honorario gross".into());
    }
    if deductions.rent > 0 {
        let account = honorarios::setting(&settings, "parametros", "retencion-renta")
            .ok_or("configure retencion-renta before recording a withholding")?;
        validate_posting_account(&accounts, account, "P")?;
    }

    let pension_annex_type = if deductions.pension_total()? > 0 {
        Some(required_setting(&settings, "anexo-pension")?)
    } else {
        None
    };
    let mut pension_accounts = BTreeMap::<String, String>::new();
    for (concept, setting_code, amount) in [
        ("afp-aporte", "afp-aporte", deductions.contribution),
        ("afp-comision", "afp-comision", deductions.commission),
        ("afp-prima", "afp-prima", deductions.insurance),
    ] {
        if amount > 0 && receipt["pension_system"] == "02" {
            let account = required_account(&settings, setting_code)?;
            validate_pension_account(&accounts, account, pension_annex_type.unwrap())?;
            pension_accounts.insert(concept.to_owned(), account.to_owned());
        }
    }
    if deductions.contribution > 0 && receipt["pension_system"] == "01" {
        let account = required_account(&settings, "onp-aporte")?;
        validate_pension_account(&accounts, account, pension_annex_type.unwrap())?;
        pension_accounts.insert("onp-aporte".to_owned(), account.to_owned());
    }

    let mut journal_reader = csv::Reader::from_path(journal_path)?;
    let journal_headers = journal_reader.headers()?.clone();
    let mut columns = HashMap::new();
    for (index, header) in journal_headers.iter().enumerate() {
        if header.is_empty() || columns.insert(header.to_owned(), index).is_some() {
            return Err("journal has empty or duplicate columns".into());
        }
    }
    for header in [
        "date",
        "subjournal",
        "voucher",
        "currency",
        "account",
        "side",
        "amount",
        "memo",
    ] {
        if !columns.contains_key(header) {
            return Err(format!("journal is missing {header} column").into());
        }
    }
    if columns.contains_key(honorarios::VOUCHER_DESCRIPTION) {
        return Err(format!(
            "{} is reserved for voucher header metadata",
            honorarios::VOUCHER_DESCRIPTION
        )
        .into());
    }

    let mut lines = vec![(expense_account.as_str(), "D", gross, None::<String>)];
    if deductions.rent > 0 {
        lines.push((
            honorarios::setting(&settings, "parametros", "retencion-renta").unwrap(),
            "H",
            deductions.rent,
            None,
        ));
    }
    for (concept, amount) in [
        ("afp-aporte", deductions.contribution),
        ("afp-comision", deductions.commission),
        ("afp-prima", deductions.insurance),
        ("onp-aporte", deductions.contribution),
    ] {
        if amount > 0
            && let Some(account) = pension_accounts.get(concept)
        {
            lines.push((
                account,
                "H",
                amount,
                Some(receipt["pension_institution"].clone()),
            ));
        }
    }
    let payable = gross - total_deductions;
    if payable > 0 {
        lines.push((payable_account.as_str(), "H", payable, None));
    }

    let mut writer = csv::Writer::from_writer(out);
    let mut voucher_headers = journal_headers.clone();
    voucher_headers.push_field(honorarios::VOUCHER_DESCRIPTION);
    writer.write_record(&voucher_headers)?;
    for (index, (account_code, side, amount, institution)) in lines.iter().enumerate() {
        let mut line_receipt = receipt.clone();
        if let Some(institution) = institution {
            line_receipt.insert("annex".to_owned(), institution.clone());
            line_receipt.insert("reference_annex".to_owned(), institution.clone());
        }
        let mut row = honorarios::make_line(
            &columns,
            journal_headers.len(),
            &line_receipt,
            account_code,
            side,
            *amount,
            subjournal,
            &accounts,
            &annex_keys,
            &document_types,
        )?;
        if columns.contains_key("sequence") {
            let sequence = index + 1;
            let sequence_index = columns["sequence"];
            row[sequence_index] = sequence.to_string();
        }
        row.push(receipt[honorarios::VOUCHER_DESCRIPTION].clone());
        writer.write_record(row.iter().map(String::as_str))?;
    }
    writer.flush()?;
    Ok(())
}
