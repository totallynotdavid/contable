use crate::vouchers::column;
use csv::StringRecord;
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    ffi::OsString,
    io::Write,
    path::Path,
};
use time::{Date, Month, Time};

pub mod compras;
pub mod cttri04;
pub mod cttri05;
pub mod cttri06;
pub mod cttri07;
pub mod cttri08;
pub mod declaracion;
pub mod deuda;
pub mod formulas;
mod parametros;
pub mod percepciones;
pub mod recalcular;
pub mod rentas;
pub mod retenciones;
pub mod ventas;

pub const USAGE: &str = "contable cttri01 periodos plantilla | listar CTLQIC.csv [UT0030.csv|-] | pendientes CTLQIC.csv YYYY | cerrar CTLQIC.csv YYYYMM USER YYYY-MM-DDTHH:MM:SS | regimen guardar CODCIA REGIMEN CTTABL.csv CTCIAS.csv | ventas calcular YYYYMM CTVENT.csv CTDOCF.csv|- CTTABL.csv CTLQFC.csv CTLQFD.csv CTCOMD.csv | compras calcular YYYYMM CTCOMP.csv CTTABL.csv CTLQFC.csv CTLQFD.csv CTCOMD.csv | compras liquidar YYYYMM CTCOMP.csv CTTABL.csv CTLQFC.csv CTLQFD.csv CTCOMD.csv CTTRI01-sales.csv CTVENT_DIR | compras coeficiente plantilla YYYYMM CTTRI01-purchases.csv | compras coeficiente aplicar YYYYMM CTTRI01-purchases.csv edits.csv CTTABL.csv | percepciones detalle YYYYMM CTTABL.csv CTPLAN.csv CTCOMD.csv CTANEX.csv | percepciones calcular YYYYMM CTTABL.csv CTPLAN.csv CTCOMD.csv CTANEX.csv | percepciones sunat-facturas YYYYMM CTTABL.csv CTPLAN.csv CTCOMD.csv CTANEX.csv | percepciones sunat-comprobantes YYYYMM CTTABL.csv CTPLAN.csv CTCOMD.csv CTANEX.csv | retenciones detalle YYYYMM CTTABL.csv CTPLAN.csv CTCOMC.csv CTCOMD.csv CTANEX.csv | retenciones calcular YYYYMM CTTABL.csv CTPLAN.csv CTCOMC.csv CTCOMD.csv CTANEX.csv | retenciones sunat-pdt YYYYMM CTTABL.csv CTPLAN.csv CTCOMC.csv CTCOMD.csv CTANEX.csv | retenciones sunat-declarafacil YYYYMM CTTABL.csv CTPLAN.csv CTCOMC.csv CTCOMD.csv CTANEX.csv | rentas calcular YYYYMM REGIMEN CODCIA CTTABL.csv CTTRI01-sales.csv CTFACR.csv | rentas guardar YYYYMM CODCIA CTTRI01-renta.csv CTFACR.csv | deuda calcular YYYYMM CTLQID-previous.csv|- CTLQFC.csv CTLQFD.csv CTCOMD.csv CTTRI01-sales.csv CTTRI01-purchases.csv CTTRI01-perceptions.csv CTTRI01-retentions.csv CTTRI01-renta.csv | declaracion plantilla | declaracion overrides plantilla | declaracion guardar YYYYMM REGIMEN USER TIMESTAMP CTLQIC.csv CTLQID.csv OUT_DIR SALES.csv PURCHASES.csv PERCEPTIONS.csv RETENTIONS.csv RENTAS.csv DEBT.csv [OVERRIDES.csv|-] [CTLQFC.csv CTLQFD.csv CTLQFC-draft.csv CTLQFD-draft.csv] | formulas plantilla | formulas preparar YYYYMM CTTABL.csv CTPLAN.csv CTLQFC.csv CTLQFD.csv settings.csv OUT_DIR | formulas recalcular YYYYMM REGIMEN CODCIA CTTABL.csv CTPLAN.csv CTVENT.csv CTDOCF.csv|- CTCOMP.csv CTCOMC.csv CTCOMD.csv CTANEX.csv CTFACR.csv CTLQID-previous.csv|- CTLQFC.csv CTLQFD.csv CTVENT_DIR OUT_DIR [CTLQFC-draft.csv CTLQFD-draft.csv] | cttri08 regimenes listar CTTABL.csv | cttri08 regimenes guardar ID TASA CTTABL.csv | cttri08 otros listar CTTABL.csv | cttri08 otros guardar TCLAVE VALOR CTTABL.csv | cttri06 YYYYMM CASILLA CTVENT.csv CTDOCF.csv|- CTCOMP.csv|- CTTABL.csv|- | cttri04 listar TAB CTTABL.csv | cttri05 listar TAB CTTABL.csv | cttri05 parametros CTTABL.csv | cttri07 YYYYMM CASILLA CTLQFC.csv CTLQFD.csv CTCOMD.csv [CTLQFC-draft.csv CTLQFD-draft.csv]";

