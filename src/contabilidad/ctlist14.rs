use crate::{
    contabilidad::importes::{cents, money},
    contabilidad::{ctregc22, ctregc23},
};
use std::{collections::BTreeMap, error::Error, io::Write, path::Path};

const FIXED_COLUMNS: [&str; 12] = [
    "record_type",
    "parity",
    "selected_currency",
    "start_month",
    "end_month",
    "sort_order",
    "provider_code",
    "provider_ruc",
    "provider_name",
    "source_rows",
    "period_total",
    "notes",
];

const CURRENCY: usize = 9;
const PROVIDER: usize = 10;
const RUC: usize = 11;
const PROVIDER_NAME: usize = 12;
const TOTAL_AMOUNT: usize = 23;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct ProviderKey {
    code: String,
    ruc: String,
    name: String,
}

struct AmountTotal {
    amount: i128,
    row_count: usize,
    complete: bool,
}

impl Default for AmountTotal {
    fn default() -> Self {
        Self {
            amount: 0,
            row_count: 0,
            complete: true,
        }
    }
}

impl AmountTotal {
    fn add(&mut self, value: &str) -> Result<(), Box<dyn Error>> {
        self.row_count += 1;
        if value.is_empty() {
            self.complete = false;
            return Ok(());
        }
        self.amount = self
            .amount
            .checked_add(cents(value)?)
            .ok_or("CTLIST14 purchase total overflow")?;
        Ok(())
    }

    fn value(&self) -> String {
        if self.row_count == 0 {
            money(0)
        } else if self.complete {
            money(self.amount)
        } else {
            String::new()
        }
    }
}

#[derive(Default)]
struct ProviderTotal {
    source_rows: usize,
    period: AmountTotal,
    months: Vec<AmountTotal>,
}

pub fn emitir(
    archive_path: &Path,
    start_month: &str,
    end_month: &str,
    selected_currency: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    if !matches!(selected_currency, "MN" | "US") {
        return Err("currency must be MN or US".into());
    }
    let months = selected_months(start_month, end_month)?;
    let month_indices = months
        .iter()
        .enumerate()
        .map(|(index, month)| (month.as_str(), index))
        .collect::<BTreeMap<_, _>>();
    let archive = ctregc22::leer(archive_path)?;
    let mut providers = BTreeMap::<ProviderKey, ProviderTotal>::new();
    let mut month_totals = (0..months.len())
        .map(|_| AmountTotal::default())
        .collect::<Vec<_>>();
    let mut period_total = AmountTotal::default();
    let mut source_rows = 0;

    for row in archive.rows {
        let Some(month_index) = month_indices.get(row[ctregc22::MONTH].as_str()).copied() else {
            continue;
        };
        if row[CURRENCY] != selected_currency {
            continue;
        }
        ctregc23::validar_compra(&row)?;
        let key = ProviderKey {
            code: row[PROVIDER].clone(),
            ruc: row[RUC].clone(),
            name: row[PROVIDER_NAME].clone(),
        };
        let provider = providers.entry(key).or_insert_with(|| ProviderTotal {
            source_rows: 0,
            period: AmountTotal::default(),
            months: (0..months.len()).map(|_| AmountTotal::default()).collect(),
        });
        provider.source_rows += 1;
        provider.period.add(&row[TOTAL_AMOUNT])?;
        provider.months[month_index].add(&row[TOTAL_AMOUNT])?;
        period_total.add(&row[TOTAL_AMOUNT])?;
        month_totals[month_index].add(&row[TOTAL_AMOUNT])?;
        source_rows += 1;
    }

    let mut headers = FIXED_COLUMNS
        .iter()
        .map(|column| (*column).to_owned())
        .collect::<Vec<_>>();
    headers.extend(months.iter().map(|month| format!("amount_{month}")));
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;

    let mut criteria = vec![String::new(); headers.len()];
    criteria[0] = "criteria".to_owned();
    criteria[1] = "partial".to_owned();
    criteria[2] = selected_currency.to_owned();
    criteria[3] = start_month.to_owned();
    criteria[4] = end_month.to_owned();
    criteria[5] = "provider-code-ruc-name".to_owned();
    criteria[11] = "Uses stored total_amount grouped by archive accounting month; legacy amount formula and output order are unverified.".to_owned();
    writer.write_record(criteria)?;

    for (key, provider) in providers {
        let mut record = vec![String::new(); headers.len()];
        record[0] = "provider".to_owned();
        record[1] = "partial".to_owned();
        record[2] = selected_currency.to_owned();
        record[3] = start_month.to_owned();
        record[4] = end_month.to_owned();
        record[5] = "provider-code-ruc-name".to_owned();
        record[6] = key.code;
        record[7] = key.ruc;
        record[8] = key.name;
        record[9] = provider.source_rows.to_string();
        record[10] = provider.period.value();
        for (target, total) in record[FIXED_COLUMNS.len()..]
            .iter_mut()
            .zip(provider.months.iter())
        {
            *target = total.value();
        }
        writer.write_record(record)?;
    }

    let mut total = vec![String::new(); headers.len()];
    total[0] = "total".to_owned();
    total[1] = "partial".to_owned();
    total[2] = selected_currency.to_owned();
    total[3] = start_month.to_owned();
    total[4] = end_month.to_owned();
    total[5] = "provider-code-ruc-name".to_owned();
    total[8] = "TOTAL".to_owned();
    total[9] = source_rows.to_string();
    total[10] = period_total.value();
    total[11] = "Suma de los importes almacenados en el archivo de compras.".to_owned();
    for (target, amount) in total[FIXED_COLUMNS.len()..]
        .iter_mut()
        .zip(month_totals.iter())
    {
        *target = amount.value();
    }
    writer.write_record(total)?;
    writer.flush()?;
    Ok(())
}

fn selected_months(start: &str, end: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let start_index = month_index(start)?;
    let end_index = month_index(end)?;
    if start_index > end_index {
        return Err("start month must be on or before end month".into());
    }
    let count = (end_index - start_index + 1) as usize;
    if count > 12 {
        return Err("month range must contain at most 12 months".into());
    }
    Ok((start_index..=end_index).map(month_label).collect())
}

fn month_index(month: &str) -> Result<i32, Box<dyn Error>> {
    ctregc23::validar_mes(month)?;
    let (year, month_number) = month
        .split_once('-')
        .expect("validated month has a separator");
    Ok(year.parse::<i32>()? * 12 + month_number.parse::<i32>()? - 1)
}

fn month_label(index: i32) -> String {
    format!("{:04}-{:02}", index / 12, index % 12 + 1)
}
