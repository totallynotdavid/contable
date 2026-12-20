use crate::contabilidad::importes::{cents, money};
use std::error::Error;

pub(crate) struct JournalAmounts {
    currency: Option<usize>,
    amount: Option<usize>,
    mn_amount: Option<usize>,
    us_amount: Option<usize>,
    te_amount: Option<usize>,
}

impl JournalAmounts {
    pub(crate) fn from_headers(headers: &csv::StringRecord) -> Result<Self, Box<dyn Error>> {
        let amounts = Self {
            currency: optional_column(headers, "currency")?,
            amount: optional_column(headers, "amount")?,
            mn_amount: optional_column(headers, "mn_amount")?,
            us_amount: optional_column(headers, "us_amount")?,
            te_amount: optional_column(headers, "te_amount")?,
        };
        if amounts.mn_amount.is_some() != amounts.us_amount.is_some() {
            return Err("journal must include both mn_amount and us_amount columns".into());
        }
        if amounts.mn_amount.is_none() && (amounts.currency.is_none() || amounts.amount.is_none()) {
            return Err("journal needs currency and amount or both mn_amount and us_amount".into());
        }
        Ok(amounts)
    }

    pub(crate) fn has_bimonetary_columns(&self) -> bool {
        self.mn_amount.is_some()
    }

    pub(crate) fn has_te_amount(&self) -> bool {
        self.te_amount.is_some()
    }

    pub(crate) fn te_amount_if_present(
        &self,
        row: &csv::StringRecord,
        row_number: usize,
    ) -> Result<Option<i128>, Box<dyn Error>> {
        let Some(column) = self.te_amount else {
            return Ok(None);
        };
        let value = row
            .get(column)
            .ok_or_else(|| format!("journal row {row_number}: te_amount is missing"))?;
        parse_optional_with_context(value, row_number, "te_amount").map(Some)
    }

    pub(crate) fn uses_bimonetary_amounts(&self, row: &csv::StringRecord) -> bool {
        matches!((self.mn_amount, self.us_amount), (Some(mn), Some(us))
            if !row[mn].is_empty() || !row[us].is_empty())
    }

