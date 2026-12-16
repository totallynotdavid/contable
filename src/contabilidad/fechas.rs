use std::error::Error;

pub(crate) fn valid_date(value: &str) -> bool {
    let b = value.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b
            .iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
    {
        return false;
    }
    let year = value[0..4].parse::<u32>().unwrap();
    let month = value[5..7].parse::<u32>().unwrap();
    let day = value[8..10].parse::<u32>().unwrap();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    year > 0 && day > 0 && day <= days
}

pub(crate) fn date_parts(value: &str) -> Result<(u16, u8), Box<dyn Error>> {
    let value = value.trim();
    let date = value.get(..10).ok_or("invalid CFECCOM2 date")?;
    let (year, month, day) = if date.as_bytes().get(4) == Some(&b'-') {
        let mut parts = date.split('-');
        let year = parts
            .next()
            .ok_or("invalid CFECCOM2 date")?
            .parse::<u16>()?;
        let month = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let day = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        (year, month, day)
    } else {
        let mut parts = date.split('/');
        let day = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let month = parts.next().ok_or("invalid CFECCOM2 date")?.parse::<u8>()?;
        let year = parts
            .next()
            .ok_or("invalid CFECCOM2 date")?
            .parse::<u16>()?;
        (year, month, day)
    };
    if !valid_date(&format!("{year:04}-{month:02}-{day:02}")) {
        return Err("invalid CFECCOM2 date".into());
    }
    Ok((year, month))
}
