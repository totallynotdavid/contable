use crate::vouchers::column;
use std::{collections::BTreeMap, env, error::Error, io::Write, path::Path};
use time::{OffsetDateTime, format_description::parse_borrowed};

const AUDIT_HEADERS: [&str; 6] = ["month", "status", "date", "time", "user", "type"];
const HEADERS: [&str; 7] = [
    "month",
    "status",
    "date",
    "time",
    "user",
    "type",
    "snapshot_sha256",
];

#[derive(Clone)]
struct Period {
    status: EstadoPeriodo,
    date: String,
    time: String,
    user: String,
    kind: String,
    snapshot_sha256: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MesContable {
    year: u16,
    month: u8,
}

impl MesContable {
    pub(crate) fn parse(value: &str) -> Result<Self, Box<dyn Error>> {
        let bytes = value.as_bytes();
        if bytes.len() != 7
            || bytes[4] != b'-'
            || !bytes
                .iter()
                .enumerate()
                .all(|(index, byte)| index == 4 || byte.is_ascii_digit())
        {
            return Err("month must be YYYY-MM".into());
        }
        let year = value[..4].parse::<u16>()?;
        let month = value[5..7].parse::<u8>()?;
        if year == 0 || !(1..=12).contains(&month) {
            return Err("month must be YYYY-MM".into());
        }
        Ok(Self { year, month })
    }

    pub(crate) fn code(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    pub(crate) fn first_day(self) -> String {
        format!("{}-01", self.code())
    }

    pub(crate) fn year(self) -> u16 {
        self.year
    }

    pub(crate) fn month(self) -> u8 {
        self.month
    }

    fn previous(self) -> Option<Self> {
        if self.month == 1 {
            if self.year == 1 {
                return None;
            }
            Some(Self {
                year: self.year - 1,
                month: 12,
            })
        } else {
            Some(Self {
                year: self.year,
                month: self.month - 1,
            })
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum EstadoPeriodo {
    Previo,
    Definitivo,
}

impl EstadoPeriodo {
    fn parse(status: &str) -> Result<Self, &'static str> {
        match status {
            "P" => Ok(Self::Previo),
            "D" => Ok(Self::Definitivo),
            _ => Err("invalid consolidation status"),
        }
    }

    fn code(self) -> &'static str {
        match self {
            Self::Previo => "P",
            Self::Definitivo => "D",
        }
    }

    fn default_kind(self) -> &'static str {
        match self {
            Self::Previo => "PREVIO",
            Self::Definitivo => "DEFINITIVO",
        }
    }
}

impl Period {
    fn recorded(
        status: EstadoPeriodo,
        kind: &str,
        snapshot_sha256: &str,
    ) -> Result<Self, Box<dyn Error>> {
        let now = OffsetDateTime::now_utc();
        let date = now.format(&parse_borrowed::<3>("[year]-[month]-[day]")?)?;
        let time = now.format(&parse_borrowed::<3>("[hour]:[minute]:[second]")?)?;
        let user = [env::var("USER"), env::var("USERNAME")]
            .into_iter()
            .filter_map(Result::ok)
            .map(|value| value.trim().to_owned())
            .find(|value| !value.is_empty() && !value.contains(['\n', '\r']))
            .unwrap_or_else(|| "unknown".to_owned());
        Ok(Self {
            status,
            date,
            time,
            user,
            kind: kind.to_owned(),
            snapshot_sha256: snapshot_sha256.to_owned(),
        })
    }

    fn reported_kind(&self) -> &str {
        if !self.kind.is_empty() {
            return &self.kind;
        }
        self.status.default_kind()
    }
}

pub fn validar_abierto(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    validar_abierto_mes(path, month)
}

pub(crate) fn validar_abierto_mes(path: &Path, month: MesContable) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    require_open(&periods, month)
}

pub fn validar_consolidado(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    validar_consolidado_mes(path, month)
}

pub(crate) fn validar_consolidado_mes(
    path: &Path,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    if ultimo_cierre(&periods).is_some_and(|closed_through| month <= closed_through)
        || periods
            .get(&month)
            .is_some_and(|period| period.status == EstadoPeriodo::Previo)
    {
        return Ok(());
    }
    Err(format!(
        "accounting month {} has not been consolidated",
        month.code()
    )
    .into())
}

pub(crate) fn validar_previo_mes(path: &Path, month: MesContable) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    if periods
        .get(&month)
        .is_some_and(|period| period.status == EstadoPeriodo::Previo)
    {
        return Ok(());
    }
    Err(format!(
        "accounting month {} has no preview consolidation",
        month.code()
    )
    .into())
}

pub fn validar_reapertura(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    validar_reapertura_mes(path, month)
}