const REGISTRY_FIELDS: [&str; 9] = [
    "LQ_CPERIODO",
    "LQ_CREGIMEN",
    "LQ_CFLAG",
    "LQ_CFECCRE",
    "LQ_CUSRCRE",
    "LQ_CFECCIE",
    "LQ_CUSRCIE",
    "LQ_CFECMOD",
    "LQ_CUSRMOD",
];

const LIST_FIELDS: [&str; 8] = [
    "PERIODO",
    "LQ_CFECCRE",
    "USRCRE",
    "LQ_CFECCIE",
    "USRCIE",
    "ESTD",
    "LQ_CFLAG",
    "LQ_CREGIMEN",
];

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("periodos")
            if args.get(3).is_some_and(|value| value == "plantilla") && args.len() == 4 =>
        {
            plantilla(std::io::stdout().lock())
        }
        Some("periodos")
            if args.get(3).is_some_and(|value| value == "listar")
                && matches!(args.len(), 5 | 6) =>
        {
            let users = args.get(5).filter(|path| path.to_string_lossy() != "-");
            listar(
                Path::new(&args[4]),
                users.map(Path::new),
                std::io::stdout().lock(),
            )
        }
        Some("periodos")
            if args.get(3).is_some_and(|value| value == "pendientes") && args.len() == 6 =>
        {
            pendientes(Path::new(&args[4]), &text(5), std::io::stdout().lock())
        }
        Some("periodos")
            if args.get(3).is_some_and(|value| value == "cerrar") && args.len() == 8 =>
        {
            cerrar(
                Path::new(&args[4]),
                &text(5),
                &text(6),
                &text(7),
                std::io::stdout().lock(),
            )
        }
        Some("regimen")
            if args.get(3).is_some_and(|value| value == "guardar") && args.len() == 8 =>
        {
            guardar_regimen(
                &text(4),
                &text(5),
                Path::new(&args[6]),
                Path::new(&args[7]),
                std::io::stdout().lock(),
            )
        }
        Some("ventas")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 11 =>
        {
            ventas::calcular(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                std::io::stdout().lock(),
            )
        }
        Some("compras")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 10 =>
        {
            compras::calcular(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                std::io::stdout().lock(),
            )
        }
        Some("compras")
            if args.get(3).is_some_and(|value| value == "liquidar") && args.len() == 12 =>
        {
            compras::liquidar(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                Path::new(&args[11]),
                std::io::stdout().lock(),
            )
        }
        Some("compras")
            if args.get(3).is_some_and(|value| value == "coeficiente")
                && args.get(4).is_some_and(|value| value == "plantilla")
                && args.len() == 7 =>
        {
            compras::coeficiente_plantilla(&text(5), Path::new(&args[6]), std::io::stdout().lock())
        }
        Some("compras")
            if args.get(3).is_some_and(|value| value == "coeficiente")
                && args.get(4).is_some_and(|value| value == "aplicar")
                && args.len() == 9 =>
        {
            compras::coeficiente_aplicar(
                &text(5),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                std::io::stdout().lock(),
            )
        }
        Some("percepciones")
            if args.get(3).is_some_and(|value| value == "detalle") && args.len() == 9 =>
        {
            percepciones::detalle(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                std::io::stdout().lock(),
            )
        }
        Some("percepciones")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 9 =>
        {
            percepciones::calcular(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                std::io::stdout().lock(),
            )
        }
        Some("percepciones")
            if args.get(3).is_some_and(|value| value == "sunat-facturas") && args.len() == 9 =>
        {
            percepciones::sunat_facturas(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                std::io::stdout().lock(),
            )
        }
        Some("percepciones")
            if args
                .get(3)
                .is_some_and(|value| value == "sunat-comprobantes")
                && args.len() == 9 =>
        {
            percepciones::sunat_comprobantes(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                std::io::stdout().lock(),
            )
        }
        Some("retenciones")
            if args.get(3).is_some_and(|value| value == "detalle") && args.len() == 10 =>
        {
            retenciones::detalle(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                std::io::stdout().lock(),
            )
        }
        Some("retenciones")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 10 =>
        {
            retenciones::calcular(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                std::io::stdout().lock(),
            )
        }
        Some("retenciones")
            if args
                .get(3)
                .is_some_and(|value| value == "sunat-pdt" || value == "sunat-declarafacil")
                && args.len() == 10 =>
        {
            retenciones::sunat(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                std::io::stdout().lock(),
            )
        }
        Some("rentas")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 10 =>
        {
            rentas::calcular(
                &text(4),
                &text(5),
                &text(6),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                std::io::stdout().lock(),
            )
        }
        Some("rentas")
            if args.get(3).is_some_and(|value| value == "guardar") && args.len() == 8 =>
        {
            rentas::guardar(
                &text(4),
                &text(5),
                Path::new(&args[6]),
                Path::new(&args[7]),
                std::io::stdout().lock(),
            )
        }
        Some("deuda")
            if args.get(3).is_some_and(|value| value == "calcular") && args.len() == 14 =>
        {
            deuda::calcular(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &[
                    Path::new(&args[9]),
                    Path::new(&args[10]),
                    Path::new(&args[11]),
                    Path::new(&args[12]),
                    Path::new(&args[13]),
                ],
                std::io::stdout().lock(),
            )
        }
        Some("cttri04") => cttri04::run(args),
        Some("cttri05") => cttri05::run(args),
        Some("cttri06") => cttri06::run(args),
        Some("cttri07") => cttri07::run(args),
        Some("cttri08") => cttri08::run(args),
        Some("declaracion")
            if args.get(3).is_some_and(|value| value == "plantilla") && args.len() == 4 =>
        {
            declaracion::plantilla(std::io::stdout().lock())
        }
        Some("formulas")
            if args.get(3).is_some_and(|value| value == "plantilla") && args.len() == 4 =>
        {
            formulas::plantilla(std::io::stdout().lock())
        }
        Some("formulas")
            if args.get(3).is_some_and(|value| value == "preparar") && args.len() == 11 =>
        {
            formulas::preparar(
                &text(4),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
            )
        }
        Some("formulas")
            if args.get(3).is_some_and(|value| value == "recalcular")
                && matches!(args.len(), 21 | 23) =>
        {
            recalcular::run(args)
        }
        Some("declaracion")
            if args.get(3).is_some_and(|value| value == "overrides")
                && args.get(4).is_some_and(|value| value == "plantilla")
                && args.len() == 5 =>
        {
            declaracion::overrides_plantilla(std::io::stdout().lock())
        }
        Some("declaracion")
            if args.get(3).is_some_and(|value| value == "guardar")
                && matches!(args.len(), 17 | 18 | 21 | 22) =>
        {
            let stage_paths = [
                Path::new(&args[11]),
                Path::new(&args[12]),
                Path::new(&args[13]),
                Path::new(&args[14]),
                Path::new(&args[15]),
                Path::new(&args[16]),
            ];
            let overrides = args
                .get(17)
                .filter(|_| matches!(args.len(), 18 | 22))
                .filter(|path| path.to_string_lossy() != "-")
                .map(Path::new);
            let formula_start = match args.len() {
                21 => Some(17),
                22 => Some(18),
                _ => None,
            };
            let formula_paths = formula_start.map(|start| {
                [
                    Path::new(&args[start]),
                    Path::new(&args[start + 1]),
                    Path::new(&args[start + 2]),
                    Path::new(&args[start + 3]),
                ]
            });
            declaracion::guardar(
                &text(4),
                &text(5),
                &text(6),
                &text(7),
                Path::new(&args[8]),
                Path::new(&args[9]),
                Path::new(&args[10]),
                &stage_paths,
                overrides,
                formula_paths.as_ref(),
            )
        }
        _ => Err(USAGE.into()),
    }
}