    pub(crate) fn for_currency(
        &self,
        row: &csv::StringRecord,
        currency: &str,
    ) -> Result<i128, Box<dyn Error>> {
        if !matches!(currency, "MN" | "US") {
            return Err("currency must be MN or US".into());
        }
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty())
        {
            let column = if currency == "MN" { mn } else { us };
            return parse_optional_whitespace_blank(&row[column]);
        }
        let (Some(source_currency), Some(amount)) = (self.currency, self.amount) else {
            return Ok(0);
        };
        match row[source_currency].trim() {
            "MN" | "US" if row[source_currency].trim() == currency => {
                cents(&row[amount]).map_err(|error| error.into())
            }
            "MN" | "US" => Ok(0),
            value => Err(format!("unsupported source currency {value}").into()),
        }
    }

    pub(crate) fn amount_for_currency_if_present(
        &self,
        row: &csv::StringRecord,
        currency: &str,
        row_number: usize,
    ) -> Result<Option<i128>, Box<dyn Error>> {
        self.amount_for_currency_with_trimmed_code(row, currency, row_number, false)
    }

    pub(crate) fn amount_for_currency_if_present_trimmed(
        &self,
        row: &csv::StringRecord,
        currency: &str,
        row_number: usize,
    ) -> Result<Option<i128>, Box<dyn Error>> {
        self.amount_for_currency_with_trimmed_code(row, currency, row_number, true)
    }

    fn amount_for_currency_with_trimmed_code(
        &self,
        row: &csv::StringRecord,
        currency: &str,
        row_number: usize,
        trim_code: bool,
    ) -> Result<Option<i128>, Box<dyn Error>> {
        if !matches!(currency, "MN" | "US") {
            return Err("currency must be MN or US".into());
        }
        let Some((value, field)) = self.source_amount(row, currency, trim_code) else {
            if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
                && self.currency.is_none()
                && row[mn].is_empty()
                && row[us].is_empty()
            {
                return Err(format!(
                    "journal row {row_number}: journal detail has no currency amount"
                )
                .into());
            }
            return Ok(None);
        };
        if field != "amount" {
            return parse_optional_with_context(value, row_number, field).map(Some);
        }
        cents(value)
            .map(Some)
            .map_err(|error| format!("journal row {row_number}: {error}").into())
    }

    pub(crate) fn has_amount_for_currency(&self, row: &csv::StringRecord, currency: &str) -> bool {
        self.source_amount(row, currency, false).is_some()
    }

    pub(crate) fn has_amount_for_currency_trimmed(
        &self,
        row: &csv::StringRecord,
        currency: &str,
    ) -> bool {
        self.source_amount(row, currency, true).is_some()
    }

    fn source_amount<'a>(
        &self,
        row: &'a csv::StringRecord,
        currency: &str,
        trim_code: bool,
    ) -> Option<(&'a str, &'static str)> {
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty())
        {
            let (column, field) = if currency == "MN" {
                (mn, "mn_amount")
            } else {
                (us, "us_amount")
            };
            return (!row[column].is_empty()).then_some((&row[column], field));
        }
        let (Some(source_currency), Some(amount)) = (self.currency, self.amount) else {
            return None;
        };
        let source_currency = &row[source_currency];
        let matches = if trim_code {
            source_currency.trim() == currency
        } else {
            source_currency == currency
        };
        matches.then_some((&row[amount], "amount"))
    }

    pub(crate) fn for_currency_trimmed(
        &self,
        row: &csv::StringRecord,
        currency: &str,
    ) -> Result<i128, Box<dyn Error>> {
        if !matches!(currency, "MN" | "US") {
            return Err("currency must be MN or US".into());
        }
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount) {
            let column = if currency == "MN" { mn } else { us };
            return parse_optional_trimmed(&row[column]);
        }
        let (Some(source_currency), Some(amount)) = (self.currency, self.amount) else {
            return Ok(0);
        };
        if row[source_currency].trim() != currency {
            return Ok(0);
        }
        parse_optional_trimmed(&row[amount])
    }

    pub(crate) fn both(
        &self,
        row: &csv::StringRecord,
        row_number: usize,
    ) -> Result<(i128, i128), Box<dyn Error>> {
        let amounts = self.amounts_by_currency(row, row_number)?;
        Ok((
            amounts[0].unwrap_or_default(),
            amounts[1].unwrap_or_default(),
        ))
    }

    pub(crate) fn amounts_by_currency(
        &self,
        row: &csv::StringRecord,
        row_number: usize,
    ) -> Result<[Option<i128>; 2], Box<dyn Error>> {
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty())
        {
            let mn_amount = if row[mn].is_empty() {
                None
            } else {
                Some(parse_optional_with_context(
                    &row[mn],
                    row_number,
                    "mn_amount",
                )?)
            };
            let us_amount = if row[us].is_empty() {
                None
            } else {
                Some(parse_optional_with_context(
                    &row[us],
                    row_number,
                    "us_amount",
                )?)
            };
            return Ok([mn_amount, us_amount]);
        }
        let (Some(currency), Some(amount)) = (self.currency, self.amount) else {
            return Ok([None, None]);
        };
        let source_amount =
            cents(&row[amount]).map_err(|error| format!("journal row {row_number}: {error}"))?;
        match row[currency].trim() {
            "MN" => Ok([Some(source_amount), None]),
            "US" => Ok([None, Some(source_amount)]),
            _ => Err(format!(
                "journal row {row_number}: currency must be MN or US when dual-currency amounts are empty"
            )
            .into()),
        }
    }

    pub(crate) fn entries_by_currency(
        &self,
        row: &csv::StringRecord,
        row_number: usize,
    ) -> Result<Vec<(String, i128)>, Box<dyn Error>> {
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty())
        {
            return Ok(["MN", "US"]
                .into_iter()
                .zip(self.amounts_by_currency(row, row_number)?)
                .filter_map(|(currency, amount)| amount.map(|amount| (currency.to_owned(), amount)))
                .collect());
        }
        let (Some(currency), Some(amount)) = (self.currency, self.amount) else {
            return Ok(Vec::new());
        };
        let amount =
            cents(&row[amount]).map_err(|error| format!("journal row {row_number}: {error}"))?;
        Ok(vec![(row[currency].to_owned(), amount)])
    }

    pub(crate) fn both_trimmed(
        &self,
        row: &csv::StringRecord,
        row_number: usize,
    ) -> Result<(i128, i128), Box<dyn Error>> {
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty())
        {
            return Ok((
                parse_optional_trimmed_with_context(&row[mn], row_number, "mn_amount")?,
                parse_optional_trimmed_with_context(&row[us], row_number, "us_amount")?,
            ));
        }
        let (Some(currency), Some(amount)) = (self.currency, self.amount) else {
            return Ok((0, 0));
        };
        let source_amount = cents(row[amount].trim())
            .map_err(|error| format!("journal row {row_number}: {error}"))?;
        match row[currency].trim() {
            "MN" => Ok((source_amount, 0)),
            "US" => Ok((0, source_amount)),
            _ => Err(format!(
                "journal row {row_number}: currency must be MN or US when dual-currency amounts are empty"
            )
            .into()),
        }
    }

    pub(crate) fn write_both(
        &self,
        row: &mut [String],
        amounts: (i128, i128),
    ) -> Result<(), Box<dyn Error>> {
        if let (Some(mn), Some(us)) = (self.mn_amount, self.us_amount)
            && (!row[mn].is_empty() || !row[us].is_empty() || self.currency.is_none())
        {
            row[mn] = money(amounts.0);
            row[us] = money(amounts.1);
            return Ok(());
        }

        let (Some(currency), Some(amount)) = (self.currency, self.amount) else {
            return Err("journal has no amount columns to write".into());
        };
        row[amount] = match row[currency].trim() {
            "MN" => money(amounts.0),
            "US" => money(amounts.1),
            value => return Err(format!("unsupported source currency {value}").into()),
        };
        Ok(())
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

fn parse_optional(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| error.into())
}

fn parse_optional_whitespace_blank(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value).map_err(|error| error.into())
}

fn parse_optional_trimmed(value: &str) -> Result<i128, Box<dyn Error>> {
    if value.trim().is_empty() {
        return Ok(0);
    }
    cents(value.trim()).map_err(|error| error.into())
}

fn parse_optional_with_context(
    value: &str,
    row: usize,
    field: &str,
) -> Result<i128, Box<dyn Error>> {
    parse_optional(value)
        .map_err(|error| format!("journal row {row}: invalid {field}: {error}").into())
}

fn parse_optional_trimmed_with_context(
    value: &str,
    row: usize,
    field: &str,
) -> Result<i128, Box<dyn Error>> {
    parse_optional_trimmed(value)
        .map_err(|error| format!("journal row {row} {field}: {error}").into())
}