pub(crate) fn validar_reapertura_mes(
    path: &Path,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    let prior_month = month.previous().ok_or("cannot reopen before year 0001")?;
    let reopened_boundary = periods.get(&prior_month).is_some_and(|period| {
        period.status == EstadoPeriodo::Definitivo && period.reported_kind() == "REAPERTURA"
    });
    if ultimo_cierre(&periods) == Some(prior_month) && reopened_boundary {
        return Ok(());
    }
    Err(format!("accounting month {} has not been reopened", month.code()).into())
}

pub fn validar_definitivo(path: &Path, month: &str) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    validar_definitivo_mes(path, month)
}

pub(crate) fn validar_definitivo_mes(
    path: &Path,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    if periods
        .get(&month)
        .is_some_and(|period| period.status == EstadoPeriodo::Definitivo)
    {
        return Ok(());
    }
    Err(format!(
        "accounting month {} is not definitively consolidated",
        month.code()
    )
    .into())
}

pub fn validar_snapshot(
    path: &Path,
    month: &str,
    expected_sha256: &str,
) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    validar_snapshot_mes(path, month, expected_sha256)
}

pub(crate) fn validar_snapshot_mes(
    path: &Path,
    month: MesContable,
    expected_sha256: &str,
) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    let period = periods
        .get(&month)
        .filter(|period| period.status == EstadoPeriodo::Previo)
        .ok_or_else(|| {
            format!(
                "accounting month {} has no preview consolidation",
                month.code()
            )
        })?;
    if period.snapshot_sha256 != expected_sha256 {
        return Err(format!(
            "accounting month {} preview consolidation is missing or stale; run a new preview consolidation after the latest closing voucher",
            month.code()
        )
        .into());
    }
    Ok(())
}

pub fn ultimo_procesado(path: &Path) -> Result<String, Box<dyn Error>> {
    let periods = leer(path)?;
    periods
        .keys()
        .next_back()
        .copied()
        .map(MesContable::code)
        .ok_or_else(|| "no accounting month has been consolidated".into())
}

pub fn ultimo_definitivo(path: &Path) -> Result<String, Box<dyn Error>> {
    let periods = leer(path)?;
    ultimo_cierre(&periods)
        .map(MesContable::code)
        .ok_or_else(|| "no accounting month has been definitively consolidated".into())
}