pub fn plantilla(mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let mut writer = csv::Writer::from_writer(&mut out);
    writer.write_record(REGISTRY_FIELDS)?;
    writer.flush()?;
    Ok(())
}

pub fn listar(
    registry_path: &Path,
    users_path: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let registry = Registry::read(registry_path)?;
    let users = users_path.map(read_users).transpose()?.unwrap_or_default();
    let mut rows = registry.rows.clone();
    rows.sort_by(|left, right| left[registry.period].cmp(&right[registry.period]));

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(LIST_FIELDS)?;
    for row in rows {
        let period = row[registry.period].trim();
        writer.write_record([
            format!("{}/{}", &period[4..6], &period[..4]),
            date_display(&row[registry.created_at]),
            user_name(&users, &row[registry.created_by]),
            date_display(&row[registry.closed_at]),
            user_name(&users, &row[registry.closed_by]),
            if row[registry.flag].trim_end() == "S" {
                "CERRADO".to_owned()
            } else {
                "PROCESADO".to_owned()
            },
            row[registry.flag].trim().to_owned(),
            row[registry.regime].trim().to_owned(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

pub fn pendientes(registry_path: &Path, year: &str, out: impl Write) -> Result<(), Box<dyn Error>> {
    validate_year(year)?;
    let registry = Registry::read(registry_path)?;
    let periods = registry
        .rows
        .iter()
        .map(|row| row[registry.period].trim().to_owned())
        .collect::<HashSet<_>>();

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(["period"])?;
    for month in 1..=12 {
        let period = format!("{year}{month:02}");
        if !periods.contains(&period) {
            writer.write_record([period])?;
        }
    }
    writer.flush()?;
    Ok(())
}

pub fn cerrar(
    registry_path: &Path,
    period: &str,
    user: &str,
    timestamp: &str,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    validate_period(period)?;
    let user = user.trim();
    if user.is_empty() || user.chars().count() > 10 || user.contains(['\n', '\r']) {
        return Err("USER must contain 1 to 10 characters".into());
    }
    validate_timestamp(timestamp)?;

    let mut registry = Registry::read(registry_path)?;
    let period_column = registry.period;
    let flag_column = registry.flag;
    let closed_by_column = registry.closed_by;
    let closed_at_column = registry.closed_at;
    let row_index = registry
        .rows
        .iter()
        .position(|row| row[period_column].trim() == period)
        .ok_or_else(|| format!("tax period {period} is not registered"))?;
    if registry.rows[row_index][flag_column].trim_end() == "S" {
        return Err(format!("tax period {period} is already closed").into());
    }
    let mut fields = registry.rows[row_index]
        .iter()
        .map(str::to_owned)
        .collect::<Vec<_>>();
    fields[flag_column] = "S".to_owned();
    fields[closed_by_column] = user.to_owned();
    fields[closed_at_column] = timestamp.to_owned();
    registry.rows[row_index] = StringRecord::from(fields);

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&registry.headers)?;
    for row in registry.rows {
        writer.write_record(&row)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn guardar_regimen(
    company: &str,
    regime: &str,
    general_tables_path: &Path,
    companies_path: &Path,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let company = company.trim();
    if company.is_empty() || company.chars().any(char::is_control) {
        return Err("CODCIA must be a non-empty single-line company code".into());
    }
    let regime = regime.trim();
    if !(1..=2).contains(&regime.chars().count())
        || !regime.bytes().all(|byte| byte.is_ascii_alphanumeric())
    {
        return Err("REGIMEN must be the one- or two-character value from Table LI".into());
    }

    let general_tables = ventas::Table::read(general_tables_path)?;
    let table_code = general_tables.index("TCOD")?;
    let table_key = general_tables.index("TCLAVE")?;
    let valid_regime = general_tables.rows.iter().any(|row| {
        row[table_code].trim() == "LI"
            && row[table_key]
                .trim()
                .strip_prefix('R')
                .is_some_and(|value| value.chars().take(2).collect::<String>() == regime)
    });
    if !valid_regime {
        return Err(format!("REGIMEN {regime} is not listed in Table LI").into());
    }

    let companies = ventas::Table::read(companies_path)?;
    let company_column = companies.index("CT_CIA")?;
    let regime_columns = companies
        .headers
        .iter()
        .enumerate()
        .filter_map(|(index, field)| (field == "CT_REGSUN").then_some(index))
        .collect::<Vec<_>>();
    if regime_columns.len() > 1 {
        return Err("CTCIAS contains duplicate CT_REGSUN columns".into());
    }
    let mut headers = companies.headers.clone();
    let regime_column = match regime_columns.first().copied() {
        Some(column) => column,
        None => {
            headers.push_field("CT_REGSUN");
            headers.len() - 1
        }
    };
    let mut matches = 0;
    let mut rows = Vec::with_capacity(companies.rows.len());
    for row in &companies.rows {
        let mut fields = row.iter().map(str::to_owned).collect::<Vec<_>>();
        if regime_column == fields.len() {
            fields.push(String::new());
        }
        if row[company_column].trim() == company {
            matches += 1;
            fields[regime_column] = regime.to_owned();
        }
        rows.push(fields);
    }
    if matches != 1 {
        return Err(format!(
            "CTCIAS must contain exactly one row for company {company}; found {matches}"
        )
        .into());
    }

    let mut writer = csv::Writer::from_writer(out);
    writer.write_record(&headers)?;
    for row in rows {
        writer.write_record(row)?;
    }
    writer.flush()?;
    Ok(())
}

struct Registry {
    headers: StringRecord,
    rows: Vec<StringRecord>,
    period: usize,
    regime: usize,
    flag: usize,
    created_at: usize,
    created_by: usize,
    closed_at: usize,
    closed_by: usize,
}

impl Registry {
    fn read(path: &Path) -> Result<Self, Box<dyn Error>> {
        let mut reader = csv::Reader::from_path(path)?;
        let headers = reader.headers()?.clone();
        let indexes = REGISTRY_FIELDS
            .iter()
            .map(|field| column(&headers, field))
            .collect::<Result<Vec<_>, _>>()?;
        let rows = reader.records().collect::<Result<Vec<_>, _>>()?;
        let mut seen = HashSet::new();
        for (number, row) in rows.iter().enumerate() {
            let period = row[indexes[0]].trim();
            validate_period(period)
                .map_err(|error| format!("registry row {}: {error}", number + 2))?;
            if !seen.insert(period.to_owned()) {
                return Err(format!("registry has duplicate period {period}").into());
            }
        }
        Ok(Self {
            headers,
            rows,
            period: indexes[0],
            regime: indexes[1],
            flag: indexes[2],
            created_at: indexes[3],
            created_by: indexes[4],
            closed_at: indexes[5],
            closed_by: indexes[6],
        })
    }
}

fn read_users(path: &Path) -> Result<HashMap<String, String>, Box<dyn Error>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    let alias = column(&headers, "TU_ALIAS")?;
    let name = column(&headers, "TU_NOMUSU")?;
    let mut users = HashMap::new();
    for (number, row) in reader.records().enumerate() {
        let row = row?;
        let key = row[alias].trim().to_uppercase();
        if key.is_empty() {
            continue;
        }
        if users
            .insert(key.clone(), row[name].trim().to_owned())
            .is_some()
        {
            return Err(
                format!("user table has duplicate alias {key} at row {}", number + 2).into(),
            );
        }
    }
    Ok(users)
}

fn user_name(users: &HashMap<String, String>, alias: &str) -> String {
    users
        .get(&alias.trim().to_uppercase())
        .cloned()
        .unwrap_or_default()
}

fn date_display(value: &str) -> String {
    let value = value.trim();
    let bytes = value.as_bytes();
    if bytes.len() >= 8 && bytes[..8].iter().all(u8::is_ascii_digit) {
        return format!("{}/{}/{}", &value[6..8], &value[4..6], &value[..4]);
    }
    if bytes.len() >= 10
        && bytes[0..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[7] == b'-'
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return format!("{}/{}/{}", &value[8..10], &value[5..7], &value[..4]);
    }
    value.to_owned()
}

fn validate_year(year: &str) -> Result<(), Box<dyn Error>> {
    if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) || year == "0000" {
        return Err("year must be a four-digit year from 0001 to 9999".into());
    }
    Ok(())
}

fn validate_period(period: &str) -> Result<(), Box<dyn Error>> {
    if period.len() != 6 || !period.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("period must use YYYYMM format".into());
    }
    validate_year(&period[..4])?;
    let month = period[4..].parse::<u8>()?;
    if !(1..=12).contains(&month) {
        return Err("period month must be between 01 and 12".into());
    }
    Ok(())
}

fn validate_timestamp(timestamp: &str) -> Result<(), Box<dyn Error>> {
    let bytes = timestamp.as_bytes();
    if bytes.len() != 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
        || [0..4, 5..7, 8..10, 11..13, 14..16, 17..19]
            .iter()
            .any(|range| !bytes[range.clone()].iter().all(u8::is_ascii_digit))
    {
        return Err("timestamp must use YYYY-MM-DDTHH:MM:SS format".into());
    }
    let year = timestamp[0..4].parse::<i32>()?;
    let month = Month::try_from(timestamp[5..7].parse::<u8>()?)?;
    let day = timestamp[8..10].parse::<u8>()?;
    let hour = timestamp[11..13].parse::<u8>()?;
    let minute = timestamp[14..16].parse::<u8>()?;
    let second = timestamp[17..19].parse::<u8>()?;
    Date::from_calendar_date(year, month, day)?;
    Time::from_hms(hour, minute, second)?;
    Ok(())
}
