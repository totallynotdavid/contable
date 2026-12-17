pub(crate) fn cents(value: &str) -> Result<i128, &'static str> {
    let (negative, unsigned) = match value.strip_prefix('-') {
        Some(s) => (true, s),
        None => (false, value),
    };
    let (whole, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || frac.len() > 2
        || !frac.bytes().all(|b| b.is_ascii_digit())
        || (unsigned.ends_with('.') && frac.is_empty())
    {
        return Err("invalid amount");
    }
    let whole: i128 = whole.parse().map_err(|_| "amount overflow")?;
    let frac: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse::<i128>().map_err(|_| "invalid amount")? * if frac.len() == 1 { 10 } else { 1 }
    };
    let result = whole
        .checked_mul(100)
        .and_then(|n| n.checked_add(frac))
        .ok_or("amount overflow")?;
    if negative {
        result.checked_neg().ok_or("amount overflow")
    } else {
        Ok(result)
    }
}

pub(crate) fn money(value: i128) -> String {
    let magnitude = value.unsigned_abs();
    format!(
        "{}{}.{:02}",
        if value < 0 { "-" } else { "" },
        magnitude / 100,
        magnitude % 100
    )
}