pub fn consultar(path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    let periods = leer(path)?;
    let latest_closed = periods
        .iter()
        .filter(|(_, period)| period.status == EstadoPeriodo::Definitivo)
        .next_back();
    let record = if let Some((closed_through, period)) = latest_closed
        && month <= *closed_through
    {
        Some(period)
    } else {
        periods
            .get(&month)
            .filter(|period| period.status == EstadoPeriodo::Previo)
    };
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(AUDIT_HEADERS)?;
    let month_code = month.code();
    if let Some(record) = record {
        writer.write_record([
            month_code.as_str(),
            record.status.code(),
            record.date.as_str(),
            record.time.as_str(),
            record.user.as_str(),
            record.reported_kind(),
        ])?;
    } else {
        writer.write_record([month_code.as_str(), "", "", "", "", ""])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn listar(path: &Path, out: impl Write) -> Result<(), Box<dyn Error>> {
    let periods = leer(path)?;
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(AUDIT_HEADERS)?;
    for (month, period) in periods {
        let month_code = month.code();
        writer.write_record([
            month_code.as_str(),
            period.status.code(),
            period.date.as_str(),
            period.time.as_str(),
            period.user.as_str(),
            period.reported_kind(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn require_open(
    periods: &BTreeMap<MesContable, Period>,
    month: MesContable,
) -> Result<(), Box<dyn Error>> {
    if let Some(closed_through) = ultimo_cierre(periods)
        && month <= closed_through
    {
        return Err(format!("accounting month {} is closed", month.code()).into());
    }
    Ok(())
}

pub fn registrar(
    path: &Path,
    month: &str,
    status: &str,
    snapshot_sha256: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let status = EstadoPeriodo::parse(status).map_err(|_| "consolidation status must be P or D")?;
    registrar_estado(path, month, status, snapshot_sha256, out)
}

pub(crate) fn registrar_estado(
    path: &Path,
    month: &str,
    status: EstadoPeriodo,
    snapshot_sha256: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    registrar_estado_mes(path, month, status, snapshot_sha256, out)
}

pub(crate) fn registrar_estado_mes(
    path: &Path,
    month: MesContable,
    status: EstadoPeriodo,
    snapshot_sha256: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validar_snapshot_hash(snapshot_sha256)?;
    let mut periods = leer(path)?;
    require_open(&periods, month)?;
    if status == EstadoPeriodo::Definitivo {
        periods.retain(|period, _| *period > month);
    }
    let kind = status.default_kind();
    periods.insert(month, Period::recorded(status, kind, snapshot_sha256)?);
    escribir(&periods, out)
}

pub fn reabrir(path: &Path, month: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    let month = MesContable::parse(month)?;
    let mut periods = leer(path)?;
    let closed_through = ultimo_cierre(&periods).ok_or("no month is closed")?;
    if month > closed_through {
        return Err(format!("accounting month {} is not closed", month.code()).into());
    }
    let prior_month = month.previous().ok_or("cannot reopen before year 0001")?;
    periods.clear();
    periods.insert(
        prior_month,
        Period::recorded(EstadoPeriodo::Definitivo, "REAPERTURA", "")?,
    );
    escribir(&periods, out)
}

fn leer(path: &Path) -> Result<BTreeMap<MesContable, Period>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let has_snapshot = headers.iter().eq(HEADERS);
    let has_audit = has_snapshot || headers.iter().eq(AUDIT_HEADERS);
    if !headers.iter().eq(["month", "status"]) && !has_audit {
        return Err(
            "consolidation CSV columns must be month,status; month,status,date,time,user,type; or month,status,date,time,user,type,snapshot_sha256"
                .into(),
        );
    }
    let month_column = column(&headers, "month")?;
    let status_column = column(&headers, "status")?;
    let mut periods = BTreeMap::new();
    for row in reader.records() {
        let row = row?;
        let month_code = row[month_column].to_owned();
        let month = MesContable::parse(&month_code)?;
        let status = EstadoPeriodo::parse(&row[status_column])
            .map_err(|_| format!("invalid consolidation status for {month_code}"))?;
        let period = if has_audit {
            let period = Period {
                status,
                date: row[2].to_owned(),
                time: row[3].to_owned(),
                user: row[4].to_owned(),
                kind: row[5].to_owned(),
                snapshot_sha256: if has_snapshot {
                    row[6].to_owned()
                } else {
                    String::new()
                },
            };
            validate_audit(&month_code, &period)?;
            if has_snapshot {
                validar_snapshot_hash(&period.snapshot_sha256)?;
            }
            period
        } else {
            Period {
                status,
                date: String::new(),
                time: String::new(),
                user: String::new(),
                kind: String::new(),
                snapshot_sha256: String::new(),
            }
        };
        if periods.insert(month, period).is_some() {
            return Err(format!("duplicate consolidation month {month_code}").into());
        }
    }
    if periods
        .values()
        .filter(|period| period.status == EstadoPeriodo::Definitivo)
        .count()
        > 1
    {
        return Err("consolidation CSV can contain only one definitive month".into());
    }
    if ultimo_cierre(&periods).is_some_and(|closed_through| {
        periods.iter().any(|(month, period)| {
            period.status == EstadoPeriodo::Previo && *month <= closed_through
        })
    }) {
        return Err("preview month must be later than the definitive month".into());
    }
    Ok(periods)
}

fn validate_audit(month: &str, period: &Period) -> Result<(), Box<dyn Error>> {
    let fields = [&period.date, &period.time, &period.user, &period.kind];
    let populated = fields.iter().filter(|field| !field.is_empty()).count();
    if populated != 0 && populated != fields.len() {
        return Err(format!("incomplete consolidation audit fields for {month}").into());
    }
    if populated == 0 {
        return Ok(());
    }
    let date_format = parse_borrowed::<3>("[year]-[month]-[day]")?;
    let time_format = parse_borrowed::<3>("[hour]:[minute]:[second]")?;
    time::Date::parse(&period.date, &date_format)
        .map_err(|_| format!("invalid consolidation date for {month}"))?;
    time::Time::parse(&period.time, &time_format)
        .map_err(|_| format!("invalid consolidation time for {month}"))?;
    let valid_kind = match period.status {
        EstadoPeriodo::Previo => period.kind == "PREVIO",
        EstadoPeriodo::Definitivo => matches!(period.kind.as_str(), "DEFINITIVO" | "REAPERTURA"),
    };
    if !valid_kind {
        return Err(format!("invalid consolidation type for {month}").into());
    }
    Ok(())
}

fn validar_snapshot_hash(value: &str) -> Result<(), Box<dyn Error>> {
    if value.is_empty() {
        return Ok(());
    }
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("snapshot_sha256 must be empty or 64 lowercase hexadecimal characters".into());
    }
    Ok(())
}

fn escribir(
    periods: &BTreeMap<MesContable, Period>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(HEADERS)?;
    for (month, period) in periods {
        let month_code = month.code();
        writer.write_record([
            month_code.as_str(),
            period.status.code(),
            period.date.as_str(),
            period.time.as_str(),
            period.user.as_str(),
            period.kind.as_str(),
            period.snapshot_sha256.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

fn ultimo_cierre(periods: &BTreeMap<MesContable, Period>) -> Option<MesContable> {
    periods
        .iter()
        .filter(|(_, period)| period.status == EstadoPeriodo::Definitivo)
        .map(|(month, _)| *month)
        .max()
}

pub fn mes_anterior(month: &str) -> Result<Option<String>, Box<dyn Error>> {
    Ok(MesContable::parse(month)?.previous().map(MesContable::code))
}
